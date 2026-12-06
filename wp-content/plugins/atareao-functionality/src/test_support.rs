//! In-memory [`AtareaoContext`](crate::AtareaoContext) used by the crate's
//! unit tests.
//!
//! Mirrors the `TestCtx` mock of `wprs-cf`/`wprs-security`: the runtime `Ctx`
//! needs a database and an HTTP server, so tests implement the formatting,
//! options, hooks and [`PluginHost`] traits over plain `HashMap`/`Vec` stores.
//! On top of that base it models the two host capabilities used by
//! `rewrites`: a small posts+meta store for `host_query_posts` and a capture
//! slot for `host_redirect`.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use wprs_sdk::cache::ObjectCache;
use wprs_sdk::core_formatting::{
    entities::EntityTables,
    escaping::EscapeContext,
    kses::{KsesContext, KsesState},
    protocols::{ProtocolContext, ProtocolState},
    url::UrlContext,
    utf8::Utf8Context,
};
use wprs_sdk::core_hooks::{HookContext, Hooks};
use wprs_sdk::core_options::{Flags, OptionError, OptionsContext, OptionsWriteContext, Rows};
use wprs_sdk::php::Value;
use wprs_sdk::{
    ExtensionContext, ExtensionRegistry, HostPostQuery, HostPostSummary, HostRequest, HostResponse,
    PluginHost, SharedStateMap,
};

/// A published post stored in the mock database.
#[derive(Debug, Clone)]
pub(crate) struct MockPost {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub url: String,
    pub post_type: String,
    pub status: String,
    /// `post_parent` column; `0` when the post has no parent.
    pub parent: i64,
}

impl MockPost {
    /// Build a `publish` post without a parent.
    pub(crate) fn new(id: i64, post_type: &str, slug: &str, url: &str) -> Self {
        Self {
            id,
            title: slug.to_owned(),
            slug: slug.to_owned(),
            url: url.to_owned(),
            post_type: post_type.to_owned(),
            status: "publish".to_owned(),
            parent: 0,
        }
    }

    /// Override the `post_status`.
    pub(crate) fn with_status(mut self, status: &str) -> Self {
        self.status = status.to_owned();
        self
    }
}

/// Minimal request context implementing every trait `AtareaoContext` needs.
pub(crate) struct TestCtx {
    hooks: Hooks<Self>,
    ext: ExtensionRegistry<Self>,
    cache: ObjectCache,
    entities: EntityTables,
    utf8_charset: Option<bool>,
    protocols: ProtocolState,
    kses: KsesState<OptionError>,
    options: HashMap<Vec<u8>, Vec<u8>>,
    postmeta: HashMap<(i64, String), String>,
    posts: Vec<MockPost>,
    caps: HashSet<String>,
    shared_state: SharedStateMap,
    query_count: usize,
    redirect: Option<(String, u16)>,
    current_post_id: Option<i64>,
    writes: Vec<(i64, String, String)>,
    fail_option_writes: bool,
    autoload_writes: Vec<(String, String)>,
    request: HostRequest,
    response: Option<HostResponse>,
}

impl TestCtx {
    /// Empty context with the two options a pretty permalink needs.
    pub(crate) fn new() -> Self {
        let mut options = HashMap::new();
        options.insert(b"home".to_vec(), b"http://example.com".to_vec());
        options.insert(b"permalink_structure".to_vec(), b"/%postname%/".to_vec());
        Self {
            hooks: Hooks::default(),
            ext: ExtensionRegistry::new(),
            cache: ObjectCache::default(),
            entities: EntityTables::default(),
            utf8_charset: Some(true),
            protocols: ProtocolState::default(),
            kses: KsesState::default(),
            options,
            postmeta: HashMap::new(),
            posts: Vec::new(),
            caps: HashSet::new(),
            shared_state: SharedStateMap::new(),
            query_count: 0,
            redirect: None,
            current_post_id: None,
            writes: Vec::new(),
            fail_option_writes: false,
            autoload_writes: Vec::new(),
            request: HostRequest::default(),
            response: None,
        }
    }

    /// Set the request returned by `host_request` (public form endpoints).
    pub(crate) fn set_request(&mut self, request: HostRequest) {
        self.request = request;
    }

    /// Response queued through `host_set_response`, if any.
    pub(crate) fn response(&self) -> Option<&HostResponse> {
        self.response.as_ref()
    }

    /// Insert a post into the mock database.
    pub(crate) fn add_post(&mut self, post: MockPost) {
        self.posts.push(post);
    }

    /// Store a `wp_postmeta` value.
    pub(crate) fn set_meta(&mut self, post_id: i64, key: &str, value: &str) {
        self.postmeta
            .insert((post_id, key.to_owned()), value.to_owned());
    }

    /// Store a `wp_options` value (read back by `wprs_options::get`).
    pub(crate) fn set_option(&mut self, name: &str, value: &str) {
        self.options
            .insert(name.as_bytes().to_vec(), value.as_bytes().to_vec());
    }

    /// Delete a `wp_postmeta` value.
    pub(crate) fn remove_meta(&mut self, post_id: i64, key: &str) {
        self.postmeta.remove(&(post_id, key.to_owned()));
    }

    /// Set the `post_parent` of a stored post.
    pub(crate) fn links_parent(&mut self, post_id: i64, parent: i64) {
        if let Some(post) = self.posts.iter_mut().find(|post| post.id == post_id) {
            post.parent = parent;
        }
    }

    /// Number of `host_query_posts` calls so far.
    pub(crate) fn query_count(&self) -> usize {
        self.query_count
    }

    /// Configure the post returned by `host_current_post_id`.
    pub(crate) fn set_current_post_id(&mut self, post_id: Option<i64>) {
        self.current_post_id = post_id;
    }

    /// Grant a capability so `host_current_user_can(cap)` returns `true`.
    pub(crate) fn grant_cap(&mut self, cap: &str) {
        self.caps.insert(cap.to_owned());
    }

    /// Make every `wp_options` write fail, exercising save-error paths.
    pub(crate) fn fail_option_writes(&mut self) {
        self.fail_option_writes = true;
    }

    /// `(option name, autoload mode)` for every write that set a mode.
    pub(crate) fn autoload_writes(&self) -> &[(String, String)] {
        &self.autoload_writes
    }

    /// Every `host_update_post_meta` call as `(post_id, key, value)`.
    pub(crate) fn writes(&self) -> &[(i64, String, String)] {
        &self.writes
    }

    /// Captured `(url, status)` from the first `host_redirect` call.
    pub(crate) fn redirect(&self) -> Option<(&str, u16)> {
        self.redirect
            .as_ref()
            .map(|(url, status)| (url.as_str(), *status))
    }
}

impl ExtensionContext for TestCtx {
    fn extensions(&mut self) -> &mut ExtensionRegistry<Self> {
        &mut self.ext
    }
    fn extensions_ref(&self) -> &ExtensionRegistry<Self> {
        &self.ext
    }
}

impl HookContext for TestCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl Utf8Context for TestCtx {
    type Error = OptionError;
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8_charset
    }
}

impl EscapeContext for TestCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl ProtocolContext for TestCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl UrlContext for TestCtx {
    fn url_entity_tables(&self) -> &EntityTables {
        &self.entities
    }
}

impl KsesContext for TestCtx {
    fn kses_state(&mut self) -> &mut KsesState<Self::Error> {
        &mut self.kses
    }
}

impl wprs_sdk::core_formatting::OptionSanitizeContext for TestCtx {}

impl OptionsContext for TestCtx {
    fn cache(&mut self) -> &mut ObjectCache {
        &mut self.cache
    }
    fn option_flags(&self) -> Flags {
        Flags::default()
    }
    fn option_rows(&mut self, _autoload: Option<&[Vec<u8>]>) -> Result<Rows, OptionError> {
        Ok(self
            .options
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect())
    }
    fn option_rows_named(&mut self, names: &[Vec<u8>]) -> Result<Rows, OptionError> {
        Ok(names
            .iter()
            .filter_map(|n| self.options.get(n).map(|v| (n.clone(), v.clone())))
            .collect())
    }
    fn option_value(&mut self, name: &[u8]) -> Result<Option<Vec<u8>>, OptionError> {
        Ok(self.options.get(name).cloned())
    }
}

impl OptionsWriteContext for TestCtx {
    fn insert_option_row(
        &mut self,
        name: &[u8],
        value: &[u8],
        _autoload: &[u8],
    ) -> Result<bool, OptionError> {
        if self.fail_option_writes {
            return Err(OptionError::Database);
        }
        if self.options.contains_key(name) {
            return Ok(false);
        }
        self.options.insert(name.to_vec(), value.to_vec());
        Ok(true)
    }
    fn update_option_row(
        &mut self,
        name: &[u8],
        value: &[u8],
        autoload: Option<&[u8]>,
    ) -> Result<bool, OptionError> {
        if self.fail_option_writes {
            return Err(OptionError::Database);
        }
        if let Some(mode) = autoload {
            self.autoload_writes.push((
                String::from_utf8_lossy(name).into_owned(),
                String::from_utf8_lossy(mode).into_owned(),
            ));
        }
        let changed = self.options.get(name).map(Vec::as_slice) != Some(value);
        self.options.insert(name.to_vec(), value.to_vec());
        Ok(changed)
    }
    fn delete_option_row(&mut self, name: &[u8]) -> Result<bool, OptionError> {
        Ok(self.options.remove(name).is_some())
    }
    fn option_autoload(&mut self, name: &[u8]) -> Result<Option<Vec<u8>>, OptionError> {
        Ok(self.options.contains_key(name).then(|| b"auto".to_vec()))
    }
    fn autoload_candidates(
        &mut self,
        names: &[Vec<u8>],
        _values: &[Vec<u8>],
    ) -> Result<Vec<Vec<u8>>, OptionError> {
        Ok(names
            .iter()
            .filter(|n| self.options.contains_key(*n))
            .cloned()
            .collect())
    }
    fn set_autoload_rows(
        &mut self,
        _names: &[Vec<u8>],
        _autoload: &[u8],
    ) -> Result<bool, OptionError> {
        Ok(true)
    }
}

impl wprs_sdk::query::QueryContext for TestCtx {
    fn plugin_rewrite_extras(
        &mut self,
    ) -> Option<&mut wprs_sdk::query::rewrite_functions::RewriteExtras> {
        Some(&mut self.ext.rewrite_extras)
    }
    fn plugin_query_vars(&self) -> &[String] {
        self.ext.query_vars()
    }
    fn query_column(&mut self, _sql: &str) -> Result<Vec<Vec<u8>>, wprs_sdk::query::QueryError> {
        Ok(Vec::new())
    }
    fn query_rows(
        &mut self,
        _sql: &str,
    ) -> Result<Vec<wprs_sdk::query::Row>, wprs_sdk::query::QueryError> {
        Ok(Vec::new())
    }
    fn table_prefix(&self) -> String {
        "wp_".into()
    }
}

impl PluginHost for TestCtx {
    fn host_site_url(&mut self) -> String {
        "http://example.com".into()
    }
    fn host_admin_url(&mut self, path: &str) -> String {
        format!("http://example.com/wp-admin/{path}")
    }
    fn host_current_user_can(&mut self, cap: &str) -> bool {
        self.caps.contains(cap)
    }
    fn host_create_nonce(&mut self, action: &str) -> String {
        format!("nonce:{action}")
    }
    fn host_verify_nonce(&mut self, nonce: &str, action: &str) -> bool {
        nonce == format!("nonce:{action}")
    }
    fn host_current_post_id(&mut self) -> Option<i64> {
        self.current_post_id
    }
    fn host_post_type(&mut self, post_id: i64) -> Option<String> {
        self.posts
            .iter()
            .find(|post| post.id == post_id)
            .map(|post| post.post_type.clone())
    }
    fn host_shared_state(&self) -> &SharedStateMap {
        &self.shared_state
    }
    fn host_get_post_meta(&mut self, post_id: i64, key: &str) -> Option<String> {
        self.postmeta.get(&(post_id, key.to_owned())).cloned()
    }
    fn host_update_post_meta(
        &mut self,
        post_id: i64,
        key: &str,
        value: &str,
    ) -> Result<(), String> {
        self.writes
            .push((post_id, key.to_owned(), value.to_owned()));
        self.postmeta
            .insert((post_id, key.to_owned()), value.to_owned());
        Ok(())
    }
    fn host_delete_post_meta(&mut self, post_id: i64, key: &str) -> Result<(), String> {
        self.postmeta.remove(&(post_id, key.to_owned()));
        Ok(())
    }
    fn host_post_summary(&mut self, post_id: i64) -> Option<HostPostSummary> {
        self.posts
            .iter()
            .find(|post| post.id == post_id)
            .map(|post| HostPostSummary {
                id: post.id,
                title: post.title.clone(),
                slug: post.slug.clone(),
                url: post.url.clone(),
                post_type: post.post_type.clone(),
                status: post.status.clone(),
            })
    }
    fn host_list_posts(&mut self, limit: usize) -> Vec<HostPostSummary> {
        let mut list: Vec<HostPostSummary> = self
            .posts
            .iter()
            .map(|post| HostPostSummary {
                id: post.id,
                title: post.title.clone(),
                slug: post.slug.clone(),
                url: post.url.clone(),
                post_type: post.post_type.clone(),
                status: post.status.clone(),
            })
            .collect();
        list.sort_by_key(|post| post.id);
        list.truncate(limit);
        list
    }
    fn host_request(&mut self) -> HostRequest {
        self.request.clone()
    }
    fn host_set_response(&mut self, response: HostResponse) {
        // The runtime keeps the first valid response for the request.
        if self.response.is_none() {
            self.response = Some(response);
        }
    }
    fn host_redirect(&mut self, url: &str, status: u16) {
        // WordPress keeps the first pending redirect for the request.
        if self.redirect.is_none() && !url.is_empty() && (300..=399).contains(&status) {
            self.redirect = Some((url.to_owned(), status));
        }
    }
    fn host_query_posts(&mut self, query: &HostPostQuery) -> Vec<HostPostSummary> {
        self.query_count += 1;
        let limit = query.limit.max(1);
        // `post_status` is a comma-separated list; `None` means `publish`.
        let statuses: Vec<&str> = query
            .post_status
            .as_deref()
            .unwrap_or("publish")
            .split(',')
            .map(str::trim)
            .filter(|status| !status.is_empty())
            .collect();
        let mut matches: Vec<&MockPost> = self
            .posts
            .iter()
            .filter(|post| statuses.contains(&post.status.as_str()))
            .filter(|post| post.post_type == query.post_type)
            .filter(|post| query.slug.as_ref().is_none_or(|slug| &post.slug == slug))
            .filter(|post| query.post_parent.is_none_or(|parent| post.parent == parent))
            .filter(|post| match (&query.meta_key, &query.meta_value) {
                (Some(key), Some(value)) => self
                    .postmeta
                    .get(&(post.id, key.clone()))
                    .is_some_and(|stored| stored == value),
                (Some(key), None) => self.postmeta.contains_key(&(post.id, key.clone())),
                _ => true,
            })
            .collect();

        // Mirrors the runtime defaults (`menu_order ID ASC`); `menu_order` is 0
        // here, so the default order is by id.
        // Replicates `meta_value_num` in the real `WpQuery`: MySQL casts the
        // stored value with `+0`, so a value with a non-numeric prefix (`#123`)
        // sorts as `0` and lands at the bottom. The plugin's `max()` still
        // reduces every value to its digits, so the order is not the source of
        // truth for the next number.
        let numeric_meta = |post: &MockPost| -> i64 {
            let key = query.meta_key.as_deref().unwrap_or_default();
            self.postmeta
                .get(&(post.id, key.to_owned()))
                .map(|stored| {
                    let trimmed = stored.trim_start();
                    let (sign, rest) = match trimmed.strip_prefix('-') {
                        Some(rest) => (-1, rest),
                        None => (1, trimmed.strip_prefix('+').unwrap_or(trimmed)),
                    };
                    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
                    sign * digits.parse::<i64>().unwrap_or(0)
                })
                .unwrap_or(0)
        };
        match query.orderby.as_deref() {
            Some("title") => matches.sort_by_key(|post| post.title.to_lowercase()),
            Some("meta_value_num") => matches.sort_by_key(|post| numeric_meta(post)),
            _ => matches.sort_by_key(|post| post.id),
        }
        if query
            .order
            .as_deref()
            .is_some_and(|order| order.eq_ignore_ascii_case("DESC"))
        {
            matches.reverse();
        }
        matches
            .into_iter()
            .take(limit)
            .map(|post| HostPostSummary {
                id: post.id,
                title: post.title.clone(),
                slug: post.slug.clone(),
                url: post.url.clone(),
                post_type: post.post_type.clone(),
                status: post.status.clone(),
            })
            .collect()
    }
    fn host_theme_json_dirs(&mut self) -> Vec<PathBuf> {
        Vec::new()
    }
}

impl wprs_http_client::HttpContext for TestCtx {
    fn home_url(&mut self) -> String {
        "https://example.test".to_string()
    }
    fn site_url(&mut self) -> String {
        "https://example.test".to_string()
    }
    fn wp_version(&self) -> &str {
        "6.8"
    }
    fn http_config(&self) -> wprs_http_client::HttpConfig {
        wprs_http_client::HttpConfig::default()
    }
    fn temp_dir(&self) -> PathBuf {
        PathBuf::from("/tmp")
    }
}

// ---------------------------------------------------------------------------
// Mock de `pre_http_request`
// ---------------------------------------------------------------------------

/// Petición HTTP capturada por [`mock_http`].
///
/// `wprs-http-client` no expone el cuerpo a `pre_http_request`, así que el
/// contrato del payload se ancla con tests del constructor correspondiente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CapturedRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
}

/// Texto de un valor PHP no escalar.
pub(crate) fn php_value_str(value: &Value) -> String {
    String::from_utf8_lossy(&value.to_string_bytes()).into_owned()
}

/// Respuesta falsa con la forma que devuelve `pre_http_request`.
pub(crate) fn http_response_value(status: u16, body: &str) -> Value {
    let mut arr = wprs_php::PhpArray::new();
    arr.insert(
        wprs_php::Key::from_bytes(b"body".to_vec()),
        Value::String(body.as_bytes().to_vec()),
    );
    let mut resp = wprs_php::PhpArray::new();
    resp.insert(
        wprs_php::Key::from_bytes(b"code".to_vec()),
        Value::Int(i64::from(status)),
    );
    resp.insert(
        wprs_php::Key::from_bytes(b"message".to_vec()),
        Value::String(b"OK".to_vec()),
    );
    arr.insert(
        wprs_php::Key::from_bytes(b"response".to_vec()),
        Value::Array(resp),
    );
    Value::Array(arr)
}

/// Instala un `pre_http_request` que captura la petición y responde con
/// `responses` en orden (la última se repite).
pub(crate) fn mock_http(
    cx: &mut TestCtx,
    responses: Vec<Value>,
) -> Arc<Mutex<Vec<CapturedRequest>>> {
    let captured = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&captured);
    let responses = Arc::new(responses);
    wprs_sdk::hooks::add_filter_dynamic(cx, "pre_http_request", 10, 3, move |_cx, args| {
        let url = args.get(2).map(php_value_str).unwrap_or_default();
        let Some(Value::Array(parsed)) = args.get(1) else {
            return http_response_value(500, "no args");
        };
        let method = parsed
            .get_bytes(b"method")
            .map(php_value_str)
            .unwrap_or_default();
        let mut headers = Vec::new();
        if let Some(Value::Array(raw)) = parsed.get_bytes(b"headers") {
            for (key, value) in raw.iter() {
                if let wprs_php::Key::String(name) = key {
                    headers.push((
                        String::from_utf8_lossy(name).into_owned(),
                        php_value_str(value),
                    ));
                }
            }
        }
        if let Ok(mut guard) = sink.lock() {
            guard.push(CapturedRequest {
                method,
                url,
                headers,
            });
        }
        let index = sink.lock().map(|guard| guard.len() - 1).unwrap_or(0);
        responses
            .get(index)
            .cloned()
            .unwrap_or_else(|| responses.last().cloned().unwrap_or(Value::Null))
    });
    captured
}
