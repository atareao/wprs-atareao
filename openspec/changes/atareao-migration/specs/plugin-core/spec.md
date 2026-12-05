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
```rust
// En cpts.rs
pub fn register<C: AtareaoContext>(cx: &mut C) {
    // Tutorial
    register_post_type(cx, "tutorial", PostTypeArgs {
        labels: tutorial_labels(),
        description: Some("Tutoriales sobre Linux, Open Source y tecnología."),
        public: true,
        publicly_queryable: true,
        show_ui: true,
        show_in_menu: true,
        rewrite: Some(RewriteArgs { slug: "tutorial", with_front: false }),
        has_archive: Some("tutoriales"),
        menu_position: 5,
        menu_icon: "dashicons-book-alt",
        supports: vec!["title", "editor", "author", "thumbnail", "excerpt", "comments", "revisions", "custom-fields"],
        show_in_rest: true,
    });

    // Capítulo (hierárquico bajo tutorial via meta tutorial-id)
    register_post_type(cx, "capitulo", PostTypeArgs {
        labels: capitulo_labels(),
        rewrite: Some(RewriteArgs { slug: "tutorial/%tutorial_slug%", with_front: false }),
        has_archive: false,
        menu_position: 6,
        menu_icon: "dashicons-media-document",
        supports: vec!["title", "editor", "author", "thumbnail", "excerpt", "comments", "revisions", "custom-fields", "page-attributes"],
        show_in_rest: true,
    });

    // Aplicación
    register_post_type(cx, "aplicacion", PostTypeArgs {
        labels: aplicacion_labels(),
        description: Some("Aplicaciones para Linux, Open Source y tecnología."),
        rewrite: Some(RewriteArgs { slug: "aplicacion" }),
        has_archive: Some("aplicaciones"),
        menu_position: 7,
        menu_icon: "dashicons-smartphone",
        show_in_rest: true,
    });

    // Podcast
    register_post_type(cx, "podcast", PostTypeArgs {
        labels: podcast_labels(),
        description: Some("El podcast de Linux y Open Source"),
        rewrite: Some(RewriteArgs { slug: "podcast" }),
        has_archive: true,
        menu_position: 8,
        menu_icon: "dashicons-microphone",
        show_in_rest: true,
    });

    // Software
    register_post_type(cx, "software", PostTypeArgs {
        labels: software_labels(),
        description: Some("Software para Linux, Open Source y tecnología."),
        rewrite: Some(RewriteArgs { slug: "software" }),
        has_archive: true,
        menu_position: 9,
        menu_icon: "dashicons-desktop",
        show_in_rest: true,
    });
}
```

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
