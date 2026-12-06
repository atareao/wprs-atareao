# Change Proposal: atareao-migration

## Metadata
- **ID**: atareao-migration
- **Title**: Migración completa de atareao.es (WordPress PHP) a wprs (Rust CMS nativo)
- **Author**: Lorenzo
- **Date**: 2026-12-05
- **Status**: Draft
- **Target Branch**: main (fork wprs-atareao)

## Contexto

Proyecto actual: **WordPress + PHP** en `/data/php/atareao.es` (producción activa)
- Tema clásico PHP: `atareao-theme` (templates .php, functions.php, template-parts/)
- Plugin: `atareao-functionality` con 5 CPTs + 4 bloques Gutenberg + microsite `/tools/` + integraciones Matrix/PocketID/Mastodon/Valkey
- Infraestructura: Podman quadlets, MariaDB, Valkey, Nginx

Objetivo: **Migrar a wprs (Rust)** — binario único, sin PHP, rendimiento nativo, misma funcionalidad.

## Decisiones Ya Tomadas

| Decisión | Opción Elegida | Razón |
|---|---|---|
| **Estrategia** | Fork privado de wprs + rebase periódico | Control total, upstream improvements via rebase |
| **Tema** | Block Theme (`theme.json` + HTML templates/parts) | Cero Rust, Site Editor nativo, 2-3 semanas vs 6-8 |
| **Bloques Gutenberg** | Reescritura completa (limpiar/optimizar) | Oportunidad de modernizar, quirks legacy |
| **Cache** | wprs in-memory (DB + HTTP) | Single-node suficiente; Valkey solo si escalamos horizontal |
| **Base de datos** | SQLite embebido (dev) / PostgreSQL (prod) | wprs soporta ambos nativamente |

## Alcance (Scope)

### Incluye
1. **Fork wprs + API Rewrite Rules para plugins** — Exponer `register_rewrite_rule` en `wprs-sdk`
2. **Block Theme `atareao-theme`** — `theme.json`, templates, parts, patterns, assets
3. **Plugin Rust `atareao-functionality`** — 5 CPTs, meta fields, rewrite rules custom, redirects, meta boxes, REST fields, admin pages
4. **Bloques Gutenberg reescritos** — podcast-player, opengist, crontab-helper, timestamp-helper
5. **Integraciones** — Matrix webhook, PocketID (OIDC), Mastodon replies, podcast GUID/duration/transcripts/SRT
6. **Microsite `/tools/`** — 10 herramientas como REST endpoints + bloques de render
7. **Despliegue** — Docker multi-stage, systemd, PostgreSQL, migración WXR

### No Incluye (Out of Scope)
- Multisite (no se usa actualmente)
- XML-RPC (legacy, deshabilitado)
- Temas clásicos Rust (block theme cubre todo)
- Valkey/Redis distribuido (fase futura si escala)

## Impacto Técnico

### Cambios en wprs-core (fork privado)
- `crates/wprs-sdk/src/extensions.rs` — Añadir `register_rewrite_rule` a `ExtensionContext`
- `crates/wprs-query/src/rewrite/functions.rs` — Exponer `RewriteExtras` mutably a plugins en `load()`
- `crates/wprs-runtime/src/lib.rs` — Pasar `RewriteExtras` a plugins durante `Plugin::load()`

### Nuevos Crates en `wp-content/`
```
wp-content/
├── themes/
│   └── atareao-theme/          # Block theme (theme.json + HTML, SIN Rust)
└── plugins/
    └── atareao-functionality/  # Crate Rust completo
        ├── Cargo.toml
        ├── atareao-functionality.php  # Metadatos WP Admin
        └── src/
            ├── lib.rs              # Plugin entry point
            ├── cpts.rs             # 5 CPTs registration
            ├── rewrites.rs         # Rewrite rules + redirects
            ├── meta_boxes.rs       # Meta boxes admin
            ├── rest_fields.rs      # REST API fields + Block Bindings
            ├── blocks/             # 4 bloques Gutenberg reescritos
            ├── integrations/       # Matrix, PocketID, Mastodon
            ├── podcast/            # GUID, duration, transcripts, SRT
            ├── tools/              # Microsite /tools/ endpoints
            └── admin_pages.rs      # Config pages wp-admin
```

### Deltas de core descubiertos en S2 (2026-12-05)
- `PostTypeDef` gana `archive_slug: Option<String>` y `map_meta_cap: bool`: el modelo S0 no podía expresar `/tutoriales/` (archivo plural) con single `/tutorial/<slug>/`, ni el `map_meta_cap` que el legacy sólo activa en `tutorial`.
- `wprs-feeds::permalinks`: permalinks y archivos de CPT desde los permastructs del registro, con los filtros `post_type_link` y `post_type_archive_link`. Antes, los CPTs sólo tenían URLs `?post_type=&p=`.
- `wprs-sdk::PluginHost`: `host_redirect(url, status)` y `host_query_posts(HostPostQuery)`, con consumo del redirect pendiente tras `parse_request` y en `template_redirect`. Sin esto un plugin no puede hacer los 301 del legacy.
- Riesgo asociado: son cambios en crates de core en un fork privado; requieren rebase periódico (ya contemplado en la tabla de riesgos).

### Delta de core descubierto en S2.1 (2026-12-05)
- `HostPostSummary` gana `slug: String` (el `post_name`). El filtro `post_type_link` de un capítulo necesita el slug del tutorial padre para sustituir `%tutorial_slug%`; `HostPostSummary` sólo exponía `url`, y parsearla para extraer el slug sería frágil y rompería con permalinks planos.
- `WP::parse_request` (core) hace públicas las `query_var` de los CPT viewable, igual que `register_post_type()` con `add_query_var`. Sin ello las reglas de single de CPT (`tutorial=<slug>`) se descartaban y `/tutorial/<slug>/` daba 404 salvo que el plugin registrara a mano cada var.
- Los permastructs extra (`wprs-query::wp_rewrite`) se fusionan de más específico a menos (más tags primero). Es una divergencia deliberada de WordPress: WP emite también la regla intermedia con tag de un permastruct anidado (`tutorial/%tutorial_slug%/%capitulo%` produce `tutorial/([^/]+)/?$`) y, según el orden de registro, puede tapar el single superficial (`tutorial/([^/]+)/?$` de `tutorial`). Ordenar por especificidad hace el resultado determinista independientemente del orden de registro.

### Delta de core previsto en S3 (2026-12-05)

- `HostPostQuery` gana tres campos opcionales (`post_status`, `orderby`, `order`) que `host_query_args` traduce a query vars cuando están presentes; `None` conserva el comportamiento actual (`publish`, `menu_order ID`, `ASC`). Motivo: la numeración automática del legacy (`class-metaboxes.php::getNextPodcastNumber`/`getNextNumeroCapitulo`) cuenta también borradores, privados y programados, y necesita el máximo de una meta en una sola consulta. Sin estos campos habría que leer la meta de cientos de posts en cada guardado.
- `wprs_sdk::formatting::esc_url_raw` (wrapper de `esc_url_raw` con protocolos por defecto) para que las meta de URL se guarden sin entidades HTML; `esc_url` de contexto display corrompería los `&` de una query string.

## Estimación de Esfuerzo

| Fase | Semanas | Descripción |
|---|---|---|
| 0: Fork + Rewrite Rules API | 1 | PR interno al fork para exponer rewrite rules a plugins |
| 1: Block Theme | 2-3 | theme.json, templates, parts, patterns, CSS/JS migration |
| 2: Plugin Core (CPTs + Rewrites + Meta Boxes) | 3-4 | 5 CPTs, rewrite rules, redirects, meta boxes |
| 3: REST Fields + Block Bindings | 2 | Custom fields en REST, Block Bindings sources |
| 4: Bloques Gutenberg (4) | 2 | Reescritura limpia de 4 bloques |
| 5: Integraciones (Matrix, PocketID, Mastodon) | 3 | Webhooks, OIDC flow, Mastodon API |
| 6: Podcast Features | 2 | GUID, duration, transcripts, SRT upload |
| 7: Microsite `/tools/` | 1 | 10 REST endpoints + bloques render |
| 8: Despliegue + Migración WXR | 2 | Docker, PostgreSQL, import contenido, smoke tests |
| **Total** | **~18-20** | ~4-5 meses a tiempo parcial |

## Riesgos y Mitigación

| Riesgo | Probabilidad | Impacto | Mitigación |
|---|---|---|---|
| Rewrite Rules API no aceptada upstream | Alta | Media | Fork privado mantiene la feature; rebase periódico |
| Block Theme no cubre edge cases del tema clásico | Media | Alta | Spike técnico semana 1: convertir 2 templates complejos |
| PocketID OIDC flow complejo en Rust | Media | Media | Usar crate `openidconnect` + `oauth2`; test early |
| Migración WXR pierde meta fields custom | Baja | Alta | Test import con subset real antes de cutover |
| Rendimiento regex rewrites en Rust | Baja | Media | Benchmarks tempranos vs PHP actual |

## Criterios de Aceptación (Definition of Done)

- [ ] `cargo build --release` compila sin warnings (`clippy -D warnings`)
- [ ] `cargo test` pasa 100% (unit + integration)
- [ ] Block Theme activo en wprs: homepage, single CPTs, archives, search, 404 renderizan correctamente
- [ ] 5 CPTs registrados vía REST API (`/wp/v2/tutorial`, `/wp/v2/capitulo`, etc.)
- [ ] Rewrite rules funcionan: `/tutorial/{slug}/{num}/` → 301 a capítulo, `/podcast/{num}/` → 301 a episodio
- [ ] 4 bloques Gutenberg editables en Block Editor, render correcto frontend
- [ ] Matrix webhook dispara notificación al publicar post
- [ ] PocketID login funciona (OIDC flow completo)
- [ ] Mastodon webhook recibe replies y crea comentarios
- [ ] Podcast: GUID único, duration emitido, transcript/SRT adjuntos
- [ ] `/tools/*` 10 endpoints responden JSON/HTML correctamente
- [ ] WXR import de contenido producción → wprs local: 0 data loss
- [ ] Benchmark: ≥ 2x throughput vs WordPress PHP actual (uncached)
- [ ] Docker image < 100MB, arranque < 3s en cold start

## Próximos Pasos

1. **Aprobación de esta propuesta** → Proceder a especificación detallada (specs/)
2. **Spike técnico Semana 1**: Fork + Rewrite Rules API + 1 CPT + 1 rewrite rule funcionando
3. **Revisión spike** → Confirmar viabilidad antes de invertir en spec completa

---

**¿Aprobar para proceder a fase de especificación (specs/ + tasks.md)?**
