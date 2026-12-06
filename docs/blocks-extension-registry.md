# Registro de Bloques de Extensión y Superficie de Assets de Atareao/OpenGist

Este documento consolida la documentación del registro server-side de tipos de bloques de extensión (PR A) y la API declarativa de assets de plugin (PR B), siguiendo las decisiones D1, D2 y D3.

## 📚 Ficheros implicados
*   `crates/wprs-sdk/src/plugin.rs`: Define `BlockDef` y `Plugin::assets()` (incluyendo `ScriptAsset`/`StyleAsset`/`AssetScope`/`Asset`).
*   `crates/wprs-blocks/src/wp_block_type_registry.rs`: Implementa `install_extension_blocks` y la lógica de registro (`BlockType`).
*   `wp-content/plugins/atareao-functionality/blocks/opengist/`: Contiene los assets del bloque (`block.json`, `index.js`, `style.css`, `view.js`, `vendor/highlight.min.js` v11.9.0).
*   `openspec/changes/atareao-migration/specs/plugin-opengist/spec.md`: Contrato de la migración (S6, T3.5-T3.7).

## ⚙️ Cómo funciona

### 1. Registro de Bloques (PR A)
El registro de bloques se realiza mediante `Plugin::blocks() -> Vec<BlockDef>` en el plugin.
*   **`BlockDef`:** Contiene `name` (ej. `"atareao/opengist"`), `json` (contenido de `block.json` como `&'static str`), `dir` (directorio relativo del plugin), `plugin_slug` y `dynamic` (si implementa `render_block`).
*   **Instalación:** `install_extension_blocks(defs)` se llama **una sola vez** durante el arranque del proceso.
*   **Errores:** Maneja `AlreadyInitialized`, `DuplicateName`, `InvalidJson`, `NameMismatch`.
*   **Orden:** El registro es global de proceso; los bloques core se cargan primero, seguidos por las extensiones en el orden de `Plugin::blocks()`.
*   **Limitación:** El registro es estático (`&'static str` de `include_str!`); solo se pueden declarar bloques en crates compiladas, no en plugins de terceros sin recompilar.

### 2. Superficie de Assets (PR B)
El encolado de assets se declara mediante `Plugin::assets() -> Vec<Asset>`:
*   **`Asset`:** Puede ser `ScriptAsset` o `StyleAsset`.
*   **`ScriptAsset`/`StyleAsset`:** Define `handle`, `src` (ruta relativa al plugin), `deps`, `in_footer`, `scope` (`Front`/`Editor`/`Both`) y `for_block` (opcional, para filtrar por contenido del post).
*   **Cableado:**
    *   **Front/Both:** Encolado por `wp_enqueue_scripts` (filtro `for_block` contra contenido del post).
    *   **Editor/Both:** Encolado por `enqueue_block_editor_assets` del admin.
*   **URL:** La URL siempre es compuesta (`host_site_url() + /wp-content/plugins/<slug>/<src>`); **nunca** rutas de disco.
*   **Deduplicación:** Se realiza por `handle`.

## ⚖️ Decisiones Clave (D1/D2/D3)
*   **D1 (API Declarativa):** Uso de `Plugin::assets()` para superar la limitación de `wp_enqueue_scripts` (que exige `AssetsGlobals` no expuesto).
*   **D2 (Highlighting):** Uso de `vendor/highlight.min.js` v11.9.0 y tokens de color definidos en `style.css` (no se vendoriza un tema completo de hljs).
*   **D3 (Alcance):** Portar el registro server-side de block types de extensión (`wprs-blocks`) para que los plugins puedan declarar su metadata (`supports`, `attributes`, `providesContext`) sin tocar el encolado completo.

## 🛡️ Limitaciones y Follow-ups
*   **Encolado Incompleto:** `wp_enqueue_registered_block_scripts_and_styles` sigue incompleto en temas de bloque (`assets_on_demand`) y el admin no encola `editorScript` registrados; el encolado real se gestiona por `Plugin::assets()`.
*   **`for_block`:** El filtro solo funciona si el contenido del post consultado contiene `<!-- wp:<block>`.
*   **Registro Global:** El registro de bloques es global de proceso; activar/desactivar un plugin requiere **reiniciar** el servidor.
*   **`view-script`:** Depende de `highlight` por orden de carga, no por `deps`, debido a la limitación del printer clásico de WPRS.
*   **Seguridad:** `asset_url` nunca publica rutas de disco; la validación SSRF se cubre en `wp_safe_remote_get` y `wp_http_validate_url`.
*   **Follow-up:** Implementar encolado de `editorScript` registrados en el admin y completar la implementación de `wp_enqueue_registered_block_scripts_and_styles` en temas de bloque.