# Rewrites, permalinks y redirects del plugin `atareao-functionality`

## Qué es

S2.1 de la migración de atareao.es: reproduce el mapa de URLs del WordPress legacy (plugin `atareao-functionality`) sobre el core de WPRS. S2.0 (`crates/wprs-*`) aportó los permalinks, archivos y capacidades de plugin que faltaban; S2.1 es sólo el plugin.

## Mapa de URLs

| Contenido | Single | Archivo |
|---|---|---|
| `tutorial` | `/tutorial/<slug>/` | `/tutoriales/` |
| `capitulo` | `/tutorial/<tutorial_slug>/<slug>/` | — |
| `aplicacion` | `/aplicacion/<slug>/` | `/aplicaciones/` |
| `podcast` | `/podcast/<slug>/` | `/podcast/` |
| `software` | `/software/<slug>/` | `/software/` |

Rutas con redirect 301:

- `/tutorial/<tutorial_slug>/<n>/` → capítulo con `numero-capitulo = n` de ese tutorial.
- `/podcast/<n>/` → episodio con meta `number = n`.
- `/podcast/temporada/<n>/` → archivo `podcast` filtrado por meta `season = n` (200, no redirect).

Verificado contra producción el 2026-12-05.

## Ficheros implicados

- `wp-content/plugins/atareao-functionality/src/rewrites.rs` — registro de tag, reglas, query vars y filtros; `on_request`, `chapter_permalink`.
- `wp-content/plugins/atareao-functionality/src/cpts.rs` — `archive_slug` (`tutoriales`, `aplicaciones`) y `map_meta_cap = true` sólo en `tutorial`.
- `wp-content/plugins/atareao-functionality/src/lib.rs` — `Plugin::load` con `C: AtareaoContext` llama a `rewrites::register`.
- `wp-content/plugins/atareao-functionality/src/test_support.rs` — host de test (los mocks de `wprs-cf`/`wprs-security` son privados de sus crates).
- `wp-content/plugins/atareao-functionality/tests/chapter_single.rs` — `Wp::parse_request` de punta a punta con el registro poblado.
- Core, para contexto: `crates/wprs-query/src/wp.rs` (query vars públicas), `crates/wprs-query/src/wp_rewrite.rs` (reglas, permastructs), `crates/wprs-feeds/src/permalinks.rs`, `crates/wprs-sdk/src/extensions.rs` (`PluginHost`), `crates/wprs-runtime` (consumo del redirect).

## Cómo funciona

1. Al cargar los plugins activos (cada petición), `load` registra:
   - tag `%tutorial_slug%` (`([^/]+)` → `tutorial_slug=`);
   - query vars `tutorial_slug`, `chapter`, `episode_number`, `season`;
   - tres reglas `top`: `^tutorial/([^/]+)/([0-9]+)/?$`, `^podcast/temporada/([0-9]+)/?$`, `^podcast/([0-9]+)/?$`;
   - filtros `request` y `post_type_link`.
2. `parse_request` conserva `tutorial_slug` porque es una query var pública (registrada por el plugin) y convierte la var del CPT (`tutorial=<slug>`) en `post_type` + `name` (el core hace públicas las `query_var` de los CPT viewables, como `register_post_type`).
3. El filtro `request` convierte las rutas numéricas en un `host_redirect(url, 301)`; el runtime lo consume tras `parse_request`, antes de la query principal, así que no se ejecuta la consulta. `season` añade `meta_key`/`meta_value` a las vars y sigue como archivo normal.
4. `post_type_link` sustituye `%tutorial_slug%` en el permalink del capítulo. El padre se resuelve por meta `tutorial-id` y, si falta, por `post_parent`; el padre debe ser de tipo `tutorial`. Si no se resuelve, el tag se deja intacto.

## Configuración / datos

No hay opciones nuevas. El plugin depende de estas meta keys del contenido migrado:

- `tutorial-id` (capítulo → ID del tutorial), con `post_parent` como respaldo;
- `numero-capitulo` (posición del capítulo en su tutorial);
- `number` (número de episodio de podcast);
- `season` (temporada del episodio).

## Cómo habilitar / desplegar

El plugin es un crate compilado dentro del binario `wprs`: activarlo en `active_plugins` exige recompilar `wprs`. No hay ficheros PHP que instalar.

## Decisiones

- **Deltas de core** (ver `openspec/changes/atareao-migration/proposal.md`): `PostTypeDef` con `archive_slug`/`map_meta_cap`; `HostPostSummary.slug`; `PluginHost::host_redirect`/`host_query_posts`; `parse_request` hace públicas las `query_var` de los CPT; los permastructs extra se fusionan de más específico a menos para que el single de `tutorial` no quede tapado por la regla intermedia de `tutorial/%tutorial_slug%/%capitulo%`.
- **Redirects desde el filtro `request`**, no desde `template_redirect`: `Ctx` no conserva las query vars de la query principal, y así el 301 se emite antes de consultar.
- **Slug numérico no servible**: un capítulo o episodio con `post_name` numérico no se redirige; el destino volvería a casar la regla numérica y provocaría un bucle 301.
- **Fallback de capítulo acotado a 200 candidatos** (sólo para filas legadas sin `post_parent`): si el capítulo cae fuera, no hay redirect. El legacy puebla `post_parent`/`tutorial-id`.
- **`number` repetido entre temporadas**: el redirect va al primero por `menu_order, ID`; la URL no codifica temporada.

## Follow-ups

- `get_post_type_archive_feed_link` genera `/podcast/rss2/`; WordPress genera `/podcast/feed/` para el feed por defecto (divergencia documentada en `specs/wprs-permalinks`).
- `wprs-cli` y `wprs-admin` no listan CPT dinámicos; `wprs-xmlrpc::post_type_extra` reporta `has_archive=false` para ellos.
- Sin harness de `Ctx` con SQLite, `host_query_posts` sólo tiene cobertura de su constructor puro y del mock del plugin.
- Si el contenido migrado trae capítulos sin `post_parent`/`tutorial-id` a escala, habría que extender `HostPostQuery` a `meta_query` múltiple en lugar del fallback de 200.

## Tests

- `cargo test -p wprs-plugin-atareao-functionality` — unitarios de `rewrites.rs`/`cpts.rs` con `test_support.rs`, más `tests/chapter_single.rs` (parse_request real).
- `cargo test -p wprs-query` — reglas de archivo/single, query vars públicas, orden de permastructs.
- `cargo test -p wprs-feeds` — permalinks y archivos de CPT.
