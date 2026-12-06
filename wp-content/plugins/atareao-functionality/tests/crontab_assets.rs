//! Integration tests for the `atareao/crontab-helper` editor assets.
//!
//! Like `tests/block_assets.rs`, these read the assets from disk at runtime
//! instead of embedding them with `include_str!`, so a missing file fails the
//! test at execution time rather than breaking compilation. Paths are resolved
//! relative to `CARGO_MANIFEST_DIR`, i.e. `<manifest>/blocks/crontab-helper/<asset>`.
//!
//! The contract under test:
//! - the seven files shipped by the block,
//! - `block.json` metadata and the four attributes with their defaults,
//! - the editor registration and the shared `atareaoCron` API,
//! - no inline `onclick=` handlers (CSP debt).

use std::path::PathBuf;

use serde_json::Value;
use wprs_plugin_atareao_functionality::crontab_helper::{
    CrontabHelperAttributes, parse_crontab_attributes,
};

/// Absolute path to a file shipped under `blocks/crontab-helper/`.
fn asset_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("blocks")
        .join("crontab-helper")
        .join(name)
}

/// Read a `blocks/crontab-helper/<name>` asset. Panics (test failure) when
/// missing, which is the desired RED signal until the JS side ships the files.
fn read_asset(name: &str) -> String {
    let path = asset_path(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("falta el asset {}: {e}", path.display()))
}

/// 1. Every asset declared by the contract must exist on disk.
#[test]
fn crontab_block_assets_exist() {
    for name in [
        "block.json",
        "index.js",
        "editor.css",
        "style.css",
        "view.js",
        "cron.js",
        "vendor/cronstrue-i18n.min.js",
    ] {
        let path = asset_path(name);
        assert!(path.is_file(), "debe existir el asset {}", path.display());
    }
}

/// 2. `block.json` metadata, attributes and asset references match the
///    contract; the defaults must parse into [`CrontabHelperAttributes`]'s own
///    defaults.
#[test]
fn crontab_block_json_matches_contract() {
    let raw = read_asset("block.json");
    let block: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("block.json debe ser JSON válido: {e}"));

    assert_eq!(
        block["name"],
        Value::String("atareao/crontab-helper".to_string())
    );
    assert_eq!(block["apiVersion"], serde_json::json!(3));

    let attributes = block["attributes"]
        .as_object()
        .unwrap_or_else(|| panic!("block.json debe declarar `attributes` como objeto"));

    let mut keys: Vec<&str> = attributes.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["expression", "locale", "showNextRuns", "timezone"],
        "los atributos deben cubrir exactamente las 4 claves del contrato"
    );

    assert_eq!(
        attributes["expression"]["type"],
        Value::String("string".to_string())
    );
    assert_eq!(
        attributes["expression"]["default"],
        Value::String("* * * * *".to_string())
    );
    assert_eq!(
        attributes["timezone"]["type"],
        Value::String("string".to_string())
    );
    assert_eq!(
        attributes["timezone"]["default"],
        Value::String("UTC".to_string())
    );
    assert_eq!(
        attributes["showNextRuns"]["type"],
        Value::String("number".to_string())
    );
    assert_eq!(attributes["showNextRuns"]["default"], serde_json::json!(5));
    assert_eq!(
        attributes["locale"]["type"],
        Value::String("string".to_string())
    );
    assert_eq!(
        attributes["locale"]["default"],
        Value::String("es".to_string())
    );

    // The declared defaults, parsed by the crate, must reproduce the Rust
    // defaults so SSR and the editor never disagree.
    let defaults = Value::Object(attributes.clone());
    let parsed = parse_crontab_attributes(&defaults);
    let canonical = CrontabHelperAttributes::default();
    assert_eq!(parsed.expression, canonical.expression);
    assert_eq!(parsed.timezone, canonical.timezone);
    assert_eq!(parsed.show_next_runs, canonical.show_next_runs);
    assert_eq!(parsed.locale, canonical.locale);

    // Asset references use `file:./…` exactly as the contract states.
    assert_eq!(
        block["editorScript"],
        Value::String("file:./index.js".to_string())
    );
    assert_eq!(
        block["editorStyle"],
        Value::String("file:./editor.css".to_string())
    );
    assert_eq!(
        block["style"],
        Value::String("file:./style.css".to_string())
    );
    assert_eq!(
        block["viewScript"],
        Value::String("file:./view.js".to_string())
    );
}

/// 3. `index.js` registers `atareao/crontab-helper` via `registerBlockType`.
#[test]
fn crontab_index_js_registers_the_block() {
    let js = read_asset("index.js");

    assert!(
        js.contains("registerBlockType"),
        "index.js debe llamar a registerBlockType"
    );
    let single_quoted = js.contains("registerBlockType('atareao/crontab-helper'");
    let double_quoted = js.contains("registerBlockType(\"atareao/crontab-helper\"");
    assert!(
        single_quoted || double_quoted,
        "index.js debe contener registerBlockType('atareao/crontab-helper' (o comillas dobles)"
    );
}

/// 4. No JS asset carries an inline `onclick=` handler.
#[test]
fn crontab_assets_have_no_inline_onclick() {
    for name in ["index.js", "view.js", "cron.js"] {
        let body = read_asset(name);
        assert!(
            !body.contains("onclick="),
            "{name} no debe contener onclick= inline (deuda CSP)"
        );
    }
}

/// 5. Front and editor stylesheets define the block's root selector.
#[test]
fn crontab_css_defines_selectors() {
    for name in ["style.css", "editor.css"] {
        let css = read_asset(name);
        assert!(
            css.contains(".atareao-crontab-helper"),
            "{name} debe definir .atareao-crontab-helper"
        );
    }
}

/// 6. `view.js` consumes the shared `atareaoCron` API that `cron.js` defines.
#[test]
fn crontab_view_and_cron_reference_shared_api() {
    let view = read_asset("view.js");
    assert!(
        view.contains("atareaoCron"),
        "view.js debe usar el API compartido atareaoCron"
    );

    let cron = read_asset("cron.js");
    assert!(
        cron.contains("atareaoCron"),
        "cron.js debe definir el API compartido atareaoCron"
    );
}
