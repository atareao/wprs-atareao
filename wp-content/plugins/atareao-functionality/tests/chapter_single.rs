//! End-to-end scenario 4: the core-derived `capitulo` permastruct (built from
//! [`PostTypeDef::rewrite_slug`](wprs_sdk::model::post_defs::PostTypeDef)) plus
//! the plugin `%tutorial_slug%` tag resolve a chapter single through the real
//! `Wp::parse_request`.
//!
//! `install_content` is process-global and can only run once, so this file is a
//! separate test binary: it owns its registry and the plugin's unit-test binary
//! stays free of installed content. The shared mock is included with `#[path]`
//! to avoid duplicating it.

#[path = "../src/test_support.rs"]
#[allow(dead_code)]
mod test_support;

use test_support::TestCtx;
use wprs_plugin_atareao_functionality::AtareaoFunctionalityPlugin;
use wprs_plugin_atareao_functionality::cpts;
use wprs_sdk::Plugin;
use wprs_sdk::model::post_defs::ContentDefs;
use wprs_sdk::model::registry;
use wprs_sdk::php::{Key, PhpArray, Value};
use wprs_sdk::query::wp::{Request, Wp};

static INSTALL: std::sync::Once = std::sync::Once::new();

fn install_defs() {
    INSTALL.call_once(|| {
        let defs = ContentDefs {
            post_types: cpts::defs(),
            taxonomies: Vec::new(),
        };
        assert_eq!(registry::install_content(&defs), Ok(()));
    });
}

fn var(array: &PhpArray, name: &str) -> Option<String> {
    match array.get(&Key::from_bytes(name.as_bytes().to_vec()))? {
        Value::String(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        Value::Int(number) => Some(number.to_string()),
        _ => None,
    }
}

#[test]
fn parse_request_resolves_a_chapter_single_through_the_core_permastruct() {
    install_defs();

    let mut cx = TestCtx::new();
    AtareaoFunctionalityPlugin.load(&mut cx);

    let get = PhpArray::new();
    let post = PhpArray::new();
    let request = Request {
        get: &get,
        post: &post,
        path: "/tutorial/linux-basico/que-es-opencode/",
        script: "index.php",
    };
    let mut wp = Wp::default();
    assert!(matches!(wp.parse_request(&mut cx, &request), Ok(true)));

    assert_eq!(
        var(&wp.query_vars, "post_type").as_deref(),
        Some("capitulo")
    );
    assert_eq!(
        var(&wp.query_vars, "name").as_deref(),
        Some("que-es-opencode")
    );
    assert_eq!(
        var(&wp.query_vars, "tutorial_slug").as_deref(),
        Some("linux-basico")
    );
}

/// A plain CPT single must resolve without the plugin registering
/// `tutorial` as a query var: `register_post_type()` makes it public in core.
#[test]
fn parse_request_resolves_a_plain_cpt_single_without_a_manual_query_var() {
    install_defs();

    let mut cx = TestCtx::new();
    AtareaoFunctionalityPlugin.load(&mut cx);

    let get = PhpArray::new();
    let post = PhpArray::new();
    let request = Request {
        get: &get,
        post: &post,
        path: "/tutorial/linux-basico/",
        script: "index.php",
    };
    let mut wp = Wp::default();
    assert!(matches!(wp.parse_request(&mut cx, &request), Ok(true)));

    assert_eq!(
        var(&wp.query_vars, "post_type").as_deref(),
        Some("tutorial")
    );
    assert_eq!(var(&wp.query_vars, "name").as_deref(), Some("linux-basico"));
}

/// Resolve `path` through the plugin's rewrites and the real `Wp::parse_request`.
fn resolve(path: &str) -> Wp {
    install_defs();
    let mut cx = TestCtx::new();
    AtareaoFunctionalityPlugin.load(&mut cx);
    let get = PhpArray::new();
    let post = PhpArray::new();
    let request = Request {
        get: &get,
        post: &post,
        path,
        script: "index.php",
    };
    let mut wp = Wp::default();
    assert!(matches!(wp.parse_request(&mut cx, &request), Ok(true)));
    wp
}

/// The plugin's numeric chapter rule is registered `top`, so it wins over the
/// chapter permastruct and the tutorial single: `/tutorial/<slug>/<n>/` is a
/// chapter number, not a chapter slug.
#[test]
fn numeric_chapter_rule_wins_over_the_permastructs() {
    let wp = resolve("/tutorial/linux-basico/3/");

    assert_eq!(var(&wp.query_vars, "chapter").as_deref(), Some("3"));
    assert_eq!(
        var(&wp.query_vars, "tutorial_slug").as_deref(),
        Some("linux-basico")
    );
    assert!(
        var(&wp.query_vars, "capitulo").is_none(),
        "the numeric rule must not also resolve a chapter single"
    );
}

/// `/tutorial/<slug>/page/<n>/` resolves through the shallow `tutorial`
/// permastruct (`tutorial=<slug>&paged=<n>`). The chapter permastruct's
/// intermediate `tutorial/([^/]+)/page/...` rule produces the same regex, so
/// the shallow permastruct must merge after it to win.
#[test]
fn tutorial_pagination_resolves_through_the_shallow_permastruct() {
    let wp = resolve("/tutorial/linux-basico/page/2/");

    assert_eq!(
        var(&wp.query_vars, "tutorial").as_deref(),
        Some("linux-basico")
    );
    assert_eq!(var(&wp.query_vars, "paged").as_deref(), Some("2"));
    assert!(
        var(&wp.query_vars, "tutorial_slug").is_none(),
        "the chapter permastruct's intermediate rule must not win"
    );
}

/// `/tutorial/<slug>/<chapter>/page/<n>/` resolves the chapter single through
/// the derived chapter permastruct, carrying both the parent slug and `paged`.
#[test]
fn chapter_single_resolves_with_pagination() {
    let wp = resolve("/tutorial/linux-basico/capitulo-3/page/2/");

    assert_eq!(
        var(&wp.query_vars, "post_type").as_deref(),
        Some("capitulo")
    );
    assert_eq!(var(&wp.query_vars, "name").as_deref(), Some("capitulo-3"));
    assert_eq!(
        var(&wp.query_vars, "tutorial_slug").as_deref(),
        Some("linux-basico")
    );
    assert_eq!(var(&wp.query_vars, "paged").as_deref(), Some("2"));
}
