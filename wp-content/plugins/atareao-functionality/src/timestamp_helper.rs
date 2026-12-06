//! Server-side rendering for the `atareao/timestamp-helper` block.
//!
//! The block shows one Unix timestamp in four representations (unix, ISO 8601,
//! RFC 2822 and a Spanish relative phrase) computed with a single IANA timezone.
//! All four rows are always emitted so the editor and the front end share one
//! markup contract; the `format` attribute only marks which row is the primary
//! one (`data-primary="true"`).
//!
//! Absolute formats are deterministic and therefore computed only here. The
//! relative phrase is computed with the server clock through the pure
//! [`humanize`] function and then refreshed in the browser by
//! `blocks/timestamp-helper/view.js`, which reuses the exact same thresholds in
//! `blocks/timestamp-helper/timestamp.js`.
//!
//! Attribute parsing is total and never panics: anything that is not a number,
//! a known format slug or a valid IANA zone falls back to `0`, `human` and
//! `UTC`, and the emitted `data-timezone` is the canonical `Tz` name, never the
//! raw attribute, so the attribute cannot inject markup.
//!
//! The render callback mirrors `atareao/crontab-helper`: it is a dynamic block
//! hooked on `render_block_atareao/timestamp-helper` through
//! [`wprs_sdk::hooks::add_filter_dynamic`].

// RED phase: every public body is a `todo!()` until the GREEN step fills it in,
// so the surface below is referenced only by tests.
#![allow(dead_code, unused_variables)]

use chrono_tz::Tz;

/// Lowest timestamp `chrono` can represent (`DateTime::<Utc>::MIN_UTC`).
pub const MIN_TIMESTAMP: i64 = -8_334_601_228_800;
/// Highest timestamp `chrono` can represent (`DateTime::<Utc>::MAX_UTC`).
pub const MAX_TIMESTAMP: i64 = 8_210_266_876_799;

/// Representation the block treats as the primary row.
///
/// Mirrors the `format` attribute enum declared by
/// `blocks/timestamp-helper/block.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimestampFormat {
    /// ISO 8601 / RFC 3339 (`2024-01-01T00:00:00Z`).
    Iso,
    /// RFC 2822 (`Mon, 01 Jan 2024 00:00:00 +0000`).
    Rfc2822,
    /// Raw Unix seconds.
    Unix,
    /// Spanish relative phrase (`hace 2 años`).
    Human,
}

/// Attributes of the `atareao/timestamp-helper` block, already normalized.
///
/// Every field is the result of a tolerant parse: out-of-range timestamps are
/// saturated to [`MIN_TIMESTAMP`]/[`MAX_TIMESTAMP`], unknown formats fall back
/// to [`TimestampFormat::Human`] and unknown zones fall back to [`Tz::UTC`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimestampHelperAttributes {
    /// Unix seconds to display.
    pub timestamp: i64,
    /// Row marked as primary.
    pub format: TimestampFormat,
    /// IANA zone used for the ISO and RFC 2822 rows.
    pub timezone: Tz,
}

/// Parses the block attributes tolerantly.
///
/// Never panics and never fails: each attribute falls back to its own default
/// instead of resetting the whole block.
pub fn parse_timestamp_attributes(raw: &serde_json::Value) -> TimestampHelperAttributes {
    todo!("RED")
}

/// Builds the Spanish relative phrase for `ts_unix` as seen from `now_unix`.
///
/// Pure so the tests and `blocks/timestamp-helper/timestamp.js` can share the
/// same vectors; `now` is injected instead of read from the clock.
pub fn humanize(now_unix: i64, ts_unix: i64) -> String {
    todo!("RED")
}

/// Renders the block with an explicit `now`, for deterministic tests.
pub fn render_timestamp_html_with_now(
    attrs: &TimestampHelperAttributes,
    now_unix: i64,
) -> String {
    todo!("RED")
}

/// Renders the block with the current server clock.
pub fn render_timestamp_html(attrs: &TimestampHelperAttributes) -> String {
    todo!("RED")
}

/// Registers the block's dynamic render callback:
/// `add_filter("render_block_atareao/timestamp-helper", …)`.
pub fn register_timestamp_render_callback<C: crate::context::AtareaoContext + 'static>(cx: &mut C) {
    // RED: deliberately a no-op. `Plugin::load` calls this on every request, so
    // a panicking stub here would also break the pre-existing `load` tests; the
    // `add_filter_dynamic` registration lands in the GREEN step and makes
    // `register_timestamp_render_callback_registers_filter` pass.
    let _ = cx;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCtx;
    use serde_json::json;
    use wprs_sdk::hooks::has_filter;

    /// Reference clock used by the render tests: 2026-12-06T00:00:00Z.
    const NOW: i64 = 1_796_515_200;

    /// `data-format` slugs of the `<li>` rows, in document order.
    fn row_formats(html: &str) -> Vec<&str> {
        html.split("<li ")
            .skip(1)
            .filter_map(|chunk| {
                let tag = chunk.split('>').next()?;
                let rest = tag.split("data-format=\"").nth(1)?;
                rest.split('"').next()
            })
            .collect()
    }

    /// `data-format` slugs of the rows that carry `data-primary="true"`.
    fn primary_formats(html: &str) -> Vec<&str> {
        html.split("<li ")
            .skip(1)
            .filter_map(|chunk| {
                let tag = chunk.split('>').next()?;
                if !tag.contains("data-primary=\"true\"") {
                    return None;
                }
                let rest = tag.split("data-format=\"").nth(1)?;
                rest.split('"').next()
            })
            .collect()
    }

    /// `{}` must fall back to the `block.json` defaults.
    #[test]
    fn parse_timestamp_attributes_defaults() {
        let attrs = parse_timestamp_attributes(&json!({}));

        assert_eq!(attrs.timestamp, 0);
        assert_eq!(attrs.format, TimestampFormat::Human);
        assert_eq!(attrs.timezone, Tz::UTC);
    }

    /// Every camelCase key in `block.json` must be read.
    #[test]
    fn parse_timestamp_attributes_reads_values() {
        let attrs = parse_timestamp_attributes(&json!({
            "timestamp": 1_704_067_200,
            "format": "iso",
            "timezone": "Europe/Madrid",
        }));

        assert_eq!(attrs.timestamp, 1_704_067_200);
        assert_eq!(attrs.format, TimestampFormat::Iso);
        assert_eq!(attrs.timezone, Tz::Europe__Madrid);
    }

    /// All four enum slugs map to their variant.
    #[test]
    fn parse_timestamp_attributes_reads_every_format() {
        let cases = [
            ("iso", TimestampFormat::Iso),
            ("rfc2822", TimestampFormat::Rfc2822),
            ("unix", TimestampFormat::Unix),
            ("human", TimestampFormat::Human),
        ];
        for (raw, expected) in cases {
            let attrs = parse_timestamp_attributes(&json!({ "format": raw }));
            assert_eq!(attrs.format, expected, "format = {raw}");
        }
    }

    /// Fractional timestamps are truncated towards zero.
    #[test]
    fn parse_timestamp_attributes_truncates_fractional_timestamp() {
        let attrs = parse_timestamp_attributes(&json!({ "timestamp": -86_400.9 }));

        assert_eq!(attrs.timestamp, -86_400);
    }

    /// Integer negative timestamps stay valid (pre-1970 dates).
    #[test]
    fn parse_timestamp_attributes_keeps_negative_integers() {
        let attrs = parse_timestamp_attributes(&json!({ "timestamp": -86_400 }));

        assert_eq!(attrs.timestamp, -86_400);
    }

    /// Values that are not numbers fall back to `0`.
    #[test]
    fn parse_timestamp_attributes_rejects_non_numeric_timestamps() {
        for raw in [json!(null), json!(true), json!({"seconds": 1})] {
            let attrs = parse_timestamp_attributes(&json!({ "timestamp": raw }));
            assert_eq!(attrs.timestamp, 0, "timestamp = {raw}");
        }
    }

    /// Garbage attributes must not panic nor inject markup.
    #[test]
    fn parse_timestamp_attributes_falls_back_on_garbage() {
        let attrs = parse_timestamp_attributes(&json!({
            "timestamp": "no-es-numero",
            "format": 42,
            "timezone": "<script>alert(1)</script>",
        }));

        assert_eq!(attrs.timestamp, 0);
        assert_eq!(attrs.format, TimestampFormat::Human);
        assert_eq!(attrs.timezone, Tz::UTC);

        let html = render_timestamp_html_with_now(&attrs, NOW);
        assert!(html.contains("data-timestamp=\"0\""));
        assert!(html.contains("data-format=\"human\""));
        assert!(html.contains("data-timezone=\"UTC\""));
        assert!(!html.contains("<script>"), "el HTML no debe reflejar la entrada cruda");
    }

    /// Missing, empty or non-IANA zones fall back to `UTC`.
    #[test]
    fn parse_timestamp_attributes_falls_back_to_utc_timezone() {
        for raw in [json!(null), json!(""), json!("Mars/Olympus")] {
            let attrs = parse_timestamp_attributes(&json!({ "timezone": raw }));
            assert_eq!(attrs.timezone, Tz::UTC, "timezone = {raw}");
        }
    }

    /// Out-of-range timestamps saturate instead of wrapping or panicking.
    #[test]
    fn parse_timestamp_attributes_saturates_out_of_range() {
        let max = parse_timestamp_attributes(&json!({ "timestamp": i64::MAX }));
        assert_eq!(max.timestamp, MAX_TIMESTAMP);

        let min = parse_timestamp_attributes(&json!({ "timestamp": i64::MIN }));
        assert_eq!(min.timestamp, MIN_TIMESTAMP);

        let huge = parse_timestamp_attributes(&json!({ "timestamp": 1e30 }));
        assert_eq!(huge.timestamp, MAX_TIMESTAMP);
    }

    /// Vectors shared with `blocks/timestamp-helper/timestamp.js`.
    #[test]
    fn humanize_matches_shared_vectors() {
        let now = 1_800_000_000;
        let cases = [
            (0, "ahora mismo"),
            (10, "ahora mismo"),
            (59, "hace 59 segundos"),
            (60, "hace 1 minuto"),
            (3_599, "hace 59 minutos"),
            (3_600, "hace 1 hora"),
            (86_399, "hace 23 horas"),
            (86_400, "hace 1 día"),
            (2_592_000, "hace 1 mes"),
            (31_536_000, "hace 1 año"),
            (63_072_000, "hace 2 años"),
        ];
        for (delta, expected) in cases {
            assert_eq!(humanize(now, now - delta), expected, "Δ = {delta} s");
        }
    }

    /// The second bucket never reports zero seconds.
    #[test]
    fn humanize_uses_a_minimum_of_one_second() {
        assert_eq!(humanize(1_800_000_000, 1_800_000_000 - 1), "hace 1 segundo");
    }

    /// Future timestamps read as `dentro de N unidad`.
    #[test]
    fn humanize_reads_future_timestamps() {
        let now = 1_800_000_000;
        assert_eq!(humanize(now, now + 90_000), "dentro de 1 día");
        assert_eq!(humanize(now, now + 3_600), "dentro de 1 hora");
    }

    /// Full markup contract for a fixed timestamp in UTC, human as primary.
    #[test]
    fn render_timestamp_html_matches_contract_in_utc() {
        let attrs = TimestampHelperAttributes {
            timestamp: 1_704_067_200,
            format: TimestampFormat::Human,
            timezone: Tz::UTC,
        };
        let html = render_timestamp_html_with_now(&attrs, NOW);

        assert!(html.contains("data-timestamp=\"1704067200\""));
        assert!(html.contains("data-format=\"human\""));
        assert!(html.contains("data-timezone=\"UTC\""));

        assert!(html.contains(">Unix<"));
        assert!(html.contains(">1704067200<"));

        assert!(html.contains(">ISO 8601<"));
        assert!(html.contains("2024-01-01T00:00:00Z"));

        assert!(html.contains(">RFC 2822<"));
        assert!(html.contains("Mon, 01 Jan 2024 00:00:00 +0000"));

        assert!(html.contains("hace 2 años"));

        assert_eq!(row_formats(&html), ["unix", "iso", "rfc2822", "human"]);
        assert_eq!(primary_formats(&html), ["human"]);
    }

    /// A non-UTC zone shifts the absolute rows but never the unix row.
    #[test]
    fn render_timestamp_html_respects_the_timezone() {
        let attrs = TimestampHelperAttributes {
            timestamp: 1_704_067_200,
            format: TimestampFormat::Human,
            timezone: Tz::Europe__Madrid,
        };
        let html = render_timestamp_html_with_now(&attrs, NOW);

        assert!(html.contains("data-timezone=\"Europe/Madrid\""));
        assert!(html.contains("2024-01-01T01:00:00+01:00"));
        assert!(html.contains("Mon, 01 Jan 2024 01:00:00 +0100"));
        assert!(html.contains(">1704067200<"));
    }

    /// `format` only moves the primary marker.
    #[test]
    fn render_timestamp_html_marks_the_requested_format_as_primary() {
        let attrs = TimestampHelperAttributes {
            timestamp: 1_704_067_200,
            format: TimestampFormat::Iso,
            timezone: Tz::UTC,
        };
        let html = render_timestamp_html_with_now(&attrs, NOW);

        assert_eq!(primary_formats(&html), ["iso"]);
        assert!(html.contains("atareao-timestamp-helper-primary"));
    }

    /// Pre-1970 timestamps render without wrapping.
    #[test]
    fn render_timestamp_html_renders_pre_1970_timestamps() {
        let attrs = TimestampHelperAttributes {
            timestamp: -86_400,
            format: TimestampFormat::Human,
            timezone: Tz::UTC,
        };
        let html = render_timestamp_html_with_now(&attrs, NOW);

        assert!(html.contains(">-86400<"));
        assert!(html.contains("1969-12-31T00:00:00Z"));
    }

    /// The callback must be hooked on the block's dynamic render filter.
    #[test]
    fn register_timestamp_render_callback_registers_filter() {
        let mut cx = TestCtx::new();
        register_timestamp_render_callback(&mut cx);

        assert!(has_filter(&mut cx, "render_block_atareao/timestamp-helper"));
    }
}
