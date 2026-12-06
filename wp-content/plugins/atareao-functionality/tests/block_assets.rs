//! RED phase for the `atareao/opengist` editor assets (spec
//! `openspec/changes/atareao-migration/specs/plugin-opengist/spec.md`,
//! contract L183-312 and L440).
//!
//! These tests read the assets from disk at runtime instead of embedding them
//! with `include_str!`, so a missing file fails the test at execution time
//! rather than breaking compilation. Paths are resolved relative to
//! `CARGO_MANIFEST_DIR`, i.e. `<manifest>/blocks/opengist/<asset>`.
//!
//! The `blocks/opengist/*` files are shipped with the plugin; these tests guard
//! their presence and contract shape.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::Value;
use wprs_plugin_atareao_functionality::opengist::{
    OpengistAttributes, OpengistTheme, parse_opengist_attributes,
};

/// Absolute path to a file shipped under `blocks/opengist/`.
fn asset_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("blocks")
        .join("opengist")
        .join(name)
}

/// Read a `blocks/opengist/<name>` asset. Panics (test failure) when missing,
/// which is exactly the desired RED signal until B4 creates the files.
fn read_asset(name: &str) -> String {
    let path = asset_path(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("falta el asset {}: {e}", path.display()))
}

/// 1. Los cinco assets declarados por el contrato deben existir.
#[test]
fn opengist_block_assets_exist() {
    for name in [
        "block.json",
        "index.js",
        "style.css",
        "view.js",
        "vendor/highlight.min.js",
    ] {
        let path = asset_path(name);
        assert!(path.is_file(), "debe existir el asset {}", path.display());
    }
}

/// 2. `block.json` es JSON válido y su `name`/`apiVersion`/`attributes`
///    coinciden con el contrato, comparando los defaults con
///    [`OpengistAttributes`] del crate.
#[test]
fn opengist_block_json_matches_contract() {
    let raw = read_asset("block.json");
    let block: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("block.json debe ser JSON válido: {e}"));

    assert_eq!(block["name"], Value::String("atareao/opengist".to_string()));
    assert_eq!(block["apiVersion"], serde_json::json!(3));

    let attributes = block["attributes"]
        .as_object()
        .unwrap_or_else(|| panic!("block.json debe declarar `attributes` como objeto"));

    let expected: BTreeSet<&str> = ["file", "gistId", "server", "theme", "username"]
        .into_iter()
        .collect();
    let actual: BTreeSet<&str> = attributes.keys().map(String::as_str).collect();
    assert_eq!(
        actual, expected,
        "los atributos deben cubrir exactamente las 5 claves del contrato"
    );

    // Cada atributo es un descriptor `{ "type": "string", "default": ... }`.
    for key in &expected {
        assert_eq!(
            attributes[*key]["type"],
            Value::String("string".to_string()),
            "el atributo {key} debe ser de tipo string"
        );
    }

    // Los defaults del descriptor, parseados por el crate, deben reproducir
    // `OpengistAttributes::default()` (strings vacíos y theme "auto").
    let mut defaults = serde_json::Map::new();
    for key in &expected {
        defaults.insert((*key).to_string(), attributes[*key]["default"].clone());
    }
    let parsed = parse_opengist_attributes(&Value::Object(defaults))
        .expect("los defaults de block.json deben parsear como OpengistAttributes");

    let canonical = OpengistAttributes::default();
    assert_eq!(parsed.server, canonical.server);
    assert_eq!(parsed.username, canonical.username);
    assert_eq!(parsed.gist_id, canonical.gist_id);
    assert_eq!(parsed.file, canonical.file);
    assert_eq!(parsed.theme, canonical.theme);
    assert_eq!(parsed.theme, OpengistTheme::Auto);

    // El enum de theme se declara explícitamente en el contrato.
    assert_eq!(
        attributes["theme"]["enum"],
        serde_json::json!(["auto", "light", "dark"]),
        "theme debe enumerar auto|light|dark"
    );
}

/// 3. `block.json` declara `editorScript`/`style`/`viewScript` con las rutas
///    `file:./…` exactas del contrato.
#[test]
fn opengist_block_json_declares_assets_as_file_references() {
    let raw = read_asset("block.json");
    let block: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("block.json debe ser JSON válido: {e}"));

    assert_eq!(
        block["editorScript"],
        Value::String("file:./index.js".to_string())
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

/// 4. `index.js` registra el bloque `atareao/opengist` vía `registerBlockType`.
#[test]
fn opengist_index_js_registers_the_block() {
    let js = read_asset("index.js");

    assert!(
        js.contains("registerBlockType"),
        "index.js debe llamar a registerBlockType"
    );
    let single_quoted = js.contains("registerBlockType('atareao/opengist'");
    let double_quoted = js.contains("registerBlockType(\"atareao/opengist\"");
    assert!(
        single_quoted || double_quoted,
        "index.js debe contener registerBlockType('atareao/opengist' (o comillas dobles)"
    );
}

/// 5. Ningún asset (index.js, view.js, style.css) lleva `onclick=` inline.
#[test]
fn opengist_assets_have_no_inline_onclick() {
    for name in ["index.js", "view.js", "style.css"] {
        let body = read_asset(name);
        assert!(
            !body.contains("onclick="),
            "{name} no debe contener onclick= inline (deuda CSP)"
        );
    }
}

/// 6. `style.css` define el selector `.atareao-opengist-code-container`.
#[test]
fn opengist_style_css_defines_code_container_selector() {
    let css = read_asset("style.css");
    assert!(
        css.contains(".atareao-opengist-code-container"),
        "style.css debe definir .atareao-opengist-code-container"
    );
}
