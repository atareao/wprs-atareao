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
