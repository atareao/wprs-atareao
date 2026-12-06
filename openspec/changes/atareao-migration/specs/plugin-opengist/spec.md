# Spec — plugin-opengist (S5)

## Module

Bloque dinámico `atareao/opengist` del plugin Rust `wprs-atareao`. Render server-side de gists de OpenGist: fetch de archivos del gist, UI terminal con header (Ubuntu dots), toggle expand/colapse, footer, fallback a embed script, validación de hosts permitidos (SSRF) y escapado HTML. El highlight de sintaxis corre en cliente (highlight.js), fuera de este change.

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

### block.json (asset futuro, T3.5 — ver Deuda)
```json
{
  "name": "atareao/opengist",
  "title": "OpenGist",
  "category": "embed",
  "icon": "editor-code",
  "apiVersion": 3,
  "attributes": {
    "server": { "type": "string", "default": "" },
    "username": { "type": "string", "default": "" },
    "gistId": { "type": "string", "default": "" },
    "file": { "type": "string", "default": "" },
    "theme": { "type": "string", "enum": ["auto", "light", "dark"], "default": "auto" }
  },
  "supports": { "html": false, "align": ["wide", "full"] },
  "editorScript": "file:./index.js",
  "style": "file:./style.css"
}
```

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

### S7 — Editor: atributos y vista previa (fuera de este change)
- Pendiente de T3.5–T3.7 (assets `block.json`/`index.js`/`style.css`, highlight.js y aviso de host no permitido en el inspector). No forma parte de la entrega server-side de S5.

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

- No se implementan los assets de editor (`block.json`, `index.js`, `style.css`) ni highlight.js en cliente: quedan como deuda T3.5–T3.7 (misma situación que S4).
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

## Deuda explícita

- T3.5–T3.7: assets del editor, highlight.js en cliente y test de editor. El toggle funciona por `onclick` inline (inerte bajo CSP estricta sin `unsafe-inline`).
- i18n de `Expand`/`Collapse` (el legacy usaba `__()`).
- Trampa operativa: un host permitido en un puerto distinto de 80/443/8080 puede ser rechazado por `wp_http_validate_url` y caer siempre a embed.