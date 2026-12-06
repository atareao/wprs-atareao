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
use wprs_php::Value as PhpValue;

/// Clave de la opción única de configuración Matrix en `wp_options`.
pub const MATRIX_OPTION_KEY: &str = "atareao_matrix_settings";

/// Plantilla usada cuando la configuración no define una.
pub const DEFAULT_TEMPLATE: &str = "{name} <{email}>\nAsunto: {subject}\n\n{message}";

/// Configuración Matrix persistida como JSON en `wp_options`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MatrixConfig {
    /// Base del homeserver, p. ej. `https://matrix.example.com`.
    pub homeserver: String,
    /// Sala destino, p. ej. `!room:example.com`.
    pub room_id: String,
    /// Token del bot; viaja solo en la cabecera `Authorization`.
    pub access_token: String,
    /// Plantilla del mensaje con `{name}`, `{email}`, `{subject}` y `{message}`.
    pub template: String,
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
    // Una sola pasada: los placeholders insertados no se vuelven a expandir,
    // así un `{message}` dentro de un nombre se entrega literal.
    let substitutions = [
        ("{name}", message.name.as_str()),
        ("{email}", message.email.as_str()),
        ("{subject}", message.subject.as_str()),
        ("{message}", message.body.as_str()),
    ];
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let candidate = &rest[start..];
        match substitutions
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

/// Construye el payload Matrix a partir del texto renderizado.
///
/// `body` es el texto plano y `formatted_body` el mismo texto escapado con los
/// saltos de línea convertidos en `<br />`.
pub fn build_payload(template: &str, message: &ContactMessage) -> MatrixPayload {
    let body = render_template(template, message);
    let formatted_body = escape_html(&body).replace('\n', "<br />");
    MatrixPayload {
        msgtype: "m.text",
        body,
        format: "org.matrix.custom.html",
        formatted_body,
    }
}

/// Envía el mensaje. Un único `wp_remote_post` con `Authorization: Bearer`.
///
/// Solo `200..=299` cuenta como éxito. El token, el payload y la respuesta
/// cruda del homeserver nunca se registran ni se incluyen en el error.
pub fn send_contact_message<C: AtareaoContext>(
    cx: &mut C,
    config: &MatrixConfig,
    message: &ContactMessage,
) -> Result<(), MatrixError> {
    if !config.is_configured() {
        return Err(MatrixError::NotConfigured);
    }
    let endpoint = config.send_endpoint(&config.room_id)?;
    let payload = build_payload(&config.template, message);
    let body = serde_json::to_vec(&payload).map_err(|_| MatrixError::Response)?;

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
        tracing::debug!(status, room_id = %config.room_id, "contact message delivered to matrix");
        Ok(())
    } else {
        tracing::warn!(
            status,
            room_id = %config.room_id,
            "matrix rejected the contact message"
        );
        Err(MatrixError::Http { status })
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
}
