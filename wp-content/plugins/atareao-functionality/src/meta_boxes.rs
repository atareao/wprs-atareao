//! Post-editor meta boxes ported from the legacy `class-metaboxes.php`.
//!
//! Nine boxes: the two application URLs, the version, the podcast audio, the
//! automatic episode number and season, the chapter number and tutorial
//! selector, and the read-only view counter. Each box has its own nonce and
//! writes only its own meta key, exactly like the legacy `saveMetaboxes`.
//!
//! The SDK has no `priority`, so the legacy `high`/`default` positions are not
//! reproduced (visual-only deviation, documented in the spec).

use crate::AtareaoContext;
use crate::meta::{
    self, AUDIO_META, DOWNLOAD_URL_META, NUMBER_META, NUMERO_CAPITULO_META, POST_VIEWS_META,
    REPOSITORY_URL_META, SEASON_META, TUTORIAL_ID_META, VERSION_META, VIEW_TYPES,
};
use std::sync::Arc;
use wprs_sdk::formatting::{esc_attr, esc_html, esc_url_raw, sanitize_text_field};
use wprs_sdk::php::{Key, PhpArray, Value as PhpValue};
use wprs_sdk::{HostPostQuery, MetaBoxPost, MetaBoxRegistration, register_meta_box};

/// Register the nine atareao.es meta boxes.
pub fn register<C: AtareaoContext + 'static>(cx: &mut C) {
    register_meta_box(
        cx,
        MetaBoxRegistration {
            id: "download_url".into(),
            title: "URL de Descarga".into(),
            post_types: vec![crate::cpts::APLICACION.into(), crate::cpts::SOFTWARE.into()],
            context: "normal".into(),
            render: Arc::new(|cx: &mut C, post: &MetaBoxPost| render_download_url(cx, post)),
            save_post: Some(Arc::new(|cx: &mut C, post_id: i64, payload: &PhpArray| {
                let _ = save_download_url(cx, post_id, payload);
            })),
        },
    );
    register_meta_box(
        cx,
        MetaBoxRegistration {
            id: "repository_url".into(),
            title: "Repositorio".into(),
            post_types: vec![crate::cpts::APLICACION.into(), crate::cpts::SOFTWARE.into()],
            context: "normal".into(),
            render: Arc::new(|cx: &mut C, post: &MetaBoxPost| render_repository_url(cx, post)),
            save_post: Some(Arc::new(|cx: &mut C, post_id: i64, payload: &PhpArray| {
                let _ = save_repository_url(cx, post_id, payload);
            })),
        },
    );
    register_meta_box(
        cx,
        MetaBoxRegistration {
            id: "version".into(),
            title: "Versión".into(),
            post_types: vec![crate::cpts::APLICACION.into(), crate::cpts::SOFTWARE.into()],
            context: "side".into(),
            render: Arc::new(|cx: &mut C, post: &MetaBoxPost| render_version(cx, post)),
            save_post: Some(Arc::new(|cx: &mut C, post_id: i64, payload: &PhpArray| {
                let _ = save_version(cx, post_id, payload);
            })),
        },
    );
    register_meta_box(
        cx,
        MetaBoxRegistration {
            id: "mp3_url".into(),
            title: "Audio del Podcast".into(),
            post_types: vec![crate::cpts::PODCAST.into()],
            context: "normal".into(),
            render: Arc::new(|cx: &mut C, post: &MetaBoxPost| render_mp3_url(cx, post)),
            save_post: Some(Arc::new(|cx: &mut C, post_id: i64, payload: &PhpArray| {
                let _ = save_mp3_url(cx, post_id, payload);
            })),
        },
    );
    register_meta_box(
        cx,
        MetaBoxRegistration {
            id: "episode_number".into(),
            title: "Número de Episodio".into(),
            post_types: vec![crate::cpts::PODCAST.into()],
            context: "side".into(),
            render: Arc::new(|cx: &mut C, post: &MetaBoxPost| render_episode_number(cx, post)),
            save_post: Some(Arc::new(|cx: &mut C, post_id: i64, payload: &PhpArray| {
                let _ = save_episode_number(cx, post_id, payload);
            })),
        },
    );
    register_meta_box(
        cx,
        MetaBoxRegistration {
            id: "season".into(),
            title: "Temporada".into(),
            post_types: vec![crate::cpts::PODCAST.into()],
            context: "side".into(),
            render: Arc::new(|cx: &mut C, post: &MetaBoxPost| render_season(cx, post)),
            save_post: Some(Arc::new(|cx: &mut C, post_id: i64, payload: &PhpArray| {
                let _ = save_season(cx, post_id, payload);
            })),
        },
    );
    register_meta_box(
        cx,
        MetaBoxRegistration {
            id: "numero_capitulo".into(),
            title: "Número de Capítulo".into(),
            post_types: vec![crate::cpts::CAPITULO.into()],
            context: "side".into(),
            render: Arc::new(|cx: &mut C, post: &MetaBoxPost| render_numero_capitulo(cx, post)),
            save_post: Some(Arc::new(|cx: &mut C, post_id: i64, payload: &PhpArray| {
                let _ = save_numero_capitulo(cx, post_id, payload);
            })),
        },
    );
    register_meta_box(
        cx,
        MetaBoxRegistration {
            id: "tutorial_id".into(),
            title: "Tutorial".into(),
            post_types: vec![crate::cpts::CAPITULO.into()],
            context: "side".into(),
            render: Arc::new(|cx: &mut C, post: &MetaBoxPost| render_tutorial_id(cx, post)),
            save_post: Some(Arc::new(|cx: &mut C, post_id: i64, payload: &PhpArray| {
                let _ = save_tutorial_id(cx, post_id, payload);
            })),
        },
    );
    register_meta_box(
        cx,
        MetaBoxRegistration {
            id: "post_views".into(),
            title: "Vistas".into(),
            post_types: VIEW_TYPES
                .iter()
                .map(|post_type| (*post_type).to_owned())
                .collect(),
            context: "side".into(),
            render: Arc::new(|cx: &mut C, post: &MetaBoxPost| render_post_views(cx, post)),
            // Read-only: the view counter writes `post_views_count`.
            save_post: None,
        },
    );
}

// ----- shared helpers ------------------------------------------------------

/// Read a form field as a string (`Int` values are stringified).
fn php_str(payload: &PhpArray, name: &str) -> Option<String> {
    match payload.get(&Key::from_bytes(name.as_bytes().to_vec())) {
        Some(PhpValue::String(bytes)) => Some(String::from_utf8_lossy(bytes).into_owned()),
        Some(PhpValue::Int(value)) => Some(value.to_string()),
        _ => None,
    }
}

fn safe_esc_attr<C: AtareaoContext>(cx: &mut C, value: &str) -> String {
    esc_attr(cx, value).unwrap_or_default()
}

fn safe_esc_html<C: AtareaoContext>(cx: &mut C, value: &str) -> String {
    esc_html(cx, value).unwrap_or_default()
}

fn safe_esc_url<C: AtareaoContext>(cx: &mut C, value: &str) -> String {
    // Storage sanitizer: keeps query strings (`&`) intact, unlike `esc_url`.
    esc_url_raw(cx, value).unwrap_or_default()
}

fn safe_sanitize<C: AtareaoContext>(cx: &mut C, value: &str) -> String {
    sanitize_text_field(cx, value).unwrap_or_else(|_| value.to_owned())
}

fn meta_value<C: AtareaoContext>(cx: &mut C, post_id: i64, key: &str) -> String {
    cx.host_get_post_meta(post_id, key).unwrap_or_default()
}

fn matches_post_type<C: AtareaoContext>(cx: &mut C, post_id: i64, post_types: &[&str]) -> bool {
    cx.host_post_type(post_id)
        .is_some_and(|post_type| post_types.contains(&post_type.as_str()))
}

/// Nonce + capability guard (post-type guard happens before this).
fn check_auth<C: AtareaoContext>(
    cx: &mut C,
    payload: &PhpArray,
    nonce_field: &str,
    nonce_action: &str,
) -> Result<(), String> {
    let nonce = php_str(payload, nonce_field).unwrap_or_default();
    if nonce.is_empty() || !cx.host_verify_nonce(&nonce, nonce_action) {
        return Err("invalid nonce".to_owned());
    }
    if !cx.host_current_user_can("edit_post") {
        return Err("insufficient permissions".to_owned());
    }
    Ok(())
}

fn write_meta<C: AtareaoContext>(
    cx: &mut C,
    post_id: i64,
    key: &str,
    value: &str,
) -> Result<(), String> {
    cx.host_update_post_meta(post_id, key, value)
}

/// Save an `esc_url_raw`-sanitized field. An empty submission clears the meta; an
/// invalid URL keeps the previous value and is not an error.
fn save_url<C: AtareaoContext>(
    cx: &mut C,
    post_id: i64,
    payload: &PhpArray,
    field: &str,
    meta_key: &str,
) -> Result<(), String> {
    let Some(raw) = php_str(payload, field) else {
        return Ok(());
    };
    if raw.is_empty() {
        return write_meta(cx, post_id, meta_key, "");
    }
    let escaped = safe_esc_url(cx, &raw);
    if escaped.is_empty() {
        return Ok(());
    }
    write_meta(cx, post_id, meta_key, &escaped)
}

// ----- save handlers -------------------------------------------------------

pub fn save_download_url<C: AtareaoContext>(
    cx: &mut C,
    post_id: i64,
    payload: &PhpArray,
) -> Result<(), String> {
    if !matches_post_type(
        cx,
        post_id,
        &[crate::cpts::APLICACION, crate::cpts::SOFTWARE],
    ) {
        return Ok(());
    }
    check_auth(
        cx,
        payload,
        "download_url_nonce_field",
        "download_url_nonce",
    )?;
    save_url(cx, post_id, payload, "download_url", DOWNLOAD_URL_META)
}

pub fn save_repository_url<C: AtareaoContext>(
    cx: &mut C,
    post_id: i64,
    payload: &PhpArray,
) -> Result<(), String> {
    if !matches_post_type(
        cx,
        post_id,
        &[crate::cpts::APLICACION, crate::cpts::SOFTWARE],
    ) {
        return Ok(());
    }
    check_auth(
        cx,
        payload,
        "repository_url_nonce_field",
        "repository_url_nonce",
    )?;
    save_url(cx, post_id, payload, "repository_url", REPOSITORY_URL_META)
}

pub fn save_version<C: AtareaoContext>(
    cx: &mut C,
    post_id: i64,
    payload: &PhpArray,
) -> Result<(), String> {
    if !matches_post_type(
        cx,
        post_id,
        &[crate::cpts::APLICACION, crate::cpts::SOFTWARE],
    ) {
        return Ok(());
    }
    check_auth(cx, payload, "version_nonce_field", "version_nonce")?;
    let Some(raw) = php_str(payload, "version") else {
        return Ok(());
    };
    let value = safe_sanitize(cx, &raw);
    write_meta(cx, post_id, VERSION_META, &value)
}

pub fn save_mp3_url<C: AtareaoContext>(
    cx: &mut C,
    post_id: i64,
    payload: &PhpArray,
) -> Result<(), String> {
    if !matches_post_type(cx, post_id, &[crate::cpts::PODCAST]) {
        return Ok(());
    }
    check_auth(cx, payload, "mp3_url_nonce_field", "mp3_url_nonce")?;
    save_url(cx, post_id, payload, AUDIO_META, AUDIO_META)
}

pub fn save_episode_number<C: AtareaoContext>(
    cx: &mut C,
    post_id: i64,
    payload: &PhpArray,
) -> Result<(), String> {
    if !matches_post_type(cx, post_id, &[crate::cpts::PODCAST]) {
        return Ok(());
    }
    check_auth(
        cx,
        payload,
        "episode_number_nonce_field",
        "episode_number_nonce",
    )?;
    let posted = php_str(payload, "episode_number")
        .map(|value| safe_sanitize(cx, &value))
        .unwrap_or_default();
    let value = if posted.trim().is_empty() {
        meta::next_podcast_number(cx, post_id).to_string()
    } else {
        posted
    };
    write_meta(cx, post_id, NUMBER_META, &value)
}

pub fn save_season<C: AtareaoContext>(
    cx: &mut C,
    post_id: i64,
    payload: &PhpArray,
) -> Result<(), String> {
    if !matches_post_type(cx, post_id, &[crate::cpts::PODCAST]) {
        return Ok(());
    }
    check_auth(cx, payload, "season_nonce_field", "season_nonce")?;
    let posted = php_str(payload, "season")
        .map(|value| safe_sanitize(cx, &value))
        .unwrap_or_default();
    let value = if posted.trim().is_empty() {
        meta::current_season().to_string()
    } else {
        posted
    };
    write_meta(cx, post_id, SEASON_META, &value)
}

pub fn save_numero_capitulo<C: AtareaoContext>(
    cx: &mut C,
    post_id: i64,
    payload: &PhpArray,
) -> Result<(), String> {
    if !matches_post_type(cx, post_id, &[crate::cpts::CAPITULO]) {
        return Ok(());
    }
    check_auth(
        cx,
        payload,
        "numero_capitulo_nonce_field",
        "numero_capitulo_nonce",
    )?;
    let posted = php_str(payload, "numero_capitulo")
        .map(|value| safe_sanitize(cx, &value))
        .unwrap_or_default();
    let value = if posted.trim().is_empty() {
        let posted_tutorial = php_str(payload, "tutorial_id")
            .map(|value| safe_sanitize(cx, &value))
            .unwrap_or_default();
        let tutorial_id = if posted_tutorial.trim().is_empty() {
            meta_value(cx, post_id, TUTORIAL_ID_META)
        } else {
            posted_tutorial
        };
        if tutorial_id.trim().is_empty() {
            "1".to_owned()
        } else {
            meta::next_numero_capitulo(cx, &tutorial_id, post_id).to_string()
        }
    } else {
        posted
    };
    write_meta(cx, post_id, NUMERO_CAPITULO_META, &value)
}

pub fn save_tutorial_id<C: AtareaoContext>(
    cx: &mut C,
    post_id: i64,
    payload: &PhpArray,
) -> Result<(), String> {
    if !matches_post_type(cx, post_id, &[crate::cpts::CAPITULO]) {
        return Ok(());
    }
    check_auth(cx, payload, "tutorial_id_nonce_field", "tutorial_id_nonce")?;
    let Some(raw) = php_str(payload, "tutorial_id") else {
        return Ok(());
    };
    let value = safe_sanitize(cx, &raw);
    write_meta(cx, post_id, TUTORIAL_ID_META, &value)
}

// ----- render handlers -----------------------------------------------------

/// Knobs for a single text/url meta box field.
struct TextBox<'a> {
    name: &'a str,
    label: &'a str,
    input_type: &'a str,
    value: &'a str,
    nonce_field: &'a str,
    nonce_action: &'a str,
}

fn render_text_box<C: AtareaoContext>(cx: &mut C, field: &TextBox<'_>) -> String {
    let nonce = cx.host_create_nonce(field.nonce_action);
    let esc_nonce = safe_esc_attr(cx, &nonce);
    let esc_nonce_field = safe_esc_attr(cx, field.nonce_field);
    let esc_label = safe_esc_html(cx, field.label);
    let esc_name = safe_esc_attr(cx, field.name);
    let esc_value = safe_esc_attr(cx, field.value);
    let input_type = field.input_type;
    format!(
        "<input type=\"hidden\" name=\"{esc_nonce_field}\" value=\"{esc_nonce}\" />\
         <p><label for=\"{esc_name}\">{esc_label}</label> \
         <input type=\"{input_type}\" id=\"{esc_name}\" name=\"{esc_name}\" value=\"{esc_value}\" /></p>"
    )
}

fn render_download_url<C: AtareaoContext>(cx: &mut C, post: &MetaBoxPost) -> String {
    let value = meta_value(cx, post.id, DOWNLOAD_URL_META);
    render_text_box(
        cx,
        &TextBox {
            name: "download_url",
            label: "URL de descarga:",
            input_type: "url",
            value: &value,
            nonce_field: "download_url_nonce_field",
            nonce_action: "download_url_nonce",
        },
    )
}

fn render_repository_url<C: AtareaoContext>(cx: &mut C, post: &MetaBoxPost) -> String {
    let value = meta_value(cx, post.id, REPOSITORY_URL_META);
    render_text_box(
        cx,
        &TextBox {
            name: "repository_url",
            label: "URL del repositorio:",
            input_type: "url",
            value: &value,
            nonce_field: "repository_url_nonce_field",
            nonce_action: "repository_url_nonce",
        },
    )
}

fn render_version<C: AtareaoContext>(cx: &mut C, post: &MetaBoxPost) -> String {
    let value = meta_value(cx, post.id, VERSION_META);
    render_text_box(
        cx,
        &TextBox {
            name: "version",
            label: "Versión:",
            input_type: "text",
            value: &value,
            nonce_field: "version_nonce_field",
            nonce_action: "version_nonce",
        },
    )
}

fn render_mp3_url<C: AtareaoContext>(cx: &mut C, post: &MetaBoxPost) -> String {
    let value = meta_value(cx, post.id, AUDIO_META);
    render_text_box(
        cx,
        &TextBox {
            name: AUDIO_META,
            label: "URL del archivo de audio:",
            input_type: "url",
            value: &value,
            nonce_field: "mp3_url_nonce_field",
            nonce_action: "mp3_url_nonce",
        },
    )
}

fn render_episode_number<C: AtareaoContext>(cx: &mut C, post: &MetaBoxPost) -> String {
    let stored = meta_value(cx, post.id, NUMBER_META);
    let value = if stored.is_empty() {
        meta::next_podcast_number(cx, post.id).to_string()
    } else {
        stored
    };
    render_text_box(
        cx,
        &TextBox {
            name: "episode_number",
            label: "Número:",
            input_type: "text",
            value: &value,
            nonce_field: "episode_number_nonce_field",
            nonce_action: "episode_number_nonce",
        },
    )
}

fn render_season<C: AtareaoContext>(cx: &mut C, post: &MetaBoxPost) -> String {
    let stored = meta_value(cx, post.id, SEASON_META);
    let value = if stored.is_empty() {
        meta::current_season().to_string()
    } else {
        stored
    };
    render_text_box(
        cx,
        &TextBox {
            name: "season",
            label: "Temporada:",
            input_type: "text",
            value: &value,
            nonce_field: "season_nonce_field",
            nonce_action: "season_nonce",
        },
    )
}

fn render_numero_capitulo<C: AtareaoContext>(cx: &mut C, post: &MetaBoxPost) -> String {
    let stored = meta_value(cx, post.id, NUMERO_CAPITULO_META);
    let value = if stored.is_empty() {
        let tutorial_id = meta_value(cx, post.id, TUTORIAL_ID_META);
        if tutorial_id.trim().is_empty() {
            String::new()
        } else {
            meta::next_numero_capitulo(cx, &tutorial_id, post.id).to_string()
        }
    } else {
        stored
    };
    render_text_box(
        cx,
        &TextBox {
            name: "numero_capitulo",
            label: "Número:",
            input_type: "text",
            value: &value,
            nonce_field: "numero_capitulo_nonce_field",
            nonce_action: "numero_capitulo_nonce",
        },
    )
}

fn render_tutorial_id<C: AtareaoContext>(cx: &mut C, post: &MetaBoxPost) -> String {
    let nonce = cx.host_create_nonce("tutorial_id_nonce");
    let esc_nonce = safe_esc_attr(cx, &nonce);
    let current = meta_value(cx, post.id, TUTORIAL_ID_META);
    let tutorials = cx.host_query_posts(&HostPostQuery {
        post_type: crate::cpts::TUTORIAL.to_owned(),
        orderby: Some("title".to_owned()),
        order: Some("ASC".to_owned()),
        limit: 500,
        ..HostPostQuery::default()
    });

    let mut options = String::new();
    for tutorial in &tutorials {
        let id = tutorial.id.to_string();
        let selected = if id == current {
            " selected=\"selected\""
        } else {
            ""
        };
        options.push_str(&format!(
            "<option value=\"{}\"{selected}>{}</option>",
            safe_esc_attr(cx, &id),
            safe_esc_html(cx, &tutorial.title)
        ));
    }

    format!(
        "<input type=\"hidden\" name=\"tutorial_id_nonce_field\" value=\"{esc_nonce}\" />\
         <p><label for=\"tutorial_id\">Tutorial:</label><br>\
         <select id=\"tutorial_id\" name=\"tutorial_id\">\
         <option value=\"\">— Selecciona un tutorial —</option>{options}</select></p>"
    )
}

fn render_post_views<C: AtareaoContext>(cx: &mut C, post: &MetaBoxPost) -> String {
    let raw = meta_value(cx, post.id, POST_VIEWS_META);
    let count = raw
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse::<i64>()
        .unwrap_or(0);
    format!("<p>Vistas totales: <strong>{count}</strong></p>")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpts::{APLICACION, CAPITULO, PODCAST, SOFTWARE, TUTORIAL};
    use crate::test_support::{MockPost, TestCtx};
    use wprs_sdk::{ExtensionContext, PluginHost};

    fn meta_box_post(id: i64, post_type: &str) -> MetaBoxPost {
        MetaBoxPost {
            id,
            post_type: post_type.to_owned(),
            post_status: "publish".to_owned(),
            post_title: "Título".to_owned(),
            page_template: String::new(),
        }
    }

    fn post(cx: &mut TestCtx, id: i64, post_type: &str) {
        cx.add_post(MockPost::new(
            id,
            post_type,
            &format!("post-{id}"),
            &format!("http://example.com/post-{id}"),
        ));
    }

    fn payload(pairs: &[(&str, &str)]) -> PhpArray {
        let mut arr = PhpArray::new();
        for (key, value) in pairs {
            arr.insert(
                Key::from_bytes(key.as_bytes().to_vec()),
                PhpValue::String(value.as_bytes().to_vec()),
            );
        }
        arr
    }

    fn authorized_post(cx: &mut TestCtx, id: i64, post_type: &str) {
        post(cx, id, post_type);
        cx.grant_cap("edit_post");
    }

    #[test]
    fn render_url_box_shows_the_value_and_nonce() {
        let mut cx = TestCtx::new();
        post(&mut cx, 30, APLICACION);
        cx.set_meta(30, REPOSITORY_URL_META, "https://github.com/x/y");

        let html = render_repository_url(&mut cx, &meta_box_post(30, APLICACION));
        assert!(html.contains("name=\"repository_url\""), "{html}");
        assert!(html.contains("value=\"https://github.com/x/y\""), "{html}");
        assert!(html.contains("repository_url_nonce_field"), "{html}");
        assert!(html.contains("nonce:repository_url_nonce"), "{html}");
    }

    #[test]
    fn render_escapes_the_value() {
        let mut cx = TestCtx::new();
        post(&mut cx, 31, SOFTWARE);
        cx.set_meta(31, VERSION_META, "1.0 <script>");

        let html = render_version(&mut cx, &meta_box_post(31, SOFTWARE));
        assert!(html.contains("1.0 &lt;script&gt;"), "{html}");
    }

    #[test]
    fn render_episode_number_prefills_the_automatic_value() {
        let mut cx = TestCtx::new();
        post(&mut cx, 40, PODCAST);
        cx.set_meta(40, NUMBER_META, "5");

        let html = render_episode_number(&mut cx, &meta_box_post(40, PODCAST));
        assert!(html.contains("value=\"5\""), "{html}");

        // Empty meta on a new episode pre-fills the next number (40 has `5`).
        post(&mut cx, 41, PODCAST);
        let next = render_episode_number(&mut cx, &meta_box_post(41, PODCAST));
        assert!(next.contains("value=\"6\""), "{next}");
    }

    #[test]
    fn render_post_views_shows_the_digits_or_zero() {
        let mut cx = TestCtx::new();
        post(&mut cx, 50, PODCAST);
        cx.set_meta(50, POST_VIEWS_META, "12.345");

        let html = render_post_views(&mut cx, &meta_box_post(50, PODCAST));
        assert!(html.contains("Vistas totales:"), "{html}");
        assert!(html.contains("<strong>12345</strong>"), "{html}");

        let empty = render_post_views(&mut cx, &meta_box_post(99, PODCAST));
        assert!(empty.contains("<strong>0</strong>"), "{empty}");
    }

    #[test]
    fn render_tutorial_select_preselects_the_stored_tutorial() {
        let mut cx = TestCtx::new();
        post(&mut cx, 60, TUTORIAL);
        post(&mut cx, 61, TUTORIAL);
        post(&mut cx, 70, CAPITULO);
        cx.set_meta(70, TUTORIAL_ID_META, "61");

        let html = render_tutorial_id(&mut cx, &meta_box_post(70, CAPITULO));
        assert!(
            html.contains("<select id=\"tutorial_id\" name=\"tutorial_id\">"),
            "{html}"
        );
        assert!(html.contains("— Selecciona un tutorial —"), "{html}");
        assert!(html.contains("value=\"61\" selected"), "{html}");
        assert!(html.contains("value=\"60\""), "{html}");
    }

    #[test]
    fn save_audio_writes_only_its_meta() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 200, PODCAST);
        cx.set_meta(200, NUMBER_META, "7");

        let data = payload(&[
            ("mp3_url_nonce_field", "nonce:mp3_url_nonce"),
            ("mp3-url", "https://cdn/x.mp3"),
        ]);
        assert_eq!(save_mp3_url(&mut cx, 200, &data), Ok(()));

        assert_eq!(
            cx.host_get_post_meta(200, AUDIO_META).as_deref(),
            Some("https://cdn/x.mp3")
        );
        assert_eq!(
            cx.host_get_post_meta(200, NUMBER_META).as_deref(),
            Some("7")
        );
        assert_eq!(
            cx.writes(),
            [(200, AUDIO_META.to_owned(), "https://cdn/x.mp3".to_owned())]
        );
    }

    #[test]
    fn save_app_fields_write_their_own_meta() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 30, APLICACION);

        let download = payload(&[
            ("download_url_nonce_field", "nonce:download_url_nonce"),
            ("download_url", "https://example.com/app.deb"),
        ]);
        assert_eq!(save_download_url(&mut cx, 30, &download), Ok(()));

        let repository = payload(&[
            ("repository_url_nonce_field", "nonce:repository_url_nonce"),
            ("repository_url", "https://github.com/x/y"),
        ]);
        assert_eq!(save_repository_url(&mut cx, 30, &repository), Ok(()));

        let version = payload(&[
            ("version_nonce_field", "nonce:version_nonce"),
            ("version", "1.2.3"),
        ]);
        assert_eq!(save_version(&mut cx, 30, &version), Ok(()));

        assert_eq!(
            cx.host_get_post_meta(30, DOWNLOAD_URL_META).as_deref(),
            Some("https://example.com/app.deb")
        );
        assert_eq!(
            cx.host_get_post_meta(30, REPOSITORY_URL_META).as_deref(),
            Some("https://github.com/x/y")
        );
        assert_eq!(
            cx.host_get_post_meta(30, VERSION_META).as_deref(),
            Some("1.2.3")
        );
        assert_eq!(cx.writes().len(), 3);
    }

    #[test]
    fn save_url_rejects_invalid_and_clears_on_empty() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 200, PODCAST);
        cx.set_meta(200, AUDIO_META, "https://cdn/viejo.mp3");

        let invalid = payload(&[
            ("mp3_url_nonce_field", "nonce:mp3_url_nonce"),
            ("mp3-url", "javascript:alert(1)"),
        ]);
        assert_eq!(save_mp3_url(&mut cx, 200, &invalid), Ok(()));
        assert_eq!(
            cx.host_get_post_meta(200, AUDIO_META).as_deref(),
            Some("https://cdn/viejo.mp3")
        );
        assert!(cx.writes().is_empty());

        let clear = payload(&[
            ("mp3_url_nonce_field", "nonce:mp3_url_nonce"),
            ("mp3-url", ""),
        ]);
        assert_eq!(save_mp3_url(&mut cx, 200, &clear), Ok(()));
        assert_eq!(cx.host_get_post_meta(200, AUDIO_META).as_deref(), Some(""));
    }

    #[test]
    fn save_episode_number_fills_the_next_number_including_drafts() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 1, PODCAST);
        authorized_post(&mut cx, 2, PODCAST);
        cx.add_post(
            MockPost::new(3, PODCAST, "post-3", "http://example.com/post-3").with_status("draft"),
        );
        cx.set_meta(1, NUMBER_META, "1");
        cx.set_meta(2, NUMBER_META, "2");
        cx.set_meta(3, NUMBER_META, "41");

        // The episode being saved (200) has no `number` yet and is not counted.
        authorized_post(&mut cx, 200, PODCAST);
        let empty = payload(&[
            ("episode_number_nonce_field", "nonce:episode_number_nonce"),
            ("episode_number", ""),
        ]);
        assert_eq!(save_episode_number(&mut cx, 200, &empty), Ok(()));
        assert_eq!(
            cx.host_get_post_meta(200, NUMBER_META).as_deref(),
            Some("42")
        );
    }

    #[test]
    fn save_episode_number_keeps_an_explicit_value() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 200, PODCAST);

        let explicit = payload(&[
            ("episode_number_nonce_field", "nonce:episode_number_nonce"),
            ("episode_number", "99"),
        ]);
        assert_eq!(save_episode_number(&mut cx, 200, &explicit), Ok(()));
        assert_eq!(
            cx.host_get_post_meta(200, NUMBER_META).as_deref(),
            Some("99")
        );
    }

    #[test]
    fn save_season_fills_the_current_season_and_keeps_an_explicit_value() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 200, PODCAST);

        let empty = payload(&[("season_nonce_field", "nonce:season_nonce"), ("season", "")]);
        assert_eq!(save_season(&mut cx, 200, &empty), Ok(()));
        assert_eq!(
            cx.host_get_post_meta(200, SEASON_META),
            Some(meta::current_season().to_string())
        );

        let explicit = payload(&[
            ("season_nonce_field", "nonce:season_nonce"),
            ("season", "3"),
        ]);
        assert_eq!(save_season(&mut cx, 200, &explicit), Ok(()));
        assert_eq!(
            cx.host_get_post_meta(200, SEASON_META).as_deref(),
            Some("3")
        );
    }

    #[test]
    fn save_numero_capitulo_fills_the_next_number_for_the_tutorial() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 42, TUTORIAL);
        for (id, number) in [(100, "1"), (101, "2"), (102, "3")] {
            post(&mut cx, id, CAPITULO);
            cx.set_meta(id, TUTORIAL_ID_META, "42");
            cx.set_meta(id, NUMERO_CAPITULO_META, number);
        }
        // A different tutorial must not affect the count.
        post(&mut cx, 200, CAPITULO);
        cx.set_meta(200, TUTORIAL_ID_META, "43");
        cx.set_meta(200, NUMERO_CAPITULO_META, "9");
        // The chapter being saved.
        authorized_post(&mut cx, 300, CAPITULO);

        let data = payload(&[
            ("numero_capitulo_nonce_field", "nonce:numero_capitulo_nonce"),
            ("numero_capitulo", ""),
            ("tutorial_id", "42"),
        ]);
        assert_eq!(save_numero_capitulo(&mut cx, 300, &data), Ok(()));
        assert_eq!(
            cx.host_get_post_meta(300, NUMERO_CAPITULO_META).as_deref(),
            Some("4")
        );
    }

    #[test]
    fn save_numero_capitulo_is_one_without_tutorial() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 300, CAPITULO);

        let data = payload(&[
            ("numero_capitulo_nonce_field", "nonce:numero_capitulo_nonce"),
            ("numero_capitulo", ""),
        ]);
        assert_eq!(save_numero_capitulo(&mut cx, 300, &data), Ok(()));
        assert_eq!(
            cx.host_get_post_meta(300, NUMERO_CAPITULO_META).as_deref(),
            Some("1")
        );
    }

    #[test]
    fn save_tutorial_id_sanitizes_and_writes() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 300, CAPITULO);

        let data = payload(&[
            ("tutorial_id_nonce_field", "nonce:tutorial_id_nonce"),
            ("tutorial_id", "42"),
        ]);
        assert_eq!(save_tutorial_id(&mut cx, 300, &data), Ok(()));
        assert_eq!(
            cx.host_get_post_meta(300, TUTORIAL_ID_META).as_deref(),
            Some("42")
        );
    }

    #[test]
    fn save_rejects_an_invalid_nonce_without_writing() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 200, PODCAST);

        let data = payload(&[
            ("mp3_url_nonce_field", "bogus"),
            ("mp3-url", "https://cdn/x.mp3"),
        ]);
        assert_eq!(
            save_mp3_url(&mut cx, 200, &data),
            Err("invalid nonce".into())
        );
        assert!(cx.writes().is_empty());
    }

    #[test]
    fn save_rejects_a_missing_nonce_without_writing() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 200, PODCAST);

        let data = payload(&[("mp3-url", "https://cdn/x.mp3")]);
        assert_eq!(
            save_mp3_url(&mut cx, 200, &data),
            Err("invalid nonce".into())
        );
        assert!(cx.writes().is_empty());
    }

    #[test]
    fn save_rejects_a_missing_permission_without_writing() {
        let mut cx = TestCtx::new();
        post(&mut cx, 200, PODCAST);

        let data = payload(&[
            ("mp3_url_nonce_field", "nonce:mp3_url_nonce"),
            ("mp3-url", "https://cdn/x.mp3"),
        ]);
        assert_eq!(
            save_mp3_url(&mut cx, 200, &data),
            Err("insufficient permissions".into())
        );
        assert!(cx.writes().is_empty());
    }

    #[test]
    fn save_ignores_a_post_of_another_type() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 10, "post");

        let data = payload(&[
            ("mp3_url_nonce_field", "nonce:mp3_url_nonce"),
            ("mp3-url", "https://cdn/x.mp3"),
        ]);
        assert_eq!(save_mp3_url(&mut cx, 10, &data), Ok(()));
        assert!(cx.writes().is_empty());
    }

    #[test]
    fn save_url_keeps_the_query_string() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 200, PODCAST);

        // `esc_url_raw`-style storage must not encode the `&` like the display
        // sanitizer would.
        let data = payload(&[
            ("mp3_url_nonce_field", "nonce:mp3_url_nonce"),
            ("mp3-url", "https://cdn/x.mp3?a=1&b=2"),
        ]);
        assert_eq!(save_mp3_url(&mut cx, 200, &data), Ok(()));
        assert_eq!(
            cx.host_get_post_meta(200, AUDIO_META).as_deref(),
            Some("https://cdn/x.mp3?a=1&b=2")
        );
    }

    #[test]
    fn save_without_the_box_field_writes_nothing() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 30, APLICACION);

        // A valid nonce but no `version` field: the box was not submitted.
        let data = payload(&[("version_nonce_field", "nonce:version_nonce")]);
        assert_eq!(save_version(&mut cx, 30, &data), Ok(()));
        assert!(cx.writes().is_empty());
    }

    #[test]
    fn save_ignores_boxes_of_another_post_type() {
        let mut cx = TestCtx::new();
        authorized_post(&mut cx, 10, "post");

        let version = payload(&[
            ("version_nonce_field", "nonce:version_nonce"),
            ("version", "1.2.3"),
        ]);
        assert_eq!(save_version(&mut cx, 10, &version), Ok(()));

        let repository = payload(&[
            ("repository_url_nonce_field", "nonce:repository_url_nonce"),
            ("repository_url", "https://github.com/x/y"),
        ]);
        assert_eq!(save_repository_url(&mut cx, 10, &repository), Ok(()));

        assert!(cx.writes().is_empty());
    }

    #[test]
    fn register_declares_the_nine_boxes() {
        let mut cx = TestCtx::new();
        register(&mut cx);

        let boxes = &cx.extensions_ref().meta_boxes;
        let ids: Vec<(&str, &str)> = boxes
            .iter()
            .map(|reg| (reg.id.as_str(), reg.context.as_str()))
            .collect();
        assert_eq!(
            ids,
            [
                ("download_url", "normal"),
                ("repository_url", "normal"),
                ("version", "side"),
                ("mp3_url", "normal"),
                ("episode_number", "side"),
                ("season", "side"),
                ("numero_capitulo", "side"),
                ("tutorial_id", "side"),
                ("post_views", "side"),
            ]
        );
        assert_eq!(boxes.len(), 9);
    }
}
