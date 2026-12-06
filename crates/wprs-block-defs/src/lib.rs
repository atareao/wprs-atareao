#![forbid(unsafe_code)]
//! Block type declarations embedded by compiled WPRS plugins.
//!
//! [`BlockDef`] lives in this leaf crate (no dependencies) so both the block
//! engine (`wprs-blocks`) and the data model (`wprs-model`) can name it without
//! a dependency cycle: `wprs-model` reaches `wprs-blocks` transitively through
//! `wprs-formatting`, so `wprs-blocks` cannot depend on `wprs-model` directly.

/// A block type declared by a compiled plugin.
///
/// The embedded source fields are `'static` because `block.json` is embedded
/// with `include_str!`. Only compiled plugins can declare blocks; a
/// `block.json` read from disk at runtime is not supported.
///
/// `plugin_slug` is owned rather than `&'static str`: the SDK fills it from the
/// owning [`PluginMeta`](https://docs.rs/wprs-sdk) slug at aggregation time, so
/// `BlockDef` therefore derives `Clone` (not `Copy`). Every other field is
/// `Copy`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockDef {
    /// Fully qualified block name (`"atareao/opengist"`). Must match the
    /// `name` in the embedded `block.json`.
    pub name: &'static str,
    /// Raw `block.json` contents (`include_str!("../blocks/opengist/block.json")`).
    pub json: &'static str,
    /// Block directory relative to the plugin (`"blocks/opengist"`).
    pub dir: &'static str,
    /// Plugin slug that owns the block (`"atareao-functionality"`). The SDK
    /// overwrites it with the owning `PluginMeta::slug`, so plugins may leave it
    /// empty; it is never derived from the block namespace.
    pub plugin_slug: String,
    /// Registered with a render callback on the plugin side.
    pub dynamic: bool,
}
