//! Rewrite tags, permastructs, rewrite rules and request filters for the
//! atareao.es URL map.
//!
//! The core turns each [`PostTypeDef`](wprs_sdk::model::post_defs::PostTypeDef)
//! into its single permastruct and archive; this module adds what is specific
//! to atareao.es:
//!
//! - `capitulo` lives under its tutorial: `/tutorial/<tutorial_slug>/<slug>/`.
//! - `/tutorial/<slug>/<n>/` redirects to the chapter whose `numero-capitulo`
//!   is `n`.
//! - `/podcast/<n>/` redirects to the episode whose `number` is `n`.
//! - `/podcast/temporada/<n>/` filters the podcast archive by the `season`
//!   post meta.
//!
//! The `capitulo` permastruct itself is derived by the core from
//! `PostTypeDef::rewrite_slug` (`tutorial/%tutorial_slug%`); this module only
//! contributes the `%tutorial_slug%` tag and the `post_type_link` filter that
//! resolves it.
//!
//! A chapter or episode whose slug is numeric is **not servable** with this
//! URL map: its canonical URL (`/tutorial/<slug>/<n>/` or `/podcast/<n>/`) is
//! the same shape as its numeric redirect rule, so redirecting to it would
//! loop. [`redirect_chapter`] and [`redirect_episode`] leave such requests
//! untouched instead of emitting a self-referencing 301.
//!
//! See `openspec/changes/atareao-migration/specs/plugin-rewrites/spec.md`.

use crate::AtareaoContext;
use crate::cpts::{CAPITULO, PODCAST, TUTORIAL};
use wprs_sdk::HostPostQuery;
use wprs_sdk::HostPostSummary;
use wprs_sdk::hooks::{FilterHook, add_filter_with_args};
use wprs_sdk::php::{Key, PhpArray, Value};

/// Meta key holding the tutorial ID a chapter belongs to.
const TUTORIAL_ID_META: &str = "tutorial-id";
/// Meta key holding a chapter's position inside its tutorial.
const CHAPTER_NUMBER_META: &str = "numero-capitulo";
/// Meta key holding a podcast episode number.
const EPISODE_NUMBER_META: &str = "number";
/// Meta key holding a podcast episode season.
const SEASON_META: &str = "season";
/// Placeholder resolved by the `post_type_link` filter.
const TUTORIAL_SLUG_TAG: &str = "%tutorial_slug%";

/// Register the rewrite tags, permastruct, rules, query vars and filters.
///
/// Called from [`Plugin::load`](wprs_sdk::Plugin::load) on every request.
/// `C` must be `'static` because the filter callbacks are stored in the hook
/// registry for the lifetime of the request.
pub fn register<C: AtareaoContext + 'static>(cx: &mut C) {
    cx.register_rewrite_tag(TUTORIAL_SLUG_TAG, "([^/]+)", "tutorial_slug=");
    // `tutorial_slug` is produced by the chapter rule and consumed by
    // `redirect_chapter`; `parse_request` drops values for unregistered vars.
    cx.register_query_var("tutorial_slug");
    cx.register_query_var("chapter");
    cx.register_query_var("episode_number");
    cx.register_query_var("season");
    // `capitulo` is a post type `query_var`; `register_post_type()` makes it
    // public in the core, so the plugin must not register it by hand.

    // The `capitulo` permastruct is derived by the core from
    // `PostTypeDef::rewrite_slug`; registering it here would duplicate it.

    // Numeric chapter and episode URLs, plus the season archive. Registered
    // `top` so the podcast season rule wins over `/podcast/<n>/`.
    cx.register_rewrite_rule(
        r"^tutorial/([^/]+)/([0-9]+)/?$",
        "index.php?chapter=$matches[2]&tutorial_slug=$matches[1]",
        "top",
    );
    cx.register_rewrite_rule(
        r"^podcast/temporada/([0-9]+)/?$",
        "index.php?post_type=podcast&season=$matches[1]",
        "top",
    );
    cx.register_rewrite_rule(
        r"^podcast/([0-9]+)/?$",
        "index.php?episode_number=$matches[1]",
        "top",
    );

    add_filter_with_args(
        cx,
        FilterHook::<PhpArray>::new("request"),
        10,
        1,
        |cx, vars, _args| on_request(cx, vars),
    );
    add_filter_with_args(
        cx,
        FilterHook::<String>::new("post_type_link"),
        10,
        3,
        |cx, link, args| post_type_link(cx, link, args),
    );
}

/// Resolve `%tutorial_slug%` in a chapter permalink.
///
/// `None` or an empty slug leaves the link untouched: a chapter without a
/// resolvable parent must not produce an invented URL.
pub fn chapter_permalink(link: &str, tutorial_slug: Option<&str>) -> String {
    match tutorial_slug {
        None | Some("") => link.to_owned(),
        Some(slug) => link.replace(TUTORIAL_SLUG_TAG, slug),
    }
}

/// `request` filter: numeric redirects and the season archive filter.
///
/// Always returns the request vars; only the `season` case mutates them.
pub fn on_request<C: AtareaoContext>(cx: &mut C, mut vars: PhpArray) -> PhpArray {
    if let Some(chapter) = var_text(&vars, "chapter") {
        if let Ok(number) = chapter.trim().parse::<i64>() {
            redirect_chapter(cx, number, var_text(&vars, "tutorial_slug").as_deref());
        }
        return vars;
    }

    if let Some(episode) = var_text(&vars, "episode_number") {
        if let Ok(number) = episode.trim().parse::<i64>() {
            redirect_episode(cx, number);
        }
        return vars;
    }

    if let Some(season) = var_text(&vars, "season") {
        // The archive query filters by meta; `season` is a post meta, not a
        // taxonomy.
        vars.insert(
            key("meta_key"),
            Value::String(SEASON_META.as_bytes().to_vec()),
        );
        vars.insert(key("meta_value"), Value::String(season.into_bytes()));
    }

    vars
}

/// `post_type_link` filter: resolve `%tutorial_slug%` for chapters.
fn post_type_link<C: AtareaoContext>(cx: &mut C, link: String, args: &[Value]) -> String {
    if !link.contains(TUTORIAL_SLUG_TAG) {
        return link;
    }
    let Some(properties) = args.first().and_then(object_properties) else {
        return link;
    };
    if property_text(properties, "post_type").as_deref() != Some(CAPITULO) {
        return link;
    }
    let Some(chapter_id) = property_text(properties, "ID")
        .or_else(|| property_text(properties, "id"))
        .and_then(|id| id.trim().parse::<i64>().ok())
    else {
        return link;
    };
    let Some(slug) = tutorial_slug_for(cx, properties, chapter_id) else {
        return link;
    };

    chapter_permalink(&link, Some(&slug))
}

/// Resolve the chapter's tutorial slug from meta `tutorial-id`, then
/// `post_parent`.
///
/// Candidates that are not a `tutorial` (for example a page id stored in the
/// meta) are skipped, so the tag is only resolved against a real tutorial.
fn tutorial_slug_for<C: AtareaoContext>(
    cx: &mut C,
    properties: &PhpArray,
    chapter_id: i64,
) -> Option<String> {
    let meta_id = cx
        .host_get_post_meta(chapter_id, TUTORIAL_ID_META)
        .and_then(|value| value.trim().parse::<i64>().ok());
    let parent_id = property_text(properties, "post_parent")
        .and_then(|value| value.trim().parse::<i64>().ok())
        .filter(|id| *id > 0);
    for id in [meta_id, parent_id].into_iter().flatten() {
        if let Some(summary) = cx.host_post_summary(id)
            && summary.post_type == TUTORIAL
            && !summary.slug.is_empty()
        {
            return Some(summary.slug);
        }
    }
    None
}

/// Upper bound for the meta-only fallback.
///
/// Chapters saved before the `post_parent` relation existed carry only
/// `tutorial-id`, so the fallback cannot narrow by tutorial in SQL. Every
/// tutorial numbers its chapters from 1, so `numero-capitulo` alone is
/// ambiguous across tutorials and the candidate set is filtered in Rust. 200
/// covers the longest tutorial with room to spare while keeping that scan
/// cheap.
///
/// Limitation: if a legacy chapter without `post_parent` falls beyond the first
/// 200 rows that share the same `numero-capitulo`, the redirect is not emitted
/// (the request ends as a 404 instead of a 301). This is accepted because the
/// legacy import populates both `post_parent` and `tutorial-id`, and the real
/// disambiguation is by meta; the bound only guards a pathological scan.
const CHAPTER_FALLBACK_LIMIT: usize = 200;

/// Redirect `/tutorial/<slug>/<n>/` to the matching chapter of that tutorial.
///
/// A chapter whose slug is numeric is skipped: its canonical URL has the same
/// shape as this rule and would loop (see the module docs).
///
/// Chapters without `post_parent` are resolved from a bounded meta-only scan
/// (see [`CHAPTER_FALLBACK_LIMIT`]); a match beyond that window is not
/// redirected, which surfaces as a 404 rather than a 301.
fn redirect_chapter<C: AtareaoContext>(cx: &mut C, number: i64, tutorial_slug: Option<&str>) {
    let Some(slug) = tutorial_slug.filter(|slug| !slug.is_empty()) else {
        return;
    };
    let tutorials = cx.host_query_posts(&HostPostQuery {
        post_type: TUTORIAL.to_owned(),
        slug: Some(slug.to_owned()),
        limit: 0,
        ..HostPostQuery::default()
    });
    let Some(tutorial) = tutorials.first() else {
        return;
    };

    // Precise lookup: `post_parent` narrows the chapter number to this
    // tutorial in SQL, so the first row is already the right chapter.
    let precise = cx.host_query_posts(&HostPostQuery {
        post_type: CAPITULO.to_owned(),
        meta_key: Some(CHAPTER_NUMBER_META.to_owned()),
        meta_value: Some(number.to_string()),
        post_parent: Some(tutorial.id),
        limit: 0,
        ..HostPostQuery::default()
    });
    if let Some(chapter) = precise.first() {
        redirect_unless_numeric_slug(cx, chapter);
        return;
    }

    // Fallback for chapters without `post_parent`: the meta-only query is
    // ambiguous across tutorials, so filter by the chapter's `tutorial-id`.
    let chapters = cx.host_query_posts(&HostPostQuery {
        post_type: CAPITULO.to_owned(),
        meta_key: Some(CHAPTER_NUMBER_META.to_owned()),
        meta_value: Some(number.to_string()),
        limit: CHAPTER_FALLBACK_LIMIT,
        ..HostPostQuery::default()
    });
    let chapter = chapters
        .into_iter()
        .find(|chapter| chapter_tutorial_id(cx, chapter.id) == Some(tutorial.id));

    if let Some(chapter) = chapter.as_ref() {
        redirect_unless_numeric_slug(cx, chapter);
    }
}

/// Emit a redirect unless the target's numeric slug would re-match its rule.
fn redirect_unless_numeric_slug<C: AtareaoContext>(cx: &mut C, post: &HostPostSummary) {
    if post.slug.parse::<i64>().is_ok() {
        return;
    }
    redirect_to(cx, Some(post));
}

/// Redirect `/podcast/<n>/` to the matching episode.
///
/// Like chapters, an episode with a numeric slug is skipped: `/podcast/<n>/`
/// would re-match this rule and loop (see the module docs).
fn redirect_episode<C: AtareaoContext>(cx: &mut C, number: i64) {
    let episodes = cx.host_query_posts(&HostPostQuery {
        post_type: PODCAST.to_owned(),
        meta_key: Some(EPISODE_NUMBER_META.to_owned()),
        meta_value: Some(number.to_string()),
        limit: 0,
        ..HostPostQuery::default()
    });

    if let Some(episode) = episodes.first() {
        redirect_unless_numeric_slug(cx, episode);
    }
}

/// Tutorial ID stored in a chapter's `tutorial-id` meta.
fn chapter_tutorial_id<C: AtareaoContext>(cx: &mut C, chapter_id: i64) -> Option<i64> {
    cx.host_get_post_meta(chapter_id, TUTORIAL_ID_META)
        .and_then(|value| value.trim().parse::<i64>().ok())
}

/// Emit a 301 to a post's permalink when it has one.
fn redirect_to<C: AtareaoContext>(cx: &mut C, post: Option<&HostPostSummary>) {
    if let Some(url) = post
        .map(|post| post.url.as_str())
        .filter(|url| !url.is_empty())
    {
        cx.host_redirect(url, 301);
    }
}

/// Build a PHP array key for a string name.
fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes().to_vec())
}

/// Read a request var as text, accepting the scalar types PHP may carry.
fn var_text(vars: &PhpArray, name: &str) -> Option<String> {
    value_text(vars.get(&key(name))?)
}

/// Read a `PhpArray` property from a `WP_Post` value.
fn object_properties(value: &Value) -> Option<&PhpArray> {
    match value {
        Value::Object { properties, .. } => Some(properties),
        _ => None,
    }
}

/// Read a `WP_Post` property as text (`ID`, `post_type`, `post_parent`).
fn property_text(properties: &PhpArray, name: &str) -> Option<String> {
    value_text(properties.get(&key(name))?)
}

/// Coerce a scalar PHP value to its string form.
fn value_text(value: &Value) -> Option<String> {
    match value {
        Value::String(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        Value::Int(number) => Some(number.to_string()),
        Value::Float(number) => Some(number.to_string()),
        Value::Bool(true) => Some("1".to_owned()),
        Value::Bool(false) | Value::Null | Value::Array(_) | Value::Object { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{MockPost, TestCtx};
    use wprs_sdk::ExtensionContext;
    use wprs_sdk::hooks::apply_filters;
    use wprs_sdk::query::wp::{Request, Wp};

    fn vars(pairs: &[(&str, &str)]) -> PhpArray {
        let mut array = PhpArray::new();
        for (name, value) in pairs {
            array.insert(key(name), Value::String(value.as_bytes().to_vec()));
        }
        array
    }

    fn var(array: &PhpArray, name: &str) -> Option<String> {
        value_text(array.get(&key(name))?)
    }

    fn wp_post(id: i64, post_type: &str, parent: i64) -> Value {
        wp_post_with_id_key(id, "ID", post_type, parent)
    }

    fn wp_post_with_id_key(id: i64, id_key: &str, post_type: &str, parent: i64) -> Value {
        let mut properties = PhpArray::new();
        properties.insert(
            Key::from_bytes(id_key.as_bytes().to_vec()),
            Value::String(id.to_string().into_bytes()),
        );
        properties.insert(
            Key::from_bytes(b"post_type".to_vec()),
            Value::String(post_type.as_bytes().to_vec()),
        );
        properties.insert(
            Key::from_bytes(b"post_parent".to_vec()),
            Value::String(parent.to_string().into_bytes()),
        );
        Value::Object {
            class: "WP_Post".into(),
            properties,
        }
    }

    fn apply_post_type_link_with(
        cx: &mut TestCtx,
        link: &str,
        post: Value,
        leavename: bool,
    ) -> String {
        apply_filters(
            cx,
            FilterHook::<String>::new("post_type_link"),
            link.to_owned(),
            &[post, Value::Bool(leavename), Value::Bool(false)],
        )
    }

    fn apply_post_type_link(cx: &mut TestCtx, link: &str, post: Value) -> String {
        apply_post_type_link_with(cx, link, post, false)
    }

    /// Tutorial 42 (`linux-basico`) plus its chapter 100 (`numero-capitulo=3`).
    fn tutorial_with_chapter() -> TestCtx {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            42,
            "tutorial",
            "linux-basico",
            "http://example.com/tutorial/linux-basico/",
        ));
        cx.add_post(MockPost::new(
            100,
            "capitulo",
            "capitulo-3",
            "http://example.com/tutorial/linux-basico/capitulo-3/",
        ));
        cx.set_meta(100, CHAPTER_NUMBER_META, "3");
        cx.set_meta(100, TUTORIAL_ID_META, "42");
        cx
    }

    #[test]
    fn chapter_permalink_replaces_every_occurrence() {
        assert_eq!(
            chapter_permalink(
                "/tutorial/%tutorial_slug%/capitulo-3/",
                Some("linux-basico")
            ),
            "/tutorial/linux-basico/capitulo-3/"
        );
        assert_eq!(
            chapter_permalink("/%tutorial_slug%/%tutorial_slug%/", Some("x")),
            "/x/x/"
        );
    }

    #[test]
    fn chapter_permalink_without_slug_leaves_the_link_intact() {
        assert_eq!(
            chapter_permalink("/tutorial/%tutorial_slug%/capitulo-3/", None),
            "/tutorial/%tutorial_slug%/capitulo-3/"
        );
        assert_eq!(
            chapter_permalink("/tutorial/%tutorial_slug%/capitulo-3/", Some("")),
            "/tutorial/%tutorial_slug%/capitulo-3/"
        );
    }

    #[test]
    fn register_declares_the_rewrite_surface() {
        let mut cx = TestCtx::new();
        register(&mut cx);
        let ext = cx.extensions_ref();

        assert_eq!(
            ext.rewrite_extras.tags,
            vec![(
                "%tutorial_slug%".to_owned(),
                "([^/]+)".to_owned(),
                "tutorial_slug=".to_owned()
            )]
        );

        // The core derives the `capitulo` permastruct from `rewrite_slug`;
        // registering it again from the plugin would duplicate the rules.
        assert!(
            ext.rewrite_extras.permastructs.is_empty(),
            "the plugin must not re-register the core-derived permastruct"
        );

        // `set_rule` appends new regexes, so `extra_rules_top` keeps the
        // registration order: chapter, season archive, episode number.
        let rules: Vec<(&str, &str)> = ext
            .rewrite_extras
            .extra_rules_top
            .iter()
            .map(|(regex, query)| (regex.as_str(), query.as_str()))
            .collect();
        assert_eq!(
            rules,
            [
                (
                    r"^tutorial/([^/]+)/([0-9]+)/?$",
                    "index.php?chapter=$matches[2]&tutorial_slug=$matches[1]"
                ),
                (
                    r"^podcast/temporada/([0-9]+)/?$",
                    "index.php?post_type=podcast&season=$matches[1]"
                ),
                (
                    r"^podcast/([0-9]+)/?$",
                    "index.php?episode_number=$matches[1]"
                ),
            ]
        );

        // `tutorial_slug` must be a registered query var: the chapter rule
        // produces it and `parse_request` drops values for unknown vars.
        // Post type `query_var`s (`capitulo`, `tutorial`, ...) come from the
        // core, not the plugin.
        assert_eq!(
            ext.query_vars(),
            ["tutorial_slug", "chapter", "episode_number", "season"]
        );
    }

    #[test]
    fn parse_request_keeps_the_tutorial_slug_query_var() {
        let mut cx = TestCtx::new();
        register(&mut cx);

        let get = PhpArray::new();
        let post = PhpArray::new();
        let request = Request {
            get: &get,
            post: &post,
            path: "/tutorial/linux-basico/3/",
            script: "index.php",
        };
        let mut wp = Wp::default();
        assert!(matches!(wp.parse_request(&mut cx, &request), Ok(true)));

        // The chapter rule matched and both of its vars survived the filter.
        assert_eq!(var(&wp.query_vars, "chapter").as_deref(), Some("3"));
        assert_eq!(
            var(&wp.query_vars, "tutorial_slug").as_deref(),
            Some("linux-basico")
        );
    }

    #[test]
    fn on_request_redirects_an_existing_chapter() {
        let mut cx = tutorial_with_chapter();
        let input = vars(&[("chapter", "3"), ("tutorial_slug", "linux-basico")]);
        let output = on_request(&mut cx, input.clone());

        assert_eq!(output, input, "chapter requests never mutate the vars");
        assert_eq!(
            cx.redirect(),
            Some(("http://example.com/tutorial/linux-basico/capitulo-3/", 301))
        );
    }

    #[test]
    fn on_request_accepts_zero_padded_chapter_numbers() {
        let mut cx = tutorial_with_chapter();
        on_request(
            &mut cx,
            vars(&[("chapter", "03"), ("tutorial_slug", "linux-basico")]),
        );

        assert_eq!(
            cx.redirect(),
            Some(("http://example.com/tutorial/linux-basico/capitulo-3/", 301))
        );
    }

    #[test]
    fn on_request_ignores_a_missing_chapter() {
        let mut cx = tutorial_with_chapter();
        let input = vars(&[("chapter", "9"), ("tutorial_slug", "linux-basico")]);
        let output = on_request(&mut cx, input.clone());

        assert_eq!(output, input);
        assert_eq!(cx.redirect(), None);
    }

    #[test]
    fn on_request_ignores_a_chapter_of_another_tutorial() {
        let mut cx = tutorial_with_chapter();
        cx.add_post(MockPost::new(
            43,
            "tutorial",
            "otro-tutorial",
            "http://example.com/tutorial/otro-tutorial/",
        ));
        let input = vars(&[("chapter", "3"), ("tutorial_slug", "otro-tutorial")]);
        let output = on_request(&mut cx, input.clone());

        assert_eq!(output, input);
        assert_eq!(cx.redirect(), None);
    }

    /// Two tutorials that both publish a chapter number 3 without `post_parent`.
    ///
    /// Every tutorial numbers its chapters from 1, so `numero-capitulo` alone
    /// is ambiguous: the meta-only query must not pick the other tutorial's
    /// chapter.
    fn two_tutorials_with_chapter_three() -> TestCtx {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            42,
            "tutorial",
            "linux-basico",
            "http://example.com/tutorial/linux-basico/",
        ));
        cx.add_post(MockPost::new(
            43,
            "tutorial",
            "rust-basico",
            "http://example.com/tutorial/rust-basico/",
        ));
        cx.add_post(MockPost::new(
            100,
            "capitulo",
            "linux-basico-3",
            "http://example.com/tutorial/linux-basico/capitulo-3/",
        ));
        cx.add_post(MockPost::new(
            200,
            "capitulo",
            "rust-basico-3",
            "http://example.com/tutorial/rust-basico/capitulo-3/",
        ));
        cx.set_meta(100, CHAPTER_NUMBER_META, "3");
        cx.set_meta(100, TUTORIAL_ID_META, "42");
        cx.set_meta(200, CHAPTER_NUMBER_META, "3");
        cx.set_meta(200, TUTORIAL_ID_META, "43");
        cx
    }

    #[test]
    fn on_request_redirects_to_the_chapter_of_the_requested_tutorial() {
        let mut cx = two_tutorials_with_chapter_three();
        on_request(
            &mut cx,
            vars(&[("chapter", "3"), ("tutorial_slug", "linux-basico")]),
        );

        assert_eq!(
            cx.redirect(),
            Some(("http://example.com/tutorial/linux-basico/capitulo-3/", 301))
        );
    }

    #[test]
    fn on_request_redirects_to_the_other_tutorial_chapter_symmetrically() {
        let mut cx = two_tutorials_with_chapter_three();
        on_request(
            &mut cx,
            vars(&[("chapter", "3"), ("tutorial_slug", "rust-basico")]),
        );

        assert_eq!(
            cx.redirect(),
            Some(("http://example.com/tutorial/rust-basico/capitulo-3/", 301))
        );
    }

    /// Chapters of both tutorials carrying `post_parent`; the requested
    /// tutorial's chapter has the higher ID.
    fn two_tutorials_with_parented_chapter_three() -> TestCtx {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            42,
            "tutorial",
            "linux-basico",
            "http://example.com/tutorial/linux-basico/",
        ));
        cx.add_post(MockPost::new(
            43,
            "tutorial",
            "rust-basico",
            "http://example.com/tutorial/rust-basico/",
        ));
        cx.add_post(MockPost::new(
            100,
            "capitulo",
            "rust-basico-3",
            "http://example.com/tutorial/rust-basico/capitulo-3/",
        ));
        cx.add_post(MockPost::new(
            200,
            "capitulo",
            "linux-basico-3",
            "http://example.com/tutorial/linux-basico/capitulo-3/",
        ));
        cx.set_meta(100, CHAPTER_NUMBER_META, "3");
        cx.set_meta(100, TUTORIAL_ID_META, "43");
        cx.set_meta(200, CHAPTER_NUMBER_META, "3");
        cx.set_meta(200, TUTORIAL_ID_META, "42");
        cx.links_parent(100, 43);
        cx.links_parent(200, 42);
        cx
    }

    #[test]
    fn on_request_resolves_a_chapter_through_post_parent() {
        let mut cx = two_tutorials_with_parented_chapter_three();
        on_request(
            &mut cx,
            vars(&[("chapter", "3"), ("tutorial_slug", "linux-basico")]),
        );

        assert_eq!(
            cx.redirect(),
            Some(("http://example.com/tutorial/linux-basico/capitulo-3/", 301))
        );
    }

    #[test]
    fn on_request_resolves_the_other_chapter_through_post_parent_symmetrically() {
        let mut cx = two_tutorials_with_parented_chapter_three();
        on_request(
            &mut cx,
            vars(&[("chapter", "3"), ("tutorial_slug", "rust-basico")]),
        );

        assert_eq!(
            cx.redirect(),
            Some(("http://example.com/tutorial/rust-basico/capitulo-3/", 301))
        );
    }

    #[test]
    fn on_request_redirects_an_existing_episode() {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            200,
            "podcast",
            "episodio-42",
            "http://example.com/podcast/episodio-42/",
        ));
        cx.set_meta(200, EPISODE_NUMBER_META, "42");

        let input = vars(&[("episode_number", "42")]);
        let output = on_request(&mut cx, input.clone());

        assert_eq!(output, input);
        assert_eq!(
            cx.redirect(),
            Some(("http://example.com/podcast/episodio-42/", 301))
        );
    }

    #[test]
    fn on_request_ignores_a_missing_episode() {
        let mut cx = TestCtx::new();
        let input = vars(&[("episode_number", "7")]);
        let output = on_request(&mut cx, input.clone());

        assert_eq!(output, input);
        assert_eq!(cx.redirect(), None);
    }

    #[test]
    fn on_request_filters_the_season_archive() {
        let mut cx = TestCtx::new();
        let input = vars(&[("post_type", "podcast"), ("season", "2")]);
        let output = on_request(&mut cx, input);

        assert_eq!(var(&output, "post_type").as_deref(), Some("podcast"));
        assert_eq!(var(&output, "meta_key").as_deref(), Some("season"));
        assert_eq!(var(&output, "meta_value").as_deref(), Some("2"));
        assert_eq!(cx.redirect(), None);
    }

    #[test]
    fn on_request_keeps_a_season_filter_for_an_empty_season() {
        let mut cx = TestCtx::new();
        let input = vars(&[("post_type", "podcast"), ("season", "9")]);
        let output = on_request(&mut cx, input);

        // An empty season is still an archive request: never a redirect/404.
        assert_eq!(var(&output, "meta_key").as_deref(), Some("season"));
        assert_eq!(var(&output, "meta_value").as_deref(), Some("9"));
        assert_eq!(cx.redirect(), None);
    }

    #[test]
    fn on_request_without_relevant_vars_is_a_no_op() {
        let mut cx = TestCtx::new();
        let input = vars(&[("p", "12"), ("post_type", "post")]);
        let output = on_request(&mut cx, input.clone());

        assert_eq!(output, input);
        assert_eq!(cx.query_count(), 0, "no vars means no WP_Query calls");
        assert_eq!(cx.redirect(), None);
    }

    #[test]
    fn post_type_link_resolves_the_tutorial_slug() {
        let mut cx = tutorial_with_chapter();
        register(&mut cx);

        let link = apply_post_type_link(
            &mut cx,
            "http://example.com/tutorial/%tutorial_slug%/capitulo-3/",
            wp_post(100, "capitulo", 0),
        );

        assert_eq!(link, "http://example.com/tutorial/linux-basico/capitulo-3/");
    }

    #[test]
    fn post_type_link_falls_back_to_post_parent() {
        let mut cx = tutorial_with_chapter();
        register(&mut cx);
        // No `tutorial-id` meta: resolve the tutorial from `post_parent`.
        cx.remove_meta(100, TUTORIAL_ID_META);

        let link = apply_post_type_link(
            &mut cx,
            "http://example.com/tutorial/%tutorial_slug%/capitulo-3/",
            wp_post(100, "capitulo", 42),
        );

        assert_eq!(link, "http://example.com/tutorial/linux-basico/capitulo-3/");
    }

    #[test]
    fn post_type_link_keeps_the_tag_when_the_parent_is_unresolvable() {
        let mut cx = TestCtx::new();
        register(&mut cx);

        let link = apply_post_type_link(
            &mut cx,
            "http://example.com/tutorial/%tutorial_slug%/capitulo-3/",
            wp_post(100, "capitulo", 0),
        );

        assert_eq!(
            link,
            "http://example.com/tutorial/%tutorial_slug%/capitulo-3/"
        );
    }

    #[test]
    fn post_type_link_leaves_other_post_types_untouched() {
        let mut cx = TestCtx::new();
        register(&mut cx);
        let link = "http://example.com/tutorial/%tutorial_slug%/capitulo-3/";

        assert_eq!(
            apply_post_type_link(&mut cx, link, wp_post(1, "post", 0)),
            link
        );
        assert_eq!(cx.query_count(), 0, "other post types need no lookup");
    }

    // A2: a chapter only linked by `post_parent` (no `tutorial-id` meta) must
    // still resolve through the precise branch.
    #[test]
    fn on_request_resolves_a_parented_chapter_without_the_tutorial_id_meta() {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            42,
            "tutorial",
            "linux-basico",
            "http://example.com/tutorial/linux-basico/",
        ));
        cx.add_post(MockPost::new(
            100,
            "capitulo",
            "capitulo-3",
            "http://example.com/tutorial/linux-basico/capitulo-3/",
        ));
        cx.set_meta(100, CHAPTER_NUMBER_META, "3");
        cx.links_parent(100, 42);
        // Deliberately no `tutorial-id` meta: `post_parent` is the only link.

        on_request(
            &mut cx,
            vars(&[("chapter", "3"), ("tutorial_slug", "linux-basico")]),
        );

        assert_eq!(
            cx.redirect(),
            Some(("http://example.com/tutorial/linux-basico/capitulo-3/", 301))
        );
    }

    // A3: a numeric chapter slug would make the target re-match the numeric
    // rule, so the filter must not redirect (and must not loop).
    #[test]
    fn on_request_does_not_loop_on_a_numeric_chapter_slug() {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            42,
            "tutorial",
            "linux-basico",
            "http://example.com/tutorial/linux-basico/",
        ));
        cx.add_post(MockPost::new(
            100,
            "capitulo",
            "3",
            "http://example.com/tutorial/linux-basico/3/",
        ));
        cx.set_meta(100, CHAPTER_NUMBER_META, "3");
        cx.set_meta(100, TUTORIAL_ID_META, "42");

        on_request(
            &mut cx,
            vars(&[("chapter", "3"), ("tutorial_slug", "linux-basico")]),
        );

        assert_eq!(cx.redirect(), None, "a numeric slug must not redirect");
    }

    // M4: a `tutorial-id` that points to a non-tutorial is ignored; the
    // `post_parent` fallback still resolves the tutorial.
    #[test]
    fn post_type_link_falls_back_to_post_parent_when_the_meta_target_is_not_a_tutorial() {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            42,
            "tutorial",
            "linux-basico",
            "http://example.com/tutorial/linux-basico/",
        ));
        cx.add_post(MockPost::new(
            500,
            "page",
            "acerca",
            "http://example.com/acerca/",
        ));
        cx.set_meta(100, TUTORIAL_ID_META, "500");
        register(&mut cx);

        let link = apply_post_type_link(
            &mut cx,
            "http://example.com/tutorial/%tutorial_slug%/capitulo-3/",
            wp_post(100, "capitulo", 42),
        );

        assert_eq!(link, "http://example.com/tutorial/linux-basico/capitulo-3/");
    }

    #[test]
    fn post_type_link_keeps_the_tag_when_the_meta_target_is_not_a_tutorial() {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            500,
            "page",
            "acerca",
            "http://example.com/acerca/",
        ));
        cx.set_meta(100, TUTORIAL_ID_META, "500");
        register(&mut cx);

        let link = "http://example.com/tutorial/%tutorial_slug%/capitulo-3/";
        assert_eq!(
            apply_post_type_link(&mut cx, link, wp_post(100, "capitulo", 0)),
            link
        );
    }

    // M5: when several posts share `number`, the host query orders by
    // `menu_order, ID` and `limit: 0` takes the first row. The mock has no
    // `menu_order` column, so this pins the `ID` tie-break only.
    #[test]
    fn on_request_redirects_a_repeated_episode_number_to_the_first_by_id() {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            200,
            "podcast",
            "episodio-a",
            "http://example.com/podcast/episodio-a/",
        ));
        cx.add_post(MockPost::new(
            300,
            "podcast",
            "episodio-b",
            "http://example.com/podcast/episodio-b/",
        ));
        cx.set_meta(200, EPISODE_NUMBER_META, "42");
        cx.set_meta(300, EPISODE_NUMBER_META, "42");

        on_request(&mut cx, vars(&[("episode_number", "42")]));

        assert_eq!(
            cx.redirect(),
            Some(("http://example.com/podcast/episodio-a/", 301))
        );
    }

    // B7: the season rule requires digits, checked with the real matcher
    // through `Wp::parse_request` rather than against the regex string.
    #[test]
    fn parse_request_matches_the_numeric_season_rule() {
        let mut cx = TestCtx::new();
        register(&mut cx);

        let get = PhpArray::new();
        let post = PhpArray::new();
        let request = Request {
            get: &get,
            post: &post,
            path: "/podcast/temporada/2/",
            script: "index.php",
        };
        let mut wp = Wp::default();
        assert!(matches!(wp.parse_request(&mut cx, &request), Ok(true)));

        assert_eq!(var(&wp.query_vars, "season").as_deref(), Some("2"));
        assert_eq!(var(&wp.query_vars, "meta_value").as_deref(), Some("2"));
    }

    #[test]
    fn parse_request_rejects_a_non_numeric_season() {
        let mut cx = TestCtx::new();
        register(&mut cx);

        let get = PhpArray::new();
        let post = PhpArray::new();
        let request = Request {
            get: &get,
            post: &post,
            path: "/podcast/temporada/abc/",
            script: "index.php",
        };
        let mut wp = Wp::default();
        assert!(matches!(wp.parse_request(&mut cx, &request), Ok(true)));

        assert!(
            var(&wp.query_vars, "season").is_none(),
            "the season rule must only match digits"
        );
    }

    // B7: the mock only returns published posts.
    #[test]
    fn on_request_ignores_a_draft_chapter() {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            42,
            "tutorial",
            "linux-basico",
            "http://example.com/tutorial/linux-basico/",
        ));
        cx.add_post(
            MockPost::new(
                100,
                "capitulo",
                "capitulo-3",
                "http://example.com/tutorial/linux-basico/borrador/",
            )
            .with_status("draft"),
        );
        cx.add_post(MockPost::new(
            200,
            "capitulo",
            "capitulo-3",
            "http://example.com/tutorial/linux-basico/capitulo-3/",
        ));
        cx.set_meta(100, CHAPTER_NUMBER_META, "3");
        cx.set_meta(100, TUTORIAL_ID_META, "42");
        cx.set_meta(200, CHAPTER_NUMBER_META, "3");
        cx.set_meta(200, TUTORIAL_ID_META, "42");

        on_request(
            &mut cx,
            vars(&[("chapter", "3"), ("tutorial_slug", "linux-basico")]),
        );

        assert_eq!(
            cx.redirect(),
            Some(("http://example.com/tutorial/linux-basico/capitulo-3/", 301)),
            "the draft chapter must be skipped"
        );
    }

    // B7: `leavename` links keep `%postname%`; only the tag is resolved.
    #[test]
    fn post_type_link_keeps_unresolved_placeholders_when_leavename_is_set() {
        let mut cx = tutorial_with_chapter();
        register(&mut cx);

        let link = apply_post_type_link_with(
            &mut cx,
            "http://example.com/tutorial/%tutorial_slug%/%postname%/",
            wp_post(100, "capitulo", 0),
            true,
        );

        assert_eq!(link, "http://example.com/tutorial/linux-basico/%postname%/");
    }

    // B7: the raw `WP_Post` row uses `ID`, but a lowercase `id` also works.
    #[test]
    fn post_type_link_accepts_a_lowercase_id_property() {
        let mut cx = tutorial_with_chapter();
        register(&mut cx);

        let link = apply_post_type_link(
            &mut cx,
            "http://example.com/tutorial/%tutorial_slug%/capitulo-3/",
            wp_post_with_id_key(100, "id", "capitulo", 0),
        );

        assert_eq!(link, "http://example.com/tutorial/linux-basico/capitulo-3/");
    }

    // A numeric episode slug would make `/podcast/<n>/` re-match the numeric
    // rule, so the filter must not redirect (and must not loop).
    #[test]
    fn on_request_does_not_loop_on_a_numeric_episode_slug() {
        let mut cx = TestCtx::new();
        cx.add_post(MockPost::new(
            200,
            "podcast",
            "42",
            "http://example.com/podcast/42/",
        ));
        cx.set_meta(200, EPISODE_NUMBER_META, "42");

        on_request(&mut cx, vars(&[("episode_number", "42")]));

        assert_eq!(cx.redirect(), None, "a numeric slug must not redirect");
    }
}
