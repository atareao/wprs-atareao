#![forbid(unsafe_code)]
//! OpenGist block — server-side render for `atareao/opengist`.
//!
//! Migra `includes/class-opengist-block.php` del plugin legacy: obtiene los
//! archivos de un gist desde un servidor OpenGist, renderiza una UI estilo
//! terminal (dots, toggles expand/collapse, `<pre><code>`), cae al embed script
//! cuando el fetch falla y protege contra SSRF mediante una allowlist de hosts.

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use thiserror::Error;
use wprs_http_client::HttpContext;
use wprs_php::{Key, PhpArray, Value};

/// Mensaje del legacy para configuración incompleta.
const CONFIG_INCOMPLETE: &str =
    "Configuración de OpenGist incompleta. Revisa el servidor, usuario e ID del gist.";
/// Mensaje del legacy para host no permitido.
const HOST_NOT_ALLOWED: &str = "El servidor de OpenGist configurado no está permitido.";

/// Atributos del bloque `atareao/opengist`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpengistAttributes {
    #[serde(default)]
    pub server: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub gist_id: String,
    #[serde(default)]
    pub file: String,
    #[serde(default, deserialize_with = "de_theme_lenient")]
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

/// Deserializador tolerante para `theme`.
///
/// El legacy ignoraba un tema desconocido y seguía renderizando; un enum
/// estricto hacía fallar el bloque entero (→ placeholder "Configuración
/// incompleta" por un simple atributo cosmético). Acepta
/// `"auto" | "light" | "dark"` (sin distinguir mayúsculas ni espacios
/// sobrantes) y cae a [`OpengistTheme::Auto`] para cualquier otro valor —
/// string desconocido, `null`, número, booleano, array u objeto — sin error.
fn de_theme_lenient<'de, D>(deserializer: D) -> Result<OpengistTheme, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value.as_str() {
        Some(raw) => {
            let theme = raw.trim();
            if theme.eq_ignore_ascii_case("light") {
                OpengistTheme::Light
            } else if theme.eq_ignore_ascii_case("dark") {
                OpengistTheme::Dark
            } else {
                OpengistTheme::Auto
            }
        }
        None => OpengistTheme::Auto,
    })
}

/// Archivo de un gist con su contenido raw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GistFile {
    pub filename: String,
    pub content: String,
}

/// Host permitido (scheme + host + optional port).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowedHost {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
}

/// Configuración efectiva resuelta (atributos + options + allowlist).
#[derive(Debug, Clone)]
pub struct ResolvedOpengistConfig {
    pub server: String,
    pub username: String,
    pub gist_id: String,
    pub file_filter: String,
    pub theme: OpengistTheme,
    pub allowed_hosts: Vec<AllowedHost>,
}

/// Opciones del sitio para OpenGist.
#[derive(Debug, Clone)]
pub struct SiteOptions {
    pub atareao_opengist_server: String,
    pub atareao_opengist_username: String,
    pub atareao_opengist_allowed_hosts: String,
}

/// Resultado del fetch de archivos del gist.
///
/// `render_from_fetch` lo mapea a [`OpengistRender`] sin variantes intermedias
/// de error: los fallos de configuración se resuelven antes, en
/// [`render_opengist_block`], desde [`OpengistError`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GistFetchResult {
    Files(Vec<GistFile>),
    EmbedScript {
        script_url: String,
        gist_url: String,
    },
    HostNotAllowed,
}

/// Render del bloque server-side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpengistRender {
    Gist {
        files: Vec<GistFile>,
        gist_url: String,
        theme: OpengistTheme,
    },
    Embed {
        script_url: String,
        gist_url: String,
        theme: OpengistTheme,
    },
    Placeholder(String),
}

/// Errores del módulo opengist.
#[derive(Debug, Error)]
pub enum OpengistError {
    #[error("Invalid attributes: {0}")]
    InvalidAttributes(String),
    #[error("Missing required config: {0}")]
    MissingConfig(String),
    #[error("Host not allowed: {0}")]
    HostNotAllowed(String),
    #[error("Internal host blocked: {0}")]
    InternalHost(String),
}

/// Escapa caracteres HTML especiales.
fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

/// Normaliza un host para que allowlist y URL comparen en el mismo formato:
/// recorta espacios, quita corchetes IPv6 (`[::1]` → `::1`), quita el punto
/// final (`localhost.` → `localhost`) y pasa a minúsculas.
fn normalize_host(host: &str) -> String {
    host.trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase()
}

/// Lee el puerto **tal como aparece** en la autoridad de la URL.
///
/// `url::Url::port()` colapsa el puerto por defecto (`https://h:443` →
/// `None`), lo que convertiría una entrada `:443` en comodín. Este helper
/// respeta la paridad con el legacy, que exige igualdad exacta de puerto.
/// Soporta IPv6 entre corchetes (`[::1]:8443`) y userinfo.
fn explicit_port(url: &str) -> Option<u16> {
    let (_, rest) = url.split_once("://")?;
    // `url` trata `\` como `/` en esquemas especiales: si no se corta también
    // en la barra invertida, `https://host\:8443` se leería como host con
    // puerto y la allowlist aceptaría un puerto que el fetch nunca usará.
    let authority = rest.split(['/', '?', '#', '\\']).next().unwrap_or(rest);
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, hp)| hp);
    if let Some(stripped) = host_port.strip_prefix('[') {
        let end = stripped.find(']')?;
        let port = stripped[end + 1..].strip_prefix(':')?;
        return port.parse::<u16>().ok();
    }
    let (_, port) = host_port.rsplit_once(':')?;
    if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    port.parse::<u16>().ok()
}

/// Descarta nombres de archivo inseguros antes de construir la URL raw
/// (traversal, separadores y caracteres de control).
fn is_safe_filename(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    !name
        .chars()
        .any(|c| matches!(c, '/' | '\\') || c.is_control())
}

/// Parse `block.json` attributes → `OpengistAttributes`.
pub fn parse_opengist_attributes(
    raw: &serde_json::Value,
) -> Result<OpengistAttributes, OpengistError> {
    OpengistAttributes::deserialize(raw)
        .map_err(|e| OpengistError::InvalidAttributes(e.to_string()))
}

/// Normaliza una entrada (URL o host) a (scheme, host, port).
fn normalize_allowed_host(entry: &str) -> Option<AllowedHost> {
    let has_scheme = entry.contains("://");
    let target = if has_scheme {
        entry.to_string()
    } else {
        format!("https://{}", entry.trim_start_matches('/'))
    };
    let parsed = url::Url::parse(&target).ok()?;
    let host = normalize_host(parsed.host_str()?);
    if host.is_empty() {
        return None;
    }
    // Igual que el legacy: una entrada sin esquema explícito se admite solo en
    // `https`.
    let scheme = if has_scheme {
        parsed.scheme().to_ascii_lowercase()
    } else {
        "https".to_string()
    };
    let port = explicit_port(&target);
    Some(AllowedHost { scheme, host, port })
}

/// Construye la allowlist **solo** desde las options del sitio: el servidor por
/// defecto (`atareao_opengist_server`) y las entradas de
/// `atareao_opengist_allowed_hosts`. Nunca incluye el `attrs.server`, que está
/// controlado por el editor del bloque.
///
/// Elimina duplicados por (scheme, host, port).
fn build_allowed_hosts(default_server: &str, allowed_hosts_raw: &str) -> Vec<AllowedHost> {
    let mut entries: Vec<String> = Vec::new();
    if !default_server.trim().is_empty() {
        entries.push(default_server.trim().to_string());
    }
    for entry in allowed_hosts_raw.split(['\r', '\n', ',']) {
        let entry = entry.trim();
        if !entry.is_empty() {
            entries.push(entry.to_string());
        }
    }
    let mut seen = std::collections::HashSet::new();
    entries
        .into_iter()
        .filter_map(|e| normalize_allowed_host(&e))
        .filter(|h| seen.insert((h.scheme.clone(), h.host.clone(), h.port)))
        .collect()
}

/// Valida si un host está en la allowlist y no es interno/reservado.
///
/// Compara scheme, host normalizado y puerto **explícito** de forma exacta:
/// una entrada sin puerto solo casa con URLs sin puerto.
pub fn is_host_allowed(url: &str, allowed: &[AllowedHost]) -> bool {
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    let scheme = parsed.scheme().to_ascii_lowercase();
    let Some(raw_host) = parsed.host_str() else {
        return false;
    };
    let host = normalize_host(raw_host);
    if host.is_empty() || is_internal_host(&host) {
        return false;
    }
    let port = explicit_port(url);
    allowed
        .iter()
        .any(|a| a.scheme == scheme && a.host == host && a.port == port)
}

/// Detecta hosts internos/reservados con paridad `FILTER_FLAG_NO_RES_RANGE`:
/// localhost/`::1`/`::`, RFC1918, RFC6598, link-local, loopback, multicast,
/// reservados IPv4 (`192.0.0.0/24`, `192.0.2.0/24`, `198.18.0.0/15`,
/// `198.51.100.0/24`, `203.0.113.0/24`), ULA, IPv4-mapped y los prefijos IPv6
/// especiales NAT64, 6to4, Teredo y documentación.
pub fn is_internal_host(host: &str) -> bool {
    let host = normalize_host(host);
    // Nombres de host reservados.
    if matches!(
        host.as_str(),
        "localhost" | "127.0.0.1" | "169.254.169.254" | "::1"
    ) {
        return true;
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        match ip {
            IpAddr::V4(ipv4) => {
                let octets = ipv4.octets();
                // 10.0.0.0/8
                if octets[0] == 10 {
                    return true;
                }
                // 172.16.0.0/12
                if octets[0] == 172 && (16..=31).contains(&octets[1]) {
                    return true;
                }
                // 192.168.0.0/16
                if octets[0] == 192 && octets[1] == 168 {
                    return true;
                }
                // 100.64.0.0/10 (CGNAT / shared address space)
                if octets[0] == 100 && (64..=127).contains(&octets[1]) {
                    return true;
                }
                // 169.254.0.0/16 (link-local)
                if octets[0] == 169 && octets[1] == 254 {
                    return true;
                }
                // 127.0.0.0/8 (loopback)
                if octets[0] == 127 {
                    return true;
                }
                // 0.0.0.0/8 (this network, incluye 0.0.0.0)
                if octets[0] == 0 {
                    return true;
                }
                // 192.0.0.0/24 (IETF protocol assignments)
                if octets[0] == 192 && octets[1] == 0 && octets[2] == 0 {
                    return true;
                }
                // 192.0.2.0/24 (TEST-NET-1, documentación)
                if octets[0] == 192 && octets[1] == 0 && octets[2] == 2 {
                    return true;
                }
                // 198.18.0.0/15 (benchmarking)
                if octets[0] == 198 && (18..=19).contains(&octets[1]) {
                    return true;
                }
                // 198.51.100.0/24 (TEST-NET-2, documentación)
                if octets[0] == 198 && octets[1] == 51 && octets[2] == 100 {
                    return true;
                }
                // 203.0.113.0/24 (TEST-NET-3, documentación)
                if octets[0] == 203 && octets[1] == 0 && octets[2] == 113 {
                    return true;
                }
                // 224.0.0.0/4 (multicast)
                if (224..=239).contains(&octets[0]) {
                    return true;
                }
                // 240.0.0.0/4 (reserved)
                if octets[0] >= 240 {
                    return true;
                }
            }
            IpAddr::V6(ipv6) => {
                // ::1 (loopback) y :: (unspecified)
                if ipv6.is_loopback() || ipv6.is_unspecified() {
                    return true;
                }
                let s = ipv6.segments();
                // fe80::/10 (link-local)
                if (s[0] & 0xffc0) == 0xfe80 {
                    return true;
                }
                // fc00::/7 (ULA)
                if (s[0] & 0xfe00) == 0xfc00 {
                    return true;
                }
                // ::ffff:0:0/96 (IPv4-mapped)
                if s[0..5] == [0, 0, 0, 0, 0] && s[5] == 0xffff {
                    return true;
                }
                // 64:ff9b::/96 (NAT64, puerta a IPv4 embebida)
                if s[0] == 0x0064 && s[1] == 0xff9b && s[2..6] == [0, 0, 0, 0] {
                    return true;
                }
                // 2002::/16 (6to4, puerta a IPv4 embebida)
                if s[0] == 0x2002 {
                    return true;
                }
                // 2001::/32 (Teredo)
                if s[0] == 0x2001 && s[1] == 0x0000 {
                    return true;
                }
                // 2001:db8::/32 (documentación)
                if s[0] == 0x2001 && s[1] == 0x0db8 {
                    return true;
                }
            }
        }
    }
    false
}

/// Resuelve configuración efectiva desde atributos + options del sitio.
///
/// Replica el legacy: el `server` del atributo solo se honra si su host está
/// en la allowlist real; si no, se cae silenciosamente al servidor por defecto.
/// Después se valida el servidor efectivo (esquema, host no interno y
/// allowlist).
pub fn resolve_opengist_config(
    attrs: &OpengistAttributes,
    site_options: &SiteOptions,
) -> Result<ResolvedOpengistConfig, OpengistError> {
    let default_server = site_options.atareao_opengist_server.trim().to_string();
    let allowed_hosts = build_allowed_hosts(
        &default_server,
        &site_options.atareao_opengist_allowed_hosts,
    );

    let candidate = attrs.server.trim();
    let server = if !candidate.is_empty() && is_host_allowed(candidate, &allowed_hosts) {
        candidate.to_string()
    } else {
        default_server
    };

    let username = if attrs.username.is_empty() {
        site_options.atareao_opengist_username.clone()
    } else {
        attrs.username.clone()
    };
    let gist_id = attrs.gist_id.clone();
    let file_filter = attrs.file.clone();
    let theme = attrs.theme;

    if username.is_empty() || gist_id.is_empty() || server.is_empty() {
        return Err(OpengistError::MissingConfig(
            "Configuración de OpenGist incompleta: servidor, usuario e ID del gist son requeridos"
                .to_string(),
        ));
    }

    let parsed = url::Url::parse(&server)
        .map_err(|_| OpengistError::InvalidAttributes("URL de servidor inválida".to_string()))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(OpengistError::InvalidAttributes(
            "Esquema de servidor debe ser http o https".to_string(),
        ));
    }
    let host = parsed.host_str().map(normalize_host).unwrap_or_default();
    if host.is_empty() {
        return Err(OpengistError::InvalidAttributes(
            "Host de servidor vacío".to_string(),
        ));
    }
    if is_internal_host(&host) {
        return Err(OpengistError::InternalHost(host));
    }
    if !is_host_allowed(&server, &allowed_hosts) {
        return Err(OpengistError::HostNotAllowed(server));
    }

    Ok(ResolvedOpengistConfig {
        server,
        username,
        gist_id,
        file_filter,
        theme,
        allowed_hosts,
    })
}

/// Respuesta HTTP mínima necesaria para el fetch del gist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GistResponse {
    pub status: u16,
    pub body: String,
}

/// Abstracción de cliente HTTP para el fetch del gist.
///
/// En producción se implementa con el `wp_safe_remote_get` del runtime
/// ([`WpGistFetcher`]); en tests, con un mock en memoria. Permite probar la
/// orquestación de dos pasadas sin red real.
pub trait GistFetcher {
    /// GET de `url`. Devuelve `None` si la petición falla (timeout, error de red).
    fn get(&mut self, url: &str) -> Option<GistResponse>;
}

/// Construye la URL base del gist: `{server}/{username}/{gist_id}` (sin barra final duplicada).
pub fn build_gist_url(server: &str, username: &str, gist_id: &str) -> String {
    let trimmed = server.trim_end_matches('/');
    format!(
        "{}/{}/{}",
        trimmed,
        encode_path_segment(username),
        encode_path_segment(gist_id)
    )
}

/// Codifica un segmento de ruta como `rawurlencode` de WordPress (RFC 3986 unreserved + percent).
fn encode_path_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                // Escribir en un `String` no puede fallar.
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

/// Extrae los nombres de archivo del JS embed del gist (patrón `raw/HEAD/<filename>`).
/// Devuelve nombres únicos en orden de aparición.
pub fn extract_gist_filenames(js: &str) -> Vec<String> {
    let needle = "raw/HEAD/";
    let mut names: Vec<String> = Vec::new();
    let mut rest = js;
    while let Some(pos) = rest.find(needle) {
        let after = &rest[pos + needle.len()..];
        // El nombre termina en comilla doble o backslash (según el escape del JS).
        let end = after.find(['"', '\\']).unwrap_or(after.len());
        let raw = &after[..end];
        // basename: parte tras la última barra
        let name = raw.rsplit('/').next().unwrap_or(raw);
        if !name.is_empty() && !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
        rest = after;
    }
    names
}

/// Ejecuta la orquestación de dos pasadas del fetch de un gist usando un `GistFetcher`.
///
/// 1. GET `<gist_url>.js` y extracción de nombres de archivo.
/// 2. Para cada nombre (filtrado por `file_filter` y saneado): GET `<gist_url>/raw/HEAD/<filename>`.
///
/// Fallbacks (idénticos al legacy):
/// - Host no permitido → `HostNotAllowed`.
/// - Fallo o status != 200 en el embed `.js` → `EmbedScript`.
/// - Sin nombres extraídos → `EmbedScript`.
/// - Todos los raw fallan → `EmbedScript`.
/// - Éxito parcial → `Files` con los archivos obtenidos.
pub fn fetch_gist_files_with<F: GistFetcher>(
    config: &ResolvedOpengistConfig,
    fetcher: &mut F,
) -> GistFetchResult {
    // Revalidación defensiva contra la allowlist real (sin el server efectivo).
    if !is_host_allowed(&config.server, &config.allowed_hosts) {
        return GistFetchResult::HostNotAllowed;
    }

    let gist_url = build_gist_url(&config.server, &config.username, &config.gist_id);
    let fallback = || GistFetchResult::EmbedScript {
        script_url: format!("{gist_url}.js"),
        gist_url: gist_url.clone(),
    };

    // Pasada 1: embed .js para descubrir archivos.
    let Some(js_resp) = fetcher.get(&format!("{gist_url}.js")) else {
        return fallback();
    };
    if js_resp.status != 200 {
        return fallback();
    }
    let filenames = extract_gist_filenames(&js_resp.body);
    if filenames.is_empty() {
        return fallback();
    }

    // Pasada 2: raw content por archivo.
    let mut files = Vec::new();
    for filename in filenames {
        if !config.file_filter.is_empty() && filename != config.file_filter {
            continue;
        }
        if !is_safe_filename(&filename) {
            continue;
        }
        let raw_url = format!("{gist_url}/raw/HEAD/{}", encode_path_segment(&filename));
        if let Some(resp) = fetcher.get(&raw_url)
            && resp.status == 200
        {
            files.push(GistFile {
                filename,
                content: resp.body,
            });
        }
    }

    if files.is_empty() {
        return fallback();
    }
    GistFetchResult::Files(files)
}

/// Mapea el resultado del fetch al render correspondiente.
fn render_from_fetch(
    result: GistFetchResult,
    gist_url: String,
    theme: OpengistTheme,
) -> OpengistRender {
    match result {
        GistFetchResult::Files(files) => OpengistRender::Gist {
            files,
            gist_url,
            theme,
        },
        GistFetchResult::EmbedScript {
            script_url,
            gist_url,
        } => OpengistRender::Embed {
            script_url,
            gist_url,
            theme,
        },
        GistFetchResult::HostNotAllowed => {
            OpengistRender::Placeholder(HOST_NOT_ALLOWED.to_string())
        }
    }
}

/// `data-theme` del contenedor raíz.
fn theme_attr(theme: OpengistTheme) -> &'static str {
    match theme {
        OpengistTheme::Auto => "auto",
        OpengistTheme::Light => "light",
        OpengistTheme::Dark => "dark",
    }
}

/// Botón de toggle. Sin manejadores inline: la interacción la aporta
/// `view.js` por delegación de `click` sobre `.atareao-opengist-toggle`,
/// localizando el `.atareao-opengist-file` con `closest`. No interpola datos.
const TOGGLE_BUTTON: &str = r#"<button class="atareao-opengist-toggle" type="button" aria-expanded="false"><span class="atareao-opengist-toggle-icon">&#9660;</span><span class="atareao-opengist-toggle-text">Expand</span></button>"#;

/// Contador para el `id` único del contenedor (`atareao-opengist-<n>`).
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Render HTML terminal-style del gist.
pub fn render_opengist_html(render: &OpengistRender) -> String {
    match render {
        OpengistRender::Gist {
            files,
            gist_url,
            theme,
        } => {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            // `id` único es paridad con el legacy. El toggle ya no depende de
            // JS inline: `view.js` lo cablea por delegación (CSP-friendly).
            let mut html = format!(
                r#"<div class="atareao-opengist" id="atareao-opengist-{id}" data-theme="{theme}">"#,
                id = id,
                theme = theme_attr(*theme)
            );
            let safe_gist_url = escape_html(gist_url);
            for file in files {
                let safe_filename = escape_html(&file.filename);
                let safe_content = escape_html(&file.content);
                html.push_str(&format!(
                    r#"<div class="atareao-opengist-file"><div class="atareao-opengist-header"><div class="atareao-opengist-header-left"><span class="atareao-opengist-dot atareao-opengist-dot-red"></span><span class="atareao-opengist-dot atareao-opengist-dot-yellow"></span><span class="atareao-opengist-dot atareao-opengist-dot-green"></span></div>{button}<a class="atareao-opengist-filename" href="{url}" target="_blank" rel="noopener noreferrer">{filename}</a></div><div class="atareao-opengist-code-container" data-filename="{filename}"><pre class="atareao-opengist-code"><code>{content}</code></pre></div><div class="atareao-opengist-footer"><div></div>{button}<a class="atareao-opengist-filename" href="{url}" target="_blank" rel="noopener noreferrer">{filename}</a></div></div>"#,
                    button = TOGGLE_BUTTON,
                    url = safe_gist_url,
                    filename = safe_filename,
                    content = safe_content
                ));
            }
            html.push_str("</div>");
            html
        }
        OpengistRender::Embed {
            script_url,
            gist_url,
            theme,
        } => {
            let safe_script_url = escape_html(script_url);
            let safe_gist_url = escape_html(gist_url);
            format!(
                r#"<div class="atareao-opengist" data-theme="{}"><script src="{}"></script><noscript><p><a href="{}" target="_blank" rel="noopener noreferrer">Ver gist en OpenGist</a></p></noscript></div>"#,
                theme_attr(*theme),
                safe_script_url,
                safe_gist_url
            )
        }
        OpengistRender::Placeholder(msg) => {
            let safe_msg = escape_html(msg);
            format!(
                r#"<div class="atareao-opengist-placeholder">{}</div>"#,
                safe_msg
            )
        }
    }
}

/// Convierte los `attrs` del bloque (`PhpArray`) a JSON con las claves del
/// `block.json` (`server`, `username`, `gistId`, `file`, `theme`). Acepta
/// `Value::String` y `Value::Int`; el resto se omite y queda a expensas del
/// `default` de [`OpengistAttributes`].
pub fn php_attrs_to_json(attrs: &PhpArray) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    for name in ["server", "username", "gistId", "file", "theme"] {
        let value = match attrs.get(&Key::from_bytes(name.as_bytes().to_vec())) {
            Some(Value::String(bytes)) => Some(String::from_utf8_lossy(bytes).into_owned()),
            Some(Value::Int(int)) => Some(int.to_string()),
            _ => None,
        };
        if let Some(value) = value {
            map.insert(name.to_string(), serde_json::Value::String(value));
        }
    }
    serde_json::Value::Object(map)
}

/// Lee una opción de texto; tolera `Ok`/`Err` y valores no-string (→ `""`).
fn option_string<C: crate::context::AtareaoContext>(cx: &mut C, name: &str) -> String {
    match wprs_options::get(cx, name, None) {
        Ok(Value::String(bytes)) => String::from_utf8_lossy(&bytes).into_owned(),
        _ => String::new(),
    }
}

/// Carga las tres opciones de OpenGist del sitio.
pub fn site_options_from<C: crate::context::AtareaoContext>(cx: &mut C) -> SiteOptions {
    SiteOptions {
        atareao_opengist_server: option_string(cx, "atareao_opengist_server"),
        atareao_opengist_username: option_string(cx, "atareao_opengist_username"),
        atareao_opengist_allowed_hosts: option_string(cx, "atareao_opengist_allowed_hosts"),
    }
}

/// Extrae los `attrs` del bloque parseado (`args[1]`) a JSON.
fn block_attrs_json(args: &[Value]) -> serde_json::Value {
    let Some(Value::Array(block)) = args.get(1) else {
        return serde_json::Value::Object(serde_json::Map::new());
    };
    match block.get(&Key::from_bytes(b"attrs".to_vec())) {
        Some(Value::Array(attrs)) => php_attrs_to_json(attrs),
        _ => serde_json::Value::Object(serde_json::Map::new()),
    }
}

/// Pipeline completo parse → resolve → fetch → render del bloque.
///
/// Cualquier fallo de configuración se materializa como placeholder con el
/// mensaje legacy correspondiente.
pub fn render_opengist_block<F: GistFetcher>(
    attrs_json: &serde_json::Value,
    site: &SiteOptions,
    fetcher: &mut F,
) -> String {
    let attrs = match parse_opengist_attributes(attrs_json) {
        Ok(attrs) => attrs,
        Err(_) => {
            return render_opengist_html(&OpengistRender::Placeholder(
                CONFIG_INCOMPLETE.to_string(),
            ));
        }
    };
    let config = match resolve_opengist_config(&attrs, site) {
        Ok(config) => config,
        Err(OpengistError::InternalHost(_) | OpengistError::HostNotAllowed(_)) => {
            return render_opengist_html(&OpengistRender::Placeholder(
                HOST_NOT_ALLOWED.to_string(),
            ));
        }
        Err(_) => {
            return render_opengist_html(&OpengistRender::Placeholder(
                CONFIG_INCOMPLETE.to_string(),
            ));
        }
    };
    let gist_url = build_gist_url(&config.server, &config.username, &config.gist_id);
    let result = fetch_gist_files_with(&config, fetcher);
    render_opengist_html(&render_from_fetch(result, gist_url, config.theme))
}

/// Fetcher de producción: usa `wp_safe_remote_get` (sin seguir redirects).
pub struct WpGistFetcher<'a, C> {
    cx: &'a mut C,
}

impl<C: HttpContext> GistFetcher for WpGistFetcher<'_, C> {
    fn get(&mut self, url: &str) -> Option<GistResponse> {
        let args = wprs_http_client::RequestArgs {
            timeout: Some(10.0),
            redirection: Some(0),
            // Un gist es texto: 2 MiB acota respuestas abusivas del servidor.
            limit_response_size: Some(2 * 1024 * 1024),
            ..Default::default()
        };
        let response = wprs_http_client::wp_safe_remote_get(self.cx, url, args).ok()?;
        let status = wprs_http_client::wp_remote_retrieve_response_code(&response);
        // Los bytes no-UTF8 se sustituyen por U+FFFD: igual que el escapado del
        // legacy, el contenido binario no se garantiza.
        let body = String::from_utf8_lossy(wprs_http_client::wp_remote_retrieve_body(&response))
            .into_owned();
        Some(GistResponse { status, body })
    }
}

/// Registra el render_callback real:
/// `add_filter("render_block_atareao/opengist", …)`.
pub fn register_opengist_render_callback<C: crate::context::AtareaoContext + 'static>(cx: &mut C) {
    wprs_sdk::hooks::add_filter_dynamic(cx, "render_block_atareao/opengist", 10, 3, |cx, args| {
        let attrs_json = block_attrs_json(args);
        let site = site_options_from(cx);
        let mut fetcher = WpGistFetcher { cx };
        let html = render_opengist_block(&attrs_json, &site, &mut fetcher);
        Value::String(html.into_bytes())
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCtx;
    use serde_json::json;
    use wprs_sdk::hooks::{apply_filters_dynamic, has_filter};

    // =========================================================================
    // parse_opengist_attributes tests
    // =========================================================================

    #[test]
    fn parse_opengist_attributes_camelcase_to_snakecase() {
        let raw = json!({
            "server": "https://gist.example.com",
            "username": "testuser",
            "gistId": "abc123",
            "file": "script.sh",
            "theme": "dark"
        });
        let attrs = parse_opengist_attributes(&raw).unwrap();
        assert_eq!(attrs.server, "https://gist.example.com");
        assert_eq!(attrs.username, "testuser");
        assert_eq!(attrs.gist_id, "abc123");
        assert_eq!(attrs.file, "script.sh");
        assert_eq!(attrs.theme, OpengistTheme::Dark);
    }

    #[test]
    fn parse_opengist_attributes_defaults() {
        let raw = json!({});
        let attrs = parse_opengist_attributes(&raw).unwrap();
        assert_eq!(attrs.server, "");
        assert_eq!(attrs.username, "");
        assert_eq!(attrs.gist_id, "");
        assert_eq!(attrs.file, "");
        assert_eq!(attrs.theme, OpengistTheme::Auto);
    }

    #[test]
    fn parse_opengist_attributes_theme_enum() {
        let raw = json!({ "theme": "light" });
        assert_eq!(
            parse_opengist_attributes(&raw).unwrap().theme,
            OpengistTheme::Light
        );
        let raw = json!({ "theme": "auto" });
        assert_eq!(
            parse_opengist_attributes(&raw).unwrap().theme,
            OpengistTheme::Auto
        );
    }

    #[test]
    fn parse_opengist_attributes_theme_is_case_and_space_insensitive() {
        for (raw, expected) in [
            ("DARK", OpengistTheme::Dark),
            (" light ", OpengistTheme::Light),
            ("Auto", OpengistTheme::Auto),
        ] {
            let attrs = parse_opengist_attributes(&json!({ "theme": raw })).expect("theme válido");
            assert_eq!(attrs.theme, expected, "theme = {raw:?}");
        }
    }

    #[test]
    fn parse_opengist_attributes_tolerates_unknown_theme() {
        // Paridad legacy: un tema cosmético inválido NO debe tirar el bloque.
        for raw in [
            json!({ "theme": "solarized" }),
            json!({ "theme": null }),
            json!({ "theme": 42 }),
            json!({ "theme": true }),
            json!({ "theme": ["dark"] }),
            json!({ "theme": { "name": "dark" } }),
        ] {
            let attrs = parse_opengist_attributes(&raw)
                .unwrap_or_else(|e| panic!("{raw} debe tolerarse, obtuve {e:?}"));
            assert_eq!(attrs.theme, OpengistTheme::Auto, "raw = {raw}");
        }
    }

    #[test]
    fn render_opengist_block_unknown_theme_still_renders_gist() {
        // Regresión: antes `theme: "solarized"` caía a placeholder.
        let site = default_site_options();
        let attrs = json!({ "gistId": "abc123", "theme": "solarized" });
        let base = "https://gist.atareao.es/atareao/abc123";
        let mut fetcher = MockFetcher::new()
            .ok(&format!("{base}.js"), r#"raw/HEAD/script.sh\""#)
            .ok(&format!("{base}/raw/HEAD/script.sh"), "echo hi");

        let html = render_opengist_block(&attrs, &site, &mut fetcher);

        assert!(html.contains("data-theme=\"auto\""));
        assert!(html.contains("echo hi"));
        assert!(!html.contains("atareao-opengist-placeholder"));
    }

    // =========================================================================
    // resolve_opengist_config tests
    // =========================================================================

    fn default_site_options() -> SiteOptions {
        SiteOptions {
            atareao_opengist_server: "https://gist.atareao.es".to_string(),
            atareao_opengist_username: "atareao".to_string(),
            atareao_opengist_allowed_hosts: "".to_string(),
        }
    }

    #[test]
    fn resolve_opengist_config_uses_defaults_when_attrs_empty() {
        let attrs = OpengistAttributes {
            gist_id: "abc123".to_string(),
            ..OpengistAttributes::default()
        };
        let site = default_site_options();
        let config = resolve_opengist_config(&attrs, &site).unwrap();
        assert_eq!(config.server, "https://gist.atareao.es");
        assert_eq!(config.username, "atareao");
        assert_eq!(config.gist_id, "abc123");
    }

    #[test]
    fn resolve_opengist_config_attrs_server_not_allowlisted_falls_back() {
        // Antes el servidor efectivo se inyectaba en la allowlist (tautología);
        // ahora un host no pre-aprobado cae silenciosamente al servidor por
        // defecto, igual que el legacy.
        let attrs = OpengistAttributes {
            server: "https://custom.gist.com".to_string(),
            username: "custom".to_string(),
            gist_id: "xyz789".to_string(),
            file: "test.py".to_string(),
            theme: OpengistTheme::Light,
        };
        let site = default_site_options();
        let config = resolve_opengist_config(&attrs, &site).unwrap();
        assert_eq!(config.server, "https://gist.atareao.es");
        assert_eq!(config.username, "custom");
        assert_eq!(config.gist_id, "xyz789");
        assert_eq!(config.file_filter, "test.py");
        assert_eq!(config.theme, OpengistTheme::Light);
    }

    #[test]
    fn resolve_opengist_config_honors_allowlisted_attrs_server() {
        // S6: el servidor del atributo se honra cuando está en
        // `atareao_opengist_allowed_hosts`.
        let site = SiteOptions {
            atareao_opengist_server: "https://gist.atareao.es".to_string(),
            atareao_opengist_username: "atareao".to_string(),
            atareao_opengist_allowed_hosts: "gist.example.com, https://gist.otro.com:8443"
                .to_string(),
        };
        let attrs = OpengistAttributes {
            server: "https://gist.example.com".to_string(),
            gist_id: "abc123".to_string(),
            ..OpengistAttributes::default()
        };
        let config = resolve_opengist_config(&attrs, &site).unwrap();
        assert_eq!(config.server, "https://gist.example.com");

        let attrs = OpengistAttributes {
            server: "https://gist.otro.com:8443".to_string(),
            gist_id: "abc123".to_string(),
            ..OpengistAttributes::default()
        };
        let config = resolve_opengist_config(&attrs, &site).unwrap();
        assert_eq!(config.server, "https://gist.otro.com:8443");
    }

    #[test]
    fn resolve_opengist_config_missing_username_returns_error() {
        let attrs = OpengistAttributes {
            server: "https://gist.example.com".to_string(),
            gist_id: "abc123".to_string(),
            ..OpengistAttributes::default()
        };
        let site = SiteOptions {
            atareao_opengist_server: "https://gist.atareao.es".to_string(),
            atareao_opengist_username: "".to_string(),
            atareao_opengist_allowed_hosts: "".to_string(),
        };
        let err = resolve_opengist_config(&attrs, &site).unwrap_err();
        assert!(matches!(err, OpengistError::MissingConfig(_)));
    }

    #[test]
    fn resolve_opengist_config_missing_gist_id_returns_error() {
        let attrs = OpengistAttributes {
            server: "https://gist.example.com".to_string(),
            username: "user".to_string(),
            ..OpengistAttributes::default()
        };
        let site = default_site_options();
        let err = resolve_opengist_config(&attrs, &site).unwrap_err();
        assert!(matches!(err, OpengistError::MissingConfig(_)));
    }

    #[test]
    fn resolve_opengist_config_invalid_scheme_returns_error() {
        // El esquema inválido debe venir del servidor por defecto: un `attrs.server`
        // inválido cae al default por el fallback silencioso del legacy.
        let attrs = OpengistAttributes {
            username: "user".to_string(),
            gist_id: "abc123".to_string(),
            ..OpengistAttributes::default()
        };
        let site = SiteOptions {
            atareao_opengist_server: "ftp://gist.example.com".to_string(),
            atareao_opengist_username: "atareao".to_string(),
            atareao_opengist_allowed_hosts: "".to_string(),
        };
        let err = resolve_opengist_config(&attrs, &site).unwrap_err();
        assert!(matches!(err, OpengistError::InvalidAttributes(_)));
    }

    #[test]
    fn resolve_opengist_config_default_internal_host_is_rejected() {
        // `resolve` valida el servidor por defecto: si es interno, `InternalHost`.
        for bad in [
            "http://[::1]",
            "http://[fe80::1]",
            "http://[fc00::1]",
            "http://[::ffff:127.0.0.1]",
            "http://[::]",
            "http://localhost./",
            "http://169.254.169.254",
        ] {
            let attrs = OpengistAttributes {
                gist_id: "abc123".to_string(),
                ..OpengistAttributes::default()
            };
            let site = SiteOptions {
                atareao_opengist_server: bad.to_string(),
                atareao_opengist_username: "atareao".to_string(),
                atareao_opengist_allowed_hosts: "".to_string(),
            };
            let err = match resolve_opengist_config(&attrs, &site) {
                Err(err) => err,
                Ok(_) => panic!("{bad} debe ser considerado un host interno"),
            };
            assert!(
                matches!(err, OpengistError::InternalHost(_)),
                "{bad} debe producir InternalHost, obtuve {err:?}"
            );
        }
    }

    // =========================================================================
    // is_internal_host tests
    // =========================================================================

    #[test]
    fn is_internal_host_localhost() {
        assert!(is_internal_host("localhost"));
        assert!(is_internal_host("LOCALHOST"));
    }

    #[test]
    fn is_internal_host_ipv4_loopback() {
        assert!(is_internal_host("127.0.0.1"));
        assert!(is_internal_host("127.0.0.2"));
        assert!(is_internal_host("127.255.255.255"));
    }

    #[test]
    fn is_internal_host_aws_metadata() {
        assert!(is_internal_host("169.254.169.254"));
    }

    #[test]
    fn is_internal_host_ipv6_loopback() {
        assert!(is_internal_host("::1"));
    }

    #[test]
    fn is_internal_host_ipv6_unspecified() {
        assert!(is_internal_host("::"));
    }

    #[test]
    fn is_internal_host_ipv4_unspecified() {
        assert!(is_internal_host("0.0.0.0"));
        // 0.0.0.0/8 completo.
        assert!(is_internal_host("0.1.2.3"));
    }

    #[test]
    fn is_internal_host_ipv4_mapped() {
        assert!(is_internal_host("::ffff:127.0.0.1"));
        assert!(is_internal_host("::ffff:7f00:1"));
    }

    #[test]
    fn is_internal_host_normalizes_brackets_and_trailing_dot() {
        assert!(is_internal_host("[::1]"));
        assert!(is_internal_host("localhost."));
        assert!(is_internal_host("[fe80::1]"));
    }

    #[test]
    fn is_internal_host_rfc1918_10() {
        assert!(is_internal_host("10.0.0.1"));
        assert!(is_internal_host("10.255.255.255"));
    }

    #[test]
    fn is_internal_host_rfc1918_172() {
        assert!(is_internal_host("172.16.0.1"));
        assert!(is_internal_host("172.31.255.255"));
        assert!(!is_internal_host("172.15.0.1"));
        assert!(!is_internal_host("172.32.0.1"));
    }

    #[test]
    fn is_internal_host_rfc1918_192() {
        assert!(is_internal_host("192.168.1.1"));
        assert!(is_internal_host("192.168.255.255"));
        assert!(!is_internal_host("192.169.1.1"));
    }

    #[test]
    fn is_internal_host_rfc6598_cgnat() {
        assert!(is_internal_host("100.64.0.1"));
        assert!(is_internal_host("100.127.255.255"));
        assert!(!is_internal_host("100.63.0.1"));
        assert!(!is_internal_host("100.128.0.1"));
    }

    #[test]
    fn is_internal_host_link_local() {
        assert!(is_internal_host("169.254.1.1"));
    }

    #[test]
    fn is_internal_host_public_allowed() {
        assert!(!is_internal_host("gist.atareao.es"));
        assert!(!is_internal_host("example.com"));
        assert!(!is_internal_host("8.8.8.8"));
        assert!(!is_internal_host("1.1.1.1"));
    }

    #[test]
    fn is_internal_host_ipv6_link_local() {
        assert!(is_internal_host("fe80::1"));
    }

    #[test]
    fn is_internal_host_ipv6_ula() {
        assert!(is_internal_host("fc00::1"));
        assert!(is_internal_host("fd12:3456::1"));
    }

    #[test]
    fn is_internal_host_ipv4_192_0_0_0_24() {
        // 192.0.0.0/24 (IETF protocol assignments)
        assert!(is_internal_host("192.0.0.0"));
        assert!(is_internal_host("192.0.0.8"));
        assert!(is_internal_host("192.0.0.255"));
        assert!(!is_internal_host("192.0.1.1"));
    }

    #[test]
    fn is_internal_host_ipv4_192_0_2_0_24() {
        // 192.0.2.0/24 (TEST-NET-1)
        assert!(is_internal_host("192.0.2.0"));
        assert!(is_internal_host("192.0.2.44"));
        assert!(!is_internal_host("192.0.3.1"));
    }

    #[test]
    fn is_internal_host_ipv4_198_18_0_0_15() {
        // 198.18.0.0/15 (benchmarking): cubre 198.18.x.x y 198.19.x.x.
        assert!(is_internal_host("198.18.0.0"));
        assert!(is_internal_host("198.18.255.255"));
        assert!(is_internal_host("198.19.0.1"));
        assert!(is_internal_host("198.19.255.255"));
        assert!(!is_internal_host("198.17.0.1"));
        assert!(!is_internal_host("198.20.0.1"));
    }

    #[test]
    fn is_internal_host_ipv4_198_51_100_0_24() {
        // 198.51.100.0/24 (TEST-NET-2)
        assert!(is_internal_host("198.51.100.0"));
        assert!(is_internal_host("198.51.100.7"));
        assert!(!is_internal_host("198.51.101.1"));
    }

    #[test]
    fn is_internal_host_ipv4_203_0_113_0_24() {
        // 203.0.113.0/24 (TEST-NET-3)
        assert!(is_internal_host("203.0.113.0"));
        assert!(is_internal_host("203.0.113.200"));
        assert!(!is_internal_host("203.0.114.1"));
    }

    #[test]
    fn is_internal_host_ipv6_nat64() {
        // 64:ff9b::/96
        assert!(is_internal_host("64:ff9b::1"));
        assert!(is_internal_host("64:ff9b::192.0.2.1"));
        assert!(!is_internal_host("64:ff9c::1"));
    }

    #[test]
    fn is_internal_host_ipv6_6to4() {
        // 2002::/16
        assert!(is_internal_host("2002::1"));
        assert!(is_internal_host("2002:c0a8:0101::1"));
        assert!(!is_internal_host("2003::1"));
    }

    #[test]
    fn is_internal_host_ipv6_teredo() {
        // 2001::/32
        assert!(is_internal_host("2001::1"));
        assert!(is_internal_host("2001:0:4136:e378::1"));
        assert!(!is_internal_host("2001:db9::1"));
    }

    #[test]
    fn is_internal_host_ipv6_documentation() {
        // 2001:db8::/32
        assert!(is_internal_host("2001:db8::1"));
        assert!(is_internal_host("2001:db8:ffff::1"));
        assert!(!is_internal_host("2001:db9::1"));
    }

    // =========================================================================
    // explicit_port tests
    // =========================================================================

    #[test]
    fn explicit_port_reads_authority() {
        assert_eq!(explicit_port("https://gist.example.com"), None);
        assert_eq!(explicit_port("https://gist.example.com/"), None);
        assert_eq!(explicit_port("https://gist.example.com:8443"), Some(8443));
        assert_eq!(explicit_port("http://user:pass@host:9000/x"), Some(9000));
    }

    #[test]
    fn explicit_port_handles_ipv6() {
        assert_eq!(explicit_port("http://[::1]"), None);
        assert_eq!(explicit_port("http://[::1]:8443"), Some(8443));
        assert_eq!(explicit_port("https://[fe80::1]:443/path"), Some(443));
    }

    #[test]
    fn explicit_port_distinguishes_default_port() {
        // `url::Url::port()` devuelve `None` para `:443`, pero aquí debe
        // preservarse el puerto explícito.
        assert_eq!(explicit_port("https://gist.example.com:443"), Some(443));
        assert_eq!(explicit_port("http://gist.example.com:80"), Some(80));
    }

    #[test]
    fn explicit_port_stops_authority_at_backslash() {
        // `url` trata `\` como `/`: el puerto tras la barra invertida no forma
        // parte de la autoridad y no debe leerse.
        assert_eq!(explicit_port("https://gist.example.com\\:8443"), None);
        assert_eq!(
            explicit_port("https://gist.example.com:8443\\path"),
            Some(8443)
        );
    }

    // =========================================================================
    // is_host_allowed tests
    // =========================================================================

    fn allowed_hosts_sample() -> Vec<AllowedHost> {
        vec![
            AllowedHost {
                scheme: "https".to_string(),
                host: "gist.atareao.es".to_string(),
                port: None,
            },
            AllowedHost {
                scheme: "https".to_string(),
                host: "gist.example.com".to_string(),
                port: None,
            },
            AllowedHost {
                scheme: "https".to_string(),
                host: "gist.otro.com".to_string(),
                port: Some(8443),
            },
        ]
    }

    #[test]
    fn is_host_allowed_exact_match() {
        let allowed = allowed_hosts_sample();
        assert!(is_host_allowed("https://gist.atareao.es", &allowed));
        assert!(is_host_allowed("https://gist.example.com", &allowed));
        assert!(is_host_allowed("https://gist.otro.com:8443", &allowed));
    }

    #[test]
    fn is_host_allowed_wrong_scheme() {
        let allowed = allowed_hosts_sample();
        assert!(!is_host_allowed("http://gist.atareao.es", &allowed));
    }

    #[test]
    fn is_host_allowed_wrong_port() {
        let allowed = allowed_hosts_sample();
        assert!(!is_host_allowed("https://gist.otro.com:443", &allowed));
        assert!(!is_host_allowed("https://gist.otro.com:8080", &allowed));
    }

    #[test]
    fn is_host_allowed_requires_exact_port() {
        // Semántica estricta (paridad legacy): una entrada sin puerto NO casa
        // con una URL con puerto, y viceversa.
        let allowed = vec![AllowedHost {
            scheme: "https".to_string(),
            host: "gist.example.com".to_string(),
            port: None,
        }];
        assert!(is_host_allowed("https://gist.example.com", &allowed));
        assert!(!is_host_allowed("https://gist.example.com:8443", &allowed));
        assert!(!is_host_allowed("https://gist.example.com:443", &allowed));

        let allowed = vec![AllowedHost {
            scheme: "https".to_string(),
            host: "gist.otro.com".to_string(),
            port: Some(8443),
        }];
        assert!(is_host_allowed("https://gist.otro.com:8443", &allowed));
        assert!(!is_host_allowed("https://gist.otro.com", &allowed));
    }

    #[test]
    fn is_host_allowed_internal_host_rejected() {
        let allowed = vec![AllowedHost {
            scheme: "https".to_string(),
            host: "127.0.0.1".to_string(),
            port: None,
        }];
        assert!(!is_host_allowed("https://127.0.0.1", &allowed));
    }

    #[test]
    fn is_host_allowed_rejects_bracketed_ipv6() {
        // Aunque la allowlist contenga el host, las IPs internas se rechazan.
        for (url, host) in [
            ("http://[::1]", "::1"),
            ("http://[fe80::1]", "fe80::1"),
            ("http://[fc00::1]", "fc00::1"),
            ("http://[::ffff:127.0.0.1]", "::ffff:7f00:1"),
            ("http://[::]", "::"),
            ("http://169.254.169.254", "169.254.169.254"),
            ("http://localhost./", "localhost"),
        ] {
            let allowed = vec![AllowedHost {
                scheme: "http".to_string(),
                host: host.to_string(),
                port: None,
            }];
            assert!(
                !is_host_allowed(url, &allowed),
                "{url} debe rechazarse como host interno"
            );
        }
    }

    // =========================================================================
    // build_allowed_hosts tests (private, tested via resolve_opengist_config)
    // =========================================================================

    #[test]
    fn resolve_opengist_config_builds_allowlist_from_server_and_raw() {
        let attrs = OpengistAttributes {
            server: "https://gist.example.com".to_string(),
            username: "user".to_string(),
            gist_id: "abc123".to_string(),
            ..OpengistAttributes::default()
        };
        let site = SiteOptions {
            atareao_opengist_server: "https://gist.atareao.es".to_string(),
            atareao_opengist_username: "atareao".to_string(),
            atareao_opengist_allowed_hosts: "gist.example.com, https://gist.otro.com:8443"
                .to_string(),
        };
        let config = resolve_opengist_config(&attrs, &site).unwrap();
        // Allowlist = servidor por defecto + entradas raw (deduplicado por
        // scheme/host/port). El servidor del atributo NO se inyecta.
        assert_eq!(config.allowed_hosts.len(), 3);
        assert!(
            config
                .allowed_hosts
                .iter()
                .any(|h| h.host == "gist.atareao.es" && h.port.is_none())
        );
        assert!(
            config
                .allowed_hosts
                .iter()
                .any(|h| h.host == "gist.example.com" && h.port.is_none())
        );
        assert!(
            config
                .allowed_hosts
                .iter()
                .any(|h| h.host == "gist.otro.com" && h.port == Some(8443))
        );
    }

    // =========================================================================
    // fetch orchestration tests (GistFetcher mock)
    // =========================================================================

    /// Mock fetcher: mapa url -> respuesta (o ausencia para simular fallo de red).
    struct MockFetcher {
        routes: std::collections::HashMap<String, Option<GistResponse>>,
        calls: Vec<String>,
    }

    impl MockFetcher {
        fn new() -> Self {
            Self {
                routes: std::collections::HashMap::new(),
                calls: Vec::new(),
            }
        }

        fn ok(mut self, url: &str, body: &str) -> Self {
            self.routes.insert(
                url.to_string(),
                Some(GistResponse {
                    status: 200,
                    body: body.to_string(),
                }),
            );
            self
        }

        fn status(mut self, url: &str, status: u16, body: &str) -> Self {
            self.routes.insert(
                url.to_string(),
                Some(GistResponse {
                    status,
                    body: body.to_string(),
                }),
            );
            self
        }

        fn network_error(mut self, url: &str) -> Self {
            self.routes.insert(url.to_string(), None);
            self
        }
    }

    impl GistFetcher for MockFetcher {
        fn get(&mut self, url: &str) -> Option<GistResponse> {
            self.calls.push(url.to_string());
            self.routes.get(url).cloned().flatten()
        }
    }

    fn config_for_test(file_filter: &str) -> ResolvedOpengistConfig {
        let attrs = OpengistAttributes {
            server: "https://gist.atareao.es".to_string(),
            username: "atareao".to_string(),
            gist_id: "abc123".to_string(),
            file: file_filter.to_string(),
            ..OpengistAttributes::default()
        };
        resolve_opengist_config(&attrs, &default_site_options()).unwrap()
    }

    #[test]
    fn fetch_gist_files_success_multi_file() {
        let config = config_for_test("");
        let base = "https://gist.atareao.es/atareao/abc123";
        let embed_js = r#"var gist={"files":{"script.sh":{"raw_url":"raw/HEAD/script.sh\"},"README.md":{"raw_url":"raw/HEAD/README.md\"}}};"#;
        let mut fetcher = MockFetcher::new()
            .ok(&format!("{base}.js"), embed_js)
            .ok(
                &format!("{base}/raw/HEAD/script.sh"),
                "#!/bin/bash\necho hi",
            )
            .ok(&format!("{base}/raw/HEAD/README.md"), "# Hello");

        let result = fetch_gist_files_with(&config, &mut fetcher);

        match result {
            GistFetchResult::Files(files) => {
                assert_eq!(files.len(), 2);
                assert_eq!(files[0].filename, "script.sh");
                assert_eq!(files[0].content, "#!/bin/bash\necho hi");
                assert_eq!(files[1].filename, "README.md");
                assert_eq!(files[1].content, "# Hello");
            }
            other => panic!("expected Files, got {other:?}"),
        }
    }

    #[test]
    fn fetch_gist_files_success_single_file_filter() {
        let config = config_for_test("script.sh");
        let base = "https://gist.atareao.es/atareao/abc123";
        let embed_js = r#"raw/HEAD/script.sh\" raw/HEAD/README.md\" raw/HEAD/main.py\""#;
        let mut fetcher = MockFetcher::new()
            .ok(&format!("{base}.js"), embed_js)
            .ok(&format!("{base}/raw/HEAD/script.sh"), "echo test")
            .ok(&format!("{base}/raw/HEAD/README.md"), "# ignored")
            .ok(&format!("{base}/raw/HEAD/main.py"), "print(1)");

        let result = fetch_gist_files_with(&config, &mut fetcher);

        match result {
            GistFetchResult::Files(files) => {
                assert_eq!(files.len(), 1);
                assert_eq!(files[0].filename, "script.sh");
            }
            other => panic!("expected Files, got {other:?}"),
        }
        // The mock should not have fetched the filtered-out raw files.
        assert!(
            !fetcher
                .calls
                .iter()
                .any(|u| u.ends_with("/raw/HEAD/README.md"))
        );
        assert!(
            !fetcher
                .calls
                .iter()
                .any(|u| u.ends_with("/raw/HEAD/main.py"))
        );
    }

    #[test]
    fn fetch_gist_files_fallback_embed_script_on_js_404() {
        let config = config_for_test("");
        let base = "https://gist.atareao.es/atareao/abc123";
        let mut fetcher = MockFetcher::new().status(&format!("{base}.js"), 404, "not found");

        let result = fetch_gist_files_with(&config, &mut fetcher);

        assert_eq!(
            result,
            GistFetchResult::EmbedScript {
                script_url: format!("{base}.js"),
                gist_url: base.to_string(),
            }
        );
    }

    #[test]
    fn fetch_gist_files_fallback_on_network_error() {
        let config = config_for_test("");
        let base = "https://gist.atareao.es/atareao/abc123";
        let mut fetcher = MockFetcher::new().network_error(&format!("{base}.js"));

        let result = fetch_gist_files_with(&config, &mut fetcher);

        assert!(matches!(result, GistFetchResult::EmbedScript { .. }));
    }

    #[test]
    fn fetch_gist_files_fallback_when_no_filenames() {
        let config = config_for_test("");
        let base = "https://gist.atareao.es/atareao/abc123";
        let mut fetcher = MockFetcher::new().ok(&format!("{base}.js"), "var gist={};");

        let result = fetch_gist_files_with(&config, &mut fetcher);

        assert!(matches!(result, GistFetchResult::EmbedScript { .. }));
    }

    #[test]
    fn fetch_gist_files_fallback_when_all_raw_fail() {
        let config = config_for_test("");
        let base = "https://gist.atareao.es/atareao/abc123";
        let mut fetcher = MockFetcher::new()
            .ok(&format!("{base}.js"), r#"raw/HEAD/script.sh\""#)
            .status(&format!("{base}/raw/HEAD/script.sh"), 500, "boom");

        let result = fetch_gist_files_with(&config, &mut fetcher);

        assert!(matches!(result, GistFetchResult::EmbedScript { .. }));
    }

    #[test]
    fn fetch_gist_files_partial_success_keeps_available_files() {
        let config = config_for_test("");
        let base = "https://gist.atareao.es/atareao/abc123";
        let embed_js = r#"raw/HEAD/script.sh\" raw/HEAD/missing.md\""#;
        let mut fetcher = MockFetcher::new()
            .ok(&format!("{base}.js"), embed_js)
            .ok(&format!("{base}/raw/HEAD/script.sh"), "echo ok")
            .status(&format!("{base}/raw/HEAD/missing.md"), 404, "nf");

        let result = fetch_gist_files_with(&config, &mut fetcher);

        match result {
            GistFetchResult::Files(files) => {
                assert_eq!(files.len(), 1);
                assert_eq!(files[0].filename, "script.sh");
            }
            other => panic!("expected Files, got {other:?}"),
        }
    }

    #[test]
    fn fetch_gist_files_host_blocked_returns_error() {
        // Build a config whose server host is not in the allowlist.
        let mut config = config_for_test("");
        config.allowed_hosts.clear();
        let mut fetcher = MockFetcher::new();

        let result = fetch_gist_files_with(&config, &mut fetcher);

        assert_eq!(result, GistFetchResult::HostNotAllowed);
        // No HTTP call should have been attempted.
        assert!(fetcher.calls.is_empty());
    }

    #[test]
    fn fetch_gist_files_skips_traversal_names() {
        let config = config_for_test("");
        let base = "https://gist.atareao.es/atareao/abc123";
        let embed_js = r#"raw/HEAD/..\" raw/HEAD/ok.sh\""#;
        let mut fetcher = MockFetcher::new()
            .ok(&format!("{base}.js"), embed_js)
            .ok(&format!("{base}/raw/HEAD/ok.sh"), "safe");

        let result = fetch_gist_files_with(&config, &mut fetcher);

        match result {
            GistFetchResult::Files(files) => {
                assert_eq!(files.len(), 1);
                assert_eq!(files[0].filename, "ok.sh");
            }
            other => panic!("expected Files, got {other:?}"),
        }
        // El nombre `..` no debe generar petición.
        assert!(!fetcher.calls.iter().any(|u| u.ends_with("/..")));
    }

    #[test]
    fn fetch_gist_files_file_filter_without_match_falls_back_to_embed() {
        // Un `file` que no casa con ningún archivo del gist no genera petición
        // raw: cae al embed, igual que el legacy.
        let config = config_for_test("c.py");
        let base = "https://gist.atareao.es/atareao/abc123";
        let mut fetcher = MockFetcher::new()
            .ok(&format!("{base}.js"), r#"raw/HEAD/a.sh\" raw/HEAD/b.md\""#)
            .ok(&format!("{base}/raw/HEAD/a.sh"), "echo a")
            .ok(&format!("{base}/raw/HEAD/b.md"), "# b");

        let result = fetch_gist_files_with(&config, &mut fetcher);

        assert_eq!(
            result,
            GistFetchResult::EmbedScript {
                script_url: format!("{base}.js"),
                gist_url: base.to_string(),
            }
        );
        assert!(
            !fetcher.calls.iter().any(|u| u.contains("/raw/HEAD/")),
            "no debe pedir raw: {:?}",
            fetcher.calls
        );
    }

    #[test]
    fn fetch_gist_files_redirect_301_falls_back_without_raw_fetch() {
        // Sin seguir redirects (`redirection: 0`): un 3xx en el embed cae al
        // embed y no se intenta ninguna pasada raw.
        let config = config_for_test("");
        let base = "https://gist.atareao.es/atareao/abc123";
        let mut fetcher = MockFetcher::new()
            .status(&format!("{base}.js"), 301, "")
            .ok(&format!("{base}/raw/HEAD/a.sh"), "echo a");

        let result = fetch_gist_files_with(&config, &mut fetcher);

        assert_eq!(
            result,
            GistFetchResult::EmbedScript {
                script_url: format!("{base}.js"),
                gist_url: base.to_string(),
            }
        );
        assert_eq!(fetcher.calls, vec![format!("{base}.js")]);
    }

    #[test]
    fn gist_id_with_special_chars_is_encoded_end_to_end() {
        // El gist_id se codifica en todas las URLs que se piden (embed y raw),
        // no solo en el helper `build_gist_url`.
        let attrs = OpengistAttributes {
            server: "https://gist.atareao.es".to_string(),
            username: "atareao".to_string(),
            gist_id: "a/b?c#d".to_string(),
            ..OpengistAttributes::default()
        };
        let config = resolve_opengist_config(&attrs, &default_site_options()).unwrap();
        let encoded = "https://gist.atareao.es/atareao/a%2Fb%3Fc%23d";
        let mut fetcher = MockFetcher::new()
            .ok(&format!("{encoded}.js"), r#"raw/HEAD/a.sh\""#)
            .ok(&format!("{encoded}/raw/HEAD/a.sh"), "echo a");

        let result = fetch_gist_files_with(&config, &mut fetcher);

        assert!(matches!(result, GistFetchResult::Files(_)));
        assert_eq!(
            fetcher.calls,
            vec![format!("{encoded}.js"), format!("{encoded}/raw/HEAD/a.sh"),]
        );
    }

    // =========================================================================
    // is_safe_filename tests
    // =========================================================================

    #[test]
    fn is_safe_filename_rejects_traversal_and_separators() {
        assert!(!is_safe_filename(""));
        assert!(!is_safe_filename("."));
        assert!(!is_safe_filename(".."));
        assert!(!is_safe_filename("a/b"));
        assert!(!is_safe_filename("a\\b"));
        assert!(!is_safe_filename("a\tb"));
        assert!(is_safe_filename("ok.sh"));
        assert!(is_safe_filename("README.md"));
    }

    // =========================================================================
    // render_opengist_html tests
    // =========================================================================

    #[test]
    fn render_opengist_html_gist_multi_file() {
        let files = vec![
            GistFile {
                filename: "script.sh".to_string(),
                content: "#!/bin/bash\necho hi".to_string(),
            },
            GistFile {
                filename: "README.md".to_string(),
                content: "# Hello".to_string(),
            },
        ];
        let render = OpengistRender::Gist {
            files,
            gist_url: "https://gist.atareao.es/atareao/abc123".to_string(),
            theme: OpengistTheme::Auto,
        };
        let html = render_opengist_html(&render);
        assert!(html.contains("data-theme=\"auto\""));
        assert_eq!(
            html.matches("<div class=\"atareao-opengist-file\">")
                .count(),
            2
        );
        assert!(html.contains("id=\"atareao-opengist-"));
        assert!(html.contains("atareao-opengist-dot-red"));
        assert!(html.contains("atareao-opengist-dot-yellow"));
        assert!(html.contains("atareao-opengist-dot-green"));
        assert!(html.contains("atareao-opengist-toggle"));
        assert!(!html.contains("onclick="));
        assert!(html.contains("atareao-opengist-code-container"));
        assert!(html.contains("data-filename=\"script.sh\""));
        assert!(html.contains("data-filename=\"README.md\""));
        assert!(html.contains("<pre class=\"atareao-opengist-code\"><code>"));
        assert!(html.contains("#!/bin/bash"));
        assert!(html.contains("# Hello"));
    }

    #[test]
    fn render_opengist_html_gist_single_file_with_filter() {
        let files = vec![GistFile {
            filename: "script.sh".to_string(),
            content: "echo test".to_string(),
        }];
        let render = OpengistRender::Gist {
            files,
            gist_url: "https://gist.atareao.es/atareao/abc123".to_string(),
            theme: OpengistTheme::Dark,
        };
        let html = render_opengist_html(&render);
        assert!(html.contains("data-theme=\"dark\""));
        assert_eq!(
            html.matches("<div class=\"atareao-opengist-file\">")
                .count(),
            1
        );
    }

    #[test]
    fn render_opengist_html_empty_content() {
        let files = vec![GistFile {
            filename: "empty.txt".to_string(),
            content: String::new(),
        }];
        let render = OpengistRender::Gist {
            files,
            gist_url: "https://gist.atareao.es/atareao/abc123".to_string(),
            theme: OpengistTheme::Auto,
        };
        let html = render_opengist_html(&render);
        assert!(html.contains("<pre class=\"atareao-opengist-code\"><code></code></pre>"));
    }

    #[test]
    fn render_opengist_html_embed_fallback() {
        let render = OpengistRender::Embed {
            script_url: "https://gist.atareao.es/atareao/abc123.js".to_string(),
            gist_url: "https://gist.atareao.es/atareao/abc123".to_string(),
            theme: OpengistTheme::Light,
        };
        let html = render_opengist_html(&render);
        assert!(html.contains("data-theme=\"light\""));
        assert!(
            html.contains("<script src=\"https://gist.atareao.es/atareao/abc123.js\"></script>")
        );
        assert!(html.contains("<noscript>"));
        assert!(html.contains("Ver gist en OpenGist"));
    }

    #[test]
    fn render_opengist_html_placeholder() {
        let render = OpengistRender::Placeholder("Configuración incompleta".to_string());
        let html = render_opengist_html(&render);
        assert!(html.contains("atareao-opengist-placeholder"));
        assert!(html.contains("Configuración incompleta"));
    }

    #[test]
    fn render_opengist_html_escapes_html() {
        let files = vec![GistFile {
            filename: "test<script>.js".to_string(),
            content: "<script>alert(1)</script>".to_string(),
        }];
        let render = OpengistRender::Gist {
            files,
            gist_url: "https://gist.example.com/user/id".to_string(),
            theme: OpengistTheme::Auto,
        };
        let html = render_opengist_html(&render);
        assert!(html.contains("test&lt;script&gt;.js"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<script>"));
    }

    #[test]
    fn render_opengist_html_escapes_filename_special_chars() {
        let files = vec![GistFile {
            filename: "a&b\"c'd<e".to_string(),
            content: "x".to_string(),
        }];
        let render = OpengistRender::Gist {
            files,
            gist_url: "https://gist.example.com/user/id".to_string(),
            theme: OpengistTheme::Auto,
        };
        let html = render_opengist_html(&render);
        assert!(html.contains("a&amp;b&quot;c&#x27;d&lt;e"));
    }

    #[test]
    fn render_opengist_html_gist_container_has_data_filename() {
        let files = vec![GistFile {
            filename: "script.sh".to_string(),
            content: "echo hi".to_string(),
        }];
        let render = OpengistRender::Gist {
            files,
            gist_url: "https://gist.example.com/user/id".to_string(),
            theme: OpengistTheme::Auto,
        };
        let html = render_opengist_html(&render);
        assert!(html.contains(
            "<div class=\"atareao-opengist-code-container\" data-filename=\"script.sh\">"
        ));
        // S5: el `<pre>`/`<code>` no se tocan al añadir `data-filename`.
        assert!(html.contains("<pre class=\"atareao-opengist-code\"><code>"));
        assert!(!html.contains("<pre class=\"atareao-opengist-code\" data-filename"));
        assert!(!html.contains("<code data-filename"));
    }

    #[test]
    fn render_opengist_html_gist_data_filename_escaped() {
        let files = vec![GistFile {
            filename: "<x>&\"".to_string(),
            content: "x".to_string(),
        }];
        let render = OpengistRender::Gist {
            files,
            gist_url: "https://gist.example.com/user/id".to_string(),
            theme: OpengistTheme::Auto,
        };
        let html = render_opengist_html(&render);
        assert!(html.contains("data-filename=\"&lt;x&gt;&amp;&quot;\""));
        // El atributo no se rompe: el nombre crudo nunca llega al markup.
        assert!(!html.contains("data-filename=\"<x>"));
    }

    #[test]
    fn render_opengist_html_gist_has_no_inline_onclick() {
        let files = vec![GistFile {
            filename: "script.sh".to_string(),
            content: "echo hi".to_string(),
        }];
        let render = OpengistRender::Gist {
            files,
            gist_url: "https://gist.example.com/user/id".to_string(),
            theme: OpengistTheme::Auto,
        };
        let html = render_opengist_html(&render);
        assert!(!html.contains("onclick="));
        // El botón sigue presente y accesible; solo cambia de dónde viene el JS.
        assert!(html.contains("class=\"atareao-opengist-toggle\""));
        assert!(html.contains("type=\"button\""));
        assert!(html.contains("aria-expanded=\"false\""));
        assert!(html.contains("atareao-opengist-toggle-text"));
    }

    // =========================================================================
    // build_gist_url / extract_gist_filenames (pure helpers)
    // =========================================================================

    #[test]
    fn build_gist_url_trims_trailing_slash() {
        assert_eq!(
            build_gist_url("https://gist.atareao.es/", "atareao", "abc123"),
            "https://gist.atareao.es/atareao/abc123"
        );
    }

    #[test]
    fn build_gist_url_percent_encodes_segments() {
        assert_eq!(
            build_gist_url("https://gist.example.com", "user name", "a/b"),
            "https://gist.example.com/user%20name/a%2Fb"
        );
    }

    #[test]
    fn extract_gist_filenames_dedups_and_orders() {
        let js = r#"raw/HEAD/a.sh\" raw/HEAD/b.md\" raw/HEAD/a.sh\" raw/HEAD/sub/c.py\""#;
        assert_eq!(
            extract_gist_filenames(js),
            vec!["a.sh".to_string(), "b.md".to_string(), "c.py".to_string()]
        );
    }

    #[test]
    fn extract_gist_filenames_empty_when_none() {
        assert!(extract_gist_filenames("var gist={};").is_empty());
    }

    #[test]
    fn extract_gist_filenames_empty_after_needle() {
        // El patrón aparece al final sin nombre: no debe romper ni devolver nada.
        assert!(extract_gist_filenames("raw/HEAD/").is_empty());
    }

    // =========================================================================
    // php_attrs_to_json tests
    // =========================================================================

    #[test]
    fn php_attrs_to_json_maps_camel_case_and_types() {
        let mut attrs = PhpArray::new();
        attrs.insert(
            Key::from_bytes(b"gistId".to_vec()),
            Value::String(b"abc".to_vec()),
        );
        attrs.insert(
            Key::from_bytes(b"theme".to_vec()),
            Value::String(b"dark".to_vec()),
        );
        attrs.insert(Key::from_bytes(b"file".to_vec()), Value::Int(42));
        attrs.insert(Key::from_bytes(b"server".to_vec()), Value::Bool(true));

        let json = php_attrs_to_json(&attrs);
        let parsed = parse_opengist_attributes(&json).unwrap();
        assert_eq!(parsed.gist_id, "abc");
        assert_eq!(parsed.theme, OpengistTheme::Dark);
        assert_eq!(parsed.file, "42");
        // `Bool` no es string/int → se omite y aplica el default.
        assert_eq!(parsed.server, "");
    }

    // =========================================================================
    // render_opengist_block pipeline tests (mock GistFetcher)
    // =========================================================================

    #[test]
    fn render_opengist_block_placeholder_when_config_incomplete() {
        let site = default_site_options();
        let attrs = json!({});
        let mut fetcher = MockFetcher::new();
        let html = render_opengist_block(&attrs, &site, &mut fetcher);
        assert!(html.contains("atareao-opengist-placeholder"));
        assert!(html.contains("Configuración de OpenGist incompleta"));
    }

    #[test]
    fn render_opengist_block_placeholder_when_default_host_internal() {
        let site = SiteOptions {
            atareao_opengist_server: "http://[::1]".to_string(),
            atareao_opengist_username: "atareao".to_string(),
            atareao_opengist_allowed_hosts: "".to_string(),
        };
        let attrs = json!({ "gistId": "abc123" });
        let mut fetcher = MockFetcher::new();
        let html = render_opengist_block(&attrs, &site, &mut fetcher);
        assert!(html.contains("no está permitido"));
        assert!(fetcher.calls.is_empty());
    }

    #[test]
    fn render_opengist_block_gist_html_on_fetch_success() {
        let site = default_site_options();
        let attrs = json!({ "gistId": "abc123" });
        let base = "https://gist.atareao.es/atareao/abc123";
        let mut fetcher = MockFetcher::new()
            .ok(&format!("{base}.js"), r#"raw/HEAD/script.sh\""#)
            .ok(&format!("{base}/raw/HEAD/script.sh"), "echo hi");

        let html = render_opengist_block(&attrs, &site, &mut fetcher);

        assert!(html.contains("atareao-opengist-file"));
        assert!(html.contains("echo hi"));
    }

    #[test]
    fn render_opengist_block_embed_html_on_fetch_failure() {
        let site = default_site_options();
        let attrs = json!({ "gistId": "abc123" });
        let base = "https://gist.atareao.es/atareao/abc123";
        let mut fetcher = MockFetcher::new().network_error(&format!("{base}.js"));

        let html = render_opengist_block(&attrs, &site, &mut fetcher);

        assert!(html.contains("<script src="));
        assert!(html.contains(".js"));
        assert!(html.contains("Ver gist en OpenGist"));
    }

    #[test]
    fn render_from_fetch_maps_host_not_allowed_to_placeholder() {
        // Los errores de configuración ya no viajan por `GistFetchResult`: se
        // resuelven en `render_opengist_block` desde `OpengistError`.
        let render = render_from_fetch(
            GistFetchResult::HostNotAllowed,
            "https://gist.example.com/u/id".to_string(),
            OpengistTheme::Auto,
        );
        assert_eq!(
            render,
            OpengistRender::Placeholder(HOST_NOT_ALLOWED.to_string())
        );
    }

    // =========================================================================
    // register_opengist_render_callback integration test
    // =========================================================================

    /// Construye la respuesta HTTP fake que `pre_http_request` debe devolver.
    fn http_response_value(status: u16, body: &str) -> Value {
        http_response_value_bytes(status, body.as_bytes().to_vec())
    }

    /// Igual que [`http_response_value`], pero con bytes arbitrarios (no UTF-8).
    fn http_response_value_bytes(status: u16, body: Vec<u8>) -> Value {
        let mut arr = PhpArray::new();
        arr.insert(Key::from_bytes(b"body".to_vec()), Value::String(body));
        let mut resp = PhpArray::new();
        resp.insert(
            Key::from_bytes(b"code".to_vec()),
            Value::Int(i64::from(status)),
        );
        resp.insert(
            Key::from_bytes(b"message".to_vec()),
            Value::String(b"OK".to_vec()),
        );
        arr.insert(Key::from_bytes(b"response".to_vec()), Value::Array(resp));
        Value::Array(arr)
    }

    #[test]
    fn register_opengist_render_callback_renders_gist_through_filter() {
        let mut cx = TestCtx::new();
        cx.set_option("atareao_opengist_server", "https://gist.example.com");
        cx.set_option("atareao_opengist_username", "atareao");
        cx.set_option("atareao_opengist_allowed_hosts", "");

        register_opengist_render_callback(&mut cx);
        assert!(has_filter(&mut cx, "render_block_atareao/opengist"));

        // Ojo: `pre_http_request` corta antes de `wp_http_validate_url`, así que
        // este test valida el pipeline y la construcción de URLs, NO la capa
        // SSRF del cliente (esa la cubren los tests de allowlist/`is_internal_host`).
        // Falseamos `pre_http_request` con el embed `.js` y el raw.
        let base = "https://gist.example.com/atareao/abc123";
        let mut routes: std::collections::HashMap<String, Value> = std::collections::HashMap::new();
        routes.insert(
            format!("{base}.js"),
            http_response_value(200, r#"raw/HEAD/script.sh\""#),
        );
        routes.insert(
            format!("{base}/raw/HEAD/script.sh"),
            http_response_value(200, "echo hi"),
        );
        let routes = std::sync::Arc::new(routes);
        let routes_for_filter = std::sync::Arc::clone(&routes);
        wprs_sdk::hooks::add_filter_dynamic(
            &mut cx,
            "pre_http_request",
            10,
            3,
            move |_cx, args| {
                // `args[0]` es el valor del filtro, `args[1]` los request args y
                // `args[2]` la URL (mismo reparto que `apply_filters(value, args)`).
                let url = match args.get(2) {
                    Some(Value::String(bytes)) => String::from_utf8_lossy(bytes).into_owned(),
                    _ => String::new(),
                };
                routes_for_filter
                    .get(&url)
                    .cloned()
                    .unwrap_or_else(|| http_response_value(404, "not found"))
            },
        );

        // Bloque parseado con `blockName` y `attrs`.
        let mut attrs = PhpArray::new();
        attrs.insert(
            Key::from_bytes(b"username".to_vec()),
            Value::String(b"atareao".to_vec()),
        );
        attrs.insert(
            Key::from_bytes(b"gistId".to_vec()),
            Value::String(b"abc123".to_vec()),
        );
        let mut block = PhpArray::new();
        block.insert(
            Key::from_bytes(b"blockName".to_vec()),
            Value::String(b"atareao/opengist".to_vec()),
        );
        block.insert(Key::from_bytes(b"attrs".to_vec()), Value::Array(attrs));
        let block_value = Value::Array(block);

        let out = apply_filters_dynamic(
            &mut cx,
            "render_block_atareao/opengist",
            Value::String(Vec::new()),
            &[block_value, Value::Null],
        );
        let html = match out {
            Value::String(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            other => panic!("expected String, got {other:?}"),
        };
        assert!(html.contains("atareao-opengist-file"));
        assert!(html.contains("echo hi"));
    }

    #[test]
    fn wp_gist_fetcher_replaces_invalid_utf8_with_replacement_char() {
        // Cubre el `String::from_utf8_lossy` real del fetcher de producción: los
        // bytes no-UTF8 se sustituyen por U+FFFD en lugar de perder la respuesta.
        let mut cx = TestCtx::new();
        wprs_sdk::hooks::add_filter_dynamic(&mut cx, "pre_http_request", 10, 3, |_cx, _args| {
            http_response_value_bytes(200, b"f\xFF\xFEg".to_vec())
        });

        let mut fetcher = WpGistFetcher { cx: &mut cx };
        let response = fetcher
            .get("https://gist.example.com/atareao/abc123.js")
            .expect("la respuesta fake siempre existe");

        assert_eq!(response.status, 200);
        assert_eq!(response.body, "f\u{FFFD}\u{FFFD}g");
    }
}
