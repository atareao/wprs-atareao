# Spec: Core — Endpoint público de formularios (`HostRequest`/`HostResponse`)

## Module

Delta de core que desbloquea `plugin-contact-form` (issue #30) y cualquier plugin
que necesite atender un POST público sin pasar por `wp-admin` autenticado.

Crates afectados:

- `crates/wprs-sdk/` — tipos `HostRequest` y `HostResponse`, métodos de
  `PluginHost`, re-exports.
- `crates/wprs-runtime/` — estado por request en `Ctx` y materialización de la
  respuesta pendiente.
- `crates/wprs-admin/` — `screens/misc.rs::admin_post`, que se compila dentro de
  `wprs-runtime` mediante `#[path = "../../wprs-admin/src/screens/mod.rs"]`.

Sin dependencias nuevas entre crates. `wprs-sdk` ya usa `wprs_php::PhpArray`;
`wprs-runtime` ya depende de `wprs-sdk`.

## Contracts

### 1. `HostRequest`

Ubicación: `crates/wprs-sdk/src/extensions.rs`.

```rust
/// Petición HTTP actual expuesta a los plugins (método, query y cuerpo
/// form-encoded). Es una vista de solo lectura; no incluye cabeceras ni el
/// cuerpo crudo.
#[derive(Debug, Clone, Default)]
pub struct HostRequest {
    pub method: String,
    pub query: wprs_php::PhpArray,
    pub post: wprs_php::PhpArray,
}

impl HostRequest {
    /// `$_POST[name]` como UTF-8. Valores no-string o ausentes → `None`.
    pub fn post_param(&self, name: &str) -> Option<String>;

    /// `$_REQUEST[name]` con orden "GP": POST primero, query como fallback.
    pub fn param(&self, name: &str) -> Option<String>;

    /// `true` si `method` es `"POST"` (comparación case-insensitive).
    pub fn is_post(&self) -> bool;
}
```

- `post_param` reutiliza el helper privado `php_array_str` ya existente en
  `extensions.rs` (el mismo que usan `AdminPageRequest::post_str`/`get_str`).
- `param` **no** interpreta `query` como `$_GET` ordenado: devuelve
  `post_param(name).or_else(|| php_array_str(&self.query, name))`.
- No se exponen cabeceras ni el cuerpo multipart; fuera de alcance.

### 2. `HostResponse`

Ubicación: `crates/wprs-sdk/src/extensions.rs`.

```rust
/// Respuesta que un plugin encola para terminar la petición actual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostResponse {
    /// HTML con `Content-Type: text/html; charset={blog_charset}`.
    Html { status: u16, body: String },
    /// Cuerpo binario con `Content-Type` explícito (p. ej. `application/json`).
    Bytes { status: u16, content_type: String, body: Vec<u8> },
    /// Redirección 3xx con cabecera `Location`.
    Redirect { status: u16, location: String },
}
```

Reglas de validez (las aplica `host_set_response`):

- `status` debe estar en `200..=599`; fuera de rango → la llamada es no-op.
- `Redirect` exige `300..=399`; fuera de rango → no-op.
- `location` vacía en `Redirect` → no-op (no se emite una redirección rota).
- `Bytes.content_type` vacío → no-op (no se adivina el tipo).

### 3. `PluginHost`

Ubicación: `crates/wprs-sdk/src/extensions.rs` (trait ya existente).

```rust
pub trait PluginHost:
    ExtensionContext + HookContext + OptionsContext + OptionsWriteContext + Sized
{
    // …métodos existentes…

    /// Petición HTTP actual. Default: vacía (`GET`, sin query ni post), para que
    /// los contextos de test y mocks existentes compilen sin cambios.
    fn host_request(&mut self) -> HostRequest {
        HostRequest::default()
    }

    /// Encola `response` como respuesta final de la petición actual.
    /// La primera llamada válida gana; las siguientes se ignoran. No termina la
    /// ejecución por sí misma: el despachador de `admin_post` consume la cola.
    fn host_set_response(&mut self, _response: HostResponse) {}
}
```

- Ambos métodos tienen implementación por defecto: **no rompen** los `impl
  PluginHost` de tests, mocks ni plugins existentes.
- `host_set_response` no debe escribir nada en `SharedStateMap`; el estado es por
  request (ver §5).
- Los plugins nunca ven `Ctx` directamente: usan el trait.

### 4. Re-exports

- `crates/wprs-sdk/src/lib.rs`: añadir `HostRequest` y `HostResponse` a la lista
  `pub use extensions::{…}`.
- `crates/wprs-sdk/src/prelude.rs`: añadirlos a
  `pub use crate::extensions::{…}` para que `use wprs_sdk::prelude::*` los vea.
- Sin cambios en `crates/wprs-sdk/Cargo.toml` (ya depende de `wprs-php`).

### 5. Estado en `Ctx`

Ubicación: `crates/wprs-runtime/src/lib.rs`.

```rust
pub struct Ctx {
    // …campos existentes (incl. `pending_redirect: Option<(Vec<u8>, u16)>`)…
    pending_request: Option<HostRequest>,
    pending_response: Option<HostResponse>,
}

impl Ctx {
    /// Guarda la petición antes de despachar el hook. Uso interno de
    /// `screens/misc.rs` (mismo crate tras la inclusión por `#[path]`).
    pub(crate) fn set_pending_request(&mut self, request: HostRequest);

    /// Consume y devuelve la respuesta pendiente. Tras la primera llamada
    /// devuelve `None` (se hace `take`, no `clone`).
    pub(crate) fn take_host_response(&mut self) -> Option<HostResponse>;
}

impl wprs_sdk::PluginHost for Ctx {
    fn host_request(&mut self) -> wprs_sdk::HostRequest {
        self.pending_request.clone().unwrap_or_default()
    }

    fn host_set_response(&mut self, response: wprs_sdk::HostResponse) {
        // Valida rango/redirect/location/content_type y aplica "la primera gana".
        if self.pending_response.is_none() && valid_response(&response) {
            self.pending_response = Some(response);
        }
    }
}
```

- Inicializar ambos campos a `None` en **los dos** constructores de `Ctx` (junto
  a los `pending_redirect: None` existentes).
- `valid_response` es un helper privado (status `200..=599`; `Redirect` exige
  `300..=399` y `location` no vacía; `Bytes` exige `content_type` no vacío).
- `HostRequest` se clona una vez por request (barato y acotado al formulario).

### 6. Despacho en `admin_post`

Ubicación: `crates/wprs-admin/src/screens/misc.rs` (compilado dentro de
`wprs-runtime`). Cambios mínimos y quirúrgicos:

1. **Conservar** todos los pre-checks actuales: `db_upgraded`, `send_origin_headers`,
   `require_unhooked` para `nocache_headers`, `admin_init`, `wp_die_handler` y
   `sanitize_text_field`, el intercept de `legacy-widget-preview`/`page`, el
   parseo de `application/x-www-form-urlencoded` y el cálculo de `action`/`empty`/
   `hook`.
2. Construir y guardar la petición **antes** de despachar:
   ```rust
   ctx.set_pending_request(wprs_sdk::HostRequest {
       method: ctx.method.clone(),
       query: get.clone(),
       post: post.clone(),
   });
   ```
3. Sustituir **solo** `require_unhooked(ctx, &hook)?` (la línea del hook de
   acción) por:
   ```rust
   let hooked = ctx.hooks().has(&hook, None, None).to_bool();
   if hooked {
       wprs_sdk::hooks::do_action_dynamic(ctx, &hook, &[]);
   }
   ```
   Los demás `require_unhooked` **no se tocan**.
4. Consumir la respuesta y devolverla antes de los fallbacks:
   ```rust
   if let Some(response) = ctx.take_host_response() {
       return materialize(ctx, response, origin_headers);
   }
   ```
5. Si no hay respuesta pendiente, ejecutar el comportamiento actual **sin
   cambios**: `empty` → 200 con cuerpo vacío y cabeceras de origen; no vacío →
   `access_denied` con 400.
6. `materialize` mapea a `wprs_feeds::Response`:
   - `Html` → `status`, `Content-Type: text/html; charset={blog_charset}`,
     `body.into_bytes()`.
   - `Bytes` → `status`, `Content-Type: {content_type}`, `body`.
   - `Redirect` → `status`, `Location: {location}`, cuerpo vacío.
   - Anteponer `origin_headers` igual que hacen hoy todas las respuestas de
     `admin_post`.

## Behaviour

### Selección del hook

Idéntica a la actual, sin cambios:

- `ctx.current_user == 0` + `empty` → `admin_post_nopriv`.
- `ctx.current_user == 0` + acción → `admin_post_nopriv_<action>`.
- `ctx.current_user != 0` + `empty` → `admin_post`.
- `ctx.current_user != 0` + acción → `admin_post_<action>`.

El handler recibe la petición vía `host_request()`; no se pasan argumentos al
hook (`do_action_dynamic(ctx, &hook, &[])`).

### Semántica de respuesta

- `host_set_response` **no** corta el dispatch: todos los callbacks de la acción
  se ejecutan en orden de prioridad.
- La primera respuesta válida gana; las posteriores se descartan.
- Sin respuesta encolada por ningún callback, se aplica el fallback actual.
- La respuesta se consume una sola vez (`take`); un segundo `take` devuelve
  `None`.

### Compatibilidad y alcance

- **Sin callbacks:** comportamiento byte a byte igual al actual. Acción vacía →
  200 vacío; acción desconocida → 400. Nunca 501 por este camino.
- **Con callbacks:** antes se devolvía `unsupported` (501); ahora se despacha y
  se propaga la respuesta del plugin.
- **Otros hooks protegidos:** `nocache_headers`, `admin_init`, `wp_die_handler`
  y `sanitize_text_field` siguen pasando por `require_unhooked`; registrar
  callbacks en ellos sigue devolviendo el error actual.
- **GET:** no se altera el flujo de `index.rs` ni el render de front-end. Un GET
  a `admin-post.php` sigue calculando el mismo hook (paridad WP); si un plugin
  lo registra, puede responder. Un GET a cualquier otra ruta no se toca.
- **Aislamiento:** `pending_request`/`pending_response` viven en el `Ctx` de cada
  request. No se guardan en `ExtensionRegistry` ni en `SharedStateMap`.
- **Sin pánicos:** el core no llama a `unwrap()`/`expect()`/`panic!()` en este
  camino; un callback de plugin que entre en pánico sigue siendo responsabilidad
  del plugin y queda fuera del contrato.

## Scenarios (BDD)

### Escenario 1 — Hook despachado y 200 propagado

**Given** un plugin que registra `add_action_dynamic("admin_post_nopriv_contacto", …)`,
**And** el callback llama a `host_set_response(HostResponse::Html { status: 200, body: "ok".into() })`,
**When** un visitante anónimo hace POST a `/wp-admin/admin-post.php` con
`action=contacto`, `Content-Type: application/x-www-form-urlencoded`,
**Then** el callback se ejecuta una vez,
**And** el endpoint responde **200**, `Content-Type: text/html; charset=…` y cuerpo `ok`,
**And** las cabeceras de origen actuales se preservan.

### Escenario 2 — 400 propagado

**Given** el mismo hook,
**When** el callback encola `Html { status: 400, body: "invalid" }`,
**Then** el endpoint responde **400** con cuerpo `invalid`,
**And** no se ejecuta el fallback de `access_denied`.

### Escenario 3 — 403 propagado

**Given** el mismo hook,
**When** el callback encola `Html { status: 403, body: "forbidden" }`,
**Then** el endpoint responde **403** con cuerpo `forbidden`,
**And** no se escribe en `wp_options` ni se altera `ctx.current_user`.

### Escenario 4 — 502 propagado con `Bytes`

**Given** el mismo hook,
**When** el callback encola
`Bytes { status: 502, content_type: "text/plain", body: b"bad gateway".to_vec() }`,
**Then** el endpoint responde **502**, `Content-Type: text/plain` y cuerpo
`bad gateway`.

### Escenario 5 — Redirección 303

**Given** el mismo hook,
**When** el callback encola `Redirect { status: 303, location: "/gracias/".into() }`,
**Then** el endpoint responde **303** con `Location: /gracias/` y cuerpo vacío.

### Escenario 6 — Sin callback, acción vacía = comportamiento previo

**Given** ningún plugin registra `admin_post_nopriv` ni `admin_post`,
**When** se hace GET/POST a `/wp-admin/admin-post.php` sin `action`,
**Then** la respuesta es **200** con cuerpo vacío y cabeceras de origen,
**And** no se ejecuta ningún hook de acción.

### Escenario 7 — Sin callback, acción desconocida = comportamiento previo

**Given** ningún plugin registra el hook para `action=desconocida`,
**When** se hace POST a `/wp-admin/admin-post.php` con `action=desconocida`,
**Then** la respuesta es **400** con la página `access_denied` actual,
**And** no aparece un 501 nuevo por este camino.

### Escenario 8 — Primera respuesta gana

**Given** dos callbacks registrados en `admin_post_nopriv_contacto` con la misma
prioridad (orden estable de inserción),
**When** el primero encola 200 y el segundo encola 500,
**Then** el endpoint responde **200**,
**And** la respuesta del segundo callback se descarta sin error.

### Escenario 9 — Callback sin respuesta = fallback

**Given** un callback registrado que no llama a `host_set_response`,
**When** llega un POST con `action=contacto`,
**Then** el endpoint aplica el fallback actual (400 `access_denied`),
**And** no se inventa una respuesta 200 vacía.

### Escenario 10 — Aislamiento entre requests

**Given** dos requests secuenciales con sendos `Ctx` independientes,
**When** el primero encola 200 y el segundo no encola nada,
**Then** `take_host_response()` del primero devuelve `Some(200)` una sola vez y
luego `None`,
**And** el segundo devuelve `None` (no hereda la respuesta del primero),
**And** `host_request()` del segundo refleja solo sus propios `method`/`query`/`post`.

### Escenario 11 — GET no afectado

**Given** el core con este cambio,
**When** se hace GET a `/` y a una página pública cualquiera,
**Then** la respuesta es idéntica a la del core sin el cambio (mismo status,
cabeceras y cuerpo),
**And** `index.rs` no consulta `take_host_response()`.

### Escenario 12 — Selección anónimo vs autenticado

**Given** `current_user = 0`,
**When** llega `action=contacto`,
**Then** se despacha `admin_post_nopriv_contacto` y **no** `admin_post_contacto`.

**Given** `current_user != 0`, **Then** se despacha `admin_post_contacto` y **no**
el `nopriv`.

### Escenario 13 — Lectura de la petición

**Given** un POST form-encoded con `name=Ana&email=ana@example.com`,
**When** el callback llama a `host_request()`,
**Then** `is_post()` es `true`, `post_param("name")` es `Some("Ana")`,
`param("email")` es `Some("ana@example.com")`,
**And** un parámetro ausente devuelve `None`,
**And** un parámetro presente solo en query se resuelve vía `param` (fallback).

### Escenario 14 — Respuesta inválida ignorada

**Given** un callback que encola `Html { status: 99, … }`,
**Then** no se fija respuesta y se aplica el fallback,
**And** lo mismo para `Redirect { status: 200, … }` o `location` vacía.

### Escenario 15 — Guard de otros hooks intacto

**Given** un plugin registra un callback en `sanitize_text_field`,
**When** se hace POST a `/wp-admin/admin-post.php`,
**Then** se mantiene el comportamiento actual (`unsupported`),
**And** queda demostrado que la retirada de `require_unhooked` se limita al hook
de acción `admin_post[_nopriv][_<action>]`.

## Risks / Follow-ups

- **REST público para plugins.** Este puente cubre el caso formulario HTML. La
  solución a largo plazo es exponer `register_rest_route` a plugins con una
  abstracción propia (hoy `wprs-rest` no depende de `wprs-sdk` y su registro es
  interno). Hacerlo evitaría `admin_init` en cada POST y daría respuestas JSON
  nativas.
- **Matrix C-S `txnId`/`PUT`.** El consumidor (`plugin-contact-form`) mantiene
  `POST …/send/m.room.message` sin `txnId` por consistencia con la spec
  `plugin-integrations`. Si el homeserver real exige
  `PUT …/send/{eventType}/{txnId}`, es un follow-up acotado del plugin, no de
  este delta de core.
- **Coste de `admin_init`.** Cada POST público ejecuta el bootstrap de admin.
  Aceptable para un formulario de contacto; si el tráfico crece, migrar a la API
  REST anterior.
- **Límite de cuerpo.** `HostResponse` no limita el tamaño. Añadir un tope
  (p. ej. 1 MiB) en `host_set_response` antes de exponer la API a plugins de
  terceros.
- **Cabeceras y cuerpo crudo.** `HostRequest` no expone cabeceras ni multipart;
  si un futuro caso lo necesita, ampliar el struct (aditivo, con defaults).
- **Superficie de confianza.** Solo plugins compilados en el binario pueden
  registrar estos hooks; no hay carga dinámica. Es el mismo modelo que el resto
  del SDK.
- **Doble compilación de `screens/`.** `misc.rs` se compila dentro de
  `wprs-runtime` vía `#[path]`; los helpers de `Ctx` deben seguir siendo
  crate-visibles (`pub(crate)`) y no depender de `wprs-admin` como crate.
- **Rate limiting / abuso.** El core no limita intentos; el plugin debe usar
  nonce y, opcionalmente, el `SecurityGate` existente.

## Acceptance

Comandos de verificación (desde la raíz del repo):

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

Criterios:

- [ ] `HostRequest`/`HostResponse` existen en `wprs_sdk::extensions`, se
      re-exportan en `wprs_sdk` y `wprs_sdk::prelude`.
- [ ] `PluginHost::host_request`/`host_set_response` tienen default no-op; los
      `impl PluginHost` existentes compilan **sin edits**.
- [ ] `Ctx` tiene `pending_request`/`pending_response` por request, inicializados
      a `None`, y `take_host_response()` consume una sola vez.
- [ ] `admin_post[_nopriv]_<action>` se despacha cuando hay callbacks; sin
      callbacks el comportamiento es el actual.
- [ ] `require_unhooked` sigue vigente para `nocache_headers`, `admin_init`,
      `wp_die_handler` y `sanitize_text_field`.
- [ ] Los escenarios 1–15 tienen test.
- [ ] **Prohibido editar suites existentes**: solo se añaden tests nuevos (en
      `crates/wprs-admin/src/screens/misc.rs` bajo `#[cfg(test)]` o en
      `crates/wprs-runtime/tests/`). Ninguna suite previa cambia de expectativa.
- [ ] Sin `unwrap()`/`expect()`/`panic!()` en código de producción.
- [ ] `cargo clippy` sin warnings nuevos y `cargo fmt --check` limpio.

## Out of scope

- Exposición pública de `register_rest_route` (follow-up).
- Cabeceras, cookies, multipart, uploads o cuerpo crudo en `HostRequest`.
- Streaming de respuestas o bodies > 1 MiB.
- Sustituir `admin-post.php` por un endpoint nuevo de front-end.
- Cambios en `index.rs` o en el orden de los entry points.
- Rate limiting o captcha en el core.
