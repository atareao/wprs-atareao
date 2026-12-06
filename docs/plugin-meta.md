# plugin-meta — meta boxes, REST y Block Bindings de `atareao-functionality`

Reconstruye en WPRS la capa de metadatos del plugin legacy de atareao.es: las cajas de edición, los campos REST de solo lectura y dos fuentes de Block Bindings para pintar meta en el editor de bloques. Etapa **S3** del plan de migración (issue #9, `plans/PLAN-002.md`).

## Ficheros

| Fichero | Papel |
|---|---|
| `wp-content/plugins/atareao-functionality/src/meta.rs` | Claves de meta, descripción SEO, numeración automática (episodio, temporada, capítulo) |
| `wp-content/plugins/atareao-functionality/src/meta_boxes.rs` | Registro, render y guardado de las 9 cajas |
| `wp-content/plugins/atareao-functionality/src/rest_fields.rs` | Campos REST `metadata`/`seo_description` y fuentes `atareao/podcast`/`atareao/seo` |
| `wp-content/plugins/atareao-functionality/src/test_support.rs` | Mock de `PluginHost` que usan los tests |
| `crates/wprs-sdk/src/extensions.rs` | `HostPostQuery` con `post_status`/`orderby`/`order` |
| `crates/wprs-runtime/src/lib.rs` | `host_query_args` traduce esos campos a query vars |
| `crates/wprs-sdk/src/formatting.rs` | `esc_url_raw` (nuevo wrapper) |

Contrato completo y escenarios: `openspec/changes/atareao-migration/specs/plugin-meta/spec.md`. El comportamiento se extrajo del legacy en `/data/php/atareao.es/wp-content/plugins/atareao-functionality/` (`class-metaboxes.php`, `class-seo.php`, `class-podcast-feed.php`).

## Cómo funciona

`AtareaoFunctionalityPlugin::load` registra, tras `rewrites::register`, las nueve cajas (`meta_boxes::register`) y los campos y bindings (`rest_fields::register`).

### Meta boxes

Un nonce por caja, como el legacy: el `save_post` de cada una verifica **su** nonce y escribe **solo** su clave. Guardas en orden: tipo de post → nonce → `edit_post`.

| id | Tipos | Contexto | Campo → meta |
|---|---|---|---|
| `download_url` | aplicacion, software | normal | `download_url` → `_download_url` |
| `repository_url` | aplicacion, software | normal | `repository_url` → `_repository_url` |
| `version` | aplicacion, software | side | `version` → `_version` |
| `mp3_url` | podcast | normal | `mp3-url` → `mp3-url` |
| `episode_number` | podcast | side | `episode_number` → `number` |
| `season` | podcast | side | `season` → `season` |
| `numero_capitulo` | capitulo | side | `numero_capitulo` → `numero-capitulo` |
| `tutorial_id` | capitulo | side | `tutorial_id` → `tutorial-id` |
| `post_views` | post, podcast, capitulo, tutorial, aplicacion, software | side | solo lectura |

- Las URLs se guardan con `esc_url_raw`; inválida no sobrescribe, vacía borra.
- `episode_number`, `season` y `numero_capitulo` **pre-rellenan** con el automático si la meta está vacía y lo calculan al guardar con el campo vacío:

  - `next_podcast_number`: máximo de los `number` (dígitos) de los podcasts en `publish,private,draft,pending,future`, excluyendo el propio post, + 1.
  - `current_season`: `(año - 2018) + (mes >= 9)`, mínimo 1, en UTC.
  - `next_numero_capitulo`: máximo de `numero-capitulo` de los capítulos del mismo `tutorial-id`, + 1; sin tutorial → 1.
- `tutorial_id` es un `<select>` con los `tutorial` publicados ordenados por título.

### REST (solo lectura)

| Campo | Tipos | Valor |
|---|---|---|
| `metadata` | podcast | `mp3-url`, `number`, `season`, `post_views_count`; omite vacías |
| `seo_description` | post, page y los 5 CPT | primera de `_genesis_description`, `_yoast_wpseo_metadesc`, `rank_math_description`, `_aioseo_description`; si no hay, `""` |

### Block Bindings

`atareao/podcast` expone `mp3-url`, `number`, `season`, `duration`, `anchor-guid`, `post_views_count`; `atareao/seo` expone `description`. El post se resuelve en orden `args.post_id` → `block_context.postId` → `host_current_post_id()`. Meta ausente o vacía, o clave desconocida → `None` (el bloque conserva su texto de reserva).

## Delta de core

`HostPostQuery` gana `post_status`, `orderby` y `order` (todos `Option`, `None` = comportamiento previo). Sin ellos la numeración no contaría borradores ni podría resolver el máximo en una consulta. `wprs_sdk::formatting::esc_url_raw` se añadió para no guardar `&` como `&#038;`.

## Decisiones y divergencias

- **URL inválida no sobrescribe**: el legacy escribía `""`; aquí se conserva el valor previo.
- **Sin fallback al extracto** en `seo_description`: `PluginHost` no expone `post_excerpt`. El legacy sí lo usaba.
- **Sin `all_metadata`**: campo REST duplicado del legacy, sin consumidores.
- **Escritura de meta por REST**: el SDK no expone el campo `meta` de `register_post_meta`; se escribe por el admin.
- **`numero_capitulo` en guardados parciales**: si el campo no llega en el payload, se recalcula igualmente (el legacy solo rellenaba si la meta estaba vacía).
- **Numeración acotada a 500 filas** por consulta (`NUMBERING_SCAN_LIMIT`, `CHAPTER_SCAN_LIMIT`), con `orderby=meta_value_num DESC` para que los máximos numéricos queden dentro. Un `number` con prefijo (`#123`) fuera de la ventana no se recupera.
- **Temporada en UTC**: el legacy usaba la hora local del servidor.
- **Sin `priority`** en las cajas: la API del SDK no lo expone; solo afecta al orden visual.

## Fuera de alcance

Transcripción (`transcript-srt`) y multimedia (`episode-image`, `podcast-chapters`) → `plugin-podcast`. Contador de vistas (AJAX) → analítica. Cajas de herramienta (`page`) → no existen en el legacy. Title/canonical/robots en `<head>` → el tema hace `require_unhooked("wp_head")`; lo resuelve el core o una etapa aparte.

## Cómo probar

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

Los tests del plugin usan `TestCtx` (`src/test_support.rs`): posts en memoria con tipo, estado y meta, nonces y capabilities simulados, y un contador de escrituras para verificar que un guardado rechazado no toca nada. No hay harness con SQLite: la persistencia real en `wp_postmeta` y la respuesta REST completa solo se validan en el binario `wprs` contra una base real.

## Follow-ups

- Escritura de meta por REST (campo `meta`) si el editor de bloques debe guardar sin pasar por el admin.
- `host_get_post_excerpt` para recuperar el fallback del legacy en `seo_description`.
- Render de title/canonical/robots cuando el core ofrezca un punto de extensión seguro en el `<head>`.
