# Spec Delta: wprs-sdk-content-registry

## Module
- Superficie: `wprs-sdk` (`Plugin<C>`, `PluginRegistry`).
- Consumidores del registro: `wprs-model::registry`, `wprs-rest::type_objects`, `wprs-auth::capabilities`, `wprs-feeds`, `wprs-xmlrpc`.
- Instalación: `crates/wprs/src/main.rs` (boot, una sola vez).

## Problema
`wprs-model::registry::POST_TYPES` y `wprs-rest::type_objects::POST_TYPES` son `const` con `&'static str`, y `wprs-auth::capabilities::POST_TYPES` repite la tabla. Un plugin compilado puede ejecutar `Plugin::load`, pero no puede añadir un CPT ni una taxonomía que el pipeline de request vea (query, archives, permisos, REST, feeds). `register_post_type` existe en `wprs-model::post::type_api` pero exige un `PostTypeState` que no es alcanzable desde `PluginHost`/`ExtensionContext`.

## Contracts

### `wprs-model::post::PostTypeDef`
```rust
pub struct PostTypeDef {
    pub name: String,                       // 1..=20 chars, [a-z0-9_-]
    pub label: String,
    pub public: bool,
    pub publicly_queryable: bool,
    pub exclude_from_search: bool,
    pub hierarchical: bool,
    pub has_archive: bool,
    pub query_var: Option<String>,
    pub rewrite_slug: Option<String>,
    pub rest_base: Option<String>,          // por defecto, name + "s"
    pub supports: Vec<PostTypeFeature>,     // Title, Editor, Thumbnail, Excerpt, Comments, Revisions, CustomFields, PageAttributes, Author
    pub capability_type: (String, String),  // (singular, plural)
    pub show_in_rest: bool,
}

impl PostTypeDef {
    pub fn new(name: &str) -> Result<Self, PostTypeDefError>;
}

pub enum PostTypeDefError {
    EmptyName,
    NameTooLong { len: usize },
    InvalidName { name: String },
    InvalidRestBase { base: String },
}
```

### `wprs-model::post::TaxonomyDef`
```rust
pub struct TaxonomyDef {
    pub name: String,                    // 1..=32, [a-z0-9_-]
    pub label: String,
    pub object_types: Vec<String>,
    pub hierarchical: bool,
    pub public: bool,
    pub show_in_rest: bool,
    pub rewrite_slug: Option<String>,
    pub rest_base: Option<String>,
}

pub enum TaxonomyDefError {
    EmptyName,
    InvalidName { name: String },
    UnknownObjectType { post_type: String },
}
```

### `wprs-sdk::Plugin<C>` — métodos nuevos, default vacío
```rust
fn post_types(&self) -> Vec<wprs_model::post::PostTypeDef> { Vec::new() }
fn taxonomies(&self) -> Vec<wprs_model::post::TaxonomyDef> { Vec::new() }
```
Se invocan **una vez al arranque**, antes de servir peticiones; no en cada request.

### `wprs-sdk::PluginRegistry<C>`
```rust
pub fn content_defs(&self) -> Result<ContentDefs, ContentDefsError>;

pub struct ContentDefs {
    pub post_types: Vec<PostTypeDef>,
    pub taxonomies: Vec<TaxonomyDef>,
}

pub enum ContentDefsError {
    DuplicatePostType { name: String, owners: Vec<String> },
    DuplicateTaxonomy { name: String, owners: Vec<String> },
    ConflictsWithBuiltin { name: String },
    InvalidPostType(PostTypeDefError),
    InvalidTaxonomy(TaxonomyDefError),
}
```

### Instalación en el core
```rust
// wprs-model::registry
pub fn install_content(defs: &ContentDefs) -> Result<(), ContentInstallError>;
pub fn all_post_types() -> impl Iterator<Item = &'static PostType>;   // builtins + dinámicos
pub fn all_taxonomies() -> impl Iterator<Item = &'static Taxonomy>;

pub enum ContentInstallError {
    AlreadyInstalled,
    Duplicate { name: String },
}

// wprs-rest::type_objects
pub(crate) fn install_post_type_args(args: Vec<PostTypeArgs>);

// wprs-auth::capabilities
pub fn install_capability_map(types: &[(String, String)]); // (singular, plural)
```
`install_content` se llama una sola vez desde `main()` antes de `set_runtime_extensions`. Los `String` de las defs se convierten a `&'static str` con `Box::leak` en el momento de la instalación (una sola vez por proceso, memoria de vida del proceso); queda documentado con comentario y cubierto por test.

`registry::post_type(name)` y `registry::taxonomy(name)` consultan primero los builtins y luego el overlay.

## Behavioral requirements
- **R1**: un CPT registrado aparece en `all_post_types()`, en `post_type()`, en `/?post_type=<name>` y en `is_post_type_viewable` según sus flags.
- **R2**: REST: `/wp/v2/types` lo lista con su `rest_base`; con `show_in_rest = false` no aparece. Las rutas de colección e ítem (`/wp/v2/<rest_base>`, `/wp/v2/<rest_base>/<id>`) para tipos dinámicos no existen todavía: es el follow-up T0.14 y no se anuncian en `_links`.
- **R3**: `wprs-auth` genera las caps del CPT desde `capability_type` (`edit_<plural>`, `edit_others_<plural>`, `publish_<plural>`, `read_private_<plural>`, `delete_<plural>`) y las asigna a `administrator` y `editor`; `subscriber` no las recibe.
- **R4**: sitemaps y feeds incluyen solo CPT `public && !exclude_from_search`.
- **R5**: `has_archive` + `rewrite_slug` producen archivo `/<slug>/` y permalink `/<slug>/<postname>/`.
- **R6**: una taxonomía registrada aparece en `taxonomy()`, en `object_taxonomies(<cpt>)` y en REST cuando `show_in_rest`.
- **R7**: los builtins no cambian: `wprs-query`, `wprs-rest`, `wprs-feeds`, `wprs-xmlrpc` y `wprs-model` pasan sus tests actuales **sin editarlos**.
- **R8**: definiciones inválidas fallan en el arranque con un error que nombra el tipo; el proceso no sirve peticiones.

## Scenarios (BDD)
1. **CPT público con archivo**: Given un plugin que declara `tutorial` (`public`, `has_archive`, `rewrite_slug = "tutoriales"`); When arranca el runtime; Then `post_type("tutorial")` existe, aparece en `all_post_types()` y `GET /wp/v2/types` lo incluye; `GET /tutoriales/` responde 200.
2. **CPT oculto a REST**: Given `software` con `show_in_rest = false`; Then aparece en query y archive, pero no en `/wp/v2/types` ni en `/wp/v2/softwares`.
3. **Duplicado entre plugins**: Given dos plugins que declaran `podcast`; Then `content_defs()` devuelve `ContentDefsError::DuplicatePostType { name: "podcast" }` y el arranque aborta.
4. **Conflicto con builtin**: Given un CPT llamado `page`; Then `ContentDefsError::ConflictsWithBuiltin`.
5. **Capacidades**: Given `capitulo` con `capability_type = ("capitulo","capitulos")`; Then `editor` tiene `edit_capitulos` y `subscriber` no.
6. **Taxonomía**: Given `tema` asociada a `tutorial`; Then `object_taxonomies("tutorial")` la incluye y guardar un término funciona.
7. **Regresión**: Given el estado actual de `development`; When se ejecuta `cargo test --workspace`; Then todo pasa sin modificar tests existentes.

## Error cases
- Nombre vacío, >20 caracteres o con caracteres fuera de `[a-z0-9_-]` → `PostTypeDefError`.
- `rest_base` con `/` o espacios → `InvalidRestBase`.
- Taxonomía asociada a un CPT inexistente → `TaxonomyDefError::UnknownObjectType`.
- `install_content` invocada dos veces → `ContentInstallError::AlreadyInstalled`.

## Non-goals
- Carga de plugins en runtime: siguen siendo crates compilados.
- Alta de CPTs desde wp-admin o desde base de datos.
- Registro de meta (`register_meta`) y campos REST por CPT: etapa S3.
- Rutas REST de colección/ítem para CPTs dinámicos (follow-up T0.14).

---

## Delta S2.0 — `archive_slug` y `map_meta_cap`

**Motivo.** El sitio legacy publica archivos en `/tutoriales/` y `/aplicaciones/` mientras el single vive en `/tutorial/` y `/aplicacion/`. Con `has_archive: bool` + `rewrite_slug` no se puede expresar esa diferencia: R5 describía un comportamiento que S0/S1 no implementaron y que el modelo no podía representar.

**Contrato añadido** (`wprs-model::post::PostTypeDef`):
```rust
pub archive_slug: Option<String>, // None => archive_base = rewrite_slug | name
pub map_meta_cap: bool,          // default false (WordPress: false en CPTs)
```
- `archive_slug` sólo es válido con `has_archive = true`; en caso contrario `install_content` falla con `ContentInstallError::ArchiveSlugWithoutArchive`.
- `archive_base` duplicado entre CPTs, o contra un slug built-in, falla con `ContentInstallError::DuplicateArchiveSlug { slug }`.

**Threading de `map_meta_cap`** (sustituye el `true` hardcodeado de `wprs-auth::capabilities::dynamic_post_type`):
- `wprs-auth::install_capability_map` recibe `(name, singular, plural, map_meta_cap)` por tipo.
- `wprs-rest::type_objects` y los volcados de `wprs-xmlrpc`/`wprs-cli`/`wprs-admin` devuelven el valor del `PostTypeDef`.

**R5 (corregida).** `has_archive` + `archive_slug`/`rewrite_slug` producen archivo `/<archive_base>/` y permalink `/<permalink_base>/<postname>/`. La generación de reglas y links es de S2.0 (spec `wprs-permalinks`), no de S0.
