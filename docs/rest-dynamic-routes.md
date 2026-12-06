# Rutas REST dinámicas de CPTs y taxonomías

Rutas REST de colección e ítem (`/wp/v2/<rest_base>`) para los custom post types y las taxonomías que un plugin compilado aporta en runtime. Antes de este cambio solo existían las rutas builtin: un CPT dinámico aparecía en `/wp/v2/types` pero no tenía endpoint propio.

Referencias: issue #4, `plans/PLAN-009.md`, change de OpenSpec `atareao-rest-dynamic-cpt-routes` y `docs/runtime-content-registry.md` (instalación del contenido).

## Ficheros implicados

| Fichero | Papel |
|---|---|
| `crates/wprs-rest/src/routes.rs` | `ROUTES` (builtins WordPress 7.1.4), `RouteOrigin`/`RouteEntry`, `builtin_entries()`, `dynamic_entries()` y el helper `push_dynamic()` que genera colección + ítem por `rest_base` |
| `crates/wprs-rest/src/lib.rs` | `compiled_routes()` (tabla compuesta en un `OnceLock`), `Matched.entry`, `dynamic_route_origin()`, `dynamic_route_pattern()`, `dynamic_post_type_routes()`, `dynamic_taxonomy_routes()`, `route_pattern()`, `route_table_compiled()` |
| `crates/wprs-rest/src/type_objects.rs` | Overlay `PostTypeArgs`/`TaxonomyArgs`; `install_content_types()`, `installed_rest_types()`, `installed_rest_taxonomies()` |
| `crates/wprs-rest/src/discovery.rs` | `/wp/v2/types` y `/wp/v2/taxonomies`; `route_items()` decide `wp:items` contra la tabla compuesta |
| `crates/wprs-rest/src/endpoints/wp_rest_posts_controller/read.rs` | Handlers genéricos de colección/ítem de CPTs dinámicos, resolución del tipo por `rest_base`, `_links` y paginación |
| `crates/wprs-rest/src/endpoints/wp_rest_terms_controller/read.rs` | Handlers genéricos de colección/ítem de términos dinámicos |
| `crates/wprs-rest/src/params.rs` | `route_args` con rama genérica por `RouteOrigin` (colección, ítem, `context`) sin enumerar patrones nuevos |
| `crates/wprs-rest/src/post_deletes.rs`, `term_writes.rs`, `.../save.rs` | Escrituras y borrados genéricos para esas rutas |
| `crates/wprs-runtime/src/lib.rs` | `install_plugin_content()`: instala modelo, REST y capacidades antes de servir |

## Cómo funciona

1. `wprs-runtime::install_plugin_content()` instala el overlay (`install_content_types`) al arrancar, antes de la primera petición. `install_plugin_content` hace `debug_assert!(!wprs_rest::route_table_compiled())`: si se instalara después de compilar la tabla, el proceso serviría una tabla sin las rutas del plugin.
2. La primera petición compila la tabla una sola vez en `compiled_routes()`: los builtins en orden de `ROUTES` y, detrás, las rutas dinámicas del overlay (primero post types, luego taxonomías) en orden de registro.
3. Por cada par `(nombre, rest_base)` válido se añaden dos entradas: colección (`GET`, `POST`) e ítem (`GET`, `POST`, `PUT`, `PATCH`, `DELETE`), con `(?P<id>[\d]+)` y el nombre como `RouteOrigin::PostType(nombre)` o `RouteOrigin::Taxonomy(nombre)`.
4. La identidad de una ruta es su descriptor (`RouteEntry`), no su posición: `Matched.entry` viaja con la petición y `Call.route`/`dynamic_route_origin()` resuelven el tipo o la taxonomía.
5. Los handlers builtin no cambian. Los dinámicos son handlers genéricos que se consultan aparte (`dynamic_post_type_routes()` / `dynamic_taxonomy_routes()`) y leen el origen del patrón que ha casado.
6. `_links` (`wp:items`) y la paginación anuncian solo rutas que existen en la tabla (`route_pattern()`), así que un `rest_base` descartado no genera enlaces muertos.

### Precedencia y colisiones (D1)

- Primero gana el que ya está: builtins, luego las dinámicas en orden de registro.
- `rest_base` inválido (vacío, `/`, espacios, caracteres de control, no ASCII) no genera ruta; se avisa con `tracing::warn!`.
- Colisión con un patrón ya tomado (builtin o dinámica anterior) descarta la ruta nueva con `tracing::warn!`.
- Nunca hay panic ni abort del arranque por un `rest_base` malo.

### Visibilidad

- `show_in_rest = true` (por defecto): el tipo/taxonomía se lista en `/wp/v2/types` o `/wp/v2/taxonomies` y obtiene rutas si su `rest_base` es válido.
- `show_in_rest = false`: ni ruta ni entrada en el descubrimiento.
- `rest_base` inválido: el tipo puede seguir listándose, pero sin ruta.

## Configuración

No hay variables de entorno ni opciones nuevas. Todo se declara en el plugin:

| Campo | Efecto |
|---|---|
| `show_in_rest` | Publica o esconde el tipo/taxonomía del REST |
| `rest_base` | Base de `/wp/v2/<rest_base>`; por defecto el nombre del tipo/taxonomía |
| `capability_type` + `map_meta_cap` | Permisos de lectura/escritura que aplican los handlers genéricos |

## Cómo verificar

```bash
cargo test -p wprs-runtime --features sqlite --test dynamic_rest_routes
cargo test -p wprs-runtime --features sqlite --test builtin_rest_regression
cargo test -p wprs-runtime --features sqlite --test rest_boot_order
```

Con un sitio de pruebas cuyo plugin declare el CPT `podcast` (`rest_base = "podcast"`) y la taxonomía `tema` (`rest_base = "temas"`), usando enlaces permanentes planos:

```bash
# Colección
curl -s 'https://example.test/?rest_route=/wp/v2/podcast' | jq '.[].title.rendered'

# Colección con paginación y búsqueda
curl -s 'https://example.test/?rest_route=/wp/v2/podcast&per_page=5&search=programa' -D -

# Ítem
curl -s 'https://example.test/?rest_route=/wp/v2/podcast/42' | jq '.id, ._links'

# Términos
curl -s 'https://example.test/?rest_route=/wp/v2/temas' | jq '.[].slug'

# Un `rest_base` descartado no está enrutado y no aparece en `_links`
curl -s 'https://example.test/?rest_route=/wp/v2/journal'   # 404 rest_no_route
curl -s 'https://example.test/?rest_route=/wp/v2/types' | jq '.[].rest_base'
```

## Decisiones (D1–D8)

- **D1** Tabla compuesta: builtins primero + dinámicas del overlay; colisión o `rest_base` inválido se descarta con `tracing::warn!`, nunca panic.
- **D2** Identidad por descriptor `RouteEntry`/`RouteOrigin` (`Builtin` | `PostType(name)` | `Taxonomy(name)`), no por índice; `builtin_index` solo marca los builtins.
- **D3** `PostType` con `&'static`: los builtins usan sus `const` de siempre y los dinámicos se construyen con `Box::leak` del overlay una sola vez al arranque (memoria de vida del proceso, sin asignaciones por petición).
- **D4** Handlers builtin intactos; las rutas dinámicas se resuelven por `Call.route`.
- **D5** `params.rs` usa una rama genérica por `RouteOrigin` sobre la tabla de posts/terms, sin enumerar patrones nuevos.
- **D6** `discovery::route_items` consulta la tabla compuesta: `wp:items` solo si la ruta existe.
- **D7** `show_in_rest = false` no genera ruta ni entrada de descubrimiento; `rest_base` inválido no genera ruta.
- **D8** La tabla se compila una vez por proceso tras `install_content_types`; nada de recompilar por petición y nada de asignaciones por request (`OnceLock` + `Box::leak` de arranque).

## Follow-ups

- Unificar del todo los handlers builtin y dinámicos cuando el byte-compat de los builtins deje de ser requisito (hoy conviven dos caminos).
- Rutas de revisiones y autosaves de CPTs dinámicos (`/wp/v2/<rest_base>/<id>/revisions`, `/autosaves`).
- Alta de CPTs en caliente (wp-admin/BD): hoy el overlay es de arranque y la tabla es inmutable.
