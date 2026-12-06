# atareao-theme (Block Theme)

## Qué es
Block theme puro (sin PHP) para la migración de atareao.es a wprs: `theme.json` v3 + templates/parts HTML + patterns + CSS migrado del tema clásico PHP. Cubre la Fase 1 de `openspec/changes/atareao-migration`.

## Ficheros
- `wp-content/themes/atareao-theme/theme.json` — paleta, tipografía, layout 720/1200, `customTemplates`, `templateParts`.
- `style.css` — cabecera WP; `assets/css/theme.css` — CSS consolidado; `assets/js/theme.js`; `assets/images/sprite.svg`.
- `parts/{header,footer,sidebar}.html` — template parts.
- `templates/*.html` — 12: index, single, single-{tutorial,capitulo,podcast,aplicacion,software}, archive-{tutorial,podcast}, page-contact, search, 404.
- `patterns/*.html` — 6: hero-section, post-grid, tutorial-nav, podcast-player, software-card, contact-form.
- Empaquetado (Rust): `crates/wprs-theme/src/{bundled,files,patterns}.rs` + `crates/wprs-theme/data/theme-patterns.json`.

## Cómo funciona
wprs **no descubre block themes en runtime**: los renderiza solo si están compilados en `bundled::ALL` (`include_str!` de `theme.json`, templates, parts y patterns). Por eso `atareao-theme` se registra como `Bundled` (opción B):
- `bundled.rs`: `ATAREAO_THEME` (incluye `style_css` y en cola `assets/css/theme.css` vía `ThemeStyle`).
- `files.rs`: `atareao_theme(kind, slug)` embebe los 12 templates + 3 parts; `slugs()` los publica a `get_block_templates`.
- `patterns.rs`: `atareao_theme(slug)` embebe el markup de los 6 patterns; metadatos en `data/theme-patterns.json`.

## Cómo activar
```bash
cargo build -p wprs --bin wprs
cp deploy/wprs.toml.sqlite.example wprs.toml   # ajusta DB
./target/debug/wprs install --config wprs.toml --url http://127.0.0.1:8080 \
  --title "Atareao" --admin-user admin --admin-email you@example.test
./target/debug/wprs wp theme activate atareao-theme --config wprs.toml
./target/debug/wprs serve --config wprs.toml --listen 127.0.0.1:8080
```

## Decisiones
- **Empaquetado B** (compilado) en lugar de descubrimiento runtime: rápido y alineado con TT25, pero **editar el tema exige recompilar**. El contrato "drop-in" de `docs/EXTENSIONS.md` sigue sin cumplirse (posible feature futura: opción A).
- Patterns en `.html`: wprs no ejecuta ni parsea PHP.
- Formulario de contacto y player de podcast usan bloques core como placeholder; los bloques `atareao/*` llegan en Fase 2.

## Follow-ups
- T1.5: `screenshot.png` 1200×900 (generación de imagen); hasta entonces el tema declara `screenshot = ""` para no anunciar una URL que da 404.
- T1.29/T1.30: verificación manual en Site Editor y switch a TT25.
- T1.28: singles/archives de CPTs con contenido de prueba.
- Prev/next y TOC reales de capítulos (Fase 2).
- Descubrimiento runtime de block themes (opción A) si se quiere el drop-in real.
