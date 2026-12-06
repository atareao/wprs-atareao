//! Bloque `atareao/contact-form`: render SSR, validación y entrega a Matrix.
//!
//! El formulario es HTML puro (sin JS de frontend). El POST va al destino
//! canónico de WordPress, `/wp-admin/admin-post.php`, que despacha el hook
//! `admin_post[_nopriv]_atareao_contact_form`; el handler público valida nonce
//! y campos, entrega a Matrix y termina la petición con
//! [`HostResponse`](wprs_sdk::HostResponse).

use crate::AtareaoContext;
use crate::html::escape_html;
use crate::integrations::matrix::{self, ContactMessage, MatrixError};
use serde_json::Value as Json;
use wprs_php::Value;
use wprs_sdk::{HostRequest, HostResponse};

/// Nombre del bloque dinámico.
pub const BLOCK_NAME: &str = "atareao/contact-form";
/// Acción del formulario (campo oculto y sufijo del hook `admin_post_*`).
pub const FORM_ACTION: &str = "atareao_contact_form";
/// Campo oculto con el nonce CSRF.
pub const NONCE_FIELD: &str = "atareao_contact_nonce";
/// Acción del nonce CSRF.
pub const NONCE_ACTION: &str = "atareao_contact_form";
/// Mensaje de éxito que devuelve el handler (200).
pub const SUCCESS_MESSAGE: &str = "Mensaje enviado";
/// Id del contenedor `role="alert"` con el error de validación.
pub const ERROR_ID: &str = "atareao-contact-error";

/// Campo oculto que transporta `requireSubject` al handler público.
const REQUIRE_SUBJECT_FIELD: &str = "atareao_contact_require_subject";

/// Prefijo de los campos ocultos que transportan las etiquetas al 400.
const LABEL_FIELD_PREFIX: &str = "atareao_contact_label_";

/// Tope de longitud aceptado para una etiqueta transportada por el formulario.
const LABEL_MAX: usize = 200;

/// Topes de longitud de cada campo, alineados con la validación.
const NAME_MAX: usize = 200;
const EMAIL_MAX: usize = 254;
const SUBJECT_MAX: usize = 200;
const MESSAGE_MAX: usize = 5000;

/// Atributos del bloque `atareao/contact-form`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactFormAttributes {
    pub name_label: String,
    pub email_label: String,
    pub subject_label: String,
    pub message_label: String,
    pub submit_label: String,
    pub require_subject: bool,
}

impl Default for ContactFormAttributes {
    /// Los defaults declarados en `block.json`; el editor y el SSR coinciden.
    fn default() -> Self {
        Self {
            name_label: "Nombre".to_string(),
            email_label: "Correo electrónico".to_string(),
            subject_label: "Asunto".to_string(),
            message_label: "Mensaje".to_string(),
            submit_label: "Enviar".to_string(),
            require_subject: true,
        }
    }
}

/// Valores recibidos del formulario.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContactFormInput {
    pub name: String,
    pub email: String,
    pub subject: String,
    pub message: String,
}

/// Estado del render: valores (preservados solo si hay error) y error.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContactFormState {
    pub values: ContactFormInput,
    pub error: Option<ContactFormError>,
}

/// Errores de validación del formulario.
///
/// `NotConfigured` y `DeliveryFailed` forman parte del contrato público del
/// bloque, pero el handler no los emite: responde 503/502/500 con páginas
/// genéricas derivadas de [`MatrixError`](crate::integrations::matrix::MatrixError).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContactFormError {
    #[error("missing required field: {0}")]
    MissingField(&'static str),
    #[error("invalid email address")]
    InvalidEmail,
    #[error("field too long: {0}")]
    TooLong(&'static str),
    #[error("invalid or missing nonce")]
    InvalidNonce,
    /// Contrato del bloque; el handler lo cubre con su respuesta 503 genérica.
    #[error("matrix is not configured")]
    NotConfigured,
    /// Contrato del bloque; el handler lo cubre con la respuesta 502/500 genérica.
    #[error("message delivery failed")]
    DeliveryFailed,
}

impl ContactFormError {
    /// Mensaje para el visitante: nunca incluye detalles internos.
    fn user_message(&self) -> String {
        match self {
            Self::MissingField(field) => format!("Campo obligatorio: {field}"),
            Self::InvalidEmail => "Correo electrónico no válido".to_string(),
            Self::TooLong(field) => format!("Texto demasiado largo: {field}"),
            Self::InvalidNonce => "Security check failed".to_string(),
            Self::NotConfigured => "Formulario no disponible".to_string(),
            Self::DeliveryFailed => "No se pudo enviar".to_string(),
        }
    }
}

/// Parsea `args[1]['attrs']` con tolerancia a basura (defaults de `block.json`).
pub fn parse_attributes(raw: &Json) -> ContactFormAttributes {
    let defaults = ContactFormAttributes::default();
    let string = |key: &str, fallback: &str| {
        raw.get(key)
            .and_then(Json::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| fallback.to_string())
    };
    ContactFormAttributes {
        name_label: string("nameLabel", &defaults.name_label),
        email_label: string("emailLabel", &defaults.email_label),
        subject_label: string("subjectLabel", &defaults.subject_label),
        message_label: string("messageLabel", &defaults.message_label),
        submit_label: string("submitLabel", &defaults.submit_label),
        require_subject: raw
            .get("requireSubject")
            .and_then(Json::as_bool)
            .unwrap_or(defaults.require_subject),
    }
}

/// Validación mínima del email: `local@dominio.tld`, sin espacios.
fn is_valid_email(email: &str) -> bool {
    let mut parts = email.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !local.is_empty()
        && !local.contains(char::is_whitespace)
        && !domain.contains(char::is_whitespace)
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// Trim + validación: campos obligatorios, email y topes de longitud.
///
/// `name`, `email` y `message` son siempre obligatorios; `subject` solo cuando
/// `require_subject` es `true`. Los topes son 200/254/200/5000 caracteres.
pub fn validate_submission(
    input: &ContactFormInput,
    require_subject: bool,
) -> Result<(), ContactFormError> {
    let required = [
        ("name", input.name.trim()),
        ("email", input.email.trim()),
        ("message", input.message.trim()),
    ];
    for (field, value) in required {
        if value.is_empty() {
            return Err(ContactFormError::MissingField(field));
        }
    }
    if require_subject && input.subject.trim().is_empty() {
        return Err(ContactFormError::MissingField("subject"));
    }

    let limits = [
        ("name", input.name.trim().chars().count(), NAME_MAX),
        ("email", input.email.trim().chars().count(), EMAIL_MAX),
        ("subject", input.subject.trim().chars().count(), SUBJECT_MAX),
        ("message", input.message.trim().chars().count(), MESSAGE_MAX),
    ];
    for (field, length, max) in limits {
        if length > max {
            return Err(ContactFormError::TooLong(field));
        }
    }

    if !is_valid_email(input.email.trim()) {
        return Err(ContactFormError::InvalidEmail);
    }
    Ok(())
}

/// URL de `admin-post.php` escapada para el atributo `action`.
fn form_action_url<C: AtareaoContext>(cx: &mut C) -> String {
    let url = cx.host_admin_url("admin-post.php");
    wprs_sdk::formatting::esc_url(cx, &url).unwrap_or_else(|_| escape_html(&url))
}

/// Renderiza un campo de texto con label, hint y `aria-describedby` coherentes.
fn render_text_field(
    label: &str,
    field: &str,
    input_type: &str,
    autocomplete: &str,
    value: &str,
    required: bool,
    has_error: bool,
) -> String {
    let required_attr = if required {
        r#" required aria-required="true""#
    } else {
        ""
    };
    let described_by = if has_error {
        format!("atareao-contact-{field}-hint {ERROR_ID}")
    } else {
        format!("atareao-contact-{field}-hint")
    };
    format!(
        r#"<p class="atareao-contact-field"><label for="atareao-contact-{field}">{label}</label><input type="{input_type}" id="atareao-contact-{field}" name="{field}" value="{value}" autocomplete="{autocomplete}"{required_attr} aria-describedby="{described_by}" /><span id="atareao-contact-{field}-hint" class="atareao-contact-hint">{hint}</span></p>"#,
        label = escape_html(label),
        value = escape_html(value),
        hint = escape_html(field_hint(field)),
    )
}

/// Valor a pintar: los valores se conservan solo cuando el render muestra un
/// error; sin error los campos van vacíos.
fn preserved(has_error: bool, value: &str) -> &str {
    if has_error { value } else { "" }
}

/// Texto de ayuda de un campo (forma parte de `aria-describedby`).
fn field_hint(field: &str) -> &'static str {
    match field {
        "name" => "Cómo quieres que te llamemos",
        "email" => "No se publicará",
        "subject" => "Motivo del mensaje",
        _ => "Escribe tu mensaje",
    }
}

/// HTML SSR del formulario.
///
/// Con `state.error` pinta `role="alert"` y conserva los valores escritos; sin
/// error, todos los campos van vacíos. Todo lo interpolado pasa por
/// [`escape_html`] y la URL por `esc_url`.
pub fn render_contact_form_html<C: AtareaoContext>(
    cx: &mut C,
    attrs: &ContactFormAttributes,
    state: &ContactFormState,
) -> String {
    let action = form_action_url(cx);
    let nonce = cx.security_create_nonce(NONCE_ACTION);
    let has_error = state.error.is_some();
    let required_subject = if attrs.require_subject {
        r#" required aria-required="true""#
    } else {
        ""
    };
    let subject_described_by = if has_error {
        format!("atareao-contact-subject-hint {ERROR_ID}")
    } else {
        "atareao-contact-subject-hint".to_string()
    };

    let mut html = String::with_capacity(4096);
    html.push_str(r#"<div class="wp-block-atareao-contact-form">"#);
    html.push_str(r#"<form method="post" action=""#);
    html.push_str(&action);
    html.push_str(r#"" class="atareao-contact-form">"#);
    html.push_str(&format!(
        r#"<input type="hidden" name="action" value="{FORM_ACTION}" />"#
    ));
    html.push_str(&format!(
        r#"<input type="hidden" name="{NONCE_FIELD}" value="{}" />"#,
        escape_html(&nonce)
    ));
    html.push_str(&format!(
        r#"<input type="hidden" name="{REQUIRE_SUBJECT_FIELD}" value="{}" />"#,
        if attrs.require_subject { "1" } else { "0" }
    ));
    // Las etiquetas viajan de vuelta al handler para que el 400 re-renderice el
    // mismo formulario que pintó el bloque.
    for (field, label) in [
        ("name", &attrs.name_label),
        ("email", &attrs.email_label),
        ("subject", &attrs.subject_label),
        ("message", &attrs.message_label),
        ("submit", &attrs.submit_label),
    ] {
        html.push_str(&format!(
            r#"<input type="hidden" name="{LABEL_FIELD_PREFIX}{field}" value="{}" />"#,
            escape_html(label)
        ));
    }

    if let Some(error) = &state.error {
        html.push_str(&format!(
            r#"<div id="{ERROR_ID}" class="atareao-contact-error" role="alert">{}</div>"#,
            escape_html(&error.user_message())
        ));
    }

    html.push_str(&render_text_field(
        &attrs.name_label,
        "name",
        "text",
        "name",
        preserved(has_error, &state.values.name),
        true,
        has_error,
    ));
    html.push_str(&render_text_field(
        &attrs.email_label,
        "email",
        "email",
        "email",
        preserved(has_error, &state.values.email),
        true,
        has_error,
    ));
    html.push_str(&format!(
        r#"<p class="atareao-contact-field"><label for="atareao-contact-subject">{label}</label><input type="text" id="atareao-contact-subject" name="subject" value="{value}"{required_subject} aria-describedby="{subject_described_by}" /><span id="atareao-contact-subject-hint" class="atareao-contact-hint">{hint}</span></p>"#,
        label = escape_html(&attrs.subject_label),
        value = escape_html(preserved(has_error, &state.values.subject)),
        hint = escape_html(field_hint("subject")),
    ));
    html.push_str(&format!(
        r#"<p class="atareao-contact-field"><label for="atareao-contact-message">{label}</label><textarea id="atareao-contact-message" name="message" rows="8" required aria-required="true" aria-describedby="{described_by}">{value}</textarea><span id="atareao-contact-message-hint" class="atareao-contact-hint">{hint}</span></p>"#,
        label = escape_html(&attrs.message_label),
        described_by = if has_error {
            format!("atareao-contact-message-hint {ERROR_ID}")
        } else {
            "atareao-contact-message-hint".to_string()
        },
        value = escape_html(preserved(has_error, &state.values.message)),
        hint = escape_html(field_hint("message")),
    ));
    html.push_str(&format!(
        r#"<p class="atareao-contact-actions"><button type="submit" class="atareao-contact-submit">{}</button></p>"#,
        escape_html(&attrs.submit_label)
    ));
    html.push_str("</form></div>");
    html
}

/// Etiqueta transportada por el formulario para el re-render del 400.
///
/// Vacía, ausente o más larga que [`LABEL_MAX`] → etiqueta por defecto.
fn request_label(request: &HostRequest, field: &str, fallback: &str) -> String {
    request
        .post_param(&format!("{LABEL_FIELD_PREFIX}{field}"))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty() && value.chars().count() <= LABEL_MAX)
        .unwrap_or_else(|| fallback.to_string())
}

/// Página HTML mínima para respuestas que no re-renderizan el formulario.
fn minimal_page(inner: &str) -> String {
    format!("<!DOCTYPE html><html><body>{inner}</body></html>")
}

/// Respuesta HTML con el status indicado (la primera respuesta gana).
fn respond(cx: &mut impl wprs_sdk::PluginHost, status: u16, body: String) {
    cx.host_set_response(HostResponse::Html { status, body });
}

/// HTML de éxito con enlace de vuelta al sitio.
fn success_page<C: AtareaoContext>(cx: &mut C) -> String {
    let home = cx.host_site_url();
    let home = wprs_sdk::formatting::esc_url(cx, &home).unwrap_or_else(|_| escape_html(&home));
    minimal_page(&format!(
        r#"<p class="atareao-contact-success">{SUCCESS_MESSAGE}</p><p><a href="{home}">Volver</a></p>"#
    ))
}

/// Handler público de `admin_post[_nopriv]_atareao_contact_form`.
///
/// Orden: método → nonce → validación → configuración → entrega. Traduce cada
/// fallo a un status fijo y un mensaje genérico; el detalle interno nunca sale.
pub fn handle_contact_submission<C: AtareaoContext + 'static>(cx: &mut C) {
    let request = cx.host_request();

    if !request.is_post() {
        respond(cx, 405, minimal_page("<p>Método no permitido</p>"));
        return;
    }

    let nonce = request.post_param(NONCE_FIELD).unwrap_or_default();
    if !cx.security_verify_nonce(&nonce, NONCE_ACTION) {
        tracing::warn!("contact form rejected: invalid or missing nonce");
        respond(cx, 403, minimal_page("<p>Security check failed</p>"));
        return;
    }

    let require_subject = request.post_param(REQUIRE_SUBJECT_FIELD).as_deref() != Some("0");
    // El re-render del 400 conserva los atributos reales de la petición para que
    // el formulario siga exigiendo (o no) el asunto y mantenga sus etiquetas.
    let defaults = ContactFormAttributes::default();
    let attrs = ContactFormAttributes {
        name_label: request_label(&request, "name", &defaults.name_label),
        email_label: request_label(&request, "email", &defaults.email_label),
        subject_label: request_label(&request, "subject", &defaults.subject_label),
        message_label: request_label(&request, "message", &defaults.message_label),
        submit_label: request_label(&request, "submit", &defaults.submit_label),
        require_subject,
    };
    let input = ContactFormInput {
        name: request.post_param("name").unwrap_or_default(),
        email: request.post_param("email").unwrap_or_default(),
        subject: request.post_param("subject").unwrap_or_default(),
        message: request.post_param("message").unwrap_or_default(),
    };

    if let Err(error) = validate_submission(&input, require_subject) {
        let state = ContactFormState {
            values: input,
            error: Some(error),
        };
        let html = render_contact_form_html(cx, &attrs, &state);
        respond(cx, 400, html);
        return;
    }

    let config = matrix::load_config(cx);
    if !config.is_configured() {
        tracing::warn!(
            room_id = %config.room_id,
            "contact form unavailable: matrix is not configured"
        );
        respond(cx, 503, minimal_page("<p>Formulario no disponible</p>"));
        return;
    }

    let message = ContactMessage {
        name: input.name.trim().to_string(),
        email: input.email.trim().to_string(),
        subject: input.subject.trim().to_string(),
        body: input.message.trim().to_string(),
    };

    match matrix::send_contact_message(cx, &config, &message) {
        Ok(()) => {
            let html = success_page(cx);
            respond(cx, 200, html);
        }
        Err(error) => {
            let status = match error {
                MatrixError::Http { .. } | MatrixError::InvalidEndpoint => 502,
                MatrixError::Transport | MatrixError::Response | MatrixError::NotConfigured => 500,
            };
            respond(cx, status, minimal_page("<p>No se pudo enviar</p>"));
        }
    }
}

/// Registra el handler público para anónimos y autenticados.
pub fn register_contact_form_handler<C: AtareaoContext + 'static>(cx: &mut C) {
    for hook in [
        "admin_post_nopriv_atareao_contact_form",
        "admin_post_atareao_contact_form",
    ] {
        wprs_sdk::hooks::add_action_dynamic(cx, hook, 10, 0, |cx, _args| {
            handle_contact_submission(cx);
        });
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
    for name in [
        "nameLabel",
        "emailLabel",
        "subjectLabel",
        "messageLabel",
        "submitLabel",
    ] {
        if let Some(Value::String(bytes)) = attrs.get_bytes(name.as_bytes()) {
            map.insert(
                name.to_owned(),
                Json::String(String::from_utf8_lossy(bytes).into_owned()),
            );
        }
    }
    if let Some(Value::Bool(flag)) = attrs.get_bytes(b"requireSubject") {
        map.insert("requireSubject".to_owned(), Json::Bool(*flag));
    }
    Json::Object(map)
}

/// Registra el render dinámico del bloque:
/// `add_filter("render_block_atareao/contact-form", …)`.
pub fn register_contact_form_render_callback<C: AtareaoContext + 'static>(cx: &mut C) {
    wprs_sdk::hooks::add_filter_dynamic(
        cx,
        "render_block_atareao/contact-form",
        10,
        3,
        |cx, args| {
            let attrs = parse_attributes(&block_attrs_json(args));
            let state = ContactFormState::default();
            Value::String(render_contact_form_html(cx, &attrs, &state).into_bytes())
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TestCtx, http_response_value as response_value, mock_http};
    use std::sync::Arc;
    use wprs_php::{Key, PhpArray, Value};
    use wprs_sdk::hooks::has_action;
    use wprs_sdk::{HostRequest, HostResponse, PluginRegistry};

    // =========================================================================
    // Helpers
    // =========================================================================

    fn request_with(pairs: &[(&str, &str)]) -> HostRequest {
        let mut post = PhpArray::new();
        for (key, value) in pairs {
            post.insert(
                Key::from_bytes(key.as_bytes().to_vec()),
                Value::String(value.as_bytes().to_vec()),
            );
        }
        HostRequest {
            method: "POST".to_string(),
            query: PhpArray::new(),
            post,
        }
    }

    fn valid_submission() -> HostRequest {
        request_with(&[
            ("action", FORM_ACTION),
            (NONCE_FIELD, "nonce:atareao_contact_form"),
            ("name", "Ana"),
            ("email", "ana@example.com"),
            ("subject", "Hola"),
            ("message", "Probando"),
        ])
    }

    fn configure_matrix(cx: &mut TestCtx) {
        cx.set_option(
            "atareao_matrix_settings",
            r#"{"homeserver":"https://matrix.example.com/","room_id":"!room:example.com","access_token":"s3cr3t","template":""}"#,
        );
    }

    fn html_response(cx: &TestCtx) -> (u16, String) {
        match cx.response() {
            Some(HostResponse::Html { status, body }) => (*status, body.clone()),
            other => panic!("se esperaba una respuesta HTML, hay {other:?}"),
        }
    }

    fn input() -> ContactFormInput {
        ContactFormInput {
            name: "Ana".to_string(),
            email: "ana@example.com".to_string(),
            subject: "Hola".to_string(),
            message: "Probando".to_string(),
        }
    }

    // =========================================================================
    // Escenario 2 — Validación de campos y email
    // =========================================================================

    #[test]
    fn validate_submission_accepts_a_complete_message() {
        assert_eq!(validate_submission(&input(), true), Ok(()));
    }

    #[test]
    fn validate_submission_rejects_empty_or_whitespace_fields() {
        for field in ["name", "email", "message"] {
            let mut broken = input();
            match field {
                "name" => broken.name = "   ".to_string(),
                "email" => broken.email = String::new(),
                _ => broken.message = "\t\n".to_string(),
            }
            assert_eq!(
                validate_submission(&broken, true),
                Err(ContactFormError::MissingField(field)),
                "campo vacío {field:?}"
            );
        }
    }

    #[test]
    fn validate_submission_subject_depends_on_require_subject() {
        let empty_subject = ContactFormInput {
            subject: String::new(),
            ..input()
        };
        assert_eq!(
            validate_submission(&empty_subject, true),
            Err(ContactFormError::MissingField("subject"))
        );
        assert_eq!(validate_submission(&empty_subject, false), Ok(()));
    }

    #[test]
    fn validate_submission_rejects_invalid_emails() {
        for address in ["no-es-un-email", "a@", "@b.com", "a b@c.com", "a@b"] {
            let broken = ContactFormInput {
                email: address.to_string(),
                ..input()
            };
            assert_eq!(
                validate_submission(&broken, true),
                Err(ContactFormError::InvalidEmail),
                "email inválido {address:?}"
            );
        }
    }

    #[test]
    fn validate_submission_enforces_length_limits() {
        let too_long = [
            ("name", "n".repeat(201)),
            ("email", format!("{}@example.com", "e".repeat(243))),
            ("subject", "s".repeat(201)),
            ("message", "m".repeat(5001)),
        ];
        for (field, value) in too_long {
            let mut broken = input();
            match field {
                "name" => broken.name = value,
                "email" => broken.email = value,
                "subject" => broken.subject = value,
                _ => broken.message = value,
            }
            assert_eq!(
                validate_submission(&broken, true),
                Err(ContactFormError::TooLong(field)),
                "campo demasiado largo {field:?}"
            );
        }

        let at_limit = ContactFormInput {
            name: "n".repeat(200),
            email: format!("{}@example.com", "e".repeat(242)),
            subject: "s".repeat(200),
            message: "m".repeat(5000),
        };
        assert_eq!(at_limit.email.len(), 254);
        assert_eq!(validate_submission(&at_limit, true), Ok(()));
    }

    // =========================================================================
    // Atributos del bloque
    // =========================================================================

    #[test]
    fn parse_attributes_defaults_match_block_json() {
        let attrs = parse_attributes(&serde_json::json!({}));
        assert_eq!(attrs, ContactFormAttributes::default());
        assert_eq!(attrs.name_label, "Nombre");
        assert_eq!(attrs.email_label, "Correo electrónico");
        assert_eq!(attrs.subject_label, "Asunto");
        assert_eq!(attrs.message_label, "Mensaje");
        assert_eq!(attrs.submit_label, "Enviar");
        assert!(attrs.require_subject);
    }

    #[test]
    fn parse_attributes_reads_strings_and_toggles_subject() {
        let attrs = parse_attributes(&serde_json::json!({
            "nameLabel": "Tu nombre",
            "emailLabel": "Tu correo",
            "subjectLabel": "Tema",
            "messageLabel": "Cuéntame",
            "submitLabel": "Mandalo",
            "requireSubject": false,
        }));
        assert_eq!(attrs.name_label, "Tu nombre");
        assert_eq!(attrs.email_label, "Tu correo");
        assert_eq!(attrs.subject_label, "Tema");
        assert_eq!(attrs.message_label, "Cuéntame");
        assert_eq!(attrs.submit_label, "Mandalo");
        assert!(!attrs.require_subject);
    }

    #[test]
    fn parse_attributes_tolerates_garbage() {
        let attrs = parse_attributes(&serde_json::json!({
            "nameLabel": 7,
            "emailLabel": null,
            "requireSubject": "yes",
        }));
        assert_eq!(attrs, ContactFormAttributes::default());

        assert_eq!(
            parse_attributes(&serde_json::Value::Null),
            ContactFormAttributes::default()
        );
    }

    // =========================================================================
    // Escenario 6 — Render accesible y escapado
    // =========================================================================

    #[test]
    fn render_emits_a_post_form_with_action_and_nonce() {
        let mut cx = TestCtx::new();
        let html = render_contact_form_html(
            &mut cx,
            &ContactFormAttributes::default(),
            &ContactFormState::default(),
        );

        assert!(
            html.contains(
                r#"<form method="post" action="http://example.com/wp-admin/admin-post.php""#
            ),
            "el form debe apuntar a admin-post.php: {html}"
        );
        assert!(
            html.contains(r#"<input type="hidden" name="action" value="atareao_contact_form""#),
            "falta el action oculto: {html}"
        );
        assert!(
            html.contains(
                r#"<input type="hidden" name="atareao_contact_nonce" value="nonce:atareao_contact_form""#
            ),
            "falta el nonce: {html}"
        );
    }

    #[test]
    fn render_wires_labels_required_and_autocomplete() {
        let mut cx = TestCtx::new();
        let html = render_contact_form_html(
            &mut cx,
            &ContactFormAttributes::default(),
            &ContactFormState::default(),
        );

        for field in ["name", "email", "subject", "message"] {
            assert!(
                html.contains(&format!(r#"<label for="atareao-contact-{field}">"#)),
                "falta label for {field}: {html}"
            );
            assert!(
                html.contains(&format!(r#"id="atareao-contact-{field}""#)),
                "falta id {field}: {html}"
            );
            assert!(
                html.contains(&format!(r#"name="{field}""#)),
                "falta name {field}: {html}"
            );
        }

        assert!(html.contains(r#"type="email""#));
        assert!(html.contains(r#"autocomplete="email""#));
        assert!(html.contains(r#"autocomplete="name""#));

        let required_count = html.matches(r#"required aria-required="true""#).count();
        assert_eq!(required_count, 4, "cuatro campos obligatorios: {html}");
    }

    #[test]
    fn render_subject_is_optional_when_require_subject_is_false() {
        let mut cx = TestCtx::new();
        let attrs = ContactFormAttributes {
            require_subject: false,
            ..ContactFormAttributes::default()
        };
        let html = render_contact_form_html(&mut cx, &attrs, &ContactFormState::default());

        assert!(html.contains(r#"<label for="atareao-contact-subject">"#));
        let required_count = html.matches(r#"required aria-required="true""#).count();
        assert_eq!(required_count, 3, "subject deja de ser obligatorio: {html}");
        assert_eq!(
            html.matches("aria-describedby=").count(),
            4,
            "todos los campos describen su ayuda: {html}"
        );
    }

    #[test]
    fn render_error_is_an_alert_linked_by_aria_describedby() {
        let mut cx = TestCtx::new();
        let state = ContactFormState {
            values: ContactFormInput {
                name: String::new(),
                email: "ana@example.com".to_string(),
                subject: "Hola".to_string(),
                message: "Probando".to_string(),
            },
            error: Some(ContactFormError::MissingField("name")),
        };
        let html = render_contact_form_html(&mut cx, &ContactFormAttributes::default(), &state);

        assert!(
            html.contains(r#"role="alert""#),
            "el error debe ser role=alert: {html}"
        );
        assert!(
            html.contains(&format!(
                "aria-describedby=\"atareao-contact-name-hint {ERROR_ID}\""
            )),
            "name debe describirse con la ayuda y el error: {html}"
        );
        assert!(
            html.contains(r#"value="ana@example.com""#),
            "los valores deben conservarse: {html}"
        );
        assert!(
            html.contains(r#"value="Hola""#),
            "el resto de valores debe conservarse: {html}"
        );
    }

    #[test]
    fn render_escapes_labels_and_values() {
        let mut cx = TestCtx::new();
        let attrs = ContactFormAttributes {
            name_label: "<script>alert(1)</script>".to_string(),
            ..ContactFormAttributes::default()
        };
        let state = ContactFormState {
            values: ContactFormInput {
                name: "\"><script>alert(2)</script>".to_string(),
                email: "a&b@example.com".to_string(),
                subject: "Hola".to_string(),
                message: "Probando".to_string(),
            },
            error: Some(ContactFormError::InvalidEmail),
        };

        let html = render_contact_form_html(&mut cx, &attrs, &state);

        assert!(
            !html.contains("<script>"),
            "no debe colarse HTML crudo: {html}"
        );
        assert!(html.contains("&lt;script&gt;"), "falta &lt;: {html}");
        assert!(html.contains("&quot;"), "falta &quot;: {html}");
        assert!(html.contains("&amp;"), "falta &amp;: {html}");
    }

    // =========================================================================
    // Escenario 1 — POST válido entrega a Matrix y responde 200
    // =========================================================================

    #[test]
    fn valid_post_delivers_once_to_matrix_and_responds_200() {
        let mut cx = TestCtx::new();
        configure_matrix(&mut cx);
        let captured = mock_http(&mut cx, vec![response_value(200, r#"{"event_id":"$abc"}"#)]);
        cx.set_request(valid_submission());

        handle_contact_submission(&mut cx);

        let (status, body) = html_response(&cx);
        assert_eq!(status, 200);
        assert!(body.contains(SUCCESS_MESSAGE), "respuesta: {body}");
        assert!(
            body.contains("http://example.com"),
            "falta enlace de vuelta: {body}"
        );
        assert!(
            !body.contains("s3cr3t"),
            "la respuesta filtra el token: {body}"
        );
        assert!(
            captured.lock().expect("mutex").len() == 1,
            "exactamente una petición a Matrix"
        );
        assert!(
            cx.writes().is_empty(),
            "no debe escribirse ningún post meta"
        );
        assert!(
            cx.autoload_writes().is_empty(),
            "no debe escribirse ningún wp_options"
        );
    }

    // =========================================================================
    // Escenario 2 — 400 sin llamar a Matrix
    // =========================================================================

    #[test]
    fn invalid_fields_respond_400_without_calling_matrix() {
        let cases: [(&str, &str); 4] = [
            ("name", "   "),
            ("email", "no-es-un-email"),
            ("message", ""),
            ("subject", ""),
        ];

        for (field, value) in cases {
            let mut cx = TestCtx::new();
            configure_matrix(&mut cx);
            let captured = mock_http(&mut cx, vec![response_value(200, "{}")]);
            let mut request = valid_submission();
            request.post.insert(
                Key::from_bytes(field.as_bytes().to_vec()),
                Value::String(value.as_bytes().to_vec()),
            );
            cx.set_request(request);

            handle_contact_submission(&mut cx);

            let (status, body) = html_response(&cx);
            assert_eq!(status, 400, "campo {field:?} debe dar 400");
            assert!(body.contains(r#"role="alert""#), "falta alerta: {body}");
            let kept = if field == "email" {
                "no-es-un-email"
            } else {
                "ana@example.com"
            };
            assert!(
                body.contains(&format!(r#"value="{kept}""#)),
                "debe conservar el resto de valores ({kept}): {body}"
            );
            assert!(
                captured.lock().expect("mutex").is_empty(),
                "un 400 no debe llamar a Matrix"
            );
        }
    }

    #[test]
    fn too_long_fields_respond_400_without_calling_matrix() {
        let mut cx = TestCtx::new();
        configure_matrix(&mut cx);
        let captured = mock_http(&mut cx, vec![response_value(200, "{}")]);
        let mut request = valid_submission();
        request.post.insert(
            Key::from_bytes(b"message".to_vec()),
            Value::String(vec![b'm'; 5001]),
        );
        cx.set_request(request);

        handle_contact_submission(&mut cx);

        assert_eq!(html_response(&cx).0, 400);
        assert!(captured.lock().expect("mutex").is_empty());
    }

    /// El 400 conserva `requireSubject` y las etiquetas de la petición: sin
    /// asunto obligatorio, el re-render no lo exige y el campo oculto sigue en
    /// `"0"`, manteniendo la etiqueta que pintó el bloque.
    #[test]
    fn error_render_keeps_subject_flag_and_labels_from_the_request() {
        let mut cx = TestCtx::new();
        configure_matrix(&mut cx);
        let captured = mock_http(&mut cx, vec![response_value(200, "{}")]);
        let mut request = valid_submission();
        request.post.insert(
            Key::from_bytes(REQUIRE_SUBJECT_FIELD.as_bytes().to_vec()),
            Value::String(b"0".to_vec()),
        );
        for (field, label) in [
            ("name", "Tu nombre"),
            ("email", "Tu correo"),
            ("subject", "Tu asunto"),
            ("message", "Tu mensaje"),
            ("submit", "Mandar"),
        ] {
            request.post.insert(
                Key::from_bytes(format!("{LABEL_FIELD_PREFIX}{field}").into_bytes()),
                Value::String(label.as_bytes().to_vec()),
            );
        }
        request.post.insert(
            Key::from_bytes(b"email".to_vec()),
            Value::String(b"no-es-un-email".to_vec()),
        );
        request.post.insert(
            Key::from_bytes(b"subject".to_vec()),
            Value::String(Vec::new()),
        );
        cx.set_request(request);

        handle_contact_submission(&mut cx);

        let (status, body) = html_response(&cx);
        assert_eq!(status, 400);
        assert!(
            body.contains(r#"name="atareao_contact_require_subject" value="0""#),
            "el hidden debe seguir en 0: {body}"
        );
        assert!(
            body.contains("Tu nombre"),
            "el re-render pierde la etiqueta del bloque: {body}"
        );
        assert!(
            body.contains("Mandar"),
            "pierde la etiqueta del botón: {body}"
        );
        assert_eq!(
            body.matches(r#"required aria-required="true""#).count(),
            3,
            "sin asunto obligatorio solo quedan tres campos requeridos: {body}"
        );
        assert!(captured.lock().expect("mutex").is_empty());
    }

    /// Sin las etiquetas transportadas (o con una demasiado larga) el 400 cae a
    /// los defaults de `block.json`.
    #[test]
    fn error_render_falls_back_to_default_labels() {
        for labels in [
            Vec::new(),
            vec![("atareao_contact_label_name", "x".repeat(201))],
        ] {
            let mut cx = TestCtx::new();
            configure_matrix(&mut cx);
            let captured = mock_http(&mut cx, vec![response_value(200, "{}")]);
            let mut request = valid_submission();
            for (field, value) in labels {
                request.post.insert(
                    Key::from_bytes(field.as_bytes().to_vec()),
                    Value::String(value.into_bytes()),
                );
            }
            request.post.insert(
                Key::from_bytes(b"email".to_vec()),
                Value::String(b"no-es-un-email".to_vec()),
            );
            cx.set_request(request);

            handle_contact_submission(&mut cx);

            let (status, body) = html_response(&cx);
            assert_eq!(status, 400);
            assert!(
                body.contains(">Nombre<"),
                "debe caer a la etiqueta por defecto: {body}"
            );
            assert!(
                body.contains(">Enviar</button>"),
                "el botón debe conservar su etiqueta por defecto: {body}"
            );
            assert!(
                !body.contains(&"x".repeat(201)),
                "una etiqueta fuera de tope no debe pintarse: {body}"
            );
            assert!(captured.lock().expect("mutex").is_empty());
        }
    }

    /// Las etiquetas transportadas se ignoran si el nonce no verifica.
    #[test]
    fn invalid_nonce_ignores_transported_labels() {
        let mut cx = TestCtx::new();
        configure_matrix(&mut cx);
        let captured = mock_http(&mut cx, vec![response_value(200, "{}")]);
        let mut request = valid_submission();
        request.post.insert(
            Key::from_bytes(NONCE_FIELD.as_bytes().to_vec()),
            Value::String(b"nonce:otra".to_vec()),
        );
        request.post.insert(
            Key::from_bytes(b"atareao_contact_label_name".to_vec()),
            Value::String(b"Tu nombre".to_vec()),
        );
        cx.set_request(request);

        handle_contact_submission(&mut cx);

        let (status, body) = html_response(&cx);
        assert_eq!(status, 403);
        assert!(
            !body.contains("Tu nombre"),
            "un 403 no debe procesar campos del formulario: {body}"
        );
        assert!(captured.lock().expect("mutex").is_empty());
    }

    /// El botón del SSR lleva la clase de las clases de estilo; el `<p>` no.
    #[test]
    fn render_puts_the_submit_class_on_the_button() {
        let mut cx = TestCtx::new();
        let html = render_contact_form_html(
            &mut cx,
            &ContactFormAttributes::default(),
            &ContactFormState::default(),
        );

        assert!(
            html.contains(
                r#"<p class="atareao-contact-actions"><button type="submit" class="atareao-contact-submit">"#
            ),
            "el botón debe llevar la clase de envío: {html}"
        );
        assert!(
            !html.contains(r#"<p class="atareao-contact-submit">"#),
            "la clase no debe quedar en el párrafo: {html}"
        );
    }

    // =========================================================================
    // Escenario 3 — Nonce ausente o inválido responde 403
    // =========================================================================

    #[test]
    fn missing_or_invalid_nonce_responds_403_without_calling_matrix() {
        for nonce in [None, Some("nonce:otra_accion")] {
            let mut cx = TestCtx::new();
            configure_matrix(&mut cx);
            let captured = mock_http(&mut cx, vec![response_value(200, "{}")]);
            let mut request = valid_submission();
            request
                .post
                .remove(&Key::from_bytes(NONCE_FIELD.as_bytes().to_vec()));
            if let Some(nonce) = nonce {
                request.post.insert(
                    Key::from_bytes(NONCE_FIELD.as_bytes().to_vec()),
                    Value::String(nonce.as_bytes().to_vec()),
                );
            }
            cx.set_request(request);

            handle_contact_submission(&mut cx);

            let (status, body) = html_response(&cx);
            assert_eq!(status, 403);
            assert!(body.contains("Security check failed"), "respuesta: {body}");
            assert!(
                !body.contains("Ana"),
                "un 403 no debe procesar campos: {body}"
            );
            assert!(
                captured.lock().expect("mutex").is_empty(),
                "un 403 no debe llamar a Matrix"
            );
        }
    }

    #[test]
    fn non_post_requests_respond_405() {
        let mut cx = TestCtx::new();
        configure_matrix(&mut cx);
        let captured = mock_http(&mut cx, vec![response_value(200, "{}")]);
        cx.set_request(HostRequest {
            method: "GET".to_string(),
            ..valid_submission()
        });

        handle_contact_submission(&mut cx);

        let (status, body) = html_response(&cx);
        assert_eq!(status, 405);
        assert!(body.contains("Método no permitido"), "respuesta: {body}");
        assert!(captured.lock().expect("mutex").is_empty());
    }

    // =========================================================================
    // Escenario 4 — Error de Matrix responde 502 sin filtrar el token
    // =========================================================================

    #[test]
    fn matrix_http_errors_respond_502_with_a_generic_body() {
        for status in [401_u16, 403, 429, 500] {
            let mut cx = TestCtx::new();
            configure_matrix(&mut cx);
            let captured = mock_http(&mut cx, vec![response_value(status, "s3cr3t revoked")]);
            cx.set_request(valid_submission());

            handle_contact_submission(&mut cx);

            let (code, body) = html_response(&cx);
            assert_eq!(code, 502, "status {status} debe dar 502");
            assert!(body.contains("No se pudo enviar"), "respuesta: {body}");
            assert!(
                !body.contains("s3cr3t"),
                "la respuesta filtra el token: {body}"
            );
            assert!(
                !body.contains("revoked"),
                "la respuesta filtra el homeserver: {body}"
            );
            assert_eq!(captured.lock().expect("mutex").len(), 1);
        }
    }

    #[test]
    fn matrix_transport_errors_respond_500_with_a_generic_body() {
        let mut cx = TestCtx::new();
        configure_matrix(&mut cx);
        let _captured = mock_http(&mut cx, vec![Value::Null]);
        cx.set_request(valid_submission());

        handle_contact_submission(&mut cx);

        let (status, body) = html_response(&cx);
        assert_eq!(status, 500);
        assert!(body.contains("No se pudo enviar"), "respuesta: {body}");
        assert!(!body.contains("s3cr3t"));
    }

    // =========================================================================
    // Escenario 5 — Configuración ausente o corrupta → 503 sin pánico
    // =========================================================================

    #[test]
    fn missing_or_corrupt_matrix_config_responds_503_without_requests() {
        for option in [None, Some(""), Some("{not json")] {
            let mut cx = TestCtx::new();
            if let Some(option) = option {
                cx.set_option("atareao_matrix_settings", option);
            }
            let captured = mock_http(&mut cx, vec![response_value(200, "{}")]);
            cx.set_request(valid_submission());

            handle_contact_submission(&mut cx);

            let (status, body) = html_response(&cx);
            assert_eq!(status, 503, "opción {option:?} debe dar 503");
            assert!(
                body.contains("Formulario no disponible"),
                "respuesta: {body}"
            );
            assert!(
                captured.lock().expect("mutex").is_empty(),
                "sin configuración no hay petición HTTP"
            );
        }
    }

    // =========================================================================
    // Escenario 7 — Registro para anónimos y autenticados
    // =========================================================================

    #[test]
    fn load_registers_the_public_handler_for_anonymous_and_authenticated_users() {
        let mut registry = PluginRegistry::<TestCtx>::new();
        registry
            .register(Arc::new(crate::AtareaoFunctionalityPlugin))
            .expect("registro del plugin");
        let mut cx = TestCtx::new();
        let errors = registry.load_active(
            &[crate::AtareaoFunctionalityPlugin::FILE.to_owned()],
            &mut cx,
        );
        assert!(errors.is_empty(), "load no debe fallar: {errors:?}");

        assert!(has_action(
            &mut cx,
            "admin_post_nopriv_atareao_contact_form"
        ));
        assert!(has_action(&mut cx, "admin_post_atareao_contact_form"));
    }

    #[test]
    fn register_handler_hooks_both_actions() {
        let mut cx = TestCtx::new();
        register_contact_form_handler(&mut cx);

        assert!(has_action(
            &mut cx,
            "admin_post_nopriv_atareao_contact_form"
        ));
        assert!(has_action(&mut cx, "admin_post_atareao_contact_form"));
    }

    #[test]
    fn render_callback_uses_the_block_attributes() {
        let mut cx = TestCtx::new();
        register_contact_form_render_callback(&mut cx);

        let mut attrs = PhpArray::new();
        attrs.insert(
            Key::from_bytes(b"nameLabel".to_vec()),
            Value::String("Tu nombre".to_string().into_bytes()),
        );
        attrs.insert(
            Key::from_bytes(b"requireSubject".to_vec()),
            Value::Bool(false),
        );
        let mut block = PhpArray::new();
        block.insert(
            Key::from_bytes(b"blockName".to_vec()),
            Value::String(BLOCK_NAME.as_bytes().to_vec()),
        );
        block.insert(Key::from_bytes(b"attrs".to_vec()), Value::Array(attrs));

        let out = wprs_sdk::hooks::apply_filters_dynamic(
            &mut cx,
            "render_block_atareao/contact-form",
            Value::String(Vec::new()),
            &[Value::Array(block), Value::Null],
        );
        let html = match out {
            Value::String(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            other => panic!("expected String, got {other:?}"),
        };

        assert!(html.contains("Tu nombre"), "attrs ignorados: {html}");
        assert!(
            html.contains(r#"<form method="post""#),
            "falta el formulario: {html}"
        );
        assert_eq!(
            html.matches(r#"required aria-required="true""#).count(),
            3,
            "requireSubject=false deja el asunto opcional: {html}"
        );
    }
}
