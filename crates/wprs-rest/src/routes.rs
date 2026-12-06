//! Route table registered by create_initial_rest_routes and the other default
//! rest_api_init callbacks in the pinned WordPress 7.1.4 source, in registration
//! order, with each route's handler methods. Generated from
//! `rest_get_server()->get_routes()` on the reference installation.
/// Routes WP_REST_Attachments_Controller registers only while
/// wp_is_client_side_media_processing_enabled().
pub const CLIENT_MEDIA_ROUTES: &[&str] = &[
    r#"/wp/v2/media/(?P<id>[\d]+)/sideload"#,
    r#"/wp/v2/media/(?P<id>[\d]+)/finalize"#,
];

pub const ROUTES: &[(&str, &[&str])] = &[
    (r#"/"#, &["GET"]),
    (r#"/batch/v1"#, &["POST"]),
    (r#"/oembed/1.0"#, &["GET"]),
    (r#"/oembed/1.0/embed"#, &["GET"]),
    (r#"/oembed/1.0/proxy"#, &["GET"]),
    (r#"/wp/v2"#, &["GET"]),
    (r#"/wp/v2/posts"#, &["GET", "POST"]),
    (
        r#"/wp/v2/posts/(?P<id>[\d]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp/v2/posts/(?P<parent>[\d]+)/revisions"#, &["GET"]),
    (
        r#"/wp/v2/posts/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)"#,
        &["GET", "DELETE"],
    ),
    (r#"/wp/v2/posts/(?P<id>[\d]+)/autosaves"#, &["GET", "POST"]),
    (
        r#"/wp/v2/posts/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)"#,
        &["GET"],
    ),
    (r#"/wp/v2/pages"#, &["GET", "POST"]),
    (
        r#"/wp/v2/pages/(?P<id>[\d]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp/v2/pages/(?P<parent>[\d]+)/revisions"#, &["GET"]),
    (
        r#"/wp/v2/pages/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)"#,
        &["GET", "DELETE"],
    ),
    (r#"/wp/v2/pages/(?P<id>[\d]+)/autosaves"#, &["GET", "POST"]),
    (
        r#"/wp/v2/pages/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)"#,
        &["GET"],
    ),
    (r#"/wp/v2/media"#, &["GET", "POST"]),
    (
        r#"/wp/v2/media/(?P<id>[\d]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp/v2/media/(?P<id>[\d]+)/post-process"#, &["POST"]),
    (r#"/wp/v2/media/(?P<id>[\d]+)/edit"#, &["POST"]),
    (r#"/wp/v2/media/(?P<id>[\d]+)/sideload"#, &["POST"]),
    (r#"/wp/v2/media/(?P<id>[\d]+)/finalize"#, &["POST"]),
    (r#"/wp/v2/menu-items"#, &["GET", "POST"]),
    (
        r#"/wp/v2/menu-items/(?P<id>[\d]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (
        r#"/wp/v2/menu-items/(?P<id>[\d]+)/autosaves"#,
        &["GET", "POST"],
    ),
    (
        r#"/wp/v2/menu-items/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)"#,
        &["GET"],
    ),
    (r#"/wp/v2/blocks"#, &["GET", "POST"]),
    (
        r#"/wp/v2/blocks/(?P<id>[\d]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp/v2/blocks/(?P<parent>[\d]+)/revisions"#, &["GET"]),
    (
        r#"/wp/v2/blocks/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)"#,
        &["GET", "DELETE"],
    ),
    (r#"/wp/v2/blocks/(?P<id>[\d]+)/autosaves"#, &["GET", "POST"]),
    (
        r#"/wp/v2/blocks/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)"#,
        &["GET"],
    ),
    (
        r#"/wp/v2/templates/(?P<parent>([^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)[\/\w%-]+)/revisions"#,
        &["GET"],
    ),
    (
        r#"/wp/v2/templates/(?P<parent>([^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)[\/\w%-]+)/revisions/(?P<id>[\d]+)"#,
        &["GET", "DELETE"],
    ),
    (
        r#"/wp/v2/templates/(?P<id>([^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)[\/\w%-]+)/autosaves"#,
        &["GET", "POST"],
    ),
    (
        r#"/wp/v2/templates/(?P<parent>([^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)[\/\w%-]+)/autosaves/(?P<id>[\d]+)"#,
        &["GET"],
    ),
    (r#"/wp/v2/templates"#, &["GET", "POST"]),
    (r#"/wp/v2/templates/lookup"#, &["GET"]),
    (
        r#"/wp/v2/templates/(?P<id>([^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)[\/\w%-]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (
        r#"/wp/v2/template-parts/(?P<parent>([^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)[\/\w%-]+)/revisions"#,
        &["GET"],
    ),
    (
        r#"/wp/v2/template-parts/(?P<parent>([^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)[\/\w%-]+)/revisions/(?P<id>[\d]+)"#,
        &["GET", "DELETE"],
    ),
    (
        r#"/wp/v2/template-parts/(?P<id>([^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)[\/\w%-]+)/autosaves"#,
        &["GET", "POST"],
    ),
    (
        r#"/wp/v2/template-parts/(?P<parent>([^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)[\/\w%-]+)/autosaves/(?P<id>[\d]+)"#,
        &["GET"],
    ),
    (r#"/wp/v2/template-parts"#, &["GET", "POST"]),
    (r#"/wp/v2/template-parts/lookup"#, &["GET"]),
    (
        r#"/wp/v2/template-parts/(?P<id>([^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)[\/\w%-]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (
        r#"/wp/v2/global-styles/(?P<parent>[\d]+)/revisions"#,
        &["GET"],
    ),
    (
        r#"/wp/v2/global-styles/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)"#,
        &["GET"],
    ),
    (
        r#"/wp/v2/global-styles/themes/(?P<stylesheet>[\/\s%\w\.\(\)\[\]\@_\-]+)/variations"#,
        &["GET"],
    ),
    (
        r#"/wp/v2/global-styles/themes/(?P<stylesheet>[^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)"#,
        &["GET"],
    ),
    (
        r#"/wp/v2/global-styles/(?P<id>[\/\d+]+)"#,
        &["GET", "POST", "PUT", "PATCH"],
    ),
    (r#"/wp/v2/navigation"#, &["GET", "POST"]),
    (
        r#"/wp/v2/navigation/(?P<id>[\d]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp/v2/navigation/(?P<parent>[\d]+)/revisions"#, &["GET"]),
    (
        r#"/wp/v2/navigation/(?P<parent>[\d]+)/revisions/(?P<id>[\d]+)"#,
        &["GET", "DELETE"],
    ),
    (
        r#"/wp/v2/navigation/(?P<id>[\d]+)/autosaves"#,
        &["GET", "POST"],
    ),
    (
        r#"/wp/v2/navigation/(?P<parent>[\d]+)/autosaves/(?P<id>[\d]+)"#,
        &["GET"],
    ),
    (r#"/wp/v2/font-families"#, &["GET", "POST"]),
    (
        r#"/wp/v2/font-families/(?P<id>[\d]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (
        r#"/wp/v2/font-families/(?P<font_family_id>[\d]+)/font-faces"#,
        &["GET", "POST"],
    ),
    (
        r#"/wp/v2/font-families/(?P<font_family_id>[\d]+)/font-faces/(?P<id>[\d]+)"#,
        &["GET", "DELETE"],
    ),
    (r#"/wp/v2/types"#, &["GET"]),
    (r#"/wp/v2/types/(?P<type>[\w-]+)"#, &["GET"]),
    (r#"/wp/v2/statuses"#, &["GET"]),
    (r#"/wp/v2/statuses/(?P<status>[\w-]+)"#, &["GET"]),
    (r#"/wp/v2/taxonomies"#, &["GET"]),
    (r#"/wp/v2/taxonomies/(?P<taxonomy>[\w-]+)"#, &["GET"]),
    (r#"/wp/v2/categories"#, &["GET", "POST"]),
    (
        r#"/wp/v2/categories/(?P<id>[\d]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp/v2/tags"#, &["GET", "POST"]),
    (
        r#"/wp/v2/tags/(?P<id>[\d]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp/v2/menus"#, &["GET", "POST"]),
    (
        r#"/wp/v2/menus/(?P<id>[\d]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp/v2/wp_pattern_category"#, &["GET", "POST"]),
    (
        r#"/wp/v2/wp_pattern_category/(?P<id>[\d]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp/v2/users"#, &["GET", "POST"]),
    (
        r#"/wp/v2/users/(?P<id>[\d]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (
        r#"/wp/v2/users/me"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (
        r#"/wp/v2/users/(?P<user_id>(?:[\d]+|me))/application-passwords"#,
        &["GET", "POST", "DELETE"],
    ),
    (
        r#"/wp/v2/users/(?P<user_id>(?:[\d]+|me))/application-passwords/introspect"#,
        &["GET"],
    ),
    (
        r#"/wp/v2/users/(?P<user_id>(?:[\d]+|me))/application-passwords/(?P<uuid>[\w\-]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp/v2/comments"#, &["GET", "POST"]),
    (
        r#"/wp/v2/comments/(?P<id>[\d]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp/v2/search"#, &["GET"]),
    (
        r#"/wp/v2/block-renderer/(?P<name>[a-z0-9-]+/[a-z0-9-]+)"#,
        &["GET", "POST"],
    ),
    (r#"/wp/v2/block-types"#, &["GET"]),
    (
        r#"/wp/v2/block-types/(?P<namespace>[a-zA-Z0-9_-]+)"#,
        &["GET"],
    ),
    (
        r#"/wp/v2/block-types/(?P<namespace>[a-zA-Z0-9_-]+)/(?P<name>[a-zA-Z0-9_-]+)"#,
        &["GET"],
    ),
    (r#"/wp/v2/settings"#, &["GET", "POST", "PUT", "PATCH"]),
    (r#"/wp/v2/themes"#, &["GET"]),
    (
        r#"/wp/v2/themes/(?P<stylesheet>[^\/:<>\*\?"\|]+(?:\/[^\/:<>\*\?"\|]+)?)"#,
        &["GET"],
    ),
    (r#"/wp/v2/plugins"#, &["GET", "POST"]),
    (
        r#"/wp/v2/plugins/(?P<plugin>[^.\/]+(?:\/[^.\/]+)?)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp/v2/sidebars"#, &["GET"]),
    (
        r#"/wp/v2/sidebars/(?P<id>[\w-]+)"#,
        &["GET", "POST", "PUT", "PATCH"],
    ),
    (r#"/wp/v2/widget-types"#, &["GET"]),
    (r#"/wp/v2/widget-types/(?P<id>[a-zA-Z0-9_-]+)"#, &["GET"]),
    (
        r#"/wp/v2/widget-types/(?P<id>[a-zA-Z0-9_-]+)/encode"#,
        &["POST"],
    ),
    (
        r#"/wp/v2/widget-types/(?P<id>[a-zA-Z0-9_-]+)/render"#,
        &["POST"],
    ),
    (r#"/wp/v2/widgets"#, &["GET", "POST"]),
    (
        r#"/wp/v2/widgets/(?P<id>[\w\-]+)"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp/v2/block-directory/search"#, &["GET"]),
    (r#"/wp/v2/pattern-directory/patterns"#, &["GET"]),
    (r#"/wp/v2/block-patterns/patterns"#, &["GET"]),
    (r#"/wp/v2/block-patterns/categories"#, &["GET"]),
    (r#"/wp-site-health/v1"#, &["GET"]),
    (r#"/wp-site-health/v1/tests/background-updates"#, &["GET"]),
    (r#"/wp-site-health/v1/tests/loopback-requests"#, &["GET"]),
    (r#"/wp-site-health/v1/tests/https-status"#, &["GET"]),
    (r#"/wp-site-health/v1/tests/dotorg-communication"#, &["GET"]),
    (r#"/wp-site-health/v1/tests/authorization-header"#, &["GET"]),
    (r#"/wp-site-health/v1/directory-sizes"#, &["GET"]),
    (r#"/wp-site-health/v1/tests/page-cache"#, &["GET"]),
    (r#"/wp-block-editor/v1"#, &["GET"]),
    (r#"/wp-block-editor/v1/url-details"#, &["GET"]),
    (r#"/wp/v2/menu-locations"#, &["GET"]),
    (r#"/wp/v2/menu-locations/(?P<location>[\w-]+)"#, &["GET"]),
    (r#"/wp-block-editor/v1/export"#, &["GET"]),
    (r#"/wp-block-editor/v1/navigation-fallback"#, &["GET"]),
    (r#"/wp/v2/font-collections"#, &["GET"]),
    (r#"/wp/v2/font-collections/(?P<slug>[\/\w-]+)"#, &["GET"]),
    (r#"/wp-abilities/v1"#, &["GET"]),
    (r#"/wp-abilities/v1/categories"#, &["GET"]),
    (
        r#"/wp-abilities/v1/categories/(?P<slug>[a-z0-9]+(?:-[a-z0-9]+)*)"#,
        &["GET"],
    ),
    (
        r#"/wp-abilities/v1/abilities/(?P<name>[a-zA-Z0-9\-\/]+?)/run"#,
        &["GET", "POST", "PUT", "PATCH", "DELETE"],
    ),
    (r#"/wp-abilities/v1/abilities"#, &["GET"]),
    (
        r#"/wp-abilities/v1/abilities/(?P<name>[a-zA-Z0-9\-\/]+)"#,
        &["GET"],
    ),
    (crate::icons::ICONS, &["GET"]),
    (crate::icons::SCOPED, &["GET"]),
    (crate::icons::ICON, &["GET"]),
    (crate::icons::COLLECTIONS, &["GET"]),
    (crate::icons::COLLECTION, &["GET"]),
    (r#"/wp/v2/view-config"#, &["GET"]),
];

/// Where an entry of the composed runtime route table comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RouteOrigin {
    /// A pinned WordPress 7.1.4 route from [`ROUTES`].
    Builtin,
    /// A `/wp/v2/<rest_base>` route of a post type registered at runtime.
    PostType(&'static str),
    /// A `/wp/v2/<rest_base>` route of a taxonomy registered at runtime.
    Taxonomy(&'static str),
}

/// One route of the runtime table: the builtins in [`ROUTES`] order followed by
/// the overlay's REST types and taxonomies (design D1/D2). The descriptor is
/// the route identity; the position in the composed table is not.
#[derive(Debug)]
pub(crate) struct RouteEntry {
    pub pattern: &'static str,
    pub methods: &'static [&'static str],
    pub origin: RouteOrigin,
    /// Position in [`ROUTES`] for a builtin, `None` for a dynamic route.
    pub builtin_index: Option<usize>,
}

/// Methods WordPress registers on the collection and item routes of a type.
const COLLECTION_METHODS: &[&str] = &["GET", "POST"];
const ITEM_METHODS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE"];

/// The builtin entries, in `ROUTES` registration order.
pub(crate) fn builtin_entries() -> Vec<RouteEntry> {
    ROUTES
        .iter()
        .enumerate()
        .map(|(index, &(pattern, methods))| RouteEntry {
            pattern,
            methods,
            origin: RouteOrigin::Builtin,
            builtin_index: Some(index),
        })
        .collect()
}

/// Whether `rest_base` can form a `/wp/v2/<rest_base>` route: non-empty and
/// only ASCII letters, digits, `_` or `-` (no `/`, spaces or control chars).
pub(crate) fn is_valid_rest_base(rest_base: &str) -> bool {
    !rest_base.is_empty()
        && rest_base
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The dynamic entries for the overlay's `(name, rest_base)` pairs, appended
/// after the builtins.
///
/// Precedence is first match wins (design D1): an invalid `rest_base` and a
/// pattern already routed by a builtin or by an earlier dynamic type are
/// dropped with a warning, never a panic and never an aborted boot.
pub(crate) fn dynamic_entries(
    builtins: &[RouteEntry],
    rest_types: impl Iterator<Item = (&'static str, &'static str)>,
    taxonomies: impl Iterator<Item = (&'static str, &'static str)>,
) -> Vec<RouteEntry> {
    let mut taken: std::collections::HashSet<&'static str> =
        builtins.iter().map(|entry| entry.pattern).collect();
    let mut entries = Vec::new();
    push_dynamic(&mut entries, &mut taken, RouteOrigin::PostType, rest_types);
    push_dynamic(&mut entries, &mut taken, RouteOrigin::Taxonomy, taxonomies);
    entries
}

fn push_dynamic(
    entries: &mut Vec<RouteEntry>,
    taken: &mut std::collections::HashSet<&'static str>,
    origin: impl Fn(&'static str) -> RouteOrigin,
    pairs: impl Iterator<Item = (&'static str, &'static str)>,
) {
    for (name, rest_base) in pairs {
        if !is_valid_rest_base(rest_base) {
            tracing::warn!(
                type_name = name,
                rest_base,
                "skipping the REST routes of a content type whose rest_base cannot form a route"
            );
            continue;
        }
        let collection = format!("/wp/v2/{rest_base}");
        let item = format!("/wp/v2/{rest_base}/(?P<id>[\\d]+)");
        // A partial collision is still a collision: the collection and the item
        // are registered or dropped together (R1), never a lone item route.
        if taken.contains(collection.as_str()) || taken.contains(item.as_str()) {
            tracing::warn!(
                type_name = name,
                rest_base,
                "skipping the dynamic REST routes of a content type that collide with an earlier route"
            );
            continue;
        }
        // The patterns are interned once per process (the overlay itself is
        // installed once and its strings are already leaked).
        for (pattern, methods) in [
            (leak_route(collection), COLLECTION_METHODS),
            (leak_route(item), ITEM_METHODS),
        ] {
            taken.insert(pattern);
            entries.push(RouteEntry {
                pattern,
                methods,
                origin: origin(name),
                builtin_index: None,
            });
        }
    }
}

fn leak_route(pattern: String) -> &'static str {
    Box::leak(pattern.into_boxed_str())
}

/// Interns a process-lifetime string once: the dynamic REST parameter names
/// (`<rest_base>`, `<rest_base>_exclude`, ...) are built per validation and
/// must not leak a copy per request.
pub(crate) fn intern(value: &str) -> &'static str {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static INTERNED: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut interned = INTERNED
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(existing) = interned.get(value) {
        return existing;
    }
    let leaked = Box::leak(value.to_owned().into_boxed_str());
    interned.insert(leaked);
    leaked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_entries_preserve_registration_order() {
        let entries = builtin_entries();
        assert_eq!(entries.len(), ROUTES.len());
        for (index, entry) in entries.iter().enumerate() {
            assert_eq!(entry.pattern, ROUTES[index].0);
            assert_eq!(entry.methods, ROUTES[index].1);
            assert_eq!(entry.origin, RouteOrigin::Builtin);
            assert_eq!(entry.builtin_index, Some(index));
        }
    }

    #[test]
    fn dynamic_routes_follow_the_builtins() {
        let builtins = builtin_entries();
        let entries = dynamic_entries(
            &builtins,
            std::iter::once(("podcast", "podcast")),
            std::iter::once(("tema", "temas")),
        );
        assert_eq!(entries.len(), 4);
        assert!(
            entries[..2]
                .iter()
                .all(|entry| entry.origin == RouteOrigin::PostType("podcast"))
        );
        assert_eq!(entries[0].pattern, "/wp/v2/podcast");
        assert_eq!(entries[0].methods, &["GET", "POST"]);
        assert_eq!(entries[1].pattern, r#"/wp/v2/podcast/(?P<id>[\d]+)"#);
        assert_eq!(
            entries[1].methods,
            &["GET", "POST", "PUT", "PATCH", "DELETE"]
        );
        assert_eq!(entries[2].origin, RouteOrigin::Taxonomy("tema"));
        assert_eq!(entries[2].pattern, "/wp/v2/temas");
        assert_eq!(entries[3].pattern, r#"/wp/v2/temas/(?P<id>[\d]+)"#);
        assert!(entries.iter().all(|entry| entry.builtin_index.is_none()));
    }

    #[test]
    fn colliding_and_invalid_rest_bases_are_dropped() {
        let builtins = builtin_entries();
        let entries = dynamic_entries(
            &builtins,
            [
                ("journal", "posts"),
                ("invalido", "mi\u{7}base"),
                ("otro", "con espacio"),
                ("vacio", ""),
                ("podcast", "podcast"),
                ("duplicado", "podcast"),
            ]
            .into_iter(),
            [("oculta", "temas")].into_iter(),
        );
        let patterns: Vec<_> = entries.iter().map(|entry| entry.pattern).collect();
        assert_eq!(
            patterns,
            vec![
                "/wp/v2/podcast",
                r#"/wp/v2/podcast/(?P<id>[\d]+)"#,
                "/wp/v2/temas",
                r#"/wp/v2/temas/(?P<id>[\d]+)"#,
            ]
        );
    }

    #[test]
    fn a_partial_rest_base_collision_drops_the_whole_pair() {
        let builtins = builtin_entries();
        let entries = dynamic_entries(
            &builtins,
            [("tipos", "types"), ("podcast", "podcast")].into_iter(),
            std::iter::empty(),
        );
        // `/wp/v2/types` is a builtin collection but its item route is not: the
        // pair is dropped instead of registering a lone `/wp/v2/types/<id>`.
        assert!(
            entries
                .iter()
                .all(|entry| entry.origin != RouteOrigin::PostType("tipos")),
            "a partially colliding pair registered an entry: {:?}",
            entries
                .iter()
                .map(|entry| entry.pattern)
                .collect::<Vec<_>>()
        );
        let patterns: Vec<_> = entries.iter().map(|entry| entry.pattern).collect();
        assert_eq!(
            patterns,
            vec!["/wp/v2/podcast", r#"/wp/v2/podcast/(?P<id>[\d]+)"#]
        );
    }

    #[test]
    fn valid_rest_base_rejects_separators_and_control_chars() {
        assert!(is_valid_rest_base("podcast"));
        assert!(is_valid_rest_base("mi-base_2"));
        assert!(!is_valid_rest_base(""));
        assert!(!is_valid_rest_base("mi/base"));
        assert!(!is_valid_rest_base("mi base"));
        assert!(!is_valid_rest_base("mi\u{7}base"));
        assert!(!is_valid_rest_base("caf\u{e9}"));
    }

    #[test]
    fn dynamic_origin_keeps_the_registered_name() {
        let builtins = builtin_entries();
        let entries = dynamic_entries(
            &builtins,
            std::iter::once(("podcast", "podcast")),
            std::iter::once(("tema", "temas")),
        );
        assert!(
            entries[..2]
                .iter()
                .all(|entry| entry.origin == RouteOrigin::PostType("podcast"))
        );
        assert!(
            entries[2..]
                .iter()
                .all(|entry| entry.origin == RouteOrigin::Taxonomy("tema"))
        );
    }
}
