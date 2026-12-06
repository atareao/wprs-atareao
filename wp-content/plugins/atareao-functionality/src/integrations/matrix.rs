//! Entrega de mensajes del formulario de contacto a una sala de Matrix.
//!
//! La configuración vive en la opción `atareao_matrix_settings` (JSON, autoload
//! desactivado porque contiene el token) y es la única fuente de verdad: la
//! página de administración de `admin_pages` importa [`MatrixConfig`] de aquí.
//!
//! El envío usa `wp_remote_post` (no `wp_safe_remote_post`): el homeserver es
//! configuración de operador y puede vivir en la tailnet o en una red privada.
//! El token viaja **solo** en la cabecera `Authorization`; nunca aparece en
//! logs, en errores ni en el cuerpo de la respuesta.

use crate::AtareaoContext;
use crate::html::escape_html;
use crate::integrations::settings::decode_settings;
use serde::{Deserialize, Serialize};
use wprs_http_client::RequestArgs;
use wprs_php::{Value, Value as PhpValue};

/// Clave de la opción única de configuración Matrix en `wp_options`.
pub const MATRIX_OPTION_KEY: &str = "atareao_matrix_settings";

/// Plantilla usada cuando la configuración no define una para el contacto.
pub const DEFAULT_TEMPLATE: &str = "{name} <{email}>\nAsunto: {subject}\n\n{message}";

/// Plantilla de notificación de publicación usada cuando la configuración no
/// define una. Incluye título, URL y extracto, como exige la spec.
pub const DEFAULT_NOTIFICATION_TEMPLATE: &str = "{title} - {url}\n{excerpt}";

/// Prioridad del hook `transition_post_status`.
///
/// Debe ser **>= 20**: los callbacks core corren hasta la prioridad 20 y el
/// guardado REST rechaza el publish (`unsupported("transition callbacks before
/// the core ones")`) si hay algún callback por debajo.
pub const TRANSITION_PRIORITY: i64 = 20;

/// Configuración Matrix persistida como JSON en `wp_options`.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MatrixConfig {
    /// Base del homeserver, p. ej. `https://matrix.example.com`.
    pub homeserver: String,
    /// Sala destino, p. ej. `!room:example.com`.
    pub room_id: String,
    /// Token del bot; viaja solo en la cabecera `Authorization`.
    pub access_token: String,
    /// Plantilla del mensaje de contacto con `{name}`, `{email}`, `{subject}`
    /// y `{message}`.
    pub template: String,
    /// Plantilla de la notificación de publicación con `{title}`, `{url}` y
    /// `{excerpt}`. Vacía → [`DEFAULT_NOTIFICATION_TEMPLATE`].
    pub message_template: String,
}

/// `Debug` manual: el token nunca debe aparecer en logs ni en mensajes de test.
impl std::fmt::Debug for MatrixConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MatrixConfig")
            .field("homeserver", &self.homeserver)
            .field("room_id", &self.room_id)
            .field("access_token", &"<redacted>")
            .field("template", &self.template)
            .field("message_template", &self.message_template)
            .finish()
    }
}

impl MatrixConfig {
    /// `true` solo si `homeserver`, `room_id` y `access_token` no están vacíos.
    pub fn is_configured(&self) -> bool {
        !self.homeserver.trim().is_empty()
            && !self.room_id.trim().is_empty()
            && !self.access_token.trim().is_empty()
    }

    /// Normaliza el `homeserver` (sin barra final) y compone el endpoint de envío.
    pub fn send_endpoint(&self, room_id: &str) -> Result<String, MatrixError> {
        let homeserver = self.homeserver.trim().trim_end_matches('/');
        let room_id = room_id.trim();
        if homeserver.is_empty() || room_id.is_empty() || room_id.contains(char::is_whitespace) {
            return Err(MatrixError::InvalidEndpoint);
        }
        let parsed = url::Url::parse(homeserver).map_err(|_| MatrixError::InvalidEndpoint)?;
        if !matches!(parsed.scheme(), "http" | "https") || parsed.host().is_none() {
            return Err(MatrixError::InvalidEndpoint);
        }
        Ok(format!(
            "{homeserver}/_matrix/client/v3/rooms/{room_id}/send/m.room.message"
        ))
    }
}

/// Mensaje ya validado que se entrega a Matrix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactMessage {
    pub name: String,
    pub email: String,
    pub subject: String,
    pub body: String,
}

/// Payload `m.room.message` (`m.text` + `formatted_body`).
#[derive(Debug, Clone, Serialize)]
pub struct MatrixPayload {
    pub msgtype: &'static str,
    pub body: String,
    pub format: &'static str,
    pub formatted_body: String,
}

/// Errores del envío a Matrix, sin datos del token ni de la respuesta cruda.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MatrixError {
    #[error("matrix settings are incomplete")]
    NotConfigured,
    #[error("invalid matrix homeserver or room")]
    InvalidEndpoint,
    #[error("matrix request failed with status {status}")]
    Http { status: u16 },
    #[error("matrix request could not be sent")]
    Transport,
    #[error("matrix response could not be processed")]
    Response,
}

/// Lee y decodifica `atareao_matrix_settings`; ausente o corrupta → defaults.
pub fn load_config<C: AtareaoContext>(cx: &mut C) -> MatrixConfig {
    match wprs_options::get(cx, MATRIX_OPTION_KEY, None) {
        Ok(value) => decode_settings(MATRIX_OPTION_KEY, value),
        Err(err) => {
            tracing::warn!(option = MATRIX_OPTION_KEY, error = %err, "cannot read Matrix settings");
            MatrixConfig::default()
        }
    }
}

/// Guarda la configuración (autoload desactivado: contiene el token).
pub fn save_config<C: AtareaoContext>(cx: &mut C, config: &MatrixConfig) -> Result<(), String> {
    let json = serde_json::to_string(config).map_err(|e| e.to_string())?;
    let value = PhpValue::String(json.into_bytes());
    wprs_options::update(cx, MATRIX_OPTION_KEY, value, &PhpValue::Bool(false))
        .map_err(|e| e.to_string())
        .map(|_| ())
}

/// Sustituye `placeholders` en `template` en una sola pasada.
///
/// Los placeholders desconocidos se preservan literales y los valores
/// insertados no se vuelven a expandir: un `{message}` dentro de un nombre se
/// entrega tal cual.
fn substitute(template: &str, placeholders: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let candidate = &rest[start..];
        match placeholders
            .iter()
            .find_map(|(key, value)| candidate.strip_prefix(key).map(|tail| (*value, tail)))
        {
            Some((value, tail)) => {
                out.push_str(value);
                rest = tail;
            }
            None => {
                out.push('{');
                rest = &candidate[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Sustituye `{name}`, `{email}`, `{subject}` y `{message}` en `template`.
///
/// Los placeholders desconocidos se preservan literales. Una plantilla vacía
/// (o solo espacios) cae a [`DEFAULT_TEMPLATE`].
pub fn render_template(template: &str, message: &ContactMessage) -> String {
    let template = if template.trim().is_empty() {
        DEFAULT_TEMPLATE
    } else {
        template
    };
    substitute(
        template,
        &[
            ("{name}", message.name.as_str()),
            ("{email}", message.email.as_str()),
            ("{subject}", message.subject.as_str()),
            ("{message}", message.body.as_str()),
        ],
    )
}

/// Valores del post que viajan en la notificación de publicación.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PostNotification {
    pub title: String,
    pub url: String,
    pub excerpt: String,
}

/// Extrae título, URL y extracto de un `WP_Post` (`Value::Object`).
///
/// La URL es el `guid`, que WordPress clásico mantiene igual al permalink del
/// post publicado; si viene vacío se compone con `home` y `post_name`.
pub fn notification_from_post<C: AtareaoContext>(cx: &mut C, post: &Value) -> PostNotification {
    let guid = post_prop(post, "guid");
    let url = if guid.trim().is_empty() {
        permalink_fallback(cx, &post_prop(post, "post_name"))
    } else {
        guid
    };
    PostNotification {
        title: post_prop(post, "post_title"),
        url,
        excerpt: post_prop(post, "post_excerpt"),
    }
}

/// Lee una propiedad escalar de un `WP_Post`; ausente o no escalar → `""`.
fn post_prop(post: &Value, name: &str) -> String {
    let Value::Object { properties, .. } = post else {
        return String::new();
    };
    properties
        .get_bytes(name.as_bytes())
        .map(|value| String::from_utf8_lossy(&value.to_string_bytes()).into_owned())
        .unwrap_or_default()
}

/// Compone `home` + `post_name` cuando el post no trae `guid`.
fn permalink_fallback<C: AtareaoContext>(cx: &mut C, slug: &str) -> String {
    let slug = slug.trim();
    if slug.is_empty() {
        return String::new();
    }
    let home = match wprs_options::get(cx, "home", None) {
        Ok(Value::String(bytes)) => String::from_utf8_lossy(&bytes).into_owned(),
        _ => String::new(),
    };
    let home = home.trim().trim_end_matches('/');
    if home.is_empty() {
        return String::new();
    }
    format!("{home}/{slug}/")
}

/// Sustituye `{title}`, `{url}` y `{excerpt}` en la plantilla de notificación.
///
/// Una plantilla vacía (o solo espacios) cae a
/// [`DEFAULT_NOTIFICATION_TEMPLATE`].
pub fn render_notification(template: &str, notice: &PostNotification) -> String {
    let template = if template.trim().is_empty() {
        DEFAULT_NOTIFICATION_TEMPLATE
    } else {
        template
    };
    substitute(
        template,
        &[
            ("{title}", notice.title.as_str()),
            ("{url}", notice.url.as_str()),
            ("{excerpt}", notice.excerpt.as_str()),
        ],
    )
}

/// Compone el `m.room.message` con el texto plano ya renderizado.
fn payload_from_body(body: String) -> MatrixPayload {
    let formatted_body = escape_html(&body).replace('\n', "<br />");
    MatrixPayload {
        msgtype: "m.text",
        body,
        format: "org.matrix.custom.html",
        formatted_body,
    }
}

/// Construye el payload Matrix del mensaje de contacto.
pub fn build_payload(template: &str, message: &ContactMessage) -> MatrixPayload {
    payload_from_body(render_template(template, message))
}

/// Construye el payload Matrix de la notificación de publicación.
pub fn build_notification_payload(template: &str, notice: &PostNotification) -> MatrixPayload {
    payload_from_body(render_notification(template, notice))
}

/// Envía `payload` a la sala: un único `wp_remote_post` con
/// `Authorization: Bearer`.
///
/// Solo `200..=299` cuenta como éxito. El token, el payload y la respuesta
/// cruda del homeserver nunca se registran ni se incluyen en el error.
fn deliver<C: AtareaoContext>(
    cx: &mut C,
    config: &MatrixConfig,
    payload: &MatrixPayload,
) -> Result<(), MatrixError> {
    if !config.is_configured() {
        return Err(MatrixError::NotConfigured);
    }
    let endpoint = config.send_endpoint(&config.room_id)?;
    let body = serde_json::to_vec(payload).map_err(|_| MatrixError::Response)?;

    let args = RequestArgs {
        timeout: Some(10.0),
        redirection: Some(0),
        headers: vec![
            (
                "Authorization".to_string(),
                format!("Bearer {}", config.access_token),
            ),
            ("Content-Type".to_string(), "application/json".to_string()),
        ],
        body: Some(body),
        ..RequestArgs::default()
    };

    let response = wprs_http_client::wp_remote_post(cx, &endpoint, args).map_err(|err| {
        tracing::warn!(
            code = %err.code,
            room_id = %config.room_id,
            "matrix request could not be sent"
        );
        MatrixError::Transport
    })?;

    let status = response.response.code;
    if (200..=299).contains(&status) {
        tracing::debug!(status, room_id = %config.room_id, "matrix message delivered");
        Ok(())
    } else {
        tracing::warn!(
            status,
            room_id = %config.room_id,
            "matrix rejected the message"
        );
        Err(MatrixError::Http { status })
    }
}

/// Envía el mensaje de contacto con la plantilla de contacto.
pub fn send_contact_message<C: AtareaoContext>(
    cx: &mut C,
    config: &MatrixConfig,
    message: &ContactMessage,
) -> Result<(), MatrixError> {
    let payload = build_payload(&config.template, message);
    deliver(cx, config, &payload)
}

/// Envía la notificación de publicación con `message_template`.
pub fn send_notification<C: AtareaoContext>(
    cx: &mut C,
    config: &MatrixConfig,
    notice: &PostNotification,
) -> Result<(), MatrixError> {
    let payload = build_notification_payload(&config.message_template, notice);
    deliver(cx, config, &payload)
}

/// Registra el anuncio de Matrix al publicar un post.
///
/// El hook `transition_post_status` recibe `(new_status, old_status, post)`.
/// Solo se notifica la primera transición a `publish`: las actualizaciones de
/// un post ya publicado no generan mensaje.
///
/// La prioridad es [`TRANSITION_PRIORITY`], no 10: los callbacks core de
/// `transition_post_status` corren hasta la prioridad 20 y el guardado REST
/// rechaza el publish (`unsupported("transition callbacks before the core
/// ones")`) si hay algún callback por debajo.
pub fn register_matrix_publish_notification<C: AtareaoContext + 'static>(cx: &mut C) {
    wprs_sdk::hooks::add_action_dynamic(
        cx,
        "transition_post_status",
        TRANSITION_PRIORITY,
        3,
        |cx, args| {
            notify_published_post(cx, args);
        },
    );
}

/// Cuerpo del hook `transition_post_status` (`args[2]` es el post).
pub fn notify_published_post<C: AtareaoContext>(cx: &mut C, args: &[Value]) {
    let status = |index: usize| {
        args.get(index)
            .map(|value| String::from_utf8_lossy(&value.to_string_bytes()).into_owned())
            .unwrap_or_default()
    };
    if status(0) != "publish" || status(1) == "publish" {
        return;
    }
    let Some(post) = args.get(2) else {
        tracing::warn!("transition_post_status fired without a post");
        return;
    };
    let notice = notification_from_post(cx, post);
    if notice.title.trim().is_empty() {
        tracing::debug!("published post without title; skipping matrix notification");
        return;
    }
    let config = load_config(cx);
    if !config.is_configured() {
        tracing::warn!(
            room_id = %config.room_id,
            "matrix notification skipped: matrix is not configured"
        );
        return;
    }
    match send_notification(cx, &config, &notice) {
        Ok(()) => tracing::info!(room_id = %config.room_id, "Matrix notification sent"),
        Err(err) => tracing::warn!(
            room_id = %config.room_id,
            error = %err,
            "matrix publish notification failed"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TestCtx, http_response_value as response_value, mock_http};
    use wprs_php::Value;

    fn configured() -> MatrixConfig {
        MatrixConfig {
            homeserver: "https://matrix.example.com/".to_string(),
            room_id: "!room:example.com".to_string(),
            access_token: "s3cr3t".to_string(),
            template: String::new(),
            message_template: String::new(),
        }
    }

    fn message() -> ContactMessage {
        ContactMessage {
            name: "Ana".to_string(),
            email: "ana@example.com".to_string(),
            subject: "Hola".to_string(),
            body: "Probando".to_string(),
        }
    }

    // =========================================================================
    // Configuración
    // =========================================================================

    #[test]
    fn is_configured_requires_homeserver_room_and_token() {
        assert!(configured().is_configured());

        for broken in [
            MatrixConfig {
                homeserver: String::new(),
                ..configured()
            },
            MatrixConfig {
                room_id: "  ".to_string(),
                ..configured()
            },
            MatrixConfig {
                access_token: String::new(),
                ..configured()
            },
        ] {
            assert!(!broken.is_configured(), "config incompleta: {broken:?}");
        }
    }

    #[test]
    fn send_endpoint_strips_the_trailing_slash() {
        assert_eq!(
            configured().send_endpoint("!room:example.com"),
            Ok(
                "https://matrix.example.com/_matrix/client/v3/rooms/!room:example.com/send/m.room.message"
                    .to_string()
            )
        );
    }

    #[test]
    fn send_endpoint_rejects_incomplete_or_invalid_config() {
        assert_eq!(
            MatrixConfig::default().send_endpoint("!room:example.com"),
            Err(MatrixError::InvalidEndpoint)
        );
        assert_eq!(
            configured().send_endpoint(""),
            Err(MatrixError::InvalidEndpoint)
        );
        for homeserver in ["ftp://matrix.example.com", "matrix.example.com", ""] {
            let config = MatrixConfig {
                homeserver: homeserver.to_string(),
                ..configured()
            };
            assert_eq!(
                config.send_endpoint("!room:example.com"),
                Err(MatrixError::InvalidEndpoint),
                "homeserver {homeserver:?} no es un endpoint http(s)"
            );
        }
    }

    #[test]
    fn load_config_absent_or_corrupt_returns_defaults() {
        let mut cx = TestCtx::new();
        assert_eq!(load_config(&mut cx), MatrixConfig::default());

        cx.set_option(MATRIX_OPTION_KEY, "{not json");
        assert_eq!(load_config(&mut cx), MatrixConfig::default());
    }

    #[test]
    fn load_config_reads_the_stored_option() {
        let mut cx = TestCtx::new();
        cx.set_option(
            MATRIX_OPTION_KEY,
            r#"{"homeserver":"https://matrix.example.com","room_id":"!r:example.com","access_token":"s3cr3t","template":"{name}"}"#,
        );

        let config = load_config(&mut cx);
        assert_eq!(config.homeserver, "https://matrix.example.com");
        assert_eq!(config.room_id, "!r:example.com");
        assert_eq!(config.access_token, "s3cr3t");
        assert_eq!(config.template, "{name}");
    }

    #[test]
    fn save_config_round_trips_without_autoload() {
        let mut cx = TestCtx::new();
        // La opción ya existe: el guardado pasa por `update_option`, el único
        // camino donde la política de autoload queda registrada.
        cx.set_option(MATRIX_OPTION_KEY, "{}");
        save_config(&mut cx, &configured()).expect("la escritura debe funcionar");

        assert_eq!(load_config(&mut cx), configured());
        assert_eq!(
            cx.autoload_writes()
                .last()
                .map(|(name, mode)| (name.as_str(), mode.as_str())),
            Some((MATRIX_OPTION_KEY, "off")),
            "la configuración con token no debe autoloadearse"
        );
    }

    // =========================================================================
    // Plantilla y payload
    // =========================================================================

    #[test]
    fn render_template_empty_uses_the_default_with_all_four_values() {
        let rendered = render_template("", &message());
        for expected in ["Ana", "ana@example.com", "Hola", "Probando"] {
            assert!(
                rendered.contains(expected),
                "falta {expected:?}: {rendered}"
            );
        }
    }

    #[test]
    fn render_template_substitutes_known_placeholders_and_keeps_unknown() {
        let rendered = render_template(
            "{name}|{email}|{subject}|{message}|{desconocido}",
            &message(),
        );
        assert_eq!(rendered, "Ana|ana@example.com|Hola|Probando|{desconocido}");
    }

    #[test]
    fn render_template_does_not_re_expand_inserted_values() {
        let nested = ContactMessage {
            name: "{message}".to_string(),
            ..message()
        };
        assert_eq!(render_template("{name}", &nested), "{message}");
        assert_eq!(
            render_template("{name}|{message}", &nested),
            "{message}|Probando"
        );
        // Un `{` sin placeholder conocido se preserva tal cual.
        assert_eq!(render_template("a {name", &nested), "a {name");
    }

    #[test]
    fn build_payload_is_m_text_with_escaped_html() {
        let payload = build_payload("{name} <{email}>\n{message}", &message());

        assert_eq!(payload.msgtype, "m.text");
        assert_eq!(payload.format, "org.matrix.custom.html");
        assert!(payload.body.contains("Ana <ana@example.com>"));
        assert!(payload.body.contains("Probando"));
        assert!(
            payload
                .formatted_body
                .contains("Ana &lt;ana@example.com&gt;"),
            "el HTML debe ir escapado: {}",
            payload.formatted_body
        );
        assert!(
            !payload.formatted_body.contains("<ana@"),
            "no puede colarse HTML crudo: {}",
            payload.formatted_body
        );
    }

    // =========================================================================
    // Escenario 1 — POST válido entrega a Matrix
    // =========================================================================

    #[test]
    fn send_contact_message_posts_once_with_bearer_and_json_body() {
        let mut cx = TestCtx::new();
        let captured = mock_http(&mut cx, vec![response_value(200, r#"{"event_id":"$abc"}"#)]);

        send_contact_message(&mut cx, &configured(), &message())
            .expect("con 200 la entrega debe considerarse exitosa");

        let requests = captured.lock().expect("mutex no envenenado").clone();
        assert_eq!(requests.len(), 1, "exactamente una petición a Matrix");
        let request = &requests[0];
        assert_eq!(request.method, "POST");
        assert_eq!(
            request.url,
            "https://matrix.example.com/_matrix/client/v3/rooms/!room:example.com/send/m.room.message"
        );
        assert!(
            request
                .headers
                .iter()
                .any(|(name, value)| name.eq_ignore_ascii_case("authorization")
                    && value == "Bearer s3cr3t"),
            "falta el Bearer: {:?}",
            request.headers
        );
        assert!(
            request
                .headers
                .iter()
                .any(|(name, value)| name.eq_ignore_ascii_case("content-type")
                    && value.starts_with("application/json")),
            "falta el Content-Type: {:?}",
            request.headers
        );
    }

    /// El cuerpo que se serializa en `wp_remote_post` tiene la forma
    /// `m.room.message` que exige Matrix.
    ///
    /// `wprs-http-client` no expone el `body` a `pre_http_request`, así que el
    /// contrato del JSON se ancla aquí, sobre el mismo `build_payload` que usa
    /// el envío.
    #[test]
    fn serialized_payload_matches_the_matrix_contract() {
        let payload = build_payload("", &message());
        let json = serde_json::to_value(&payload).expect("el payload debe serializarse");

        assert_eq!(json["msgtype"], "m.text");
        assert_eq!(json["format"], "org.matrix.custom.html");
        let plain = json["body"].as_str().unwrap_or_default();
        for expected in ["Ana", "ana@example.com", "Hola", "Probando"] {
            assert!(plain.contains(expected), "falta {expected:?} en {plain}");
        }
        assert!(
            json["formatted_body"]
                .as_str()
                .unwrap_or_default()
                .contains("Ana"),
            "el formatted_body debe llevar el mensaje"
        );
    }

    // =========================================================================
    // Escenario 4 — errores HTTP y de transporte
    // =========================================================================

    #[test]
    fn send_contact_message_maps_every_non_2xx_status() {
        for status in [401_u16, 403, 429, 500] {
            let mut cx = TestCtx::new();
            let captured = mock_http(&mut cx, vec![response_value(status, "nope")]);

            assert_eq!(
                send_contact_message(&mut cx, &configured(), &message()),
                Err(MatrixError::Http { status }),
                "status {status} debe mapearse a Http"
            );
            assert_eq!(captured.lock().expect("mutex").len(), 1);
        }
    }

    #[test]
    fn send_contact_message_maps_transport_failures() {
        let mut cx = TestCtx::new();
        // `pre_http_request` devuelve una forma inválida: el cliente HTTP lo
        // traduce a `HttpError`, que el envío mapea a `Transport`.
        let _captured = mock_http(&mut cx, vec![Value::Null]);

        assert_eq!(
            send_contact_message(&mut cx, &configured(), &message()),
            Err(MatrixError::Transport)
        );
    }

    #[test]
    fn errors_never_expose_the_access_token() {
        let mut cx = TestCtx::new();
        let _captured = mock_http(&mut cx, vec![response_value(401, "s3cr3t revoked")]);

        let error =
            send_contact_message(&mut cx, &configured(), &message()).expect_err("401 no es éxito");

        let rendered = format!("{error} {error:?}");
        assert!(
            !rendered.contains("s3cr3t"),
            "el error filtra el token: {rendered}"
        );
        assert!(
            !rendered.contains("revoked"),
            "el error no debe incluir la respuesta cruda: {rendered}"
        );
    }

    // =========================================================================
    // Notificación de publicación — helpers
    // =========================================================================

    /// Configuración con la plantilla de notificación de publicación.
    fn notification_config() -> MatrixConfig {
        MatrixConfig {
            message_template: "{title} - {url}\n{excerpt}".to_string(),
            ..configured()
        }
    }

    /// `WP_Post` mínimo con las propiedades que lee la notificación.
    fn wp_post(title: &str, excerpt: &str, guid: &str, slug: &str) -> Value {
        let mut properties = wprs_php::PhpArray::new();
        for (name, value) in [
            ("post_title", title),
            ("post_excerpt", excerpt),
            ("guid", guid),
            ("post_name", slug),
            ("post_type", "tutorial"),
            ("post_status", "publish"),
        ] {
            properties.insert(
                wprs_php::Key::from_bytes(name.as_bytes().to_vec()),
                Value::String(value.as_bytes().to_vec()),
            );
        }
        Value::Object {
            class: "WP_Post".to_owned(),
            properties,
        }
    }

    /// Configura la opción Matrix con `config` (JSON, como la guarda el admin).
    fn store_config(cx: &mut TestCtx, config: &MatrixConfig) {
        let json = serde_json::to_string(config).expect("la configuración debe serializarse");
        cx.set_option(MATRIX_OPTION_KEY, &json);
    }

    // =========================================================================
    // Escenario 1 — draft → publish envía UNA notificación
    // =========================================================================

    #[test]
    fn transition_to_publish_sends_one_notification_to_matrix() {
        let mut cx = TestCtx::new();
        store_config(&mut cx, &notification_config());
        let captured = mock_http(&mut cx, vec![response_value(200, r#"{"event_id":"$evt"}"#)]);
        register_matrix_publish_notification(&mut cx);

        wprs_sdk::hooks::do_action_dynamic(
            &mut cx,
            "transition_post_status",
            &[
                Value::String(b"publish".to_vec()),
                Value::String(b"draft".to_vec()),
                wp_post(
                    "Nuevo tutorial",
                    "Resumen del tutorial",
                    "https://atareao.es/tutorial/nuevo/",
                    "nuevo-tutorial",
                ),
            ],
        );

        let requests = captured.lock().expect("mutex no envenenado").clone();
        assert_eq!(requests.len(), 1, "exactamente una notificación");
        let request = &requests[0];
        assert_eq!(request.method, "POST");
        assert_eq!(
            request.url,
            "https://matrix.example.com/_matrix/client/v3/rooms/!room:example.com/send/m.room.message"
        );
        assert!(
            request
                .headers
                .iter()
                .any(|(name, value)| name.eq_ignore_ascii_case("authorization")
                    && value == "Bearer s3cr3t"),
            "falta el Bearer: {:?}",
            request.headers
        );
    }

    /// El guardado REST rechaza el publish si hay callbacks de
    /// `transition_post_status` antes de la prioridad 20 (los core).
    #[test]
    fn the_publish_hook_runs_after_the_core_callbacks() {
        let mut cx = TestCtx::new();
        register_matrix_publish_notification(&mut cx);

        let priority = wprs_sdk::core_hooks::HookContext::hooks(&mut cx)
            .lowest_priority("transition_post_status");
        assert!(
            priority.is_some_and(|priority| priority >= TRANSITION_PRIORITY),
            "prioridad {priority:?} bloquea el publish por REST"
        );
    }

    /// El cuerpo que se serializa no es observable desde `pre_http_request`;
    /// el contrato se ancla sobre el mismo constructor que usa el envío.
    #[test]
    fn notification_payload_carries_title_url_and_excerpt() {
        let mut cx = TestCtx::new();
        let post = wp_post(
            "Nuevo tutorial",
            "Resumen del tutorial",
            "https://atareao.es/tutorial/nuevo/",
            "nuevo-tutorial",
        );
        let notice = notification_from_post(&mut cx, &post);
        let payload = build_notification_payload(&notification_config().message_template, &notice);
        let json = serde_json::to_value(&payload).expect("el payload debe serializarse");

        assert_eq!(json["msgtype"], "m.text");
        assert_eq!(json["format"], "org.matrix.custom.html");
        let body = json["body"].as_str().unwrap_or_default();
        for expected in [
            "Nuevo tutorial",
            "https://atareao.es/tutorial/nuevo/",
            "Resumen del tutorial",
        ] {
            assert!(body.contains(expected), "falta {expected:?} en {body}");
        }
    }

    #[test]
    fn notification_from_post_reads_title_url_and_excerpt() {
        let mut cx = TestCtx::new();
        let notice = notification_from_post(
            &mut cx,
            &wp_post(
                "Nuevo tutorial",
                "Resumen",
                "https://atareao.es/tutorial/nuevo/",
                "nuevo-tutorial",
            ),
        );

        assert_eq!(
            notice,
            PostNotification {
                title: "Nuevo tutorial".to_string(),
                url: "https://atareao.es/tutorial/nuevo/".to_string(),
                excerpt: "Resumen".to_string(),
            }
        );
    }

    #[test]
    fn notification_url_falls_back_to_home_and_slug_without_guid() {
        let mut cx = TestCtx::new();
        let notice = notification_from_post(&mut cx, &wp_post("Solo título", "", "", "mi-post"));

        assert_eq!(notice.url, "http://example.com/mi-post/");
    }

    #[test]
    fn notification_url_is_empty_without_guid_home_or_slug() {
        let mut cx = TestCtx::new();
        let notice = notification_from_post(&mut cx, &Value::Null);

        assert_eq!(notice, PostNotification::default());
    }

    #[test]
    fn render_notification_falls_back_to_a_default_with_title_url_and_excerpt() {
        let notice = PostNotification {
            title: "Título".to_string(),
            url: "https://atareao.es/x/".to_string(),
            excerpt: "Resumen".to_string(),
        };
        let rendered = render_notification("  ", &notice);

        for expected in ["Título", "https://atareao.es/x/", "Resumen"] {
            assert!(
                rendered.contains(expected),
                "falta {expected:?}: {rendered}"
            );
        }
    }

    #[test]
    fn render_notification_substitutes_known_placeholders_and_keeps_unknown() {
        let notice = PostNotification {
            title: "Título".to_string(),
            url: "https://atareao.es/x/".to_string(),
            excerpt: "Resumen".to_string(),
        };

        assert_eq!(
            render_notification("{title}|{url}|{excerpt}|{name}", &notice),
            "Título|https://atareao.es/x/|Resumen|{name}"
        );
    }

    // =========================================================================
    // Escenario 2 — publish → publish NO notifica
    // =========================================================================

    #[test]
    fn publish_to_publish_sends_no_notification() {
        let mut cx = TestCtx::new();
        store_config(&mut cx, &notification_config());
        let captured = mock_http(&mut cx, Vec::new());
        register_matrix_publish_notification(&mut cx);

        wprs_sdk::hooks::do_action_dynamic(
            &mut cx,
            "transition_post_status",
            &[
                Value::String(b"publish".to_vec()),
                Value::String(b"publish".to_vec()),
                wp_post("Tutorial", "Resumen", "https://atareao.es/x/", "x"),
            ],
        );

        assert!(
            captured.lock().expect("mutex").is_empty(),
            "una actualización de un post publicado no notifica"
        );
    }

    #[test]
    fn transitions_that_do_not_publish_send_no_notification() {
        for (new, old) in [
            ("draft", "draft"),
            ("future", "draft"),
            ("trash", "publish"),
            ("private", "draft"),
        ] {
            let mut cx = TestCtx::new();
            store_config(&mut cx, &notification_config());
            let captured = mock_http(&mut cx, Vec::new());
            register_matrix_publish_notification(&mut cx);

            wprs_sdk::hooks::do_action_dynamic(
                &mut cx,
                "transition_post_status",
                &[
                    Value::String(new.as_bytes().to_vec()),
                    Value::String(old.as_bytes().to_vec()),
                    wp_post("Tutorial", "Resumen", "https://atareao.es/x/", "x"),
                ],
            );

            assert!(
                captured.lock().expect("mutex").is_empty(),
                "{old}->{new} no debe notificar"
            );
        }
    }

    #[test]
    fn a_post_without_title_is_not_notified() {
        let mut cx = TestCtx::new();
        store_config(&mut cx, &notification_config());
        let captured = mock_http(&mut cx, Vec::new());
        register_matrix_publish_notification(&mut cx);

        wprs_sdk::hooks::do_action_dynamic(
            &mut cx,
            "transition_post_status",
            &[
                Value::String(b"publish".to_vec()),
                Value::String(b"draft".to_vec()),
                wp_post("  ", "", "https://atareao.es/x/", "x"),
            ],
        );

        assert!(captured.lock().expect("mutex").is_empty());
    }

    // =========================================================================
    // Configuración ausente o inválida — sin panic ni petición
    // =========================================================================

    #[test]
    fn missing_configuration_sends_no_notification() {
        let mut cx = TestCtx::new();
        let captured = mock_http(&mut cx, Vec::new());
        register_matrix_publish_notification(&mut cx);

        wprs_sdk::hooks::do_action_dynamic(
            &mut cx,
            "transition_post_status",
            &[
                Value::String(b"publish".to_vec()),
                Value::String(b"draft".to_vec()),
                wp_post("Tutorial", "Resumen", "https://atareao.es/x/", "x"),
            ],
        );

        assert!(captured.lock().expect("mutex").is_empty());
    }

    #[test]
    fn corrupt_configuration_sends_no_notification_and_does_not_panic() {
        let mut cx = TestCtx::new();
        cx.set_option(MATRIX_OPTION_KEY, "{not json");
        let captured = mock_http(&mut cx, Vec::new());
        register_matrix_publish_notification(&mut cx);

        wprs_sdk::hooks::do_action_dynamic(
            &mut cx,
            "transition_post_status",
            &[
                Value::String(b"publish".to_vec()),
                Value::String(b"draft".to_vec()),
                wp_post("Tutorial", "Resumen", "https://atareao.es/x/", "x"),
            ],
        );

        assert!(captured.lock().expect("mutex").is_empty());
    }

    #[test]
    fn send_notification_requires_a_configured_homeserver() {
        let mut cx = TestCtx::new();
        let notice = PostNotification {
            title: "Tutorial".to_string(),
            url: "https://atareao.es/x/".to_string(),
            excerpt: String::new(),
        };

        assert_eq!(
            send_notification(&mut cx, &MatrixConfig::default(), &notice),
            Err(MatrixError::NotConfigured)
        );
    }
}
