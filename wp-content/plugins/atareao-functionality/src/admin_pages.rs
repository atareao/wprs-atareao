//! `wp-admin` configuration pages for Matrix, PocketID, and Mastodon integrations.
//!
//! Three top-level menu pages under `/wp-admin/admin.php?page=atareao-*`.
//! Each page is gated by `manage_options` capability and protected by CSRF nonces.

use crate::AtareaoContext;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use wprs_php::Value as PhpValue;
use wprs_sdk::{
    AdminPageMeta, AdminPageRegistration, AdminPageRequest, AdminPageResponse, register_admin_page,
};

/// Matrix settings page slug (`/wp-admin/admin.php?page=atareao-matrix`).
pub const MATRIX_PAGE_SLUG: &str = "atareao-matrix";
/// Matrix CSRF nonce action.
pub const MATRIX_NONCE_ACTION: &str = "atareao_matrix_manage";
/// Matrix option key in `wp_options`.
const MATRIX_OPTION_KEY: &str = "atareao_matrix_settings";

/// PocketID settings page slug (`/wp-admin/admin.php?page=atareao-pocketid`).
pub const POCKETID_PAGE_SLUG: &str = "atareao-pocketid";
/// PocketID CSRF nonce action.
pub const POCKETID_NONCE_ACTION: &str = "atareao_pocketid_manage";
/// PocketID option key in `wp_options`.
const POCKETID_OPTION_KEY: &str = "atareao_pocketid_settings";

/// Mastodon settings page slug (`/wp-admin/admin.php?page=atareao-mastodon`).
pub const MASTODON_PAGE_SLUG: &str = "atareao-mastodon";
/// Mastodon CSRF nonce action.
pub const MASTODON_NONCE_ACTION: &str = "atareao_mastodon_manage";
/// Mastodon option key in `wp_options`.
const MASTODON_OPTION_KEY: &str = "atareao_mastodon_settings";

/// Capability required by every Atareao admin page.
const REQUIRED_CAP: &str = "manage_options";

/// Register the three admin pages in `wp-admin`.
pub fn register<C: AtareaoContext + 'static>(cx: &mut C) {
    // Matrix
    register_admin_page(
        cx,
        AdminPageRegistration {
            meta: AdminPageMeta {
                slug: MATRIX_PAGE_SLUG.into(),
                page_title: "Atareao Matrix".into(),
                menu_title: "Matrix".into(),
                capability: REQUIRED_CAP.into(),
                icon: "dashicons-networking".into(),
                position: 82,
            },
            handler: Arc::new(handle_matrix_page),
        },
    );

    // PocketID
    register_admin_page(
        cx,
        AdminPageRegistration {
            meta: AdminPageMeta {
                slug: POCKETID_PAGE_SLUG.into(),
                page_title: "Atareao PocketID".into(),
                menu_title: "PocketID".into(),
                capability: REQUIRED_CAP.into(),
                icon: "dashicons-id".into(),
                position: 83,
            },
            handler: Arc::new(handle_pocketid_page),
        },
    );

    // Mastodon
    register_admin_page(
        cx,
        AdminPageRegistration {
            meta: AdminPageMeta {
                slug: MASTODON_PAGE_SLUG.into(),
                page_title: "Atareao Mastodon".into(),
                menu_title: "Mastodon".into(),
                capability: REQUIRED_CAP.into(),
                icon: "dashicons-share-alt2".into(),
                position: 84,
            },
            handler: Arc::new(handle_mastodon_page),
        },
    );
}

/// Matrix settings structure stored as JSON in `wp_options`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct MatrixSettings {
    homeserver: String,
    room_id: String,
    access_token: String,
    template: String,
}

/// PocketID settings structure stored as JSON in `wp_options`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct PocketIDSettings {
    issuer_url: String,
    client_id: String,
    client_secret: String,
    redirect_uri: String,
}

/// Mastodon settings structure stored as JSON in `wp_options`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct MastodonSettings {
    instance_url: String,
    client_id: String,
    client_secret: String,
    access_token: String,
    webhook_secret: String,
    auto_toot: bool,
}

/// Decode a settings struct stored as JSON in `wp_options`.
///
/// The value normally arrives as the stored string, but an import or a
/// migration can leave it already decoded by [`wprs_options::get`] into a PHP
/// array/object. Both shapes are re-encoded to JSON before deserializing so a
/// decoded row never silently falls back to defaults. Any parse failure keeps
/// the page usable with defaults and logs a warning. Absent options (the
/// `get` fallback `false`) decode to defaults without noise.
fn decode_settings<T>(key: &str, value: PhpValue) -> T
where
    T: serde::de::DeserializeOwned + Default,
{
    let json = match &value {
        PhpValue::String(bytes) => std::str::from_utf8(bytes).ok().map(str::to_owned),
        PhpValue::Array(_) | PhpValue::Object { .. } => wprs_php::encode_stored(&value)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok()),
        PhpValue::Null | PhpValue::Bool(_) | PhpValue::Int(_) | PhpValue::Float(_) => {
            return T::default();
        }
    };
    let Some(json) = json else {
        tracing::warn!(
            option = key,
            "atareao settings value is not valid UTF-8 JSON"
        );
        return T::default();
    };
    match serde_json::from_str(&json) {
        Ok(settings) => settings,
        Err(err) => {
            tracing::warn!(option = key, error = %err, "corrupt atareao settings; using defaults");
            T::default()
        }
    }
}

/// Load Matrix settings from `wp_options`.
fn load_matrix_settings<C: AtareaoContext>(cx: &mut C) -> MatrixSettings {
    match wprs_options::get(cx, MATRIX_OPTION_KEY, None) {
        Ok(value) => decode_settings(MATRIX_OPTION_KEY, value),
        Err(err) => {
            tracing::warn!(option = MATRIX_OPTION_KEY, error = %err, "cannot read Matrix settings");
            MatrixSettings::default()
        }
    }
}

/// Save Matrix settings to `wp_options` (autoload disabled: it holds a token).
fn save_matrix_settings<C: AtareaoContext>(
    cx: &mut C,
    settings: &MatrixSettings,
) -> Result<(), String> {
    let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
    let value = PhpValue::String(json.into_bytes());
    wprs_options::update(cx, MATRIX_OPTION_KEY, value, &PhpValue::Bool(false))
        .map_err(|e| e.to_string())
        .map(|_| ())
}

/// Render Matrix settings page.
fn render_matrix_page<C: AtareaoContext>(
    cx: &mut C,
    settings: &MatrixSettings,
    notice: Option<&str>,
    error: Option<&str>,
) -> String {
    let nonce = cx.security_create_nonce(MATRIX_NONCE_ACTION);
    let nonce_field = "atareao_matrix_nonce";

    let mut out = String::with_capacity(8 * 1024);
    out.push_str("<div class=\"wrap\">");

    // Header
    out.push_str("<h1>Matrix Settings</h1>");

    // Notices
    if let Some(msg) = notice {
        out.push_str(&format!(
            "<div class=\"notice notice-success is-dismissible\"><p>{}</p></div>",
            esc(msg)
        ));
    }
    if let Some(err) = error {
        out.push_str(&format!(
            "<div class=\"notice notice-error\"><p><strong>Error:</strong> {}</p></div>",
            esc(err)
        ));
    }

    // Form
    out.push_str(&format!(
        "<form method=\"post\" action=\"admin.php?page={}\">",
        MATRIX_PAGE_SLUG
    ));
    out.push_str(&format!(
        "<input type=\"hidden\" name=\"{nonce_field}\" value=\"{}\" />",
        esc(&nonce)
    ));

    out.push_str("<table class=\"form-table\" role=\"presentation\"><tbody>");

    // Homeserver
    out.push_str(&form_row(
        "Homeserver URL",
        "atareao_matrix_homeserver",
        "homeserver",
        "Your Matrix homeserver URL (e.g. https://matrix.example.com)",
        &settings.homeserver,
        "url",
    ));

    // Room ID
    out.push_str(&form_row(
        "Room ID",
        "atareao_matrix_room_id",
        "room_id",
        "The Matrix room ID to send messages to (e.g. !room:example.com)",
        &settings.room_id,
        "text",
    ));

    // Access Token
    out.push_str(&form_row(
        "Access Token",
        "atareao_matrix_access_token",
        "access_token",
        "Matrix access token with permission to send messages to the room",
        &settings.access_token,
        "password",
    ));

    // Template (optional)
    out.push_str(&form_row(
        "Message Template (optional)",
        "atareao_matrix_template",
        "template",
        "Template for messages. Use {title}, {url}, {excerpt} placeholders. Leave empty for default.",
        &settings.template,
        "textarea",
    ));

    out.push_str("</tbody></table>");

    out.push_str("<p class=\"submit\">");
    out.push_str("<button type=\"submit\" class=\"button button-primary button-large\">Save Matrix Settings</button>");
    out.push_str("</p>");

    out.push_str("</form>");
    out.push_str("</div>");

    out
}

/// Load PocketID settings from `wp_options`.
fn load_pocketid_settings<C: AtareaoContext>(cx: &mut C) -> PocketIDSettings {
    match wprs_options::get(cx, POCKETID_OPTION_KEY, None) {
        Ok(value) => decode_settings(POCKETID_OPTION_KEY, value),
        Err(err) => {
            tracing::warn!(option = POCKETID_OPTION_KEY, error = %err, "cannot read PocketID settings");
            PocketIDSettings::default()
        }
    }
}

/// Save PocketID settings to `wp_options` (autoload disabled: it holds a secret).
fn save_pocketid_settings<C: AtareaoContext>(
    cx: &mut C,
    settings: &PocketIDSettings,
) -> Result<(), String> {
    let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
    let value = PhpValue::String(json.into_bytes());
    wprs_options::update(cx, POCKETID_OPTION_KEY, value, &PhpValue::Bool(false))
        .map_err(|e| e.to_string())
        .map(|_| ())
}

/// Render PocketID settings page.
fn render_pocketid_page<C: AtareaoContext>(
    cx: &mut C,
    settings: &PocketIDSettings,
    notice: Option<&str>,
    error: Option<&str>,
) -> String {
    let nonce = cx.security_create_nonce(POCKETID_NONCE_ACTION);
    let nonce_field = "atareao_pocketid_nonce";

    // Auto-generate redirect URI if not set
    let redirect_uri = if settings.redirect_uri.is_empty() {
        format!(
            "{}/wp-json/atareao/v1/pocketid/callback",
            cx.security_site_url().trim_end_matches('/')
        )
    } else {
        settings.redirect_uri.clone()
    };

    let mut out = String::with_capacity(8 * 1024);
    out.push_str("<div class=\"wrap\">");

    // Header
    out.push_str("<h1>PocketID Settings</h1>");

    // Notices
    if let Some(msg) = notice {
        out.push_str(&format!(
            "<div class=\"notice notice-success is-dismissible\"><p>{}</p></div>",
            esc(msg)
        ));
    }
    if let Some(err) = error {
        out.push_str(&format!(
            "<div class=\"notice notice-error\"><p><strong>Error:</strong> {}</p></div>",
            esc(err)
        ));
    }

    // Form
    out.push_str(&format!(
        "<form method=\"post\" action=\"admin.php?page={}\">",
        POCKETID_PAGE_SLUG
    ));
    out.push_str(&format!(
        "<input type=\"hidden\" name=\"{nonce_field}\" value=\"{}\" />",
        esc(&nonce)
    ));

    out.push_str("<table class=\"form-table\" role=\"presentation\"><tbody>");

    // Issuer URL
    out.push_str(&form_row(
        "Issuer URL",
        "atareao_pocketid_issuer_url",
        "issuer_url",
        "Your PocketID issuer URL (e.g. https://pocketid.example.com)",
        &settings.issuer_url,
        "url",
    ));

    // Client ID
    out.push_str(&form_row(
        "Client ID",
        "atareao_pocketid_client_id",
        "client_id",
        "OAuth2 Client ID from PocketID",
        &settings.client_id,
        "text",
    ));

    // Client Secret
    out.push_str(&form_row(
        "Client Secret",
        "atareao_pocketid_client_secret",
        "client_secret",
        "OAuth2 Client Secret from PocketID",
        &settings.client_secret,
        "password",
    ));

    // Redirect URI (read-only, auto-generated)
    out.push_str(&form_row_readonly(
        "Redirect URI",
        "atareao_pocketid_redirect_uri",
        "redirect_uri",
        "Auto-generated callback URL for OAuth2 flow",
        &redirect_uri,
    ));

    out.push_str("</tbody></table>");

    out.push_str("<p class=\"submit\">");
    out.push_str("<button type=\"submit\" class=\"button button-primary button-large\">Save PocketID Settings</button>");
    out.push_str("</p>");

    out.push_str("</form>");
    out.push_str("</div>");

    out
}

/// Load Mastodon settings from `wp_options`.
fn load_mastodon_settings<C: AtareaoContext>(cx: &mut C) -> MastodonSettings {
    match wprs_options::get(cx, MASTODON_OPTION_KEY, None) {
        Ok(value) => decode_settings(MASTODON_OPTION_KEY, value),
        Err(err) => {
            tracing::warn!(option = MASTODON_OPTION_KEY, error = %err, "cannot read Mastodon settings");
            MastodonSettings::default()
        }
    }
}

/// Save Mastodon settings to `wp_options` (autoload disabled: it holds secrets).
fn save_mastodon_settings<C: AtareaoContext>(
    cx: &mut C,
    settings: &MastodonSettings,
) -> Result<(), String> {
    let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
    let value = PhpValue::String(json.into_bytes());
    wprs_options::update(cx, MASTODON_OPTION_KEY, value, &PhpValue::Bool(false))
        .map_err(|e| e.to_string())
        .map(|_| ())
}

/// Render Mastodon settings page.
fn render_mastodon_page<C: AtareaoContext>(
    cx: &mut C,
    settings: &MastodonSettings,
    notice: Option<&str>,
    error: Option<&str>,
) -> String {
    let nonce = cx.security_create_nonce(MASTODON_NONCE_ACTION);
    let nonce_field = "atareao_mastodon_nonce";

    let mut out = String::with_capacity(8 * 1024);
    out.push_str("<div class=\"wrap\">");

    // Header
    out.push_str("<h1>Mastodon Settings</h1>");

    // Notices
    if let Some(msg) = notice {
        out.push_str(&format!(
            "<div class=\"notice notice-success is-dismissible\"><p>{}</p></div>",
            esc(msg)
        ));
    }
    if let Some(err) = error {
        out.push_str(&format!(
            "<div class=\"notice notice-error\"><p><strong>Error:</strong> {}</p></div>",
            esc(err)
        ));
    }

    // Form
    out.push_str(&format!(
        "<form method=\"post\" action=\"admin.php?page={}\">",
        MASTODON_PAGE_SLUG
    ));
    out.push_str(&format!(
        "<input type=\"hidden\" name=\"{nonce_field}\" value=\"{}\" />",
        esc(&nonce)
    ));

    out.push_str("<table class=\"form-table\" role=\"presentation\"><tbody>");

    // Instance URL
    out.push_str(&form_row(
        "Instance URL",
        "atareao_mastodon_instance_url",
        "instance_url",
        "Your Mastodon instance URL (e.g. https://mastodon.example.com)",
        &settings.instance_url,
        "url",
    ));

    // Client ID
    out.push_str(&form_row(
        "Client ID",
        "atareao_mastodon_client_id",
        "client_id",
        "OAuth2 Client ID from Mastodon application",
        &settings.client_id,
        "text",
    ));

    // Client Secret
    out.push_str(&form_row(
        "Client Secret",
        "atareao_mastodon_client_secret",
        "client_secret",
        "OAuth2 Client Secret from Mastodon application",
        &settings.client_secret,
        "password",
    ));

    // Access Token
    out.push_str(&form_row(
        "Access Token",
        "atareao_mastodon_access_token",
        "access_token",
        "Mastodon access token with write:statuses scope",
        &settings.access_token,
        "password",
    ));

    // Webhook Secret
    out.push_str(&form_row(
        "Webhook Secret",
        "atareao_mastodon_webhook_secret",
        "webhook_secret",
        "Secret for verifying incoming webhook calls from Mastodon",
        &settings.webhook_secret,
        "password",
    ));

    // Auto Toot checkbox
    out.push_str(&checkbox_row(
        "Auto Toot",
        "atareao_mastodon_auto_toot",
        "auto_toot",
        "Automatically publish a toot when a new post is published",
        settings.auto_toot,
    ));

    out.push_str("</tbody></table>");

    out.push_str("<p class=\"submit\">");
    out.push_str("<button type=\"submit\" class=\"button button-primary button-large\">Save Mastodon Settings</button>");
    out.push_str("</p>");

    out.push_str("</form>");
    out.push_str("</div>");

    out
}

/// Matrix page handler.
fn handle_matrix_page<C: AtareaoContext>(cx: &mut C, req: &AdminPageRequest) -> AdminPageResponse {
    // Capability check
    if !cx.security_current_user_can(REQUIRED_CAP) {
        return AdminPageResponse::Error {
            status: 403,
            message: "Sorry, you are not allowed to manage these settings.".into(),
        };
    }

    if req.is_post() {
        // Verify nonce
        let sent_nonce = req.post_str("atareao_matrix_nonce").unwrap_or_default();
        if !cx.security_verify_nonce(&sent_nonce, MATRIX_NONCE_ACTION) {
            return AdminPageResponse::Error {
                status: 403,
                message: "Security check failed (invalid or expired nonce). Please go back and try again."
                    .into(),
            };
        }

        // Parse settings from POST
        let settings = MatrixSettings {
            homeserver: req
                .post_str("atareao_matrix_homeserver")
                .unwrap_or_default(),
            room_id: req.post_str("atareao_matrix_room_id").unwrap_or_default(),
            access_token: req
                .post_str("atareao_matrix_access_token")
                .unwrap_or_default(),
            template: req.post_str("atareao_matrix_template").unwrap_or_default(),
        };

        if let Err(err) = save_matrix_settings(cx, &settings) {
            // Keep the posted draft on screen: the write failed, so the stored
            // option is stale and reloading it would drop what the user typed.
            return AdminPageResponse::Html(render_matrix_page(cx, &settings, None, Some(&err)));
        }

        return AdminPageResponse::Redirect(
            cx.security_admin_url(&format!("admin.php?page={}&notice=saved", MATRIX_PAGE_SLUG)),
        );
    }

    // GET request
    let settings = load_matrix_settings(cx);
    let notice = req.get_str("notice");
    let notice_msg = match notice.as_deref() {
        Some("saved") => Some("Settings saved."),
        _ => None,
    };
    AdminPageResponse::Html(render_matrix_page(cx, &settings, notice_msg, None))
}

/// PocketID page handler.
fn handle_pocketid_page<C: AtareaoContext>(
    cx: &mut C,
    req: &AdminPageRequest,
) -> AdminPageResponse {
    // Capability check
    if !cx.security_current_user_can(REQUIRED_CAP) {
        return AdminPageResponse::Error {
            status: 403,
            message: "Sorry, you are not allowed to manage these settings.".into(),
        };
    }

    if req.is_post() {
        // Verify nonce
        let sent_nonce = req.post_str("atareao_pocketid_nonce").unwrap_or_default();
        if !cx.security_verify_nonce(&sent_nonce, POCKETID_NONCE_ACTION) {
            return AdminPageResponse::Error {
                status: 403,
                message: "Security check failed (invalid or expired nonce). Please go back and try again."
                    .into(),
            };
        }

        // Parse settings from POST
        let settings = PocketIDSettings {
            issuer_url: req
                .post_str("atareao_pocketid_issuer_url")
                .unwrap_or_default(),
            client_id: req
                .post_str("atareao_pocketid_client_id")
                .unwrap_or_default(),
            client_secret: req
                .post_str("atareao_pocketid_client_secret")
                .unwrap_or_default(),
            redirect_uri: req
                .post_str("atareao_pocketid_redirect_uri")
                .unwrap_or_default(),
        };

        if let Err(err) = save_pocketid_settings(cx, &settings) {
            // Keep the posted draft on screen: the write failed, so the stored
            // option is stale and reloading it would drop what the user typed.
            return AdminPageResponse::Html(render_pocketid_page(cx, &settings, None, Some(&err)));
        }

        return AdminPageResponse::Redirect(cx.security_admin_url(&format!(
            "admin.php?page={}&notice=saved",
            POCKETID_PAGE_SLUG
        )));
    }

    // GET request
    let settings = load_pocketid_settings(cx);
    let notice = req.get_str("notice");
    let notice_msg = match notice.as_deref() {
        Some("saved") => Some("Settings saved."),
        _ => None,
    };
    AdminPageResponse::Html(render_pocketid_page(cx, &settings, notice_msg, None))
}

/// Mastodon page handler.
fn handle_mastodon_page<C: AtareaoContext>(
    cx: &mut C,
    req: &AdminPageRequest,
) -> AdminPageResponse {
    // Capability check
    if !cx.security_current_user_can(REQUIRED_CAP) {
        return AdminPageResponse::Error {
            status: 403,
            message: "Sorry, you are not allowed to manage these settings.".into(),
        };
    }

    if req.is_post() {
        // Verify nonce
        let sent_nonce = req.post_str("atareao_mastodon_nonce").unwrap_or_default();
        if !cx.security_verify_nonce(&sent_nonce, MASTODON_NONCE_ACTION) {
            return AdminPageResponse::Error {
                status: 403,
                message: "Security check failed (invalid or expired nonce). Please go back and try again."
                    .into(),
            };
        }

        // Parse checkbox
        let auto_toot = matches!(
            req.post_str("atareao_mastodon_auto_toot").as_deref(),
            Some("1") | Some("on") | Some("true")
        );

        // Parse settings from POST
        let settings = MastodonSettings {
            instance_url: req
                .post_str("atareao_mastodon_instance_url")
                .unwrap_or_default(),
            client_id: req
                .post_str("atareao_mastodon_client_id")
                .unwrap_or_default(),
            client_secret: req
                .post_str("atareao_mastodon_client_secret")
                .unwrap_or_default(),
            access_token: req
                .post_str("atareao_mastodon_access_token")
                .unwrap_or_default(),
            webhook_secret: req
                .post_str("atareao_mastodon_webhook_secret")
                .unwrap_or_default(),
            auto_toot,
        };

        if let Err(err) = save_mastodon_settings(cx, &settings) {
            // Keep the posted draft on screen: the write failed, so the stored
            // option is stale and reloading it would drop what the user typed.
            return AdminPageResponse::Html(render_mastodon_page(cx, &settings, None, Some(&err)));
        }

        return AdminPageResponse::Redirect(cx.security_admin_url(&format!(
            "admin.php?page={}&notice=saved",
            MASTODON_PAGE_SLUG
        )));
    }

    // GET request
    let settings = load_mastodon_settings(cx);
    let notice = req.get_str("notice");
    let notice_msg = match notice.as_deref() {
        Some("saved") => Some("Settings saved."),
        _ => None,
    };
    AdminPageResponse::Html(render_mastodon_page(cx, &settings, notice_msg, None))
}

/// Generate a form table row for a text input.
fn form_row(
    label: &str,
    id: &str,
    name: &str,
    description: &str,
    value: &str,
    input_type: &str,
) -> String {
    let input = match input_type {
        "textarea" => format!(
            "<textarea id=\"{id}\" name=\"{name}\" class=\"large-text code\" rows=\"3\">{}</textarea>",
            esc(value)
        ),
        "password" => format!(
            "<input type=\"password\" id=\"{id}\" name=\"{name}\" value=\"{}\" class=\"regular-text\" autocomplete=\"off\" />",
            esc(value)
        ),
        _ => format!(
            "<input type=\"{input_type}\" id=\"{id}\" name=\"{name}\" value=\"{}\" class=\"regular-text\" />",
            esc(value)
        ),
    };
    format!(
        "<tr><th scope=\"row\"><label for=\"{id}\">{}</label></th><td>{input}<p class=\"description\">{}</p></td></tr>",
        esc(label),
        esc(description),
    )
}

/// Generate a form table row for a read-only input.
fn form_row_readonly(label: &str, id: &str, name: &str, description: &str, value: &str) -> String {
    let input = format!(
        "<input type=\"text\" id=\"{id}\" name=\"{name}\" value=\"{}\" class=\"regular-text\" readonly />",
        esc(value)
    );
    format!(
        "<tr><th scope=\"row\"><label for=\"{id}\">{}</label></th><td>{input}<p class=\"description\">{}</p></td></tr>",
        esc(label),
        esc(description),
    )
}

/// Generate a form table row for a checkbox.
fn checkbox_row(label: &str, id: &str, name: &str, description: &str, checked: bool) -> String {
    let chk = if checked { " checked" } else { "" };
    format!(
        "<tr><th scope=\"row\">{}</th><td><label><input type=\"checkbox\" id=\"{id}\" name=\"{name}\" value=\"1\"{chk} /> <strong>{}</strong></label><p class=\"description\">{}</p></td></tr>",
        esc(label),
        esc(label),
        esc(description),
    )
}

/// Basic HTML escaping for output.
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCtx;
    use wprs_php::{Key, PhpArray, Value};
    use wprs_sdk::{AdminPageRequest, AdminPageResponse, ExtensionContext};

    fn make_post(data: &[(&str, &str)]) -> PhpArray {
        let mut post = PhpArray::new();
        for (k, v) in data {
            post.insert(
                Key::from_bytes(k.as_bytes().to_vec()),
                Value::String(v.as_bytes().to_vec()),
            );
        }
        post
    }

    #[test]
    fn matrix_page_get_renders_form() {
        let mut cx = TestCtx::new();
        cx.grant_cap("manage_options");

        // Register the admin page
        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(MATRIX_PAGE_SLUG)
            .expect("Matrix admin page registered");

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "GET".into(),
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Html(html) => {
                assert!(html.contains("<h1>Matrix Settings</h1>"));
                assert!(html.contains("atareao_matrix_nonce"));
                assert!(html.contains("atareao_matrix_homeserver"));
                assert!(html.contains("atareao_matrix_room_id"));
                assert!(html.contains("atareao_matrix_access_token"));
                assert!(html.contains("atareao_matrix_template"));
                assert!(html.contains("Save Matrix Settings"));
            }
            _ => panic!("Expected HTML response"),
        }
    }

    #[test]
    fn matrix_page_post_saves_settings_and_redirects() {
        let mut cx = TestCtx::new();
        cx.grant_cap("manage_options");

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(MATRIX_PAGE_SLUG)
            .expect("Matrix admin page registered");

        let post = make_post(&[
            ("atareao_matrix_nonce", "nonce:atareao_matrix_manage"),
            ("atareao_matrix_homeserver", "https://matrix.example.com"),
            ("atareao_matrix_room_id", "!room:example.com"),
            ("atareao_matrix_access_token", "secret_token"),
            ("atareao_matrix_template", "New post: {title}"),
        ]);

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "POST".into(),
                post,
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Redirect(url) => {
                assert!(url.contains("notice=saved"));
            }
            _ => panic!("Expected Redirect response, got {:?}", resp),
        }

        // Verify settings were saved
        let saved = load_matrix_settings(&mut cx);
        assert_eq!(saved.homeserver, "https://matrix.example.com");
        assert_eq!(saved.room_id, "!room:example.com");
        assert_eq!(saved.access_token, "secret_token");
        assert_eq!(saved.template, "New post: {title}");
    }

    #[test]
    fn matrix_page_post_invalid_nonce_returns_403() {
        let mut cx = TestCtx::new();
        cx.grant_cap("manage_options");

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(MATRIX_PAGE_SLUG)
            .expect("Matrix admin page registered");

        let post = make_post(&[
            ("atareao_matrix_nonce", "invalid_nonce"),
            ("atareao_matrix_homeserver", "https://matrix.example.com"),
        ]);

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "POST".into(),
                post,
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Error { status, message } => {
                assert_eq!(status, 403);
                assert!(message.contains("Security check failed"));
            }
            _ => panic!("Expected Error response, got {:?}", resp),
        }
    }

    #[test]
    fn matrix_page_without_capability_returns_403() {
        let mut cx = TestCtx::new();
        // No capability granted

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(MATRIX_PAGE_SLUG)
            .expect("Matrix admin page registered");

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "GET".into(),
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Error { status, message } => {
                assert_eq!(status, 403);
                assert!(message.contains("not allowed"));
            }
            _ => panic!("Expected Error response, got {:?}", resp),
        }
    }

    #[test]
    fn pocketid_page_get_renders_form() {
        let mut cx = TestCtx::new();
        cx.grant_cap("manage_options");

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(POCKETID_PAGE_SLUG)
            .expect("PocketID admin page registered");

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "GET".into(),
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Html(html) => {
                assert!(html.contains("<h1>PocketID Settings</h1>"));
                assert!(html.contains("atareao_pocketid_nonce"));
                assert!(html.contains("atareao_pocketid_issuer_url"));
                assert!(html.contains("atareao_pocketid_client_id"));
                assert!(html.contains("atareao_pocketid_client_secret"));
                assert!(html.contains("atareao_pocketid_redirect_uri"));
                assert!(html.contains("Save PocketID Settings"));
            }
            _ => panic!("Expected HTML response"),
        }
    }

    #[test]
    fn pocketid_page_post_saves_settings_and_redirects() {
        let mut cx = TestCtx::new();
        cx.grant_cap("manage_options");

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(POCKETID_PAGE_SLUG)
            .expect("PocketID admin page registered");

        let post = make_post(&[
            ("atareao_pocketid_nonce", "nonce:atareao_pocketid_manage"),
            (
                "atareao_pocketid_issuer_url",
                "https://pocketid.example.com",
            ),
            ("atareao_pocketid_client_id", "client_123"),
            ("atareao_pocketid_client_secret", "secret_456"),
        ]);

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "POST".into(),
                post,
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Redirect(url) => {
                assert!(url.contains("notice=saved"));
            }
            _ => panic!("Expected Redirect response, got {:?}", resp),
        }

        let saved = load_pocketid_settings(&mut cx);
        assert_eq!(saved.issuer_url, "https://pocketid.example.com");
        assert_eq!(saved.client_id, "client_123");
        assert_eq!(saved.client_secret, "secret_456");
    }

    #[test]
    fn pocketid_page_post_invalid_nonce_returns_403() {
        let mut cx = TestCtx::new();
        cx.grant_cap("manage_options");

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(POCKETID_PAGE_SLUG)
            .expect("PocketID admin page registered");

        let post = make_post(&[
            ("atareao_pocketid_nonce", "invalid_nonce"),
            (
                "atareao_pocketid_issuer_url",
                "https://pocketid.example.com",
            ),
        ]);

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "POST".into(),
                post,
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Error { status, message } => {
                assert_eq!(status, 403);
                assert!(message.contains("Security check failed"));
            }
            _ => panic!("Expected Error response, got {:?}", resp),
        }
    }

    #[test]
    fn pocketid_page_without_capability_returns_403() {
        let mut cx = TestCtx::new();

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(POCKETID_PAGE_SLUG)
            .expect("PocketID admin page registered");

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "GET".into(),
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Error { status, message } => {
                assert_eq!(status, 403);
                assert!(message.contains("not allowed"));
            }
            _ => panic!("Expected Error response, got {:?}", resp),
        }
    }

    #[test]
    fn mastodon_page_get_renders_form() {
        let mut cx = TestCtx::new();
        cx.grant_cap("manage_options");

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(MASTODON_PAGE_SLUG)
            .expect("Mastodon admin page registered");

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "GET".into(),
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Html(html) => {
                assert!(html.contains("<h1>Mastodon Settings</h1>"));
                assert!(html.contains("atareao_mastodon_nonce"));
                assert!(html.contains("atareao_mastodon_instance_url"));
                assert!(html.contains("atareao_mastodon_client_id"));
                assert!(html.contains("atareao_mastodon_client_secret"));
                assert!(html.contains("atareao_mastodon_access_token"));
                assert!(html.contains("atareao_mastodon_webhook_secret"));
                assert!(html.contains("atareao_mastodon_auto_toot"));
                assert!(html.contains("Save Mastodon Settings"));
            }
            _ => panic!("Expected HTML response"),
        }
    }

    #[test]
    fn mastodon_page_post_saves_settings_and_redirects() {
        let mut cx = TestCtx::new();
        cx.grant_cap("manage_options");

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(MASTODON_PAGE_SLUG)
            .expect("Mastodon admin page registered");

        let post = make_post(&[
            ("atareao_mastodon_nonce", "nonce:atareao_mastodon_manage"),
            (
                "atareao_mastodon_instance_url",
                "https://mastodon.example.com",
            ),
            ("atareao_mastodon_client_id", "client_789"),
            ("atareao_mastodon_client_secret", "secret_abc"),
            ("atareao_mastodon_access_token", "token_xyz"),
            ("atareao_mastodon_webhook_secret", "webhook_secret"),
            ("atareao_mastodon_auto_toot", "1"),
        ]);

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "POST".into(),
                post,
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Redirect(url) => {
                assert!(url.contains("notice=saved"));
            }
            _ => panic!("Expected Redirect response, got {:?}", resp),
        }

        let saved = load_mastodon_settings(&mut cx);
        assert_eq!(saved.instance_url, "https://mastodon.example.com");
        assert_eq!(saved.client_id, "client_789");
        assert_eq!(saved.client_secret, "secret_abc");
        assert_eq!(saved.access_token, "token_xyz");
        assert_eq!(saved.webhook_secret, "webhook_secret");
        assert!(saved.auto_toot);
    }

    #[test]
    fn mastodon_page_post_invalid_nonce_returns_403() {
        let mut cx = TestCtx::new();
        cx.grant_cap("manage_options");

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(MASTODON_PAGE_SLUG)
            .expect("Mastodon admin page registered");

        let post = make_post(&[
            ("atareao_mastodon_nonce", "invalid_nonce"),
            (
                "atareao_mastodon_instance_url",
                "https://mastodon.example.com",
            ),
        ]);

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "POST".into(),
                post,
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Error { status, message } => {
                assert_eq!(status, 403);
                assert!(message.contains("Security check failed"));
            }
            _ => panic!("Expected Error response, got {:?}", resp),
        }
    }

    #[test]
    fn mastodon_page_without_capability_returns_403() {
        let mut cx = TestCtx::new();

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(MASTODON_PAGE_SLUG)
            .expect("Mastodon admin page registered");

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "GET".into(),
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Error { status, message } => {
                assert_eq!(status, 403);
                assert!(message.contains("not allowed"));
            }
            _ => panic!("Expected Error response, got {:?}", resp),
        }
    }

    #[test]
    fn matrix_page_save_failure_rerenders_draft_with_error() {
        let mut cx = TestCtx::new();
        cx.grant_cap("manage_options");
        cx.fail_option_writes();

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(MATRIX_PAGE_SLUG)
            .expect("Matrix admin page registered");

        let post = make_post(&[
            ("atareao_matrix_nonce", "nonce:atareao_matrix_manage"),
            ("atareao_matrix_homeserver", "https://draft.example.com"),
            ("atareao_matrix_room_id", "!draft:example.com"),
            ("atareao_matrix_access_token", "draft_token"),
            ("atareao_matrix_template", "Draft {title}"),
        ]);

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "POST".into(),
                post,
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Html(html) => {
                assert!(
                    html.contains("<strong>Error:</strong>"),
                    "missing error notice: {html}"
                );
                assert!(
                    html.contains("value=\"https://draft.example.com\""),
                    "draft homeserver must survive the failure: {html}"
                );
                assert!(
                    html.contains("value=\"!draft:example.com\""),
                    "draft room id must survive the failure: {html}"
                );
                assert!(
                    html.contains("value=\"draft_token\""),
                    "draft token must survive the failure: {html}"
                );
            }
            other => panic!("Expected HTML response, got {other:?}"),
        }
    }

    #[test]
    fn matrix_page_get_escapes_stored_values() {
        let mut cx = TestCtx::new();
        cx.grant_cap("manage_options");
        cx.set_option(
            MATRIX_OPTION_KEY,
            r#"{"homeserver":"https://matrix.example.com","room_id":"<script>\"'&","access_token":"token","template":""}"#,
        );

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(MATRIX_PAGE_SLUG)
            .expect("Matrix admin page registered");

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "GET".into(),
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Html(html) => {
                assert!(
                    !html.contains("<script>"),
                    "stored value must not be emitted raw: {html}"
                );
                assert!(
                    html.contains("&lt;script&gt;"),
                    "missing &lt; escape: {html}"
                );
                assert!(html.contains("&quot;"), "missing &quot; escape: {html}");
                assert!(html.contains("&#39;"), "missing &#39; escape: {html}");
                assert!(html.contains("&amp;"), "missing &amp; escape: {html}");
            }
            other => panic!("Expected HTML response, got {other:?}"),
        }
    }

    #[test]
    fn load_matrix_settings_accepts_decoded_json_array() {
        let mut cx = TestCtx::new();
        // A migration/import may leave the option already decoded by
        // `wprs_options::get`; it must not fall back to defaults.
        cx.set_option(
            MATRIX_OPTION_KEY,
            r#"{"homeserver":"https://matrix.example.com","room_id":"!room:example.com","access_token":"secret","template":"{title}"}"#,
        );

        let settings = load_matrix_settings(&mut cx);

        assert_eq!(settings.homeserver, "https://matrix.example.com");
        assert_eq!(settings.room_id, "!room:example.com");
        assert_eq!(settings.access_token, "secret");
        assert_eq!(settings.template, "{title}");
    }

    #[test]
    fn pocketid_page_post_without_capability_returns_403() {
        let mut cx = TestCtx::new();

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(POCKETID_PAGE_SLUG)
            .expect("PocketID admin page registered");

        let post = make_post(&[("atareao_pocketid_nonce", "nonce:atareao_pocketid_manage")]);

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "POST".into(),
                post,
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Error { status, message } => {
                assert_eq!(status, 403);
                assert!(message.contains("not allowed"));
            }
            other => panic!("Expected Error response, got {other:?}"),
        }
    }

    #[test]
    fn mastodon_page_post_unchecked_auto_toot_round_trips() {
        let mut cx = TestCtx::new();
        cx.grant_cap("manage_options");

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(MASTODON_PAGE_SLUG)
            .expect("Mastodon admin page registered");

        let enabled = make_post(&[
            ("atareao_mastodon_nonce", "nonce:atareao_mastodon_manage"),
            (
                "atareao_mastodon_instance_url",
                "https://mastodon.example.com",
            ),
            ("atareao_mastodon_auto_toot", "1"),
        ]);
        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "POST".into(),
                post: enabled,
                ..Default::default()
            },
        );
        assert!(
            matches!(resp, AdminPageResponse::Redirect(_)),
            "expected redirect, got {resp:?}"
        );
        assert!(load_mastodon_settings(&mut cx).auto_toot);

        // An unchecked checkbox is simply absent from the POST body.
        let disabled = make_post(&[
            ("atareao_mastodon_nonce", "nonce:atareao_mastodon_manage"),
            (
                "atareao_mastodon_instance_url",
                "https://mastodon.example.com",
            ),
        ]);
        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "POST".into(),
                post: disabled,
                ..Default::default()
            },
        );
        assert!(
            matches!(resp, AdminPageResponse::Redirect(_)),
            "expected redirect, got {resp:?}"
        );
        assert!(
            !load_mastodon_settings(&mut cx).auto_toot,
            "unchecked auto_toot must be persisted as false"
        );
        assert_eq!(
            cx.autoload_writes()
                .last()
                .map(|(name, mode)| (name.as_str(), mode.as_str())),
            Some(("atareao_mastodon_settings", "off")),
            "settings with secrets must not be autoloaded"
        );
    }

    #[test]
    fn mastodon_page_post_with_matrix_nonce_returns_403() {
        let mut cx = TestCtx::new();
        cx.grant_cap("manage_options");

        register(&mut cx);

        let page = cx
            .extensions()
            .find_admin_page(MASTODON_PAGE_SLUG)
            .expect("Mastodon admin page registered");

        let post = make_post(&[
            ("atareao_mastodon_nonce", "nonce:atareao_matrix_manage"),
            (
                "atareao_mastodon_instance_url",
                "https://mastodon.example.com",
            ),
        ]);

        let resp = (page.handler)(
            &mut cx,
            &AdminPageRequest {
                method: "POST".into(),
                post,
                ..Default::default()
            },
        );

        match resp {
            AdminPageResponse::Error { status, message } => {
                assert_eq!(status, 403);
                assert!(message.contains("Security check failed"));
            }
            other => panic!("Expected Error response, got {other:?}"),
        }
    }

    #[test]
    fn esc_escapes_html_special_chars() {
        assert_eq!(esc("a&b"), "a&amp;b");
        assert_eq!(esc("<script>"), "&lt;script&gt;");
        assert_eq!(esc("\"quotes\""), "&quot;quotes&quot;");
        assert_eq!(esc("'single'"), "&#39;single&#39;");
        assert_eq!(esc("normal"), "normal");
    }
}
