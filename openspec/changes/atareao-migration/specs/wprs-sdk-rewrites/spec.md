# Spec: wprs-sdk Rewrite Rules API for Plugins

## Module
`crates/wprs-sdk/src/extensions.rs` + `crates/wprs-query/src/rewrite/functions.rs` + `crates/wprs-runtime/src/lib.rs`

## Contracts

### ExtensionContext (wprs-sdk)
```rust
// En wprs_sdk::ExtensionContext trait
fn register_rewrite_rule(
    &mut self,
    regex: &str,
    query: &str,
    after: &str,  // "bottom" | "top"
) -> HookHandle;

fn register_rewrite_tag(
    &mut self,
    tag: &str,      // "%tag%"
    regex: &str,    // "([^/]+)"
    query: &str,    // "tag="
) -> HookHandle;

fn register_permastruct(
    &mut self,
    name: &str,
    structure: &str,
    with_front: bool,
    ep_mask: u32,
) -> HookHandle;
```

### RewriteExtras (wprs-query) — expuesto mutably a plugins
```rust
// En wprs_query::rewrite::RewriteExtras (ya existe, hacerlo público)
pub struct RewriteExtras {
    pub extra_rules: Vec<(String, String)>,
    pub extra_rules_top: Vec<(String, String)>,
    pub non_wp_rules: Vec<(String, String)>,
    pub endpoints: Vec<(i64, String, Value)>,
}
```

### Plugin Load Context (wprs-runtime)
```rust
// En Ctx o nuevo trait PluginLoadContext
fn rewrite_extras(&mut self) -> &mut RewriteExtras;
```

## Scenarios (BDD)

### Scenario 1: Plugin registra rewrite rule custom
**Given** un plugin Rust activo implementando `Plugin::load(cx)`
**When** llama `cx.register_rewrite_rule(r"^tutorial/([^/]+)/(\d+)/?$", "index.php?capitulo=$matches[2]&tutorial_slug=$matches[1]", "top")`
**Then** la regla se añade a `RewriteExtras.extra_rules_top`
**And** la regla coincide antes que las reglas core de WordPress
**And** una request a `/tutorial/mi-tutorial/5/` matchea y produce query vars `capitulo=5&tutorial_slug=mi-tutorial`

### Scenario 2: Plugin registra rewrite tag
**Given** un plugin activo
**When** llama `cx.register_rewrite_tag("%tutorial_slug%", "([^/]+)", "")`
**Then** el tag `%tutorial_slug%` está disponible en permastructs
**And** `add_permastruct("capitulo", "tutorial/%tutorial_slug%", ...)` resuelve correctamente

### Scenario 3: Plugin registra permastruct
**Given** un plugin activo
**When** llama `cx.register_permastruct("mi_cpt", "micpt/%year%/%postname%", true, 1)`
**Then** el permastruct se registra en `$wp_rewrite` con `with_front=true`, `ep_mask=1`
**And** `get_permalink($post)` genera URL correcta

### Scenario 4: Múltiples plugins registran rules sin colisión
**Given** plugin A registra rule `^foo/(\d+)$` → `index.php?post_type=foo&id=$matches[1]`
**And** plugin B registra rule `^bar/(\d+)$` → `index.php?post_type=bar&id=$matches[1]`
**When** request `/foo/123/`
**Then** matchea rule de plugin A
**When** request `/bar/456/`
**Then** matchea rule de plugin B

### Scenario 5: Rewrite rule con prioridad "bottom" vs "top"
**Given** core tiene rule `^(.+?)/?$` → `index.php?pagename=$matches[1]` (bottom)
**And** plugin registra `^custom/(\d+)$` → `index.php?post_type=custom&id=$matches[1]` con `after="top"`
**When** request `/custom/789/`
**Then** matchea rule del plugin (top priority)
**When** request `/pagina-normal/`
**Then** matchea rule core (bottom)

## Error Cases

### Invalid regex
**Given** plugin llama `register_rewrite_rule("[invalid", "query", "bottom")`
**Then** retorna `HookHandle` con error logged, no panics

### Empty regex/query
**Given** plugin llama `register_rewrite_rule("", "", "bottom")`
**Then** ignora silenciosamente (no-op)

### Duplicate registration
**Given** plugin registra misma regex dos veces
**Then** segunda sobrescribe primera (comportamiento WordPress `add_rewrite_rule`)

## Non-Goals
- No modificar `WP_Rewrite` class PHP-compat completa
- No exponer `flush_rules()` a plugins (solo core)
- No soportar array `$query` (solo string, como WP `add_rewrite_rule`)
