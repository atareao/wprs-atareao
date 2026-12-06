# Spec: Plugin `atareao-functionality` — Bloque Contact Form y entrega a Matrix

## Module

- `wp-content/plugins/atareao-functionality/` (crate `wprs-plugin-atareao-functionality`).
- Nuevo bloque `atareao/contact-form` en `blocks/contact-form/`.
- Nuevo módulo `src/contact_form.rs` (render SSR + validación + endpoint público).
- Nuevo módulo `src/integrations/matrix.rs` (configuración, payload y envío).
- Registro en `src/lib.rs` (`blocks()`, `asset_defs()`, `load()`).
- Reutiliza `atareao_matrix_settings` de `src/admin_pages.rs` como única fuente de configuración.
- Issue: #30 (S5 de `plans/PLAN-002.md`, hija de la épica #3).

> **Prerrequisito de core (bloqueante):** el transporte del POST público **no** es
> implementable con el SDK de hoy. Ver `## Dependencia previa` y `## Decisiones`.
> El resto del contrato (bloque, validación, render SSR, payload y envío Matrix) sí
> es implementable con la API actual.

## Contracts

### 1. Bloque `atareao/contact-form`

`blocks/contact-form/block.json`:

```json
{
  "$schema": "https://schemas.wp.org/trunk/block.json",
  "apiVersion": 3,
  "name": "atareao/contact-form",
  "title": "Contact Form",
  "category": "widgets",
  "icon": "email",
  "description": "Formulario de contacto que entrega el mensaje a una sala de Matrix",
  "keywords": ["contact", "contacto", "form", "matrix"],
  "version": "1.0.0",
  "textdomain": "atareao-functionality",
  "supports": {
    "html": false,
    "anchor": true,
    "align": ["wide", "full"]
  },
  "attributes": {
    "nameLabel":      { "type": "string",  "default": "Nombre" },
    "emailLabel":     { "type": "string",  "default": "Correo electrónico" },
    "subjectLabel":   { "type": "string",  "default": "Asunto" },
    "messageLabel":   { "type": "string",  "default": "Mensaje" },
    "submitLabel":    { "type": "string",  "default": "Enviar" },
    "requireSubject": { "type": "boolean", "default": true }
  },
  "editorScript": "file:./index.js",
  "editorStyle": "file:./editor.css",
  "style": "file:./style.css"
}
```

- Bloque **dinámico**: `save` devuelve `null`; el HTML se genera en servidor vía
  `add_filter_dynamic("render_block_atareao/contact-form", 10, 3, …)` (mismo
  patrón que `podcast_player::register_podcast_render_callback`).
- **Vista editor mínima** (`index.js`, sin build, globals `wp.*`): registra el
  bloque, `save: () => null`, `InspectorControls` con un `TextControl` por
  etiqueta y un `ToggleControl` para `requireSubject`, y una previsualización no
  interactiva con los cuatro campos (`Nombre`, `Correo electrónico`, `Asunto`,
  `Mensaje`) y el botón. No hay JS de frontend.
- **Render SSR accesible**: `<form method="post" action="{admin-post.php}">`,
  campo oculto `action=atareao_contact_form`, nonce, y:
  - `<label for="atareao-contact-{name|email|subject|message}">`.
  - `id` y `name` iguales al sufijo del campo.
  - `name`, `email` y `message` siempre `required aria-required="true"`;
    `subject` según `requireSubject`.
  - `email`: `type="email" autocomplete="email"`; `name`: `autocomplete="name"`.
  - `aria-describedby` apunta al texto de ayuda y, si hay error, al contenedor
    `role="alert"`.
  - Todos los valores interpolados (etiquetas, valores preservados, mensajes de
    error) pasan por `crate::html::escape_html`; URLs por `esc_url`.
- **Assets** (`Plugin::asset_defs`): `atareao-contact-form-editor-script`
  (`scope: Editor`), `atareao-contact-form-editor-style` (`scope: Editor`) y
  `atareao-contact-form-style` (`scope: Both`). Sin `deps` en el script de editor
  salvo los `wp-*` habituales (`wp-blocks`, `wp-block-editor`, `wp-components`,
  `wp-i18n`, `wp-element`). Sin `viewScript`.

### 2. Configuración Matrix (`src/integrations/matrix.rs`)

`MatrixConfig` es el tipo canónico y sustituye al actual `MatrixSettings` privado
de `admin_pages.rs` (la página de admin pasa a importarlo). Clave de opción única:
`atareao_matrix_settings` en `wp_options` (autoload desactivado; contiene token).

```rust
pub const MATRIX_OPTION_KEY: &str = "atareao_matrix_settings";

/// Configuración Matrix persistida como JSON en `wp_options`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MatrixConfig {
    pub homeserver: String,
    pub room_id: String,
    pub access_token: String,
    pub template: String,
}

impl MatrixConfig {
    /// `true` solo si `homeserver`, `room_id` y `access_token` no están vacíos.
    pub fn is_configured(&self) -> bool;
    /// Normaliza el `homeserver` (sin barra final) y compone el endpoint de envío.
    pub fn send_endpoint(&self, room_id: &str) -> Result<String, MatrixError>;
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
    pub msgtype: &'static str,       // "m.text"
    pub body: String,                // texto plano renderizado
    pub format: &'static str,        // "org.matrix.custom.html"
    pub formatted_body: String,      // HTML escapado
}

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

/// Lee y decodifica `atareao_matrix_settings`; ausente o corrupta → defaults
/// (con `tracing::warn!`, nunca `panic!`).
pub fn load_config<C: AtareaoContext>(cx: &mut C) -> MatrixConfig;

/// Guarda la configuración (mantiene el contrato existente de `admin_pages`).
pub fn save_config<C: AtareaoContext>(cx: &mut C, config: &MatrixConfig) -> Result<(), String>;

/// Sustituye `{name}`, `{email}`, `{subject}` y `{message}` en `template`.
/// Placeholders desconocidos se preservan literales. Plantilla vacía → default.
pub fn render_template(template: &str, message: &ContactMessage) -> String;

/// Construye el payload Matrix a partir del texto renderizado.
pub fn build_payload(template: &str, message: &ContactMessage) -> MatrixPayload;

/// Envía el mensaje. Un único `wp_remote_post` con `Authorization: Bearer <token>`.
pub fn send_contact_message<C: AtareaoContext>(
    cx: &mut C,
    config: &MatrixConfig,
    message: &ContactMessage,
) -> Result<(), MatrixError>;
```

Envío (contrato exacto):

```text
POST {homeserver}/_matrix/client/v3/rooms/{room_id}/send/m.room.message
Authorization: Bearer {access_token}
Content-Type: application/json
Body: {"msgtype":"m.text","body":"…","format":"org.matrix.custom.html","formatted_body":"…"}
```

- `homeserver` se normaliza quitando la barra final.
- Timeout `10s`, `redirection: 0`; se usa `wprs_http_client::wp_remote_post`
  (no `wp_safe_*`: el homeserver es configuración de operador y puede vivir en
  la tailnet/red privada; el token nunca viaja fuera de la cabecera).
- Solo se considera éxito `200..=299`. Cualquier otro código → `MatrixError::Http`.
- **Nunca** se loguea ni se incluye en el error el `access_token`, el payload
  completo ni la respuesta cruda del homeserver. Los logs usan
  `tracing::{debug,warn,error}` con campos `status`/`room_id` (no `token`).

### 3. Bloque + endpoint (`src/contact_form.rs`)

```rust
pub const BLOCK_NAME: &str = "atareao/contact-form";
pub const FORM_ACTION: &str = "atareao_contact_form";
pub const NONCE_FIELD: &str = "atareao_contact_nonce";
pub const NONCE_ACTION: &str = "atareao_contact_form";
pub const SUCCESS_MESSAGE: &str = "Mensaje enviado";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactFormAttributes {
    pub name_label: String,
    pub email_label: String,
    pub subject_label: String,
    pub message_label: String,
    pub submit_label: String,
    pub require_subject: bool,
}
impl Default for ContactFormAttributes { /* = block.json */ }

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContactFormInput {
    pub name: String,
    pub email: String,
    pub subject: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactFormState {
    pub values: ContactFormInput,
    pub error: Option<ContactFormError>,
}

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
    #[error("matrix is not configured")]
    NotConfigured,
    #[error("message delivery failed")]
    DeliveryFailed,
}

/// Parsea `args[1]['attrs']` con tolerancia a basura (defaults de `block.json`).
pub fn parse_attributes(raw: &serde_json::Value) -> ContactFormAttributes;

/// Trim + validación: name/email/message no vacíos, subject según `require_subject`,
/// email con formato mínimo, topes de longitud (name 200, email 254, subject 200,
/// message 5000).
pub fn validate_submission(
    input: &ContactFormInput,
    require_subject: bool,
) -> Result<(), ContactFormError>;

/// HTML SSR del formulario. `state.error` pinta `role="alert"` y conserva valores;
/// sin error, `values` van vacíos.
pub fn render_contact_form_html<C: AtareaoContext>(
    cx: &mut C,
    attrs: &ContactFormAttributes,
    state: &ContactFormState,
) -> String;

/// Handler público (`admin_post[_nopriv]_atareao_contact_form`). Lee
/// `cx.host_request()`, valida nonce, valida campos, envía a Matrix y termina
/// con `cx.host_set_response(...)`.
pub fn handle_contact_submission<C: AtareaoContext + 'static>(cx: &mut C);

/// `add_action_dynamic` para `admin_post_nopriv_atareao_contact_form` y
/// `admin_post_atareao_contact_form` (ambos apuntan al mismo handler).
pub fn register_contact_form_handler<C: AtareaoContext + 'static>(cx: &mut C);

/// `add_filter_dynamic("render_block_atareao/contact-form", …)`.
pub fn register_contact_form_render_callback<C: AtareaoContext + 'static>(cx: &mut C);
```

Mapeo de resultados del handler (status + cuerpo):

| Caso | Status | Cuerpo |
|---|---|---|
| Método distinto de POST | 405 | HTML mínimo "Método no permitido" |
| Nonce ausente o inválido | 403 | HTML mínimo "Security check failed" (genérico) |
| Campos vacíos / email inválido / longitud | 400 | Formulario re-renderizado con error y valores |
| Config Matrix ausente | 503 | HTML genérico "Formulario no disponible" |
| Error HTTP/transporte Matrix | 502 / 500 | HTML genérico "No se pudo enviar"; sin detalle interno |
| Éxito | 200 | HTML con `SUCCESS_MESSAGE` ("Mensaje enviado") y enlace de vuelta |

- El nonce se verifica con `cx.security_verify_nonce(nonce, NONCE_ACTION)`.
- El éxito usa la constante `SUCCESS_MESSAGE` = **"Mensaje enviado"**.
- El formulario de error es el mismo bloque SSR con `ContactFormState` para no
  perder lo escrito (Post/Redirect/Get no es necesario; no se reenvía a Matrix).

### 4. Registro en `src/lib.rs`

```rust
pub mod contact_form;
pub mod integrations;

impl<C: AtareaoContext + 'static> Plugin<C> for AtareaoFunctionalityPlugin {
    fn load(&self, cx: &mut C) {
        // …registros existentes…
        contact_form::register_contact_form_render_callback(cx);
        contact_form::register_contact_form_handler(cx);
    }

    fn blocks(&self) -> Vec<BlockDef> {
        vec![
            // …bloques existentes…
            BlockDef {
                name: "atareao/contact-form",
                json: include_str!("../blocks/contact-form/block.json"),
                dir: "blocks/contact-form",
                plugin_slug: String::new(), // el SDK lo rellena con el slug del plugin
                dynamic: true,
            },
        ]
    }
}
```

## Dependencia previa (core, bloqueante)

Hoy **no existe** API de plugin para atender un POST público y devolver un
status/cuerpo. El delta mínimo de core debe aterrizar antes de implementar este
spec (spec hermana propuesta: `wprs-sdk-public-form-endpoint`):

1. `crates/wprs-sdk/src/extensions.rs`:
   ```rust
   #[derive(Debug, Clone, Default)]
   pub struct HostRequest {
       pub method: String,
       pub query: wprs_php::PhpArray,
       pub post: wprs_php::PhpArray,
   }
   impl HostRequest {
       pub fn post_param(&self, name: &str) -> Option<String>;
       pub fn param(&self, name: &str) -> Option<String>; // POST sobre GET
       pub fn is_post(&self) -> bool;
   }

   pub enum HostResponse {
       Html { status: u16, body: String },
       Bytes { status: u16, content_type: String, body: Vec<u8> },
       Redirect { status: u16, location: String },
   }

   pub trait PluginHost: … {
       /// Petición HTTP actual (método, query y cuerpo form-encoded).
       fn host_request(&mut self) -> HostRequest { HostRequest::default() }
       /// Termina la petición con `response` (rango 200..=599). La primera gana.
       fn host_set_response(&mut self, _response: HostResponse) {}
   }
   ```
   Re-exportar en `wprs_sdk::prelude` y en la lista `pub use extensions::{…}`.
2. `crates/wprs-runtime/src/lib.rs`: en `Ctx`, campos `pending_request:
   Option<HostRequest>` y `pending_response: Option<HostResponse>`; overrides de
   `host_request`/`host_set_response`; `take_host_response()` análogo a
   `take_pending_redirect()`.
3. `crates/wprs-admin/src/screens/misc.rs::admin_post`: ya parsea
   `application/x-www-form-urlencoded` y ya calcula
   `admin_post[_nopriv]_<action>`. Cambios:
   - Guardar el `HostRequest` construido con `method`/`get`/`post` antes de despachar.
   - **Quitar** `require_unhooked(ctx, &hook)?` solo para el hook de acción; si
     hay callbacks registrados, `do_action_dynamic(ctx, &hook, &[])`.
   - Tras el dispatch, si `ctx.take_host_response()` es `Some`, devolverlo como
     `Response`; si no, mantener el comportamiento actual.
4. Tests de core: `admin_post_nopriv_<action>` despacha y devuelve 200/400/403/502;
   sin callback → comportamiento actual sin regresión; `host_response` no cruza
   peticiones (estado por request).

## Decisiones

### Transporte del POST: `admin_post_nopriv_<action>` / `admin_post_<action>` vía `/wp-admin/admin-post.php`

**Elegido** porque es el destino canónico de WordPress para un formulario HTML
público: `/wp-admin/admin-post.php` ya está servido por el runtime sin
`auth_redirect()`, ya parsea `application/x-www-form-urlencoded`, y ya calcula el
nombre exacto del hook (`admin_post_nopriv_atareao_contact_form` para anónimos,
`admin_post_atareao_contact_form` para autenticados). No requiere inventar un
registro de rutas ni un endpoint nuevo, y el nonce CSRF encaja con
`host_create_nonce`/`host_verify_nonce`.

**Bloqueo actual (verificado en `misc.rs`):** `require_unhooked` devuelve
`unsupported` (501) en cuanto un plugin registra `admin_post*`, y los callbacks de
acción no tienen canal de respuesta. Además el plugin no puede leer método ni
campos POST fuera de `AdminPageRequest`. De ahí el delta de core de la sección
anterior. No es un rediseño: son dos métodos con default no-op, un slot de
respuesta por request y sustituir el guard por un dispatch.

**Alternativas descartadas:**

- **Rewrite + `request`/`template_redirect`:** `index.rs` corta con
  `if ctx.method != "GET" && !post_trackback { return Ok(None); }` **antes** de
  `template_redirect`; un POST nunca llega a ese hook. `host_redirect` solo emite
  3xx y no hay lectura del cuerpo. Inviable hoy.
- **Ruta REST de plugin (`register_rest_route`):** el registro
  (`crates/wprs-rest/src/wp_rest_server/registry.rs`) es interno y
  `wprs-rest` no depende de `wprs-sdk`; exponerlo desde el SDK invertiría
  dependencias o exigiría una abstracción nueva. Delta mayor que el de
  `admin-post`. Follow-up natural si se quiere paridad REST completa.
- **Formulario GET:** filtra el mensaje en la URL y no permite status/errores.
- **Página de admin (`register_admin_page`):** requiere `manage_options` y login;
  no sirve para visitantes anónimos.

**Desviación consciente (Matrix C-S):** el contrato mantiene
`POST …/send/m.room.message` sin `txnId`, igual que la spec existente
`plugin-integrations`. La especificación Matrix real usa
`PUT …/send/{eventType}/{txnId}`; si el homeserver de producción lo exige, añadir
`txnId` (y `PUT`) será un follow-up acotado. Los tests mockean HTTP y asertan
método + prefijo de path, de modo que el cambio no rompe los escenarios.

### Otras decisiones

- **Una sola fuente de config Matrix:** `MatrixConfig` en `integrations/matrix.rs`;
  `admin_pages.rs` lo importa. Se promueve `decode_settings` a `pub(crate)` (o se
  mueve a `integrations/settings.rs`) para no duplicarlo.
- **Tipos fuertes:** `MatrixConfig`, `ContactMessage`, `ContactFormError`,
  `HostRequest`/`HostResponse`; nada de tuplas ni `String` sueltos como contrato.
- **Errores:** `thiserror` en "integrations" y "contact_form"; el handler traduce
  a status HTTP y jamás propaga `Debug`/`Display` de `MatrixError` al cliente.
- **Secretos:** token solo en `Authorization`; errores y logs redactados. Test
  explícito de que el token no aparece en cuerpo ni en logs.
- **Sin pánico:** toda lectura de options y HTTP devuelve `Result`/defaults con
  `tracing::warn!`; prohibido `unwrap()`/`expect()`/`panic!()` en producción.

## Scenarios (BDD)

### Escenario 1 — POST válido entrega a Matrix y responde 200

**Given** `atareao_matrix_settings` con `homeserver = "https://matrix.example.com/"`,
`room_id = "!room:example.com"`, `access_token = "s3cr3t"` y plantilla por defecto,
**And** un visitante anónimo con nonce válido para `atareao_contact_form`,
**When** hace POST a `/wp-admin/admin-post.php` con `action=atareao_contact_form`,
`atareao_contact_nonce=<válido>`, `name=Ana`, `email=ana@example.com`,
`subject=Hola` y `message=Probando`,
**Then** se emite **exactamente 1** petición HTTP a
`https://matrix.example.com/_matrix/client/v3/rooms/!room:example.com/send/m.room.message`
con cabecera `Authorization: Bearer s3cr3t`,
**And** el cuerpo JSON tiene `msgtype = "m.text"`, `format = "org.matrix.custom.html"`,
`body` con los cuatro valores y `formatted_body` HTML escapado,
**And** la respuesta es **200** y contiene **"Mensaje enviado"**,
**And** la respuesta NO contiene `s3cr3t`.

**Given** el homeserver responde `200 {"event_id":"$abc"}` (mock vía
`pre_http_request`), **Then** no se crea ningún post ni se escribe en `wp_options`.

### Escenario 2 — Campos vacíos o email inválido responden 400 sin llamar a Matrix

**Given** configuración Matrix válida y nonce válido,
**When** el POST llega con `name` vacío (o solo espacios), o con
`email = "no-es-un-email"`, o con `message` vacío,
**Then** la respuesta es **400**,
**And** el HTML re-renderiza el formulario con `role="alert"` y conserva el resto
de valores,
**And** se registran **0** peticiones HTTP a Matrix.

**And** si `requireSubject = true` y `subject` está vacío, idéntico resultado 400.

**And** si `name` supera 200 caracteres o `message` supera 5000, respuesta 400
(`TooLong`) sin llamada HTTP.

### Escenario 3 — Nonce ausente o inválido responde 403 sin llamar a Matrix

**Given** configuración Matrix válida,
**When** el POST no incluye `atareao_contact_nonce` o el valor no verifica,
**Then** la respuesta es **403** con mensaje genérico,
**And** se registran **0** peticiones HTTP a Matrix,
**And** no se procesa ningún campo del formulario.

### Escenario 4 — Error HTTP de Matrix responde 502 sin filtrar el token

**Given** configuración Matrix válida y nonce válido,
**When** el homeserver responde `401`, `403`, `429` o `500` (mock),
**Then** la respuesta es **502** (o **500** si el fallo es de transporte/serialización),
**And** el cuerpo es genérico ("No se pudo enviar"),
**And** ni el cuerpo, ni `MatrixError` mostrado, ni los logs contienen
`access_token`, el payload completo o la respuesta cruda del homeserver,
**And** no hay `panic!`.

### Escenario 5 — Configuración Matrix ausente no envía y avisa sin pánico

**Given** `atareao_matrix_settings` ausente, vacía o con JSON corrupto,
**When** llega un POST válido con nonce válido,
**Then** no se emite ninguna petición HTTP,
**And** se registra un `tracing::warn!` una sola vez por petición (sin token),
**And** la respuesta es **503** con HTML genérico,
**And** el proceso no entra en pánico; `load_config` devuelve defaults.

### Escenario 6 — Render del bloque accesible y escapado

**Given** un bloque `atareao/contact-form` con etiquetas por defecto,
**When** se renderiza en una página pública,
**Then** el HTML contiene `<form method="post">` apuntando a `admin-post.php`,
**And** campo oculto `action=atareao_contact_form` y nonce,
**And** un `<label for="atareao-contact-name">` por cada campo,
**And** `required`, `aria-required="true"`, `id`/`name` coherentes, `type="email"`
y `autocomplete` correctos,
**And** el contenedor de error, si existe, es `role="alert"` con
`aria-describedby` enlazado.

**Given** atributos con `nameLabel = "<script>alert(1)</script>"` o valores de
entrada con `"` `<` `&`,
**When** se renderiza,
**Then** el HTML resultante no contiene `<script>` literal; aparece escapado
(`&lt;script&gt;`, `&quot;`, `&amp;`).

### Escenario 7 — El handler se registra para anónimos y autenticados

**Given** el plugin activo,
**When** se ejecuta `load(cx)`,
**Then** existen callbacks para `admin_post_nopriv_atareao_contact_form` y
`admin_post_atareao_contact_form`,
**And** ambos apuntan a la misma lógica de validación y entrega.

## Criterios de aceptación

- [ ] Existe `blocks/contact-form/{block.json,index.js,editor.css,style.css}` y
      el bloque aparece en la lista de bloques servida por el editor.
- [ ] El bloque renderiza SSR con labels `for`, `required`, `aria-*` y escaping
      de etiquetas/valores.
- [ ] `MatrixConfig` vive en `src/integrations/matrix.rs` y `admin_pages.rs` lo
      reutiliza; la opción sigue siendo `atareao_matrix_settings`.
- [ ] POST válido → 1 request con `Bearer` y payload `m.text`+`formatted_body` →
      200 "Mensaje enviado" (tests con `pre_http_request`).
- [ ] Campos vacíos/email inválido → 400 y 0 requests.
- [ ] Nonce ausente/inválido → 403 y 0 requests.
- [ ] Error HTTP Matrix → 502/500 genérico, token ausente en respuesta y logs.
- [ ] Config ausente → sin request, warning y 503, sin pánico.
- [ ] Sin `unwrap()`/`expect()`/`panic!()` en código de producción.
- [ ] La tarea previa de core está implementada y sus tests verdes.

Comandos de verificación (desde la raíz del repo):

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

## Out of scope

- **PocketID (OIDC)** y **Mastodon** (T4.5+): login, callback REST, webhook y
  auto-toot. Este spec solo cubre Matrix.
- **Migración de contenido** (posts, páginas, medios) y cualquier importación
  desde el sitio legacy.
- **Bot interactivo de Matrix** (respuestas, comandos, salas múltiples): solo
  entrega outbound a una sala configurada.
- **Almacenamiento de envíos** en base de datos, listado en admin o exportación.
- **Captcha/anti-spam avanzado**: se admite honeypot opcional y rate limit
  básico, pero no se contrata un proveedor externo.
- **Adjuntos** en el formulario (solo texto).
- **Paridad REST completa** (`register_rest_route` para plugins): se documenta
  como follow-up del delta de core, no se implementa aquí.
- **`txnId`/`PUT` de Matrix**: desviación consciente documentada en Decisiones.
