# Spec: Integraciones Externas (Matrix, PocketID, Mastodon)

## Module
`wp-content/plugins/atareao-functionality/src/integrations/`

## Contracts

### Matrix Webhook Notifications
```rust
// En integrations/matrix.rs
pub struct MatrixConfig {
    pub homeserver: String,      // "https://matrix.example.com"
    pub room_id: String,         // "!room:example.com"
    pub access_token: String,    // Bot token (guardado en options, no en repo)
    pub message_template: String, // "{title} - {url}"
}

pub fn register_matrix_webhook<C: AtareaoContext>(cx: &mut C) {
    // Hook: transition_post_status (publish)
    add_action(cx, TRANSITION_POST_STATUS, 10, |cx, new_status, old_status, post| {
        if new_status != "publish" || old_status == "publish" { return; }
        if !should_notify_matrix(cx, post) { return; }
        
        let config = get_matrix_config(cx);
        let payload = MatrixPayload {
            msgtype: "m.text",
            body: render_template(&config.message_template, post),
            formatted_body: Some(render_html_template(&config.message_template, post)),
            format: "org.matrix.custom.html",
        };
        spawn_async(async move {
            let client = reqwest::Client::new();
            let _ = client.post(&format!("{}/_matrix/client/v3/rooms/{}/send/m.room.message", 
                config.homeserver, config.room_id))
                .bearer_auth(&config.access_token)
                .json(&payload)
                .send()
                .await;
        });
    });
}
```

### PocketID (OIDC) Authentication
```rust
// En integrations/pocketid.rs
use openidconnect::{
    core::CoreProviderMetadata, ClientId, ClientSecret, IssuerUrl, RedirectUrl, Scope,
    AuthorizationCode, TokenResponse, HttpRequest, HttpResponse,
};

pub struct PocketIdConfig {
    pub issuer_url: String,           // "https://pocketid.example.com"
    pub client_id: String,
    pub client_secret: String,        // En options, encrypted
    pub redirect_url: String,         // "https://site.com/wp-login.php?pocketid_callback=1"
    pub scopes: Vec<String>,          // ["openid", "email", "profile"]
}

pub fn register_pocketid_auth<C: AtareaoContext>(cx: &mut C) {
    // 1. Login button en wp-login.php (filter login_message)
    add_filter(cx, LOGIN_MESSAGE, 10, |cx, msg| {
        format!("{}\n<p><a href=\"{}\" class=\"button button-primary\">Login con PocketID</a></p>", 
            msg, build_oidc_auth_url(cx))
    });
    
    // 2. Callback endpoint (REST route custom)
    // POST /wp-json/atareao/v1/pocketid/callback
    // Valida code, intercambia por tokens, crea/loguea usuario WP
    
    // 3. Filter determine_current_user para auto-login tras callback
    add_filter(cx, DETERMINE_CURRENT_USER, 20, |cx, user_id| {
        if let Some(pending_oidc) = get_pending_oidc_session(cx) {
            if let Ok(user) = find_or_create_user_from_claims(cx, &pending_oidc.claims) {
                return user.id;
            }
        }
        user_id
    });
}
```

### Mastodon Replies (Webmention/ActivityPub)
```rust
// En integrations/mastodon.rs
pub struct MastodonConfig {
    pub instance_url: String,         // "https://mastodon.example.com"
    pub access_token: String,         // App token
    pub webhook_secret: String,       // Para validar incoming
}

pub fn register_mastodon_replies<C: AtareaoContext>(cx: &mut C) {
    // 1. Webhook endpoint: POST /wp-json/atareao/v1/mastodon/webhook
    // Recibe ActivityPub Create/Announce, extrae reply-to, crea comment
    
    // 2. Cron job: poll mentions cada 15 min (backup si webhook falla)
    add_action(cx, INIT, 10, |cx| {
        wprs_cron::schedule_event(cx, "atareao_mastodon_poll", "15min", || {
            poll_mastodon_mentions(cx);
        });
    });
    
    // 3. Al publicar post: auto-toot (opcional)
    add_action(cx, TRANSITION_POST_STATUS, 10, |cx, new, old, post| {
        if new == "publish" && old != "publish" && get_option(cx, "mastodon_auto_toot") {
            toot_new_post(cx, post);
        }
    });
}
```

## Scenarios (BDD)

### Scenario 1: Matrix notificación al publicar post
**Given** Matrix config válida en admin page
**And** usuario publica nuevo tutorial
**When** post transiciona `draft` → `publish`
**Then** mensaje enviado a room Matrix en < 5s
**And** mensaje incluye título, URL, excerpt
**And** log en admin muestra "Matrix notification sent"

### Scenario 2: Matrix no notifica en update
**Given** post ya publicado
**When** usuario edita y actualiza
**Then** NO se envía notificación Matrix

### Scenario 3: PocketID login flow completo
**Given** PocketID config válida
**When** usuario visita `/wp-login.php`
**And** clic "Login con PocketID"
**Then** redirect a PocketID issuer `/authorize`
**When** usuario autoriza en PocketID
**Then** callback a `/wp-login.php?pocketid_callback=1&code=...`
**And** código intercambiado por tokens
**And** usuario WP creado/actualizado con claims (sub, email, name)
**And** usuario logueado, redirect a `/wp-admin/`

### Scenario 4: PocketID usuario existente vinculado
**Given** usuario WP con email "user@example.com"
**And** PocketID devuelve mismo email en claims
**When** login PocketID
**Then** sesión vinculada a usuario WP existente (no crea duplicado)

### Scenario 5: Mastodon webhook crea comment
**Given** Mastodon config + webhook registrado en instancia
**When** alguien responde al toot del post en Mastodon
**Then** webhook recibido en `/wp-json/atareao/v1/mastodon/webhook`
**And** firma validada con `webhook_secret`
**And** comment creado en WP: `post_id` = post original, `author` = "Mastodon User", `content` = reply text
**And** comment status = "pending" (moderación)

### Scenario 6: Mastodon poll backup
**Given** webhook falla (red caída)
**When** cron `atareao_mastodon_poll` ejecuta
**Then** fetch mentions desde API Mastodon
**And** nuevos replies procesados igual que webhook
**And** deduplicación por `id` Mastodon evita duplicados

## Security
- Tokens/secrets **nunca** en repo — guardados en `wp_options` via admin page (encrypted via `wprs-security` si disponible)
- Webhook signatures validadas (HMAC-SHA256)
- OIDC state parameter anti-CSRF
- Rate limiting en endpoints webhook (wprs-security)

## Non-Goals
- No federación ActivityPub completa (solo replies/webmention)
- No Matrix bot interactivo (solo notificaciones outbound)
- No multi-provider OIDC (solo PocketID)

## Delta (S6) — Matrix publish-notify: contrato implementado

La implementación real se desvía del pseudocódigo de arriba y queda fijada así:

- `MatrixConfig` añade el campo `message_template: String` (default `"{title} - {url}"`). Se persiste en `wp_options: atareao_matrix_settings` (autoload off).
- El registro del hook se llama `register_matrix_publish_notification(cx)` (no `register_matrix_webhook`).
- El envío se hace con `send_notification(...)` reutilizando `wprs_http_client::wp_remote_post` (Bearer + JSON), igual que `send_contact_message`.
- El hook es `transition_post_status` con **prioridad 20** (no 10): el core exige `lowest_priority >= 20` para no romper el guard de guardado REST.
- Solo notifica en transición a `publish` desde un estado distinto de `publish` (los updates no notifican). Config ausente/corrupta → no-op sin panic.
- **Limitación conocida (issue core #42):** registrar `transition_post_status` hace que `publish_post()` del core devuelva `unsupported` (`require_unhooked`), por lo que los posts programados (`future`) vía cron no se publican y se aborta la pasada de cron. Se acepta y documenta hasta que el core relaje el guard o exponga un hook de transición propio.