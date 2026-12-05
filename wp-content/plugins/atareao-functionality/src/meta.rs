//! Post metadata keys, SEO description resolution and the automatic episode /
//! chapter / season numbering ported from the legacy plugin.
//!
//! The contract lives in `specs/plugin-meta`: the keys match the legacy
//! `Metaboxes`/`SEO` classes, `seo_description` reproduces the description
//! source order used by `atareao_get_seo_description`, and the numbering
//! helpers reproduce the `MAX()` queries of `class-metaboxes.php`.
//!
//! `PluginHost` does not expose a post excerpt, so [`seo_description`] has no
//! fallback beyond the four meta sources (documented deviation in the spec).

use crate::AtareaoContext;
use wprs_sdk::HostPostQuery;

pub const AUDIO_META: &str = "mp3-url";
pub const NUMBER_META: &str = "number";
pub const SEASON_META: &str = "season";
pub const DURATION_META: &str = "duration";
pub const GUID_META: &str = "anchor-guid";
pub const NUMERO_CAPITULO_META: &str = "numero-capitulo";
pub const TUTORIAL_ID_META: &str = "tutorial-id";
pub const DOWNLOAD_URL_META: &str = "_download_url";
pub const REPOSITORY_URL_META: &str = "_repository_url";
pub const VERSION_META: &str = "_version";
pub const POST_VIEWS_META: &str = "post_views_count";

/// Fuentes de la descripción SEO, en el orden del legacy (`SEO::getDescription`).
pub const SEO_DESCRIPTION_METAS: &[&str] = &[
    "_genesis_description",
    "_yoast_wpseo_metadesc",
    "rank_math_description",
    "_aioseo_description",
];

pub const VIEW_TYPES: &[&str] = &[
    "post",
    "podcast",
    "capitulo",
    "tutorial",
    "aplicacion",
    "software",
];

/// Maximum number of chapters scanned when computing the next chapter number
/// of a tutorial. A tutorial with more than 500 chapters may not reserve the
/// next number; the legacy `MAX()` query has the same practical bound once the
/// chapter falls outside the queried statuses.
pub const CHAPTER_SCAN_LIMIT: usize = 500;

/// Maximum number of episodes scanned when computing the next episode number.
/// Like [`CHAPTER_SCAN_LIMIT`], this bounds the work. The query orders by
/// `meta_value_num DESC` so that the highest numbers stay inside the window even
/// when there are more episodes than the limit; without that order the host
/// would return the lowest ids first and could hand out a number already in use.
/// The order does not replace the `max()` pass: `meta_value_num` sorts a stored
/// `#123` as `0`, so the maximum is taken after reducing every value to its
/// digits instead of trusting the first row.
///
/// Residual limitation: a `number` stored with a non-numeric prefix (`#123`,
/// `Ep. 45`) that falls outside the 500-row window is not recovered, because
/// `meta_value_num` casts it to `0` and pushes it to the bottom. The legacy
/// `REPLACE('#', '')` `MAX()` counted those values regardless of position.
pub const NUMBERING_SCAN_LIMIT: usize = 500;

/// Post statuses the legacy `MAX()` queries counted (drafts included).
const NUMBERING_STATUSES: &str = "publish,private,draft,pending,future";

/// First non-empty meta of [`SEO_DESCRIPTION_METAS`].
pub fn seo_description<C: AtareaoContext>(cx: &mut C, post_id: i64) -> Option<String> {
    for key in SEO_DESCRIPTION_METAS {
        if let Some(value) = cx.host_get_post_meta(post_id, key) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

/// `max(number)` of the podcasts (without `exclude_id`) + 1.
pub fn next_podcast_number<C: AtareaoContext>(cx: &mut C, exclude_id: i64) -> i64 {
    let episodes = cx.host_query_posts(&HostPostQuery {
        post_type: crate::cpts::PODCAST.to_owned(),
        meta_key: Some(NUMBER_META.to_owned()),
        post_status: Some(NUMBERING_STATUSES.to_owned()),
        // Descending numeric order keeps the highest numbers inside the window;
        // the `max()` below still runs because `meta_value_num` reads `#123` as 0.
        orderby: Some("meta_value_num".to_owned()),
        order: Some("DESC".to_owned()),
        limit: NUMBERING_SCAN_LIMIT,
        ..HostPostQuery::default()
    });
    // One pass over all candidates: drop the edited post (the legacy excludes it
    // inside `MAX(...)`) and reduce every value to its digits rather than relying
    // on the host's ordering.
    episodes
        .iter()
        .filter(|episode| episode.id != exclude_id)
        .filter_map(|episode| cx.host_get_post_meta(episode.id, NUMBER_META))
        .map(|raw| digits_to_i64(&raw))
        .max()
        .map_or(1, |max| max + 1)
}

/// `max(numero-capitulo)` of the tutorial's chapters (without `exclude_id`) + 1;
/// `1` when `tutorial_id` is empty or there are no chapters.
pub fn next_numero_capitulo<C: AtareaoContext>(
    cx: &mut C,
    tutorial_id: &str,
    exclude_id: i64,
) -> i64 {
    let tutorial_id = tutorial_id.trim();
    if tutorial_id.is_empty() {
        return 1;
    }
    let chapters = cx.host_query_posts(&HostPostQuery {
        post_type: crate::cpts::CAPITULO.to_owned(),
        meta_key: Some(TUTORIAL_ID_META.to_owned()),
        meta_value: Some(tutorial_id.to_owned()),
        post_status: Some(NUMBERING_STATUSES.to_owned()),
        limit: CHAPTER_SCAN_LIMIT,
        ..HostPostQuery::default()
    });
    let mut max = 0;
    for chapter in chapters {
        if chapter.id == exclude_id {
            continue;
        }
        let raw = cx
            .host_get_post_meta(chapter.id, NUMERO_CAPITULO_META)
            .unwrap_or_default();
        max = max.max(digits_to_i64(&raw));
    }
    max + 1
}

/// Reduce a stored value to its ASCII digits, as the legacy `CAST` did.
fn digits_to_i64(value: &str) -> i64 {
    value
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or(0)
}

/// Season for a Unix instant: `(year - 2018) + (month >= 9 ? 1 : 0)`, minimum 1.
pub fn season_for_timestamp(timestamp: i64) -> i64 {
    let (year, month, _day) = utc_civil_date(timestamp);
    ((year - 2018) + i64::from(month >= 9)).max(1)
}

/// `season_for_timestamp(now)`, using `std::time::SystemTime`.
pub fn current_season() -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0);
    season_for_timestamp(now)
}

/// UTC `(year, month, day)` for a Unix instant, using Howard Hinnant's
/// `civil_from_days` algorithm (no external date dependency).
fn utc_civil_date(timestamp: i64) -> (i64, i64, i64) {
    let days = timestamp.div_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{MockPost, TestCtx};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn add_meta(cx: &mut TestCtx, post_id: i64, key: &str, value: &str) {
        cx.set_meta(post_id, key, value);
    }

    #[test]
    fn seo_description_returns_the_first_non_empty_meta_in_legacy_order() {
        let mut cx = TestCtx::new();
        add_meta(&mut cx, 10, "_aioseo_description", "AIOSEO");
        add_meta(&mut cx, 10, "rank_math_description", "RankMath");
        add_meta(&mut cx, 10, "_yoast_wpseo_metadesc", "Yoast");

        assert_eq!(seo_description(&mut cx, 10).as_deref(), Some("Yoast"));

        add_meta(&mut cx, 10, "_genesis_description", "Genesis");
        assert_eq!(seo_description(&mut cx, 10).as_deref(), Some("Genesis"));

        // Whitespace-only values are skipped.
        add_meta(&mut cx, 10, "_genesis_description", "   ");
        assert_eq!(seo_description(&mut cx, 10).as_deref(), Some("Yoast"));
    }

    #[test]
    fn seo_description_is_none_when_all_sources_are_absent() {
        let mut cx = TestCtx::new();
        assert_eq!(seo_description(&mut cx, 10), None);
    }

    #[test]
    fn next_podcast_number_counts_drafts_and_ignores_the_edited_post() {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            1,
            "podcast",
            "ep-1",
            "http://example.com/ep-1",
        ));
        cx.add_post(MockPost::new(
            2,
            "podcast",
            "ep-2",
            "http://example.com/ep-2",
        ));
        cx.add_post(
            MockPost::new(41, "podcast", "ep-41", "http://example.com/ep-41").with_status("draft"),
        );
        add_meta(&mut cx, 1, NUMBER_META, "1");
        add_meta(&mut cx, 2, NUMBER_META, "2");
        add_meta(&mut cx, 41, NUMBER_META, "41");

        // The new episode is not part of the queried set yet.
        assert_eq!(next_podcast_number(&mut cx, 999), 42);
    }

    #[test]
    fn next_podcast_number_editing_the_highest_numbered_episode_returns_the_next_of_the_others() {
        let mut cx = TestCtx::new();
        for (id, number) in [(1, "1"), (2, "2"), (41, "41")] {
            cx.add_post(MockPost::new(
                id,
                "podcast",
                &format!("ep-{id}"),
                &format!("http://example.com/ep-{id}"),
            ));
            add_meta(&mut cx, id, NUMBER_META, number);
        }

        // Editing episode 41 must yield the next number of the others (3), not 1:
        // the legacy excludes the edited post in `MAX(...)`, it does not stop
        // scanning after the first row.
        assert_eq!(next_podcast_number(&mut cx, 41), 3);
    }

    #[test]
    fn next_podcast_number_is_max_plus_one_when_the_highest_number_has_the_highest_id() {
        let mut cx = TestCtx::new();
        for (id, number) in [(1, "7"), (2, "12"), (3, "41")] {
            cx.add_post(MockPost::new(
                id,
                "podcast",
                &format!("ep-{id}"),
                &format!("http://example.com/ep-{id}"),
            ));
            add_meta(&mut cx, id, NUMBER_META, number);
        }

        assert_eq!(next_podcast_number(&mut cx, 999), 42);
    }

    #[test]
    fn next_podcast_number_keeps_the_highest_numbers_inside_the_scan_window() {
        let mut cx = TestCtx::new();
        // More episodes than the scan window. The highest `number` belongs to
        // the highest, most recently created id, which only stays inside the
        // window because the query orders by `meta_value_num DESC`.
        let total = (NUMBERING_SCAN_LIMIT + 1) as i64;
        for id in 1..=total {
            cx.add_post(MockPost::new(
                id,
                "podcast",
                &format!("ep-{id}"),
                &format!("http://example.com/ep-{id}"),
            ));
            add_meta(&mut cx, id, NUMBER_META, &id.to_string());
        }

        // With ascending ids the window would stop at `total - 1` and hand out a
        // number that is already in use.
        assert_eq!(next_podcast_number(&mut cx, 999), total + 1);
    }

    #[test]
    fn next_podcast_number_with_prefixed_values_picks_the_numeric_max() {
        let mut cx = TestCtx::new();
        // Insertion order is the inverse of the numeric order, so the result
        // must not depend on the host's `orderby`.
        for (id, number) in [(1, "#12"), (2, "#7")] {
            cx.add_post(MockPost::new(
                id,
                "podcast",
                &format!("ep-{id}"),
                &format!("http://example.com/ep-{id}"),
            ));
            add_meta(&mut cx, id, NUMBER_META, number);
        }

        assert_eq!(next_podcast_number(&mut cx, 999), 13);
    }

    #[test]
    fn next_podcast_number_starts_at_one_without_episodes() {
        let mut cx = TestCtx::new();
        assert_eq!(next_podcast_number(&mut cx, 1), 1);

        // The only episode is the one being edited, so it is discarded.
        cx.add_post(MockPost::new(
            5,
            "podcast",
            "ep-5",
            "http://example.com/ep-5",
        ));
        add_meta(&mut cx, 5, NUMBER_META, "9");
        assert_eq!(next_podcast_number(&mut cx, 5), 1);
    }

    #[test]
    fn next_numero_capitulo_is_scoped_to_the_tutorial() {
        let mut cx = TestCtx::new();
        for (id, number) in [(100, "1"), (101, "2"), (102, "3")] {
            cx.add_post(MockPost::new(
                id,
                "capitulo",
                &format!("cap-{id}"),
                &format!("http://example.com/cap-{id}"),
            ));
            add_meta(&mut cx, id, TUTORIAL_ID_META, "42");
            add_meta(&mut cx, id, NUMERO_CAPITULO_META, number);
        }
        // A different tutorial with a higher number must not leak in.
        for (id, number) in [(200, "1"), (201, "9")] {
            cx.add_post(MockPost::new(
                id,
                "capitulo",
                &format!("cap-{id}"),
                &format!("http://example.com/cap-{id}"),
            ));
            add_meta(&mut cx, id, TUTORIAL_ID_META, "43");
            add_meta(&mut cx, id, NUMERO_CAPITULO_META, number);
        }

        assert_eq!(next_numero_capitulo(&mut cx, "42", 999), 4);
        // The edited chapter is discarded from the scan.
        assert_eq!(next_numero_capitulo(&mut cx, "42", 102), 3);
    }

    #[test]
    fn next_numero_capitulo_starts_at_one_without_tutorial_or_chapters() {
        let mut cx = TestCtx::new();
        assert_eq!(next_numero_capitulo(&mut cx, "", 1), 1);
        assert_eq!(next_numero_capitulo(&mut cx, "   ", 1), 1);
        assert_eq!(next_numero_capitulo(&mut cx, "99", 1), 1);
    }

    #[test]
    fn season_for_timestamp_flips_at_september() {
        // 2020-08-31T23:59:59Z and 2020-09-01T00:00:00Z.
        assert_eq!(season_for_timestamp(1_598_918_399), 2);
        assert_eq!(season_for_timestamp(1_598_918_400), 3);
    }

    #[test]
    fn season_for_timestamp_has_a_minimum_of_one() {
        // Before the 2018 base year.
        assert_eq!(season_for_timestamp(1_514_678_400), 1); // 2017-12-31
        // Same year, before September.
        assert_eq!(season_for_timestamp(1_535_759_999), 1); // 2018-08-31
        assert_eq!(season_for_timestamp(1_535_760_000), 1); // 2018-09-01
    }

    #[test]
    fn season_for_timestamp_matches_the_spec_example() {
        // 2026-12-05T00:00:00Z -> (2026 - 2018) + 1 = 9.
        assert_eq!(season_for_timestamp(1_796_428_800), 9);
    }

    #[test]
    fn current_season_matches_the_utc_clock() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        assert_eq!(current_season(), season_for_timestamp(now));
        assert!(current_season() >= 1);
    }
}
