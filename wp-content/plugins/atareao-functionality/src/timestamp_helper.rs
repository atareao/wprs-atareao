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

use chrono::{DateTime, SecondsFormat, TimeZone, Utc};
use chrono_tz::Tz;
use wprs_php::{Key, PhpArray, Value};

/// Lowest timestamp `chrono` can represent (`DateTime::<Utc>::MIN_UTC`).
pub const MIN_TIMESTAMP: i64 = DateTime::<Utc>::MIN_UTC.timestamp();
/// Highest timestamp `chrono` can represent (`DateTime::<Utc>::MAX_UTC`).
pub const MAX_TIMESTAMP: i64 = DateTime::<Utc>::MAX_UTC.timestamp();

/// Safety margin kept between a saturated timestamp and the representable
/// bounds before converting to a zone.
///
/// `DateTime::with_timezone` shifts the instant by the zone offset and panics
/// when the result leaves `chrono`'s range (`Local time out of range for
/// NaiveDateTime`). IANA offsets stay within ±14 h, so two days of margin cover
/// every valid zone; the Unix representation is still the requested timestamp.
const ZONE_MARGIN: i64 = 2 * DAY;

/// `block.json` key of the timestamp, kept in one place for the PHP bridge.
const ATTR_TIMESTAMP: &str = "timestamp";
/// `block.json` key of the primary row.
const ATTR_FORMAT: &str = "format";
/// `block.json` key of the IANA zone.
const ATTR_TIMEZONE: &str = "timezone";

/// Seconds below which any difference reads as `ahora mismo`.
const NOW_THRESHOLD: i64 = 45;
/// Seconds in a minute.
const MINUTE: i64 = 60;
/// Seconds in an hour.
const HOUR: i64 = 3_600;
/// Seconds in a day.
const DAY: i64 = 86_400;
/// Seconds in a 30-day month.
const MONTH: i64 = 2_592_000;
/// Seconds in a 365-day year.
const YEAR: i64 = 31_536_000;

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

impl TimestampFormat {
    /// `data-format` slug of the row, identical to the `block.json` enum value.
    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Self::Iso => "iso",
            Self::Rfc2822 => "rfc2822",
            Self::Unix => "unix",
            Self::Human => "human",
        }
    }

    /// Maps a `block.json` slug back to the variant; unknown slugs are rejected.
    fn from_slug(raw: &str) -> Option<Self> {
        match raw {
            "iso" => Some(Self::Iso),
            "rfc2822" => Some(Self::Rfc2822),
            "unix" => Some(Self::Unix),
            "human" => Some(Self::Human),
            _ => None,
        }
    }

    /// Rows always emitted, in document order, with their `<dt>` label.
    const ROWS: [(Self, &'static str); 4] = [
        (Self::Unix, "Unix"),
        (Self::Iso, "ISO 8601"),
        (Self::Rfc2822, "RFC 2822"),
        (Self::Human, "Relativo"),
    ];
}

/// Unit of a relative phrase, with its Spanish singular/plural forms.
#[derive(Debug, Clone, Copy)]
enum RelativeUnit {
    /// `segundo(s)`.
    Second,
    /// `minuto(s)`.
    Minute,
    /// `hora(s)`.
    Hour,
    /// `día(s)`.
    Day,
    /// `mes(es)`.
    Month,
    /// `año(s)`.
    Year,
}

impl RelativeUnit {
    /// Singular for `1`, plural otherwise; `mes` → `meses` is the only
    /// irregular form.
    fn label(self, count: i64) -> &'static str {
        match self {
            Self::Second => {
                if count == 1 {
                    "segundo"
                } else {
                    "segundos"
                }
            }
            Self::Minute => {
                if count == 1 {
                    "minuto"
                } else {
                    "minutos"
                }
            }
            Self::Hour => {
                if count == 1 {
                    "hora"
                } else {
                    "horas"
                }
            }
            Self::Day => {
                if count == 1 {
                    "día"
                } else {
                    "días"
                }
            }
            Self::Month => {
                if count == 1 {
                    "mes"
                } else {
                    "meses"
                }
            }
            Self::Year => {
                if count == 1 {
                    "año"
                } else {
                    "años"
                }
            }
        }
    }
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

impl Default for TimestampHelperAttributes {
    fn default() -> Self {
        Self {
            timestamp: 0,
            format: TimestampFormat::Human,
            timezone: Tz::UTC,
        }
    }
}

/// Parses the block attributes tolerantly.
///
/// Never panics and never fails: each attribute falls back to its own default
/// instead of resetting the whole block.
pub fn parse_timestamp_attributes(raw: &serde_json::Value) -> TimestampHelperAttributes {
    TimestampHelperAttributes {
        timestamp: parse_timestamp(raw.get(ATTR_TIMESTAMP)),
        format: raw
            .get(ATTR_FORMAT)
            .and_then(serde_json::Value::as_str)
            .and_then(TimestampFormat::from_slug)
            .unwrap_or(TimestampFormat::Human),
        timezone: raw
            .get(ATTR_TIMEZONE)
            .and_then(serde_json::Value::as_str)
            .and_then(|zone| zone.trim().parse::<Tz>().ok())
            .unwrap_or(Tz::UTC),
    }
}

/// Reads the `timestamp` attribute as seconds, total over any JSON value.
///
/// Numbers, numeric strings and integers are accepted; anything else (missing,
/// `null`, boolean, object, non-numeric string) reads as `0`.
fn parse_timestamp(raw: Option<&serde_json::Value>) -> i64 {
    let seconds = match raw {
        Some(serde_json::Value::Number(number)) => number.as_f64(),
        Some(serde_json::Value::String(text)) => text.trim().parse::<f64>().ok(),
        _ => None,
    };
    seconds.map_or(0, clamp_timestamp)
}

/// Truncates towards zero and saturates into `MIN_TIMESTAMP..=MAX_TIMESTAMP`.
///
/// The `as i64` cast is saturating in Rust, and the explicit clamp keeps every
/// non-finite or out-of-range input representable before the cast, so no
/// `chrono` range is ever `unwrap`ped.
fn clamp_timestamp(seconds: f64) -> i64 {
    if !seconds.is_finite() {
        return 0;
    }
    let truncated = seconds.trunc();
    // Both bounds are below 2^53, so the `f64` conversion is exact.
    truncated.clamp(MIN_TIMESTAMP as f64, MAX_TIMESTAMP as f64) as i64
}

/// Builds the Spanish relative phrase for `ts_unix` as seen from `now_unix`.
///
/// Pure so the tests and `blocks/timestamp-helper/timestamp.js` can share the
/// same vectors; `now` is injected instead of read from the clock.
pub fn humanize(now_unix: i64, ts_unix: i64) -> String {
    // `i128` keeps `now - ts` total even for the saturated extremes.
    let delta = (i128::from(now_unix) - i128::from(ts_unix)).abs();
    let prefix = if ts_unix > now_unix {
        "dentro de"
    } else {
        "hace"
    };
    match relative_magnitude(delta) {
        None => "ahora mismo".to_string(),
        Some((count, unit)) => {
            let count = i64::try_from(count).unwrap_or(i64::MAX);
            format!("{prefix} {count} {}", unit.label(count))
        }
    }
}

/// Exclusive ladder of the relative phrase: `None` means `ahora mismo`.
///
/// Thresholds are checked in order and the division truncates, so
/// Δ = 90 000 s → `1 día` and Δ = 2 592 000 s → `1 mes`.
fn relative_magnitude(delta: i128) -> Option<(i128, RelativeUnit)> {
    let delta_i64 = i64::try_from(delta).unwrap_or(i64::MAX);
    if delta_i64 < NOW_THRESHOLD {
        None
    } else if delta_i64 < MINUTE {
        Some((i128::from(delta_i64.max(1)), RelativeUnit::Second))
    } else if delta_i64 < HOUR {
        Some((i128::from(delta_i64 / MINUTE), RelativeUnit::Minute))
    } else if delta_i64 < DAY {
        Some((i128::from(delta_i64 / HOUR), RelativeUnit::Hour))
    } else if delta_i64 < MONTH {
        Some((i128::from(delta_i64 / DAY), RelativeUnit::Day))
    } else if delta_i64 < YEAR {
        Some((i128::from(delta_i64 / MONTH), RelativeUnit::Month))
    } else {
        Some((i128::from(delta_i64 / YEAR), RelativeUnit::Year))
    }
}

/// Converts Unix seconds to the block's IANA zone.
///
/// Falls back to the Unix epoch in `zone` instead of panicking when `chrono`
/// rejects the instant, which keeps the render total for saturated input.
fn zoned_datetime(ts_unix: i64, zone: Tz) -> DateTime<Tz> {
    DateTime::<Utc>::from_timestamp(ts_unix, 0).map_or_else(
        || zone.from_utc_datetime(&DateTime::<Utc>::UNIX_EPOCH.naive_utc()),
        |utc| utc.with_timezone(&zone),
    )
}

/// Renders the block with an explicit `now`, for deterministic tests.
pub fn render_timestamp_html_with_now(attrs: &TimestampHelperAttributes, now_unix: i64) -> String {
    let timestamp = attrs.timestamp.clamp(MIN_TIMESTAMP, MAX_TIMESTAMP);
    let zone = attrs.timezone;
    // Clamp into the safe window *before* shifting to the zone: a saturated
    // timestamp plus a positive/negative offset would leave `chrono`'s range
    // and panic. The Unix value below still uses `timestamp`, so the displayed
    // seconds remain the requested (clamped) instant.
    let safe_timestamp = timestamp.clamp(MIN_TIMESTAMP + ZONE_MARGIN, MAX_TIMESTAMP - ZONE_MARGIN);
    let zoned = zoned_datetime(safe_timestamp, zone);
    let iso = zoned.to_rfc3339_opts(SecondsFormat::Secs, true);
    // `to_rfc2822` is not used: chrono 0.4.45 writes a non-padded day
    // (`Mon, 1 Jan 2024`), while the block contract asks for the RFC 2822
    // two-digit form (`Mon, 01 Jan 2024`). `%d` pads and never panics on
    // out-of-range years, unlike `to_rfc2822`.
    let rfc2822 = zoned
        .fixed_offset()
        .format("%a, %d %b %Y %H:%M:%S %z")
        .to_string();
    let unix = timestamp.to_string();
    let human = humanize(now_unix, timestamp);

    let mut rows = String::new();
    for (format, label) in TimestampFormat::ROWS {
        // Every `<time>` carries the ISO instant (never the raw seconds); only
        // the Unix row's text is the integer. Each row is a `<div>` wrapper:
        // a `<li>` as a direct child of `<dl>` is invalid HTML.
        let value = match format {
            TimestampFormat::Unix => unix.as_str(),
            TimestampFormat::Iso => iso.as_str(),
            TimestampFormat::Rfc2822 => rfc2822.as_str(),
            TimestampFormat::Human => human.as_str(),
        };
        let primary = if format == attrs.format {
            " class=\"atareao-timestamp-helper-primary\" data-primary=\"true\""
        } else {
            ""
        };
        rows.push_str(&format!(
            "<div data-format=\"{slug}\"{primary}><dt>{label}</dt>\
             <dd><time datetime=\"{iso}\">{value}</time></dd></div>",
            slug = format.slug(),
        ));
    }

    format!(
        "<div class=\"atareao-timestamp-helper\" data-timestamp=\"{unix}\" \
         data-format=\"{format}\" data-timezone=\"{zone}\">\
         <dl class=\"atareao-timestamp-helper-formats\">{rows}</dl></div>",
        format = attrs.format.slug(),
        zone = zone.name(),
    )
}

/// Renders the block with the current server clock.
pub fn render_timestamp_html(attrs: &TimestampHelperAttributes) -> String {
    render_timestamp_html_with_now(attrs, now_unix())
}

/// Current server clock as Unix seconds, saturating instead of panicking.
fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        })
}

/// Converts the block's `attrs` (`PhpArray`) to JSON with the `block.json`
/// keys (`timestamp`, `format`, `timezone`).
///
/// Accepts `Value::String`, `Value::Int` and `Value::Float` (the bridge's
/// representation of PHP decimals); `timestamp` becomes a JSON number when it
/// parses as one. Anything else is omitted so the Rust defaults apply.
pub fn php_attrs_to_json(attrs: &PhpArray) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    for name in [ATTR_TIMESTAMP, ATTR_FORMAT, ATTR_TIMEZONE] {
        let raw = match attrs.get(&Key::from_bytes(name.as_bytes().to_vec())) {
            Some(Value::String(bytes)) => String::from_utf8_lossy(bytes).into_owned(),
            Some(Value::Int(int)) => int.to_string(),
            // PHP has no separate integer type in the bridge: `-86400.9`
            // arrives as `Float` and must survive to the renderer.
            Some(Value::Float(float)) => float.to_string(),
            _ => continue,
        };
        let value = if name == ATTR_TIMESTAMP {
            raw.trim()
                .parse::<i64>()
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
/// `add_filter("render_block_atareao/timestamp-helper", …)`.
pub fn register_timestamp_render_callback<C: crate::context::AtareaoContext + 'static>(cx: &mut C) {
    wprs_sdk::hooks::add_filter_dynamic(
        cx,
        "render_block_atareao/timestamp-helper",
        10,
        3,
        |_cx, args| {
            let attrs = parse_timestamp_attributes(&block_attrs_json(args));
            Value::String(render_timestamp_html(&attrs).into_bytes())
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCtx;
    use serde_json::json;
    use wprs_sdk::hooks::has_filter;

    /// Reference clock used by the render tests: 2026-12-06T00:00:00Z.
    const NOW: i64 = 1_796_515_200;

    /// `data-format` slugs of the `<div data-format="…">` rows, in document
    /// order (the outer block wrapper uses `<div class=…>`, so it is skipped).
    fn row_formats(html: &str) -> Vec<&str> {
        html.split("<div data-format=\"")
            .skip(1)
            .filter_map(|chunk| chunk.split('"').next())
            .collect()
    }

    /// `data-format` slugs of the rows that carry `data-primary="true"`.
    fn primary_formats(html: &str) -> Vec<&str> {
        html.split("<div data-format=\"")
            .skip(1)
            .filter_map(|chunk| {
                let slug = chunk.split('"').next()?;
                let tag = chunk.split('>').next()?;
                tag.contains("data-primary=\"true\"").then_some(slug)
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
        assert!(
            !html.contains("<script>"),
            "el HTML no debe reflejar la entrada cruda"
        );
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

    /// The shortest non-zero difference still belongs to the `ahora mismo`
    /// bucket: the ladder is exclusive, so Δ = 1 s never reaches the seconds
    /// row and the block can never print `hace 0 segundos`.
    ///
    /// Requirement 4 (corrected) states the `< 45 s` band has no exceptions, so
    /// the pre-correction expectation `humanize(now, now - 1) == "hace 1
    /// segundo"` no longer holds; the JS twin asserts the same.
    #[test]
    fn humanize_uses_a_minimum_of_one_second() {
        assert_eq!(humanize(1_800_000_000, 1_800_000_000), "ahora mismo");
        assert_eq!(humanize(1_800_000_000, 1_800_000_000 - 1), "ahora mismo");
        // From 45 s on the seconds row starts, and it never prints 0.
        assert_eq!(
            humanize(1_800_000_000, 1_800_000_000 - 45),
            "hace 45 segundos"
        );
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

    /// Saturated timestamps shifted to extreme IANA zones must not panic: the
    /// zone clamp keeps `with_timezone` inside `chrono`'s range while the Unix
    /// row and `data-timestamp` still show the requested bound.
    #[test]
    fn render_timestamp_html_with_saturated_timestamps_never_panics() {
        for zone in [
            Tz::Europe__Madrid,
            Tz::America__New_York,
            Tz::Pacific__Kiritimati,
        ] {
            for timestamp in [MIN_TIMESTAMP, MAX_TIMESTAMP] {
                let attrs = TimestampHelperAttributes {
                    timestamp,
                    format: TimestampFormat::Human,
                    timezone: zone,
                };
                let html = render_timestamp_html_with_now(&attrs, NOW);

                assert_eq!(
                    row_formats(&html),
                    ["unix", "iso", "rfc2822", "human"],
                    "zona = {zone}, timestamp = {timestamp}"
                );
                assert!(
                    html.contains(&format!("data-timestamp=\"{timestamp}\"")),
                    "data-timestamp debe seguir siendo {timestamp} (zona = {zone})"
                );
                assert!(
                    html.contains(&format!(">{timestamp}<")),
                    "la fila unix debe seguir mostrando {timestamp} (zona = {zone})"
                );
            }
        }
    }

    /// The PHP bridge delivers decimals as `Value::Float`; dropping them used
    /// to render the epoch instead of the requested (fractional) instant.
    #[test]
    fn php_attrs_to_json_keeps_float_timestamps() {
        let cases = [
            (Value::Float(-86_400.9), "-86400".to_string()),
            (Value::Float(1e30), MAX_TIMESTAMP.to_string()),
            (Value::Int(-86_400), "-86400".to_string()),
        ];

        for (raw, expected) in cases {
            let mut attrs = PhpArray::new();
            attrs.insert(Key::from_bytes(b"timestamp".to_vec()), raw);
            let html = render_timestamp_html_with_now(
                &parse_timestamp_attributes(&php_attrs_to_json(&attrs)),
                NOW,
            );

            assert!(
                html.contains(&format!("data-timestamp=\"{expected}\"")),
                "timestamp PHP = {:?}: se esperaba {expected}",
                attrs.get_bytes(b"timestamp")
            );
            assert!(
                html.contains(&format!(">{expected}<")),
                "la fila unix debe mostrar {expected} (timestamp PHP = {:?})",
                attrs.get_bytes(b"timestamp")
            );
        }
    }

    /// The callback must be hooked on the block's dynamic render filter.
    #[test]
    fn register_timestamp_render_callback_registers_filter() {
        let mut cx = TestCtx::new();
        register_timestamp_render_callback(&mut cx);

        assert!(has_filter(&mut cx, "render_block_atareao/timestamp-helper"));
    }
}
