#![forbid(unsafe_code)]
//! **Atareao Functionality** (`wprs-plugin-atareao-functionality`) — the
//! atareao.es content layer for WPRS.
//!
//! This crate is compiled into the `wprs` binary and contributes the site's
//! content model:
//!
//! - Five custom post types: `tutorial`, `capitulo`, `aplicacion`, `podcast`
//!   and `software` (see [`cpts`]).
//! - Later stages add rewrite rules, meta boxes, REST fields, block bindings,
//!   shortcodes, admin pages and the Matrix contact form.
//!
//! # S1 scope and deviations from `specs/plugin-core`
//!
//! - S0 replaced the spec's imperative `register_post_type(cx, …)` with a
//!   declarative surface: [`Plugin::post_types`] returns [`PostTypeDef`]s and
//!   the core installs them once at boot. S1 therefore implements
//!   `post_types()` and leaves [`Plugin::load`] empty to avoid registering the
//!   same content twice.
//! - `has_archive` is a boolean and `rewrite_slug` is model metadata: S0 does
//!   not turn it into routes, permalinks or archives. S2 registers
//!   `/tutoriales/` and `/aplicaciones/` (and their archive links) through
//!   `ExtensionContext`; `PostTypeDef` is not changed.
//! - [`AtareaoContext`] builds on `WprsCfContext` and `WprsSecurityContext`,
//!   both blanket-implemented over `PluginHost`. It is defined for the runtime
//!   hooks of S2–S5 but not consumed by S1, which needs no request context.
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

/// S1 registers no per-request hooks, so `C` is deliberately unconstrained.
/// S2 will bind it to [`AtareaoContext`] when `load` starts registering
/// rewrites, meta boxes and REST fields.
impl<C> Plugin<C> for AtareaoFunctionalityPlugin {
    fn meta(&self) -> PluginMeta {
        Self::plugin_meta()
    }

    fn load(&self, _cx: &mut C) {
        // S1 only declares content. `post_types()` installs the five CPTs at
        // boot; registering them again from `load` would duplicate them.
        // Runtime hooks (rewrites, meta boxes, REST fields, Matrix) land in
        // S2–S5 and will take `C: AtareaoContext`.
    }

    fn post_types(&self) -> Vec<PostTypeDef> {
        cpts::defs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use wprs_sdk::model::post_defs::ContentDefsError;
    use wprs_sdk::{PluginError, PluginRegistry};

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
        let mut registry = PluginRegistry::<()>::new();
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
        let mut registry = PluginRegistry::<()>::new();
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

        impl Plugin<()> for OtherPlugin {
            fn meta(&self) -> PluginMeta {
                PluginMeta::new("other-plugin", "Other Plugin", "1.0.0")
            }

            fn load(&self, _cx: &mut ()) {}

            fn post_types(&self) -> Vec<PostTypeDef> {
                cpts::defs()
            }
        }

        let mut registry = PluginRegistry::<()>::new();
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
}
