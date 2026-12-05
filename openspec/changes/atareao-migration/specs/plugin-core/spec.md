# Spec: atareao-functionality Plugin Core

## Module
`wp-content/plugins/atareao-functionality/src/` — Crate Rust completo

## Contracts

### Plugin Meta
```rust
// En lib.rs
pub struct AtareaoFunctionalityPlugin;

impl<C: AtareaoContext + 'static> Plugin<C> for AtareaoFunctionalityPlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta::new("atareao-functionality", "Atareao Functionality", "2.0.0")
            .with_file("atareao-functionality/atareao-functionality.php")
            .with_author("Lorenzo")
            .with_description("CPTs, rewrites, meta boxes, REST fields, integrations for atareao.es")
            .with_text_domain("atareao-functionality")
    }
    fn load(&self, cx: &mut C) {
        cpts::register(cx);
        rewrites::register(cx);
        meta_boxes::register(cx);
        rest_fields::register(cx);
        shortcodes::register(cx);
        admin_pages::register(cx);
    }
}
```

### Context Trait
```rust
// En lib.rs
pub trait AtareaoContext: WprsCfContext + WprsSecurityContext + PluginHost {
    fn atareao_shared_state(&self) -> &SharedStateMap;
}
impl<C: WprsCfContext + WprsSecurityContext + PluginHost> AtareaoContext for C {}
```

### 5 CPTs Registration

S0 sustituye el registro imperativo por la superficie declarativa
`Plugin::post_types() -> Vec<PostTypeDef>`; el core instala las definiciones una
vez en boot. Los valores efectivos de S1 (`src/cpts.rs`) son:

| CPT | `label` | `rest_base` | `capability_type` | `has_archive` | `rewrite_slug`* | `supports` |
|---|---|---|---|---|---|---|
| `tutorial` | Tutorial | `tutorial` | `("post", "posts")` | `true` | `tutorial` | `title`, `editor`, `author`, `thumbnail`, `excerpt`, `comments`, `revisions`, `custom-fields` |
| `capitulo` | Capítulo | `capitulo` | `("post", "posts")` | `false` | `tutorial/%tutorial_slug%` | los anteriores + `page-attributes` |
| `aplicacion` | Aplicación | `aplicacion` | `("post", "posts")` | `true` | `aplicacion` | los anteriores |
| `podcast` | Podcast | `podcast` | `("post", "posts")` | `true` | `podcast` | los anteriores |
| `software` | Software | `software` | `("post", "posts")` | `true` | `software` | los anteriores |

Común a los cinco: `public = true`, `publicly_queryable = true`,
`show_in_rest = true`, `exclude_from_search = false`, `hierarchical = false` y
`query_var = <name>`.

\* `rewrite_slug` es metadato del modelo: S0 no genera URLs con él (ver
*Archive slugs* en §Rewrite Rules).

- **`rest_base` singular**: el legacy no declara `rest_base`, de modo que
  WordPress usa el nombre del CPT. Scenario 1 espera `/wp/v2/tutorial`, no
  `/wp/v2/tutorials`.
- **`capability_type` `("post", "posts")`**: el legacy registra con
  `'capability_type' => 'post'`. Nota para S2: `map_meta_cap` está hoy
  hardcodeado a `true` en S0 y debe revisarse para igualar al legacy, donde
  solo `tutorial` lo activa.
- **`has_archive` es booleano** y no codifica el slug del archivo; los archivos
  y permalinks se registran en S2.
- Descripciones, `menu_position`, `menu_icon` y labels plurales del legacy no
  existen en `PostTypeDef` y no forman parte de S1.

### Rewrite Rules + Redirects
```rust
// En rewrites.rs
pub fn register<C: AtareaoContext>(cx: &mut C) {
    // Rewrite tags para permastruct capítulo
    cx.register_rewrite_tag("%tutorial_slug%", "([^/]+)", "tutorial_slug=");
    
    // Rewrite rules custom (requiere wprs-sdk API)
    cx.register_rewrite_rule(
        r"^tutorial/([^/]+)/(\d+)/?$",
        "index.php?capitulo=$matches[2]&tutorial_slug=$matches[1]",
        "top"
    );
    cx.register_rewrite_rule(
        r"^podcast/temporada/(\d+)/?$",
        "index.php?post_type=podcast&season=$matches[1]",
        "top"
    );
    
    // Template redirects (hook TEMPLATE_REDIRECT)
    add_action(cx, TEMPLATE_REDIRECT, 10, redirect_chapter_by_number);
    add_action(cx, TEMPLATE_REDIRECT, 10, redirect_podcast_by_number);
    
    // Permalink filter para %tutorial_slug%
    add_filter(cx, POST_TYPE_LINK, 10, capitulo_permalink);
}
```

#### Archive slugs

`PostTypeDef::has_archive` es un `bool` y no codifica el slug del archivo. S1 no generaba URLs con `rewrite_slug`, así que tras S1 no existían `/tutoriales/` ni `/aplicaciones/`.

**S2.0 (core, ver `wprs-permalinks`) añade al modelo** `archive_slug: Option<String>` y `map_meta_cap: bool`, y genera archivos, singles y links de archivo desde el registro. **S2.1 (plugin, ver `plugin-rewrites`) sólo declara** `archive_slug = "tutoriales"` / `"aplicaciones"` y `map_meta_cap = true` únicamente en `tutorial`; además registra el tag `%tutorial_slug%`, el permastruct de capítulo, las reglas de número/temporada y los redirects 301.

Esta sección supersede la nota de S1 ("no se modifica `PostTypeDef`"): la auditoría de S2 demostró que el archivo con slug distinto del single no es expresable con el modelo de S0/S1, y que `get_post_type_archive_link` rechazaba los archivos de CPT.

### Meta Boxes (Admin)
```rust
// En meta_boxes.rs
pub fn register<C: AtareaoContext>(cx: &mut C) {
    // Podcast meta box
    register_meta_box(cx, MetaBoxRegistration {
        id: "atareao_podcast_meta",
        title: "Datos del Episodio Podcast",
        post_types: vec!["podcast".into()],
        context: "normal".into(),
        render: Arc::new(|cx, post| render_podcast_meta_box(cx, post)),
        save_post: Some(Arc::new(|cx, post_id, data| save_podcast_meta(cx, post_id, data))),
    });
    
    // SEO meta box (todos los CPTs + post + page)
    register_meta_box(cx, MetaBoxRegistration {
        id: "atareao_seo_meta",
        title: "SEO Atareao",
        post_types: vec![], // empty = all
        context: "normal".into(),
        render: Arc::new(|cx, post| render_seo_meta_box(cx, post)),
        save_post: Some(Arc::new(|cx, post_id, data| save_seo_meta(cx, post_id, data))),
    });
    
    // Tools meta box (page contact)
    register_meta_box(cx, MetaBoxRegistration {
        id: "atareao_tools_meta",
        title: "Configuración Herramienta",
        post_types: vec!["page".into()],
        context: "side".into(),
        render: Arc::new(|cx, post| render_tools_meta_box(cx, post)),
        save_post: Some(Arc::new(|cx, post_id, data| save_tools_meta(cx, post_id, data))),
    });
}
```

### REST Fields Custom
```rust
// En rest_fields.rs
pub fn register<C: AtareaoContext>(cx: &mut C) {
    // Campos podcast en REST
    register_rest_post_field(cx, RestPostFieldRegistration {
        field_name: "podcast_meta".into(),
        post_types: vec!["podcast".into()],
        get_callback: Arc::new(|cx, post_id, _| get_podcast_meta(cx, post_id)),
        update_callback: Some(Arc::new(|cx, post_id, _, val| update_podcast_meta(cx, post_id, val))),
    });
    
    // Campos SEO
    register_rest_post_field(cx, RestPostFieldRegistration {
        field_name: "atareao_seo".into(),
        post_types: vec![], // all
        get_callback: Arc::new(|cx, post_id, _| get_seo_meta(cx, post_id)),
        update_callback: Some(Arc::new(|cx, post_id, _, val| update_seo_meta(cx, post_id, val))),
    });
    
    // Block Bindings sources para campos custom
    register_block_bindings_source(cx, BlockBindingSource {
        name: "atareao/podcast".into(),
        label: "Atareao Podcast Fields".into(),
        get_value: Arc::new(|cx, args, block_ctx, attr| resolve_podcast_binding(cx, args, block_ctx, attr)),
    });
    register_block_bindings_source(cx, BlockBindingSource {
        name: "atareao/seo".into(),
        label: "Atareao SEO Fields".into(),
        get_value: Arc::new(|cx, args, block_ctx, attr| resolve_seo_binding(cx, args, block_ctx, attr)),
    });
}
```

## Scenarios (BDD)

### Scenario 1: CPTs registrados y accesibles via REST
**Given** plugin activo
**When** `GET /wp/v2/types`
**Then** response incluye `tutorial`, `capitulo`, `aplicacion`, `podcast`, `software`
**And** cada tipo tiene `rest_base` correcto
**When** `GET /wp/v2/tutorial`
**Then** lista tutoriales con paginación
**When** `POST /wp/v2/tutorial` con auth + JSON válido
**Then** status 201, tutorial creado

### Scenario 2: Rewrite rule capítulo por número
**Given** tutorial "linux-basico" (ID 42) con capítulo 3 (ID 100, meta `tutorial-id=42`, `numero-capitulo=3`)
**When** `GET /tutorial/linux-basico/3/`
**Then** status 301
**And** `Location` header = `/tutorial/linux-basico/capitulo-3/` (permalink real)

### Scenario 3: Rewrite rule podcast por temporada
**Given** 5 episodios podcast con `season=2`
**When** `GET /podcast/temporada/2/`
**Then** status 200
**And** Archive template renderiza solo esos 5 episodios
**And** Query var `season=2` disponible

### Scenario 4: Redirect podcast por número
**Given** episodio podcast número 42 (meta `number=42`, ID 200)
**When** `GET /podcast/42/`
**Then** status 301
**And** `Location` = permalink real del episodio

### Scenario 5: Meta box podcast guarda datos
**Given** usuario edita episodio podcast
**When** completa campos: `mp3-url`, `duration`, `season`, `number`, `guid`
**And** hace clic "Actualizar"
**Then** meta guardada en `wp_postmeta`
**And** `GET /wp/v2/podcast/200` incluye `podcast_meta` con todos los campos

### Scenario 6: Meta box SEO en todos los CPTs
**Given** usuario edita cualquier post/CPT
**When** completa `meta_title`, `meta_description`, `canonical_url`, `noindex`, `nofollow`
**And** guarda
**Then** meta guardada
**And** Frontend renderiza `<title>`, `<meta name="description">`, `<link rel="canonical">` correctos

### Scenario 7: Block Bindings podcast funciona en editor
**Given** editor de bloques, episodio podcast abierto
**When** usuario añade bloque "Post Title" y selecciona binding `atareao/podcast` → `duration`
**Then** bloque muestra duración del episodio
**When** usuario cambia duración en meta box y guarda
**Then** binding actualiza valor en editor (tras refresh)

### Scenario 8: Permalink capítulo resuelve %tutorial_slug%
**Given** capítulo con `tutorial-id=42` (tutorial slug "linux-basico")
**When** `get_permalink($capitulo_id)`
**Then** retorna `/tutorial/linux-basico/capitulo-3/`

## Error Cases

### CPT registration duplicate
**Given** plugin se carga dos veces (hot reload)
**Then** `register_post_type` idempotente, no duplica

### Rewrite rule regex inválida
**Given** bug en regex patrón
**Then** error logged, rule ignorada, sitio no rompe

### Meta box save sin permisos
**Given** usuario sin `edit_post` capability
**When** POST a save_post
**Then** meta no guardada, error silencioso (WP standard)

## Non-Goals
- No Taxonomías custom (usar categorías/tags estándar)
- No Customizer settings (todo en meta boxes + theme.json)
- No Widgets PHP (block widgets via patterns)
