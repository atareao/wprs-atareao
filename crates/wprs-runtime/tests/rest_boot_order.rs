//! Boot-order invariant for the composed REST route table (issue #4, PLAN-009
//! 6.2 / D8).
//!
//! `wprs_rest::compiled_routes()` compiles the builtins + overlay table lazily
//! and exactly once, so the plugin content must be installed before the first
//! request. This binary owns the process-wide overlays, so the whole scenario
//! lives in a single `#[test]` (mirrors `dynamic_rest_routes.rs`).
//!
//! Run with `cargo test -p wprs-runtime --features sqlite --test rest_boot_order`.

#![cfg(feature = "sqlite")]

mod common;

use std::sync::Arc;

use common::{Site, body_array, expect_status};
use wprs_model::post_defs::{PostTypeDef, TaxonomyDef};
use wprs_runtime::{Ctx, install_plugin_content};
use wprs_sdk::{Plugin, PluginMeta, PluginRegistry};

/// The plugin fixture: one REST-visible CPT and one taxonomy.
struct BootOrderPlugin;

impl Plugin<Ctx> for BootOrderPlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta::new("boot-order", "Boot Order", "1.0.0")
    }

    fn load(&self, _cx: &mut Ctx) {}

    fn post_types(&self) -> Vec<PostTypeDef> {
        let mut podcast = PostTypeDef::new("podcast").expect("podcast is a valid key");
        podcast.rest_base = Some("podcast".to_owned());
        vec![podcast]
    }

    fn taxonomies(&self) -> Vec<TaxonomyDef> {
        let mut tema = TaxonomyDef::new("tema", vec!["podcast".to_owned()]).expect("tema");
        tema.rest_base = Some("temas".to_owned());
        vec![tema]
    }
}

#[test]
fn content_is_installed_before_the_route_table_is_compiled() {
    let mut registry = PluginRegistry::new();
    registry
        .register(Arc::new(BootOrderPlugin))
        .expect("register the boot order plugin");

    install_plugin_content(&registry).expect("install the plugin content");
    assert!(
        !wprs_rest::route_table_compiled(),
        "installing the content must not compile the route table"
    );

    let site = Site::new("boot-order", |_, _| {});

    // The first request compiles the table; both dynamic origins must be there.
    let reply = site.request("GET", b"/wp/v2/podcast", b"", None, None);
    expect_status(&reply, 200).expect("the dynamic post type collection is routed");
    assert!(
        body_array(&reply)
            .expect("the collection body is a JSON array")
            .is_empty(),
        "a fresh site has no podcasts"
    );
    assert!(
        wprs_rest::route_table_compiled(),
        "serving a request must compile the route table"
    );

    let reply = site.request("GET", b"/wp/v2/temas", b"", None, None);
    expect_status(&reply, 200).expect("the dynamic taxonomy collection is routed");
}
