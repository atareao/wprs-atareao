//! Host context required by `atareao-functionality` runtime hooks.
//!
//! [`AtareaoContext`] composes [`WprsCfContext`] and [`WprsSecurityContext`].
//! Both are blanket-implemented by their crates over `PluginHost`:
//! `WprsCfContext` for hosts that also support escaping/KSES formatting, and
//! `WprsSecurityContext` for any `PluginHost`. A runtime `Ctx` that already
//! hosts `wprs-cf` and `wprs-security` therefore satisfies this trait; there is
//! no extra `impl` to write in the binary.
//!
//! S0 made custom post types declarative (`Plugin::post_types`), so S1 does not
//! consume this trait yet. Rewrites, meta boxes, REST fields and the Matrix
//! integration (S2–S5) will register their hooks through it.

use wprs_plugin_cf::WprsCfContext;
use wprs_plugin_security::WprsSecurityContext;
use wprs_sdk::SharedStateMap;

/// Context required by `atareao-functionality` runtime hooks.
///
/// [`AtareaoContext::atareao_shared_state`] delegates to
/// `PluginHost::host_shared_state`, the same process-wide map used by every
/// compiled plugin; it is a plugin-specific entry point, not a separate store.
pub trait AtareaoContext: WprsCfContext + WprsSecurityContext {
    /// Process-wide typed state shared by every request and compiled plugin.
    fn atareao_shared_state(&self) -> &SharedStateMap {
        self.host_shared_state()
    }
}

impl<C> AtareaoContext for C where C: WprsCfContext + WprsSecurityContext {}
