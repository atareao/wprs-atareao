---
# Spec: PluginHost — redirects y consultas de posts (S2.0)

## Module
`crates/wprs-sdk/src/extensions.rs` · `crates/wprs-runtime/src/lib.rs` · `crates/wprs-runtime/src/entry_points/index.rs` · `crates/wprs-runtime/src/ctx/theme.rs` · `crates/wprs-theme/src/lib.rs` · `crates/wprs-theme/src/canonical.rs`

## Problema
`wprs-theme::template_redirect` ejecuta `do_action("template_redirect")` y descarta cualquier valor devuelto por los callbacks de plugin, y `PluginHost` no expone ni redirección ni consulta de posts. Por tanto un plugin no puede implementar `/tutorial/<slug>/<n>/ → 301`, ni resolver un capítulo por meta.

## Contracts

### wprs-sdk
```rust
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HostPostQuery {
    pub post_type: String,
    pub slug: Option<String>,
    pub meta_key: Option<String>,
    pub meta_value: Option<String>,
    pub post_parent: Option<i64>,
    /// `0` equivale a `1`.
    pub limit: usize,
}

pub trait PluginHost: ExtensionContext + HookContext + OptionsContext + OptionsWriteContext + Sized {
    // … métodos existentes …
    /// Termina la petición con `status` (300..=399) hacia `url`.
    fn host_redirect(&mut self, _url: &str, _status: u16) {}
    /// Posts publicados que cumplen el filtro, con su permalink.
    fn host_query_posts(&mut self, _query: &HostPostQuery) -> Vec<HostPostSummary> { Vec::new() }
}
```

### wprs-theme
```rust
pub trait ThemeContext: /* bounds existentes */ {
    /// Redirect pendiente de un plugin (`Location`, status); `None` por defecto.
    fn take_pending_redirect(&mut self) -> Option<(Vec<u8>, u16)> { None }
}
```

### wprs-runtime
- `Ctx` gana `pending_redirect: Option<(Vec<u8>, u16)>`.
- `host_redirect` sólo lo fija si `url` no está vacía y `status ∈ 300..=399`; si ya hay uno, la primera llamada gana.
- `host_query_posts` ejecuta `WpQuery` con `post_type`, `name` (slug), `meta_key`, `meta_value`, `post_parent`, `posts_per_page = max(1, limit)`, `post_status = "publish"`, orden `menu_order ASC, ID ASC`; `HostPostSummary.url` = `wprs_feeds::permalinks::get_post_permalink`.
- `entry_points::index`: tras `wp.parse_request(...)` y antes de la query principal, consume el redirect pendiente y devuelve su `Response`.
- `wprs_theme::template_redirect`: tras `do_action("template_redirect")` y antes de `redirect_canonical`, consume el redirect pendiente y devuelve su `Response`.
- `wprs_theme::canonical` gana `redirect_response_status(ctx, main, target, status)`; `redirect_response` (301) delega en ella. Ambas aplican `wp_redirect` y `wp_redirect_status`, las defensas existentes contra `\r`, `\n`, NUL y `sanitize_redirect_keeps`; el body va vacío.

## Behavioral requirements
- **R1**: un plugin puede redirigir desde `request`, `parse_request` o `template_redirect`; si lo hace antes de la query principal, la query no se ejecuta.
- **R2**: `status` fuera de `300..=399` o `url` vacía es no-op y la petición continúa.
- **R3**: dos redirects en la misma petición: gana el primero.
- **R4**: se aplican `wp_redirect` y `wp_redirect_status` con la política del core: el status puede cambiarse, pero un `wp_redirect` que altere la `Location` se rechaza con error de sanitización (igual que `redirect_canonical` hoy), no se sirve.
- **R5**: `host_query_posts` nunca devuelve borradores, privados ni posts de otro tipo.
- **R6**: las tres firmas nuevas tienen default, de modo que `Ctx` mock de los tests del SDK compila sin cambios.

## Scenarios (BDD)
1. **301 desde `request`**: Given un plugin que en `request` resuelve `chapter=3` y llama `host_redirect("/tutorial/linux-basico/capitulo-3/", 301)`; When `GET /tutorial/linux-basico/3/`; Then status 301, `Location` correcto, body vacío y `query_posts` no se ejecuta.
2. **301 desde `template_redirect`**: When el plugin redirige en `template_redirect`; Then status 301 y `redirect_canonical` no lo sobrescribe.
3. **Status inválido**: Given `host_redirect(url, 200)`; Then la petición sigue su curso normal.
4. **Location insegura**: Given una URL con `\n`; Then se descarta el redirect y la petición continúa (sin header injection).
5. **Consulta por meta**: Given capítulo ID 100 con `numero-capitulo=3` y `tutorial-id=42`; When `host_query_posts(HostPostQuery { post_type: "capitulo", meta_key: Some("numero-capitulo"), meta_value: Some("3"), .. })`; Then devuelve 1 resumen con el permalink del capítulo.
6. **Consulta por slug**: Given tutorial ID 42 con `post_name = "linux-basico"`; When `slug: Some("linux-basico")`; Then devuelve ese tutorial.
7. **Borrador excluido**: Given un capítulo `draft`; Then no aparece en el resultado.

## Error Cases
- URL vacía o status fuera de rango → no-op, sin panic.
- Post type no registrado → vector vacío.

## Non-Goals
- `wp_safe_redirect` y allow-list de hosts (el plugin construye URLs con `home_url`).
- Headers arbitrarios o `status_header` desde plugins.
- Consultas por taxonomía en `HostPostQuery`.
---
