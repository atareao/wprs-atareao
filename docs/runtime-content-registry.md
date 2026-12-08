# Registro de contenido en runtime

Permite que un plugin compilado (crate del workspace en `wp-content/plugins/<slug>/`) aporte custom post types y taxonomías que todo el pipeline de request ve: query, archivos, REST, capacidades, feeds y sitemaps.

## Por qué existe

Antes de este cambio, `wprs-model::registry::POST_TYPES` y `wprs-rest::type_objects::POST_TYPES` eran tablas `const`, y `wprs-auth::capabilities::POST_TYPES` repetía la de capacidades. La API `register_post_type` existe en `wprs-model/src/post/type_api.rs`, pero exige un `PostTypeState` que no es alcanzable desde `Plugin::load`, así que un plugin solo podía registrar en un estado que nadie consumía.

## Ficheros implicados

| Fichero | Papel |
|---|---|
| `crates/wprs-model/src/post/defs.rs` | `PostTypeDef`, `TaxonomyDef`, `ContentDefs` y sus errores de validación |
| `crates/wprs-model/src/registry.rs` | Overlay `OnceLock` (`install_content`, `all_post_types`, `all_taxonomies`); `post_type`/`taxonomy`/`object_taxonomies` consultan builtins + dinámicos |
| `crates/wprs-sdk/src/plugin.rs` | `Plugin::post_types()`/`taxonomies()` (default vacío) y `PluginRegistry::content_defs()` con dedupe y conflicto con builtins |
| `crates/wprs-rest/src/type_objects.rs` | Overlay de `PostTypeArgs`/`TaxonomyArgs`; `show_in_rest = false` no se instala |
| `crates/wprs-rest/src/discovery.rs` | `/wp/v2/types` y `/wp/v2/taxonomies` enumeran builtins + dinámicos |
| `crates/wprs-auth/src/capabilities.rs` | 15 pares de capacidades generados desde `capability_type` |
| `crates/wprs-auth/src/wp_roles.rs` | `populate_roles` concede las caps nuevas a `administrator` y `editor` |
| `crates/wprs-runtime/src/lib.rs` | `install_plugin_content(&PluginRegistry<Ctx>)`: orquesta las tres instalaciones |
| `crates/wprs/src/main.rs` | Llama a la instalación antes de `RuntimeExtensions`; si falla, aborta el arranque |

## Cómo funciona

1. `main()` construye el `PluginRegistry` con los plugins compilados.
2. `wprs_runtime::install_plugin_content()` pide `content_defs()`, que recorre los plugins, valida nombres, rechaza duplicados (con la lista de slugs propietarios) y conflictos con builtins.
3. Instala en tres capas, en orden: modelo (`registry`), REST (`type_objects`/`discovery`) y capacidades/roles (`wprs-auth`).
4. Cualquier error se imprime con su prefijo de capa (`content definitions:`, `registry:`, `rest:`, `auth:`) y el proceso sale con código 1 antes de servir peticiones.
5. Las capas guardan las defs en `OnceLock`. Los `String` se convierten a `&'static str` con `Box::leak` en la instalación: es memoria de vida del proceso y ocurre una sola vez.

## API para un plugin

```rust
impl<C> wprs_sdk::Plugin<C> for MyPlugin {
    fn meta(&self) -> wprs_sdk::PluginMeta { /* ... */ }
    fn load(&self, _cx: &mut C) {}

    fn post_types(&self) -> Vec<wprs_model::post_defs::PostTypeDef> {
        vec![wprs_model::post_defs::PostTypeDef::new("tutorial").expect("static name")]
    }

    fn taxonomies(&self) -> Vec<wprs_model::post_defs::TaxonomyDef> {
        vec![wprs_model::post_defs::TaxonomyDef::new("tema", vec!["tutorial".into()])
            .expect("static name")]
    }
}
```

Después hay que registrar el plugin en `crates/wprs/src/main.rs` (`compiled_plugins()`), como los demás, y recompilar.

## Reglas de validación

- Nombre de CPT: 1–20 caracteres, `[a-z0-9_-]`. Taxonomía: 1–32.
- `rest_base` no puede contener `/` ni espacios.
- Duplicado entre plugins, o nombre igual a un builtin (`post`, `page`, `attachment`, `category`, `post_tag`…), aborta el arranque.
- Una taxonomía solo puede asociarse a builtins o a CPTs declarados en el mismo lote.

## Límites conocidos

- La instalación es de arranque, no por request: no hay alta de CPTs desde wp-admin ni desde base de datos.
- Las capacidades de un CPT nuevo se conceden cuando se inicializan los roles. En una instalación con roles ya persistidos en `wp_options`, hay que reinicializarlos o añadir las caps a mano.
- El rewrite/permalink del CPT no lo genera el core: el plugin los registra con la API de rewrite de Fase 0 (`ExtensionContext` → `rewrite_extras`).
- Rutas REST de colección/ítem para CPTs dinámicos: pendiente (T0.14). Los tipos aparecen en `/wp/v2/types` y no anuncian `_links` de colección para no prometer rutas que responden 404.

## Cómo verificarlo

```bash
cargo test -p wprs-model --test content_registry
cargo test -p wprs-rest type_objects
cargo test -p wprs-auth
cargo test -p wprs-runtime --test content_boot
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## Follow-ups

- Descubrimiento runtime de plugins y temas (opción A de `docs/EXTENSIONS.md`).
- `register_meta` por CPT y campos REST declarativos (etapa S3 de `plans/PLAN-002.md`).
- Migración de roles cuando la instalación ya tiene `wp_options` con roles persistidos.

## Reutilización de capacidades integradas (`capability_type => 'post'`)

Un CPT puede declarar como base de capacidad el nombre de un tipo integrado
(p.ej. `capability_type = ("post", "posts")`, el patrón legacy de WordPress).
`install_capability_map_with_flags` **no** lo trata como conflicto:

- Solo el **nombre** del post type (`name`) no puede coincidir con un integrado.
- Si `singular` coincide con un integrado, el CPT resuelve a la **tabla de caps
  del integrado**, indexada por su propio `name`, sin sombrear el integrado ni
  crear caps nuevas.
- Los CPT reutilizadores **no** añaden pares a `EXTRA_PAIRS`, por lo que
  `populate_roles` no concede caps fantasma (comportamiento WP: registrar con
  `capability_type => 'post'` no toca roles).

Hotfix `v1.1.1` (#46): antes de este cambio el binario abortaba al arrancar con
`content type name conflicts with a built-in type: post`.

```bash
# Regresión cubierta en el test único de instalación (OnceLock de proceso):
cargo test -p wprs-auth capabilities
```
