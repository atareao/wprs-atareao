//! B2b: enqueueing of the assets declared by active plugins (`Plugin::assets()`).
//!
//! S7/S10 semantics at the runtime boundary: which declared assets reach the
//! queue for the front end (`wp_enqueue_scripts`) and the block editor
//! (`enqueue_block_editor_assets`), with the published URL and without
//! duplicates. The queueing itself is observed through a recording
//! [`AssetQueue`], so the assertions describe the handles and URLs a real
//! WP_Scripts/WP_Styles queue receives.

use std::sync::Arc;

use wprs_runtime::Ctx;
use wprs_runtime::plugin_assets::{
    AssetKind, AssetQueue, PlannedAsset, apply_plugin_assets, plan_plugin_assets,
};
use wprs_sdk::{
    Plugin, PluginMeta, PluginRegistry,
    plugin::{Asset, AssetScope, ScriptAsset, StyleAsset},
};

const SITE: &str = "https://example.test";
const OPENGIST_MARKER: &str = "<!-- wp:atareao/opengist {\"gistId\":\"abc\"} /-->";

const OPENGIST_EDITOR_SCRIPT: ScriptAsset = ScriptAsset {
    handle: "atareao-opengist-editor-script",
    src: "blocks/opengist/index.js",
    deps: &["wp-blocks", "wp-element"],
    in_footer: false,
    scope: AssetScope::Editor,
    for_block: Some("atareao/opengist"),
};
const OPENGIST_VIEW_SCRIPT: ScriptAsset = ScriptAsset {
    handle: "atareao-opengist-view-script",
    src: "blocks/opengist/view.js",
    deps: &[],
    in_footer: true,
    scope: AssetScope::Front,
    for_block: Some("atareao/opengist"),
};
const OPENGIST_STYLE: StyleAsset = StyleAsset {
    handle: "atareao-opengist-style",
    src: "blocks/opengist/style.css",
    deps: &["wp-block-library"],
    scope: AssetScope::Both,
    for_block: Some("atareao/opengist"),
};
const ALWAYS_FRONT_SCRIPT: ScriptAsset = ScriptAsset {
    handle: "atareao-always-front",
    src: "assets/always.js",
    deps: &[],
    in_footer: false,
    scope: AssetScope::Front,
    for_block: None,
};

/// Plugin that mirrors the assets `atareao-functionality` declares.
struct AtareaoPlugin;

impl Plugin<Ctx> for AtareaoPlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta::new("atareao-functionality", "Atareao", "1.0.0")
    }

    fn load(&self, _cx: &mut Ctx) {}

    fn assets(&self) -> Vec<Asset> {
        vec![
            Asset::Script(OPENGIST_EDITOR_SCRIPT),
            Asset::Script(OPENGIST_VIEW_SCRIPT),
            Asset::Style(OPENGIST_STYLE),
            Asset::Script(ALWAYS_FRONT_SCRIPT),
        ]
    }
}

/// Second plugin that declares one handle the first one already owns.
struct EchoPlugin;

impl Plugin<Ctx> for EchoPlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta::new("atareao-echo", "Atareao Echo", "2.0.0")
    }

    fn load(&self, _cx: &mut Ctx) {}

    fn assets(&self) -> Vec<Asset> {
        vec![Asset::Script(ScriptAsset {
            handle: ALWAYS_FRONT_SCRIPT.handle,
            src: "/assets/echo.js",
            ..ALWAYS_FRONT_SCRIPT
        })]
    }
}

fn registry() -> (PluginRegistry<Ctx>, Vec<String>) {
    let mut registry: PluginRegistry<Ctx> = PluginRegistry::new();
    registry
        .register(Arc::new(AtareaoPlugin))
        .expect("register atareao plugin");
    (
        registry,
        vec!["atareao-functionality/atareao-functionality.php".to_owned()],
    )
}

/// Records every asset a queue receives, in order.
#[derive(Default)]
struct RecordingQueue {
    received: Vec<PlannedAsset>,
    fail: bool,
}

impl AssetQueue for RecordingQueue {
    fn enqueue_plugin_asset(&mut self, asset: &PlannedAsset) -> Result<(), String> {
        if self.fail {
            return Err(format!("refused {}", asset.handle));
        }
        self.received.push(asset.clone());
        Ok(())
    }
}

fn handles(assets: &[PlannedAsset]) -> Vec<&str> {
    assets.iter().map(|asset| asset.handle.as_str()).collect()
}

fn receive(plan: &wprs_runtime::plugin_assets::PluginAssetPlan) -> RecordingQueue {
    let mut queue = RecordingQueue::default();
    apply_plugin_assets(&mut queue, plan).expect("queue every planned asset");
    queue
}

#[test]
fn front_enqueues_front_and_both_gated_by_for_block() {
    let (registry, active) = registry();

    // S10: no `<!-- wp:atareao/opengist` marker in the queried content.
    let empty = plan_plugin_assets(&registry, &active, SITE, false, "");
    let queued = receive(&empty);
    assert_eq!(handles(&queued.received), ["atareao-always-front"]);
    assert_eq!(
        queued.received[0].src,
        "https://example.test/wp-content/plugins/atareao-functionality/assets/always.js"
    );
    assert_eq!(queued.received[0].kind, AssetKind::Script);

    // S10: the queried post contains the block: the block-gated front assets
    // and the `Both` style (which shares `for_block`) load.
    let with_block = plan_plugin_assets(&registry, &active, SITE, false, OPENGIST_MARKER);
    let queued = receive(&with_block);
    assert_eq!(
        handles(&queued.received),
        [
            "atareao-opengist-view-script",
            "atareao-always-front",
            "atareao-opengist-style"
        ]
    );
    assert_eq!(queued.received[0].kind, AssetKind::Script);
    assert!(queued.received[0].in_footer);
    assert_eq!(
        queued.received[0].src,
        "https://example.test/wp-content/plugins/atareao-functionality/blocks/opengist/view.js"
    );
    assert_eq!(queued.received[0].deps, Vec::<String>::new());
    assert_eq!(queued.received[2].kind, AssetKind::Style);
    assert_eq!(
        queued.received[2].src,
        "https://example.test/wp-content/plugins/atareao-functionality/blocks/opengist/style.css"
    );
    assert_eq!(queued.received[2].deps, ["wp-block-library"]);

    // The editor script never reaches the front end, block present or not.
    for content in ["", OPENGIST_MARKER] {
        let plan = plan_plugin_assets(&registry, &active, SITE, false, content);
        assert!(
            !handles(&plan.scripts).contains(&"atareao-opengist-editor-script"),
            "Editor scope enqueued on the front end"
        );
    }
}

#[test]
fn editor_enqueues_editor_and_both_independent_of_post_content() {
    let (registry, active) = registry();

    // S7: the editor ignores `for_block`: it must be able to insert the block.
    let plan = plan_plugin_assets(&registry, &active, SITE, true, "");
    let queued = receive(&plan);
    assert_eq!(
        handles(&queued.received),
        ["atareao-opengist-editor-script", "atareao-opengist-style"]
    );
    assert_eq!(
        queued.received[0].src,
        "https://example.test/wp-content/plugins/atareao-functionality/blocks/opengist/index.js"
    );
    assert_eq!(queued.received[0].kind, AssetKind::Script);
    assert_eq!(queued.received[0].deps, ["wp-blocks", "wp-element"]);
    assert_eq!(queued.received[1].kind, AssetKind::Style);

    // Front-only assets never reach the editor.
    assert!(!handles(&plan.scripts).contains(&"atareao-opengist-view-script"));
    assert!(!handles(&plan.scripts).contains(&"atareao-always-front"));
}

#[test]
fn asset_url_is_the_published_plugin_path() {
    let (registry, active) = registry();

    // A site URL with a trailing slash and a src with a leading slash still
    // produce exactly one `/` between segments.
    let plan = plan_plugin_assets(&registry, &active, "https://example.test/", true, "");
    assert_eq!(
        plan.scripts[0].src,
        "https://example.test/wp-content/plugins/atareao-functionality/blocks/opengist/index.js"
    );

    let (echo, echo_active) = {
        let mut registry: PluginRegistry<Ctx> = PluginRegistry::new();
        registry
            .register(Arc::new(EchoPlugin))
            .expect("register echo plugin");
        (registry, vec!["atareao-echo/atareao-echo.php".to_owned()])
    };
    let plan = plan_plugin_assets(&echo, &echo_active, SITE, false, "");
    assert_eq!(
        plan.scripts[0].src,
        "https://example.test/wp-content/plugins/atareao-echo/assets/echo.js"
    );
}

#[test]
fn duplicate_handles_are_enqueued_once() {
    let mut registry: PluginRegistry<Ctx> = PluginRegistry::new();
    registry
        .register(Arc::new(AtareaoPlugin))
        .expect("register atareao plugin");
    registry
        .register(Arc::new(EchoPlugin))
        .expect("register echo plugin");
    let active = vec![
        "atareao-functionality/atareao-functionality.php".to_owned(),
        "atareao-echo/atareao-echo.php".to_owned(),
    ];

    let plan = plan_plugin_assets(&registry, &active, SITE, false, "");
    let queued = receive(&plan);
    let front: Vec<&str> = queued
        .received
        .iter()
        .filter(|asset| asset.kind == AssetKind::Script)
        .map(|asset| asset.handle.as_str())
        .collect();
    assert_eq!(front, ["atareao-always-front"]);
    // The first declaration wins: the shared handle keeps the first plugin's URL.
    assert_eq!(
        queued.received[0].src,
        "https://example.test/wp-content/plugins/atareao-functionality/assets/always.js"
    );
}

#[test]
fn queue_failure_is_reported_after_queuing_the_rest() {
    let (registry, active) = registry();
    let plan = plan_plugin_assets(&registry, &active, SITE, false, OPENGIST_MARKER);

    let mut queue = RecordingQueue {
        fail: true,
        ..Default::default()
    };
    let error =
        apply_plugin_assets(&mut queue, &plan).expect_err("a refusing queue must surface an error");
    assert!(error.contains("refused"), "unexpected error: {error}");
}

/// Plugin whose `assets()` panics while the plan is being computed.
struct PanicAssetsPlugin;

impl Plugin<Ctx> for PanicAssetsPlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta::new("panicky-assets", "Panicky Assets", "1.0.0")
    }

    fn load(&self, _cx: &mut Ctx) {}

    fn assets(&self) -> Vec<Asset> {
        panic!("boom inside plugin assets");
    }
}

#[test]
fn panicking_plugin_assets_do_not_abort_the_plan() {
    let mut registry: PluginRegistry<Ctx> = PluginRegistry::new();
    registry
        .register(Arc::new(PanicAssetsPlugin))
        .expect("register panicky plugin");
    registry
        .register(Arc::new(AtareaoPlugin))
        .expect("register atareao plugin");
    let active = vec![
        "panicky-assets/panicky-assets.php".to_owned(),
        "atareao-functionality/atareao-functionality.php".to_owned(),
    ];

    // A panicking `assets()` is isolated: the plan still carries the other
    // plugin's declarations.
    let plan = plan_plugin_assets(&registry, &active, SITE, false, OPENGIST_MARKER);
    let queued = receive(&plan);
    assert_eq!(
        handles(&queued.received),
        [
            "atareao-opengist-view-script",
            "atareao-always-front",
            "atareao-opengist-style"
        ]
    );
}
