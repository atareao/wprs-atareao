# Tasks: atareao-migration

## Phase 0: Fork + Rewrite Rules API (Week 1)

- [ ] **T0.1** Fork wprs to GitHub org, clone local, add upstream remote
- [x] **T0.2** Implement `register_rewrite_rule`/`register_rewrite_tag`/`register_permastruct` in `wprs-sdk/src/extensions.rs`
  - [x] Add methods to `ExtensionContext` trait
  - [x] Implement in `ExtensionRegistry` storing in `RewriteExtras`
  - [x] Unit tests: plugin registers rule, rule matches request
- [x] **T0.3** Expose `RewriteExtras` mutably to plugins in `wprs-runtime/src/lib.rs`
  - [x] Add `rewrite_extras(&mut self) -> &mut RewriteExtras` to `Ctx` or `PluginLoadContext`
  - [x] Pass to `Plugin::load()` via context
  - [x] Integration test: plugin rule + core rule priority
- [x] **T0.4** Run `cargo test --workspace` — all pass
- [x] **T0.5** `cargo clippy -D warnings` — zero warnings (workspace clean: fixed `needless_range_loop` in `wprs-html` and `bool_assert_comparison` in `wprs-sdk`)

## Phase 1: Block Theme atareao-theme (Weeks 2-3)

### 1.1 Theme Structure & Config
- [x] **T1.1** Create `wp-content/themes/atareao-theme/theme.json` with settings/styles/customTemplates/templateParts
- [x] **T1.2** Create `style.css` (header + @import assets/css/theme.css)
- [x] **T1.3** Migrate CSS from PHP theme to `assets/css/theme.css` (custom properties, grid, utilities)
- [x] **T1.4** Copy assets: images, fonts, JS → `assets/`
- [ ] **T1.5** Create `screenshot.png` 1200x900

### 1.2 Templates
- [x] **T1.6** `templates/index.html` — Homepage: Hero + Query Loop (mixed post types)
- [x] **T1.7** `templates/single.html` — Fallback single
- [x] **T1.8** `templates/single-tutorial.html` — Tutorial + navegación capítulos (Pattern)
- [x] **T1.9** `templates/single-capitulo.html` — Capítulo + TOC + prev/next
- [x] **T1.10** `templates/single-podcast.html` — Episodio + player block + meta
- [x] **T1.11** `templates/single-aplicacion.html` — App/Software card layout
- [x] **T1.12** `templates/single-software.html` — Software detail
- [x] **T1.13** `templates/archive-tutorial.html` — Archive tutorial grid
- [x] **T1.14** `templates/archive-podcast.html` — Archive + season filter UI
- [x] **T1.15** `templates/page-contact.html` — Contact form block
- [x] **T1.16** `templates/search.html` — Search results
- [x] **T1.17** `templates/404.html` — 404 page

### 1.3 Template Parts & Patterns
- [x] **T1.18** `parts/header.html` — Site header + navigation
- [x] **T1.19** `parts/footer.html` — Footer + widget areas
- [x] **T1.20** `parts/sidebar.html` — Sidebar
- [x] **T1.21** `patterns/hero-section.json` — Hero pattern
- [x] **T1.22** `patterns/post-grid.json` — Post grid
- [x] **T1.23** `patterns/tutorial-nav.json` — Tutorial navigation
- [x] **T1.24** `patterns/podcast-player.json` — Podcast player
- [x] **T1.25** `patterns/software-card.json` — Software card
- [x] **T1.26** `patterns/contact-form.json` — Contact form

### 1.4 Validation
- [x] **T1.27** Build wprs with theme, activate via CLI
- [ ] **T1.28** Manual test: homepage, singles, archives, search, 404 render
- [ ] **T1.29** Site Editor: templates editable, patterns insertable
- [ ] **T1.30** Switch to TT25 → content intact, switch back → theme works
  - Nota: T1.5 (`screenshot.png` 1200×900) diferido (generación de imagen).
  - Nota: T1.28 validado para home/search/404 (200/200/404) con permalinks planos; singles/archives de CPTs requieren contenido de prueba.
  - Nota: T1.29 (Site Editor) y T1.30 (switch TT25) son comprobaciones manuales en admin, pendientes.
  - Decisión: wprs solo renderiza block themes compilados; `atareao-theme` se empaqueta como `Bundled` (opción B). Editar el tema exige recompilar.

## Phase 0.5: Runtime Content Registry (prerrequisito de Fase 2)

Spec: `specs/wprs-sdk-content-registry/spec.md`

- [x] **T0.6** `PostTypeDef`/`TaxonomyDef` + validación en `wprs-model` (`src/post/defs.rs`)
  - [x] Test: nombre vacío, >20, carácter inválido, `rest_base` inválido
- [x] **T0.7** `Plugin::post_types()`/`taxonomies()` + `PluginRegistry::content_defs()` con dedupe y conflicto con builtins
  - [x] Test: duplicado entre plugins, conflicto con `page`, taxonomía sobre CPT inexistente
- [x] **T0.8** Overlay en `wprs-model::registry` (`install_content`, `all_post_types`, `all_taxonomies`) y migración de los usos de `POST_TYPES`
  - [x] Test: builtin + dinámico conviven; `install_content` dos veces → error
- [x] **T0.9** Overlay en `wprs-rest::type_objects` y `/wp/v2/types` dinámico
  - [x] Test: CPT en `/wp/v2/types`; `show_in_rest = false` no aparece
- [x] **T0.10** Overlay de capacidades en `wprs-auth`
  - [x] Test: `editor` tiene `edit_<plural>` del CPT; `subscriber` no
- [x] **T0.11** Sitemaps/feeds/xmlrpc iteran `all_post_types()`
  - [x] Test: CPT privado no aparece en sitemap
- [x] **T0.12** Instalación en `crates/wprs/src/main.rs` + plugin de prueba con 1 CPT y 1 taxonomía
  - [x] Test de integración: boot → `/wp/v2/types` y caps del CPT declarado
  - [ ] Archivo y permalink reales de los CPTs dinámicos: `PostTypeDef` no los genera; se implementan en **T2.4 (S2)** con rewrite rules/permastructs del plugin
- [x] **T0.13** Regresión completa: `cargo test --workspace` sin editar tests existentes; clippy y fmt limpios

- [ ] **T0.14** (follow-up) Rutas REST de colección e ítem para CPTs dinámicos: `routes::ROUTES` es estático y los handlers se construyen con el post type fijo
  - [ ] Sin esto, `/wp/v2/types` lista el CPT pero `/wp/v2/<rest_base>` responde 404 y los CPTs no son editables desde el editor de bloques

## Phase 2: Plugin Core (Weeks 4-7)

### 2.1 Plugin Scaffold & CPTs
- [x] **T2.1** Create `wp-content/plugins/atareao-functionality/Cargo.toml` + `atareao-functionality.php`
- [x] **T2.2** Implement `lib.rs` with `AtareaoFunctionalityPlugin` + `AtareaoContext`
- [x] **T2.3** `cpts.rs`: Register 5 CPTs (tutorial, capitulo, aplicacion, podcast, software)
  - [ ] Unit test: each CPT registered, REST endpoints exist
- [x] **T2.4** Rewrites, permalinks y redirects (specs `wprs-permalinks`, `wprs-sdk-host-capabilities`, `plugin-rewrites`)
  - [x] **T2.4a** Core `PostTypeDef`: `archive_slug` + `map_meta_cap`, defaults y validación (`ArchiveSlugWithoutArchive`, `DuplicateArchiveSlug`)
  - [x] **T2.4b** Core: propagar `map_meta_cap` a `wprs-auth::install_capability_map`, `wprs-rest::type_objects` y volcados XML-RPC/CLI/admin
  - [x] **T2.4c** Core `wprs-query`: reglas de archivo (`?$`, `page/?n`, feeds) y permastruct de single para CPTs del overlay
  - [x] **T2.4d** Core `wprs-feeds`: `get_post_permalink` con permastruct y `get_post_type_archive_link` para CPTs, con filtros `post_type_link` / `post_type_archive_link`
  - [x] **T2.4e** Core SDK: `PluginHost::host_redirect` + `host_query_posts`, `Ctx.pending_redirect`, consumo tras `parse_request` y en `template_redirect`, `redirect_response_status`
  - [x] **T2.4f** Plugin `rewrites.rs`: tag `%tutorial_slug%`, permastruct de capítulo, reglas de número/temporada, query vars `chapter`/`episode_number`/`season`
  - [x] **T2.4g** Plugin: filtro `request` (301 de capítulo/episodio, `season` → `meta_key`/`meta_value`) y `post_type_link` para `%tutorial_slug%`
  - [x] **T2.4h** Tests: `/tutorial/slug/3/` → 301; `/podcast/temporada/2/` → 200 con `season=2`; `/podcast/42/` → 301; `/tutoriales/` y `/aplicaciones/` → 200 y `get_post_type_archive_link` correcto; `map_meta_cap` sólo en `tutorial`
- [x] **T2.5** `meta.rs` + `meta_boxes.rs`: 9 cajas fieles al legacy (descarga, repositorio, versión, audio, número, temporada, capítulo/tutorial, vistas) con un nonce por caja y numeración automática (`next_podcast_number`, `current_season`, `next_numero_capitulo`)
  - [x] Test: save con nonce válido → escribe sólo su meta
  - [x] Test: URL inválida no sobrescribe; nonce inválido o sin `edit_post` → `Err` sin escrituras
  - [x] Test: `episode_number`/`season`/`numero_capitulo` vacíos → automático (contando borradores, excluyendo el propio post)
- [x] **T2.6** `rest_fields.rs`: campos REST de sólo lectura `metadata` (podcast) y `seo_description` (7 tipos) + Block Bindings `atareao/podcast` y `atareao/seo`
  - [x] Test: `atareao/podcast` resuelve `duration` y devuelve `None` para `anchor-guid` vacío
  - [x] Test: `atareao/seo` resuelve `description` y `None` para clave desconocida
  - [x] Delta de core: `HostPostQuery::{post_status,orderby,order}` en `wprs-sdk` + `host_query_args`

### 2.2 Admin Pages (Config)
- [x] **T2.7** `admin_pages.rs`: Matrix config page, PocketID config, Mastodon config
  - [ ] Test: save settings → stored in wp_options encrypted
  - [ ] Test: settings loaded on plugin load

### 2.3 Integration Tests
- [x] **T2.8** Full plugin load test: all hooks registered, no panics
- [x] **T2.9** `cargo test` — 100% pass
- [x] **T2.10** `cargo clippy -- -D warnings` — clean

## Phase 3: Gutenberg Blocks Rewrite (Weeks 8-9)

### 3.1 Podcast Player Block
- [x] **T3.1** `blocks/podcast-player/block.json` + `index.js` (editor) + `style.css`
- [x] **T3.2** Rust `render_block` filter for server-side render
- [x] **T3.3** Block Bindings: `episodeId` ← `atareao/podcast` → `id`
- [x] **T3.4** Test: editor shows picker, frontend renders `<audio>` with correct src

### 3.2 OpenGist Block
- [x] **T3.5** `blocks/opengist/block.json` + `index.js` + `style.css`
- [x] **T3.6** Client-side render: fetch gist + highlight.js
- [x] **T3.7** Test: gistId + filename → renders code block

### 3.3 Crontab Helper Block
- [x] **T3.8** `blocks/crontab-helper/block.json` + `index.js` (cronstrue) + `editor.css` + `style.css`
- [x] **T3.9** Client-side next-runs calculation
- [x] **T3.10** Test: valid expr → preview next 5 runs; invalid → error

### 3.4 Timestamp Helper Block
- [x] **T3.11** `blocks/timestamp-helper/block.json` + `index.js` + `style.css`
- [x] **T3.12** Client-side multi-format display
- [x] **T3.13** Test: timestamp → shows unix/iso/rfc2822/human

### 3.5 Validation
- [x] **T3.14** All 4 blocks appear in Block Inserter _(registro/contrato verificado; comprobación de UI en WP real → issue #37)_
- [x] **T3.15** Blocks editable in editor, render correctly frontend _(registro/contrato verificado; comprobación de UI en WP real → issue #37)_
- [x] **T3.16** `cargo test` + `cargo clippy` clean

## Phase 4: Integrations (Weeks 10-12)

### 4.1 Matrix Webhook
- [ ] **T4.1** `integrations/matrix.rs`: config struct + `send_notification(post)` _(PARCIAL: MatrixConfig + send_endpoint entregados; falta send_notification(post) de publicación)_
- [ ] **T4.2** Hook `transition_post_status` → send on publish _(PENDIENTE: no existe hook transition_post_status; ver docs/atareao-functionality.md §Follow-ups)_
- [x] **T4.3** Admin page: Matrix config (homeserver, room, token, template)
- [ ] **T4.4** Test: publish post → message in Matrix room (mock HTTP) _(PENDIENTE: los tests Matrix actuales cubren contact-form, no publish→Matrix)_

### 4.2 PocketID OIDC
- [ ] **T4.5** `integrations/pocketid.rs`: OIDC config + `build_auth_url()`
- [ ] **T4.6** Filter `login_message` → add "Login con PocketID" button
- [ ] **T4.7** REST endpoint `/wp-json/atareao/v1/pocketid/callback` (code exchange)
- [ ] **T4.8** Filter `determine_current_user` → auto-login from claims
- [ ] **T4.9** Test: mock PocketID issuer → full login flow creates/logs user

### 4.3 Mastodon Replies
- [ ] **T4.10** `integrations/mastodon.rs`: config + webhook endpoint
- [ ] **T4.11** Webhook: validate signature → create comment (pending)
- [ ] **T4.12** Cron `atareao_mastodon_poll` → poll mentions backup
- [ ] **T4.13** Auto-toot on publish (optional setting)
- [ ] **T4.14** Test: mock ActivityPub Create → comment created

### 4.5 Validation
- [ ] **T4.15** All integrations configurable via admin pages
- [ ] **T4.16** Secrets never in code (wp_options)
- [ ] **T4.17** `cargo test` + `cargo clippy` clean

## Phase 5: Podcast Features (Weeks 13-14)

### 5.1 Meta Extensions
- [ ] **T5.1** `podcast/meta.rs`: `PodcastMeta` struct with transcript, chapters, enclosure_verified
- [ ] **T5.2** Update meta box render/save for new fields

### 5.2 SRT/VTT Upload & Parse
- [ ] **T5.3** `podcast/srt.rs`: `parse_srt()` → `Vec<SrtCue>` + `generate_vtt()`
- [ ] **T5.4** REST endpoint `POST /wp-json/atareao/v1/podcast/{id}/upload-srt`
- [ ] **T5.5** Auto-extract chapters from SRT timestamps
- [ ] **T5.6** Test: upload SRT → meta populated + VTT generated

### 5.3 GUID & Duration
- [ ] **T5.7** `podcast/guid.rs`: `ensure_guid()` + uniqueness validation
- [ ] **T5.8** `podcast/duration.rs`: `parse_duration()` + `format_duration()` + ISO 8601
- [ ] **T5.9** Test: multiple duration formats parse correctly

### 5.4 RSS Feed Podcasting 2.0
- [ ] **T5.10** `podcast/feed.rs`: `export_podcast_feed()` con GUID, duration, transcript, chapters tags
- [ ] **T5.11** REST endpoints: `/feed/podcast/`, `/wp-json/atareao/v1/podcast/{id}/transcript`, `/chapters`
- [ ] **T5.12** Test: feed validates with Cast Feed Validator

### 5.5 Enclosure Verification Cron
- [ ] **T5.13** Cron `atareao_podcast_verify_enclosures` daily HEAD check
- [ ] **T5.14** Admin badge: verified/failed
- [ ] **T5.15** Test: mock HTTP 200/404 → meta updated

## Phase 6: Tools Microsite (Week 15)

### 6.1 REST Endpoints
- [ ] **T6.1** `tools/uuid.rs`: GET `/tools/uuid` (v4/v7)
- [ ] **T6.2** `tools/subnetting.rs`: GET `/tools/subnetting` (IPv4/IPv6)
- [ ] **T6.3** `tools/timestamp.rs`: GET `/tools/timestamp` (multi-format)
- [ ] **T6.4** `tools/yaml_json.rs`: POST `/tools/yaml-json` (bidirectional)
- [ ] **T6.5** `tools/json.rs`: POST `/tools/json` (validate+format)
- [ ] **T6.6** `tools/regex.rs`: GET `/tools/regex` (test pattern)
- [ ] **T6.7** `tools/jwt.rs`: GET `/tools/jwt` (decode)
- [ ] **T6.8** `tools/password.rs`: GET `/tools/password` (generator)
- [ ] **T6.9** `tools/crontab.rs`: GET `/tools/crontab` (explain + next runs)

### 6.2 Blocks for Static Pages
- [ ] **T6.10** 10 blocks `atareao/tool-*` with `render_block` filter
- [ ] **T6.11** Client-side JS for interactivity (copy, calculate, convert)
- [ ] **T6.12** Test: each block renders functional tool in frontend

### 6.3 Validation
- [ ] **T6.13** All endpoints return correct JSON schemas
- [ ] **T6.14** Pages `/tools/*` work with blocks
- [ ] **T6.15** `cargo test` + `cargo clippy` clean

## Phase 7: Deployment & Migration (Weeks 16-17)

### 7.1 Docker & Config
- [ ] **T7.1** Update `Dockerfile` multi-stage with plugin + theme
- [ ] **T7.2** `deploy/wprs.toml.prod.example` production config
- [ ] **T7.3** `docker-compose.yml` (wprs + postgres + caddy/nginx)
- [ ] **T7.4** PostgreSQL init script + migrations

### 7.2 Systemd / VPS
- [ ] **T7.5** systemd unit file with hardening
- [ ] **T7.6** Caddy/NGINX reverse proxy config (TLS auto)

### 7.3 WXR Migration
- [ ] **T7.7** `scripts/migrate-wxr.sh` export from PHP + import to wprs
- [ ] **T7.8** Test migration on staging: verify counts, meta, rewrites
- [ ] **T7.9** Media rsync script

### 7.4 CI/CD
- [ ] **T7.10** `.github/workflows/ci.yml` (build, test, clippy)
- [ ] **T7.11** `.github/workflows/deploy.yml` (staging → prod)
- [ ] **T7.12** Smoke tests in pipeline

### 7.5 Backup & Monitoring
- [ ] **T7.13** `scripts/backup.sh` (DB + media + config)
- [ ] **T7.14** Health endpoint `/wp-json/atareao/v1/tools/health`
- [ ] **T7.15** Log rotation config

## Phase 8: Final Validation (Week 18)

- [ ] **T8.1** Full test suite: `cargo test --workspace` — 100% pass
- [ ] **T8.2** `cargo clippy --workspace -- -D warnings` — zero warnings
- [ ] **T8.3** `cargo fmt --check` — formatted
- [ ] **T8.4** Benchmark: wrk 128 concurrent, 30s — ≥ 2x PHP throughput
- [ ] **T8.5** Security audit: `cargo audit` — no vulnerabilities
- [ ] **T8.6** WXR migration production → staging → verified
- [ ] **T8.7** DNS cutover rehearsal (staging domain)
- [ ] **T8.8** Production deploy + smoke tests
- [ ] **T8.9** Monitor 24h: error rate < 0.1%, p99 < 500ms
- [ ] **T8.10** Documentation: `docs/atareao-migration.md` (arquitectura, ops, troubleshooting)

## Archive
- [ ] **T9.1** `openspec archive atareao-migration` — merge specs to `openspec/specs/`
- [ ] **T9.2** Tag release `v2.0.0-atareao` in fork
- [ ] **T9.3** Create GitHub release with Docker image + migration guide
