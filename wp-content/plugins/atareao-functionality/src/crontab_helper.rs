//! Server-side rendering for the `atareao/crontab-helper` block.
//!
//! The block renders a single line of HTML that only carries the cron
//! expression, the requested number of next runs and the locale. The
//! description and the upcoming executions are computed in the browser by
//! `blocks/crontab-helper/view.js` on top of `cronstrue` and the shared
//! `atareaoCron` helper, so this module never parses cron syntax itself.
//!
//! `timezone` is part of the block attributes for parity with the editor, but
//! it is deliberately not emitted: the next runs are shown in the visitor's
//! browser timezone.
//!
//! The render callback mirrors `atareao/opengist`: it is a dynamic block hooked
//! on `render_block_atareao/crontab-helper` through
//! [`wprs_sdk::hooks::add_filter_dynamic`].

use serde::Deserialize;
use wprs_php::{Key, PhpArray, Value};

/// Expression used when the block has no value.
const DEFAULT_EXPRESSION: &str = "* * * * *";
/// Timezone declared by `block.json`.
const DEFAULT_TIMEZONE: &str = "UTC";
/// Number of next runs shown by default.
const DEFAULT_SHOW_NEXT_RUNS: u32 = 5;
/// Locale declared by `block.json`.
const DEFAULT_LOCALE: &str = "es";
/// Smallest accepted `showNextRuns`; smaller values are clamped up.
const MIN_SHOW_NEXT_RUNS: u32 = 1;
/// Largest accepted `showNextRuns`; larger values are clamped down.
const MAX_SHOW_NEXT_RUNS: u32 = 50;

/// Attributes of the `atareao/crontab-helper` block, as declared by
/// `blocks/crontab-helper/block.json`.
///
/// Every field is deserialized independently and tolerantly: a single broken
/// attribute only falls back to its own default instead of resetting the whole
/// block.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CrontabHelperAttributes {
    /// Cron expression to display (`* * * * *` by default).
    #[serde(deserialize_with = "de_expression_lenient")]
    pub expression: String,
    /// Editor-facing timezone; the front end uses the browser timezone.
    #[serde(deserialize_with = "de_timezone_lenient")]
    pub timezone: String,
    /// How many upcoming executions `view.js` should compute.
    #[serde(
        default = "default_show_next_runs",
        deserialize_with = "de_show_next_runs_lenient"
    )]
    pub show_next_runs: u32,
    /// Locale passed to `cronstrue` (`es` by default).
    #[serde(deserialize_with = "de_locale_lenient")]
    pub locale: String,
}

impl Default for CrontabHelperAttributes {
    fn default() -> Self {
        Self {
            expression: DEFAULT_EXPRESSION.to_string(),
            timezone: DEFAULT_TIMEZONE.to_string(),
            show_next_runs: DEFAULT_SHOW_NEXT_RUNS,
            locale: DEFAULT_LOCALE.to_string(),
        }
    }
}

/// `serde` default for [`CrontabHelperAttributes::show_next_runs`].
fn default_show_next_runs() -> u32 {
    DEFAULT_SHOW_NEXT_RUNS
}

/// Tolerant text deserializer shared by `expression`, `timezone` and `locale`.
///
/// A JSON string is taken verbatim; anything else (missing, `null`, number,
/// object…) falls back to the field's own `fallback` instead of failing the
/// whole block.
fn de_string_or<'de, D>(deserializer: D, fallback: &str) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::String(text) => text,
        _ => fallback.to_string(),
    })
}

/// Tolerant deserializer for `expression`.
fn de_expression_lenient<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    de_string_or(deserializer, DEFAULT_EXPRESSION)
}

/// Tolerant deserializer for `timezone`.
fn de_timezone_lenient<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    de_string_or(deserializer, DEFAULT_TIMEZONE)
}

/// Tolerant deserializer for `locale`.
fn de_locale_lenient<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    de_string_or(deserializer, DEFAULT_LOCALE)
}

/// Tolerant deserializer for `showNextRuns`.
///
/// `block.json` types it as a number, but the editor may send a numeric string
/// (or nothing at all). Numbers, numeric strings and anything else that cannot
/// be read as a `u32` fall back to [`DEFAULT_SHOW_NEXT_RUNS`] instead of failing
/// the whole block.
fn de_show_next_runs_lenient<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::Number(number) => number
            .as_u64()
            .and_then(|raw| u32::try_from(raw).ok())
            .unwrap_or(DEFAULT_SHOW_NEXT_RUNS),
        serde_json::Value::String(raw) => {
            raw.trim().parse::<u32>().unwrap_or(DEFAULT_SHOW_NEXT_RUNS)
        }
        _ => DEFAULT_SHOW_NEXT_RUNS,
    })
}

/// Escapes HTML special characters. Same table as `opengist::escape_html`.
fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

/// Clamps `showNextRuns` into `1..=50`, matching `view.js`'s
/// `clampInt(value, 1, 50, 5)` helper.
fn sanitize_show_next_runs(value: u32) -> u32 {
    value.clamp(MIN_SHOW_NEXT_RUNS, MAX_SHOW_NEXT_RUNS)
}

/// Parses `block.json` attributes into [`CrontabHelperAttributes`].
///
/// Each field degrades on its own; the `unwrap_or_default` below is only the
/// last-resort guard for a payload that is not even a JSON object, so a broken
/// attribute can never break the page.
pub fn parse_crontab_attributes(raw: &serde_json::Value) -> CrontabHelperAttributes {
    CrontabHelperAttributes::deserialize(raw).unwrap_or_default()
}

/// Renders the SSR markup consumed by `blocks/crontab-helper/view.js`.
///
/// The structure is the block's DOM contract: `view.js` fills the description
/// paragraph and the next-runs list from `data-expression` and
/// `data-show-next-runs`.
pub fn render_crontab_html(attrs: &CrontabHelperAttributes) -> String {
    let expression = if attrs.expression.trim().is_empty() {
        DEFAULT_EXPRESSION
    } else {
        attrs.expression.as_str()
    };
    let expression = escape_html(expression);
    let locale = escape_html(&attrs.locale);
    let show_next_runs = sanitize_show_next_runs(attrs.show_next_runs);
    format!(
        "<div class=\"atareao-crontab-helper\" data-expression=\"{expression}\" \
         data-show-next-runs=\"{show_next_runs}\" data-locale=\"{locale}\">\
         <p class=\"atareao-crontab-helper-expression\"><code>{expression}</code></p>\
         <p class=\"atareao-crontab-helper-description\"></p>\
         <ul class=\"atareao-crontab-helper-next-runs\"></ul></div>"
    )
}

/// Converts the block's `attrs` (`PhpArray`) to JSON with the `block.json`
/// keys (`expression`, `timezone`, `showNextRuns`, `locale`).
///
/// Accepts `Value::String` and `Value::Int`; `showNextRuns` becomes a JSON
/// number when it parses as one. Anything else is omitted so the serde
/// defaults apply.
pub fn php_attrs_to_json(attrs: &PhpArray) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    for name in ["expression", "timezone", "showNextRuns", "locale"] {
        let raw = match attrs.get(&Key::from_bytes(name.as_bytes().to_vec())) {
            Some(Value::String(bytes)) => String::from_utf8_lossy(bytes).into_owned(),
            Some(Value::Int(int)) => int.to_string(),
            _ => continue,
        };
        let value = if name == "showNextRuns" {
            raw.trim()
                .parse::<u32>()
                .map_or_else(|_| serde_json::Value::String(raw), serde_json::Value::from)
        } else {
            serde_json::Value::String(raw)
        };
        map.insert(name.to_string(), value);
    }
    serde_json::Value::Object(map)
}

/// Extracts the parsed block's `attrs` (`args[1]`) to JSON.
fn block_attrs_json(args: &[Value]) -> serde_json::Value {
    let Some(Value::Array(block)) = args.get(1) else {
        return serde_json::Value::Object(serde_json::Map::new());
    };
    match block.get(&Key::from_bytes(b"attrs".to_vec())) {
        Some(Value::Array(attrs)) => php_attrs_to_json(attrs),
        _ => serde_json::Value::Object(serde_json::Map::new()),
    }
}

/// Registers the block's dynamic render callback:
/// `add_filter("render_block_atareao/crontab-helper", …)`.
pub fn register_crontab_render_callback<C: crate::context::AtareaoContext + 'static>(cx: &mut C) {
    wprs_sdk::hooks::add_filter_dynamic(
        cx,
        "render_block_atareao/crontab-helper",
        10,
        3,
        |_cx, args| {
            let attrs = parse_crontab_attributes(&block_attrs_json(args));
            Value::String(render_crontab_html(&attrs).into_bytes())
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCtx;
    use serde_json::json;
    use wprs_sdk::hooks::{apply_filters_dynamic, has_filter};

    /// `{}` must fall back to the `block.json` defaults.
    #[test]
    fn parse_crontab_attributes_defaults() {
        let attrs = parse_crontab_attributes(&json!({}));

        assert_eq!(attrs.expression, "* * * * *");
        assert_eq!(attrs.timezone, "UTC");
        assert_eq!(attrs.show_next_runs, 5);
        assert_eq!(attrs.locale, "es");
    }

    /// Every camelCase key in `block.json` must be read.
    #[test]
    fn parse_crontab_attributes_reads_values() {
        let attrs = parse_crontab_attributes(&json!({
            "expression": "*/15 9-17 * * 1-5",
            "timezone": "Europe/Madrid",
            "showNextRuns": 10,
            "locale": "en",
        }));

        assert_eq!(attrs.expression, "*/15 9-17 * * 1-5");
        assert_eq!(attrs.timezone, "Europe/Madrid");
        assert_eq!(attrs.show_next_runs, 10);
        assert_eq!(attrs.locale, "en");
    }

    /// A numeric `showNextRuns` arriving as a JSON string is accepted.
    #[test]
    fn parse_crontab_attributes_accepts_numeric_string_show_next_runs() {
        let attrs = parse_crontab_attributes(&json!({ "showNextRuns": "7" }));

        assert_eq!(attrs.show_next_runs, 7);
    }

    /// A malformed payload degrades to the defaults instead of failing.
    #[test]
    fn parse_crontab_attributes_tolerates_garbage() {
        let attrs = parse_crontab_attributes(&json!({
            "expression": 42,
            "showNextRuns": "many",
        }));

        assert_eq!(attrs.expression, "* * * * *");
        assert_eq!(attrs.show_next_runs, 5);
    }

    /// A single garbage field must not reset the whole attribute set: the
    /// valid `expression` survives while only `locale` falls back.
    #[test]
    fn parse_crontab_attributes_garbage_field_is_isolated() {
        let attrs = parse_crontab_attributes(&json!({
            "expression": "0 3 * * *",
            "locale": 42,
        }));

        assert_eq!(attrs.expression, "0 3 * * *");
        assert_eq!(attrs.locale, "es");
        assert_eq!(attrs.timezone, "UTC");
        assert_eq!(attrs.show_next_runs, 5);
    }

    /// The expression is escaped in both the attribute and the visible code.
    #[test]
    fn render_escapes_expression() {
        let attrs = CrontabHelperAttributes {
            expression: "<script>\"'&".to_string(),
            ..CrontabHelperAttributes::default()
        };
        let html = render_crontab_html(&attrs);

        assert!(html.contains("&lt;script&gt;"), "html: {html}");
        assert!(html.contains("&quot;"), "html: {html}");
        assert!(html.contains("&#x27;"), "html: {html}");
        assert!(html.contains("&amp;"), "html: {html}");
        assert!(!html.contains("<script>"), "html: {html}");
    }

    /// The locale is escaped in the `data-locale` attribute.
    #[test]
    fn render_escapes_locale() {
        let attrs = CrontabHelperAttributes {
            locale: "<script>\"'&".to_string(),
            ..CrontabHelperAttributes::default()
        };
        let html = render_crontab_html(&attrs);

        assert!(html.contains("&lt;script&gt;"), "html: {html}");
        assert!(html.contains("&quot;"), "html: {html}");
        assert!(html.contains("&#x27;"), "html: {html}");
        assert!(html.contains("&amp;"), "html: {html}");
        assert!(!html.contains("<script>"), "html: {html}");
    }

    /// An empty or whitespace-only expression falls back to the default one in
    /// both the attribute and the visible code.
    #[test]
    fn render_empty_expression_uses_default() {
        for expression in ["", "   "] {
            let attrs = CrontabHelperAttributes {
                expression: expression.to_string(),
                ..CrontabHelperAttributes::default()
            };
            let html = render_crontab_html(&attrs);

            assert!(
                html.contains("data-expression=\"* * * * *\""),
                "expression={expression:?} debe pintar el default, html: {html}"
            );
            assert!(
                html.contains("<code>* * * * *</code>"),
                "expression={expression:?} debe pintar el default, html: {html}"
            );
        }
    }

    /// The DOM contract the `view.js` relies on must be present verbatim.
    #[test]
    fn render_contains_contract_containers() {
        let attrs = parse_crontab_attributes(&json!({
            "expression": "0 3 * * *",
            "locale": "es",
            "showNextRuns": 3,
        }));
        let html = render_crontab_html(&attrs);

        assert!(
            html.contains("class=\"atareao-crontab-helper\""),
            "html: {html}"
        );
        assert!(
            html.contains("data-expression=\"0 3 * * *\""),
            "html: {html}"
        );
        assert!(
            html.contains("class=\"atareao-crontab-helper-expression\""),
            "html: {html}"
        );
        assert!(
            html.contains("class=\"atareao-crontab-helper-description\""),
            "html: {html}"
        );
        assert!(
            html.contains("class=\"atareao-crontab-helper-next-runs\""),
            "html: {html}"
        );
    }

    /// `showNextRuns` is clamped into `1..=50` (0→1, 51→50, 1000→50), matching
    /// the `view.js` `clampInt(value, 1, 50, 5)` helper.
    #[test]
    fn render_sanitizes_show_next_runs() {
        for (value, expected) in [
            (0_u32, 1_u32),
            (1, 1),
            (3, 3),
            (50, 50),
            (51, 50),
            (1000, 50),
        ] {
            let attrs = CrontabHelperAttributes {
                show_next_runs: value,
                ..CrontabHelperAttributes::default()
            };
            let needle = format!("data-show-next-runs=\"{expected}\"");
            assert!(
                render_crontab_html(&attrs).contains(&needle),
                "showNextRuns={value} debe renderizar {expected}"
            );
        }
    }

    /// `php_attrs_to_json` maps the `PhpArray` keys and keeps `showNextRuns`
    /// numeric when it arrives as an `Int`.
    #[test]
    fn php_attrs_to_json_maps_camel_case_and_types() {
        let mut attrs = PhpArray::new();
        attrs.insert(
            Key::from_bytes(b"expression".to_vec()),
            Value::String(b"0 3 * * *".to_vec()),
        );
        attrs.insert(
            Key::from_bytes(b"timezone".to_vec()),
            Value::String(b"Europe/Madrid".to_vec()),
        );
        attrs.insert(Key::from_bytes(b"showNextRuns".to_vec()), Value::Int(3));
        attrs.insert(
            Key::from_bytes(b"locale".to_vec()),
            Value::String(b"es".to_vec()),
        );

        let json = php_attrs_to_json(&attrs);
        assert_eq!(json["showNextRuns"], serde_json::json!(3));
        let parsed = parse_crontab_attributes(&json);
        assert_eq!(parsed.expression, "0 3 * * *");
        assert_eq!(parsed.timezone, "Europe/Madrid");
        assert_eq!(parsed.show_next_runs, 3);
        assert_eq!(parsed.locale, "es");
    }

    /// `php_attrs_to_json` ignores non-scalar PHP values (`Bool`, `Float`,
    /// `Null`) and never lets garbage in one field reset the valid ones.
    #[test]
    fn php_attrs_to_json_ignores_non_scalar_values() {
        let mut attrs = PhpArray::new();
        attrs.insert(
            Key::from_bytes(b"expression".to_vec()),
            Value::String(b"0 3 * * *".to_vec()),
        );
        attrs.insert(
            Key::from_bytes(b"timezone".to_vec()),
            Value::String(b"Europe/Madrid".to_vec()),
        );
        attrs.insert(Key::from_bytes(b"showNextRuns".to_vec()), Value::Int(7));
        // Garbage values that must be silently omitted.
        attrs.insert(Key::from_bytes(b"locale".to_vec()), Value::Bool(true));
        attrs.insert(
            Key::from_bytes(b"unknown_float".to_vec()),
            Value::Float(1.5),
        );
        attrs.insert(Key::from_bytes(b"unknown_null".to_vec()), Value::Null);

        let json = php_attrs_to_json(&attrs);
        assert!(
            json.get("locale").is_none(),
            "locale basura se omite: {json}"
        );
        assert!(
            json.get("unknown_float").is_none(),
            "Float se omite: {json}"
        );
        assert!(json.get("unknown_null").is_none(), "Null se omite: {json}");

        let parsed = parse_crontab_attributes(&json);
        assert_eq!(parsed.expression, "0 3 * * *");
        assert_eq!(parsed.timezone, "Europe/Madrid");
        assert_eq!(parsed.show_next_runs, 7);
        assert_eq!(parsed.locale, "es");
    }

    /// `block_attrs_json` returns a safe empty object when `args` is
    /// incomplete or `attrs` is not a `PhpArray`.
    #[test]
    fn block_attrs_json_tolerates_incomplete_args() {
        // Only one argument: the block array is missing.
        assert_eq!(
            block_attrs_json(&[Value::String(b"rendered".to_vec())]),
            json!({})
        );
        // Second argument is not an array.
        assert_eq!(
            block_attrs_json(&[Value::Null, Value::String(b"nope".to_vec())]),
            json!({})
        );
        // Block array without `attrs`.
        assert_eq!(
            block_attrs_json(&[Value::Null, Value::Array(PhpArray::new())]),
            json!({})
        );
        // `attrs` present but not a `PhpArray`.
        let mut block = PhpArray::new();
        block.insert(
            Key::from_bytes(b"attrs".to_vec()),
            Value::String(b"x".to_vec()),
        );
        assert_eq!(
            block_attrs_json(&[Value::Null, Value::Array(block)]),
            json!({})
        );
    }

    /// The callback must be hooked on the block's dynamic render filter.
    #[test]
    fn register_crontab_render_callback_registers_filter() {
        let mut cx = TestCtx::new();
        register_crontab_render_callback(&mut cx);

        assert!(has_filter(&mut cx, "render_block_atareao/crontab-helper"));
    }

    /// End-to-end: a parsed block goes through the filter and comes back as the
    /// escaped SSR markup.
    #[test]
    fn register_crontab_render_callback_renders_html_through_filter() {
        let mut cx = TestCtx::new();
        register_crontab_render_callback(&mut cx);

        let mut attrs = PhpArray::new();
        attrs.insert(
            Key::from_bytes(b"expression".to_vec()),
            Value::String(b"<b>* * * * *</b>".to_vec()),
        );
        attrs.insert(Key::from_bytes(b"showNextRuns".to_vec()), Value::Int(3));
        let mut block = PhpArray::new();
        block.insert(
            Key::from_bytes(b"blockName".to_vec()),
            Value::String(b"atareao/crontab-helper".to_vec()),
        );
        block.insert(Key::from_bytes(b"attrs".to_vec()), Value::Array(attrs));

        let out = apply_filters_dynamic(
            &mut cx,
            "render_block_atareao/crontab-helper",
            Value::String(Vec::new()),
            &[Value::Array(block), Value::Null],
        );
        let html = match out {
            Value::String(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            other => panic!("expected String, got {other:?}"),
        };

        assert!(
            html.contains("&lt;b&gt;* * * * *&lt;/b&gt;"),
            "html: {html}"
        );
        assert!(html.contains("data-show-next-runs=\"3\""), "html: {html}");
        assert!(
            html.contains("class=\"atareao-crontab-helper\""),
            "html: {html}"
        );
    }

    /// End-to-end: special characters in the expression reach the filter and
    /// come out escaped in the final HTML.
    #[test]
    fn register_crontab_render_callback_escapes_special_chars() {
        let mut cx = TestCtx::new();
        register_crontab_render_callback(&mut cx);

        let mut attrs = PhpArray::new();
        attrs.insert(
            Key::from_bytes(b"expression".to_vec()),
            Value::String(b"0 3 * * * <script>\"'&".to_vec()),
        );
        let mut block = PhpArray::new();
        block.insert(
            Key::from_bytes(b"blockName".to_vec()),
            Value::String(b"atareao/crontab-helper".to_vec()),
        );
        block.insert(Key::from_bytes(b"attrs".to_vec()), Value::Array(attrs));

        let out = apply_filters_dynamic(
            &mut cx,
            "render_block_atareao/crontab-helper",
            Value::String(Vec::new()),
            &[Value::Array(block), Value::Null],
        );
        let html = match out {
            Value::String(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            other => panic!("expected String, got {other:?}"),
        };

        assert!(!html.contains("<script>"), "html: {html}");
        assert!(
            html.contains("0 3 * * * &lt;script&gt;&quot;&#x27;&amp;"),
            "html: {html}"
        );
    }
}
