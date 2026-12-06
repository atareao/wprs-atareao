//! Host context required by `atareao-functionality` runtime hooks.
//!
//! [`AtareaoContext`] composes [`WprsCfContext`], [`WprsSecurityContext`] and
//! [`wprs_http_client::HttpContext`]. All three are blanket-implemented over
//! `PluginHost`: `WprsCfContext` for hosts that also support escaping/KSES
//! formatting, `WprsSecurityContext` for any `PluginHost`, and `HttpContext`
//! for hosts that provide the HTTP client services. A runtime `Ctx` that hosts
//! `wprs-cf`, `wprs-security` and `wprs-http-client` therefore satisfies this
//! trait; there is no extra `impl` to write in the binary.
//!
//! The `HttpContext` bound is required by the OpenGist block (S5), whose
//! server-side fetch uses `wp_safe_remote_get`.

use wprs_plugin_cf::WprsCfContext;
use wprs_plugin_security::WprsSecurityContext;
use wprs_sdk::SharedStateMap;

/// Context required by `atareao-functionality` runtime hooks.
///
/// [`AtareaoContext::atareao_shared_state`] delegates to
/// `PluginHost::host_shared_state`, the same process-wide map used by every
/// compiled plugin; it is a plugin-specific entry point, not a separate store.
pub trait AtareaoContext:
    WprsCfContext + WprsSecurityContext + wprs_http_client::HttpContext
{
    /// Process-wide typed state shared by every request and compiled plugin.
    fn atareao_shared_state(&self) -> &SharedStateMap {
        self.host_shared_state()
    }
}

impl<C> AtareaoContext for C where
    C: WprsCfContext + WprsSecurityContext + wprs_http_client::HttpContext
{
}
