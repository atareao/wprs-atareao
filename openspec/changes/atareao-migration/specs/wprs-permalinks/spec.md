---
# Spec: Permalinks y archivos de CPT (S2.0)

## Module
`crates/wprs-model/src/post/defs.rs` · `crates/wprs-query/src/wp_rewrite.rs` · `crates/wprs-feeds/src/permalinks.rs`

## Problema
- `get_post_permalink` (`wprs-feeds/src/permalinks.rs`) genera `?post_type=<cpt>&p=<id>` para todo CPT: ignora `rewrite_slug` y los permastructs extra.
- `get_post_type_archive_link` devuelve `FeedError::Unsupported("archives of custom post types")` cuando un CPT tiene `has_archive`.
- La generación de reglas (`wprs-query/src/wp_rewrite.rs`) emite permastructs y reglas sólo para los tipos built-in: un CPT con `has_archive` no produce regla de archivo, así que `/tutoriales/` responde 404 aunque el CPT exista.

Consecuencia medida en S1: tras registrar los 5 CPTs, sus singles y archivos no son enrutables.

## Contracts

### `PostTypeDef` (delta sobre `wprs-sdk-content-registry`)
```rust
pub struct PostTypeDef {
    // … campos existentes sin cambios …
    /// Slug del archivo cuando difiere del base del permalink
    /// (equivalente a `has_archive` string de WordPress).
    pub archive_slug: Option<String>,
    /// `map_meta_cap` del CPT. WordPress: `false` por defecto en CPTs.
    pub map_meta_cap: bool,
}
```

Derivaciones (normativas, cubiertas por tests):
- `permalink_base = rewrite_slug.clone().unwrap_or(name)`
- `archive_base = archive_slug.clone().or(rewrite_slug.clone()).unwrap_or(name)`, sólo si `has_archive`
- defaults en `PostTypeDef::new`: `archive_slug = None`, `map_meta_cap = false`

### `get_post_permalink`
```
slug = hierarchical ? page_uri(post) : post_name
if !force_plain && permalink_structure no vacío && permastruct de post_type existe:
    link = home_url(user_trailingslashit(replace("%<post_type>%", slug, permastruct)))
else:
    link = comportamiento actual (query-string con post_type/p)
link = apply_filters("post_type_link", link, post, false, false)
```
- Los tags ajenos al tipo (`%tutorial_slug%`) se dejan intactos: los sustituye el plugin en `post_type_link`.
- `force_plain`, `query_var = None` y tipos no registrados conservan la rama actual.

### `get_post_type_archive_link`
```
if !post_type_obj.has_archive: return Ok(None)
if permalink_structure no vacío:
    link = home_url(user_trailingslashit(archive_base))
else:
    link = home_url("?post_type=<name>")
apply_filters("post_type_archive_link", link, post_type)
```
- `post` conserva la rama existente de `page_for_posts`.

### Generación de reglas (`wprs-query::wp_rewrite`)
Para cada CPT del overlay con `has_archive`, después de las reglas built-in y antes de las page rules, se registran como `top`:
```
"{archive_base}/?$"                               → "index.php?post_type={name}"
"{archive_base}/page/?([0-9]{1,})/?$"             → "index.php?post_type={name}&paged=$matches[1]"
"{archive_base}/feed/(feed|rdf|rss|rss2|atom)/?$" → "index.php?post_type={name}&feed=$matches[1]"
"{archive_base}/(feed|rdf|rss|rss2|atom)/?$"      → "index.php?post_type={name}&feed=$matches[1]"
```
Y un permastruct de single `{name}` con estructura `"{permalink_base}/%{name}%"`, `EP_PERMALINK | EP_PAGES`, `with_front = false`.
- `RewriteExtras.extra_rules_top` de los plugins sigue teniendo prioridad sobre estas reglas.
- Los permastructs extra se fusionan de más específico (más tags) a menos, para que el permastruct superficial gane su base compartida; se asume un tag por segmento.
- Las reglas se generan por request desde el registro; no se persisten en `options.rewrite_rules`.

## Behavioral requirements
- **R1**: CPT con `rewrite_slug` genera single en `/{permalink_base}/<slug>/`.
- **R2**: `get_post_type_archive_link` devuelve `/{archive_base}/` y aplica el filtro `post_type_archive_link`.
- **R3**: `GET /tutoriales/` → 200, `is_post_type_archive("tutorial")` true, `post_type=tutorial`.
- **R4**: `GET /tutoriales/page/2/` → 200 con `paged=2`; `GET /podcast/rss2/` → feed del archivo (`get_post_type_archive_feed_link` devuelve `/podcast/rss2/`; WordPress genera `/podcast/feed/` para el feed por defecto, divergencia documentada como gap, no cubierta por S2).
- **R5**: sin `permalink_structure`, los links vuelven a la forma query-string y no aparece ningún 301.
- **R6**: los built-in no cambian: `cargo test -p wprs-feeds -p wprs-query -p wprs-model` pasa sin editar tests.
- **R7**: `%tutorial_slug%` sobrevive a `get_permalink` y sólo lo sustituye el filtro `post_type_link`.
- **R8**: `install_content` rechaza colisiones de `archive_base` entre CPTs y contra slugs built-in con `ContentInstallError::DuplicateArchiveSlug { slug }`.

## Scenarios (BDD)
1. **Archivo distinto del single**: Given `tutorial` con `rewrite_slug="tutorial"`, `has_archive=true`, `archive_slug=Some("tutoriales")`; Then `get_permalink` = `/tutorial/<slug>/`, `get_post_type_archive_link` = `/tutoriales/` y `GET /tutoriales/` responde 200.
2. **Archivo con slug por defecto**: Given `software` con `rewrite_slug="software"`, `has_archive=true`, `archive_slug=None`; Then `/software/` responde 200.
3. **CPT sin archivo**: Given `capitulo` con `has_archive=false`; Then `get_post_type_archive_link` = `None` y `/capitulo/` responde 404.
4. **Validación**: Given `archive_slug=Some("x")` con `has_archive=false`; Then el arranque falla con `ContentInstallError::ArchiveSlugWithoutArchive`.
5. **Sin permalinks**: Given `permalink_structure` vacío; Then `get_post_permalink` = `?tutorial=<slug>` y el archive link = `?post_type=tutorial`.
6. **Tag de plugin**: Given `capitulo` con `rewrite_slug="tutorial/%tutorial_slug%"`; Then sin filtro el permalink conserva `%tutorial_slug%`, y con `post_type_link` que lo sustituye da `/tutorial/linux-basico/capitulo-3/`.
7. **Built-in intacto**: Given un post publicado; Then su permalink y el archivo de `post` no cambian.

## Error Cases
- CPT no registrado → `get_post_permalink` mantiene el fallback actual, sin panic.
- `permalink_structure` vacío → query-string, sin reglas generadas.
- `archive_base` duplicado → `ContentInstallError::DuplicateArchiveSlug` en el arranque.

## Non-Goals
- Rewrites de taxonomías de plugin (S2 no las necesita: `season` es post meta).
- `use_verbose_page_rules` para CPTs.
- Persistir reglas en `options.rewrite_rules`.
---
