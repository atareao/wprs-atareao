# atareao-functionality (plugin)

## Qué es
`atareao-functionality` es el plugin del workspace `wprs` que aporta la capa de contenido de atareao.es: los 5 tipos de contenido del sitio, sus rewrite rules, meta boxes / campos REST y los bloques Gutenberg propios. Es un **crate del workspace** (`wp-content/plugins/atareao-functionality`), no se carga en runtime: se compila dentro del binario `wprs`. Implementa `wprs_sdk::Plugin<C>`.

## Tipos de contenido (CPT)
| Post type | rewrite slug | notas |
|---|---|
| `tutorial` | `tutorial` | archivo `/tutoriales/` |
| `capitulo` | `tutorial/%tutorial_slug%` | cuelga del tutorial: `/tutorial/<tutorial_slug>/<slug>/` |
| `aplicacion` | `aplicacion` | |
| `podcast` | `podcast` | |
| `software` | `software` | |

Registro en `src/cpts.rs` sobre el content registry dinámico del core (S0).

## Bloques Gutenberg
| Bloque | Carpeta |
|---|---|
| `atareao/opengist` | `blocks/opengist/` |
| `atareao/crontab-helper` | `blocks/crontab-helper/` |
| `atareao/timestamp-helper` | `blocks/timestamp-helper/` |
| `atareao/podcast-player` | `blocks/podcast-player/` |
| `atareao/contact-form` | `blocks/contact-form/` |

Registrados en `src/lib.rs` con `include_str!("../blocks/<b>/block.json")`.

## Rewrite rules
`src/rewrites.rs`:
- `/tutorial/<tutorial_slug>/<capitulo_slug>/`
- `/tutorial/<slug>/<n>/` → 301 al capítulo con `numero-capitulo = n`
- `/podcast/<n>/` → 301 al episodio con `number = n`
- `/podcast/temporada/<n>/` filtra el archivo por `season`

## Meta y campos REST
`src/meta.rs` (meta boxes) y `src/rest_fields.rs` (bindings REST). Claves de meta: `mp3-url`, `number`, `season`, `duration`, `anchor-guid`, `numero-capitulo`, `tutorial-id`, `_download_url`, `_repository_url`, `_version`, `post_views_count`.

## Integraciones
- **Matrix** (`src/integrations/matrix.rs`): `MatrixConfig`, `load_config`/`save_config`, `send_endpoint`, `send_contact_message`. Entrega al homeserver los mensajes del formulario de contacto. Opción `wp_options: atareao_matrix_settings`. Además, `send_notification` notifica a Matrix cuando un post transiciona de no-publicado a `publish` (hook `transition_post_status`, prioridad 20), usando `message_template` (por defecto `{title} - {url}`); los updates de posts ya publicados no notifican.
- **PocketID / Mastodon**: solo páginas de admin de configuración (`src/admin_pages.rs`; opciones `atareao_pocketid_settings`, `atareao_mastodon_settings`). La lógica OIDC/ActivityPub es roadmap (T4.5+).

## Formulario de contacto
`src/contact_form.rs` + bloque `atareao/contact-form`. Handler `admin_post[_nopriv]_atareao_contact_form`, nonce (`atareao_contact_nonce`), validación (400), entrega a Matrix (502/500/503) y re-render preservando etiquetas. Campos ocultos: `atareao_contact_require_subject`, `atareao_contact_label_*`.

## Páginas de admin
`src/admin_pages.rs`: `/wp-admin/admin.php?page=atareao-matrix`, `atareao-pocketid`, `atareao-mastodon`.

## Cómo habilitar / desplegar
1. El plugin está en `[workspace].members` y en las deps de `crates/wprs/Cargo.toml`.
2. Se registra en runtime en `crates/wprs/src/main.rs`.
3. Cambiar el plugin exige **recompilar el binario** (modelo compilado).
4. Activar: `./target/debug/wprs wp plugin activate atareao-functionality --config wprs.toml`.
5. Servir: `./target/debug/wprs serve --config wprs.toml --listen 127.0.0.1:8099`.

## Variables y configuración
- `atareao_matrix_settings` (wp_options, autoload off): homeserver, room, token, plantilla.
- `atareao_pocketid_settings`, `atareao_mastodon_settings`: configuración de sus páginas admin.
- Secretos **solo** en `wp_options`, nunca en el repo.

## Decisiones
- Plugin como crate del workspace, sin descubrimiento runtime.
- Configuración en `wp_options` con `autoload=false`.
- S0 (content registry dinámico) como prerrequisito para registrar CPTs desde el plugin.

## Validación (S6)
- `cargo test --workspace`: 92 suites, 955 tests, 0 fallos.
- `cargo clippy --workspace --all-targets -- -D warnings`: limpio.
- `cargo fmt --all --check`: limpio.
- `cargo build -p wprs --bin wprs`: OK.

## Follow-ups
- **T4.1/T4.2/T4.4 implementadas.** Limitación conocida: registrar `transition_post_status` hace que el core `publish_post` devuelva `unsupported` (guard `require_unhooked`), de modo que los posts programados (`future`) vía cron no se publican y se aborta la pasada de cron completa. Seguimiento en el issue de core #42 (relajar el guard o exponer un hook de transición propio). Validar en WP real vía #37.
- T4.5+ PocketID OIDC / Mastodon webhooks: roadmap.
- TOC por tutorial (`tutorial-nav` / `single-capitulo`): requiere delta de spec.
- Nit WYSIWYG (hints/acciones) y comentario de `style.css`.
- Documentar los campos ocultos `atareao_contact_require_subject` / `atareao_contact_label_*`.