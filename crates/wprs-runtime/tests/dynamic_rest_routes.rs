//! RED tests for the dynamic REST routes change (issue #4, PLAN-009 1.1-1.6).
//!
//! Every scenario of
//! `openspec/changes/atareao-rest-dynamic-cpt-routes/specs/wprs-rest/dynamic-routes/spec.md`
//! that the boot harness can express runs here, against a throwaway SQLite site
//! booted exactly like the front controller (`wprs_rest::serve`).
//!
//! `install_plugin_content` fills process-wide `OnceLock`s, so a binary installs
//! its content exactly once and the whole scenario lives in a single `#[test]`
//! (mirrors `content_boot.rs`). The individual checks are collected so one RED
//! run reports every missing behaviour instead of stopping at the first gap.
//!
//! Run with `cargo test -p wprs-runtime --features sqlite --test dynamic_rest_routes`.

#![cfg(feature = "sqlite")]

mod common;

use std::sync::Arc;

use common::{
    AUTHOR, EDITOR, NewPost, SUBSCRIBER, Site, body_array, body_json, body_object, expect_error,
    expect_header, expect_items, expect_same_body, expect_status, insert_post, insert_term,
    insert_user, int_field, link_href, raw_title, text_field,
};
use serde_json::Value;
use wprs_model::post_defs::{PostTypeDef, TaxonomyDef};
use wprs_runtime::{Ctx, install_plugin_content};
use wprs_sdk::{Plugin, PluginMeta, PluginRegistry};

/// `siteurl`/`home` of the throwaway site (see `common::SITE_HOME`).
const HOME: &str = "https://example.test";
const POSTS: &[u8] = b"/wp/v2/posts";
const PODCASTS: &[u8] = b"/wp/v2/podcast";
const TYPES: &[u8] = b"/wp/v2/types";
const TAXONOMIES: &[u8] = b"/wp/v2/taxonomies";
const TEMAS: &[u8] = b"/wp/v2/temas";
/// Model-valid but not route-valid: `is_valid_rest_base` only rejects `/` and
/// whitespace, while the route table must also reject control characters.
const INVALID_REST_BASE: &str = "mi\u{7}base";

/// The plugin fixture: one visible CPT, one colliding CPT, one hidden CPT, one
/// CPT with an invalid `rest_base`, plus the same three cases for taxonomies.
struct ContentPlugin;

impl Plugin<Ctx> for ContentPlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta::new("content", "Content", "1.0.0")
    }

    fn load(&self, _cx: &mut Ctx) {}

    fn post_types(&self) -> Vec<PostTypeDef> {
        let mut podcast = PostTypeDef::new("podcast").expect("podcast is a valid key");
        podcast.label = "Podcasts".to_owned();
        podcast.rest_base = Some("podcast".to_owned());
        // The real `tutorial` CPT opts into mapped meta caps, which is what
        // makes `edit_others_podcasts` gate reading another author's draft.
        podcast.map_meta_cap = true;

        let mut journal = PostTypeDef::new("journal").expect("journal is a valid key");
        journal.rest_base = Some("posts".to_owned());

        let mut software = PostTypeDef::new("software").expect("software is a valid key");
        software.show_in_rest = false;

        let mut invalid = PostTypeDef::new("invalido").expect("invalido is a valid key");
        invalid.rest_base = Some(INVALID_REST_BASE.to_owned());

        vec![podcast, journal, software, invalid]
    }

    fn taxonomies(&self) -> Vec<TaxonomyDef> {
        let mut tema = TaxonomyDef::new("tema", vec!["podcast".to_owned()]).expect("tema");
        tema.hierarchical = true;
        tema.rest_base = Some("temas".to_owned());

        let mut hidden = TaxonomyDef::new("oculta", vec!["podcast".to_owned()]).expect("oculta");
        hidden.show_in_rest = false;

        let mut invalid =
            TaxonomyDef::new("invalida", vec!["podcast".to_owned()]).expect("invalida");
        invalid.rest_base = Some(INVALID_REST_BASE.to_owned());

        vec![tema, hidden, invalid]
    }
}

/// Capabilities the editor holds on both builtin posts and the `podcast` CPT.
const EDITOR_CAPS: &[&str] = &[
    "read",
    "edit_posts",
    "edit_others_posts",
    "publish_posts",
    "delete_posts",
    "edit_published_posts",
    "delete_published_posts",
    // The editor role holds `manage_categories`; `edit_term` maps to it.
    "manage_categories",
    "edit_podcasts",
    "edit_others_podcasts",
    "publish_podcasts",
    "delete_podcasts",
    "edit_published_podcasts",
    "delete_published_podcasts",
];

/// Scenario label -> failed checks, so a RED run lists every gap.
struct Checks {
    scenario: &'static str,
    failures: Vec<String>,
}

impl Checks {
    fn new() -> Self {
        Self {
            scenario: "",
            failures: Vec::new(),
        }
    }

    fn scenario(&mut self, name: &'static str) {
        self.scenario = name;
    }

    fn check(&mut self, what: &str, run: impl FnOnce() -> Result<(), String>) {
        if let Err(message) = run() {
            self.failures
                .push(format!("{} | {what}: {message}", self.scenario));
        }
    }

    fn finish(self) {
        assert!(
            self.failures.is_empty(),
            "{} dynamic REST scenario check(s) failed:\n{}",
            self.failures.len(),
            self.failures.join("\n")
        );
    }
}

#[test]
fn dynamic_rest_routes_serve_plugin_content() {
    let mut registry = PluginRegistry::new();
    registry
        .register(Arc::new(ContentPlugin))
        .expect("register the content plugin");
    install_plugin_content(&registry).expect("install the plugin content");

    let site = Site::new("dynamic", |database, connection| {
        insert_user(database, connection, EDITOR, EDITOR_CAPS);
        // An author role: `edit_posts` but neither `edit_podcasts` nor
        // `edit_others_podcasts`, which is the podcast type's `create_posts`.
        insert_user(
            database,
            connection,
            AUTHOR,
            &["read", "edit_posts", "publish_posts"],
        );
        insert_user(database, connection, SUBSCRIBER, &["read"]);
        insert_post(
            database,
            connection,
            &NewPost::published(7, "una entrada", "post"),
        );
        // Twelve published podcasts: id 42 plus ids 101..=111; id 43 is a draft
        // for the `status` filter.
        insert_post(
            database,
            connection,
            &NewPost::published(42, "episodio final", "podcast"),
        );
        insert_post(
            database,
            connection,
            &NewPost {
                id: 43,
                title: "borrador interno",
                post_type: "podcast",
                status: "draft",
                author: 1,
            },
        );
        for id in 101..=111 {
            let title = format!("programa {id}");
            insert_post(
                database,
                connection,
                &NewPost {
                    id,
                    title: &title,
                    post_type: "podcast",
                    status: "publish",
                    author: 1,
                },
            );
        }
        // Seven `tema` terms (500 is the root, 501..=506 its children) and one
        // `post_tag` term for the cross-taxonomy 404.
        insert_term(database, connection, 500, "tema", "tema uno", 0);
        for (id, name) in [
            (501, "tema dos"),
            (502, "tema tres"),
            (503, "tema cuatro"),
            (504, "tema cinco"),
            (505, "tema seis"),
            (506, "tema siete"),
        ] {
            insert_term(database, connection, id, "tema", name, 500);
        }
        insert_term(database, connection, 9, "post_tag", "etiqueta", 0);
    });

    let mut checks = Checks::new();

    // R1: the composed route table keeps the builtin routes and drops the
    // dynamic routes that collide or that cannot form a route.
    checks.scenario("R1 composed route table");
    checks.check("/wp/v2/posts is still the builtin collection", || {
        let reply = site.request("GET", POSTS, b"", None, None);
        expect_status(&reply, 200)?;
        expect_header(&reply, "X-WP-Total", "1")?;
        let items = body_array(&reply)?;
        let first = items.first().ok_or("the builtin collection is empty")?;
        if int_field(first, "id")? != 7 {
            return Err(format!("builtin collection returned {first}"));
        }
        if text_field(first, "type")? != "post" {
            return Err(format!("builtin collection returned {first}"));
        }
        Ok(())
    });
    checks.check("a colliding rest_base is not routed", || {
        expect_error(
            &site.request("GET", b"/wp/v2/journal", b"", None, None),
            404,
            "rest_no_route",
        )
    });
    checks.check("an invalid rest_base is not routed", || {
        expect_error(
            &site.request("GET", b"/wp/v2/mi\x07base", b"", None, None),
            404,
            "rest_no_route",
        )
    });

    // R2: the dynamic collection mirrors the posts collection.
    checks.scenario("R2 dynamic collection");
    checks.check("GET /wp/v2/podcast lists only podcasts", || {
        let reply = site.request("GET", PODCASTS, b"context=view&per_page=100", None, None);
        expect_status(&reply, 200)?;
        expect_header(&reply, "X-WP-Total", "12")?;
        expect_header(&reply, "X-WP-TotalPages", "1")?;
        let items = body_array(&reply)?;
        if items.len() != 12 {
            return Err(format!("expected 12 podcasts, got {}", items.len()));
        }
        for item in &items {
            if text_field(item, "type")? != "podcast" {
                return Err(format!("unexpected type in {item}"));
            }
            if text_field(item, "status")? != "publish" {
                return Err(format!("unexpected status in {item}"));
            }
            item.get("title")
                .and_then(|title| title.get("rendered"))
                .and_then(Value::as_str)
                .ok_or_else(|| format!("missing title.rendered in {item}"))?;
            if item
                .get("title")
                .and_then(|title| title.get("raw"))
                .is_some()
            {
                return Err(format!("view context leaked title.raw in {item}"));
            }
        }
        Ok(())
    });
    checks.check("pagination totals and Link header use the type total", || {
        let reply = site.request("GET", PODCASTS, b"per_page=5&page=2", None, None);
        expect_status(&reply, 200)?;
        expect_header(&reply, "X-WP-Total", "12")?;
        expect_header(&reply, "X-WP-TotalPages", "3")?;
        expect_header(
            &reply,
            "Link",
            concat!(
                "<https://example.test/index.php?rest_route=%2Fwp%2Fv2%2Fpodcast&per_page=5&page=1>; rel=\"prev\", ",
                "<https://example.test/index.php?rest_route=%2Fwp%2Fv2%2Fpodcast&per_page=5&page=3>; rel=\"next\""
            ),
        )?;
        let items = body_array(&reply)?;
        if items.len() != 5 {
            return Err(format!("expected 5 items on page 2, got {}", items.len()));
        }
        for item in &items {
            if text_field(item, "type")? != "podcast" {
                return Err(format!("unexpected type in {item}"));
            }
        }
        Ok(())
    });
    checks.check("context=edit is available to an editor", || {
        let reply = site.request(
            "GET",
            PODCASTS,
            b"context=edit&per_page=100",
            None,
            Some(EDITOR),
        );
        expect_status(&reply, 200)?;
        expect_header(&reply, "X-WP-Total", "12")?;
        let items = body_array(&reply)?;
        for item in &items {
            item.get("title")
                .and_then(|title| title.get("raw"))
                .and_then(Value::as_str)
                .ok_or_else(|| format!("missing title.raw in {item}"))?;
            item.get("content")
                .and_then(|content| content.get("raw"))
                .and_then(Value::as_str)
                .ok_or_else(|| format!("missing content.raw in {item}"))?;
        }
        Ok(())
    });
    checks.check("context=embed drops the content field", || {
        let reply = site.request("GET", PODCASTS, b"context=embed", None, None);
        expect_status(&reply, 200)?;
        let items = body_array(&reply)?;
        for item in &items {
            if item.get("content").is_some() {
                return Err(format!("embed context leaked content in {item}"));
            }
            if text_field(item, "type")? != "podcast" {
                return Err(format!("unexpected type in {item}"));
            }
        }
        Ok(())
    });
    checks.check("anonymous context=edit mirrors the builtin error", || {
        let builtin = site.request("GET", POSTS, b"context=edit", None, None);
        let dynamic = site.request("GET", PODCASTS, b"context=edit", None, None);
        expect_error(&builtin, 401, "rest_forbidden_context")?;
        expect_error(&dynamic, 401, "rest_forbidden_context")?;
        expect_same_body(&dynamic, &builtin)
    });
    checks.check("subscriber context=edit mirrors the builtin error", || {
        let builtin = site.request("GET", POSTS, b"context=edit", None, Some(SUBSCRIBER));
        let dynamic = site.request("GET", PODCASTS, b"context=edit", None, Some(SUBSCRIBER));
        expect_error(&builtin, 403, "rest_forbidden_context")?;
        expect_error(&dynamic, 403, "rest_forbidden_context")?;
        expect_same_body(&dynamic, &builtin)
    });
    checks.check("search filters within the type", || {
        let reply = site.request("GET", PODCASTS, b"search=episodio", None, None);
        expect_status(&reply, 200)?;
        expect_header(&reply, "X-WP-Total", "1")?;
        let items = body_array(&reply)?;
        if items.len() != 1 {
            return Err(format!(
                "expected 1 match, got {} in {items:?}",
                items.len()
            ));
        }
        if int_field(&items[0], "id")? != 42 {
            return Err(format!("expected podcast 42, got {}", items[0]));
        }
        Ok(())
    });
    checks.check("the status filter applies to the type", || {
        let reply = site.request("GET", PODCASTS, b"status=draft", None, Some(EDITOR));
        expect_status(&reply, 200)?;
        expect_header(&reply, "X-WP-Total", "1")?;
        let items = body_array(&reply)?;
        if items.len() != 1 || int_field(&items[0], "id")? != 43 {
            return Err(format!("expected the draft podcast 43, got {items:?}"));
        }
        Ok(())
    });
    checks.check("an invalid orderby is rejected like in posts", || {
        let dynamic = site.request("GET", PODCASTS, b"orderby=nope", None, None);
        expect_error(&dynamic, 400, "rest_invalid_param")?;
        let body = body_json(&dynamic)?;
        if body["data"]["params"].get("orderby").is_none() {
            return Err(format!("missing data.params.orderby in {body}"));
        }
        Ok(())
    });

    // R3: the dynamic item route.
    checks.scenario("R3 dynamic item");
    checks.check("GET /wp/v2/podcast/42 returns the podcast", || {
        let reply = site.request("GET", b"/wp/v2/podcast/42", b"", None, None);
        expect_status(&reply, 200)?;
        let body = body_object(&reply)?;
        if int_field(&body, "id")? != 42 {
            return Err(format!("unexpected id in {body}"));
        }
        if text_field(&body, "type")? != "podcast" {
            return Err(format!("unexpected type in {body}"));
        }
        let expected_self = format!("{HOME}/index.php?rest_route=/wp/v2/podcast/42");
        if link_href(&body, "self")? != expected_self {
            return Err(format!("unexpected self link in {body}"));
        }
        let expected_collection = format!("{HOME}/index.php?rest_route=/wp/v2/podcast");
        if link_href(&body, "collection")? != expected_collection {
            return Err(format!("unexpected collection link in {body}"));
        }
        let expected_about = format!("{HOME}/index.php?rest_route=/wp/v2/types/podcast");
        if link_href(&body, "about")? != expected_about {
            return Err(format!("unexpected about link in {body}"));
        }
        Ok(())
    });
    checks.check("an id of another post type is 404", || {
        expect_error(
            &site.request("GET", b"/wp/v2/podcast/7", b"", None, None),
            404,
            "rest_post_invalid_id",
        )
    });
    checks.check("a missing id is 404", || {
        expect_error(
            &site.request("GET", b"/wp/v2/podcast/999999", b"", None, None),
            404,
            "rest_post_invalid_id",
        )
    });

    // R5: types hidden from REST gain no routes and no index entry.
    checks.scenario("R5 types hidden from REST");
    checks.check("a hidden CPT has no route", || {
        expect_error(
            &site.request("GET", b"/wp/v2/softwares", b"", None, None),
            404,
            "rest_no_route",
        )
    });
    checks.check("a hidden CPT is absent from /wp/v2/types", || {
        let index = body_object(&site.request("GET", TYPES, b"", None, None))?;
        if index.get("software").is_some() {
            return Err(format!("software leaked into the index: {index}"));
        }
        Ok(())
    });
    checks.check("a hidden taxonomy is absent from /wp/v2/taxonomies", || {
        let index = body_object(&site.request("GET", TAXONOMIES, b"", None, None))?;
        if index.get("oculta").is_some() {
            return Err(format!("oculta leaked into the index: {index}"));
        }
        Ok(())
    });
    checks.check(
        "an invalid rest_base keeps the type but not the route",
        || {
            let index = body_object(&site.request("GET", TYPES, b"", None, None))?;
            let entry = index
                .get("invalido")
                .ok_or_else(|| format!("invalido missing from the index: {index}"))?;
            if text_field(entry, "rest_base")? != INVALID_REST_BASE {
                return Err(format!("unexpected rest_base in {entry}"));
            }
            expect_error(
                &site.request("GET", b"/wp/v2/mi\x07base", b"", None, None),
                404,
                "rest_no_route",
            )
        },
    );

    // R6: the type and taxonomy indexes announce `wp:items` only when the
    // collection route exists.
    checks.scenario("R6 honest wp:items");
    let types_index = body_object(&site.request("GET", TYPES, b"", None, None))
        .expect("the types index is a JSON object");
    let taxonomies_index = body_object(&site.request("GET", TAXONOMIES, b"", None, None))
        .expect("the taxonomies index is a JSON object");
    checks.check("builtin post still announces its builtin route", || {
        let expected = format!("{HOME}/index.php?rest_route=/wp/v2/posts");
        expect_items(&types_index, "post", Some(&expected))
    });
    checks.check("a dynamic type announces its collection route", || {
        let expected = format!("{HOME}/index.php?rest_route=/wp/v2/podcast");
        expect_items(&types_index, "podcast", Some(&expected))
    });
    checks.check("a colliding type announces nothing", || {
        expect_items(&types_index, "journal", None)
    });
    checks.check("a type with an invalid rest_base announces nothing", || {
        expect_items(&types_index, "invalido", None)
    });
    checks.check("a builtin taxonomy still announces its route", || {
        let expected = format!("{HOME}/index.php?rest_route=/wp/v2/categories");
        expect_items(&taxonomies_index, "category", Some(&expected))
    });
    checks.check("a dynamic taxonomy announces its collection route", || {
        let expected = format!("{HOME}/index.php?rest_route=/wp/v2/temas");
        expect_items(&taxonomies_index, "tema", Some(&expected))
    });
    checks.check(
        "a taxonomy with an invalid rest_base announces nothing",
        || expect_items(&taxonomies_index, "invalida", None),
    );

    // R7: the dynamic taxonomy routes.
    checks.scenario("R7 dynamic taxonomy");
    checks.check("GET /wp/v2/temas lists the seven terms", || {
        let reply = site.request("GET", TEMAS, b"", None, None);
        expect_status(&reply, 200)?;
        expect_header(&reply, "X-WP-Total", "7")?;
        expect_header(&reply, "X-WP-TotalPages", "1")?;
        let items = body_array(&reply)?;
        if items.len() != 7 {
            return Err(format!("expected 7 terms, got {}", items.len()));
        }
        for item in &items {
            if text_field(item, "taxonomy")? != "tema" {
                return Err(format!("unexpected taxonomy in {item}"));
            }
            text_field(item, "name")?;
            text_field(item, "slug")?;
            text_field(item, "link")?;
            text_field(item, "description")?;
            int_field(item, "count")?;
            item.get("parent")
                .ok_or_else(|| format!("missing parent in a hierarchical taxonomy: {item}"))?;
        }
        let child = items
            .iter()
            .find(|item| int_field(item, "id").ok() == Some(501))
            .ok_or("term 501 is missing")?;
        if int_field(child, "parent")? != 500 {
            return Err(format!("unexpected parent in {child}"));
        }
        Ok(())
    });
    checks.check("GET /wp/v2/temas/500 returns the term", || {
        let reply = site.request("GET", b"/wp/v2/temas/500", b"", None, None);
        expect_status(&reply, 200)?;
        let body = body_object(&reply)?;
        if int_field(&body, "id")? != 500 {
            return Err(format!("unexpected id in {body}"));
        }
        if text_field(&body, "taxonomy")? != "tema" {
            return Err(format!("unexpected taxonomy in {body}"));
        }
        Ok(())
    });
    checks.check("a term of another taxonomy is 404", || {
        expect_error(
            &site.request("GET", b"/wp/v2/temas/9", b"", None, None),
            404,
            "rest_term_invalid",
        )
    });
    checks.check("GET /wp/v2/temas/500?context=edit returns the term", || {
        let reply = site.request(
            "GET",
            b"/wp/v2/temas/500",
            b"context=edit",
            None,
            Some(EDITOR),
        );
        expect_status(&reply, 200)?;
        let body = body_object(&reply)?;
        if text_field(&body, "name")? != "tema uno" {
            return Err(format!("unexpected name in {body}"));
        }
        Ok(())
    });
    checks.check("PATCH /wp/v2/temas/501 renames the term", || {
        let reply = site.request(
            "PATCH",
            b"/wp/v2/temas/501",
            b"",
            Some(br#"{"name":"tema dos editado"}"#),
            Some(EDITOR),
        );
        expect_status(&reply, 200)?;
        let body = body_object(&reply)?;
        if int_field(&body, "id")? != 501 {
            return Err(format!("unexpected id in {body}"));
        }
        if text_field(&body, "name")? != "tema dos editado" {
            return Err(format!("name was not updated in {body}"));
        }
        Ok(())
    });
    checks.check("POST assigns a tema to the new podcast", || {
        let reply = site.request(
            "POST",
            PODCASTS,
            b"",
            Some(br#"{"title":"con tema","status":"draft","temas":[500]}"#),
            Some(EDITOR),
        );
        expect_status(&reply, 201)?;
        let body = body_object(&reply)?;
        let links = body
            .get("_links")
            .ok_or_else(|| format!("missing _links in {body}"))?;
        let terms = links
            .get("wp:term")
            .and_then(|terms| terms.as_array())
            .ok_or_else(|| format!("missing wp:term link in {body}"))?;
        let tema = terms
            .iter()
            .find(|link| text_field(link, "taxonomy").ok() == Some("tema"))
            .ok_or_else(|| format!("missing tema term link in {body}"))?;
        text_field(tema, "href")?;
        Ok(())
    });

    // R4: `create_posts` is the type's capability, not a hardcoded
    // `edit_posts`: an author holding `edit_posts` but not `edit_podcasts`
    // must neither create podcasts nor read their drafts.
    checks.scenario("R4 the type's create_posts capability");
    checks.check(
        "an author without edit_podcasts cannot create a podcast",
        || {
            let reply = site.request(
                "POST",
                PODCASTS,
                b"",
                Some(br#"{"title":"x","content":"y","status":"draft"}"#),
                Some(AUTHOR),
            );
            expect_error(&reply, 403, "rest_cannot_create")
        },
    );
    checks.check(
        "an author without edit_podcasts cannot filter by draft",
        || {
            let reply = site.request("GET", PODCASTS, b"status=draft", None, Some(AUTHOR));
            // The collection `status` sanitizer rejects the value, which WP
            // reports as rest_invalid_param with the nested error, not a bare
            // 403.
            expect_error(&reply, 400, "rest_invalid_param")?;
            let body = body_json(&reply)?;
            let nested = body["data"]["details"]["status"]["code"]
                .as_str()
                .ok_or_else(|| format!("missing data.details.status.code in {body}"))?;
            if nested != "rest_forbidden_status" {
                return Err(format!("unexpected nested status error in {body}"));
            }
            Ok(())
        },
    );

    // R4: writes honour the type's capabilities and supported fields. This runs
    // last: it mutates podcast 42 and builtin post 7.
    checks.scenario("R4 dynamic writes");
    checks.check("POST creates a draft podcast", || {
        let reply = site.request(
            "POST",
            PODCASTS,
            b"",
            Some(br#"{"title":"nuevo episodio","content":"cuerpo","status":"draft"}"#),
            Some(EDITOR),
        );
        expect_status(&reply, 201)?;
        let body = body_object(&reply)?;
        if int_field(&body, "id")? <= 0 {
            return Err(format!("missing id in {body}"));
        }
        if text_field(&body, "type")? != "podcast" {
            return Err(format!("unexpected type in {body}"));
        }
        if text_field(&body, "status")? != "draft" {
            return Err(format!("unexpected status in {body}"));
        }
        if raw_title(&body)? != "nuevo episodio" {
            return Err(format!("missing raw title in {body}"));
        }
        Ok(())
    });
    checks.check("an unsupported excerpt is not returned", || {
        let reply = site.request(
            "POST",
            PODCASTS,
            b"",
            Some(br#"{"title":"con resumen","content":"cuerpo","excerpt":"resumen","status":"draft"}"#),
            Some(EDITOR),
        );
        expect_status(&reply, 201)?;
        let body = body_object(&reply)?;
        if body.get("excerpt").is_some() {
            return Err(format!("excerpt leaked into the created object: {body}"));
        }
        Ok(())
    });
    checks.check(
        "creation without capability mirrors the builtin error",
        || {
            let builtin = site.request(
                "POST",
                POSTS,
                b"",
                Some(br#"{"title":"x"}"#),
                Some(SUBSCRIBER),
            );
            let dynamic = site.request(
                "POST",
                PODCASTS,
                b"",
                Some(br#"{"title":"x"}"#),
                Some(SUBSCRIBER),
            );
            expect_error(&builtin, 403, "rest_cannot_create")?;
            expect_error(&dynamic, 403, "rest_cannot_create")?;
            expect_same_body(&dynamic, &builtin)
        },
    );
    checks.check("anonymous creation mirrors the builtin error", || {
        let builtin = site.request("POST", POSTS, b"", Some(br#"{"title":"x"}"#), None);
        let dynamic = site.request("POST", PODCASTS, b"", Some(br#"{"title":"x"}"#), None);
        expect_error(&builtin, 401, "rest_cannot_create")?;
        expect_error(&dynamic, 401, "rest_cannot_create")?;
        expect_same_body(&dynamic, &builtin)
    });
    checks.check("PATCH updates the dynamic item", || {
        let reply = site.request(
            "PATCH",
            b"/wp/v2/podcast/42",
            b"",
            Some(br#"{"title":"episodio final (editado)"}"#),
            Some(EDITOR),
        );
        expect_status(&reply, 200)?;
        let body = body_object(&reply)?;
        if int_field(&body, "id")? != 42 {
            return Err(format!("unexpected id in {body}"));
        }
        if raw_title(&body)? != "episodio final (editado)" {
            return Err(format!("title was not updated in {body}"));
        }
        Ok(())
    });
    checks.check("DELETE trashes the dynamic item like posts", || {
        let builtin = site.request("DELETE", b"/wp/v2/posts/7", b"", None, Some(EDITOR));
        let dynamic = site.request("DELETE", b"/wp/v2/podcast/42", b"", None, Some(EDITOR));
        expect_status(&builtin, 200)?;
        expect_status(&dynamic, 200)?;
        let builtin_body = body_object(&builtin)?;
        let dynamic_body = body_object(&dynamic)?;
        if int_field(&dynamic_body, "id")? != 42 {
            return Err(format!("unexpected id in {dynamic_body}"));
        }
        if dynamic_body.get("deleted") != builtin_body.get("deleted") {
            return Err(format!(
                "deleted flag differs from posts: {} vs {}",
                dynamic_body, builtin_body
            ));
        }
        if dynamic_body.get("status") != builtin_body.get("status") {
            return Err(format!(
                "delete status differs from posts: {} vs {}",
                dynamic_body, builtin_body
            ));
        }
        Ok(())
    });

    // R8: OPTIONS help data. rest_handle_options_request builds every
    // collection route's data from its controller's route options, so the
    // dynamic post-type collection shares the pinned WP_REST_Posts_Controller
    // entry and schema of /wp/v2/posts and differs only in its own `_links`
    // href. The dynamic taxonomies and item routes stay unsupported (the
    // harness panics on an unsupported route, so they are asserted at the
    // classification level instead).
    checks.scenario("R8 OPTIONS help data");
    checks.check(
        "OPTIONS /wp/v2/podcast mirrors the posts collection data",
        || {
            let dynamic = body_object(&site.request("OPTIONS", PODCASTS, b"", None, None))?;
            let builtin = body_object(&site.request("OPTIONS", POSTS, b"", None, None))?;
            let without_links = |mut body: Value| {
                if let Some(object) = body.as_object_mut() {
                    object.remove("_links");
                }
                body
            };
            if without_links(dynamic.clone()) != without_links(builtin) {
                return Err(format!(
                    "the dynamic OPTIONS data differs from the posts one: {dynamic}"
                ));
            }
            Ok(())
        },
    );
    checks.check(
        "OPTIONS /wp/v2/podcast reports the posts controller contract",
        || {
            let body = body_object(&site.request("OPTIONS", PODCASTS, b"", None, None))?;
            if body["namespace"] != "wp/v2" {
                return Err(format!("unexpected namespace in {body}"));
            }
            if body["methods"] != Value::Array(vec!["GET".into(), "POST".into()]) {
                return Err(format!("unexpected methods in {body}"));
            }
            let endpoints = body["endpoints"]
                .as_array()
                .ok_or_else(|| format!("missing endpoints in {body}"))?;
            if endpoints.len() != 2 || endpoints[0]["methods"] != Value::Array(vec!["GET".into()]) {
                return Err(format!("unexpected endpoints in {body}"));
            }
            if endpoints[0]["args"]["context"]["default"] != "view" {
                return Err(format!("missing the context arg in {body}"));
            }
            let schema = body["schema"]
                .as_object()
                .ok_or_else(|| format!("missing the schema in {body:?}"))?;
            if schema["title"] != "post" {
                return Err(format!("unexpected schema title in {schema:?}"));
            }
            if schema["properties"]
                .as_object()
                .map(|props| props.is_empty())
                != Some(false)
            {
                return Err(format!("missing schema properties in {schema:?}"));
            }
            let links = body["_links"]["self"]
                .as_array()
                .ok_or_else(|| format!("missing _links in {body:?}"))?;
            let href = links
                .first()
                .and_then(|link| link["href"].as_str())
                .ok_or_else(|| format!("missing self href in {body}"))?;
            let expected = format!("{HOME}/index.php?rest_route=/wp/v2/podcast");
            if href != expected {
                return Err(format!("expected self href {expected}, got {href}"));
            }
            Ok(())
        },
    );

    checks.finish();
}
