//! R8 of the dynamic REST routes change: the builtin routes must not regress.
//!
//! This suite is green on `development` and has to stay green after the change
//! (PLAN-009 1.7). It pins the exact responses the dynamic routes have to
//! mirror: statuses, error codes, pagination headers, `_links` and the errors
//! of the conditioned routes.
//!
//! Run with `cargo test -p wprs-runtime --features sqlite --test builtin_rest_regression`.

#![cfg(feature = "sqlite")]

mod common;

use common::{
    EDITOR, NewPost, SUBSCRIBER, Site, body_array, body_json, body_object, expect_error,
    expect_header, expect_items, expect_status, insert_post, insert_user, int_field, link_href,
    text_field,
};

const POSTS: &[u8] = b"/wp/v2/posts";
const HOME: &str = "https://example.test";

#[test]
fn builtin_routes_keep_their_responses() -> Result<(), String> {
    let site = Site::new("builtin", |database, connection| {
        insert_user(
            database,
            connection,
            EDITOR,
            &[
                "read",
                "edit_posts",
                "edit_others_posts",
                "publish_posts",
                "delete_posts",
                "edit_published_posts",
                "delete_published_posts",
            ],
        );
        insert_user(database, connection, SUBSCRIBER, &["read"]);
        insert_post(
            database,
            connection,
            &NewPost::published(7, "una entrada", "post"),
        );
        for id in 100..111 {
            let title = format!("entrada {id}");
            insert_post(
                database,
                connection,
                &NewPost {
                    id,
                    title: &title,
                    post_type: "post",
                    status: "publish",
                    author: 1,
                },
            );
        }
    });

    // The collection keeps its shape, totals and default pagination.
    let list = site.request("GET", POSTS, b"", None, None);
    expect_status(&list, 200)?;
    expect_header(&list, "X-WP-Total", "12")?;
    expect_header(&list, "X-WP-TotalPages", "2")?;
    let items = body_array(&list)?;
    if items.len() != 10 {
        return Err(format!(
            "default per_page returned {} items, expected 10",
            items.len()
        ));
    }
    for item in &items {
        if text_field(item, "type")? != "post" {
            return Err(format!("unexpected type in {item}"));
        }
    }

    // The pagination `Link` header format the dynamic routes have to mirror.
    let page = site.request("GET", POSTS, b"per_page=5&page=2", None, None);
    expect_status(&page, 200)?;
    expect_header(&page, "X-WP-Total", "12")?;
    expect_header(&page, "X-WP-TotalPages", "3")?;
    expect_header(
        &page,
        "Link",
        concat!(
            "<https://example.test/index.php?rest_route=%2Fwp%2Fv2%2Fposts&per_page=5&page=1>; rel=\"prev\", ",
            "<https://example.test/index.php?rest_route=%2Fwp%2Fv2%2Fposts&per_page=5&page=3>; rel=\"next\""
        ),
    )?;
    if body_array(&page)?.len() != 5 {
        return Err("page 2 did not return 5 posts".to_owned());
    }

    // The item route and its `_links`.
    let item = site.request("GET", b"/wp/v2/posts/7", b"", None, None);
    expect_status(&item, 200)?;
    let item = body_object(&item)?;
    if int_field(&item, "id")? != 7 {
        return Err(format!("unexpected item {item}"));
    }
    let expected_self = format!("{HOME}/index.php?rest_route=/wp/v2/posts/7");
    if link_href(&item, "self")? != expected_self {
        return Err(format!("unexpected self link in {item}"));
    }

    // A missing id keeps `rest_post_invalid_id`.
    expect_error(
        &site.request("GET", b"/wp/v2/posts/999999", b"", None, None),
        404,
        "rest_post_invalid_id",
    )?;

    // Parameter validation keeps its code and its per-parameter detail.
    let invalid = site.request("GET", POSTS, b"per_page=101", None, None);
    expect_error(&invalid, 400, "rest_invalid_param")?;
    let body = body_json(&invalid)?;
    if body["data"]["params"].get("per_page").is_none() {
        return Err(format!("missing data.params.per_page in {body}"));
    }

    // The literal `types` route wins over its parameterised sibling.
    let index = body_object(&site.request("GET", b"/wp/v2/types", b"", None, None))?;
    let expected_items = format!("{HOME}/index.php?rest_route=/wp/v2/posts");
    expect_items(&index, "post", Some(&expected_items))?;
    let single = body_object(&site.request("GET", b"/wp/v2/types/post", b"", None, None))?;
    if text_field(&single, "slug")? != "post" {
        return Err(format!("unexpected /wp/v2/types/post body {single}"));
    }

    // An empty builtin taxonomy collection keeps its zero totals.
    let categories = site.request("GET", b"/wp/v2/categories", b"", None, None);
    expect_status(&categories, 200)?;
    expect_header(&categories, "X-WP-Total", "0")?;
    expect_header(&categories, "X-WP-TotalPages", "0")?;
    if !body_array(&categories)?.is_empty() {
        return Err("categories is not empty".to_owned());
    }

    // Conditioned routes keep their exact errors.
    expect_error(
        &site.request("GET", b"/wp/v2/pattern-directory/patterns", b"", None, None),
        401,
        "rest_pattern_directory_cannot_view",
    )?;
    expect_error(
        &site.request("GET", b"/wp/v2/themes", b"", None, None),
        401,
        "rest_cannot_view_themes",
    )?;

    Ok(())
}
