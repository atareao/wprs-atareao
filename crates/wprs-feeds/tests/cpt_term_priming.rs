//! Term cache priming for plugin-declared post types.
//!
//! `update_object_term_cache` used to reject every non-builtin post type with
//! "term cache priming for this post type", failing single posts and archives
//! for CPTs such as `tutorial`. The type's taxonomies now resolve through the
//! content registry at prime time. `install_content` is process-global, so the
//! install runs once via [`std::sync::Once`] and every test observes the same
//! fresh install.

use std::collections::HashMap;
use std::sync::Once;

use wprs_cache::ObjectCache;
use wprs_feeds::terms::{get_the_terms, prime_post_terms};
use wprs_feeds::{FeedContext, FeedError, FeedState};
use wprs_formatting::entities::EntityTables;
use wprs_hooks::{HookContext, Hooks};
use wprs_model::post_defs::{ContentDefs, PostTypeDef, TaxonomyDef};
use wprs_model::registry;
use wprs_options::{Flags, OptionError, OptionsContext, OptionsWriteContext, Rows};
use wprs_query::{QueryContext, QueryError, Row};

struct MockFeedCtx {
    hooks: Hooks<Self>,
    cache: ObjectCache,
    utf8: Option<bool>,
    protocols: wprs_formatting::protocols::ProtocolState,
    kses: wprs_formatting::kses::KsesState<OptionError>,
    entities: EntityTables,
    texturize: wprs_formatting::texturize::TexturizeState,
    smilies: wprs_formatting::smilies::SmiliesState,
    render: wprs_blocks::render::RenderState,
    feed: FeedState,
    options: HashMap<Vec<u8>, Vec<u8>>,
    /// Every SQL statement the request issued, in order.
    queries: Vec<String>,
}

impl MockFeedCtx {
    fn new() -> Self {
        let mut options = HashMap::new();
        options.insert(b"home".to_vec(), b"http://example.test".to_vec());
        options.insert(b"siteurl".to_vec(), b"http://example.test".to_vec());
        Self {
            hooks: Hooks::default(),
            cache: ObjectCache::default(),
            utf8: Some(true),
            protocols: Default::default(),
            kses: Default::default(),
            entities: Default::default(),
            texturize: Default::default(),
            smilies: Default::default(),
            render: Default::default(),
            feed: Default::default(),
            options,
            queries: Vec::new(),
        }
    }
}

impl HookContext for MockFeedCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl wprs_formatting::protocols::ProtocolContext for MockFeedCtx {
    fn protocol_state(&mut self) -> &mut wprs_formatting::protocols::ProtocolState {
        &mut self.protocols
    }
}

impl wprs_formatting::url::UrlContext for MockFeedCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl wprs_formatting::escaping::EscapeContext for MockFeedCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl wprs_formatting::utf8::Utf8Context for MockFeedCtx {
    type Error = OptionError;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
    fn blog_charset(&mut self) -> Result<wprs_php::Value, Self::Error> {
        Ok(wprs_php::Value::String(b"UTF-8".to_vec()))
    }
}

impl wprs_formatting::kses::KsesContext for MockFeedCtx {
    fn kses_state(&mut self) -> &mut wprs_formatting::kses::KsesState<Self::Error> {
        &mut self.kses
    }
}

impl wprs_formatting::OptionSanitizeContext for MockFeedCtx {}

impl OptionsContext for MockFeedCtx {
    fn cache(&mut self) -> &mut ObjectCache {
        &mut self.cache
    }
    fn option_flags(&self) -> Flags {
        Flags::default()
    }
    fn option_rows(&mut self, _: Option<&[Vec<u8>]>) -> Result<Rows, OptionError> {
        Ok(Vec::new())
    }
    fn option_rows_named(&mut self, _: &[Vec<u8>]) -> Result<Rows, OptionError> {
        Ok(Vec::new())
    }
    fn option_value(&mut self, name: &[u8]) -> Result<Option<Vec<u8>>, OptionError> {
        Ok(self.options.get(name).cloned())
    }
}

impl OptionsWriteContext for MockFeedCtx {
    fn autoload_candidates(
        &mut self,
        _: &[Vec<u8>],
        _: &[Vec<u8>],
    ) -> Result<Vec<Vec<u8>>, OptionError> {
        Ok(Vec::new())
    }
    fn set_autoload_rows(&mut self, _: &[Vec<u8>], _: &[u8]) -> Result<bool, OptionError> {
        Ok(false)
    }
    fn update_option_row(
        &mut self,
        _: &[u8],
        _: &[u8],
        _: Option<&[u8]>,
    ) -> Result<bool, OptionError> {
        Ok(false)
    }
    fn insert_option_row(&mut self, _: &[u8], _: &[u8], _: &[u8]) -> Result<bool, OptionError> {
        Ok(false)
    }
    fn option_autoload(&mut self, _: &[u8]) -> Result<Option<Vec<u8>>, OptionError> {
        Ok(None)
    }
    fn delete_option_row(&mut self, _: &[u8]) -> Result<bool, OptionError> {
        Ok(false)
    }
}

impl QueryContext for MockFeedCtx {
    fn query_column(&mut self, sql: &str) -> Result<Vec<Vec<u8>>, QueryError> {
        self.queries.push(sql.to_owned());
        Ok(Vec::new())
    }
    fn query_rows(&mut self, sql: &str) -> Result<Vec<Row>, QueryError> {
        self.queries.push(sql.to_owned());
        // The batched priming query pairs objects with term ids; the follow-up
        // loads the term rows themselves.
        if sql.contains("term_relationships") {
            Ok(vec![pair_row(5, 7)])
        } else if sql.contains("FROM wp_terms AS t") {
            Ok(vec![term_row(5, "soporte", "Windows")])
        } else {
            Ok(Vec::new())
        }
    }
    fn table_prefix(&self) -> String {
        "wp_".into()
    }
}

impl wprs_formatting::texturize::TexturizeContext for MockFeedCtx {
    fn texturize_state(&mut self) -> &mut wprs_formatting::texturize::TexturizeState {
        &mut self.texturize
    }
    fn shortcode_tags(&self) -> Vec<Vec<u8>> {
        Vec::new()
    }
}

impl wprs_formatting::smilies::SmiliesContext for MockFeedCtx {
    fn smilies_state(&mut self) -> &mut wprs_formatting::smilies::SmiliesState {
        &mut self.smilies
    }
    fn use_smilies(&mut self) -> bool {
        false
    }
    fn site_url(&mut self) -> Vec<u8> {
        b"http://example.test".to_vec()
    }
    fn includes_url(&mut self, path: &[u8]) -> Vec<u8> {
        [b"http://example.test/wp-includes/".as_slice(), path].concat()
    }
}

impl wprs_blocks::render::RenderContext for MockFeedCtx {
    fn render_state(&mut self) -> &mut wprs_blocks::render::RenderState {
        &mut self.render
    }
}

impl FeedContext for MockFeedCtx {
    fn feed_state(&mut self) -> &mut FeedState {
        &mut self.feed
    }
    fn request_uri(&self) -> Vec<u8> {
        b"/".to_vec()
    }
    fn request_host(&self) -> Vec<u8> {
        b"example.test".to_vec()
    }
    fn is_block_theme(&self) -> bool {
        false
    }
    fn version(&self) -> &'static str {
        "6.8"
    }
}

static INSTALL: Once = Once::new();

fn install_defs() {
    INSTALL.call_once(|| {
        // atareao-functionality registers its CPTs without taxonomies; one
        // extra type carries a taxonomy so the priming query is exercised too.
        let mut tutorial = PostTypeDef::new("tutorial").expect("valid post type");
        tutorial.has_archive = true;
        tutorial.rewrite_slug = Some("tutorial".to_owned());
        tutorial.query_var = Some("tutorial".to_owned());
        let aplicacion = PostTypeDef::new("aplicacion").expect("valid post type");
        let soporte =
            TaxonomyDef::new("soporte", vec!["aplicacion".to_owned()]).expect("valid taxonomy");

        let defs = ContentDefs {
            post_types: vec![tutorial, aplicacion],
            taxonomies: vec![soporte],
        };
        assert_eq!(registry::install_content(&defs), Ok(()));
    });
}

fn cell(name: &str, value: &str) -> (String, Option<Vec<u8>>) {
    (name.to_owned(), Some(value.as_bytes().to_vec()))
}

fn post_row(id: i64, post_type: &str, name: &str) -> Row {
    vec![
        cell("ID", &id.to_string()),
        cell("post_type", post_type),
        cell("post_status", "publish"),
        cell("post_name", name),
        cell("post_parent", "0"),
        cell("post_author", "1"),
        cell("post_date", "2026-01-01 00:00:00"),
    ]
}

/// One (object, term) pair as the batched priming query returns it.
fn pair_row(term_id: i64, object_id: i64) -> Row {
    vec![
        cell("term_id", &term_id.to_string()),
        cell("object_id", &object_id.to_string()),
    ]
}

/// A `t.*, tt.*` term row.
fn term_row(term_id: i64, taxonomy: &str, name: &str) -> Row {
    vec![
        cell("term_id", &term_id.to_string()),
        cell("name", name),
        cell("slug", &name.to_lowercase()),
        cell("term_group", "0"),
        cell("term_taxonomy_id", &term_id.to_string()),
        cell("taxonomy", taxonomy),
        cell("description", ""),
        cell("parent", "0"),
        cell("count", "1"),
    ]
}

#[test]
fn plugin_post_type_without_taxonomies_primes_without_queries() {
    install_defs();
    let mut ctx = MockFeedCtx::new();
    let post = post_row(1, "tutorial", "linux-basico");

    assert_eq!(prime_post_terms(&mut ctx, &[post]), Ok(()));
    // Nothing to prime: priming returns before touching the database and the
    // object-term cache stays empty.
    assert!(ctx.queries.is_empty());
    assert!(ctx.feed.object_terms.is_empty());
}

#[test]
fn plugin_post_type_primes_its_registered_taxonomy_terms() {
    install_defs();
    let mut ctx = MockFeedCtx::new();
    let post = post_row(7, "aplicacion", "gimp");

    prime_post_terms(&mut ctx, &[post]).expect("priming succeeds for plugin post types");
    let primed = ctx
        .feed
        .object_terms
        .get(&(7, "soporte".to_string()))
        .expect("soporte terms primed");
    assert_eq!(primed.len(), 1);
    let name = primed[0]
        .iter()
        .find(|(field, _)| field == "name")
        .and_then(|(_, value)| value.clone());
    assert_eq!(name.as_deref(), Some(&b"Windows"[..]));

    // get_the_terms now resolves from the cache without another query.
    let queries_before = ctx.queries.len();
    let terms = get_the_terms(&mut ctx, 7, "soporte").expect("cached terms");
    assert_eq!(terms.len(), 1);
    assert_eq!(ctx.queries.len(), queries_before);
}

#[test]
fn mixed_builtin_and_plugin_posts_prime_together() {
    install_defs();
    let mut ctx = MockFeedCtx::new();
    let core_post = post_row(1, "post", "hello");
    let gimp = post_row(7, "aplicacion", "gimp");

    prime_post_terms(&mut ctx, &[core_post, gimp]).expect("a mixed query primes");
    for taxonomy in ["category", "post_tag", "post_format"] {
        assert!(
            ctx.feed
                .object_terms
                .contains_key(&(1, taxonomy.to_string()))
        );
    }
    assert!(
        ctx.feed
            .object_terms
            .contains_key(&(7, "soporte".to_string()))
    );
}

#[test]
fn block_templates_stay_unsupported() {
    let mut ctx = MockFeedCtx::new();
    let template = post_row(1, "wp_template", "header");

    assert_eq!(
        prime_post_terms(&mut ctx, &[template]),
        Err(FeedError::Unsupported(
            "term cache priming for this post type".to_string()
        ))
    );
}
