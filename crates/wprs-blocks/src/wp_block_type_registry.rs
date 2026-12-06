//! WP_Block_Type_Registry: core block.json metadata plus the block types
//! declared by compiled plugins.
//!
//! The process-global registry is installed **once per process**, before the
//! first read, by [`install_extension_blocks`]. Activating or deactivating a
//! plugin that declares blocks therefore requires a server restart: the merged
//! registry (core + extensions) is cached and never mutated afterwards.
//!
//! ## Scope and known limitation
//!
//! The registry is global to the process, not per site. In a multisite
//! install where plugins are activated per site, the blocks declared by the
//! plugins of the **first site served** are installed for every site; later
//! sites reuse that merged view. This is a known limitation of the port:
//! per-site block registries would require a request-scoped registry and are
//! out of scope.
//!
//! ## Core `style` / `editorStyle` defaults
//!
//! `register_block_type_from_metadata` supplies a default style handle for a
//! core block only when its `block.json` does **not** declare one. A core
//! block's first style entry is always the generated asset handle
//! (`wp-block-{name}`); a declared string style is used verbatim, and an
//! `editorStyle` gets no synthetic default (it stays empty when undeclared).
use crate::core_blocks::{CORE_BLOCK_JSON, DYNAMIC, REGISTRATION_ORDER, WITHOUT_METADATA};
use std::{collections::HashMap, fmt, sync::OnceLock};
use wprs_block_defs::BlockDef;
use wprs_php::{PhpArray, Value};

const LEGACY_POST_COMMENTS_SUPPORTS: &str = r#"{"html":false,"align":["wide","full"],"typography":{"fontSize":true,"lineHeight":true,"__experimentalFontStyle":true,"__experimentalFontWeight":true,"__experimentalLetterSpacing":true,"__experimentalTextTransform":true,"__experimentalDefaultControls":{"fontSize":true}},"color":{"gradients":true,"link":true,"__experimentalDefaultControls":{"background":true,"text":true}},"inserter":false}"#;

#[derive(Debug, Clone)]
pub struct BlockType {
    pub name: &'static str,
    /// `supports` from block.json (empty when absent).
    pub supports: PhpArray,
    /// Registered with a render_callback (WP_Block_Type::is_dynamic).
    pub dynamic: bool,
    /// Front-end style handles from block.json `style`.
    pub style_handles: Vec<String>,
    /// block.json `providesContext`: (context name, attribute name).
    pub provides_context: Vec<(String, String)>,
    /// block.json attribute defaults (attribute name => default).
    pub attribute_defaults: PhpArray,
    /// block.json `selectors` (WP_Block_Type::$selectors; empty object when
    /// absent), in source order.
    pub selectors: serde_json::Map<String, serde_json::Value>,
    /// Editor script handles from block.json `editorScript`.
    /// Parsed from block.json; the real enqueueing goes through
    /// `Plugin::assets()` (see the spec, Deuda) — no production consumer yet.
    pub editor_script_handles: Vec<String>,
    /// Handles from block.json `script`. WordPress enqueues the deprecated
    /// `script` field in **both** the front end and the editor; it is not the
    /// same field as `viewScript`.
    /// Parsed from block.json; the real enqueueing goes through
    /// `Plugin::assets()` (see the spec, Deuda) — no production consumer yet.
    pub script_handles: Vec<String>,
    /// Editor style handles from block.json `editorStyle`.
    pub editor_style_handles: Vec<String>,
    /// Front-end-only script handles from block.json `viewScript`.
    /// Parsed from block.json; the real enqueueing goes through
    /// `Plugin::assets()` (see the spec, Deuda) — no production consumer yet.
    pub view_script_handles: Vec<String>,
    /// Block directory relative to its plugin (`""` for core blocks).
    pub dir: &'static str,
    /// Owning plugin slug (`""` for core blocks). Owned because it comes from
    /// [`wprs_block_defs::BlockDef`], whose slug is a runtime `String`.
    pub plugin_slug: String,
}

/// Core block types parsed once per process from [`CORE_BLOCK_JSON`], including
/// the legacy comments block that ships without block.json.
fn core_types() -> &'static [BlockType] {
    static CORE: OnceLock<Vec<BlockType>> = OnceLock::new();
    CORE.get_or_init(build_core_types).as_slice()
}

fn build_core_types() -> Vec<BlockType> {
    let mut types: Vec<BlockType> = CORE_BLOCK_JSON
        .iter()
        .map(|(name, source)| {
            let json: serde_json::Value =
                serde_json::from_str(source).expect("pinned core block.json");
            let supports = match Value::from_json(json["supports"].clone()) {
                Value::Array(list) => list,
                _ => PhpArray::new(),
            };
            // register_block_style_handle: a core block's first style is
            // always generate_block_asset_handle() = "wp-block-{name}",
            // and register_block_type_from_metadata supplies that style
            // when block.json has none. A declared string style is used
            // verbatim. Later entries keep their handle.
            // The theme-support "-theme" handle (wp-block-styles with
            // separate core assets) is not ported; the bundled block
            // theme does not declare it.
            let base = format!("wp-block-{}", name.trim_start_matches("core/"));
            let style_handles = match &json["style"] {
                serde_json::Value::Array(list) => list
                    .iter()
                    .enumerate()
                    .filter_map(|(i, v)| {
                        v.as_str()
                            .map(|h| if i == 0 { base.clone() } else { h.to_string() })
                    })
                    .collect(),
                serde_json::Value::String(handle) => vec![handle.clone()],
                _ => vec![base],
            };
            let provides_context = json["providesContext"]
                .as_object()
                .map(|map| {
                    map.iter()
                        .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
                        .collect()
                })
                .unwrap_or_default();
            let mut attribute_defaults = PhpArray::new();
            if let Some(attributes) = json["attributes"].as_object() {
                for (attribute, schema) in attributes {
                    if let Some(default) = schema.get("default") {
                        attribute_defaults.insert(
                            wprs_php::Key::from_bytes(attribute.as_bytes().to_vec()),
                            Value::from_json(default.clone()),
                        );
                    }
                }
            }
            let selectors = json["selectors"].as_object().cloned().unwrap_or_default();
            BlockType {
                name,
                supports,
                selectors,
                dynamic: DYNAMIC.contains(name),
                style_handles,
                provides_context,
                attribute_defaults,
                editor_script_handles: Vec::new(),
                script_handles: Vec::new(),
                editor_style_handles: Vec::new(),
                view_script_handles: Vec::new(),
                dir: "",
                plugin_slug: String::new(),
            }
        })
        .collect();
    for name in WITHOUT_METADATA {
        assert_eq!(
            *name, "core/post-comments",
            "only the legacy comments block lacks block.json"
        );
        // blocks/comments.php::register_legacy_post_comments_block metadata.
        let supports: serde_json::Value =
            serde_json::from_str(LEGACY_POST_COMMENTS_SUPPORTS).expect("legacy supports");
        types.push(BlockType {
            name,
            supports: match Value::from_json(supports) {
                Value::Array(list) => list,
                _ => PhpArray::new(),
            },
            dynamic: DYNAMIC.contains(name),
            provides_context: Vec::new(),
            attribute_defaults: PhpArray::new(),
            selectors: serde_json::Map::new(),
            style_handles: vec![
                "wp-block-post-comments".into(),
                "wp-block-buttons".into(),
                "wp-block-button".into(),
            ],
            editor_script_handles: Vec::new(),
            script_handles: Vec::new(),
            editor_style_handles: Vec::new(),
            view_script_handles: Vec::new(),
            dir: "",
            plugin_slug: String::new(),
        });
    }
    types
}

/// Core block.json values parsed once per process, in [`CORE_BLOCK_JSON`] order.
fn core_metadata() -> &'static [(&'static str, serde_json::Value)] {
    static PARSED: OnceLock<Vec<(&'static str, serde_json::Value)>> = OnceLock::new();
    PARSED
        .get_or_init(|| {
            CORE_BLOCK_JSON
                .iter()
                .map(|(name, source)| {
                    (
                        *name,
                        serde_json::from_str(source).expect("pinned block metadata"),
                    )
                })
                .collect()
        })
        .as_slice()
}

/// Extension block types installed once per process, paired with their parsed
/// block.json metadata.
struct Installed {
    types: Vec<BlockType>,
    metadata: Vec<(&'static str, serde_json::Value)>,
}

static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Whether the process-global registry already has its extension blocks.
pub fn is_installed() -> bool {
    INSTALLED.get().is_some()
}

/// Materialized view over `core + extension` block types, their name index and
/// the merged block.json metadata. The two phases are cached independently so
/// a read before the first install (core only) and a read after it (core +
/// extensions) each live in their own `OnceLock`, with no lock on the hot path.
struct RegistryView {
    types: Vec<BlockType>,
    index: HashMap<&'static [u8], usize>,
    metadata: Vec<(&'static str, serde_json::Value)>,
}

fn build_view(include_installed: bool) -> RegistryView {
    let mut types = core_types().to_vec();
    let mut metadata = core_metadata().to_vec();
    if include_installed && let Some(installed) = INSTALLED.get() {
        types.extend(installed.types.iter().cloned());
        metadata.extend(installed.metadata.iter().cloned());
    }
    let index = types
        .iter()
        .enumerate()
        .map(|(position, block_type)| (block_type.name.as_bytes(), position))
        .collect();
    RegistryView {
        types,
        index,
        metadata,
    }
}

/// The active view: pre-install (core only) or post-install (core + extensions).
/// Both phases are stored in their own `OnceLock`, so the fast path is a single
/// atomic load and never locks.
fn view() -> &'static RegistryView {
    static PRE_INSTALL: OnceLock<RegistryView> = OnceLock::new();
    static POST_INSTALL: OnceLock<RegistryView> = OnceLock::new();
    if INSTALLED.get().is_some() {
        POST_INSTALL.get_or_init(|| build_view(true))
    } else {
        PRE_INSTALL.get_or_init(|| build_view(false))
    }
}

/// WP_Block_Type_Registry::get_registered.
pub fn get_registered(name: &[u8]) -> Option<&'static BlockType> {
    let view = view();
    view.index.get(name).map(|&position| &view.types[position])
}

pub fn all() -> &'static [BlockType] {
    view().types.as_slice()
}

/// functions.php::_wp_array_get.
pub fn array_get<'a>(array: &'a PhpArray, path: &[&str]) -> Option<&'a Value> {
    let (first, rest) = path.split_first()?;
    let value = array.get_bytes(first.as_bytes())?;
    if rest.is_empty() {
        return Some(value);
    }
    match value {
        Value::Array(inner) => array_get(inner, rest),
        _ => None,
    }
}

/// blocks.php::block_has_support.
pub fn block_has_support(block_type: Option<&BlockType>, feature: &[&str], default: bool) -> bool {
    let Some(block_type) = block_type else {
        return default;
    };
    match array_get(&block_type.supports, feature) {
        Some(Value::Bool(true)) | Some(Value::Array(_)) => true,
        Some(_) => false,
        None => default,
    }
}

/// block-supports/utils.php::wp_should_skip_block_supports_serialization.
pub fn should_skip_serialization(
    block_type: Option<&BlockType>,
    feature_set: &str,
    feature: Option<&str>,
) -> bool {
    let Some(block_type) = block_type else {
        return false;
    };
    if feature_set.is_empty() {
        return false;
    }
    match array_get(
        &block_type.supports,
        &[feature_set, "__experimentalSkipSerialization"],
    ) {
        Some(Value::Array(list)) => feature.is_some_and(|f| {
            list.iter()
                .any(|(_, v)| matches!(v, Value::String(s) if s == f.as_bytes()))
        }),
        Some(value) => value.to_bool(),
        None => false,
    }
}

/// Compiled source metadata used by the global style resolver.
/// Registered block types in WP_Block_Type_Registry::get_all_registered order:
/// core registration order first, then plugin blocks in install order. Both
/// phases derive from the same [`RegistryView`] as [`all`] and [`get_registered`].
pub fn registration_order() -> impl Iterator<Item = &'static BlockType> {
    let view = view();
    let core_count = core_types().len();
    let core = REGISTRATION_ORDER.iter().filter_map(move |name| {
        view.index
            .get(name.as_bytes())
            .map(|&position| &view.types[position])
    });
    core.chain(view.types[core_count..].iter())
}

/// A block's pinned block.json, parsed once per process. Covers core blocks and
/// the plugin blocks installed via [`install_extension_blocks`].
pub fn metadata(name: &str) -> Option<&'static serde_json::Value> {
    view()
        .metadata
        .iter()
        .find(|(registered, _)| *registered == name)
        .map(|(_, value)| value)
}

/// Error installing extension blocks into a [`RegistryState`] or the global registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallError {
    /// The registry was already initialized or extension blocks were already installed.
    AlreadyInitialized,
    /// Two blocks declare the same `name` (`String` is the offending name).
    DuplicateName(String),
    /// A plugin `block.json` could not be parsed (`block` is the declared name).
    InvalidJson { block: &'static str },
    /// `BlockDef.name` and the parsed `block.json` `name` disagree, or the JSON
    /// has no non-empty `name` (`def` is the declared name).
    NameMismatch { def: &'static str },
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyInitialized => f.write_str("block type registry already initialized"),
            Self::DuplicateName(name) => write!(f, "duplicate block name: {name}"),
            Self::InvalidJson { block } => {
                write!(f, "invalid block.json for block {block}")
            }
            Self::NameMismatch { def } => write!(
                f,
                "block name mismatch: BlockDef {def} does not match its block.json name"
            ),
        }
    }
}

impl std::error::Error for InstallError {}

/// Explicit, mutable state of the block type registry. Builds and queries without
/// touching the process-global registry, so tests stay deterministic. Only this
/// module's tests construct it (plus the global install path, which reuses
/// [`Self::install`]), hence `pub(crate)`.
// `build`/`get`/`resolved`/`built` are a deterministic-inspection harness used
// only by the module's tests; production installs go through `install` and the
// `OnceLock` views.
#[allow(dead_code)]
#[derive(Debug, Default)]
pub(crate) struct RegistryState {
    /// Core block types parsed from [`CORE_BLOCK_JSON`].
    core: Vec<BlockType>,
    /// Extension block types contributed by plugins, in `defs` order.
    extension: Vec<BlockType>,
    /// Parsed `block.json` metadata of `extension`, in `defs` order.
    extension_metadata: Vec<(&'static str, serde_json::Value)>,
    /// Materialized `core + extension` view, filled by [`RegistryState::build`].
    resolved: Vec<BlockType>,
    /// Whether [`RegistryState::install`] already ran.
    installed: bool,
    /// Whether [`RegistryState::build`] already materialized `core + extension`.
    built: bool,
}

#[allow(dead_code)]
impl RegistryState {
    /// Create an empty state. Core block types are resolved lazily by
    /// [`Self::install`] and [`Self::build`].
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Install the extension blocks. A second call is [`InstallError::AlreadyInitialized`].
    ///
    /// Block names must be unique within `defs` and must not collide with a core
    /// block; either case is [`InstallError::DuplicateName`].
    pub(crate) fn install(&mut self, defs: Vec<BlockDef>) -> Result<(), InstallError> {
        if self.installed {
            return Err(InstallError::AlreadyInitialized);
        }
        let mut extension = Vec::with_capacity(defs.len());
        let mut extension_metadata = Vec::with_capacity(defs.len());
        for (index, def) in defs.iter().enumerate() {
            if defs[..index].iter().any(|other| other.name == def.name)
                || core_types().iter().any(|core| core.name == def.name)
            {
                return Err(InstallError::DuplicateName(def.name.to_owned()));
            }
            // A single parse per BlockDef is reused for the BlockType and the
            // stored metadata; a malformed block.json is a startup error.
            let (block_type, metadata) = parse_extension(def)?;
            extension.push(block_type);
            extension_metadata.push((def.name, metadata));
        }
        self.extension = extension;
        self.extension_metadata = extension_metadata;
        self.installed = true;
        self.built = false;
        Ok(())
    }

    /// Resolve the registry: core block types first, extension blocks after, in
    /// the order passed to [`Self::install`]. Subsequent calls return the same view.
    pub(crate) fn build(&mut self) -> Result<&[BlockType], InstallError> {
        if !self.built {
            if self.core.is_empty() {
                self.core = core_types().to_vec();
            }
            let mut resolved = self.core.clone();
            resolved.extend(self.extension.iter().cloned());
            self.resolved = resolved;
            self.built = true;
        }
        Ok(&self.resolved)
    }

    /// Look up a block type by name in the resolved registry (or in the installed
    /// blocks and core types after [`Self::build`] has run).
    pub(crate) fn get(&self, name: &[u8]) -> Option<&BlockType> {
        if self.built {
            return self
                .resolved
                .iter()
                .find(|block_type| block_type.name.as_bytes() == name);
        }
        self.extension
            .iter()
            .chain(self.core.iter())
            .find(|block_type| block_type.name.as_bytes() == name)
    }

    /// The parsed extension block types in install order.
    fn extension(&self) -> &[BlockType] {
        &self.extension
    }

    /// The parsed extension `block.json` metadata in install order.
    fn extension_metadata(&self) -> &[(&'static str, serde_json::Value)] {
        &self.extension_metadata
    }
}

/// Install extension blocks into the process-global registry, once per process,
/// before the first read. A second non-empty call is
/// [`InstallError::AlreadyInitialized`] and has no effect. An empty `defs`
/// installs nothing and leaves the install slot free for a later call. Activate
/// or deactivate a plugin with blocks ⇒ restart.
///
/// The registry is global to the process: on multisite with per-site plugins,
/// the blocks of the first site served apply to every site (known limitation,
/// see the module docs).
pub fn install_extension_blocks(defs: Vec<BlockDef>) -> Result<(), InstallError> {
    if defs.is_empty() {
        // Nothing to install: do not consume the one-shot install slot.
        return Ok(());
    }
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInitialized);
    }
    let mut state = RegistryState::new();
    state.install(defs)?;
    let installed = Installed {
        types: state.extension().to_vec(),
        metadata: state.extension_metadata().to_vec(),
    };
    INSTALLED
        .set(installed)
        .map_err(|_| InstallError::AlreadyInitialized)?;
    Ok(())
}

/// Parse a plugin `block.json` into a [`BlockType`] plus the parsed JSON reused
/// as the registry metadata. Handles `file:` asset paths through the same
/// helpers as core metadata, so `file:./index.js` yields
/// `atareao-opengist-editor-script` while a loose handle stays literal.
fn parse_extension(def: &BlockDef) -> Result<(BlockType, serde_json::Value), InstallError> {
    let json: serde_json::Value = serde_json::from_str(def.json)
        .map_err(|_| InstallError::InvalidJson { block: def.name })?;
    // The authoring `BlockDef.name` must match the `block.json` `name`, which
    // must be non-empty; a mismatch is a compile-time authoring error.
    match json.get("name").and_then(serde_json::Value::as_str) {
        Some(name) if !name.is_empty() && name == def.name => {}
        _ => return Err(InstallError::NameMismatch { def: def.name }),
    }
    let supports = match Value::from_json(json["supports"].clone()) {
        Value::Array(list) => list,
        _ => PhpArray::new(),
    };
    let mut attribute_defaults = PhpArray::new();
    if let Some(attributes) = json["attributes"].as_object() {
        for (attribute, schema) in attributes {
            if let Some(default) = schema.get("default") {
                attribute_defaults.insert(
                    wprs_php::Key::from_bytes(attribute.as_bytes().to_vec()),
                    Value::from_json(default.clone()),
                );
            }
        }
    }
    let provides_context = json["providesContext"]
        .as_object()
        .map(|map| {
            map.iter()
                .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
                .collect()
        })
        .unwrap_or_default();
    let selectors = json["selectors"].as_object().cloned().unwrap_or_default();
    let empty = serde_json::Map::new();
    let metadata = json.as_object().unwrap_or(&empty);
    let block_type = BlockType {
        name: def.name,
        supports,
        dynamic: def.dynamic,
        style_handles: style_handles(metadata, "style"),
        provides_context,
        attribute_defaults,
        selectors,
        editor_script_handles: script_handles(metadata, "editorScript"),
        script_handles: script_handles(metadata, "script"),
        editor_style_handles: style_handles(metadata, "editorStyle"),
        view_script_handles: script_handles(metadata, "viewScript"),
        dir: def.dir,
        plugin_slug: def.plugin_slug.clone(),
    };
    Ok((block_type, json))
}

/// Number of entries a block.json field holds: one for a string, `len` for an array.
fn metadata_entry_count(
    metadata: &serde_json::Map<String, serde_json::Value>,
    field: &str,
) -> usize {
    match metadata.get(field) {
        Some(serde_json::Value::String(_)) => 1,
        Some(serde_json::Value::Array(items)) => items.len(),
        _ => 0,
    }
}

fn script_handles(
    metadata: &serde_json::Map<String, serde_json::Value>,
    field: &str,
) -> Vec<String> {
    (0..metadata_entry_count(metadata, field))
        .filter_map(|index| {
            crate::blocks_compat::register_block_script_handle(metadata, field, index)
        })
        .collect()
}

fn style_handles(
    metadata: &serde_json::Map<String, serde_json::Value>,
    field: &str,
) -> Vec<String> {
    (0..metadata_entry_count(metadata, field))
        .filter_map(|index| {
            crate::blocks_compat::register_block_style_handle(metadata, field, index, false, false)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPENGIST_JSON: &str = r#"{
        "name": "atareao/opengist",
        "title": "Opengist",
        "apiVersion": 3,
        "supports": {"html": false, "align": ["wide", "full"]},
        "attributes": {
            "theme": {"type": "string", "default": "auto"},
            "filename": {"type": "string", "default": ""}
        },
        "providesContext": {"atareao/theme": "theme"},
        "selectors": {"root": ".atareao-opengist"},
        "editorScript": "file:./index.js",
        "style": "file:./style.css",
        "viewScript": "file:./view.js",
        "editorStyle": "file:./editor.css"
    }"#;

    const OPENGIST_LITERAL_HANDLE_JSON: &str = r#"{
        "name": "atareao/opengist",
        "title": "Opengist",
        "supports": {"html": false},
        "style": ["otro-handle"]
    }"#;

    fn opengist_def() -> BlockDef {
        BlockDef {
            name: "atareao/opengist",
            json: OPENGIST_JSON,
            dir: "blocks/opengist",
            plugin_slug: "atareao-functionality".to_owned(),
            dynamic: true,
        }
    }

    fn installed_state(defs: Vec<BlockDef>) -> RegistryState {
        let mut state = RegistryState::new();
        state.install(defs).expect("extension blocks install once");
        state
    }

    #[test]
    fn build_orders_core_before_extension_blocks() {
        let mut state = installed_state(vec![opengist_def()]);
        let built = state.build().expect("registry builds");

        let paragraph = built
            .iter()
            .position(|t| t.name == "core/paragraph")
            .expect("core/paragraph is registered");
        let opengist = built
            .iter()
            .position(|t| t.name == "atareao/opengist")
            .expect("plugin block is registered");
        assert!(
            paragraph < opengist,
            "core blocks must come before extension blocks: {paragraph} < {opengist}"
        );
    }

    #[test]
    fn install_rejects_duplicate_block_names() {
        let mut state = RegistryState::new();
        let duplicate = BlockDef {
            name: "atareao/opengist",
            json: OPENGIST_LITERAL_HANDLE_JSON,
            dir: "blocks/opengist",
            plugin_slug: String::new(),
            dynamic: false,
        };

        assert_eq!(
            state.install(vec![opengist_def(), duplicate]),
            Err(InstallError::DuplicateName("atareao/opengist".to_owned()))
        );
    }

    #[test]
    fn install_rejects_a_block_named_like_a_core_block() {
        let mut state = RegistryState::new();
        let collides = BlockDef {
            name: "core/paragraph",
            json: r#"{"name":"core/paragraph"}"#,
            dir: "blocks/paragraph",
            plugin_slug: String::new(),
            dynamic: false,
        };

        assert_eq!(
            state.install(vec![collides]),
            Err(InstallError::DuplicateName("core/paragraph".to_owned()))
        );
    }

    #[test]
    fn install_rejects_a_block_def_name_mismatch() {
        let mut state = RegistryState::new();
        let mismatched = BlockDef {
            name: "atareao/declared",
            json: OPENGIST_JSON,
            dir: "blocks/opengist",
            plugin_slug: String::new(),
            dynamic: false,
        };

        assert_eq!(
            state.install(vec![mismatched]),
            Err(InstallError::NameMismatch {
                def: "atareao/declared",
            })
        );
    }

    #[test]
    fn install_rejects_invalid_block_json() {
        let mut state = RegistryState::new();
        let malformed = BlockDef {
            name: "atareao/broken",
            json: "{not json",
            dir: "blocks/broken",
            plugin_slug: String::new(),
            dynamic: false,
        };

        assert_eq!(
            state.install(vec![malformed]),
            Err(InstallError::InvalidJson {
                block: "atareao/broken",
            })
        );
    }

    #[test]
    fn second_install_is_rejected_and_state_is_unchanged() {
        let mut state = installed_state(vec![opengist_def()]);

        assert_eq!(
            state.install(vec![BlockDef {
                name: "atareao/other",
                json: r#"{"name":"atareao/other"}"#,
                dir: "blocks/other",
                plugin_slug: String::new(),
                dynamic: false,
            }]),
            Err(InstallError::AlreadyInitialized)
        );
        assert!(state.get(b"atareao/opengist").is_some());
        assert!(
            state.get(b"atareao/other").is_none(),
            "a rejected install must not mutate the registry"
        );
    }

    #[test]
    fn file_prefix_fields_generate_handles() {
        let state = installed_state(vec![opengist_def()]);
        let block = state.get(b"atareao/opengist").expect("block is registered");

        assert_eq!(
            block.editor_script_handles,
            vec!["atareao-opengist-editor-script".to_string()]
        );
        assert_eq!(
            block.style_handles,
            vec!["atareao-opengist-style".to_string()]
        );
        assert_eq!(
            block.view_script_handles,
            vec!["atareao-opengist-view-script".to_string()]
        );
        assert_eq!(
            block.editor_style_handles,
            vec!["atareao-opengist-editor-style".to_string()]
        );
    }

    #[test]
    fn script_and_view_script_are_separate_fields() {
        // `script` (deprecated, front + editor) and `viewScript` (front only)
        // must not be collapsed into the same field.
        let def = BlockDef {
            name: "atareao/opengist",
            json: r#"{
                "name": "atareao/opengist",
                "script": "file:./legacy.js",
                "viewScript": "file:./view.js"
            }"#,
            dir: "blocks/opengist",
            plugin_slug: String::new(),
            dynamic: true,
        };
        let state = installed_state(vec![def]);
        let block = state.get(b"atareao/opengist").expect("block is registered");

        assert_eq!(
            block.script_handles,
            vec!["atareao-opengist-script".to_owned()]
        );
        assert_eq!(
            block.view_script_handles,
            vec!["atareao-opengist-view-script".to_owned()]
        );
        assert!(
            !block
                .view_script_handles
                .contains(&"atareao-opengist-script".to_owned()),
            "`script` must not leak into `view_script_handles`"
        );
    }

    #[test]
    fn array_handles_get_an_index_suffix() {
        let def = BlockDef {
            name: "atareao/arrays",
            json: r#"{
                "name": "atareao/arrays",
                "editorScript": ["file:./index.js", "file:./second.js"],
                "viewScript": ["file:./view.js", "file:./view-two.js"]
            }"#,
            dir: "blocks/arrays",
            plugin_slug: String::new(),
            dynamic: false,
        };
        let state = installed_state(vec![def]);
        let block = state.get(b"atareao/arrays").expect("block is registered");

        assert_eq!(
            block.editor_script_handles,
            vec![
                "atareao-arrays-editor-script".to_owned(),
                "atareao-arrays-editor-script-2".to_owned(),
            ]
        );
        assert_eq!(
            block.view_script_handles,
            vec![
                "atareao-arrays-view-script".to_owned(),
                "atareao-arrays-view-script-2".to_owned(),
            ]
        );
    }

    #[test]
    fn loose_handles_are_kept_literal_in_every_field() {
        let def = BlockDef {
            name: "atareao/loose",
            json: r#"{
                "name": "atareao/loose",
                "editorScript": "loose-editor-script",
                "script": "loose-script",
                "viewScript": "loose-view-script",
                "style": "loose-style",
                "editorStyle": "loose-editor-style"
            }"#,
            dir: "blocks/loose",
            plugin_slug: String::new(),
            dynamic: false,
        };
        let state = installed_state(vec![def]);
        let block = state.get(b"atareao/loose").expect("block is registered");

        assert_eq!(
            block.editor_script_handles,
            vec!["loose-editor-script".to_owned()]
        );
        assert_eq!(block.script_handles, vec!["loose-script".to_owned()]);
        assert_eq!(
            block.view_script_handles,
            vec!["loose-view-script".to_owned()]
        );
        assert_eq!(block.style_handles, vec!["loose-style".to_owned()]);
        assert_eq!(
            block.editor_style_handles,
            vec!["loose-editor-style".to_owned()]
        );
    }

    #[test]
    fn loose_handle_is_kept_literal() {
        let state = installed_state(vec![BlockDef {
            name: "atareao/opengist",
            json: OPENGIST_LITERAL_HANDLE_JSON,
            dir: "blocks/opengist",
            plugin_slug: String::new(),
            dynamic: false,
        }]);
        let block = state.get(b"atareao/opengist").expect("block is registered");

        assert_eq!(block.style_handles, vec!["otro-handle".to_string()]);
    }

    #[test]
    fn metadata_supports_attributes_context_and_selectors_are_parsed() {
        let state = installed_state(vec![opengist_def()]);
        let block = state.get(b"atareao/opengist").expect("block is registered");

        assert!(block_has_support(Some(block), &["align"], false));
        assert!(!block_has_support(Some(block), &["html"], true));
        assert_eq!(
            array_get(&block.attribute_defaults, &["theme"]),
            Some(&Value::String(b"auto".to_vec()))
        );
        assert_eq!(
            block.provides_context,
            vec![("atareao/theme".to_string(), "theme".to_string())]
        );
        assert_eq!(
            block.selectors.get("root").and_then(|v| v.as_str()),
            Some(".atareao-opengist")
        );
        assert!(block.dynamic);
    }

    #[test]
    fn dir_and_plugin_slug_are_preserved() {
        let state = installed_state(vec![opengist_def()]);
        let block = state.get(b"atareao/opengist").expect("block is registered");

        assert_eq!(block.dir, "blocks/opengist");
        assert_eq!(block.plugin_slug, "atareao-functionality");
    }

    /// One test for the process-global path: tests in a binary share the global
    /// registry, so install, ordering, metadata and re-install are exercised in
    /// order here. An empty install leaves the slot free (B1).
    #[test]
    fn global_registry_orders_and_parses_extensions_once() {
        // Empty declarations must not consume the install slot.
        assert_eq!(install_extension_blocks(Vec::new()), Ok(()));
        assert!(!is_installed(), "an empty install must leave the slot free");

        assert_eq!(
            install_extension_blocks(vec![opengist_def()]),
            Ok(()),
            "the first non-empty install populates the global registry"
        );
        assert!(is_installed());

        let block =
            get_registered(b"atareao/opengist").expect("global registry exposes the plugin block");
        assert_eq!(
            block.editor_script_handles,
            vec!["atareao-opengist-editor-script".to_string()]
        );
        assert_eq!(
            block.style_handles,
            vec!["atareao-opengist-style".to_string()]
        );
        assert_eq!(
            block.view_script_handles,
            vec!["atareao-opengist-view-script".to_string()]
        );
        assert_eq!(
            block.editor_style_handles,
            vec!["atareao-opengist-editor-style".to_string()]
        );
        assert_eq!(block.plugin_slug, "atareao-functionality");
        assert!(all().iter().any(|t| t.name == "atareao/opengist"));

        // metadata() covers extensions and still resolves core blocks.
        let extension = metadata("atareao/opengist").expect("extension metadata");
        assert_eq!(extension["name"], "atareao/opengist");
        assert_eq!(extension["supports"]["html"], serde_json::json!(false));
        let core = metadata("core/paragraph").expect("core metadata");
        assert_eq!(core["name"], "core/paragraph");

        // registration_order() lists every core block (including the legacy
        // post-comments block without block.json) before the first extension.
        let order: Vec<&str> = registration_order().map(|t| t.name).collect();
        let first_extension = order
            .iter()
            .position(|name| *name == "atareao/opengist")
            .expect("extension appears in registration order");
        assert!(order[..first_extension].contains(&"core/post-comments"));
        assert_eq!(order[first_extension..], ["atareao/opengist"]);
        for name in REGISTRATION_ORDER {
            let position = order
                .iter()
                .position(|registered| registered == name)
                .unwrap_or_else(|| panic!("{name} missing from registration order"));
            assert!(
                position < first_extension,
                "core block {name} must precede extensions"
            );
        }

        assert_eq!(
            install_extension_blocks(vec![opengist_def()]),
            Err(InstallError::AlreadyInitialized),
            "a second install must be rejected without side effects"
        );
    }
}
