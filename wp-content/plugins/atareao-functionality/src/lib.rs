#![forbid(unsafe_code)]
//! **Atareao Functionality** (`wprs-plugin-atareao-functionality`) — the
//! atareao.es content layer for WPRS.
//!
//! This crate is compiled into the `wprs` binary and contributes the site's
//! content model:
//!
//! - Five custom post types: `tutorial`, `capitulo`, `aplicacion`, `podcast`
//!   and `software` (see [`cpts`]).
//! - Rewrite rules, permalinks and redirects for the atareao.es URL map (see
//!   [`rewrites`]).
//! - Later stages add meta boxes, REST fields, block bindings, shortcodes,
//!   admin pages and the Matrix contact form.
//!
//! # S1/S2 scope and deviations from `specs/plugin-core`
//!
//! - S0 replaced the spec's imperative `register_post_type(cx, …)` with a
//!   declarative surface: [`Plugin::post_types`] returns [`PostTypeDef`]s and
//!   the core installs them once at boot. [`Plugin::load`] therefore does not
//!   register the content model again; it only adds the per-request rewrites.
//! - The core derives each type's single permastruct and archive from the
//!   [`PostTypeDef`] (S2.0), so the plugin declares `archive_slug`
//!   (`tutoriales`, `aplicaciones`) and `map_meta_cap` in [`cpts`] instead of
//!   registering archives by hand.
//! - [`AtareaoContext`] builds on `WprsCfContext` and `WprsSecurityContext`,
//!   both blanket-implemented over `PluginHost`.
//!
//! # REST bases
//!
//! The legacy site does not declare `rest_base`, so WordPress uses the
//! singular post type name:
//!
//! | CPT          | `rest_base`  |
//! |--------------|--------------|
//! | `tutorial`   | `tutorial`   |
//! | `capitulo`   | `capitulo`   |
//! | `aplicacion` | `aplicacion` |
//! | `podcast`    | `podcast`    |
//! | `software`   | `software`   |

pub mod context;
pub mod cpts;
pub mod rewrites;

#[cfg(test)]
pub(crate) mod test_support;

pub use context::AtareaoContext;

use wprs_sdk::Plugin;
use wprs_sdk::PluginMeta;
use wprs_sdk::model::post_defs::PostTypeDef;

/// Compiled-in Atareao Functionality plugin
/// (`atareao-functionality/atareao-functionality.php`).
#[derive(Debug, Default, Clone, Copy)]
pub struct AtareaoFunctionalityPlugin;

impl AtareaoFunctionalityPlugin {
    /// Plugin folder slug under `wp-content/plugins/`.
    pub const SLUG: &'static str = "atareao-functionality";
    /// WordPress plugin file identifier used by `wp-admin` and the CLI.
    pub const FILE: &'static str = "atareao-functionality/atareao-functionality.php";
    /// Plugin version, mirrored by `Cargo.toml` and the PHP stub header.
    pub const VERSION: &'static str = "2.0.0";

    /// Build the plugin metadata shown in `wp-admin/plugins.php`, REST and CLI.
    pub fn plugin_meta() -> PluginMeta {
        PluginMeta::new(Self::SLUG, "Atareao Functionality", Self::VERSION)
            .with_file(Self::FILE)
            .with_author("Lorenzo")
            .with_description(
                "CPTs, rewrites, meta boxes, REST fields, integrations for atareao.es",
            )
            .with_text_domain(Self::SLUG)
    }
}

/// `C` is bound to [`AtareaoContext`] because `load` registers rewrite filters
/// through the host extension and hook registries.
impl<C: AtareaoContext + 'static> Plugin<C> for AtareaoFunctionalityPlugin {
    fn meta(&self) -> PluginMeta {
        Self::plugin_meta()
    }

    fn load(&self, cx: &mut C) {
        rewrites::register(cx);
    }

    fn post_types(&self) -> Vec<PostTypeDef> {
        cpts::defs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCtx;
    use std::sync::Arc;
    use wprs_sdk::model::post_defs::ContentDefsError;
    use wprs_sdk::{ExtensionContext, PluginError, PluginRegistry};

    #[test]
    fn plugin_meta_matches_the_php_header() {
        let meta = AtareaoFunctionalityPlugin::plugin_meta();
        assert_eq!(meta.slug, "atareao-functionality");
        assert_eq!(meta.file, "atareao-functionality/atareao-functionality.php");
        assert_eq!(meta.name, "Atareao Functionality");
        assert_eq!(meta.version, "2.0.0");
        assert_eq!(meta.author, "Lorenzo");
        assert_eq!(meta.text_domain, "atareao-functionality");

        let php = include_str!("../atareao-functionality.php");
        assert!(php.contains("Plugin Name: Atareao Functionality"));
        assert!(php.contains("Version: 2.0.0"));
        assert!(php.contains("Author: Lorenzo"));
        assert!(php.contains("Text Domain: atareao-functionality"));
    }

    #[test]
    fn plugin_registers_once_in_a_plugin_registry() {
        let mut registry = PluginRegistry::<TestCtx>::new();
        registry
            .register(Arc::new(AtareaoFunctionalityPlugin))
            .expect("first registration must succeed");
        assert_eq!(registry.len(), 1);

        assert_eq!(
            registry.register(Arc::new(AtareaoFunctionalityPlugin)),
            Err(PluginError::DuplicateSlug(
                AtareaoFunctionalityPlugin::SLUG.to_owned()
            ))
        );
    }

    #[test]
    fn content_defs_aggregate_the_five_post_types() {
        let mut registry = PluginRegistry::<TestCtx>::new();
        registry
            .register(Arc::new(AtareaoFunctionalityPlugin))
            .expect("register plugin");

        let defs = registry
            .content_defs()
            .expect("the five definitions must be valid and unique");
        let names: Vec<&str> = defs
            .post_types
            .iter()
            .map(|def| def.name.as_str())
            .collect();

        assert_eq!(
            names,
            ["tutorial", "capitulo", "aplicacion", "podcast", "software"]
        );
        assert!(defs.taxonomies.is_empty());
    }

    #[test]
    fn duplicate_post_type_across_plugins_is_rejected() {
        struct OtherPlugin;

        impl Plugin<TestCtx> for OtherPlugin {
            fn meta(&self) -> PluginMeta {
                PluginMeta::new("other-plugin", "Other Plugin", "1.0.0")
            }

            fn load(&self, _cx: &mut TestCtx) {}

            fn post_types(&self) -> Vec<PostTypeDef> {
                cpts::defs()
            }
        }

        let mut registry = PluginRegistry::<TestCtx>::new();
        registry
            .register(Arc::new(AtareaoFunctionalityPlugin))
            .expect("register atareao plugin");
        registry
            .register(Arc::new(OtherPlugin))
            .expect("register other plugin");

        assert_eq!(
            registry.content_defs(),
            Err(ContentDefsError::DuplicatePostType {
                name: "tutorial".to_owned(),
                owners: vec![
                    AtareaoFunctionalityPlugin::SLUG.to_owned(),
                    "other-plugin".to_owned(),
                ],
            })
        );
    }

    #[test]
    fn load_registers_the_rewrite_surface() {
        let mut registry = PluginRegistry::<TestCtx>::new();
        registry
            .register(Arc::new(AtareaoFunctionalityPlugin))
            .expect("register plugin");

        let mut cx = TestCtx::new();
        let errors = registry.load_active(&[AtareaoFunctionalityPlugin::FILE.to_owned()], &mut cx);
        assert!(errors.is_empty(), "load must not fail: {errors:?}");

        let ext = cx.extensions_ref();
        assert_eq!(
            ext.query_vars(),
            ["tutorial_slug", "chapter", "episode_number", "season"]
        );
        // The core derives the `capitulo` permastruct from `rewrite_slug`; the
        // plugin must not add a second copy.
        assert!(ext.rewrite_extras.permastructs.is_empty());
        assert!(
            ext.rewrite_extras
                .tags
                .iter()
                .any(|(tag, _, _)| tag == "%tutorial_slug%")
        );
    }
}
