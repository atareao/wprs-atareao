//! HTML escaping shared by the server-side block renderers.
//!
//! `opengist`, `crontab-helper` and `podcast-player` interpolate host data into
//! markup and must escape it identically. A single table here keeps the three
//! renderers from drifting apart.

/// Escapes the five HTML-significant characters so a value can be embedded in
/// both element text and quoted attribute values.
pub(crate) fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}
