//! Podcast Player block — server-side render for `atareao/podcast-player`.
//!
//! Provides an `<audio>` player with enclosure URL, theme, formatted duration
//! and an optional download link, plus a fallback when no playable enclosure is
//! available. No client-side JavaScript: the whole player is server-rendered.

use crate::AtareaoContext;
use crate::html::escape_html;
use crate::meta::{AUDIO_META, DOWNLOAD_URL_META, DURATION_META};
use serde_json::Value as Json;
use wprs_sdk::php::Value;

/// Tema visual del reproductor (`theme` en `block.json`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PodcastTheme {
    Light,
    Dark,
    /// Valor por defecto y destino de cualquier valor desconocido.
    #[default]
    Auto,
}

impl PodcastTheme {
    /// Slug emitido en `data-theme` y aceptado por `block.json`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Auto => "auto",
        }
    }

    /// Parseo tolerante: cualquier valor fuera del enum cae a [`Self::Auto`].
    fn parse(raw: &str) -> Self {
        match raw.trim() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::Auto,
        }
    }
}

/// Atributos del bloque `atareao/podcast-player`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct PodcastPlayerAttributes {
    /// Atributo `postId`: episodio fijado a mano en el editor.
    pub post_id: u32,
    /// Atributo `episodeId`: puede llegar resuelto por Block Bindings.
    pub episode_id: u32,
    pub auto_play: bool,
    pub show_download: bool,
    pub theme: PodcastTheme,
}

impl Default for PodcastPlayerAttributes {
    /// Los defaults declarados en `block.json`; el editor y el SSR deben
    /// coincidir con ellos.
    fn default() -> Self {
        Self {
            post_id: 0,
            episode_id: 0,
            auto_play: false,
            show_download: true,
            theme: PodcastTheme::Auto,
        }
    }
}

/// Episodio resuelto para el render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PodcastEpisode {
    pub id: u32,
    pub enclosure_url: Option<String>,
    pub duration_seconds: Option<u32>,
    pub download_url: Option<String>,
}

/// Solo las URLs absolutas `http`/`https` se emiten como `src`/`href`.
///
/// Rechaza `javascript:`, `data:` y cualquier URL relativa o sin host.
fn is_safe_url(url: &str) -> bool {
    match url::Url::parse(url) {
        Ok(parsed) => matches!(parsed.scheme(), "http" | "https") && parsed.host().is_some(),
        Err(_) => false,
    }
}

/// Resultado del render server-side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PodcastPlayerRender {
    /// Reproductor con `<audio>` y enclosure.
    Player {
        enclosure_url: String,
        duration: String,
    },
    /// Fallback sin enclosure: sin `<audio>`.
    Fallback,
}

/// Devuelve m:ss (ej. 3:45). Para >59 min produce minutos acumulados (ej. 125:30), no H:MM:SS.
/// `None` o valor inválido → `"0:00"`.
pub fn format_duration(seconds: Option<u32>) -> String {
    let secs = seconds.unwrap_or(0);
    let minutes = secs / 60;
    let remaining_seconds = secs % 60;
    format!("{}:{:02}", minutes, remaining_seconds)
}

/// URL reproducible del episodio: solo `http`/`https` con host. Único punto
/// que decide si el episodio se puede reproducir.
fn playable_enclosure(episode: &PodcastEpisode) -> Option<&str> {
    episode
        .enclosure_url
        .as_deref()
        .filter(|url| is_safe_url(url))
}

/// Decisión player/fallback que ejercita la suite de tests (`S1`–`S5`).
///
/// No participa en el camino de producción: [`render_podcast_player_html`] usa
/// [`playable_enclosure`] y escapa la URL prestada, sin clonarla. Se conserva
/// (privada, solo en builds de test) por compatibilidad con esos tests.
#[cfg(test)]
fn render_podcast_player(
    _attrs: &PodcastPlayerAttributes,
    episode: &PodcastEpisode,
) -> PodcastPlayerRender {
    match playable_enclosure(episode) {
        Some(url) => PodcastPlayerRender::Player {
            enclosure_url: url.to_owned(),
            duration: format_duration(episode.duration_seconds),
        },
        None => PodcastPlayerRender::Fallback,
    }
}

/// Contenedor del fallback: sin `<audio>` y con el tema resuelto.
fn render_fallback_html(theme: PodcastTheme) -> String {
    format!(
        r#"<div class="wp-block-atareao-podcast-player" data-theme="{}"><div class="fallback">No audio available</div></div>"#,
        theme.as_str()
    )
}

/// Enlace de descarga, solo con `showDownload` y una `_download_url` segura.
fn download_link(attrs: &PodcastPlayerAttributes, episode: &PodcastEpisode) -> Option<String> {
    if !attrs.show_download {
        return None;
    }
    let href = episode
        .download_url
        .as_deref()
        .filter(|url| is_safe_url(url))?;
    Some(format!(
        r#"<a class="download" href="{}" download>Descargar</a>"#,
        escape_html(href)
    ))
}

/// HTML server-side del bloque (envuelve el render con las clases del bloque).
///
/// Única entrada pública del render: resuelve player vs fallback, escapa la
/// URL prestada (sin clonarla) y compone `<audio>`, duración y descarga.
pub fn render_podcast_player_html(
    attrs: &PodcastPlayerAttributes,
    episode: &PodcastEpisode,
) -> String {
    let Some(url) = playable_enclosure(episode) else {
        return render_fallback_html(attrs.theme);
    };

    let autoplay = if attrs.auto_play { " autoplay" } else { "" };
    let duration = format_duration(episode.duration_seconds);
    let download = download_link(attrs, episode).unwrap_or_default();
    format!(
        r#"<div class="wp-block-atareao-podcast-player" data-theme="{}"><audio controls preload="metadata" src="{}"{autoplay}></audio><div class="duration">{duration}</div>{download}</div>"#,
        attrs.theme.as_str(),
        escape_html(url)
    )
}

/// Id del post del episodio: `episodeId` → `postId` → ninguno (D2).
fn episode_post_id(attrs: &PodcastPlayerAttributes) -> Option<u32> {
    [attrs.episode_id, attrs.post_id]
        .into_iter()
        .find(|id| *id != 0)
}

/// Lee un meta no vacío del post.
fn meta_value<C: AtareaoContext>(cx: &mut C, post_id: u32, key: &str) -> Option<String> {
    cx.host_get_post_meta(i64::from(post_id), key)
        .filter(|value| !value.trim().is_empty())
}

/// Construye el episodio desde los metas del CPT (`mp3-url`, `duration`,
/// `_download_url`); `None` cuando ni `episodeId` ni `postId` apuntan a nada.
pub fn episode_from_meta<C: AtareaoContext>(
    cx: &mut C,
    attrs: &PodcastPlayerAttributes,
) -> Option<PodcastEpisode> {
    let post_id = episode_post_id(attrs)?;
    Some(PodcastEpisode {
        id: post_id,
        enclosure_url: meta_value(cx, post_id, AUDIO_META),
        duration_seconds: meta_value(cx, post_id, DURATION_META)
            .and_then(|raw| raw.trim().parse::<u32>().ok()),
        download_url: meta_value(cx, post_id, DOWNLOAD_URL_META),
    })
}

/// HTML del bloque a partir de sus atributos, resolviendo el episodio en el
/// host. Sin episodio resoluble devuelve el fallback (sin panics).
pub fn render_podcast_block_html<C: AtareaoContext>(
    cx: &mut C,
    attrs: &PodcastPlayerAttributes,
) -> String {
    match episode_from_meta(cx, attrs) {
        Some(episode) => render_podcast_player_html(attrs, &episode),
        None => render_fallback_html(attrs.theme),
    }
}

/// `u32` estricto, equivalente a `str::parse::<u32>()`: `"42abc"` y `-7` no
/// pasan. Números JSON (incluidos floats integrales no negativos, como llegan
/// a veces desde el editor) y cadenas numéricas (camino de Block Bindings) sí.
fn parse_u32(value: Option<&Json>) -> Option<u32> {
    match value? {
        Json::Number(number) => {
            if let Some(raw) = number.as_u64() {
                return u32::try_from(raw).ok();
            }
            let float = number.as_f64()?;
            let integral = float.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&float);
            integral.then_some(float as u32)
        }
        Json::String(raw) => raw.trim().parse::<u32>().ok(),
        _ => None,
    }
}

/// Parsea los atributos del bloque con tolerancia a basura: los valores que no
/// encajan conservan el default de `block.json`.
pub fn parse_podcast_attributes(raw: &Json) -> PodcastPlayerAttributes {
    let defaults = PodcastPlayerAttributes::default();
    PodcastPlayerAttributes {
        post_id: parse_u32(raw.get("postId")).unwrap_or(defaults.post_id),
        episode_id: parse_u32(raw.get("episodeId")).unwrap_or(defaults.episode_id),
        auto_play: raw
            .get("autoPlay")
            .and_then(Json::as_bool)
            .unwrap_or(defaults.auto_play),
        show_download: raw
            .get("showDownload")
            .and_then(Json::as_bool)
            .unwrap_or(defaults.show_download),
        theme: raw
            .get("theme")
            .and_then(Json::as_str)
            .map_or(defaults.theme, PodcastTheme::parse),
    }
}

/// Extrae `args[1]['attrs']` del filtro `render_block` como JSON plano.
fn block_attrs_json(args: &[Value]) -> Json {
    let Some(Value::Array(block)) = args.get(1) else {
        return Json::Object(serde_json::Map::new());
    };
    let Some(Value::Array(attrs)) = block.get_bytes(b"attrs") else {
        return Json::Object(serde_json::Map::new());
    };
    let mut map = serde_json::Map::new();
    for name in ["postId", "episodeId", "autoPlay", "showDownload", "theme"] {
        let Some(value) = attrs.get_bytes(name.as_bytes()) else {
            continue;
        };
        let json = match value {
            Value::Int(int) => Json::from(*int),
            Value::Float(float) => Json::from(*float),
            Value::Bool(flag) => Json::Bool(*flag),
            Value::String(bytes) => Json::String(String::from_utf8_lossy(bytes).into_owned()),
            _ => continue,
        };
        map.insert(name.to_owned(), json);
    }
    Json::Object(map)
}

/// Registra el render dinámico del bloque:
/// `add_filter("render_block_atareao/podcast-player", …)`.
pub fn register_podcast_render_callback<C: AtareaoContext + 'static>(cx: &mut C) {
    wprs_sdk::hooks::add_filter_dynamic(
        cx,
        "render_block_atareao/podcast-player",
        10,
        3,
        |cx, args| {
            let attrs = parse_podcast_attributes(&block_attrs_json(args));
            Value::String(render_podcast_block_html(cx, &attrs).into_bytes())
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpts::PODCAST;
    use crate::meta::{AUDIO_META, DOWNLOAD_URL_META, DURATION_META};
    use crate::test_support::{MockPost, TestCtx};
    use serde_json::json;
    use wprs_sdk::hooks::{apply_filters_dynamic, has_filter};
    use wprs_sdk::php::{Key, PhpArray};

    // =========================================================================
    // format_duration tests
    // =========================================================================

    #[test]
    fn format_duration_some_225_returns_3_45() {
        assert_eq!(format_duration(Some(225)), "3:45");
    }

    #[test]
    fn format_duration_some_0_returns_0_00() {
        assert_eq!(format_duration(Some(0)), "0:00");
    }

    #[test]
    fn format_duration_none_returns_0_00() {
        assert_eq!(format_duration(None), "0:00");
    }

    // =========================================================================
    // render_podcast_player tests (S1, S2, S3, S5)
    // =========================================================================

    /// S1 — Render con enclosure y duración
    #[test]
    fn render_podcast_player_with_enclosure_and_duration() {
        let attrs = PodcastPlayerAttributes {
            episode_id: 7,
            ..Default::default()
        };
        let episode = PodcastEpisode {
            id: 7,
            enclosure_url: Some("https://example.com/ep.mp3".to_string()),
            duration_seconds: Some(225),
            download_url: None,
        };

        let result = render_podcast_player(&attrs, &episode);

        assert_eq!(
            result,
            PodcastPlayerRender::Player {
                enclosure_url: "https://example.com/ep.mp3".to_string(),
                duration: "3:45".to_string(),
            }
        );
    }

    /// S2 — Render con enclosure sin duración
    #[test]
    fn render_podcast_player_with_enclosure_no_duration() {
        let attrs = PodcastPlayerAttributes {
            episode_id: 42,
            ..Default::default()
        };
        let episode = PodcastEpisode {
            id: 42,
            enclosure_url: Some("https://example.com/ep2.mp3".to_string()),
            duration_seconds: None,
            download_url: None,
        };

        let result = render_podcast_player(&attrs, &episode);

        assert_eq!(
            result,
            PodcastPlayerRender::Player {
                enclosure_url: "https://example.com/ep2.mp3".to_string(),
                duration: "0:00".to_string(),
            }
        );
    }

    /// S3 — Fallback sin enclosure
    #[test]
    fn render_podcast_player_fallback_when_no_enclosure() {
        let attrs = PodcastPlayerAttributes {
            episode_id: 99,
            ..Default::default()
        };
        let episode = PodcastEpisode {
            id: 99,
            enclosure_url: None,
            duration_seconds: Some(300),
            download_url: None,
        };

        let result = render_podcast_player(&attrs, &episode);

        assert_eq!(result, PodcastPlayerRender::Fallback);
    }

    /// S5 — episodeId inexistente → Fallback (simulado con enclosure_url = None)
    #[test]
    fn render_podcast_player_fallback_when_episode_not_found() {
        let attrs = PodcastPlayerAttributes {
            episode_id: 999,
            ..Default::default()
        };
        // Simulamos que el episodio no existe (o no tiene enclosure)
        let episode = PodcastEpisode {
            id: 999,
            enclosure_url: None,
            duration_seconds: None,
            download_url: None,
        };

        let result = render_podcast_player(&attrs, &episode);

        assert_eq!(result, PodcastPlayerRender::Fallback);
    }

    // =========================================================================
    // render_podcast_player_html tests
    // =========================================================================

    /// S1 — HTML contiene <audio>, controls, src
    #[test]
    fn render_podcast_player_html_contains_audio_controls_src() {
        let attrs = PodcastPlayerAttributes {
            episode_id: 7,
            ..Default::default()
        };
        let episode = PodcastEpisode {
            id: 7,
            enclosure_url: Some("https://example.com/ep.mp3".to_string()),
            duration_seconds: Some(225),
            download_url: None,
        };

        let html = render_podcast_player_html(&attrs, &episode);

        assert!(html.contains("<audio"), "HTML must contain <audio tag");
        assert!(
            html.contains("controls"),
            "HTML must contain controls attribute"
        );
        assert!(
            html.contains("src=\"https://example.com/ep.mp3\""),
            "HTML must contain src with enclosure URL"
        );
    }

    /// S3 — Fallback HTML no contiene <audio>
    #[test]
    fn render_podcast_player_html_fallback_no_audio_tag() {
        let attrs = PodcastPlayerAttributes {
            episode_id: 99,
            ..Default::default()
        };
        let episode = PodcastEpisode {
            id: 99,
            enclosure_url: None,
            duration_seconds: Some(300),
            download_url: None,
        };

        let html = render_podcast_player_html(&attrs, &episode);

        assert!(
            !html.contains("<audio"),
            "Fallback HTML must not contain <audio tag"
        );
    }

    // =========================================================================
    // Edge cases from spec
    // =========================================================================

    /// Enclosure vacío (Some("")) → tratado como sin enclosure → Fallback
    #[test]
    fn render_podcast_player_empty_enclosure_is_fallback() {
        let attrs = PodcastPlayerAttributes {
            episode_id: 10,
            ..Default::default()
        };
        let episode = PodcastEpisode {
            id: 10,
            enclosure_url: Some("".to_string()),
            duration_seconds: Some(100),
            download_url: None,
        };

        let result = render_podcast_player(&attrs, &episode);

        assert_eq!(result, PodcastPlayerRender::Fallback);
    }

    // =========================================================================
    // parse_podcast_attributes tests (Requirement: SSR del reproductor)
    // =========================================================================

    /// `{}` cae a los defaults que declara `block.json`.
    #[test]
    fn parse_podcast_attributes_defaults() {
        let attrs = parse_podcast_attributes(&json!({}));

        assert_eq!(attrs.post_id, 0);
        assert_eq!(attrs.episode_id, 0);
        assert!(!attrs.auto_play);
        assert!(attrs.show_download, "showDownload nace en true");
        assert_eq!(attrs.theme, PodcastTheme::Auto);
        assert_eq!(attrs, PodcastPlayerAttributes::default());
    }

    /// `episodeId` llega como número desde el editor y como cadena numérica
    /// desde el camino de Block Bindings.
    #[test]
    fn parse_podcast_attributes_reads_episode_id_from_number_and_string() {
        assert_eq!(
            parse_podcast_attributes(&json!({ "episodeId": 42 })).episode_id,
            42
        );
        assert_eq!(
            parse_podcast_attributes(&json!({ "episodeId": "42" })).episode_id,
            42
        );
        // Floats integrales no negativos (como a veces llegan desde el editor).
        assert_eq!(
            parse_podcast_attributes(&json!({ "episodeId": 42.0 })).episode_id,
            42
        );
        // Float negativo o no integral: no es un id válido → 0.
        assert_eq!(
            parse_podcast_attributes(&json!({ "episodeId": -7.0 })).episode_id,
            0
        );
        assert_eq!(
            parse_podcast_attributes(&json!({ "episodeId": 42.5 })).episode_id,
            0
        );
    }

    /// Valores no numéricos, negativos o de otro tipo → `0`.
    #[test]
    fn parse_podcast_attributes_rejects_non_numeric_episode_id() {
        for raw in [
            json!({ "episodeId": "no-es-numero" }),
            json!({ "episodeId": "42abc" }),
            json!({ "episodeId": -7 }),
            json!({ "episodeId": true }),
            json!({ "episodeId": null }),
        ] {
            assert_eq!(
                parse_podcast_attributes(&raw).episode_id,
                0,
                "episodeId inválido debe valer 0: {raw}"
            );
        }
    }

    /// `postId` se lee con las mismas reglas que `episodeId`.
    #[test]
    fn parse_podcast_attributes_reads_post_id() {
        assert_eq!(parse_podcast_attributes(&json!({ "postId": 7 })).post_id, 7);
        assert_eq!(
            parse_podcast_attributes(&json!({ "postId": "7" })).post_id,
            7
        );
        assert_eq!(
            parse_podcast_attributes(&json!({ "postId": "no-es-numero" })).post_id,
            0
        );
    }

    /// `autoPlay` y `showDownload` solo aceptan booleanos; el resto de tipos se
    /// ignora y queda el default.
    #[test]
    fn parse_podcast_attributes_reads_booleans() {
        let attrs = parse_podcast_attributes(&json!({
            "autoPlay": true,
            "showDownload": false
        }));
        assert!(attrs.auto_play);
        assert!(!attrs.show_download);

        let garbage = parse_podcast_attributes(&json!({
            "autoPlay": "yes",
            "showDownload": 0
        }));
        assert!(!garbage.auto_play);
        assert!(garbage.show_download);
    }

    /// Los tres valores del enum de `theme`.
    #[test]
    fn parse_podcast_attributes_reads_every_theme() {
        assert_eq!(
            parse_podcast_attributes(&json!({ "theme": "light" })).theme,
            PodcastTheme::Light
        );
        assert_eq!(
            parse_podcast_attributes(&json!({ "theme": "dark" })).theme,
            PodcastTheme::Dark
        );
        assert_eq!(
            parse_podcast_attributes(&json!({ "theme": "auto" })).theme,
            PodcastTheme::Auto
        );
    }

    /// `theme` fuera del enum o de tipo incorrecto → `auto`.
    #[test]
    fn parse_podcast_attributes_theme_outside_enum_falls_back_to_auto() {
        for raw in [
            json!({ "theme": "neón" }),
            json!({ "theme": "DARK" }),
            json!({ "theme": 3 }),
            json!({ "theme": null }),
        ] {
            assert_eq!(
                parse_podcast_attributes(&raw).theme,
                PodcastTheme::Auto,
                "theme inválido debe caer a auto: {raw}"
            );
        }
    }

    // =========================================================================
    // render_podcast_player_html tests (Requirements: SSR del reproductor)
    // =========================================================================

    /// Episodio del primer escenario de la spec.
    fn episode_with_download() -> PodcastEpisode {
        PodcastEpisode {
            id: 7,
            enclosure_url: Some("https://cdn.example/ep1.mp3".to_string()),
            duration_seconds: Some(225),
            download_url: Some("https://cdn.example/ep1.mp3?dl=1".to_string()),
        }
    }

    /// Escenario «Episodio con enclosure y descarga».
    #[test]
    fn render_block_html_emits_theme_duration_and_download() {
        let attrs = parse_podcast_attributes(&json!({ "postId": 7, "theme": "dark" }));

        let html = render_podcast_player_html(&attrs, &episode_with_download());

        assert!(
            html.contains(r#"<div class="wp-block-atareao-podcast-player" data-theme="dark">"#),
            "el contenedor debe llevar data-theme: {html}"
        );
        assert!(
            html.contains(
                r#"<audio controls preload="metadata" src="https://cdn.example/ep1.mp3">"#
            ),
            "el audio debe llevar controls y preload=metadata: {html}"
        );
        assert!(
            html.contains(r#"<div class="duration">3:45</div>"#),
            "la duración debe formatearse como m:ss: {html}"
        );
        assert!(
            html.contains(
                r#"<a class="download" href="https://cdn.example/ep1.mp3?dl=1" download>"#
            ),
            "showDownload con _download_url debe emitir el enlace: {html}"
        );
        assert!(
            html.contains("Descargar"),
            "el enlace debe rotularse: {html}"
        );
        assert!(
            !html.contains("autoplay"),
            "autoPlay=false no emite autoplay"
        );
    }

    /// Escenario «autoPlay y tema inválido».
    #[test]
    fn render_block_html_adds_autoplay_and_normalizes_invalid_theme() {
        let attrs = parse_podcast_attributes(&json!({
            "autoPlay": true,
            "theme": "neón"
        }));

        let html = render_podcast_player_html(&attrs, &episode_with_download());

        assert!(
            html.contains("autoplay"),
            "autoPlay=true emite autoplay: {html}"
        );
        assert!(
            html.contains(r#"data-theme="auto""#),
            "un tema fuera del enum cae a auto: {html}"
        );
    }

    /// `src` y el `href` de descarga se escapan antes de entrar en el HTML.
    #[test]
    fn render_block_html_escapes_enclosure_and_download_urls() {
        let attrs = PodcastPlayerAttributes::default();
        let episode = PodcastEpisode {
            id: 8,
            enclosure_url: Some("https://cdn.example/a.mp3?x=1&y=<script>".to_string()),
            duration_seconds: Some(60),
            download_url: Some("https://cdn.example/a.mp3?dl=1&q=\"d\"".to_string()),
        };

        let html = render_podcast_player_html(&attrs, &episode);

        assert!(
            html.contains("src=\"https://cdn.example/a.mp3?x=1&amp;y=&lt;script&gt;\""),
            "el src debe escapar & y <>: {html}"
        );
        assert!(
            html.contains("href=\"https://cdn.example/a.mp3?dl=1&amp;q=&quot;d&quot;\""),
            "el href debe escapar & y comillas: {html}"
        );
        assert!(!html.contains("<script>"), "no debe colarse HTML crudo");
    }

    /// Escenario «Fallback sin enclosure»: `javascript:` no es una URL válida.
    #[test]
    fn render_block_html_rejects_javascript_urls() {
        let attrs = PodcastPlayerAttributes::default();
        let episode = PodcastEpisode {
            id: 9,
            enclosure_url: Some("javascript:alert(1)".to_string()),
            duration_seconds: Some(60),
            download_url: None,
        };

        let html = render_podcast_player_html(&attrs, &episode);

        assert!(
            html.contains("No audio available"),
            "debe caer al fallback: {html}"
        );
        assert!(!html.contains("<audio"), "el fallback no lleva <audio>");
        assert!(
            !html.contains("javascript:"),
            "no debe emitirse la URL original"
        );
    }

    /// Escenario «Fallback sin enclosure» sin URL alguna: fallback exacto de la
    /// spec, con el tema resuelto y sin `<audio>`.
    #[test]
    fn render_block_html_falls_back_without_enclosure() {
        let attrs = parse_podcast_attributes(&json!({ "theme": "light" }));
        let episode = PodcastEpisode {
            id: 10,
            enclosure_url: None,
            duration_seconds: Some(300),
            download_url: Some("https://cdn.example/x.zip".to_string()),
        };

        let html = render_podcast_player_html(&attrs, &episode);

        assert_eq!(
            html,
            r#"<div class="wp-block-atareao-podcast-player" data-theme="light"><div class="fallback">No audio available</div></div>"#
        );
    }

    /// `showDownload=false` o ausencia de `_download_url` → sin enlace.
    #[test]
    fn render_block_html_hides_download_when_disabled_or_absent() {
        let disabled = parse_podcast_attributes(&json!({ "showDownload": false }));
        let html = render_podcast_player_html(&disabled, &episode_with_download());
        assert!(
            !html.contains(r#"class="download""#),
            "showDownload=false oculta el enlace: {html}"
        );
        assert!(
            html.contains("<audio"),
            "el audio sigue emitiéndose: {html}"
        );

        let enabled = PodcastPlayerAttributes::default();
        let mut no_download_url = episode_with_download();
        no_download_url.download_url = None;
        let html = render_podcast_player_html(&enabled, &no_download_url);
        assert!(
            !html.contains(r#"class="download""#),
            "sin _download_url no hay enlace aunque showDownload=true: {html}"
        );
    }

    /// Una `_download_url` no segura (`javascript:`) no emite enlace, pero el
    /// `<audio>` del episodio sigue emitiéndose (no cae al fallback).
    #[test]
    fn render_block_html_hides_download_for_an_unsafe_download_url() {
        let attrs = PodcastPlayerAttributes::default();
        let mut episode = episode_with_download();
        episode.download_url = Some("javascript:alert(1)".to_string());

        let html = render_podcast_player_html(&attrs, &episode);

        assert!(
            !html.contains(r#"class="download""#),
            "una URL de descarga no http(s) no emite enlace: {html}"
        );
        assert!(
            !html.contains("javascript:"),
            "no debe emitirse la URL original"
        );
        assert!(
            html.contains("<audio"),
            "el audio del episodio sigue emitiéndose: {html}"
        );
        assert!(
            !html.contains("No audio available"),
            "una descarga no segura no degrada el reproductor al fallback: {html}"
        );
    }

    /// `duration` inválida → `0:00`.
    #[test]
    fn render_block_html_invalid_duration_is_0_00() {
        let attrs = PodcastPlayerAttributes::default();
        let mut episode = episode_with_download();
        episode.duration_seconds = None;

        let html = render_podcast_player_html(&attrs, &episode);

        assert!(
            html.contains(r#"<div class="duration">0:00</div>"#),
            "sin duración válida debe pintarse 0:00: {html}"
        );
    }

    // =========================================================================
    // Resolución del episodio desde los metas del CPT
    // =========================================================================

    /// El episodio se construye desde `mp3-url`, `duration` y `_download_url`.
    #[test]
    fn episode_from_meta_reads_audio_duration_and_download() {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            200,
            PODCAST,
            "ep-200",
            "http://example.com/ep-200",
        ));
        cx.set_meta(200, AUDIO_META, "https://cdn.example/ep1.mp3");
        cx.set_meta(200, DURATION_META, "225");
        cx.set_meta(200, DOWNLOAD_URL_META, "https://cdn.example/ep1.mp3?dl=1");

        let attrs = parse_podcast_attributes(&json!({ "episodeId": 200 }));
        let episode = episode_from_meta(&mut cx, &attrs).expect("el episodio debe resolverse");

        assert_eq!(episode.id, 200);
        assert_eq!(
            episode.enclosure_url.as_deref(),
            Some("https://cdn.example/ep1.mp3")
        );
        assert_eq!(episode.duration_seconds, Some(225));
        assert_eq!(
            episode.download_url.as_deref(),
            Some("https://cdn.example/ep1.mp3?dl=1")
        );
    }

    /// Escenario «Sin episodio resoluble»: `episodeId = 0` y `postId = 0` sin
    /// post actual (D2: `episodeId` → `postId` → ninguno) → fallback sin panics.
    #[test]
    fn render_block_html_falls_back_without_a_resolvable_episode() {
        let mut cx = TestCtx::new();
        // Aunque la petición tenga un post actual, no se usa como episodio.
        cx.set_current_post_id(Some(200));
        let attrs = PodcastPlayerAttributes::default();

        assert_eq!(episode_from_meta(&mut cx, &attrs), None);
        let html = render_podcast_block_html(&mut cx, &attrs);
        assert!(
            html.contains("No audio available"),
            "debe caer al fallback: {html}"
        );
        assert!(!html.contains("<audio"), "el fallback no lleva <audio>");
    }

    // =========================================================================
    // Camino PHP → SSR (register_podcast_render_callback)
    // =========================================================================

    /// El callback debe quedar enganchado al filtro dinámico del bloque.
    #[test]
    fn register_podcast_render_callback_registers_the_filter() {
        let mut cx = TestCtx::new();
        register_podcast_render_callback(&mut cx);

        assert!(has_filter(&mut cx, "render_block_atareao/podcast-player"));
    }

    /// End-to-end: un episodio con metas resuelto desde `attrs` PHP de
    /// `episodeId` atraviesa el filtro y devuelve el markup SSR escapado.
    #[test]
    fn render_callback_renders_an_episode_from_php_attrs() {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            200,
            PODCAST,
            "ep-200",
            "http://example.com/ep-200",
        ));
        cx.set_meta(200, AUDIO_META, "https://cdn.example/ep1.mp3");
        cx.set_meta(200, DURATION_META, "225");
        cx.set_meta(200, DOWNLOAD_URL_META, "https://cdn.example/ep1.mp3?dl=1");
        register_podcast_render_callback(&mut cx);

        let mut attrs = PhpArray::new();
        attrs.insert(Key::from_bytes(b"episodeId".to_vec()), Value::Int(200));
        let mut block = PhpArray::new();
        block.insert(
            Key::from_bytes(b"blockName".to_vec()),
            Value::String(b"atareao/podcast-player".to_vec()),
        );
        block.insert(Key::from_bytes(b"attrs".to_vec()), Value::Array(attrs));

        let out = apply_filters_dynamic(
            &mut cx,
            "render_block_atareao/podcast-player",
            Value::String(Vec::new()),
            &[Value::Array(block), Value::Null],
        );
        let html = match out {
            Value::String(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            other => panic!("expected String, got {other:?}"),
        };

        assert!(
            html.contains(
                r#"<audio controls preload="metadata" src="https://cdn.example/ep1.mp3""#
            ),
            "html: {html}"
        );
        assert!(
            html.contains(r#"<div class="duration">3:45</div>"#),
            "html: {html}"
        );
        assert!(
            html.contains(
                r#"<a class="download" href="https://cdn.example/ep1.mp3?dl=1" download>Descargar</a>"#
            ),
            "html: {html}"
        );
    }

    /// Sin `attrs` o con `attrs` vacío el filtro devuelve el fallback sin panics.
    #[test]
    fn render_callback_falls_back_without_attrs() {
        let mut cx = TestCtx::new();
        register_podcast_render_callback(&mut cx);

        let render = |cx: &mut TestCtx, block: PhpArray| -> String {
            let out = apply_filters_dynamic(
                cx,
                "render_block_atareao/podcast-player",
                Value::String(Vec::new()),
                &[Value::Array(block), Value::Null],
            );
            match out {
                Value::String(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                other => panic!("expected String, got {other:?}"),
            }
        };

        // Bloque sin `attrs`.
        let mut block = PhpArray::new();
        block.insert(
            Key::from_bytes(b"blockName".to_vec()),
            Value::String(b"atareao/podcast-player".to_vec()),
        );
        let html = render(&mut cx, block);
        assert!(html.contains("No audio available"), "html: {html}");
        assert!(!html.contains("<audio"), "html: {html}");

        // `attrs` vacío.
        let mut block = PhpArray::new();
        block.insert(
            Key::from_bytes(b"blockName".to_vec()),
            Value::String(b"atareao/podcast-player".to_vec()),
        );
        block.insert(
            Key::from_bytes(b"attrs".to_vec()),
            Value::Array(PhpArray::new()),
        );
        let html = render(&mut cx, block);
        assert!(html.contains("No audio available"), "html: {html}");
        assert!(!html.contains("<audio"), "html: {html}");
    }
}
