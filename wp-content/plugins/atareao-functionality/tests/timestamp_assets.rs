//! Contract tests for the `atareao/timestamp-helper` block assets.
//!
//! Like `tests/crontab_assets.rs`, these read the assets from disk at runtime
//! instead of embedding them with `include_str!`, so a missing file fails the
//! test at execution time rather than breaking compilation. Paths are resolved
//! relative to `CARGO_MANIFEST_DIR`, i.e. `<manifest>/blocks/timestamp-helper/`.
//!
//! The contract under test
//! (`openspec/changes/atareao-timestamp-helper/specs/plugin-blocks/timestamp-helper/spec.md`):
//! - Requirement 1: the `block.json` manifest table and its `file:./…` assets,
//! - Requirement 5: the four asset handles, their scope, `for_block`, empty
//!   `deps`, `in_footer` and the shared-script ordering,
//! - the MIME the plugin's static layer serves for every `src`.
//!
//! `blocks/timestamp-helper/` does not exist yet: every test below is expected
//! to fail until the GREEN step ships the assets and the `BlockDef`.

use std::path::PathBuf;

use chrono_tz::Tz;
use serde_json::Value;
use wprs_plugin_atareao_functionality::AtareaoFunctionalityPlugin;
use wprs_plugin_atareao_functionality::timestamp_helper::{
    TimestampFormat, parse_timestamp_attributes,
};
use wprs_sdk::plugin::{Asset, AssetScope};

/// Block name the assets and the manifest must use.
const BLOCK: &str = "atareao/timestamp-helper";

/// Absolute path to a file shipped under `blocks/timestamp-helper/`.
fn asset_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("blocks")
        .join("timestamp-helper")
        .join(name)
}

/// Read a `blocks/timestamp-helper/<name>` asset. Panics (test failure) when
/// missing, which is the desired RED signal until the block ships its files.
fn read_asset(name: &str) -> String {
    let path = asset_path(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("falta el asset {}: {e}", path.display()))
}

/// Script or style handle of an [`Asset`].
fn asset_handle(asset: &Asset) -> &'static str {
    match asset {
        Asset::Script(script) => script.handle,
        Asset::Style(style) => style.handle,
    }
}

/// MIME type the plugin's static layer serves for an extension.
///
/// Mirrors `crates/wprs-runtime/src/server/assets.rs` (`fn mime`), the layer
/// that answers `GET /wp-content/plugins/<slug>/<src>`.
fn served_mime(src: &str) -> &'static str {
    match src.rsplit('.').next() {
        Some("js") => "application/javascript",
        Some("css") => "text/css; charset=UTF-8",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
}

/// 1. Every asset declared by the contract must exist on disk.
#[test]
fn timestamp_block_assets_exist() {
    for name in [
        "block.json",
        "index.js",
        "timestamp.js",
        "view.js",
        "style.css",
    ] {
        let path = asset_path(name);
        assert!(path.is_file(), "debe existir el asset {}", path.display());
    }
}

/// 2. The `block.json` manifest satisfies the Requirement 1 table.
#[test]
fn timestamp_block_json_matches_contract() {
    let raw = read_asset("block.json");
    let block: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("block.json debe ser JSON válido: {e}"));

    assert_eq!(block["name"], Value::String(BLOCK.to_string()));
    assert_eq!(
        block["title"],
        Value::String("Timestamp Helper".to_string())
    );
    assert_eq!(block["category"], Value::String("tools".to_string()));
    assert_eq!(block["icon"], Value::String("calendar-alt".to_string()));
    assert_eq!(block["apiVersion"], serde_json::json!(3));
    assert_eq!(
        block["supports"]["html"],
        Value::Bool(false),
        "supports.html debe ser false"
    );

    let attributes = block["attributes"]
        .as_object()
        .unwrap_or_else(|| panic!("block.json debe declarar `attributes` como objeto"));

    let mut keys: Vec<&str> = attributes.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["format", "timestamp", "timezone"],
        "los atributos deben cubrir exactamente las 3 claves del contrato"
    );

    assert_eq!(
        attributes["timestamp"]["type"],
        Value::String("number".to_string())
    );
    assert_eq!(attributes["timestamp"]["default"], serde_json::json!(0));

    assert_eq!(
        attributes["format"]["type"],
        Value::String("string".to_string())
    );
    assert_eq!(
        attributes["format"]["enum"],
        serde_json::json!(["iso", "rfc2822", "unix", "human"]),
        "format debe enumerar iso|rfc2822|unix|human"
    );
    assert_eq!(
        attributes["format"]["default"],
        Value::String("human".to_string())
    );

    assert_eq!(
        attributes["timezone"]["type"],
        Value::String("string".to_string())
    );
    assert_eq!(
        attributes["timezone"]["default"],
        Value::String("UTC".to_string())
    );

    // The declared defaults, parsed by the crate, must reproduce the Rust
    // defaults so SSR and the editor never disagree.
    let defaults = Value::Object(attributes.clone());
    let parsed = parse_timestamp_attributes(&defaults);
    assert_eq!(parsed.timestamp, 0);
    assert_eq!(parsed.format, TimestampFormat::Human);
    assert_eq!(parsed.timezone, Tz::UTC);

    // Asset references use `file:./…` and point to files that exist.
    assert_eq!(
        block["editorScript"],
        Value::String("file:./index.js".to_string())
    );
    assert_eq!(
        block["style"],
        Value::String("file:./style.css".to_string())
    );
    for name in ["index.js", "style.css"] {
        assert!(
            asset_path(name).is_file(),
            "el manifiesto apunta a {} y debe existir",
            asset_path(name).display()
        );
    }
}

/// 3. The four asset handles match the Requirement 5 table: exactly once each,
///    with their kind, `src`, `scope`, `for_block`, empty `deps` and
///    `in_footer`, and every `src` exists on disk.
#[test]
fn timestamp_assets_match_contract() {
    let assets = AtareaoFunctionalityPlugin::asset_defs();

    // (handle, is_script, src, scope)
    let expected = [
        (
            "atareao-timestamp-timestamp",
            true,
            "blocks/timestamp-helper/timestamp.js",
            AssetScope::Both,
        ),
        (
            "atareao-timestamp-editor-script",
            true,
            "blocks/timestamp-helper/index.js",
            AssetScope::Editor,
        ),
        (
            "atareao-timestamp-view-script",
            true,
            "blocks/timestamp-helper/view.js",
            AssetScope::Front,
        ),
        (
            "atareao-timestamp-style",
            false,
            "blocks/timestamp-helper/style.css",
            AssetScope::Both,
        ),
    ];

    for (handle, is_script, src, scope) in expected {
        let matches: Vec<&Asset> = assets
            .iter()
            .filter(|asset| asset_handle(asset) == handle)
            .collect();
        assert_eq!(
            matches.len(),
            1,
            "{handle} debe existir exactamente una vez"
        );

        match matches[0] {
            Asset::Script(script) => {
                assert!(is_script, "{handle} debe ser un script");
                assert_eq!(script.src, src, "{handle}: src");
                assert_eq!(script.scope, scope, "{handle}: scope");
                assert_eq!(script.for_block, Some(BLOCK), "{handle}: for_block");
                assert!(script.deps.is_empty(), "{handle}: deps debe estar vacío");
                assert!(script.in_footer, "{handle}: in_footer debe ser true");
            }
            Asset::Style(style) => {
                assert!(!is_script, "{handle} debe ser un estilo");
                assert_eq!(style.src, src, "{handle}: src");
                assert_eq!(style.scope, scope, "{handle}: scope");
                assert_eq!(style.for_block, Some(BLOCK), "{handle}: for_block");
                assert!(style.deps.is_empty(), "{handle}: deps debe estar vacío");
            }
        }

        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(src);
        assert!(path.is_file(), "{handle}: debe existir {}", path.display());
    }
}

/// 4. The shared `timestamp.js` must be declared before the scripts that use
///    it, which is how the dependency is expressed (`deps` is always empty).
#[test]
fn timestamp_shared_script_precedes_editor_and_view_scripts() {
    let assets = AtareaoFunctionalityPlugin::asset_defs();
    let handles: Vec<&str> = assets.iter().map(asset_handle).collect();
    let index = |handle: &str| {
        handles
            .iter()
            .position(|candidate| *candidate == handle)
            .unwrap_or_else(|| panic!("falta el handle {handle}"))
    };

    let shared = index("atareao-timestamp-timestamp");
    assert!(
        shared < index("atareao-timestamp-editor-script"),
        "timestamp.js debe ir antes de editor-script"
    );
    assert!(
        shared < index("atareao-timestamp-view-script"),
        "timestamp.js debe ir antes de view-script"
    );
}

/// 5. Every `src` is served by the plugin's static layer with the MIME type
///    derived from its extension.
#[test]
fn timestamp_assets_are_served_with_expected_mime() {
    let cases = [
        (
            "blocks/timestamp-helper/timestamp.js",
            "application/javascript",
        ),
        ("blocks/timestamp-helper/index.js", "application/javascript"),
        ("blocks/timestamp-helper/view.js", "application/javascript"),
        (
            "blocks/timestamp-helper/style.css",
            "text/css; charset=UTF-8",
        ),
    ];

    for (src, expected) in cases {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(src);
        let body = std::fs::read(&path).unwrap_or_else(|e| panic!("falta {}: {e}", path.display()));
        assert!(!body.is_empty(), "{src} no debe estar vacío");
        assert_eq!(served_mime(src), expected, "{src}: MIME servido");
    }
}
