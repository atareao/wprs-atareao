//! rest_handle_options_request (the `rest_pre_dispatch` default for OPTIONS):
//! WP_REST_Server::get_data_for_route in the `help` context, which adds the
//! route schema. The schemas are generated from the pinned reference by
//! `harness/php/rest-route-schemas.php` into `data/route-schemas.json`, with
//! the REST API root URL in schema links left as `{{rest_url}}`.
use crate::url::rest_url;
use crate::{
    RestContext, RestError, RestResponse, assoc, list, require_unhooked, text, unsupported,
};
use std::sync::OnceLock;
use wprs_php::{Key, PhpArray, Value};

/// Routes whose OPTIONS data is ported: their schemas hold no per-site or
/// per-request values beyond the REST URL. A dynamic post-type collection
/// route (`/wp/v2/<rest_base>` of an installed type) is answered from the
/// `/wp/v2/posts` data too: WordPress serves both collections with the same
/// WP_REST_Posts_Controller, so they share the help data and schema. The
/// dynamic item routes and taxonomies are not ported and stay unsupported.
const PORTED: &[&str] = &[
    "/wp/v2/posts",
    "/wp/v2/pages",
    "/wp/v2/media",
    "/wp/v2/blocks",
    "/wp/v2/templates",
    crate::templates::TEMPLATES_ITEM,
    crate::templates::TEMPLATE_AUTOSAVES,
    crate::templates::TEMPLATE_AUTOSAVE,
    "/wp/v2/template-parts",
    crate::templates::PARTS_ITEM,
    crate::templates::PART_AUTOSAVES,
    crate::templates::PART_AUTOSAVE,
    "/wp/v2/block-directory/search",
    "/wp/v2/navigation",
    r"/wp/v2/navigation/(?P<id>[\d]+)",
    "/wp/v2/settings",
    r"/wp/v2/global-styles/(?P<id>[\/\d+]+)",
    "/wp/v2/menus",
    r"/wp/v2/menus/(?P<id>[\d]+)",
    crate::font_families::FAMILIES,
    crate::font_families::FAMILY,
    crate::font_families::FACES,
    // The block editor's api-fetch batching asks for the batch route's
    // maxItems with OPTIONS; it has no schema, only endpoint arguments.
    "/batch/v1",
];

fn schemas() -> &'static Vec<(String, serde_json::Value)> {
    static DATA: OnceLock<Vec<(String, serde_json::Value)>> = OnceLock::new();
    DATA.get_or_init(|| {
        let document: serde_json::Value =
            serde_json::from_str(include_str!("../../data/route-schemas.json"))
                .expect("pinned REST route schemas");
        document["schemas"]
            .as_array()
            .expect("schemas")
            .iter()
            .map(|entry| {
                (
                    entry["route"].as_str().expect("route").to_string(),
                    entry["schema"].clone(),
                )
            })
            .collect()
    })
}

/// Fill `{{rest_url}}` placeholders with rest_url().
fn fill(value: &serde_json::Value, root: &str) -> serde_json::Value {
    match value {
        serde_json::Value::String(s) => match s.strip_prefix("{{rest_url}}") {
            Some(rest) => serde_json::Value::String(format!("{root}{rest}")),
            None => value.clone(),
        },
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(|v| fill(v, root)).collect())
        }
        serde_json::Value::Object(map) => serde_json::Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), fill(v, root)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The rest_base of the installed post type whose collection route is
/// `route`: a dynamic `/wp/v2/<rest_base>` pattern of a type
/// `installed_rest_types()` carries. An item pattern (`/(?P<id>...)`) never
/// strips to a bare rest_base, and the dispatch table only carries a
/// collection pattern for a type whose rest_base is valid and collision-free,
/// so a match here is a route WordPress registered too.
fn installed_collection_rest_base(route: &str) -> Option<&'static str> {
    let base = route.strip_prefix("/wp/v2/")?;
    crate::type_objects::installed_rest_types()
        .find(|ty| ty.rest_base == base)
        .map(|ty| ty.rest_base)
}

/// The OPTIONS response for a request route: the first matching route's
/// help data, or an empty array when no route matches. A dynamic
/// post-type collection route answers with the pinned
/// WP_REST_Posts_Controller help data of `/wp/v2/posts` (see PORTED).
pub(crate) fn handle<C: RestContext>(ctx: &mut C, path: &[u8]) -> Result<RestResponse, RestError> {
    require_unhooked(ctx, "rest_endpoints")?;
    let Some(matched) = crate::match_route(ctx, path, "*")? else {
        return Ok(RestResponse::new(Value::Array(PhpArray::new())));
    };
    let route = matched.entry.pattern;
    // The route whose pinned data builds the response: the matched route
    // itself, or the shared posts entry for a dynamic post-type collection.
    let source_route = if PORTED.contains(&route) {
        route
    } else if installed_collection_rest_base(route).is_some() {
        // A dynamic post-type collection route (/wp/v2/<rest_base> of an
        // installed type) is served by the same WP_REST_Posts_Controller as
        // /wp/v2/posts: rest_handle_options_request builds the help data
        // from that controller's route options, so the pinned posts entry
        // (the GET/POST endpoints) and its item schema are shared. The
        // per-type schema differences (the item title, the action links,
        // the taxonomy query fields) are not ported: the shared field set
        // is what the block editor reads.
        "/wp/v2/posts"
    } else {
        return unsupported(format!("OPTIONS requests to {route}"));
    };
    crate::index::require_english_descriptions(ctx)?;
    let Some(entry) = crate::index::route_entry(source_route) else {
        return unsupported(format!("route data for {route}"));
    };
    let Value::Array(mut data) = Value::from_json(entry.clone()) else {
        return unsupported("non-array REST route data");
    };
    if let Some((_, schema)) = schemas().iter().find(|(r, _)| r == source_route) {
        let root = String::from_utf8_lossy(&rest_url(ctx, b"")?).into_owned();
        data.insert(
            Key::from_bytes(b"schema".to_vec()),
            Value::from_json(fill(schema, &root)),
        );
    }
    if !route.contains("(?P<") {
        let href = rest_url(ctx, route.as_bytes())?;
        data.insert(
            Key::from_bytes(b"_links".to_vec()),
            assoc(vec![(
                "self",
                list(vec![assoc(vec![("href", text(&href))])]),
            )]),
        );
    }
    let mut response = RestResponse::new(Value::Array(data));
    response.matched_route = Some(matched.entry);
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::installed_collection_rest_base;

    /// The shapes a post-type collection route never takes, whatever the
    /// overlay installed: builtin collections and the dynamic taxonomies are
    /// not installed post types, and an item pattern is not a bare
    /// `/wp/v2/<rest_base>`. The positive case (an installed type's own
    /// collection) needs a booted overlay and is covered end to end by
    /// `wprs-runtime`'s dynamic_rest_routes R8 scenario.
    #[test]
    fn only_an_installed_type_collection_matches() {
        assert_eq!(installed_collection_rest_base("/wp/v2/posts"), None);
        assert_eq!(installed_collection_rest_base("/wp/v2/categories"), None);
        assert_eq!(installed_collection_rest_base("/wp/v2/tags"), None);
        assert_eq!(
            installed_collection_rest_base("/wp/v2/podcast/(?P<id>[\\d]+)"),
            None
        );
        assert_eq!(installed_collection_rest_base("/wp/v2/taxonomies"), None);
        assert_eq!(installed_collection_rest_base("/batch/v1"), None);
    }
}
