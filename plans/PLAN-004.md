# PLAN-004 — registro de blocks de extensión y assets de atareao/opengist (T3.5–T3.7)

- **Issue:** #13 — «S5: bloque atareao/opengist (T3.5–T3.7)» (abierto)
- **Rama base:** `development` @ `e1e843b` (PR #14 fusionado)
- **Ramas de trabajo:** `feature/blocks-extension-registry` (PR A) y `feature/atareao-opengist-assets` (PR B, sobre A)
- **Change OpenSpec:** `openspec/changes/atareao-migration` (delta `specs/plugin-opengist/spec.md`)
- **Estado:** BORRADOR v2 — decisiones D1/D2/D3 tomadas por el usuario; pendiente de aprobación final de la spec

## 0. Decisiones tomadas

- **D1 (aprobada):** API declarativa `Plugin::assets()` con `ScriptAsset`/`StyleAsset`/`AssetScope`/`for_block`.
- **D2 (aprobada):** highlight.js vendorizado en `blocks/opengist/vendor/highlight.min.js`, colores de token propios en `style.css`.
- **D3 (aprobada, amplía alcance):** portar el registro server-side de block types de extensión en `wprs-blocks`.

## 1. Objetivo

1. Que un plugin compilado pueda declarar block types (`block.json`) y que el registro server-side los conozca (supports, atributos, orden, `render_block`).
2. Que el bloque `atareao/opengist` sea insertable en el editor (manifiesto + script de editor + estilos) y resalte sintaxis en cliente.

## 2. Hallazgos verificados

- **Estáticos:** `/wp-content/*` se sirve desde la raíz del repo (`crates/wprs-runtime/src/server/assets.rs:351-374`); `is_public_extension_asset` (`:138`) permite `/wp-content/plugins/<slug>/blocks/opengist/{block.json,index.js,style.css,view.js}` (solo veta `block.json` en la raíz del plugin y los segmentos `src|target|tests|benches|examples|wprs-cf-json|acf-json|templates|parts|patterns|styles`).
- **Registro:** `wprs-blocks/src/wp_block_type_registry.rs:2` solo registra `core/*` desde `include_str!`; el registro es un `OnceLock<Vec<BlockType>>` con `name: &'static str`, así que los `&'static str` de `include_str!` de un plugin encajan sin tocar lifetimes. Consumidores vía `wprs_blocks::registry::{get_registered, all, block_has_support, registration_order, metadata}` en `wprs-theme` (head, blocks, block_supports) y `wprs-blocks` (hooked).
- **Encolado:** `wp_enqueue_script` exige `AssetsGlobals` (`wprs-scripts/src/functions.rs:439`), no expuesto en `Plugin` ni en `PluginHost` (`wprs-sdk/src/extensions.rs:456-508`). El admin usa su propio registro (`Admin.scripts`/`admin.enqueue_script`, `wprs-admin/src/screens/edit_form_blocks.rs:857`) y **no** encola `editorScript` de tipos registrados. `wp_enqueue_registered_block_scripts_and_styles` está portado solo parcialmente: en tema de bloque con `assets_on_demand` cae en `unsupported` (`wprs-theme/src/classic/head.rs:1386-1399`). Los helpers de handles (`generate_block_asset_handle`, `remove_block_asset_path_prefix`, `register_block_script_handle`, `register_block_style_handle`) ya existen en `wprs-blocks/src/blocks_compat.rs`.
- **Toolchain JS:** no hay `package.json`/bundler/vitest; `Dockerfile:57-58` copia `assets/`. Verificación en Rust.
- **Legacy:** `index.js` sin build (globals `wp.*`), `block.json` apiVersion 3, 279 líneas de `style.css`, **sin** highlight.js. El SSR actual emite `<pre class="atareao-opengist-code"><code>…</code></pre>` sin clase de lenguaje.

## 3. Alcance

### E1 — Registro server-side de block types (PR A)

- `wprs-sdk/src/plugin.rs`: `BlockDef { name, json, dir, dynamic }` + `Plugin::blocks() -> Vec<BlockDef>` (default vacío).
- `wprs-blocks/src/wp_block_type_registry.rs`: `install_extension_blocks(Vec<BlockDef>) -> Result<(), InstallError>`; `BlockType` gana `editor_script_handles`, `editor_style_handles`, `view_script_handles`; parseo de `editorScript`/`editorStyle`/`script`/`viewScript` con `generate_block_asset_handle` y resolución de `dir`; handle suelto (sin `file:`) se conserva. Debe ejecutarse antes de la primera lectura.
- Runtime/CLI: al cargar plugins activos, agregar `blocks()` y llamar `install_extension_blocks`; nombre duplicado o `AlreadyInitialized` = error de arranque explícito.

### E2 — API de assets (PR B)

`Plugin::assets() -> Vec<Asset>` con `ScriptAsset`/`StyleAsset` (`handle`, `src` relativo al plugin, `deps`, `in_footer`, `scope: Front|Editor|Both`, `for_block: Option<&'static str>`), cableada en `wp_enqueue_scripts` (Front|Both, filtro `for_block` sobre el contenido del post) y en `enqueue_block_editor_assets` del admin (Editor|Both). URL = `host_site_url() + /wp-content/plugins/<slug>/<src>`; nunca rutas de disco.

### E3 — Assets del bloque

`wp-content/plugins/atareao-functionality/blocks/opengist/`: `block.json` (apiVersion 3, `editorScript`/`style`/`viewScript` en `file:`), `index.js` (port del legacy sin build, inspector completo, aviso de host no permitido, sin `onclick` inline), `style.css` (port legacy + tokens hljs), `view.js` (delegación de click + highlight), `vendor/highlight.min.js`.

### E4 — Render SSR

`data-filename="…"` escapado en `.atareao-opengist-code-container` (no en `<pre>`/`<code>`: hay tests que comparan esa subcadena).

### E5 — Declaración en el plugin

`AtareaoFunctionalityPlugin::blocks()` con `include_str!("../blocks/opengist/block.json")`, `dir: "blocks/opengist"`, `dynamic: true`; `assets()` con los tres handles (`atareao-opengist-editor-script` scope Editor, `atareao-opengist-style` Both, `atareao-opengist-view-script` Front con `for_block`).

## 4. Estrategia de entrega: dos PRs

- **PR A** (registry): `wprs-sdk` + `wprs-blocks` + cableado de arranque + tests. Sin tocar el plugin. Commit `✨ feat(blocks): registro server-side de block types de extensión`.
- **PR B** (assets): `wprs-sdk` (assets API) + runtime/admin + plugin + docs. Commit `✨ feat(opengist): assets de editor y resaltado en cliente`.
Motivo: el PR A es un cambio de core con su propio riesgo de arranque; el PR B es aditivo y depende de A.

## 5. Tareas TDD

### PR A — `feature/blocks-extension-registry`
- [x] **A1 (RED)** Tests de `BlockDef`/`blocks()`: default vacío, agregación de plugins activos, nombre duplicado → error.
- [x] **A2 (RED)** Tests de `install_extension_blocks`: instalación única, `AlreadyInitialized`, orden core→extensiones, `supports`/`attribute_defaults`/`providesContext`, handles `file:` (`atareao-opengist-*`) vs handle suelto.
- [x] **A3 (GREEN)** Implementar E1 y el cableado de arranque. `cargo test --workspace`.
- [x] **A4** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`.
- [x] **A5** `@rust-reviewer` sobre el diff de A; corregir.
- [x] **A6** PR A a `development`, referencia #13.

A6 completado: commit `3a14b50`, push y PR https://github.com/atareao/wprs-atareao/pull/15 a `development`. `@rust-reviewer` dio APTO tras dos rondas.

### PR B — `feature/atareao-opengist-assets`
Estado: B1–B11 completados (PR B abierto como #16).
- [x] **B1 (RED)** Tests de `Plugin::assets()`: default vacío, `AssetScope` Front/Editor/Both, `for_block` filtra por `<!-- wp:atareao/opengist`, URL compuesta, handles/deps, sin duplicados.
- [x] **B2 (GREEN)** Implementar E2 y cablear `wp_enqueue_scripts` + `enqueue_block_editor_assets`.
- [x] **B3 (RED)** Tests de assets del plugin: existen los 5 ficheros; `block.json` parsea, `name`/`apiVersion`/atributos coinciden con `OpengistAttributes`; `index.js` llama a `registerBlockType('atareao/opengist'`; ningún asset contiene `onclick=`; `style.css` define `.atareao-opengist-code-container`.
- [x] **B4 (GREEN)** Crear assets (port del legacy) + `blocks()`/`assets()` en el plugin.
- [x] **B5** Test de ruta estática con el harness `serve()` de `wprs-runtime/src/server/assets.rs`: 200 + MIME para `block.json`/`index.js`/`style.css`/`view.js`.
- [x] **B6 (RED)** `data-filename` en el render; **(GREEN)** añadirlo.
- [x] **B7 (RED+GREEN)** `view.js`: delegación de expand/collapse sin `onclick`, highlight por extensión con fallback, idempotencia.
- [x] **B8** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- [x] **B9** `@rust-reviewer`; corregir.
- [x] **B10** `docs/opengist-block.md` + `docs/blocks-extension-registry.md`; marcar T3.5–T3.7 en `tasks.md`.
- [x] **B11** PR B a `development` (base A), referencia #13.

## 6. Riesgos

- **Orden de arranque (A):** `install_extension_blocks` antes de la primera lectura del registro. Si el runtime lee el registro durante el boot antes de cargar plugins, el fallo será silencioso (bloque invisible). Mitigación: test de arranque que falle con `AlreadyInitialized` y assert de `get_registered` tras `load_active`.
- **`&'static str`:** `BlockType` guarda `&'static str`; solo funciona con `include_str!` en crates compiladas (no hay block.json leído de disco). Documentarlo: un plugin de terceros no puede declarar bloques sin recompilar.
- **Radio de impacto (A):** el registro lo consumen `wprs-theme` (head, blocks, block_supports, layout, custom_css) y `wprs-blocks` (hooked). Un `supports` mal parseado cambia el HTML de todos los bloques.
- **Encolado (B):** `wp_enqueue_registered_block_scripts_and_styles` sigue incompleto en tema de bloque y el admin no encola `editorScript` registrados; por eso B encola a mano. No "arreglar" esos caminos en este plan.
- **`for_block` y `page_cache`:** verificar que el encolado ocurre antes de construir `<head>` y que no se cachea una página con assets de más o de menos.
- **hljs y `data-theme`:** tokens deben responder a `dark`/`light`/`auto` sin flash; `vendor/` crece ~120 KB en el repo.
- **Trabajo ajeno:** sigue en `git stash` (`admin_pages.rs` + 3 líneas de `lib.rs`). No incluirlo; decidir su destino aparte.
- **Sesión larga:** dos PRs con 4+ crates. Si el contexto pasa de ~150k, cerrar tras el PR A con HANDOFF actualizado.
