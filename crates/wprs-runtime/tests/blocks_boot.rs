//! Boot-time installation of plugin-declared block types.
//!
//! The block registry is guarded by a process-wide `OnceLock`, so every
//! assertion observes the same install and the whole scenario lives in a single
//! test (mirrors `content_boot.rs`).

use std::sync::Arc;

use wprs_runtime::{Ctx, install_plugin_blocks};
use wprs_sdk::{BlockDef, Plugin, PluginMeta, PluginRegistry};

const OPENGIST_JSON: &str = r#"{
    "name": "atareao/opengist",
    "title": "Opengist",
    "apiVersion": 3,
    "supports": {"html": false},
    "editorScript": "file:./index.js",
    "style": "file:./style.css",
    "viewScript": "file:./view.js"
}"#;

/// Plugin contributing one synthetic `atareao/opengist` block.
struct ProbePlugin;

impl Plugin<Ctx> for ProbePlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta::new("probe", "Probe", "1.0.0")
    }

    fn load(&self, _cx: &mut Ctx) {}

    fn blocks(&self) -> Vec<BlockDef> {
        vec![BlockDef {
            name: "atareao/opengist",
            json: OPENGIST_JSON,
            dir: "blocks/opengist",
            plugin_slug: String::new(),
            dynamic: true,
        }]
    }
}

#[test]
fn install_plugin_blocks_registers_blocks_once() {
    // 1. Nothing installed before boot, and an empty declaration set must not
    //    consume the install slot (B1).
    assert!(!wprs_blocks::registry::is_installed());
    let empty: PluginRegistry<Ctx> = PluginRegistry::new();
    assert_eq!(install_plugin_blocks(&empty, &[]), Ok(()));
    assert!(
        !wprs_blocks::registry::is_installed(),
        "an empty install must leave the global registry slot free"
    );

    // 2. A registry with the probe plugin installs cleanly.
    let mut registry = PluginRegistry::new();
    registry
        .register(Arc::new(ProbePlugin))
        .expect("register probe plugin");
    assert_eq!(
        install_plugin_blocks(&registry, &["probe/probe.php".to_owned()]),
        Ok(())
    );
    assert!(wprs_blocks::registry::is_installed());

    // 3. The block is reachable through the global registry, with the owning
    //    plugin slug injected and the `file:` handles resolved.
    let block = wprs_blocks::registry::get_registered(b"atareao/opengist")
        .expect("plugin block registered");
    assert!(block.dynamic);
    assert_eq!(block.plugin_slug, "probe");
    assert_eq!(
        block.editor_script_handles,
        vec!["atareao-opengist-editor-script".to_owned()]
    );
    assert_eq!(
        block.style_handles,
        vec!["atareao-opengist-style".to_owned()]
    );
    assert_eq!(
        block.view_script_handles,
        vec!["atareao-opengist-view-script".to_owned()]
    );

    // 4. Re-installing through the runtime seam is a silent no-op (M14/B1)...
    assert_eq!(
        install_plugin_blocks(&registry, &["probe/probe.php".to_owned()]),
        Ok(())
    );

    // ...while the underlying registry rejects a second real install.
    let synthetic = BlockDef {
        name: "atareao/opengist",
        json: OPENGIST_JSON,
        dir: "blocks/opengist",
        plugin_slug: String::new(),
        dynamic: true,
    };
    assert_eq!(
        wprs_blocks::registry::install_extension_blocks(vec![synthetic]),
        Err(wprs_blocks::registry::InstallError::AlreadyInitialized)
    );
}
