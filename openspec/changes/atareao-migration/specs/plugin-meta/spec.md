# Spec: Meta boxes, REST fields y Block Bindings del plugin `atareao-functionality`

## Module

`wp-content/plugins/atareao-functionality/src/` — ficheros nuevos `meta.rs`, `meta_boxes.rs` y `rest_fields.rs`.

## Fuente del contrato

El contrato no se inventa: se extrae del plugin legacy en `/data/php/atareao.es/wp-content/plugins/atareao-functionality/` (`includes/class-metaboxes.php`, `includes/class-podcast-feed.php`, `includes/class-seo.php`) y del tema (`wp-content/themes/atareao-theme/functions.php::atareao_get_seo_description`). Cada clave y cada regla de saneado de esta spec cita su origen. Cuando el puerto se separa del legacy, se marca **Divergencia** con el motivo.

## Contracts

### Claves de meta (verificadas en el legacy)

| Ámbito | Clave | Tipo | Saneado legacy |
|---|---|---|---|
| podcast | `mp3-url` | string | `esc_url_raw` (`class-podcast-feed.php:37`) |
| podcast | `number` | string | `sanitize_text_field`; vacío → siguiente número |
| podcast | `season` | string | `sanitize_text_field`; vacío → temporada actual |
| podcast | `duration` | string | escrito por el feed/import, no por una caja |
| podcast | `anchor-guid` | string | escrito por el mapeador de GUID, no por una caja |
| capitulo | `numero-capitulo` | string | `sanitize_text_field`; vacío → siguiente del tutorial |
| capitulo | `tutorial-id` | string | `sanitize_text_field` |
| aplicacion, software | `_download_url` | string | `esc_url_raw` |
| aplicacion, software | `_repository_url` | string | `esc_url_raw` |
| aplicacion, software | `_version` | string | `sanitize_text_field` |
| post, podcast, capitulo, tutorial, aplicacion, software | `post_views_count` | entero | `max(0, intval)`; lo escribe el contador de vistas |
| post, page y los 5 CPT | `_genesis_description` (SEO) | string | leído, nunca escrito por el plugin |

Las URLs se guardan con `esc_url_raw` (nuevo wrapper en `wprs_sdk::formatting`), no con el `esc_url` de contexto `display`: este último convertiría los `&` de una query string en `&#038;` y corrompería la meta. Ambos comparten la lista de protocolos de WordPress, que no se limita a `http(s)` (admite `ftp`, `mailto`, …; `javascript:` sí se bloquea).

`season` y `number` son las claves que ya usan S2.1 (archivo por temporada y redirect de episodio).

### `src/meta.rs`

```rust
pub const AUDIO_META: &str = "mp3-url";
pub const NUMBER_META: &str = "number";
pub const SEASON_META: &str = "season";
pub const DURATION_META: &str = "duration";
pub const GUID_META: &str = "anchor-guid";
pub const NUMERO_CAPITULO_META: &str = "numero-capitulo";
pub const TUTORIAL_ID_META: &str = "tutorial-id";
pub const DOWNLOAD_URL_META: &str = "_download_url";
pub const REPOSITORY_URL_META: &str = "_repository_url";
pub const VERSION_META: &str = "_version";
pub const POST_VIEWS_META: &str = "post_views_count";

/// Fuentes de la descripción SEO, en el orden del legacy (`SEO::getDescription`).
pub const SEO_DESCRIPTION_METAS: &[&str] = &[
    "_genesis_description",
    "_yoast_wpseo_metadesc",
    "rank_math_description",
    "_aioseo_description",
];

pub const VIEW_TYPES: &[&str] = &["post", "podcast", "capitulo", "tutorial", "aplicacion", "software"];

/// Primera meta no vacía de `SEO_DESCRIPTION_METAS`.
pub fn seo_description<C: AtareaoContext>(cx: &mut C, post_id: i64) -> Option<String>;

/// `max(number)` de los podcasts (sin contar `exclude_id`) + 1.
pub fn next_podcast_number<C: AtareaoContext>(cx: &mut C, exclude_id: i64) -> i64;

/// `max(numero-capitulo)` de los capítulos del tutorial (sin contar `exclude_id`) + 1;
/// `1` si `tutorial_id` está vacío o no hay capítulos.
pub fn next_numero_capitulo<C: AtareaoContext>(cx: &mut C, tutorial_id: &str, exclude_id: i64) -> i64;

/// Temporada para un instante Unix: `(año - 2018) + (mes >= 9 ? 1 : 0)`, mínimo 1.
pub fn season_for_timestamp(timestamp: i64) -> i64;

/// `season_for_timestamp(ahora)`, con `std::time::SystemTime`.
pub fn current_season() -> i64;
```

Semántica de la numeración (fiel al legacy):
- `next_podcast_number`: `host_query_posts` con `post_type = "podcast"`, `meta_key = "number"`, `post_status = Some("publish,private,draft,pending,future")`, `orderby = Some("meta_value_num")`, `order = Some("DESC")`, `limit = 500`. Se descarta el post `exclude_id`; de los restantes se reduce cada `number` a dígitos y se toma el máximo, más 1; sin resultados → `1`. **Divergencia**: el legacy hace `MAX(CAST(REPLACE(meta_value,'#','') AS UNSIGNED))` en SQL sobre todos los posts; aquí el escaneo se acota a 500 filas (el `orderby DESC` mantiene dentro de la ventana los números más altos). El `max()` se calcula sobre los dígitos y no sobre la primera fila porque `meta_value_num` ordena `#123` como `0`. **Divergencia**: `limit` de `HostPostQuery` es un `usize` donde `0` significa 1 post, así que no hay «sin límite».
- `next_numero_capitulo`: `host_query_posts` con `post_type = "capitulo"`, `meta_key = "tutorial-id"`, `meta_value = tutorial_id`, `post_status = Some("publish,private,draft,pending,future")`, `limit = 500`. Se descarta el post `exclude_id` y, para cada resultado restante, se lee `numero-capitulo`, se descartan los no numéricos, y se toma el máximo + 1. El límite de 500 se documenta en el código: un tutorial con más de 500 capítulos no reservaría el siguiente número; el legacy tampoco lo garantiza por encima de su propio `MAX()` si el capítulo está fuera de estado.
- Los valores con `#` u otro prefijo se guardan tal cual se envían; sólo el cálculo los reduce a dígitos.

### Delta de core (necesario para la numeración fiel)

`HostPostQuery` (`crates/wprs-sdk/src/extensions.rs`) gana tres campos opcionales, con `Default`:

```rust
pub post_status: Option<String>, // coma-separado; None = "publish"
pub orderby: Option<String>,     // None = "menu_order ID"
pub order: Option<String>,       // None = "ASC"
```

`host_query_args` (`crates/wprs-runtime/src/lib.rs`) los usa cuando están presentes; el mock del plugin los respeta. Sin `post_status` la numeración ignoraría los borradores (el legacy los cuenta) y sin `orderby`/`order` habría que leer la meta de cientos de posts para hallar el máximo.

### `src/meta_boxes.rs`

```rust
pub fn register<C: AtareaoContext + 'static>(cx: &mut C);
```

Registra **nueve** meta boxes. Cada uno verifica su propio nonce y escribe sólo su campo (como el legacy, que usa un nonce por caja). La API `MetaBoxRegistration` no tiene `priority`: el orden fino del legacy (`high`/`default`) no se reproduce (**Divergencia**: sólo afecta al orden visual).

| `id` | `title` | `post_types` | `context` | Nonce (campo / acción) | Campo → meta |
|---|---|---|---|---|---|
| `download_url` | `URL de Descarga` | `["aplicacion","software"]` | `normal` | `download_url_nonce_field` / `download_url_nonce` | `download_url` → `_download_url` |
| `repository_url` | `Repositorio` | `["aplicacion","software"]` | `normal` | `repository_url_nonce_field` / `repository_url_nonce` | `repository_url` → `_repository_url` |
| `version` | `Versión` | `["aplicacion","software"]` | `side` | `version_nonce_field` / `version_nonce` | `version` → `_version` |
| `mp3_url` | `Audio del Podcast` | `["podcast"]` | `normal` | `mp3_url_nonce_field` / `mp3_url_nonce` | `mp3-url` → `mp3-url` |
| `episode_number` | `Número de Episodio` | `["podcast"]` | `side` | `episode_number_nonce_field` / `episode_number_nonce` | `episode_number` → `number` |
| `season` | `Temporada` | `["podcast"]` | `side` | `season_nonce_field` / `season_nonce` | `season` → `season` |
| `numero_capitulo` | `Número de Capítulo` | `["capitulo"]` | `side` | `numero_capitulo_nonce_field` / `numero_capitulo_nonce` | `numero_capitulo` → `numero-capitulo` |
| `tutorial_id` | `Tutorial` | `["capitulo"]` | `side` | `tutorial_id_nonce_field` / `tutorial_id_nonce` | `tutorial_id` → `tutorial-id` |
| `post_views` | `Vistas` | los 6 de `VIEW_TYPES` | `side` | — (sólo lectura) | — |

Render:
- Nonce: `<input type="hidden" name="<campo>" value="<nonce>" />`, con `host_create_nonce("<acción>")` y `esc_attr`.
- Campo: `<p><label for="<name>">…</label> <input type="text" id="<name>" name="<name>" value="<valor>" /></p>`; el valor actual se lee con `host_get_post_meta` y se escapa con `esc_attr`; la etiqueta con `esc_html`.
- `episode_number`, `season` y `numero_capitulo` **pre-rellenan** el input con el valor automático cuando la meta está vacía, como el legacy: `next_podcast_number(post.id)`, `current_season()` y `next_numero_capitulo(meta tutorial-id, post.id)` respectivamente (en `numero_capitulo`, si no hay tutorial no se pre-rellena).
- `tutorial_id` se renderiza como `<select id="tutorial_id" name="tutorial_id">` con una opción vacía `— Selecciona un tutorial —` y una `<option>` por tutorial publicado, con `value` = ID y texto = título escapado; se obtienen con `host_query_posts(post_type = "tutorial", orderby = Some("title"), order = Some("ASC"), limit = 500)` y se preselecciona la opción cuyo ID coincide con la meta `tutorial-id`.
- `post_views` pinta `<p>Vistas totales: <strong>N</strong></p>` con N = dígitos de `post_views_count` o `0`.

Guardado (callback `save_post` de cada caja):
1. `if post_type no casa con la caja → Ok(())`.
2. Si el nonce de la caja falta o `host_verify_nonce` falla → `Err("invalid nonce")`, sin escribir.
3. Si `host_current_user_can("edit_post")` es falso → `Err("insufficient permissions")`, sin escribir. (**Divergencia**: el legacy usa `current_user_can('edit_post', $post_id)`; `PluginHost` sólo expone la capability sin id. El runtime ya comprueba la capability por post antes de llamar, así que esto es defensa en profundidad.)
4. Escritura:
   - `download_url`/`repository_url`: `esc_url_raw`; si el resultado es vacío y la entrada no lo era → **no se escribe** (el legacy escribiría la cadena vacía; se prefiere conservar el valor previo). Con entrada vacía se escribe `""` y se borra la meta.
   - `version`: `sanitize_text_field`.
   - `mp3-url`: URL `http(s)`; inválida → no se escribe.
   - `episode_number`: valor saneado con `sanitize_text_field`; si el campo está **ausente o vacío** → `next_podcast_number(post_id)`.
   - `season`: si el campo está ausente o vacío → `current_season()`; si no, el valor saneado.
   - `tutorial_id`: `sanitize_text_field`.
   - `numero_capitulo`: si el campo está ausente o vacío → `next_numero_capitulo(tutorial_id, post_id)`, tomando `tutorial_id` del payload y, si falta, de la meta `tutorial-id`; si tampoco hay tutorial → `1`. **Divergencia**: el legacy sólo rellena el automático cuando la meta actual está vacía; aquí se recalcula también si el campo no llega en el payload (el editor de bloques siempre lo envía; en guardados parciales recalcula).
   - Cadena vacía en `download_url`, `repository_url`, `version`, `mp3-url`, `tutorial_id` → escribe cadena vacía (borra el valor).

### `src/rest_fields.rs`

```rust
pub fn register<C: AtareaoContext + 'static>(cx: &mut C);
```

Registra **dos** campos, ambos de sólo lectura (`update_callback: None`), como el legacy:

| `field_name` | `post_types` | Valor |
|---|---|---|
| `metadata` | `["podcast"]` | array con `mp3-url`, `number`, `season`, `post_views_count`; se omiten las claves vacías o ausentes |
| `seo_description` | `post`, `page`, `podcast`, `capitulo`, `tutorial`, `aplicacion`, `software` | `seo_description(post_id)` o `""` |

**Divergencia**: el legacy registra también `all_metadata` con el mismo contenido (duplicado de una refactorización, sin consumidores en el tema ni en el plugin). No se porta; si un cliente externo lo necesita, se añade como alias en una línea.

**Divergencia**: el legacy escribe la meta por el campo `meta` de REST (`register_post_meta` con `show_in_rest`). El SDK no expone esa vía, así que en este puerto la escritura pasa por el meta box del admin. Se anota como hueco conocido.

### Block Bindings (capacidad nueva; el legacy no tiene bindings)

| `name` | `label` | `args.key` admitidos |
|---|---|---|
| `atareao/podcast` | `Atareao Podcast Fields` | `mp3-url`, `number`, `season`, `duration`, `anchor-guid`, `post_views_count` |
| `atareao/seo` | `Atareao SEO Fields` | `description` |

Resolución del post, en orden: `args.post_id` (Int o string numérica) → `block_context.postId` → `host_current_post_id()`. Sin post → `None`.

Devuelve `Some(Value::String)` sólo si la meta existe y no está vacía. `description` usa `seo_description`. Clave desconocida, meta ausente o cadena vacía → `None` (el bloque conserva su texto de reserva).

### `lib.rs`

`load` pasa a: `rewrites::register(cx); meta_boxes::register(cx); rest_fields::register(cx);`. Nuevos `pub mod meta; pub mod meta_boxes; pub mod rest_fields;`.

## Scenarios (BDD)

### Scenario 1: render de una caja de URL
**Given** una `aplicacion` ID 30 con meta `_repository_url="https://github.com/x/y"`
**When** se renderiza el meta box `repository_url`
**Then** el HTML contiene `name="repository_url"` con `value="https://github.com/x/y"` y el nonce `repository_url_nonce_field`

### Scenario 2: el valor se escapa
**Given** un `software` con meta `_version="1.0 <script>"`
**When** se renderiza el meta box `version`
**Then** el `value` contiene `1.0 &lt;script&gt;`

### Scenario 3: guardar audio y versión
**Given** un `podcast` ID 200 y un nonce válido de `mp3_url_nonce`
**When** su `save_post` recibe `mp3-url = "https://cdn/x.mp3"`
**Then** `wp_postmeta` contiene `mp3-url = "https://cdn/x.mp3"`
**And** la meta `number` no se toca

### Scenario 4: URL inválida no sobrescribe
**Given** un `podcast` con `mp3-url = "https://cdn/viejo.mp3"`
**When** su `save_post` recibe `mp3-url = "javascript:alert(1)"`
**Then** `mp3-url` sigue siendo `https://cdn/viejo.mp3`

### Scenario 5: número de episodio automático
**Given** podcasts con `number` 1, 2 y 41 (uno de ellos borrador)
**When** se guarda un podcast nuevo con `episode_number` vacío
**Then** `number = 42`
**And** si el campo trae `"99"`, se guarda `99`

### Scenario 6: temporada automática
**Given** la fecha actual 2026-12-05
**When** se guarda un podcast con `season` vacío
**Then** `season = 9` (`2026 - 2018 + 1`)
**And** con `season = "3"` se guarda `3`

### Scenario 7: número de capítulo automático por tutorial
**Given** el tutorial 42 con capítulos `numero-capitulo` 1, 2 y 3, y otro tutorial con capítulos 1 y 9
**When** se guarda un capítulo del tutorial 42 con `numero_capitulo` vacío y `tutorial_id = "42"`
**Then** `numero-capitulo = 4` (el 9 de otro tutorial no cuenta)
**And** sin `tutorial_id` en el payload ni en la meta → `1`

### Scenario 8: nonce inválido
**Given** un `podcast` y un nonce que no verifica
**When** su `save_post` recibe `mp3-url` válido
**Then** devuelve `Err`
**And** no se escribe ninguna meta

### Scenario 9: sin permisos
**Given** un usuario sin `edit_post`
**When** su `save_post` recibe nonce válido y datos
**Then** devuelve `Err`
**And** no se escribe ninguna meta

### Scenario 10: REST `metadata`
**Given** el podcast del escenario 5 con `mp3-url`, `number`, `season` y `post_views_count = 7`
**When** `GET /wp/v2/podcast/200`
**Then** el body incluye `metadata` con esas cuatro claves
**And** un podcast sin `season` no incluye la clave `season`

### Scenario 11: REST `seo_description`
**Given** un `post` con `_yoast_wpseo_metadesc = "Descripción de Yoast"` y sin `_genesis_description`
**When** `GET /wp/v2/posts/10`
**Then** `seo_description = "Descripción de Yoast"`
**And** sin ninguna de las cuatro metas → `""`

### Scenario 12: binding `atareao/podcast`
**Given** un episodio con `duration = "00:42:10"` y sin `anchor-guid`
**When** un bloque resuelve `key = "duration"`
**Then** devuelve `"00:42:10"`
**When** resuelve `key = "anchor-guid"`
**Then** devuelve `None`

### Scenario 13: binding `atareao/seo`
**Given** un `post` con `_genesis_description = "Hola"`
**When** un bloque resuelve `key = "description"`
**Then** devuelve `"Hola"`
**When** resuelve `key = "meta_title"`
**Then** devuelve `None`

### Scenario 14: registro completo
**Given** `AtareaoFunctionalityPlugin::load`
**Then** hay 9 meta boxes con los ids y tipos de la tabla
**And** hay los campos REST `metadata` y `seo_description`
**And** hay las fuentes `atareao/podcast` y `atareao/seo`

## Error Cases

### Guardado sin la caja
**Given** un guardado cuyo payload no trae el campo de la caja
**When** se ejecuta su `save_post`
**Then** `Ok(())` sin escribir (salvo `episode_number`, `season` y `numero_capitulo`, que rellenan el automático, como el legacy)

### Caja de otro tipo
**Given** un `post` normal
**When** su payload trae `mp3-url`
**Then** la caja `mp3_url` no actúa (sólo `podcast`)

### Meta SEO ausente
**Given** un post sin ninguna de las cuatro metas de descripción
**When** se resuelve `seo_description`
**Then** el campo REST devuelve `""` y el binding `None`

## Non-Goals (explícitos)

- **Meta box de transcripción (`transcript-srt`) y multimedia (`episode-image`, `podcast-chapters`)**: exigen biblioteca de medios, validación de adjuntos y el documento JSON de capítulos; pertenecen a `plugin-podcast`. Se posponen con su contrato.
- **Contador de vistas (AJAX `atareao_track_view`)**: analítica, etapa posterior. Aquí sólo se muestra y se expone `post_views_count`.
- **Meta box de herramienta (`page`)**: el legacy no lo tiene; `plugin-tools` define endpoints y bloques. No se inventa.
- **Título, canonical y robots en el `<head>`**: el legacy delega en *The SEO Framework*; `wprs-theme::template_canvas::render` hace `require_unhooked("wp_head"|"wp_robots")`, así que engancharlos rompe la página. Sólo se lee `seo_description`.
- **Escritura de meta por REST**: el SDK no expone el campo `meta`; se escribe por el admin. Hueco conocido.
- **Backfill de `youtube_url`** y mapeo de `anchor-guid` desde el feed: `plugin-podcast`.
- **Zona horaria de la temporada**: el legacy usa `date()` (hora local del servidor); aquí `current_season()` usa UTC. En un contenedor UTC es idéntico; en otro huso la temporada podría diferir sólo en el cambio de mes de septiembre.
- **Fallback de la descripción al extracto**: el legacy, cuando no hay ninguna de las cuatro metas de descripción, devuelve `post_excerpt`; `PluginHost` no expone el extracto, así que aquí `seo_description` devuelve `""` y el binding `None`. Divergencia consciente.
- **`all_metadata`**: el legacy registra un campo REST duplicado de `metadata`, sin consumidores conocidos; no se porta.

## Tests

- Unitarios con el mock de `test_support.rs`, extendido con `host_post_type`, `host_current_post_id`, respeto de `post_status`/`orderby`/`order` en `host_query_posts`, y contador de escrituras de meta para detectar escrituras no deseadas.
- `meta.rs`: `seo_description` (orden de las cuatro claves y ausencia), `next_podcast_number` (con borrador y con prefijo `#`), `next_numero_capitulo` (por tutorial y aislamiento entre tutoriales), `current_season` (mes antes y después de septiembre).
- `meta_boxes.rs`: render (escape y nonce) y guardado (válido, URL inválida, nonce inválido, sin permisos, automáticos).
- `rest_fields.rs`: `metadata` (claves omitidas si vacías) y `seo_description` (orden de fuentes y `""`).
- Bindings: resolución de post por las tres vías y `None` en clave desconocida o meta vacía.
- Core: `host_query_args` con `post_status`/`orderby`/`order` y el test existente de `HostPostQuery` sigue verde.
