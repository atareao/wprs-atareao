//! S2.0: dynamic post types with an archive generate WordPress's top rules
//! and a single permastruct without touching the built-in rule set.
//!
//! `install_content` is process-global, so the install and every assertion
//! live in this single test binary.

use std::collections::HashMap;
use std::sync::Arc;

use wprs_cache::ObjectCache;
use wprs_formatting::OptionSanitizeContext;
use wprs_formatting::entities::EntityTables;
use wprs_formatting::escaping::EscapeContext;
use wprs_formatting::kses::{KsesContext, KsesState};
use wprs_formatting::protocols::{ProtocolContext, ProtocolState};
use wprs_formatting::url::UrlContext;
use wprs_formatting::utf8::Utf8Context;
use wprs_hooks::{Callback, HookContext, Hooks};
use wprs_model::post_defs::{ContentDefs, PostTypeDef};
use wprs_model::registry;
use wprs_options::{Flags, OptionError, OptionsContext, OptionsWriteContext, Rows};
use wprs_php::{Key, PhpArray, Value};
use wprs_query::rewrite::{Matcher, Rewrite};
use wprs_query::wp::{Request, Wp};
use wprs_query::{QueryContext, QueryError, Row};

static INSTALL: std::sync::Once = std::sync::Once::new();

fn install_defs() {
    INSTALL.call_once(|| {
        let defs = ContentDefs {
            post_types: vec![
                def("tutorial", Some("tutorial"), Some("tutoriales"), true),
                {
                    let mut capitulo =
                        def("capitulo", Some("tutorial/%tutorial_slug%"), None, false);
                    capitulo.query_var = Some("capitulo".to_owned());
                    capitulo
                },
                // `query_var = None`: the single rule already emits
                // `post_type=nota&name=`, so it does not need the public list.
                def("nota", Some("nota"), None, false),
                // `query_var = Some(...)`: the single rule emits `guia=<slug>`,
                // so only the core can keep the var and map it back to
                // `post_type` + `name`.
                {
                    let mut guia = def("guia", Some("guia"), None, false);
                    guia.query_var = Some("guia".to_owned());
                    guia
                },
                // A CPT whose `query_var` collides with a built-in (`name`)
                // must not hijack `?name=`.
                {
                    let mut colision = def("colision", Some("colision"), None, false);
                    colision.query_var = Some("name".to_owned());
                    colision
                },
            ],
            taxonomies: Vec::new(),
        };
        assert_eq!(registry::install_content(&defs), Ok(()));
    });
}

fn def(name: &str, rewrite: Option<&str>, archive: Option<&str>, has_archive: bool) -> PostTypeDef {
    let mut def = PostTypeDef::new(name).expect("valid post type");
    def.public = true;
    def.publicly_queryable = true;
    def.has_archive = has_archive;
    def.rewrite_slug = rewrite.map(str::to_owned);
    def.archive_slug = archive.map(str::to_owned);
    def
}

#[test]
fn dynamic_post_types_generate_archive_rules_and_single_permastruct() {
    install_defs();

    let rw = Rewrite::new("/%postname%/", "", "", 0, true);
    let rules = rw.rewrite_rules();
    let find = |rule: &str| {
        rules
            .0
            .iter()
            .find(|(key, _)| key == rule)
            .map(|(_, value)| value.clone())
    };

    // Four archive rules, expressed exactly as add_rewrite_rule(..., 'top').
    assert_eq!(
        find("tutoriales/?$").as_deref(),
        Some("index.php?post_type=tutorial")
    );
    assert_eq!(
        find("tutoriales/page/?([0-9]{1,})/?$").as_deref(),
        Some("index.php?post_type=tutorial&paged=$matches[1]")
    );
    assert_eq!(
        find("tutoriales/feed/(feed|rdf|rss|rss2|atom)/?$").as_deref(),
        Some("index.php?post_type=tutorial&feed=$matches[1]")
    );
    assert_eq!(
        find("tutoriales/(feed|rdf|rss|rss2|atom)/?$").as_deref(),
        Some("index.php?post_type=tutorial&feed=$matches[1]")
    );

    // `/tutoriales/` and `/tutoriales/page/2/` resolve through those rules.
    let mut matcher = Matcher::new();
    assert_eq!(
        matcher.matches("tutoriales/?$", b"tutoriales/"),
        Some(vec![b"tutoriales/".to_vec()])
    );
    assert_eq!(
        matcher.matches("tutoriales/page/?([0-9]{1,})/?$", b"tutoriales/page/2/"),
        Some(vec![b"tutoriales/page/2/".to_vec(), b"2".to_vec()])
    );

    // Single permastruct: {permalink_base}/%{name}%.
    assert_eq!(
        rw.extra_permastruct("tutorial"),
        Some("tutorial/%tutorial%")
    );
    assert_eq!(
        rw.extra_permastruct("capitulo"),
        Some("tutorial/%tutorial_slug%/%capitulo%")
    );

    // Built-ins keep their rules: `post` has no archive and no extra permastruct.
    assert!(rw.extra_permastruct("post").is_none());
    assert!(
        !rules
            .0
            .iter()
            .any(|(_, value)| value.contains("post_type=post"))
    );
    assert!(
        rules
            .0
            .iter()
            .any(|(_, value)| value.starts_with("index.php?name="))
    );
}

#[test]
fn pathinfo_permalinks_prefix_archive_rules_with_the_root() {
    install_defs();
    // The PATHINFO form must place `index.php/` in front of
    // every archive rule, exactly as `add_permastruct` does for the single.
    let rw = Rewrite::new("/index.php/%postname%/", "", "", 0, true);
    let rules = rw.rewrite_rules();
    let find = |rule: &str| {
        rules
            .0
            .iter()
            .find(|(key, _)| key == rule)
            .map(|(_, value)| value.clone())
    };

    assert_eq!(
        find("index.php/tutoriales/?$").as_deref(),
        Some("index.php?post_type=tutorial")
    );
    assert_eq!(
        find("index.php/tutoriales/page/?([0-9]{1,})/?$").as_deref(),
        Some("index.php?post_type=tutorial&paged=$matches[1]")
    );
    assert_eq!(
        find("index.php/tutoriales/feed/(feed|rdf|rss|rss2|atom)/?$").as_deref(),
        Some("index.php?post_type=tutorial&feed=$matches[1]")
    );
    assert_eq!(
        find("index.php/tutoriales/(feed|rdf|rss|rss2|atom)/?$").as_deref(),
        Some("index.php?post_type=tutorial&feed=$matches[1]")
    );
}

#[test]
fn single_tag_query_uses_query_var_or_falls_back_to_post_type_and_name() {
    install_defs();
    // tutorial has query_var None, capitulo sets it. The rewrite tag must
    // follow WordPress: `add_rewrite_tag( "%type%", ..., $query_var ?
    // "$query_var=" : "post_type=$type&name=" )`.
    let rw = Rewrite::new("/%postname%/", "", "", 0, true);
    let tag_query = |tag: &str| {
        let index = rw
            .rewrite_code()
            .iter()
            .position(|code| code == tag)
            .unwrap_or_else(|| panic!("tag {tag} registered"));
        rw.query_replace()[index].clone()
    };

    assert_eq!(tag_query("%tutorial%"), "post_type=tutorial&name=");
    assert_eq!(tag_query("%capitulo%"), "capitulo=");
}

fn var(array: &PhpArray, name: &str) -> Option<String> {
    match array.get(&Key::from_bytes(name.as_bytes().to_vec()))? {
        Value::String(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        Value::Int(number) => Some(number.to_string()),
        _ => None,
    }
}

/// `register_post_type()` calls `$wp->add_query_var( $args->query_var )`, so the
/// core must make every viewable post type's `query_var` public on its own: a
/// plugin never registers it by hand. Without that, the `tutorial=<slug>` var
/// produced by the single rule is dropped and `/tutorial/<slug>/` 404s.
#[test]
fn parse_request_makes_the_post_type_query_var_public() {
    install_defs();
    let mut ctx = TestCtx::new();
    let get = PhpArray::new();
    let post = PhpArray::new();
    let request = Request {
        get: &get,
        post: &post,
        path: "/guia/guia-uno/",
        script: "index.php",
    };
    let mut wp = Wp::default();
    assert!(matches!(wp.parse_request(&mut ctx, &request), Ok(true)));

    assert_eq!(var(&wp.query_vars, "post_type").as_deref(), Some("guia"));
    assert_eq!(var(&wp.query_vars, "name").as_deref(), Some("guia-uno"));
}

/// The `query_var = None` path must keep resolving: its rule already rewrites to
/// `post_type=<type>&name=<slug>`, both core public query vars.
#[test]
fn parse_request_resolves_a_single_without_query_var() {
    install_defs();
    let mut ctx = TestCtx::new();
    let get = PhpArray::new();
    let post = PhpArray::new();
    let request = Request {
        get: &get,
        post: &post,
        path: "/nota/nota-uno/",
        script: "index.php",
    };
    let mut wp = Wp::default();
    assert!(matches!(wp.parse_request(&mut ctx, &request), Ok(true)));

    assert_eq!(var(&wp.query_vars, "post_type").as_deref(), Some("nota"));
    assert_eq!(var(&wp.query_vars, "name").as_deref(), Some("nota-uno"));
}

/// WP adds each post type `query_var` with `add_query_var()` during
/// `register_post_type()`, so the `query_vars` filter sees the complete list and
/// can drop a var. If the var were appended after the filter instead, a plugin
/// could not remove it.
#[test]
fn query_vars_filter_sees_and_can_drop_a_post_type_query_var() {
    install_defs();
    let mut ctx = TestCtx::new();
    ctx.hooks().add(
        "query_vars",
        "drop-guia",
        10,
        Callback {
            function: Arc::new(|_ctx: &mut TestCtx, args: &[Value]| {
                let Value::Array(list) = &args[0] else {
                    return args[0].clone();
                };
                let mut kept = PhpArray::new();
                for (key, value) in list.iter() {
                    if !matches!(value, Value::String(slug) if slug.as_slice() == b"guia") {
                        kept.insert(key.clone(), value.clone());
                    }
                }
                Value::Array(kept)
            }),
            accepted_args: 1,
        },
    );

    let get = PhpArray::new();
    let post = PhpArray::new();
    let request = Request {
        get: &get,
        post: &post,
        path: "/guia/guia-uno/",
        script: "index.php",
    };
    let mut wp = Wp::default();
    assert!(matches!(wp.parse_request(&mut ctx, &request), Ok(true)));

    // The filter dropped `guia`, so its rewrite var is discarded and the
    // request does not resolve to the `guia` post type.
    assert!(var(&wp.query_vars, "guia").is_none());
    assert!(var(&wp.query_vars, "post_type").is_none());
}

/// A post type whose `query_var` collides with a built-in (`name`) must not
/// hijack that built-in: `?name=x` stays a plain `name` query instead of
/// becoming `post_type=<type>&name=x`.
#[test]
fn a_post_type_query_var_colliding_with_a_builtin_does_not_hijack_it() {
    install_defs();
    let mut ctx = TestCtx::new();
    let mut get = PhpArray::new();
    get.insert(
        Key::from_bytes(b"name".to_vec()),
        Value::String(b"cualquiera".to_vec()),
    );
    let post = PhpArray::new();
    let request = Request {
        get: &get,
        post: &post,
        path: "/",
        script: "index.php",
    };
    let mut wp = Wp::default();
    assert!(matches!(wp.parse_request(&mut ctx, &request), Ok(true)));

    assert_eq!(
        var(&wp.query_vars, "name").as_deref(),
        Some("cualquiera"),
        "?name= must keep its built-in meaning"
    );
    assert!(
        var(&wp.query_vars, "post_type").is_none(),
        "a colliding query_var must not turn ?name= into a post type query"
    );
}

/// Minimal request context: options, hooks and cache needed by
/// `Wp::parse_request` / `Rewrite::load`, plus the query trait defaults.
struct TestCtx {
    hooks: Hooks<Self>,
    cache: ObjectCache,
    entities: EntityTables,
    kses: KsesState<OptionError>,
    protocols: ProtocolState,
    utf8: Option<bool>,
    options: HashMap<Vec<u8>, Vec<u8>>,
}

impl TestCtx {
    fn new() -> Self {
        let mut options = HashMap::new();
        options.insert(b"home".to_vec(), b"http://example.test".to_vec());
        options.insert(b"siteurl".to_vec(), b"http://example.test".to_vec());
        options.insert(b"permalink_structure".to_vec(), b"/%postname%/".to_vec());
        Self {
            hooks: Hooks::default(),
            cache: ObjectCache::default(),
            entities: EntityTables::default(),
            kses: KsesState::default(),
            protocols: ProtocolState::default(),
            utf8: Some(true),
            options,
        }
    }
}

impl HookContext for TestCtx {
    fn hooks(&mut self) -> &mut Hooks<Self> {
        &mut self.hooks
    }
}

impl ProtocolContext for TestCtx {
    fn protocol_state(&mut self) -> &mut ProtocolState {
        &mut self.protocols
    }
}

impl Utf8Context for TestCtx {
    type Error = OptionError;
    fn blog_charset(&mut self) -> Result<Value, Self::Error> {
        Ok(Value::String(b"UTF-8".to_vec()))
    }
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8
    }
}

impl EscapeContext for TestCtx {
    fn entity_tables(&self) -> &EntityTables {
        &self.entities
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

impl OptionSanitizeContext for TestCtx {}

impl OptionsContext for TestCtx {
    fn cache(&mut self) -> &mut ObjectCache {
        &mut self.cache
    }
    fn option_flags(&self) -> Flags {
        Flags::default()
    }
    fn option_rows(&mut self, _: Option<&[Vec<u8>]>) -> Result<Rows, OptionError> {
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

impl QueryContext for TestCtx {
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
