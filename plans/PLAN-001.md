# PLAN-001 — Block Theme atareao-theme (Fase 1)

## Metadata
- **Fecha**: 2026-12-05
- **Rama**: `feature/atareao-theme-block` (base: `development`)
- **Épica**: `atareao-migration` — Fase 1 (Block Theme)
- **Spec**: `openspec/changes/atareao-migration/specs/theme-block/spec.md`
- **Issue**: no disponible — los issues están deshabilitados en el fork `atareao/wprs-atareao`; se usa este plan + el change OpenSpec como tracker.
- **Fuente a migrar**: `/data/php/atareao.es/wp-content/themes/atareao-theme/` (tema clásico PHP en producción).

## Objetivo
Migrar el tema clásico PHP `atareao-theme` a un **Block Theme puro** (sin PHP) para wprs: `theme.json` + templates/parts HTML + patterns + CSS migrado. Debe activarse en wprs y renderizar la home, singles de CPTs, archives, búsqueda y 404 sin código PHP.

## Alcance
### 1.1 Configuración y assets
- T1.1 `theme.json` v3: paleta (primary #2271b1, secondary #135e96, background #ffffff, text #1d2327), tipografía system + fontSizes (small 0.875rem, medium 1rem, large 1.5rem, x-large 2rem), spacing steps 7, layout 720/1200, styles, `customTemplates` (single-tutorial, single-capitulo, single-podcast, single-aplicacion, single-software, page-contact) y `templateParts` (header/footer/sidebar). **Los `name` de customTemplates deben ser slugs de fichero, no títulos con espacios.**
- T1.2 `style.css`: cabecera de tema WordPress + `@import "assets/css/theme.css";`
- T1.3 `assets/css/theme.css`: CSS consolidado migrado del tema PHP (custom properties alineadas con presets de theme.json, grid, utilidades).
- T1.4 `assets/`: imágenes copiadas del tema PHP, `assets/js/theme.js` mínimo (toggle nav móvil, smooth scroll).
- T1.5 `screenshot.png` 1200×900 (generación de imagen) — **diferido**, no bloquea el resto.

### 1.2 Templates (17)
- T1.6 `templates/index.html` — Home: Hero + Query Loop mixto.
- T1.7 `templates/single.html` — fallback single.
- T1.8 `templates/single-tutorial.html` — tutorial + nav capítulos (pattern).
- T1.9 `templates/single-capitulo.html` — capítulo + TOC + prev/next.
- T1.10 `templates/single-podcast.html` — episodio + player + meta.
- T1.11 `templates/single-aplicacion.html` — layout card.
- T1.12 `templates/single-software.html` — detalle software.
- T1.13 `templates/archive-tutorial.html` — grid de tutoriales.
- T1.14 `templates/archive-podcast.html` — archivo + filtro temporada.
- T1.15 `templates/page-contact.html` — formulario de contacto.
- T1.16 `templates/search.html` — resultados de búsqueda.
- T1.17 `templates/404.html` — página 404.

### 1.3 Parts y Patterns
- T1.18 `parts/header.html` — cabecera + navegación.
- T1.19 `parts/footer.html` — pie + widgets.
- T1.20 `parts/sidebar.html` — sidebar.
- T1.21 `patterns/hero-section.json` — hero.
- T1.22 `patterns/post-grid.json` — grid de posts.
- T1.23 `patterns/tutorial-nav.json` — navegación de capítulos.
- T1.24 `patterns/podcast-player.json` — player de episodio.
- T1.25 `patterns/software-card.json` — card app/software.
- T1.26 `patterns/contact-form.json` — formulario contacto.

### 1.4 Validación
- T1.27 Build de wprs con el tema y activación vía CLI.
- T1.28 Render manual: home, singles, archives, search, 404 (status 200 + markup esperado).
- T1.29 Site Editor: templates editables, patterns insertables.
- T1.30 Cambio a TT25 (contenido intacto) y vuelta al tema (funciona).

## Non-Goals
- No `.php` templates. No `functions.php`. No Customizer PHP. Toda la lógica va en el plugin Rust.

## Verificación
- `jq . wp-content/themes/atareao-theme/theme.json` válido.
- Build `cargo build` y activación del tema vía CLI de wprs.
- `GET /`, `GET /tutorial/<slug>/`, `GET /podcast/<slug>/`, `GET /?s=...`, `GET /404-ruta` → 200/404 según corresponda con el markup especificado.
- `cargo test --workspace` sigue verde (no debe afectar al backend).

## Riesgos
- Inconsistencia de la spec en nombres de `customTemplates` (usar slugs de fichero).
- CSS del tema PHP puede depender de PHP/funciones; migrar solo CSS estático.
- Assets pesados: copiar solo los necesarios.
- Bloques custom `atareao/*` (podcast-player, contact-form) dependen de Fase 2; los patterns usarán placeholders hasta entonces.

## Estado
- [x] 1.1 Configuración y assets (T1.5 screenshot diferido)
- [x] 1.2 Templates
- [x] 1.3 Parts y Patterns
- [x] 1.4 Validación (build + activate + home/search/404; Site Editor y switch TT25 manuales pendientes)

## Decisión de empaquetado (2026-12-05)
wprs solo renderiza block themes **compilados** (`Bundled` con `include_str!`); no hay descubrimiento runtime desde `wp-content/themes`. Se eligió la **opción B**: empaquetar `atareao-theme` como `Bundled` (como TT25/24/23). Implicación: editar el tema requiere recompilar el binario. Los patterns pasan a `.html` estático (wprs no ejecuta PHP).
