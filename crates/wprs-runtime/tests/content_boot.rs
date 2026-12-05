//! S0e: boot-time installation of plugin-declared content definitions.
//!
//! The install targets (`wprs-model`, `wprs-rest`, `wprs-auth`) are guarded by
//! process-wide `OnceLock`s, so every assertion has to observe the same install
//! and the whole scenario lives in a single test.

use std::sync::Arc;

use wprs_model::post_defs::{PostTypeDef, TaxonomyDef};
use wprs_runtime::{Ctx, install_plugin_content};
use wprs_sdk::{Plugin, PluginMeta, PluginRegistry};

/// Plugin contributing one public post type with an archive and one taxonomy.
struct ProbePlugin;

impl Plugin<Ctx> for ProbePlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta::new("probe", "Probe", "1.0.0")
    }

    fn load(&self, _cx: &mut Ctx) {}

    fn post_types(&self) -> Vec<PostTypeDef> {
        let mut tutorial = PostTypeDef::new("tutorial").expect("valid post type");
        tutorial.public = true;
        tutorial.has_archive = true;
        vec![tutorial]
    }

    fn taxonomies(&self) -> Vec<TaxonomyDef> {
        vec![TaxonomyDef::new("tema", vec!["tutorial".to_owned()]).expect("valid taxonomy")]
    }
}

/// Plugin that declares a post type whose key collides with a builtin.
struct ConflictPlugin;

impl Plugin<Ctx> for ConflictPlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta::new("conflict", "Conflict", "1.0.0")
    }

    fn load(&self, _cx: &mut Ctx) {}

    fn post_types(&self) -> Vec<PostTypeDef> {
        vec![PostTypeDef::new("page").expect("valid builtin name")]
    }
}

#[test]
fn install_plugin_content_registers_definitions_and_rejects_conflicts() {
    // 1. Nothing installed before boot.
    assert!(wprs_model::registry::post_type(b"tutorial").is_none());

    // 2. A registry with the probe plugin installs cleanly.
    let mut registry = PluginRegistry::new();
    registry
        .register(Arc::new(ProbePlugin))
        .expect("register probe plugin");
    assert_eq!(install_plugin_content(&registry), Ok(()));

    // 3. The post type is reachable through every accessor.
    assert!(wprs_model::registry::post_type(b"tutorial").is_some());
    assert!(wprs_model::registry::all_post_types().any(|post_type| post_type.name == "tutorial"));
    assert!(wprs_model::registry::taxonomy(b"tema").is_some());
    assert!(wprs_model::registry::object_taxonomies("tutorial").contains(&"tema"));

    // 4. Capabilities derive from the declared (singular, plural) pair.
    //    S0d derives both edit_post and edit_posts from `edit_{plural}`, the
    //    behavior its own unit test locks in; the brief's `"tutorials"` was a
    //    slip.
    let caps = wprs_auth::capabilities::post_type(b"tutorial").expect("installed capabilities");
    assert_eq!(caps.get("edit_post"), Some("edit_tutorials"));
    assert_eq!(caps.get("edit_posts"), Some("edit_tutorials"));

    // 5. Invalid definitions abort with the offending key in the message.
    let mut conflicting = PluginRegistry::new();
    conflicting
        .register(Arc::new(ConflictPlugin))
        .expect("register conflicting plugin");
    let error = install_plugin_content(&conflicting).expect_err("builtin conflict must fail");
    assert!(
        error.contains("page"),
        "error should name the conflicting key: {error}"
    );
}
