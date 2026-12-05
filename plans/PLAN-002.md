# PLAN-002 — Plugin `atareao-functionality` (Fase 2)

## Metadata
- Issue: https://github.com/atareao/wprs-atareao/issues/3
- OpenSpec change: `openspec/changes/atareao-migration` — specs `plugin-core`, `plugin-blocks`, `plugin-podcast`, `plugin-integrations`
- Base: `development` @ `056ec79`
- Estado: en curso
- Doc de feature (al cerrar): `docs/atareao-functionality.md`

## Objetivo
Dotar al sitio atareao.es de su capa de contenido: los 5 CPTs del sitio, las rewrite rules que dan las URLs actuales, las meta boxes/REST fields, y los bloques `atareao/podcast-player` y `atareao/contact-form` (entrega a Matrix).

## Estado verificado (2026-12-05)
- `development` limpio y sincronizado; `cargo test --workspace` 71 suites OK; `clippy -D warnings` y `fmt --check` limpios.
- Fase 0 (Rewrite Rules API) y Fase 1 (`atareao-theme`) fusionadas (PR #1 y #2).
- El change `atareao-migration` ya está en el repo y cubre Fase 0–8; `tasks.md` tiene T2.x (plugin core), T3.x (bloques), T4.x (integraciones), T5.x (podcast) pendientes.
- `openspec/specs/` está vacío: el change todavía no se ha archivado.

## Arquitectura confirmada del repo
- **Plugin = crate del workspace**, no carga en runtime: `wp-content/plugins/<slug>/` con `[package.metadata.wprs]`, implementa `wprs_sdk::Plugin<C>` (`crates/wprs-sdk/src/plugin.rs`: `meta`, `activate`, `deactivate`, `uninstall`, `load`), se añade a `[workspace].members` de `Cargo.toml`, a las deps de `crates/wprs/Cargo.toml` y se registra en `crates/wprs/src/main.rs` con `.register(Arc::new(...))`. Descubrimiento vía `wprs-runtime::discovered_plugins()`. Cambiar código del plugin exige recompilar el binario.
- **CPTs**: `crates/wprs-model/src/post/type_api.rs::register_post_type(ctx, state, post_type, args)`; registro en `crates/wprs-model/src/registry.rs` (`PostType`).
- **Taxonomías**: `crates/wprs-model/src/taxonomy.rs::register_taxonomy`.
- **Bloques**: `crates/wprs-blocks/src/registries.rs::register_block_type` con `render_callback` (ejemplos en `crates/wprs-blocks/src/core_blocks.rs`).
- **Rewrite rules**: `crates/wprs-model/src/wp_rewrite.rs`; tests de referencia en `crates/wprs-query/tests/rewrite_rules.rs`.
- **Plugin de referencia a copiar en estructura**: `wp-content/plugins/wprs-cf/` (`admin_ui.rs`, `integrations.rs`, `meta_box.rs`, `model.rs`, `storage.rs`, `lib.rs`, `wprs-cf.php`).
- **Plantillas ya existentes en el tema**: `templates/single-capitulo.html` y `patterns/tutorial-nav.html` ya consultan `postType: capitulo` y usan `post-navigation-link`; solo necesitan que el CPT exista.

## Etapas (cada una: rama propia desde `development`, PR a `development`, gitmoji)

### S0 — Registro de contenido dinámico en el core (prerrequisito)
Rama: `feature/wprs-content-registry` · Spec: `openspec/changes/atareao-migration/specs/wprs-sdk-content-registry/spec.md`
- **Motivo**: verificado el 2026-12-05 que un plugin no puede registrar CPTs (el registro es `const` y `PostTypeState` no es alcanzable desde `Plugin::load`). Sin S0, el plugin solo podría registrar en un estado no consumido.
- **RED**: defs + validación (`PostTypeDefError`), dedupe (`ContentDefsError`), overlay visible en `post_type()`/`all_post_types()`, `/wp/v2/types`, caps de `editor`, y `install_content` doble → error.
- **GREEN**: `wprs-model/src/post/defs.rs`, overlay en `wprs-model::registry`, `wprs-rest::type_objects`, `wprs-auth::capabilities`, iteración en `wprs-feeds`/`wprs-xmlrpc`, instalación en `crates/wprs/src/main.rs`, y `Plugin::post_types()/taxonomies()` en `wprs-sdk`.
- **REFACTOR**: sustituir los usos de `POST_TYPES` por los helpers; `Box::leak` solo en la instalación (una vez por proceso, documentado).
- **Criterio de salida**: un plugin de prueba con `tutorial`+`tema` visible en `/wp/v2/types`, archive y caps, y `cargo test --workspace` verde **sin editar tests existentes**. Las rutas REST de colección/ítem para CPTs dinámicos quedan como T0.14 (follow-up).
### S1 — Scaffold del plugin + 5 CPTs (T2.1–T2.3)
Rama: `feature/atareao-plugin-core`
- **RED**: tests del crate `wprs-plugin-atareao-functionality` que comprueben, para cada CPT (`tutorial`, `capitulo`, `aplicacion`, `podcast`, `software`): registrado, `show_in_rest`, `rest_base` esperado, `has_archive`, `supports`, rewrite slug y límite de 20 caracteres. Test de doble registro → error.
- **GREEN**: `wp-content/plugins/atareao-functionality/{Cargo.toml, atareao-functionality.php, src/lib.rs, src/context.rs, src/cpts.rs}`; registrar en workspace, en `crates/wprs/Cargo.toml` y en `main.rs`.
- **REFACTOR**: clippy/fmt.
- **Decisiones de auditoría**: `rest_base` singular (`tutorial`, `capitulo`, …) porque el legacy no lo declara y WP usa el nombre del CPT; `capability_type = ("post", "posts")` en los cinco, como el legacy; `supports` completo del legacy en los cinco (`title`, `editor`, `author`, `thumbnail`, `excerpt`, `comments`, `revisions`, `custom-fields`, más `page-attributes` solo en `capitulo`).
- **Desviación — archive slugs**: `PostTypeDef::has_archive` es `bool` y `rewrite_slug` no genera URLs hoy. `/tutoriales/` y `/aplicaciones/` se registran en S2 vía `ExtensionContext`; no se modifica `PostTypeDef` (S0 fusionado).
- Contratos: `openspec/changes/atareao-migration/specs/plugin-core/spec.md` §5 CPTs Registration y §Context Trait.

### S2 — Rewrites y redirects (T2.4)
Rama: `feature/atareao-plugin-rewrites`
- **RED**: escenarios 2, 3, 4 y 8 del spec `plugin-core`: `/tutorial/<slug>/3/` → 301 al capítulo; `/podcast/temporada/2/` → archivo con `season=2`; `/podcast/42/` → 301 al permalink; `%tutorial_slug%` resuelve.
- **GREEN**: `src/rewrites.rs` con tags/rules/redirects.
- **REFACTOR** + verificación de que no hay regex inválidas (error case del spec).
- **Criterio de salida**: además de los escenarios anteriores, `GET /tutoriales/` y `GET /aplicaciones/` responden 200 con su archivo y el link de archivo devuelve esos slugs; revisar `map_meta_cap` (hoy `true` en S0) para que solo `tutorial` lo active, igual que el legacy.

### S3 — Meta boxes + REST fields + Block Bindings (T2.5–T2.6)
Rama: `feature/atareao-plugin-meta`
- **RED**: guardar meta de podcast/SEO persiste en `wp_postmeta`; `podcast_meta` en REST devuelve lo guardado; bindings `atareao/podcast` (duration, guid) y `atareao/seo` (meta_title, description) resuelven; guardar sin permisos falla.
- **GREEN**: `src/meta_boxes.rs`, `src/rest_fields.rs`.
- **REFACTOR**.

### S4 — Bloque `atareao/podcast-player` (T3.1–T3.4)
Rama: `feature/atareao-podcast-player`
- **RED**: render server-side produce `<audio>` con `src` del enclosure y duración formateada; episodio sin enclosure → markup de fallback (no pánico); binding `episodeId` resuelve el post.
- **GREEN**: `blocks/podcast-player/{block.json, index.js, style.css}` + `render_callback` Rust (patrón `wprs-blocks`/`wprs-theme`).
- **REFACTOR**.

### S5 — `atareao/contact-form` + Matrix (T4.1–T4.4)
Rama: `feature/atareao-contact-form`
- **RED**: POST válido → 1 request al homeserver Matrix (mock HTTP) con room/token de `wp_options`; campos vacíos o email inválido → 400 sin request; nonce ausente → rechazo; error HTTP de Matrix → error controlado (sin filtrar el token).
- **GREEN**: `src/integrations/matrix.rs`, `src/blocks/contact_form.rs`, página de admin de configuración (patrón `wprs-cf/src/admin_ui.rs`).
- **REFACTOR**.

### S6 — Validación de fase (T2.8–T2.10, T3.16)
- Carga completa del plugin sin pánicos; `cargo test --workspace`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --all --check`.
- Validación manual con el servidor: archivos de CPT, single, y bloque en una entrada.
- Marcar T2.1–T2.10 y T3.1–T3.4/T4.1–T4.4 en `tasks.md`; escribir `docs/atareao-functionality.md`; renombrar este plan a `PLAN-002-ARCHIVED.md` al cerrar.

## Fuera de alcance
- Migración del contenido real desde WordPress/PHP.
- Bloques `opengist`, `crontab-helper`, `timestamp-helper` (T3.5–T3.13) y podcast avanzado (T5.x).
- Descubrimiento runtime de plugins/temas (opción A de `docs/EXTENSIONS.md`).
- `screenshot.png` del tema (T1.5) y verificación manual del Site Editor (T1.28–T1.30).

## Decisiones
- Una rama y un PR por etapa, para que la auditoría (`@rust-reviewer`) y el rollback sean por unidad.
- Tests unitarios dentro del crate del plugin; integración de rewrite/HTTP en `tests/` del crate.
- Configuración de Matrix en `wp_options` (según spec T2.7); nunca en el repo.
- No tocar el core de wprs salvo que falte una API; si falta, se documenta y se propone delta de spec antes de implementar.

## Riesgos y follow-ups
- **TOC por tutorial**: `patterns/tutorial-nav.html` y `single-capitulo.html` consultan todos los `capitulo`, sin filtrar por el tutorial padre. El índice coherente por tutorial **no está especificado** → requiere delta en `specs/theme-block` o issue aparte antes de implementarlo.
- Recompilar el binario es obligatorio al cambiar el plugin (modelo compilado).
- Follow-ups heredados: `network_admin.rs` fija los 3 temas TT; `theme.js`/`sprite.svg` empaquetados sin cablear; `ver` triplicado.

## Verificación (comandos)
```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
cargo build -p wprs --bin wprs
./target/debug/wprs wp plugin activate atareao-functionality --config wprs.toml
./target/debug/wprs serve --config wprs.toml --listen 127.0.0.1:8099
```

## Definición de Done
- [ ] Los 5 CPTs registrados y accesibles (archivo, single, REST).
- [ ] Rewrite rules del spec resueltas con sus tests.
- [ ] Meta + REST fields + bindings con tests.
- [ ] `podcast-player` renderiza audio real; `contact-form` entrega a Matrix con tests y sin filtrar secretos.
- [ ] Workspace verde (test, clippy, fmt) y auditoría sin bloqueantes.
- [ ] `docs/atareao-functionality.md` escrito y `tasks.md` actualizado.
