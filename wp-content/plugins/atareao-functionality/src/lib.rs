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
//! - Nine post-editor meta boxes ([`meta_boxes`]) and the automatic episode,
//!   chapter and season numbering in [`meta`].
//! - Two read-only REST fields and two Block Bindings sources
//!   ([`rest_fields`]).
//! - Later stages add shortcodes, admin pages and the Matrix contact form.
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

pub mod admin_pages;
pub mod contact_form;
pub mod context;
pub mod cpts;
pub mod crontab_helper;
mod html;
pub mod integrations;
pub mod meta;
pub mod meta_boxes;
pub mod opengist;
pub mod podcast_player;
pub mod rest_fields;
pub mod rewrites;
pub mod timestamp_helper;

#[cfg(test)]
pub(crate) mod test_support;

pub use admin_pages::register as register_admin_pages;
pub use context::AtareaoContext;

use wprs_sdk::BlockDef;
use wprs_sdk::Plugin;
use wprs_sdk::PluginMeta;
use wprs_sdk::model::post_defs::PostTypeDef;
use wprs_sdk::plugin::{Asset, AssetScope, ScriptAsset, StyleAsset};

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
        meta_boxes::register(cx);
        rest_fields::register(cx);
        admin_pages::register(cx);
        opengist::register_opengist_render_callback(cx);
        crontab_helper::register_crontab_render_callback(cx);
        timestamp_helper::register_timestamp_render_callback(cx);
        podcast_player::register_podcast_render_callback(cx);
        contact_form::register_contact_form_render_callback(cx);
        contact_form::register_contact_form_handler(cx);
        integrations::matrix::register_matrix_publish_notification(cx);
    }

    fn post_types(&self) -> Vec<PostTypeDef> {
        cpts::defs()
    }

    fn blocks(&self) -> Vec<BlockDef> {
        vec![
            BlockDef {
                name: "atareao/opengist",
                json: include_str!("../blocks/opengist/block.json"),
                dir: "blocks/opengist",
                // The SDK overwrites this with `PluginMeta::slug` at aggregation.
                plugin_slug: String::new(),
                dynamic: true,
            },
            BlockDef {
                name: "atareao/crontab-helper",
                json: include_str!("../blocks/crontab-helper/block.json"),
                dir: "blocks/crontab-helper",
                // The SDK overwrites this with `PluginMeta::slug` at aggregation.
                plugin_slug: String::new(),
                dynamic: true,
            },
            BlockDef {
                name: "atareao/timestamp-helper",
                json: include_str!("../blocks/timestamp-helper/block.json"),
                dir: "blocks/timestamp-helper",
                // The SDK overwrites this with `PluginMeta::slug` at aggregation.
                plugin_slug: String::new(),
                dynamic: true,
            },
            BlockDef {
                name: "atareao/podcast-player",
                json: include_str!("../blocks/podcast-player/block.json"),
                dir: "blocks/podcast-player",
                // The SDK overwrites this with `PluginMeta::slug` at aggregation.
                plugin_slug: String::new(),
                dynamic: true,
            },
            BlockDef {
                name: "atareao/contact-form",
                json: include_str!("../blocks/contact-form/block.json"),
                dir: "blocks/contact-form",
                // The SDK overwrites this with `PluginMeta::slug` at aggregation.
                plugin_slug: String::new(),
                dynamic: true,
            },
        ]
    }

    fn assets(&self) -> Vec<Asset> {
        Self::asset_defs()
    }
}

impl AtareaoFunctionalityPlugin {
    /// Assets contributed by the plugin, independent of the host context.
    ///
    /// [`Plugin::assets`] delegates here: the list depends only on the plugin
    /// and not on `C`, so exposing it context-free lets integration tests check
    /// the asset contract without building a runtime `Ctx`.
    pub fn asset_defs() -> Vec<Asset> {
        vec![
            Asset::Script(ScriptAsset {
                handle: "atareao-opengist-editor-script",
                src: "blocks/opengist/index.js",
                deps: &[
                    "wp-blocks",
                    "wp-block-editor",
                    "wp-components",
                    "wp-i18n",
                    "wp-element",
                    "wp-data",
                ],
                in_footer: true,
                scope: AssetScope::Editor,
                for_block: Some("atareao/opengist"),
            }),
            Asset::Style(StyleAsset {
                handle: "atareao-opengist-style",
                src: "blocks/opengist/style.css",
                deps: &[],
                scope: AssetScope::Both,
                for_block: Some("atareao/opengist"),
            }),
            Asset::Script(ScriptAsset {
                handle: "atareao-opengist-highlight",
                src: "blocks/opengist/vendor/highlight.min.js",
                deps: &[],
                in_footer: true,
                scope: AssetScope::Front,
                for_block: Some("atareao/opengist"),
            }),
            Asset::Script(ScriptAsset {
                handle: "atareao-opengist-view-script",
                src: "blocks/opengist/view.js",
                // No `deps`: the classic-theme printer rejects any script with
                // dependencies (ThemeError::Unsupported -> 501). The plan keeps
                // `atareao-opengist-highlight` before this handle, both in the
                // footer, and the printer honours insertion order, so the
                // dependency is expressed by order instead.
                deps: &[],
                in_footer: true,
                scope: AssetScope::Front,
                for_block: Some("atareao/opengist"),
            }),
            // `atareao/crontab-helper`: the vendor parsers run before the
            // editor and the view script. No script declares `deps`: the
            // classic-theme printer rejects scripts with dependencies
            // (ThemeError::Unsupported -> 501), so the ordering below is the
            // dependency, and the printer honours insertion order.
            Asset::Script(ScriptAsset {
                handle: "atareao-crontab-helper-cronstrue",
                src: "blocks/crontab-helper/vendor/cronstrue-i18n.min.js",
                deps: &[],
                in_footer: true,
                scope: AssetScope::Both,
                for_block: Some("atareao/crontab-helper"),
            }),
            Asset::Script(ScriptAsset {
                handle: "atareao-crontab-helper-cron",
                src: "blocks/crontab-helper/cron.js",
                deps: &[],
                in_footer: true,
                scope: AssetScope::Both,
                for_block: Some("atareao/crontab-helper"),
            }),
            Asset::Script(ScriptAsset {
                handle: "atareao-crontab-helper-editor-script",
                src: "blocks/crontab-helper/index.js",
                deps: &[
                    "wp-blocks",
                    "wp-block-editor",
                    "wp-components",
                    "wp-i18n",
                    "wp-element",
                ],
                in_footer: true,
                scope: AssetScope::Editor,
                for_block: Some("atareao/crontab-helper"),
            }),
            Asset::Style(StyleAsset {
                handle: "atareao-crontab-helper-editor-style",
                src: "blocks/crontab-helper/editor.css",
                deps: &[],
                scope: AssetScope::Editor,
                for_block: Some("atareao/crontab-helper"),
            }),
            Asset::Style(StyleAsset {
                handle: "atareao-crontab-helper-style",
                src: "blocks/crontab-helper/style.css",
                deps: &[],
                scope: AssetScope::Both,
                for_block: Some("atareao/crontab-helper"),
            }),
            Asset::Script(ScriptAsset {
                handle: "atareao-crontab-helper-view-script",
                src: "blocks/crontab-helper/view.js",
                // See above: cronstrue + cron come earlier in this very list,
                // which is how the dependency is expressed.
                deps: &[],
                in_footer: true,
                scope: AssetScope::Front,
                for_block: Some("atareao/crontab-helper"),
            }),
            // `atareao/timestamp-helper`: the shared `timestamp.js` runs before
            // the editor and the view script. No script declares `deps` here
            // either (classic-theme printer), so insertion order is the
            // dependency and `timestamp.js` comes first on purpose.
            Asset::Script(ScriptAsset {
                handle: "atareao-timestamp-timestamp",
                src: "blocks/timestamp-helper/timestamp.js",
                deps: &[],
                in_footer: true,
                scope: AssetScope::Both,
                for_block: Some("atareao/timestamp-helper"),
            }),
            Asset::Script(ScriptAsset {
                handle: "atareao-timestamp-editor-script",
                src: "blocks/timestamp-helper/index.js",
                deps: &[],
                in_footer: true,
                scope: AssetScope::Editor,
                for_block: Some("atareao/timestamp-helper"),
            }),
            Asset::Style(StyleAsset {
                handle: "atareao-timestamp-editor-style",
                src: "blocks/timestamp-helper/editor.css",
                deps: &[],
                scope: AssetScope::Editor,
                for_block: Some("atareao/timestamp-helper"),
            }),
            Asset::Style(StyleAsset {
                handle: "atareao-timestamp-style",
                src: "blocks/timestamp-helper/style.css",
                deps: &[],
                scope: AssetScope::Both,
                for_block: Some("atareao/timestamp-helper"),
            }),
            Asset::Script(ScriptAsset {
                handle: "atareao-timestamp-view-script",
                src: "blocks/timestamp-helper/view.js",
                // See above: `timestamp.js` comes earlier in this list.
                deps: &[],
                in_footer: true,
                scope: AssetScope::Front,
                for_block: Some("atareao/timestamp-helper"),
            }),
            // `atareao/podcast-player`: server-side render only, so there is no
            // view script. No `deps` either (classic-theme printer rejects
            // scripts with dependencies).
            Asset::Script(ScriptAsset {
                handle: "atareao-podcast-player-editor-script",
                src: "blocks/podcast-player/index.js",
                deps: &[],
                in_footer: true,
                scope: AssetScope::Editor,
                for_block: Some("atareao/podcast-player"),
            }),
            Asset::Style(StyleAsset {
                handle: "atareao-podcast-player-editor-style",
                src: "blocks/podcast-player/editor.css",
                deps: &[],
                scope: AssetScope::Editor,
                for_block: Some("atareao/podcast-player"),
            }),
            Asset::Style(StyleAsset {
                handle: "atareao-podcast-player-style",
                src: "blocks/podcast-player/style.css",
                deps: &[],
                scope: AssetScope::Both,
                for_block: Some("atareao/podcast-player"),
            }),
            // `atareao/contact-form`: editor + estilos compartidos; no hay JS de
            // frontend (el envío es un POST HTML normal).
            Asset::Script(ScriptAsset {
                handle: "atareao-contact-form-editor-script",
                src: "blocks/contact-form/index.js",
                deps: &[
                    "wp-blocks",
                    "wp-block-editor",
                    "wp-components",
                    "wp-i18n",
                    "wp-element",
                ],
                in_footer: true,
                scope: AssetScope::Editor,
                for_block: Some("atareao/contact-form"),
            }),
            Asset::Style(StyleAsset {
                handle: "atareao-contact-form-editor-style",
                src: "blocks/contact-form/editor.css",
                deps: &[],
                scope: AssetScope::Editor,
                for_block: Some("atareao/contact-form"),
            }),
            Asset::Style(StyleAsset {
                handle: "atareao-contact-form-style",
                src: "blocks/contact-form/style.css",
                deps: &[],
                scope: AssetScope::Both,
                for_block: Some("atareao/contact-form"),
            }),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCtx;
    use std::sync::Arc;
    use wprs_sdk::model::post_defs::ContentDefsError;
    use wprs_sdk::{ExtensionContext, PluginError, PluginRegistry};

    /// Returns the script or style handle of an [`Asset`].
    fn asset_handle(asset: &Asset) -> &'static str {
        match asset {
            Asset::Script(script) => script.handle,
            Asset::Style(style) => style.handle,
        }
    }

    /// Selects the plugin assets whose handle starts with `prefix`, so tests
    /// do not depend on the position of other blocks' assets.
    fn assets_with_prefix<'a>(assets: &'a [Asset], prefix: &str) -> Vec<&'a Asset> {
        assets
            .iter()
            .filter(|asset| asset_handle(asset).starts_with(prefix))
            .collect()
    }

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

    #[test]
    fn load_registers_the_matrix_publish_notification() {
        let mut registry = PluginRegistry::<TestCtx>::new();
        registry
            .register(Arc::new(AtareaoFunctionalityPlugin))
            .expect("register plugin");

        let mut cx = TestCtx::new();
        let errors = registry.load_active(&[AtareaoFunctionalityPlugin::FILE.to_owned()], &mut cx);
        assert!(errors.is_empty(), "load must not fail: {errors:?}");

        assert!(
            wprs_sdk::hooks::has_action(&mut cx, "transition_post_status"),
            "load must register the Matrix publish notification"
        );
    }

    #[test]
    fn load_registers_the_meta_boxes_rest_fields_and_bindings() {
        let mut registry = PluginRegistry::<TestCtx>::new();
        registry
            .register(Arc::new(AtareaoFunctionalityPlugin))
            .expect("register plugin");

        let mut cx = TestCtx::new();
        let errors = registry.load_active(&[AtareaoFunctionalityPlugin::FILE.to_owned()], &mut cx);
        assert!(errors.is_empty(), "load must not fail: {errors:?}");

        let ext = cx.extensions_ref();
        assert_eq!(ext.meta_boxes.len(), 9);
        let meta_box = |id: &str| {
            ext.meta_boxes
                .iter()
                .find(|reg| reg.id == id)
                .unwrap_or_else(|| panic!("meta box {id:?} is not registered"))
        };
        assert_eq!(
            meta_box("download_url").post_types,
            ["aplicacion", "software"]
        );
        assert_eq!(meta_box("download_url").context, "normal");
        assert_eq!(
            meta_box("repository_url").post_types,
            ["aplicacion", "software"]
        );
        assert_eq!(meta_box("version").context, "side");
        assert_eq!(meta_box("mp3_url").post_types, ["podcast"]);
        assert_eq!(meta_box("episode_number").post_types, ["podcast"]);
        assert_eq!(meta_box("season").context, "side");
        assert_eq!(meta_box("numero_capitulo").post_types, ["capitulo"]);
        assert_eq!(meta_box("tutorial_id").post_types, ["capitulo"]);
        assert_eq!(
            meta_box("post_views").post_types,
            [
                "post",
                "podcast",
                "capitulo",
                "tutorial",
                "aplicacion",
                "software"
            ]
        );

        let fields: Vec<&str> = ext
            .rest_post_fields
            .iter()
            .map(|reg| reg.field_name.as_str())
            .collect();
        assert_eq!(fields, ["metadata", "seo_description"]);

        let sources: Vec<&str> = ext
            .block_binding_sources
            .iter()
            .map(|source| source.name.as_str())
            .collect();
        assert_eq!(sources, ["atareao/podcast", "atareao/seo"]);
    }

    #[test]
    fn block_definitions_match_contract() {
        let blocks = Plugin::<TestCtx>::blocks(&AtareaoFunctionalityPlugin);

        assert_eq!(
            blocks.len(),
            5,
            "el plugin declara exactamente cinco bloques"
        );
        let names: Vec<&str> = blocks.iter().map(|def| def.name).collect();
        assert_eq!(
            names,
            [
                "atareao/opengist",
                "atareao/crontab-helper",
                "atareao/timestamp-helper",
                "atareao/podcast-player",
                "atareao/contact-form"
            ]
        );
    }

    #[test]
    fn opengist_block_definition_matches_contract() {
        let blocks = Plugin::<TestCtx>::blocks(&AtareaoFunctionalityPlugin);

        let def = &blocks[0];
        assert_eq!(def.name, "atareao/opengist");
        assert_eq!(def.dir, "blocks/opengist");
        assert!(def.dynamic, "atareao/opengist se renderiza en el servidor");
        // El SDK sobrescribe `plugin_slug` con `PluginMeta::slug`; el plugin lo
        // deja vacío a propósito.
        assert_eq!(def.plugin_slug, "");
        assert_eq!(
            def.json,
            include_str!("../blocks/opengist/block.json"),
            "block.json debe embeberse con include_str! sin transformar"
        );
    }

    #[test]
    fn crontab_block_definition_matches_contract() {
        let blocks = Plugin::<TestCtx>::blocks(&AtareaoFunctionalityPlugin);

        let def = blocks
            .iter()
            .find(|def| def.name == "atareao/crontab-helper")
            .expect("el plugin debe declarar atareao/crontab-helper");
        assert_eq!(def.dir, "blocks/crontab-helper");
        assert!(
            def.dynamic,
            "atareao/crontab-helper se renderiza en el servidor"
        );
        assert_eq!(def.plugin_slug, "");
        assert_eq!(
            def.json,
            include_str!("../blocks/crontab-helper/block.json"),
            "block.json debe embeberse con include_str! sin transformar"
        );
    }

    #[test]
    fn podcast_player_block_definition_matches_contract() {
        let blocks = Plugin::<TestCtx>::blocks(&AtareaoFunctionalityPlugin);

        let def = blocks
            .iter()
            .find(|def| def.name == "atareao/podcast-player")
            .expect("el plugin debe declarar atareao/podcast-player");
        assert_eq!(def.dir, "blocks/podcast-player");
        assert!(
            def.dynamic,
            "atareao/podcast-player se renderiza en el servidor"
        );
        assert_eq!(def.plugin_slug, "");
        assert_eq!(
            def.json,
            include_str!("../blocks/podcast-player/block.json"),
            "block.json debe embeberse con include_str! sin transformar"
        );
    }

    #[test]
    fn contact_form_block_definition_matches_contract() {
        let blocks = Plugin::<TestCtx>::blocks(&AtareaoFunctionalityPlugin);

        let def = blocks
            .iter()
            .find(|def| def.name == "atareao/contact-form")
            .expect("el plugin debe declarar atareao/contact-form");
        assert_eq!(def.dir, "blocks/contact-form");
        assert!(
            def.dynamic,
            "atareao/contact-form se renderiza en el servidor"
        );
        assert_eq!(def.plugin_slug, "");
        assert_eq!(
            def.json,
            include_str!("../blocks/contact-form/block.json"),
            "block.json debe embeberse con include_str! sin transformar"
        );
    }

    #[test]
    fn assets_match_contract() {
        let assets = Plugin::<TestCtx>::assets(&AtareaoFunctionalityPlugin);

        let handles: Vec<&str> = assets.iter().map(asset_handle).collect();
        assert_eq!(
            handles,
            [
                "atareao-opengist-editor-script",
                "atareao-opengist-style",
                "atareao-opengist-highlight",
                "atareao-opengist-view-script",
                "atareao-crontab-helper-cronstrue",
                "atareao-crontab-helper-cron",
                "atareao-crontab-helper-editor-script",
                "atareao-crontab-helper-editor-style",
                "atareao-crontab-helper-style",
                "atareao-crontab-helper-view-script",
                "atareao-timestamp-timestamp",
                "atareao-timestamp-editor-script",
                "atareao-timestamp-editor-style",
                "atareao-timestamp-style",
                "atareao-timestamp-view-script",
                "atareao-podcast-player-editor-script",
                "atareao-podcast-player-editor-style",
                "atareao-podcast-player-style",
                "atareao-contact-form-editor-script",
                "atareao-contact-form-editor-style",
                "atareao-contact-form-style",
            ]
        );
    }

    #[test]
    fn opengist_assets_match_contract() {
        let assets = Plugin::<TestCtx>::assets(&AtareaoFunctionalityPlugin);

        let expected = [
            Asset::Script(ScriptAsset {
                handle: "atareao-opengist-editor-script",
                src: "blocks/opengist/index.js",
                deps: &[
                    "wp-blocks",
                    "wp-block-editor",
                    "wp-components",
                    "wp-i18n",
                    "wp-element",
                    "wp-data",
                ],
                in_footer: true,
                scope: AssetScope::Editor,
                for_block: Some("atareao/opengist"),
            }),
            Asset::Style(StyleAsset {
                handle: "atareao-opengist-style",
                src: "blocks/opengist/style.css",
                deps: &[],
                scope: AssetScope::Both,
                for_block: Some("atareao/opengist"),
            }),
            Asset::Script(ScriptAsset {
                handle: "atareao-opengist-highlight",
                src: "blocks/opengist/vendor/highlight.min.js",
                deps: &[],
                in_footer: true,
                scope: AssetScope::Front,
                for_block: Some("atareao/opengist"),
            }),
            Asset::Script(ScriptAsset {
                handle: "atareao-opengist-view-script",
                src: "blocks/opengist/view.js",
                deps: &[],
                in_footer: true,
                scope: AssetScope::Front,
                for_block: Some("atareao/opengist"),
            }),
        ];

        let filtered = assets_with_prefix(&assets, "atareao-opengist-");
        assert_eq!(filtered, expected.iter().collect::<Vec<_>>());
    }

    /// The six crontab assets keep the dependency order (vendor parser, cron
    /// helper, editor, styles, view) and the expected scopes.
    #[test]
    fn crontab_assets_have_expected_scopes() {
        let assets = Plugin::<TestCtx>::assets(&AtareaoFunctionalityPlugin);

        let expected = [
            Asset::Script(ScriptAsset {
                handle: "atareao-crontab-helper-cronstrue",
                src: "blocks/crontab-helper/vendor/cronstrue-i18n.min.js",
                deps: &[],
                in_footer: true,
                scope: AssetScope::Both,
                for_block: Some("atareao/crontab-helper"),
            }),
            Asset::Script(ScriptAsset {
                handle: "atareao-crontab-helper-cron",
                src: "blocks/crontab-helper/cron.js",
                deps: &[],
                in_footer: true,
                scope: AssetScope::Both,
                for_block: Some("atareao/crontab-helper"),
            }),
            Asset::Script(ScriptAsset {
                handle: "atareao-crontab-helper-editor-script",
                src: "blocks/crontab-helper/index.js",
                deps: &[
                    "wp-blocks",
                    "wp-block-editor",
                    "wp-components",
                    "wp-i18n",
                    "wp-element",
                ],
                in_footer: true,
                scope: AssetScope::Editor,
                for_block: Some("atareao/crontab-helper"),
            }),
            Asset::Style(StyleAsset {
                handle: "atareao-crontab-helper-editor-style",
                src: "blocks/crontab-helper/editor.css",
                deps: &[],
                scope: AssetScope::Editor,
                for_block: Some("atareao/crontab-helper"),
            }),
            Asset::Style(StyleAsset {
                handle: "atareao-crontab-helper-style",
                src: "blocks/crontab-helper/style.css",
                deps: &[],
                scope: AssetScope::Both,
                for_block: Some("atareao/crontab-helper"),
            }),
            Asset::Script(ScriptAsset {
                handle: "atareao-crontab-helper-view-script",
                src: "blocks/crontab-helper/view.js",
                deps: &[],
                in_footer: true,
                scope: AssetScope::Front,
                for_block: Some("atareao/crontab-helper"),
            }),
        ];

        let filtered = assets_with_prefix(&assets, "atareao-crontab-helper-");
        assert_eq!(filtered, expected.iter().collect::<Vec<_>>());
    }
}
