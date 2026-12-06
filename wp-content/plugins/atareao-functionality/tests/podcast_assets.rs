//! Contract tests for the `atareao/podcast-player` block assets.
//!
//! Like `tests/timestamp_assets.rs` and `tests/crontab_assets.rs`, these read
//! the assets from disk at runtime instead of embedding them with
//! `include_str!`, so a missing file fails the test at execution time rather
//! than breaking compilation. Paths are resolved relative to
//! `CARGO_MANIFEST_DIR`, i.e. `<manifest>/blocks/podcast-player/`.
//!
//! The contract under test
//! (`openspec/changes/atareao-podcast-player/specs/plugin-blocks/podcast-player/spec.md`):
//! - Requirement "Registro del bloque atareao/podcast-player": the `block.json`
//!   manifest table, its `supports.blockBindings` declaration and the four
//!   `file:./…` assets,
//! - Requirement "Contrato de Assets": exactly three handles, their scope,
//!   `for_block`, empty `deps`, `in_footer` and their sources on disk.
//!
//! `block_definitions_match_contract` in `src/lib.rs` is the unit test for the
//! `BlockDef`; here the declaration is guarded at the source level because
//! `Plugin::blocks` requires a host context and the crate's `TestCtx` is
//! `cfg(test)`-only (not reachable from an integration test).

use std::path::PathBuf;

use serde_json::Value;
use wprs_plugin_atareao_functionality::AtareaoFunctionalityPlugin;
use wprs_sdk::plugin::{Asset, AssetScope};

/// Block name the assets and the manifest must use.
const BLOCK: &str = "atareao/podcast-player";

/// Absolute path to a file shipped under `blocks/podcast-player/`.
fn asset_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("blocks")
        .join("podcast-player")
        .join(name)
}

/// Read a `blocks/podcast-player/<name>` asset. Panics (test failure) when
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

/// `for_block` of an [`Asset`].
fn asset_for_block(asset: &Asset) -> Option<&'static str> {
    match asset {
        Asset::Script(script) => script.for_block,
        Asset::Style(style) => style.for_block,
    }
}

/// 1. The four files referenced by the manifest must exist on disk.
#[test]
fn podcast_block_assets_exist() {
    for name in ["block.json", "index.js", "editor.css", "style.css"] {
        let path = asset_path(name);
        assert!(path.is_file(), "debe existir el asset {}", path.display());
    }
}

/// 2. The `block.json` manifest satisfies the Requirement 1 table.
#[test]
fn podcast_block_json_matches_contract() {
    let raw = read_asset("block.json");
    let block: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("block.json debe ser JSON válido: {e}"));

    assert_eq!(block["name"], Value::String(BLOCK.to_string()));
    assert_eq!(block["title"], Value::String("Podcast Player".to_string()));
    assert_eq!(block["category"], Value::String("media".to_string()));
    assert_eq!(block["icon"], Value::String("mic".to_string()));
    assert_eq!(block["apiVersion"], serde_json::json!(3));

    let attributes = block["attributes"]
        .as_object()
        .unwrap_or_else(|| panic!("block.json debe declarar `attributes` como objeto"));

    let mut keys: Vec<&str> = attributes.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["autoPlay", "episodeId", "postId", "showDownload", "theme"],
        "los atributos deben cubrir exactamente las 5 claves del contrato"
    );

    assert_eq!(
        attributes["postId"]["type"],
        Value::String("number".to_string())
    );
    assert_eq!(attributes["postId"]["default"], serde_json::json!(0));

    assert_eq!(
        attributes["episodeId"]["type"],
        Value::String("number".to_string())
    );
    assert_eq!(attributes["episodeId"]["default"], serde_json::json!(0));

    assert_eq!(
        attributes["autoPlay"]["type"],
        Value::String("boolean".to_string())
    );
    assert_eq!(
        attributes["autoPlay"]["default"],
        Value::Bool(false),
        "autoPlay nace desactivado"
    );

    assert_eq!(
        attributes["showDownload"]["type"],
        Value::String("boolean".to_string())
    );
    assert_eq!(
        attributes["showDownload"]["default"],
        Value::Bool(true),
        "showDownload nace activado"
    );

    assert_eq!(
        attributes["theme"]["type"],
        Value::String("string".to_string())
    );
    assert_eq!(
        attributes["theme"]["enum"],
        serde_json::json!(["light", "dark", "auto"]),
        "theme debe enumerar light|dark|auto"
    );
    assert_eq!(
        attributes["theme"]["default"],
        Value::String("auto".to_string())
    );

    // The manifest references the four shipped assets with `file:./…`.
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
    // D4: no client-side JavaScript, so no `viewScript` is declared.
    assert!(
        block["viewScript"].is_null(),
        "el bloque no debe declarar viewScript (SSR completo)"
    );
    for name in ["index.js", "editor.css", "style.css"] {
        assert!(
            asset_path(name).is_file(),
            "el manifiesto apunta a {} y debe existir",
            asset_path(name).display()
        );
    }
}

/// 3. `supports` mirrors the table: no raw HTML, wide/full alignment and the
///    `episodeId` binding to the `atareao/podcast` source.
#[test]
fn podcast_block_json_declares_supports_and_block_bindings() {
    let raw = read_asset("block.json");
    let block: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("block.json debe ser JSON válido: {e}"));

    assert_eq!(
        block["supports"]["html"],
        Value::Bool(false),
        "supports.html debe ser false"
    );
    assert_eq!(
        block["supports"]["align"],
        serde_json::json!(["wide", "full"]),
        "supports.align debe ser wide|full"
    );

    let binding = &block["supports"]["blockBindings"]["attributes"]["episodeId"];
    assert_eq!(
        binding["type"],
        Value::String("number".to_string()),
        "episodeId se vincula como número"
    );
    assert_eq!(
        binding["sources"],
        serde_json::json!(["atareao/podcast"]),
        "episodeId solo acepta la fuente atareao/podcast"
    );
}

/// 4. `Plugin::blocks` must declare a dynamic `atareao/podcast-player` with
///    `dir == "blocks/podcast-player"`.
///
/// `Plugin::blocks` needs a `C: AtareaoContext`, and the crate's `TestCtx` is
/// `cfg(test)`-only, so the declaration is guarded at the source level: the
/// `BlockDef` literal must carry the name, the directory, the embedded
/// manifest and `dynamic: true`.
#[test]
fn podcast_block_definition_matches_contract() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("lib.rs");
    let source =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("falta {}: {e}", path.display()));

    let start = source
        .find("name: \"atareao/podcast-player\"")
        .unwrap_or_else(|| {
            panic!(
                "src/lib.rs debe declarar un BlockDef con name: {:?}",
                "atareao/podcast-player"
            )
        });
    let def = &source[start..];
    let def = &def[..def.find('}').unwrap_or(def.len())];

    assert!(
        def.contains("dir: \"blocks/podcast-player\""),
        "el BlockDef debe apuntar a blocks/podcast-player: {def}"
    );
    assert!(
        def.contains("include_str!(\"../blocks/podcast-player/block.json\")"),
        "el BlockDef debe embeber el manifiesto del bloque: {def}"
    );
    assert!(
        def.contains("dynamic: true"),
        "atareao/podcast-player se renderiza en el servidor: {def}"
    );
}

/// 5. The assets match the contract: exactly the three handles, once each, with
///    their kind, `src`, `scope`, `for_block`, empty `deps` and `in_footer`,
///    and every `src` exists on disk.
#[test]
fn podcast_assets_match_contract() {
    let assets = AtareaoFunctionalityPlugin::asset_defs();

    let mut declared: Vec<&str> = assets
        .iter()
        .filter(|asset| asset_for_block(asset) == Some(BLOCK))
        .map(asset_handle)
        .collect();
    declared.sort_unstable();
    assert_eq!(
        declared,
        [
            "atareao-podcast-player-editor-script",
            "atareao-podcast-player-editor-style",
            "atareao-podcast-player-style",
        ],
        "el bloque declara exactamente los 3 handles del contrato"
    );

    // (handle, is_script, src, scope)
    let expected = [
        (
            "atareao-podcast-player-editor-script",
            true,
            "blocks/podcast-player/index.js",
            AssetScope::Editor,
        ),
        (
            "atareao-podcast-player-editor-style",
            false,
            "blocks/podcast-player/editor.css",
            AssetScope::Editor,
        ),
        (
            "atareao-podcast-player-style",
            false,
            "blocks/podcast-player/style.css",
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

/// 6. Every `src` is readable from disk and not empty; the manifest stays
///    valid JSON.
#[test]
fn podcast_assets_are_readable_and_not_empty() {
    for src in [
        "blocks/podcast-player/index.js",
        "blocks/podcast-player/editor.css",
        "blocks/podcast-player/style.css",
    ] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(src);
        let body = std::fs::read(&path).unwrap_or_else(|e| panic!("falta {}: {e}", path.display()));
        assert!(!body.is_empty(), "{src} no debe estar vacío");
    }

    let manifest = read_asset("block.json");
    serde_json::from_str::<Value>(&manifest)
        .unwrap_or_else(|e| panic!("block.json debe ser JSON válido: {e}"));
}
