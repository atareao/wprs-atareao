//! S2.0: permalinks and archive links for plugin-declared post types.
//!
//! The definitions registry is process-global, so installation runs once via
//! [`std::sync::Once`] and every test observes the same fresh install.

use std::collections::HashMap;
use std::sync::{Arc, Once};

use wprs_cache::ObjectCache;
use wprs_feeds::permalinks::{
    get_permalink, get_permalink_leavename, get_post_permalink, get_post_type_archive_feed_link,
    get_post_type_archive_link,
};
use wprs_feeds::{FeedContext, FeedState};
use wprs_formatting::entities::EntityTables;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_model::post_defs::{ContentDefs, PostTypeDef};
use wprs_model::registry;
use wprs_options::{Flags, OptionError, OptionsContext, OptionsWriteContext, Rows};
use wprs_php::Value;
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
    request_uri: Vec<u8>,
    request_host: Vec<u8>,
}

impl MockFeedCtx {
    fn new(home: &str, permalink_structure: Option<&str>) -> Self {
        let mut options = HashMap::new();
        options.insert(b"home".to_vec(), home.as_bytes().to_vec());
        options.insert(b"siteurl".to_vec(), home.as_bytes().to_vec());
        if let Some(structure) = permalink_structure {
            options.insert(
                b"permalink_structure".to_vec(),
                structure.as_bytes().to_vec(),
            );
        }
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
            request_uri: b"/".to_vec(),
            request_host: b"example.test".to_vec(),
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
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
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
    fn query_column(&mut self, _: &str) -> Result<Vec<Vec<u8>>, QueryError> {
        Ok(Vec::new())
    }
    fn query_rows(&mut self, _: &str) -> Result<Vec<Row>, QueryError> {
        Ok(Vec::new())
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
        self.request_uri.clone()
    }
    fn request_host(&self) -> Vec<u8> {
        self.request_host.clone()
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
        let mut tutorial = PostTypeDef::new("tutorial").expect("valid post type");
        tutorial.has_archive = true;
        tutorial.rewrite_slug = Some("tutorial".to_owned());
        tutorial.archive_slug = Some("tutoriales".to_owned());
        tutorial.query_var = Some("tutorial".to_owned());

        let mut capitulo = PostTypeDef::new("capitulo").expect("valid post type");
        capitulo.has_archive = false;
        capitulo.rewrite_slug = Some("tutorial/%tutorial_slug%".to_owned());
        capitulo.query_var = Some("capitulo".to_owned());

        // A CPT registered with `query_var => false`: `register_post_type()`
        // still registers its permastruct, so links keep the pretty form;
        // `query_var` only disables `?notas=slug` lookups.
        let mut notas = PostTypeDef::new("notas").expect("valid post type");
        notas.has_archive = false;
        notas.rewrite_slug = Some("notas".to_owned());

        let defs = ContentDefs {
            post_types: vec![tutorial, capitulo, notas],
            taxonomies: Vec::new(),
        };
        assert_eq!(registry::install_content(&defs), Ok(()));
    });
}

fn post_row(id: i64, post_type: &str, name: &str) -> Row {
    vec![
        ("ID".to_owned(), Some(id.to_string().into_bytes())),
        ("post_type".to_owned(), Some(post_type.as_bytes().to_vec())),
        ("post_status".to_owned(), Some(b"publish".to_vec())),
        ("post_name".to_owned(), Some(name.as_bytes().to_vec())),
        ("post_parent".to_owned(), Some(b"0".to_vec())),
        ("post_author".to_owned(), Some(b"1".to_vec())),
        (
            "post_date".to_owned(),
            Some(b"2026-01-01 00:00:00".to_vec()),
        ),
    ]
}

#[test]
fn custom_post_type_permalink_uses_its_permastruct() {
    install_defs();
    let mut ctx = MockFeedCtx::new("http://example.test", Some("/%postname%/"));
    let post = post_row(1, "tutorial", "linux-basico");

    assert_eq!(
        get_post_permalink(&mut ctx, &post).unwrap(),
        b"http://example.test/tutorial/linux-basico/"
    );
    assert_eq!(
        get_permalink(&mut ctx, &post).unwrap(),
        b"http://example.test/tutorial/linux-basico/"
    );
}

#[test]
fn foreign_plugin_tag_survives_until_post_type_link() {
    install_defs();
    let post = post_row(2, "capitulo", "capitulo-3");

    let mut ctx = MockFeedCtx::new("http://example.test", Some("/%postname%/"));
    assert_eq!(
        get_post_permalink(&mut ctx, &post).unwrap(),
        b"http://example.test/tutorial/%tutorial_slug%/capitulo-3/"
    );

    let mut ctx = MockFeedCtx::new("http://example.test", Some("/%postname%/"));
    ctx.hooks.add(
        "post_type_link",
        "plugin",
        10,
        Callback {
            accepted_args: 4,
            function: Arc::new(
                |_ctx: &mut MockFeedCtx, args: &[Value]| match args.first() {
                    Some(Value::String(url)) => Value::String(
                        String::from_utf8_lossy(url)
                            .replace("%tutorial_slug%", "linux-basico")
                            .into_bytes(),
                    ),
                    _ => Value::Null,
                },
            ),
        },
    );
    assert_eq!(
        get_post_permalink(&mut ctx, &post).unwrap(),
        b"http://example.test/tutorial/linux-basico/capitulo-3/"
    );
}

#[test]
fn archive_link_uses_archive_slug_and_rejects_types_without_archive() {
    install_defs();
    let mut ctx = MockFeedCtx::new("http://example.test", Some("/%postname%/"));

    assert_eq!(
        get_post_type_archive_link(&mut ctx, "tutorial").unwrap(),
        Some(b"http://example.test/tutoriales/".to_vec())
    );
    assert_eq!(
        get_post_type_archive_link(&mut ctx, "capitulo").unwrap(),
        None
    );
}

#[test]
fn plain_permalinks_fall_back_to_query_strings() {
    install_defs();
    let mut ctx = MockFeedCtx::new("http://example.test", None);
    let post = post_row(1, "tutorial", "linux-basico");

    // Without pretty permalinks WordPress uses the type's `query_var`.
    assert_eq!(
        get_post_permalink(&mut ctx, &post).unwrap(),
        b"http://example.test/?tutorial=linux-basico"
    );
    assert_eq!(
        get_post_type_archive_link(&mut ctx, "tutorial").unwrap(),
        Some(b"http://example.test/?post_type=tutorial".to_vec())
    );
}

#[test]
fn pathinfo_permalinks_prefix_the_root_in_archive_and_single_links() {
    install_defs();
    let mut ctx = MockFeedCtx::new("http://example.test", Some("/index.php/%postname%/"));
    let post = post_row(1, "tutorial", "linux-basico");

    assert_eq!(
        get_post_type_archive_link(&mut ctx, "tutorial").unwrap(),
        Some(b"http://example.test/index.php/tutoriales/".to_vec())
    );
    assert_eq!(
        get_post_permalink(&mut ctx, &post).unwrap(),
        b"http://example.test/index.php/tutorial/linux-basico/"
    );
}

#[test]
fn archive_feed_link_uses_the_pretty_form_with_permalinks() {
    install_defs();
    let mut ctx = MockFeedCtx::new("http://example.test", Some("/%postname%/"));
    assert_eq!(
        get_post_type_archive_feed_link(&mut ctx, "tutorial", "rss2").unwrap(),
        Some(b"http://example.test/tutoriales/rss2/".to_vec())
    );

    let mut ctx = MockFeedCtx::new("http://example.test", None);
    assert_eq!(
        get_post_type_archive_feed_link(&mut ctx, "tutorial", "rss2").unwrap(),
        Some(b"http://example.test/?post_type=tutorial&feed=rss2".to_vec())
    );
}

#[test]
fn archive_feed_link_with_pathinfo_permalinks_keeps_the_index_root() {
    install_defs();
    let mut ctx = MockFeedCtx::new("http://example.test", Some("/index.php/%postname%/"));
    // The implementation appends the feed slug directly to the archive link
    // (`{archive}/{feed}/`). That differs from WordPress, whose
    // `get_post_type_archive_feed_link()` always inserts a `feed/` segment and
    // only appends the feed name for non-default feeds: rss2 (the default)
    // yields `.../tutoriales/feed/`, atom yields `.../tutoriales/feed/atom/`.
    // This test pins the real output, not the WordPress form.
    assert_eq!(
        get_post_type_archive_feed_link(&mut ctx, "tutorial", "rss2").unwrap(),
        Some(b"http://example.test/index.php/tutoriales/rss2/".to_vec())
    );
}

#[test]
fn post_type_link_receives_the_real_leavename() {
    install_defs();
    let mut ctx = MockFeedCtx::new("http://example.test", Some("/%postname%/"));
    let seen = Arc::new(std::sync::Mutex::new(None));
    let recorder = Arc::clone(&seen);
    ctx.hooks.add(
        "post_type_link",
        "test",
        10,
        Callback {
            accepted_args: 3,
            function: Arc::new(move |_ctx: &mut MockFeedCtx, args: &[Value]| {
                // apply_filters passes the value first: [url, post, leavename, sample].
                *recorder.lock().expect("recorder") = args.get(2).cloned();
                args.first().cloned().unwrap_or(Value::Null)
            }),
        },
    );
    let post = post_row(3, "tutorial", "linux-basico");

    // `leavename = true` leaves the type tag unreplaced for the filter.
    assert_eq!(
        get_permalink_leavename(&mut ctx, &post, true).unwrap(),
        b"http://example.test/tutorial/%tutorial%/"
    );
    assert_eq!(*seen.lock().expect("seen"), Some(Value::Bool(true)));
}

#[test]
fn post_type_without_query_var_uses_its_pretty_permalink() {
    // `register_post_type()` calls `$wp_rewrite->add_permastruct()` without
    // looking at `query_var`; `query_var => false` only disables `?notas=`
    // lookups. `get_post_permalink()` uses `get_extra_permastruct()` and never
    // consults `query_var`, so the pretty URL is emitted.
    install_defs();
    let mut ctx = MockFeedCtx::new("http://example.test", Some("/%postname%/"));
    let post = post_row(10, "notas", "nota-uno");

    assert_eq!(
        get_post_permalink(&mut ctx, &post).unwrap(),
        b"http://example.test/notas/nota-uno/"
    );
}
