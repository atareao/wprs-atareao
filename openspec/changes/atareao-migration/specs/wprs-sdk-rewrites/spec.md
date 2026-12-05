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
);

fn register_rewrite_tag(
    &mut self,
    tag: &str,      // "%tag%"
    regex: &str,    // "([^/]+)"
    query: &str,    // "tag="
);

fn register_permastruct(
    &mut self,
    name: &str,
    structure: &str,
    with_front: bool,
    ep_mask: u32,
);
```

### RewriteExtras (wprs-query) — expuesto mutably a plugins
```rust
// wprs_query::rewrite_functions::RewriteExtras. Fusionado por Rewrite::load.
pub struct RewriteExtras {
    pub extra_rules: Vec<(String, String)>,      // after="bottom"
    pub extra_rules_top: Vec<(String, String)>,  // after="top"
    pub non_wp_rules: Vec<(String, String)>,
    pub endpoints: Vec<(i64, String, Value)>,
    pub permastructs: Vec<(String, String, bool, u32)>,
    pub tags: Vec<(String, String, String)>,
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

### Regex inválida
**Given** un plugin llama `register_rewrite_rule("[invalid", "index.php?p=1", "bottom")`
**Then** la regla se registra sin validar (igual que `add_rewrite_rule` de WordPress)
**And** el matcher no puede compilarla y la regla nunca coincide; no hay panic ni error de arranque

### Regex vacía
**Given** un plugin llama `register_rewrite_rule("", "index.php?p=1", "bottom")`
**Then** se registra tal cual; el matcher la interpreta como comodín y matchea cualquier path
**And** la responsabilidad de no registrarla es del plugin (documentado en `plugin-rewrites`)

### Tag malformado
**Given** un plugin llama `register_rewrite_tag("tutorial_slug", "([^/]+)", "tutorial_slug=")` (sin `%`)
**Then** no se registra nada y no hay panic (mismo retorno silencioso que `add_rewrite_tag`)

### Duplicate registration
**Given** plugin registra misma regex dos veces
**Then** segunda sobrescribe primera (comportamiento WordPress `add_rewrite_rule`)

## Non-Goals
- No modificar `WP_Rewrite` class PHP-compat completa
- No exponer `flush_rules()` a plugins (solo core)
- No soportar array `$query` (solo string, como WP `add_rewrite_rule`)

---

## Nota S2.0 — dependencias de la API

`register_permastruct` y `get_permalink($post)` no eran suficientes para generar URLs de CPT: hasta S2.0, `wprs-feeds::permalinks::get_post_permalink` ignoraba los permastructs y `get_post_type_archive_link` rechazaba los archivos de CPT. Las reglas `top` de plugin sí funcionaban desde S0. Ver `wprs-permalinks`.

El escenario 1 se ajusta al contrato real: la regla del plugin del sitio usa query vars propias (`chapter`, `tutorial_slug`) en lugar de `capitulo`, para no interferir con la resolución de `post_type` del core.
