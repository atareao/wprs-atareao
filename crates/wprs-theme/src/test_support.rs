//! Minimal in-memory [`crate::ThemeContext`] for unit tests.
//!
//! Only the parts the redirect helpers touch are backed by real state: the
//! hook registry (for `wp_redirect` / `wp_redirect_status`), the option map and
//! the theme state. Query and rendering traits answer empty results.

use std::collections::HashMap;

use wprs_cache::ObjectCache;
use wprs_formatting::{entities::EntityTables, kses::KsesState};
use wprs_hooks::{HookContext, Hooks};
use wprs_options::{Flags, OptionError, OptionsContext, OptionsWriteContext, Rows};
use wprs_php::Value;
use wprs_query::{QueryContext, QueryError, Row};

use crate::{ThemeContext, ThemeError, ThemeState};

/// Request context with an in-memory option table and a live hook registry.
pub(crate) struct MockThemeCtx {
    pub(crate) hooks: Hooks<Self>,
    cache: ObjectCache,
    entities: EntityTables,
    utf8_charset: Option<bool>,
    protocols: wprs_formatting::protocols::ProtocolState,
    kses: KsesState<OptionError>,
    texturize: wprs_formatting::texturize::TexturizeState,
    smilies: wprs_formatting::smilies::SmiliesState,
    render: wprs_blocks::render::RenderState,
    feed: wprs_feeds::FeedState,
    theme: ThemeState,
    options: HashMap<Vec<u8>, Vec<u8>>,
    request_uri: Vec<u8>,
    request_host: Vec<u8>,
}

impl MockThemeCtx {
    /// Set a raw option value for tests that need site configuration.
    pub(crate) fn set_option(&mut self, name: &[u8], value: &[u8]) {
        self.options.insert(name.to_vec(), value.to_vec());
    }

    pub(crate) fn new() -> Self {
        let mut options = HashMap::new();
        options.insert(b"home".to_vec(), b"http://example.test".to_vec());
        options.insert(b"siteurl".to_vec(), b"http://example.test".to_vec());
        options.insert(b"blog_charset".to_vec(), b"UTF-8".to_vec());
        options.insert(b"html_type".to_vec(), b"text/html".to_vec());
        Self {
            hooks: Hooks::default(),
            cache: ObjectCache::default(),
            entities: EntityTables::default(),
            utf8_charset: Some(true),
            protocols: Default::default(),
            kses: Default::default(),
            texturize: Default::default(),
            smilies: Default::default(),
            render: Default::default(),
            feed: Default::default(),
            theme: Default::default(),
            options,
            request_uri: b"/".to_vec(),
            request_host: b"example.test".to_vec(),
        }
    }
}

impl HookContext for MockThemeCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl wprs_formatting::protocols::ProtocolContext for MockThemeCtx {
    fn protocol_state(&mut self) -> &mut wprs_formatting::protocols::ProtocolState {
        &mut self.protocols
    }
}

impl wprs_formatting::url::UrlContext for MockThemeCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl wprs_formatting::escaping::EscapeContext for MockThemeCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl wprs_formatting::utf8::Utf8Context for MockThemeCtx {
    type Error = OptionError;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8_charset
    }
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
}

impl wprs_formatting::kses::KsesContext for MockThemeCtx {
    fn kses_state(&mut self) -> &mut KsesState<Self::Error> {
        &mut self.kses
    }
}

impl wprs_formatting::OptionSanitizeContext for MockThemeCtx {}

impl OptionsContext for MockThemeCtx {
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

impl OptionsWriteContext for MockThemeCtx {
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

impl QueryContext for MockThemeCtx {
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

impl wprs_formatting::texturize::TexturizeContext for MockThemeCtx {
    fn texturize_state(&mut self) -> &mut wprs_formatting::texturize::TexturizeState {
        &mut self.texturize
    }
    fn shortcode_tags(&self) -> Vec<Vec<u8>> {
        Vec::new()
    }
}

impl wprs_formatting::smilies::SmiliesContext for MockThemeCtx {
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

impl wprs_blocks::render::RenderContext for MockThemeCtx {
    fn render_state(&mut self) -> &mut wprs_blocks::render::RenderState {
        &mut self.render
    }
}

impl wprs_feeds::FeedContext for MockThemeCtx {
    fn feed_state(&mut self) -> &mut wprs_feeds::FeedState {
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

impl wprs_options::transients::TransientContext for MockThemeCtx {
    fn unix_time(&self) -> Result<i64, OptionError> {
        Ok(0)
    }
}

impl ThemeContext for MockThemeCtx {
    fn theme_state(&mut self) -> &mut ThemeState {
        &mut self.theme
    }
    fn request_cookies(&self) -> Vec<(Vec<u8>, Vec<u8>)> {
        Vec::new()
    }
    fn request_time(&self) -> Result<i64, ThemeError> {
        Ok(0)
    }
}
