# Design

## Context

Ver `proposal.md` - Why. Estado actual relevante para el diseño:

- `crates/wprs-rest/src/routes.rs:12` es una tabla estática (`ROUTES`) generada a partir de `rest_get_server()->get_routes()` de WP 7.1.4, con 73 entradas. No hay ninguna fuente de rutas dinámicas.
- `crates/wprs-rest/src/lib.rs:669-728` compila esa tabla en un `OnceLock<CompiledRouteTable>` (regex + `literal_prefix` + `exact_safe`). Todo el pipeline obtiene la ruta con `routes::ROUTES[matched.index].0` en ~14 puntos (`lib.rs:834, 860, 976, 1342, 1346, 1350, 1374, 1381, 1399, 1409, 1423, 1437, 1465, 1571, 1604`). **El índice de la tabla es la identidad de la ruta.**
- `match_route` (`lib.rs:732`) usa un atajo O(1) `exact_safe` para literales y recorre las entradas en orden de registro; la primera coincidencia gana (`lib.rs:711-722`).
- Handlers, permissions y validators (`handlers.rs:213-267`, `337-380`, `446-505`) se indexan por `(&'static str route, &'static str method)`. `Call.route` (`handlers.rs:56`) ya transporta el patrón registrado, y `Matched` (`lib.rs:634`) transporta el índice.
- `PostType` (`endpoints/wp_rest_posts_controller/read.rs:39-71`) tiene todos los campos `&'static`, incluida `taxonomies: &'static [(&'static str, &'static str)]`, y sus instancias son constantes (`POST`, `PAGE`, `WP_BLOCK`, `ATTACHMENT`, `WP_NAVIGATION`, `site_type(...)`). Handlers, permissions y validators están duplicados por tipo (`read.rs:1970-2090`, `endpoints/wp_rest_posts_controller/save.rs:2543-2566`, `post_deletes.rs:861-880`, `term_writes.rs:1208-1245`).
- `_links` de `/wp/v2/types` se construye en `discovery.rs:224-231` (`route_items`), que hoy devuelve `""` para todo tipo dinámico (`type_objects::is_dynamic_post_type`). `discovery::RestType` y `RestTaxonomy` son `&'static` y ya incluyen `rest_base`.
- Ya existe el overlay de registro: `type_objects::install_content_types` (`type_objects.rs:1334-1412`) convierte las `ContentDefs` de `wprs-model` en `PostTypeArgs`/`TaxonomyArgs`/`RestType`/`RestTaxonomy`, filtra por `show_in_rest`, aplica defaults (`rest_base` = `name + "s"`) y filtra el conflicto con builtin; las cadenas se `Box::leak`ean una vez por proceso.
- `params.rs:254 route_args` es un `match` sobre patrones literales; el `context=edit` está además enumerado en `params.rs:1207-1253`. Un `rest_base` dinámico no cae en ninguna rama.

## Goals / Non-Goals

**Goals:**

- Componer la tabla de rutas en runtime (builtin + dinámicas) manteniendo exactamente la precedencia y el atajo `exact_safe`.
- Sustituir la identidad por índice por un descriptor `RouteEntry` que el pipeline pueda seguir usando sin cambiar su flujo.
- Construir `PostType` desde el registro y servir colección/ítem/escrituras con handlers genéricos.
- Mantener byte a byte el comportamiento de las rutas builtin.

**Non-Goals:**

- Rutas hijas de CPT (revisiones, autosaves, terms anidados, `/wp/v2/<rest_base>/<id>/<sub>`).
- `<rest_base>` con prefijo distinto de `wp/v2` (`rest_namespace`) — se mantiene el namespace fijo de WP 7.1.4.
- Rutas de taxonomías por objeto anidadas (`/wp/v2/<post_type_rest_base>/...`).
- Cambios en `wprs-model`: el registry se consume en solo lectura.

## Approach por fases

1. **Descriptores**: introducir `RouteEntry`/`RouteOrigin` en `routes.rs` y una tabla compuesta `static ROUTE_TABLE` inicializada en `compiled_routes()`.
2. **Identidad**: cambiar `Matched.index` a `Matched.entry: &'static RouteEntry` (o mantener el índice pero resolviéndolo a través de un accessor `routes::entry(idx)`); adaptar los ~14 usos de `routes::ROUTES[...]`.
3. **PostType propio**: convertir `PostType` a cadenas propias y derivar instancias dinámicas del overlay.
4. **Handlers genéricos**: registrar un único handler por endpoint parametrizado que resuelve el tipo con `Call.route`.
5. **Params**: rama genérica para rutas no builtin.
6. **`_links`**: `route_items` consulta la tabla compuesta.
7. **Taxonomías**: simétrico para terms.
8. **Regresión**: los tests existentes sin tocar son el gate.

## Decisions

### D1 — Tabla compuesta en runtime: `builtins + dinámicas`

La tabla efectiva se compone en `compiled_routes()` como:

```
builtins:  routes::ROUTES  (en su orden original)
dynamic:   para cada CPT/taxonomía del overlay con show_in_rest && rest_base válido:
             ("/wp/v2/<rest_base>",                 [GET, POST])
             ("/wp/v2/<rest_base>/(?P<id>[\\d]+)",  [GET, POST, PUT, PATCH, DELETE])
```

Precedencia: los builtin van primero y las dinámicas después, en orden de registro del contenido; primera coincidencia gana, como en WP. Un `rest_base` que ya usa un builtin se descarta con `tracing::warn!` (no panic, no abort del arranque); un `rest_base` vacío, con `/`, espacios o caracteres fuera de `[A-Za-z0-9_-]` se descarta igual. **Alternativas descartadas**: (a) insertar delante de los builtin — rompería la precedencia de WP; (b) rechazar el arranque en colisión — la R8 de `wprs-sdk-content-registry` reserva el abort para definiciones inválidas del plugin, no para colisiones de ruta; (c) ordenar por longitud del prefijo — innecesario al no haber catch-all `/wp/v2/(?P<...>)`.

### D2 — `RouteEntry` como identidad de ruta

```rust
pub(crate) enum RouteOrigin {
    Builtin,
    PostType(&'static str),   // nombre del post type
    Taxonomy(&'static str),   // nombre de la taxonomía
}

pub(crate) struct RouteEntry {
    pub pattern: &'static str,        // el patrón, internado (leak) una vez
    pub methods: &'static [&'static str],
    pub origin: RouteOrigin,
    pub builtin_index: Option<usize>, // para mantener compatibilidad con el índice
}
```

- `Matched` pasa a `{ entry: &'static RouteEntry, params }`; los ~14 sitios que hoy leen `routes::ROUTES[matched.index].0` leen `matched.entry.pattern` y los que diferenciaban builtin/dinámico leen `entry.origin`.
- El pipeline de handlers/permissions/validators sigue indexando por `&'static str` (patrón) porque `RouteEntry.pattern` es `&'static` (internado con `Box::leak` una vez por proceso), así que no hay que cambiar `HandlerTables`.
- **Por qué no mantener el índice**: un índice dentro de una tabla compuesta es frágil (el orden cambia al añadir rutas y el índice deja de ser estable entre tests/procesos). **Por qué no una `String` en `Matched`**: `Matched` se copia en el hot path; `&'static` es más barato y ya es el tipo que usan las tablas de handlers.
- **Alternativa descartada**: mapa `HashMap<&'static str, RouteMetadata>` consultado por petición; añade un lookup por request sin necesidad, porque el índice ya viene resuelto de `match_route`.

### D3 — `PostType` con `&'static` y `Box::leak` de arranque

`PostType` pasa a:

```rust
pub(crate) struct PostType {
    pub name: &'static str,
    pub rest_base: &'static str,
    pub taxonomies: &'static [(&'static str, &'static str)], // { name, items route }
    pub hierarchical: bool,
    pub formats: bool,
    pub media: bool,
    pub author: bool,
    pub thumbnail: bool,
    pub comments: bool,
    pub viewable: bool,
    pub synced_pattern: bool,
}
```

- Los builtin siguen siendo `const` con sus `&'static` (exactamente los mismos valores que hoy); la API de `PostType` (`excerpt()`, `custom_fields()`) no cambia.
- Los dinámicos se derivan de `PostTypeArgs` (que ya construye `install_content_types`) + `PostTypeDef.supports` para `formats`/`author`/`thumbnail`/`comments`/`excerpt`, y `post_type_supports('editor'|'custom-fields')` para el resto. `media`/`synced_pattern` quedan `false` para dinámicos. El struct y su slice de taxonomías se construyen con `Box::leak` una sola vez en la fase B (`dynamic_post_type`, tras `install_content_types`), igual que el overlay: memoria de vida del proceso, cero asignaciones por petición.
- **Alternativa descartada**: `Cow<'static, str>` en el struct. Parecía la opción "sin leak", pero obliga a un segundo camino de código (builtin prestado, dinámico propio) y a `Cow` en contexto `const`/`static`; el `Box::leak` de arranque mantiene un único tipo `&'static`, el mismo que ya usan `RouteEntry.pattern` y las tablas de handlers.

### D4 — Handlers/permissions/validators genéricos por `rest_base`

- Se añaden `posts::generic_handlers()`, `save::generic_handlers()`, `post_deletes::generic_handlers()`, `term_writes::generic_handlers()` que registran pares colección/ítem para cada `RouteEntry` dinámico del overlay.
- El callback genérico resuelve el `PostType` desde `Call.route`: quita el prefijo `/wp/v2/`, quita el sufijo `/(?P<id>[\d]+)` y busca en `posts::post_type_by_rest_base(&rest_base)` (builtin wrapper + overlay). Comportamiento idéntico para builtin cuando se invoca por el handler builtin existente.
- Los handlers builtin existentes **no se tocan** (`read.rs:1970-2090`, `save.rs:2543-2566`, `post_deletes.rs:861-880`), de modo que su byte-compat queda garantizada por construcción; solo se añaden las entradas dinámicas.
- **Por qué no sustituir los builtin por el genérico**: la consigna es byte-compat y los tests existentes no se editan; un handler genérico puede desviarse sutilmente (p. ej. orden de campos, mensajes). Se puede unificar en un follow-up cuando la suite cubra el 100 % del comportamiento.

### D5 — `params.rs` con rama genérica

`route_args(route)` recibe un `RouteEntry` (o consulta `routes::origin(route)`), y para `RouteOrigin::PostType` devuelve la misma tabla que `/wp/v2/posts` (colección) o `/wp/v2/posts/(?P<id>[\d]+)` (ítem), ajustando `orderby` a `date,id,include,relevance,slug,title` y sin `menu_order`. `RouteOrigin::Taxonomy` devuelve la tabla de `/wp/v2/categories` (colección) o de su ítem. El `context=edit` se acepta para `PostType`/`Taxonomy` sin enumerar patrones. **Alternativa descartada**: generar `Vec<Arg>` por tipo en el overlay; duplica la tabla y puede divergir de la del controlador.

### D6 — `_links` honestos

`discovery::route_items(&RestType)` deja de preguntar `is_dynamic_post_type` y pregunta a la tabla compuesta: `routes::has_collection_route(rest_base)` → devuelve el patrón real o `""`. Análogamente para taxonomías (`RestTaxonomy` → `/wp/v2/<rest_base>`). Un tipo descartado por colisión o `rest_base` inválido no anuncia `wp:items`. **Consecuencia**: `RestType.items_route` puede dejar de ser un campo estático y pasar a calcularse; el change lo resuelve consultando la tabla en `route_items`, sin tocar el struct.

### D7 — Nada para tipos no públicos o internos

`install_content_types` ya filtra `show_in_rest == false`. No se añaden rutas para tipos ocultos ni internos. **Matiz**: un tipo con `show_in_rest = true` y `rest_base` inválido sigue apareciendo en `/wp/v2/types` (es lo que hace WP: el tipo es visible; la ruta no existe) pero no anuncia `wp:items`.

### D8 — Coste y arranque

La tabla compuesta se construye en el primer `compiled_routes()` y el overlay es inmutable desde `install_content_types`. `install_content_types` se invoca en `main()` antes de servir peticiones (spec de content-registry), así que el `OnceLock` ve el overlay completo. Para detectar un orden incorrecto en tests: si `compiled_routes()` ya se inicializó y luego llega `install_content_types`, el overlay dinámico no se vería; se documenta y se añade una aserción `debug_assert!` en `install_content_types` de que la tabla aún no se ha compilado, más un test que instala → compila → enruta.

## Ficheros a tocar

| Fichero | Puntos | Cambio |
|---|---|---|
| `crates/wprs-rest/src/routes.rs` | `:7-10` `CLIENT_MEDIA_ROUTES`, `:12` `ROUTES` | `RouteEntry`/`RouteOrigin`; `ROUTES` se mantiene como fuente builtin |
| `crates/wprs-rest/src/lib.rs` | `:634` `Matched`, `:650-667` `CompiledRouteEntry`, `:669-728` `compiled_routes`, `:732` `match_route`, `:834, 860, 976, 1342, 1346, 1350, 1374, 1381, 1399, 1409, 1423, 1437, 1465, 1571, 1604` | tabla compuesta; `matched.entry`; accessor de origen |
| `crates/wprs-rest/src/handlers.rs` | `:52-107` `Call`/`Handler`, `:213-267` `all`, `:269-330` tablas, `:337-380` permissions, `:446-505` validators | registrar entradas dinámicas; `Call.route` como discriminante |
| `crates/wprs-rest/src/endpoints/wp_rest_posts_controller/read.rs` | `:39-71` `PostType`, `:1306` link `about`, `:1929-1948` paginación, `:1970-2090` handlers | `&'static` + `Box::leak` de arranque; `post_type_by_rest_base`; handlers genéricos |
| `crates/wprs-rest/src/endpoints/wp_rest_posts_controller/save.rs` | `:2543-2566` handlers, `:2575+` permissions, `:2185, 2377, 2415, 2492` resolución `b"post"` | genéricos de escritura; resolución por tipo |
| `crates/wprs-rest/src/post_deletes.rs` | `:861-880` | DELETE genérico |
| `crates/wprs-rest/src/params.rs` | `:254` `route_args`, `:482, :528` colecciones, `:641-721` ítems, `:1207-1253` `context=edit` | rama genérica por origen |
| `crates/wprs-rest/src/type_objects.rs` | `:1208` `is_dynamic_post_type`, `:1334-1412` `install_content_types`, `:1416-1425` `installed_*` | exponer defs para `PostType` y tabla de rutas; aviso/descarte de `rest_base` |
| `crates/wprs-rest/src/discovery.rs` | `:180-187` `types()`, `:224-231` `route_items` | honestidad de `wp:items` |
| `crates/wprs-rest/src/taxonomy_controllers.rs` | prepare de términos | campos/paginación genéricos |
| `crates/wprs-rest/src/endpoints/wp_rest_terms_controller/read.rs` | `:955-990` handlers | colección/ítem genéricos |
| `crates/wprs-rest/src/term_writes.rs` | `:1208-1245` | escritura genérica de términos |

## Risks / Trade-offs

- **Identidad por índice** → `RouteEntry` con `builtin_index` permite migrar los 14 usos sin reescribir el pipeline; un test unitario fija que `builtin` mantiene su índice original.
- **`OnceLock` y orden de arranque** → `debug_assert!` en `install_content_types` + test «instalar → compilar → enrutar»; documentado en `docs/`.
- **Byte-compat de builtins** → las entradas builtin conservan su handler y su orden; se añaden tests de regresión (snapshot de respuestas de `/wp/v2/posts`, paginación, `_links`, errores) además de la suite existente sin tocar.
- **`params.rs` como `match` gigante** → la rama genérica se resuelve por `RouteOrigin` antes del `match`; aun así, la tabla de posts se comparte por referencia para no duplicar 60 líneas.
- **`Box::leak` en `PostType` dinámico** → se filtra el struct y su slice de taxonomías una vez por tipo y proceso; es el mismo patrón del overlay y no hay asignación por petición. No cambia el diseño externo.
- **Colisión de `rest_base` silenciosa** → `tracing::warn!` con tipo y `rest_base`; además, si el tipo queda sin ruta, `wp:items` se omite (no se anuncia una ruta inexistente).
- **Rendimiento** → ninguna compilación por petición; `exact_safe` incluye las colecciones dinámicas (literales) y las dinámicas con id van por la lista de entradas con `literal_prefix`, igual que los ítems builtin.

## Migration Plan

No hay migración de datos ni de API. Al ser un cambio de servidor: construir una vez, desplegar y reiniciar. Rollback = revertir el commit; no hay estado persistido. Al archivar `atareao-migration` hay que corregir su R2 (`specs/wprs-sdk-content-registry/spec.md:112`) para que deje de afirmar que las rutas no existen.

## Plan de pruebas

- **Unitarias en `wprs-rest`** (inline `#[cfg(test)]`, como el resto del crate): composición de la tabla (builtin + dinámico + colisión + `rest_base` inválido), precedencia, `RouteEntry.origin`, `post_type_by_rest_base`, rama genérica de `params`, `route_items` antes/después.
- **Integración de arranque** en `crates/wprs-runtime/tests/content_boot.rs` (o nuevo `rest_dynamic_routes.rs`): plugin fixture con `atareao/podcast` (`show_in_rest`, `rest_base = "podcast"`) → `GET /wp/v2/podcast`, `GET /wp/v2/podcast/<id>`, `POST`, `PATCH`, `DELETE`, 404 de id ajeno, `show_in_rest=false` sin ruta, `/wp/v2/types` con `wp:items` solo cuando hay ruta.
- **Regresión**: `cargo test --workspace --all-features` sin editar tests existentes.

## Open Questions

- Nombres exactos de los helpers públicos vs `pub(crate)` (p. ej. si `post_type_by_rest_base` debe exponerse): se decide en la fase RED sin cambiar el comportamiento externo.
- ¿Los avisos de colisión deben ser `tracing::warn!` o quedar en el `ContentTypesInstallError`? La spec exige «aviso sin panic»; si el usuario prefiere error de arranque, se cambia la R1 de la spec. **Requiere confirmación del usuario.**
