//! Block type declarations declared by compiled-in plugins.
//!
//! The [`BlockDef`] type itself lives in the dependency-free `wprs-block-defs`
//! crate so `wprs-blocks` and `wprs-model` can share it without a dependency
//! cycle (`wprs-model` reaches `wprs-blocks` through `wprs-formatting`). This
//! module re-exports it under the model path used by `wprs-sdk`.

pub use wprs_block_defs::BlockDef;
