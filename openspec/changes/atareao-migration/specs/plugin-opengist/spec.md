# Spec — plugin-opengist (S5)

## Module

Bloque dinámico `atareao/opengist` del plugin Rust `wprs-atareao`. Render server-side de gists de OpenGist: fetch de archivos del gist, UI terminal con header (Ubuntu dots), toggle expand/colapse, footer, fallback a embed script, validación de hosts permitidos (SSRF) y escapado HTML. El resaltado de sintaxis en cliente (highlight.js) y los assets de editor (`block.json`, `index.js`, `style.css`, `view.js`) se entregan en T3.5–T3.7 (ver «## Editor assets» y S7/S10–S12).

## Fuente del contrato

Migración del plugin legacy `atareao-functionality` (`/data/php/atareao.es/wp-content/plugins/atareao-functionality/`):
- `includes/class-opengist-block.php`: `renderOpengist()`, `fetchGistFiles()`, `renderGistHtml()`, `isServerAllowed()`, `isInternalHost()`, `getAllowedHosts()`.
- Legacy: `render_callback` PHP → wprs usa el filtro `render_block_atareao/opengist`; `wp_safe_remote_get` → el cliente HTTP del workspace (`wprs_http_client::wp_safe_remote_get`, timeout 10s, `redirection: 0`, `limit_response_size` 2 MiB); allowlist desde las opciones `atareao_opengist_server` + `atareao_opengist_allowed_hosts`.

## Contracts

```rust
// wp-content/plugins/atareao-functionality/src/opengist.rs

use serde::{Deserialize, Serialize};

/// Atributos del bloque atareao/opengist.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OpengistAttributes {
    pub server: String,
    pub username: String,
    pub gist_id: String,
    pub file: String,
    /// Tolerante: cualquier valor desconocido (o no string) → `Auto`.
    #[serde(deserialize_with = "de_theme_lenient")]
    pub theme: OpengistTheme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum OpengistTheme {
    #[default]
    Auto,
    Light,
    Dark,
}

/// Archivo de un gist con su contenido raw.
pub struct GistFile {
    pub filename: String,
    pub content: String,
}

/// Host permitido (scheme + host + puerto explícito opcional).
pub struct AllowedHost {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
}

/// Configuración efectiva resuelta (atributos + options + allowlist).
pub struct ResolvedOpengistConfig {
    pub server: String,
    pub username: String,
    pub gist_id: String,
    pub file_filter: String,
    pub theme: OpengistTheme,
    pub allowed_hosts: Vec<AllowedHost>,
}

/// Opciones del sitio relevantes.
pub struct SiteOptions {
    pub atareao_opengist_server: String,
    pub atareao_opengist_username: String,
    pub atareao_opengist_allowed_hosts: String, // raw multiline/CSV
}

/// Resultado del fetch de archivos del gist.
pub enum GistFetchResult {
    Files(Vec<GistFile>),
    /// Host permitido pero el fetch falló: usar embed script.
    EmbedScript { script_url: String, gist_url: String },
    /// Host no permitido / SSRF: placeholder.
    HostNotAllowed,
}

/// Render del bloque server-side.
pub enum OpengistRender {
    Gist { files: Vec<GistFile>, gist_url: String, theme: OpengistTheme },
    Embed { script_url: String, gist_url: String, theme: OpengistTheme },
    Placeholder(String),
}

/// Respuesta HTTP mínima para el fetch.
pub struct GistResponse { pub status: u16, pub body: String }

/// Abstracción de cliente HTTP (producción: `WpGistFetcher`; tests: mock).
pub trait GistFetcher {
    fn get(&mut self, url: &str) -> Option<GistResponse>;
}

pub fn parse_opengist_attributes(raw: &serde_json::Value) -> Result<OpengistAttributes, OpengistError>;

/// El `server` del atributo solo se honra si ya está en la allowlist real;
/// si no (o si es interno), se cae al servidor por defecto de las opciones.
pub fn resolve_opengist_config(attrs: &OpengistAttributes, site: &SiteOptions) -> Result<ResolvedOpengistConfig, OpengistError>;

/// Match exacto de scheme + host normalizado + puerto explícito.
pub fn is_host_allowed(url: &str, allowed: &[AllowedHost]) -> bool;

/// Hosts internos/reservados: localhost, loopback IPv4/IPv6, `::`, RFC1918,
/// RFC6598, link-local/metadata, multicast, rangos reservados de documentación
/// y transición IPv6. Acepta hosts entre corchetes.
pub fn is_internal_host(host: &str) -> bool;

pub fn build_gist_url(server: &str, username: &str, gist_id: &str) -> String;
pub fn extract_gist_filenames(js: &str) -> Vec<String>;

/// Orquestación de las dos pasadas con un `GistFetcher` inyectable.
pub fn fetch_gist_files_with<F: GistFetcher>(config: &ResolvedOpengistConfig, fetcher: &mut F) -> GistFetchResult;

/// Fetcher de producción sobre `wp_safe_remote_get`.
pub struct WpGistFetcher<'a, C> { /* cx */ }

pub fn render_opengist_html(render: &OpengistRender) -> String;

/// Pipeline completo: php attrs → parse → resolve → fetch → render.
pub fn render_opengist_block<F: GistFetcher>(attrs: &serde_json::Value, site: &SiteOptions, fetcher: &mut F) -> String;

/// Registra `add_filter_dynamic("render_block_atareao/opengist", 10, 3, …)`.
pub fn register_opengist_render_callback<C: AtareaoContext + 'static>(cx: &mut C);

pub enum OpengistError {
    InvalidAttributes(String),
    MissingConfig(String),
    HostNotAllowed(String),
    InternalHost(String),
}
```

`AtareaoContext` (`src/context.rs`) exige `WprsCfContext + WprsSecurityContext + wprs_http_client::HttpContext`.

## Editor assets (T3.5–T3.7)

Entrega de T3.5–T3.7: el bloque debe ser insertable en el editor y resaltar sintaxis en cliente. El render SSR de S5 no cambia de contrato salvo el atributo `data-filename` descrito en S11.

### Ubicación y servicio

Los ficheros viven en `wp-content/plugins/atareao-functionality/blocks/opengist/` y se sirven como `/wp-content/plugins/atareao-functionality/blocks/opengist/<fichero>`. `is_public_extension_asset` (`crates/wprs-runtime/src/server/assets.rs`) ya los considera públicos: `block.json` solo se bloquea en la raíz del plugin, y los segmentos vetados (`src`, `tests`, `templates`, `parts`, `patterns`, `styles`, …) no aparecen en esta ruta.

### Superficie de encolado (SDK)

Ningún plugin puede encolar assets hoy: `wp_enqueue_script` exige `AssetsGlobals` y ni `Plugin` ni `PluginHost` lo exponen. Se añade una superficie declarativa en `crates/wprs-sdk/src/plugin.rs`:

```rust
pub struct ScriptAsset {
    pub handle: &'static str,
    /// Ruta relativa al directorio del plugin; se publica bajo /wp-content/plugins/<slug>/<src>.
    pub src: &'static str,
    pub deps: &'static [&'static str],
    pub in_footer: bool,
    pub scope: AssetScope,
    /// Con Some(block) solo se encola si el contenido del post consultado contiene `<!-- wp:<block>`.
    pub for_block: Option<&'static str>,
}

pub struct StyleAsset {
    pub handle: &'static str,
    pub src: &'static str,
    pub deps: &'static [&'static str],
    pub scope: AssetScope,
    pub for_block: Option<&'static str>,
}

pub enum AssetScope { Front, Editor, Both }

pub enum Asset { Script(ScriptAsset), Style(StyleAsset) }

trait Plugin<C> {
    fn assets(&self) -> Vec<Asset> { Vec::new() }
}
```

Cableado:
- `wp_enqueue_scripts` encola los `Front|Both`, filtrando por `for_block` contra el contenido del post consultado.
- `enqueue_block_editor_assets` del admin encola los `Editor|Both` en el registro del admin (`Admin.scripts`/`Admin.styles`).
- La URL se compone con `host_site_url()` + ruta relativa; nunca se publican rutas absolutas de disco.

### block.json

```json
{
  "$schema": "https://schemas.wp.org/trunk/block.json",
  "apiVersion": 3,
  "name": "atareao/opengist",
  "title": "OpenGist",
  "category": "embed",
  "icon": "editor-code",
  "description": "Embed un gist de OpenGist",
  "keywords": ["gist", "opengist", "code", "embed"],
  "version": "1.0.0",
  "textdomain": "atareao-functionality",
  "supports": {
    "html": false,
    "align": ["wide", "full"],
    "spacing": { "margin": true, "padding": true },
    "color": { "background": true, "text": true }
  },
  "attributes": {
    "server": { "type": "string", "default": "" },
    "username": { "type": "string", "default": "" },
    "gistId": { "type": "string", "default": "" },
    "file": { "type": "string", "default": "" },
    "theme": { "type": "string", "enum": ["auto", "light", "dark"], "default": "auto" }
  },
  "editorScript": "file:./index.js",
  "style": "file:./style.css",
  "viewScript": "file:./view.js"
}
```

Handles resultantes (convención `generate_block_asset_handle`): `atareao-opengist-editor-script`, `atareao-opengist-style`, `atareao-opengist-view-script`.

### Registro server-side de block types de extensión (S6)

`crates/wprs-blocks/src/wp_block_type_registry.rs` solo registra hoy los `core/*` compilados con `include_str!` («Plugin and theme block registration is not ported yet»). Se porta la parte que necesita un plugin: **registro de metadata**, no el encolado completo (ver limitación más abajo).

```rust
// crates/wprs-block-defs/src/lib.rs  (reexportado como `wprs_model::block_defs::BlockDef` y `wprs_sdk::BlockDef`)
/// Bloque declarado por un plugin compilado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockDef {
    /// `name` del block.json (p. ej. "atareao/opengist").
    pub name: &'static str,
    /// Contenido íntegro del block.json (`include_str!`).
    pub json: &'static str,
    /// Directorio del bloque relativo al plugin (`"blocks/opengist"`), para
    /// resolver `file:./…` de editorScript/style/viewScript/editorStyle.
    pub dir: &'static str,
    /// Slug del plugin propietario (`"atareao-functionality"`), NO el namespace
    /// del bloque: es el directorio servido bajo `/wp-content/plugins/`.
    /// `block_defs_active` lo sobrescribe con `PluginMeta::slug`.
    pub plugin_slug: String,
    /// true si el plugin registra un `render_block_<name>`.
    pub dynamic: bool,
}

trait Plugin<C> {
    fn blocks(&self) -> Vec<BlockDef> { Vec::new() }
}

// crates/wprs-blocks/src/wp_block_type_registry.rs
pub enum InstallError {
    AlreadyInitialized,
    DuplicateName(String),
    InvalidJson { block: &'static str },
    NameMismatch { def: &'static str },
}
// Implementa `Display` + `std::error::Error`.

/// Instala los bloques de las extensiones activas. Debe llamarse una sola vez,
/// antes de la primera lectura del registro. Un `defs` vacío no consume el slot;
/// una segunda instalación no vacía devuelve `AlreadyInitialized`.
pub fn install_extension_blocks(defs: Vec<BlockDef>) -> Result<(), InstallError>;
pub fn is_installed() -> bool;

pub struct BlockType {
    pub name: &'static str,
    pub supports: PhpArray,
    pub dynamic: bool,
    pub style_handles: Vec<String>,
    /// block.json `script`: front **y** editor.
    pub script_handles: Vec<String>,
    /// block.json `viewScript`: solo front.
    pub view_script_handles: Vec<String>,
    pub editor_style_handles: Vec<String>,
    pub editor_script_handles: Vec<String>,
    pub provides_context: Vec<(String, String)>,
    pub attribute_defaults: PhpArray,
    pub selectors: serde_json::Map<String, serde_json::Value>,
    /// Directorio del bloque relativo al plugin ("" para core).
    pub dir: &'static str,
    /// Slug del plugin propietario ("" para core).
    pub plugin_slug: String,
}
```

`BlockDef` vive en la crate hoja `wprs-block-defs` y se reexporta desde `wprs-model::block_defs` y `wprs_sdk::BlockDef`: `wprs-blocks → wprs-model` cierra ciclo (`wprs-model → wprs-formatting → wprs-blocks`), y el objetivo de capas es que el SDK no dependa del motor de bloques. `PluginRegistry::block_defs_active` llama a `blocks()` con aislamiento de pánicos (`run_isolated`, fase `"blocks"`) y sobrescribe `plugin_slug` con `PluginMeta::slug`.

Reglas:
- `handle` de cada `file:./x.js` = `generate_block_asset_handle(name, field)` (`atareao-opengist-editor-script`, `-style`, `-view-script`, `-editor-style`), resolviendo `dir` para la ruta publicada `/wp-content/plugins/<slug>/<dir>/<fichero>`.
- Un `style`/`script` sin prefijo `file:` se toma como handle ya registrado (semántica WP de `register_block_script_handle`), sin resolver ruta.
- `supports`, `attribute_defaults`, `providesContext`, `selectors` y `dynamic` siguen el mismo parseo que los core.
- `install_extension_blocks` debe ejecutarse durante el arranque, antes de cualquier render; el orden del registro pasa a ser core (en su orden) + extensiones (en el orden de `blocks()`).
- `metadata(name)` y `get_registered(name)` devuelven también los bloques de extensión.
- `def.name` debe coincidir con el `name` del `block.json`; si no, `NameMismatch`. Un JSON ilegible es `InvalidJson`, nunca un panic.
- Las lecturas del registro (`all`, `get_registered`, `metadata`, `registration_order`) derivan de una única vista: core antes de instalar, core+extensiones después, sin locks en el camino caliente.
- El registro es global de proceso: en multisite con plugins por sitio, los bloques del primer sitio servido se aplican a todos.

Limitación aceptada (no se porta aquí): `wp_enqueue_registered_block_scripts_and_styles` sigue parcialmente sin implementar (`crates/wprs-theme/src/classic/head.rs` devuelve `unsupported` en temas de bloque con `assets_on_demand`) y el admin no encola los `editorScript` de tipos registrados (`crates/wprs-admin/src/screens/edit_form_blocks.rs`). Por eso el encolado real de los assets del bloque va por la superficie `Plugin::assets()` de la sección anterior, y la metadata registrada se usa para `supports`/atributos/orden/`render_block`, no para encolar.

### index.js (editor)

- Sin build: globals `wp.*` (`wp.blocks`, `wp.blockEditor`, `wp.components`, `wp.i18n`, `wp.element`, `wp.data`), igual que el legacy.
- `registerBlockType('atareao/opengist', …)` con `attributes` del `block.json` (no se declara un `save` con HTML: bloque dinámico, `save: () => null`).
- Inspector: `server`, `username`, `gistId`, `file`, `theme` (`auto|light|dark`), con placeholders de las opciones del sitio (`atareao_opengist_server`, `atareao_opengist_username`).
- Aviso en el inspector cuando el host efectivo no está en la allowlist (`atareao_opengist_allowed_hosts`) o es interno.
- Sin `onclick` inline en el markup que genere el editor.

### view.js (cliente)

- Delegación de eventos (`click` sobre el contenedor) para expandir/colapsar, sustituyendo el `onclick` inline del SSR (deuda de CSP eliminada). No reescribe el estado `expanded` si el bloque no existe en la página.
- Resaltado: lee `data-filename` del `.atareao-opengist-code-container`, mapea extensión → lenguaje (`sh`/`bash`, `zsh`, `rs`, `toml`, `py`, `js`/`mjs`, `ts`, `json`, `md`, `yaml`/`yml`, `html`, `css`, `sql`, `php`, `ini`, `diff`) y cae a detección automática si no hay match. Idempotente: no re-resalta un `<code>` ya marcado.
- highlight.js se sirve como asset local vendorizado en `blocks/opengist/vendor/highlight.min.js`; los colores de token viven en `style.css` (no se vendoriza un tema completo de hljs), respondiendo a `[data-theme="dark"]`, `[data-theme="light"]` y `auto`.

### style.css

Port del legacy de las clases `.atareao-opengist*` (contenedor, fichero, header con dots, toggle, filename, code-container con degradado, code, footer), más los tokens de resaltado. Sin dependencias externas.

## Scenarios (BDD) — editor assets

### S7 — El bloque es insertable en el editor
- Given el editor de bloques del admin (`enqueue_block_editor_assets` emitido)
- When un `Plugin` declara `ScriptAsset{handle: "atareao-opengist-editor-script", src: "blocks/opengist/index.js", deps: [wp-blocks, wp-block-editor, wp-components, wp-i18n, wp-element, wp-data], scope: Editor, for_block: Some("atareao/opengist")}` y el `StyleAsset` correspondiente
- Then el editor encola ambos handles con URL `host_site_url() + /wp-content/plugins/atareao-functionality/blocks/opengist/index.js|style.css`
- And el encolado no depende de que el post contenga el bloque (el editor debe poder insertarlo).

### S10 — Encolado condicional en el front-end
- Given un asset con `scope: Front` y `for_block: Some("atareao/opengist")`
- When se sirve un post cuyo contenido contiene `<!-- wp:atareao/opengist`
- Then se encola; si el contenido no lo contiene, no se encola.
- And un asset con `for_block: None` se encola siempre en su scope.

### S11 — `data-filename` en el render SSR
- Given un gist con el fichero `script.sh`
- When `render_opengist_html(OpengistRender::Gist{…})`
- Then el contenedor es `<div class="atareao-opengist-code-container" data-filename="script.sh">`
- And `<pre class="atareao-opengist-code"><code>` no cambia (los tests de S5 que comparan esa subcadena siguen pasando)
- And el nombre va escapado como cualquier otro texto.

### S12 — Toggle sin `onclick` inline
- Given el HTML SSR de S1
- Then no contiene `onclick=`
- And `view.js` engancha el toggle por delegación y mantiene el texto Expand/Collapse (i18n sigue como deuda).

### S13 — Los assets se sirven
- Given `GET /wp-content/plugins/atareao-functionality/blocks/opengist/block.json|index.js|style.css|view.js`
- Then 200 con `application/json`, `application/javascript` y `text/css` respectivamente
- And el `block.json` servido declara `name: "atareao/opengist"`, `apiVersion: 3` y los cinco atributos.

### S14 — Registro de un block type de extensión
- Given un `BlockDef { name: "atareao/opengist", json: <block.json de S13>, dir: "blocks/opengist", dynamic: true }`
- When `install_extension_blocks` se ejecuta antes de la primera lectura
- Then `get_registered("atareao/opengist")` devuelve un `BlockType` con `supports` de `block.json`, `dynamic: true`, `attribute_defaults` (incluido `theme: "auto"`) y los handles `atareao-opengist-editor-script`, `atareao-opengist-style`, `atareao-opengist-view-script`
- And `registration_order()` coloca los core primero y el bloque del plugin al final.

### S15 — Doble instalación y handles registrados
- Given el registro ya inicializado
- When `install_extension_blocks` se llama otra vez
- Then devuelve `InstallError::AlreadyInitialized` y el registro no cambia.
- And un `style` declarado como handle suelto (sin `file:`) no se resuelve a ruta y conserva el handle tal cual.
- And un `block.json` con `supports.align` y `supports.html:false` hace que `block_has_support(_, ["align"], false)` sea `true` y `html` `false`.

## Scenarios (BDD)

### S1 — Render gist con múltiples archivos
- Given una config resuelta con server=`https://gist.atareao.es`, username=`atareao`, gist_id=`abc123`, file_filter vacío
- And el fetch devuelve `Files([script.sh, README.md])`
- When `render_opengist_html(OpengistRender::Gist{...})`
- Then el HTML contiene `.atareao-opengist` con dos `.atareao-opengist-file`
- And cada archivo tiene header (3 dots, toggle, enlace al gist), `<pre><code>` con contenido escapado y footer
- And `data-theme="auto"` en el contenedor raíz.

### S2 — Filtro de archivo único
- Given `file_filter="script.sh"` y un gist con 3 archivos
- When `fetch_gist_files_with` ejecuta
- Then solo se pide y renderiza `script.sh`; los demás no generan petición raw.

### S3 — Fallback embed script (host permitido, fetch falla)
- Given host permitido y el `.js` responde 404/timeout/301 o no lista archivos
- When `fetch_gist_files_with` ejecuta
- Then devuelve `EmbedScript { script_url: "<gist_url>.js", gist_url }` y no se hace ninguna petición raw
- And `render_opengist_html` genera `<div class="atareao-opengist"><script src="…"></script><noscript><a href="…">Ver gist en OpenGist</a></noscript></div>`.

### S4 — Config incompleta → placeholder
- Given `username` vacío (sin valor por defecto) o `gist_id` vacío, o el servidor efectivo sin scheme http(s)/host
- When `resolve_opengist_config` ejecuta
- Then devuelve `MissingConfig`/`InvalidAttributes`
- And el pipeline renderiza `.atareao-opengist-placeholder` con "Configuración de OpenGist incompleta. Revisa el servidor, usuario e ID del gist."

### S5 — Host no permitido (SSRF protection)
- Given `server="http://169.254.169.254"` o `server="http://localhost:8080"` o `server="http://[::1]"`
- Then `is_internal_host` → `true` para todas (incluye IPv6 entre corchetes) e `is_host_allowed` → `false`
- And, por paridad con el legacy, ese `server` de atributo **no** produce placeholder: se ignora y se usa el servidor por defecto de las opciones
- And el placeholder "El servidor de OpenGist configurado no está permitido." aparece solo cuando el servidor **efectivo** (el de las opciones) es interno o no está en la allowlist.

### S6 — Allowlist y puertos
- Given `atareao_opengist_server="https://gist.atareao.es"` y `atareao_opengist_allowed_hosts="gist.example.com, https://gist.otro.com:8443"`
- When `resolve_opengist_config` construye la allowlist
- Then contiene **solo** esas entradas: `{https, gist.atareao.es, None}`, `{https, gist.example.com, None}`, `{https, gist.otro.com, Some(8443)}`
- And el atributo `server="https://gist.example.com"` se honra; uno no listado cae al servidor por defecto
- And el puerto coincide de forma **exacta**: una entrada sin puerto no casa con `:8443`, y `:443` explícito no equivale a ausencia de puerto.

### S8 — Theme attribute en render
- Given `theme` Dark/Light/Auto
- Then el contenedor raíz lleva `data-theme="dark"|"light"|"auto"`.
- And un `theme` desconocido en los atributos (p. ej. `"solarized"`, `null`, número) se resuelve a `auto` sin romper el render.

### S9 — Atributos camelCase ↔ snake_case
- Given `{"gistId": "abc", "file": "test.sh"}`
- Then `OpengistAttributes { gist_id: "abc", file: "test.sh", .. }`.

## Error Cases

- `gist_id` vacío o `username` vacío sin default → placeholder "Configuración de OpenGist incompleta…".
- Servidor efectivo sin scheme o con scheme distinto de http/https → placeholder.
- `server` de atributo interno o no allowlisted → se ignora (fallback al servidor por defecto), sin placeholder.
- Servidor efectivo interno (localhost, 127.0.0.1, 169.254.169.254, ::1, RFC1918, RFC6598, reservados) o no allowlisted → placeholder "El servidor de OpenGist configurado no está permitido.".
- Fetch `.js` timeout/non-200/301 o sin nombres → `EmbedScript`.
- Fetch raw timeout/non-200 → archivo omitido (no rompe los demás); si fallan todos → `EmbedScript`.
- Nombre de archivo inseguro (`""`, `.`, `..`, `/`, `\`, control) → se descarta antes de construir la URL raw.
- Contenido raw vacío → `<pre><code></code></pre>`.
- Escapado HTML de `<`, `>`, `&`, `"`, `'` en contenido, nombres y URLs.
- Respuesta mayor de 2 MiB → truncada por `limit_response_size`; bytes no UTF-8 → U+FFFD.

## Non-Goals (explícitos)

- No se completa `wp_enqueue_registered_block_scripts_and_styles`: los temas de bloque con `assets_on_demand` siguen sin encolar por metadata, y el admin no encola `editorScript` registrados; los assets los encola `Plugin::assets()`.
- No se añade endpoint REST nuevo (se reutilizan las opciones existentes).
- No se persiste nada (sin harness SQLite).
- No Block Bindings para este bloque.
- No se añade caché de respuestas: cada render hace fetch (igual que el legacy).

## Tests

- `parse_opengist_attributes`: camelCase → snake_case, defaults, theme tolerante (desconocido/`null`/número → auto; `"DARK"`/`" light "` mapean bien).
- `resolve_opengist_config`: merge de allowlist solo desde opciones, fallback de `attrs.server` no allowlisted, rechazo de servidor por defecto interno, override allowlisted (S6).
- `is_internal_host` / `is_host_allowed`: matriz IPv4/IPv6 (incluye corchetes, punto final, IPv4-mapped, NAT64, 6to4, Teredo, documentación), puertos exactos, `explicit_port` con IPv6 y barra invertida.
- `fetch_gist_files_with` con `GistFetcher` mock: éxito multi-archivo, filtro con y sin match, 404/301/error de red/sin nombres/todos los raw fallan → embed, host bloqueado sin peticiones, nombres `..`/`a/b` omitidos, `gist_id` con `/ ? #` codificado.
- `render_opengist_html`: Gist/Embed/Placeholder, `data-theme`, `id`, toggles, escapado y contenido vacío.
- `render_opengist_block`: pipeline completo y mapeo de errores a placeholder.
- `register_opengist_render_callback`: `has_filter` + integración real del filtro con `pre_http_request` falseado (nota: `pre_http_request` corta antes de `wp_http_validate_url`; la capa SSRF se cubre en los tests de allowlist).
- `WpGistFetcher`: sustitución de bytes no UTF-8 por U+FFFD.
- `assets()` en `wprs-sdk`: default vacío; `AssetScope` Front/Editor/Both; `for_block` filtra por contenido (`<!-- wp:atareao/opengist`); URL compuesta como `site_url + /wp-content/plugins/<slug>/<src>`; handles y deps exactos.
- Encolado en runtime: `wp_enqueue_scripts` encola solo `Front|Both` y `enqueue_block_editor_assets` solo `Editor|Both`, sin duplicados si ambos scopes coinciden.
- Assets del plugin (Rust, sin toolchain JS): existe `blocks/opengist/{block.json,index.js,style.css,view.js}`; `block.json` parsea, `name == "atareao/opengist"`, `apiVersion == 3` y sus `attributes` coinciden con `OpengistAttributes`; `index.js` llama a `registerBlockType('atareao/opengist'`; ningún asset contiene `onclick=` inline; `style.css` define `.atareao-opengist-code-container`.
- Ruta estática: `serve()` devuelve 200 y MIME correcto para `block.json`, `index.js`, `style.css`, `view.js` del plugin.
- `render_opengist_html`: `data-filename` escapado en `.atareao-opengist-code-container` y `<pre class="atareao-opengist-code"><code>` intacto.
- `install_extension_blocks`: instalación única, `AlreadyInitialized` en la segunda llamada, orden core→extensiones, parseo de `supports`/atributos/`providesContext` y handles `file:` vs handle suelto (S14/S15).
- `BlockDef` en `wprs-sdk`: `blocks()` default vacío y agregación de todos los plugins activos sin duplicar nombres (dos plugins con el mismo `name` → error de arranque).

## Deuda explícita

- Encolado por metadata incompleto: `enqueue_registered_block_scripts_and_styles` (tema de bloque, `assets_on_demand`) y el encolado de `editorScript` en el admin siguen sin portar; la metadata registrada no encola nada por sí sola.
- `install_extension_blocks` exige ejecutarse antes de la primera lectura del registro; un orden de arranque distinto devuelve `AlreadyInitialized` y hay que fallar el boot, no degradar en silencio.
- No hay toolchain JS en el repo: los assets se verifican con tests de Rust (existencia, JSON válido, encolado, ruta estática), no con vitest.
- El `onclick` inline desaparece del SSR, pero el HTML sigue vivo hasta que se hidrata `view.js` (sin JS no hay toggle). Mantener el estado útil sin JS es no-goal.
- i18n de `Expand`/`Collapse` (el legacy usaba `__()`).
- Trampa operativa: un host permitido en un puerto distinto de 80/443/8080 puede ser rechazado por `wp_http_validate_url` y caer siempre a embed.
- Instalación única por proceso: el registro de bloques de extensión se instala una vez (guarda `OnceLock` en el arranque) porque `load_active` corre por petición; activar o desactivar un plugin con bloques requiere **reiniciar** el servidor para que el registro cambie.
- `BlockDef.json` es `&'static str` de `include_str!`: solo se pueden declarar bloques en crates compiladas en el binario. Un plugin de terceros no puede aportar `block.json` sin recompilar.