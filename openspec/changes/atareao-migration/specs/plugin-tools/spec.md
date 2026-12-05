# Spec: Microsite /tools/ — 10 Herramientas como REST Endpoints + Bloques

## Module
`wp-content/plugins/atareao-functionality/src/tools/`

## Contracts

### REST Endpoints (bajo namespace `atareao/v1`)
```
GET  /wp-json/atareao/v1/tools/uuid              # Generador UUID v4
GET  /wp-json/atareao/v1/tools/subnetting        # Calculadora subred (query: ip, cidr)
GET  /wp-json/atareao/v1/tools/timestamp         # Conversor timestamp (query: ts, format)
GET  /wp-json/atareao/v1/tools/yaml-json         # YAML ↔ JSON (POST body)
GET  /wp-json/atareao/v1/tools/json              # Formateador/validador JSON (POST body)
GET  /wp-json/atareao/v1/tools/regex             # Tester regex (query: pattern, test, flags)
GET  /wp-json/atareao/v1/tools/jwt               # JWT decoder (query: token)
GET  /wp-json/atareao/v1/tools/password          # Generador passwords (query: length, type)
GET  /wp-json/atareao/v1/tools/crontab           # Explicador crontab (query: expr, tz)
GET  /wp-json/atareao/v1/tools/health            # Health check (solo auth admin)
```

### Bloques de Render (para páginas estáticas /tools/*)
```json
// block.json atareao/tool-uuid
{
  "name": "atareao/tool-uuid",
  "title": "Generador UUID",
  "category": "tools",
  "apiVersion": 3,
  "attributes": { "version": { "type": "string", "enum": ["v4", "v7"], "default": "v4" } },
  "supports": { "html": false },
  "editorScript": "file:./index.js",
  "render": "atareao_render_tool_uuid"
}
```

### Rust Render Callbacks (server-side)
```rust
// En tools/render.rs
pub fn register_tool_renders<C: AtareaoContext>(cx: &mut C) {
    // UUID
    add_filter(cx, RENDER_BLOCK, 10, |cx, block_name, attrs, content| {
        if block_name != "atareao/tool-uuid" { return content; }
        let version = attrs.get("version").and_then(|v| v.as_str()).unwrap_or("v4");
        let uuid = match version {
            "v4" => Uuid::new_v4().to_string(),
            "v7" => Uuid::now_v7().to_string(),
            _ => Uuid::new_v4().to_string(),
        };
        format!("<div class=\"tool-uuid\"><code>{}</code><button class=\"copy-btn\">Copiar</button></div>", uuid)
    });
    
    // Subnetting
    add_filter(cx, RENDER_BLOCK, 10, |cx, block_name, attrs, content| {
        if block_name != "atareao/tool-subnetting" { return content; }
        // Render form + JS client-side calculation
        SUBNETTING_HTML.to_string()
    });
    // ... similar para cada herramienta
}
```

### Tool: Subnetting (lógica compartida)
```rust
// En tools/subnetting.rs
pub fn calculate_subnet(ip: &str, cidr: u8) -> Result<SubnetInfo, String> {
    // Parse IP (IPv4/IPv6)
    // Calcular: network, broadcast, first/last usable, total hosts, wildcard mask
    // Retornar struct serializable a JSON
}

#[derive(Serialize)]
pub struct SubnetInfo {
    pub network: String,
    pub broadcast: String,
    pub first_usable: String,
    pub last_usable: String,
    pub total_hosts: u64,
    pub usable_hosts: u64,
    pub wildcard_mask: String,
    pub cidr: u8,
    pub ip_version: u8, // 4 or 6
}
```

### Tool: Timestamp (lógica compartida)
```rust
// En tools/timestamp.rs
pub fn convert_timestamp(ts: i64, format: &str, tz: &str) -> Result<String, String> {
    // format: "iso" | "rfc2822" | "unix" | "human" | "all"
    // tz: "UTC" | "local" | "America/Madrid" | etc.
    // Usar chrono + tzfile
}
```

## Scenarios (BDD)

### Scenario 1: UUID endpoint genera v4 por defecto
**When** `GET /wp-json/atareao/v1/tools/uuid`
**Then** status 200
**And** JSON: `{"uuid": "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx", "version": 4}`
**And** UUID válido RFC 4122 v4

### Scenario 2: UUID endpoint soporta v7
**When** `GET /wp-json/atareao/v1/tools/uuid?version=v7`
**Then** JSON: `{"uuid": "018f...", "version": 7}`
**And** UUID v7 (timestamp-ordered)

### Scenario 3: Subnetting IPv4 calcula correctamente
**When** `GET /wp-json/atareao/v1/tools/subnetting?ip=192.168.1.100&cidr=24`
**Then** JSON incluye:
- network: "192.168.1.0"
- broadcast: "192.168.1.255"
- first_usable: "192.168.1.1"
- last_usable: "192.168.1.254"
- total_hosts: 256
- usable_hosts: 254

### Scenario 4: Subnetting IPv6 funciona
**When** `GET /wp-json/atareao/v1/tools/subnetting?ip=2001:db8::1&cidr=64`
**Then** JSON con network/broadcast IPv6 correctos

### Scenario 5: Timestamp convierte múltiples formatos
**When** `GET /wp-json/atareao/v1/tools/timestamp?ts=1704067200&format=all`
**Then** JSON: `{"unix":1704067200,"iso":"2024-01-01T00:00:00Z","rfc2822":"Mon, 01 Jan 2024 00:00:00 +0000","human":"hace 2 años"}`

### Scenario 6: YAML-JSON endpoint bidireccional
**When** `POST /wp-json/atareao/v1/tools/yaml-json` con body `yaml: "key: value\nlist:\n  - item1"`
**Then** JSON: `{"json": "{\"key\":\"value\",\"list\":[\"item1\"]}"}`
**When** POST con body `json: "{\"key\":\"value\"}"`
**Then** JSON: `{"yaml": "key: value\n"}`

### Scenario 7: JSON formatter valida y pretty-prints
**When** `POST /wp-json/atareao/v1/tools/json` con body `{"minified":true}`
**Then** JSON: `{"valid":true,"formatted":"{\n  \"minified\": true\n}"}`
**When** POST con JSON inválido `{invalid}`
**Then** JSON: `{"valid":false,"error":"Unexpected token..."}`

### Scenario 8: Regex tester ejecuta patrón
**When** `GET /wp-json/atareao/v1/tools/regex?pattern=^\d{3}-\d{2}-\d{4}$&test=123-45-6789&flags=`
**Then** JSON: `{"matches":true,"groups":["123-45-6789"]}`
**When** test no matchea
**Then** `{"matches":false,"groups":[]}`

### Scenario 9: JWT decoder (sin verificar firma)
**When** `GET /wp-json/atareao/v1/tools/jwt?token=eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...`
**Then** JSON: `{"header":{...},"payload":{...},"signature":"..."}`
**And** payload decodificado (base64url)

### Scenario 10: Password generator opciones
**When** `GET /wp-json/atareao/v1/tools/password?length=16&type=alphanumeric`
**Then** JSON: `{"password":"aB3x9K2m...","length":16,"entropy_bits":~96}`
**When** `type=memorable` (diceware)
**Then** password tipo "correct-horse-battery-staple"

### Scenario 11: Crontab explainer
**When** `GET /wp-json/atareao/v1/tools/crontab?expr=0 2 * * MON-FRI&tz=Europe/Madrid`
**Then** JSON: `{"expression":"0 2 * * MON-FRI","description":"A las 02:00, de lunes a viernes","next_runs":["2024-01-08T02:00:00+01:00",...],"timezone":"Europe/Madrid"}`

### Scenario 12: Bloque UUID renderiza en frontend
**Given** página con bloque `atareao/tool-uuid` (version=v4)
**When** render frontend
**Then** HTML incluye `<div class="tool-uuid"><code>uuid...</code><button>Copiar</button></div>`
**And** JS cliente: clic botón → copia al clipboard → toast "Copiado"

### Scenario 13: Páginas /tools/* estáticas funcionan
**Given** páginas creadas en WP: `/tools/uuid/`, `/tools/subnetting/`, etc.
**Each** página usa template `page-tools.html` + bloque correspondiente
**When** `GET /tools/uuid/`
**Then** status 200, herramienta funcional sin JS server-side (solo client-side JS)

## Non-Goals
- No base de datos para herramientas (stateless)
- No autenticación (públicas)
- No rate limiting agresivo (wprs cache HTTP maneja)
- No historial de generados
