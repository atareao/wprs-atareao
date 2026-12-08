//! Dynamic meta-cap resolution for the CPTs the plugin registers (issue #52).
//!
//! The legacy site registers every atareao CPT with
//! `'capability_type' => 'post'` and no capabilities argument, so WordPress's
//! `WP_Post_Type::set_props` turns `map_meta_cap` on: `get_post_type_capabilities`
//! still points `edit_post` at the singular base (the literal `edit_post` for
//! `'post'`), but `map_meta_cap()` then resolves it per author and status
//! (`edit_others_posts` + `edit_published_posts`, ...). A previous attempt
//! hardcoded that resolution into `wprs-auth` for types registered with
//! `map_meta_cap = false` and was rejected in review: it widened permissions
//! and diverged from WP trunk. The fix lives in the plugin's registration.
//!
//! These tests pin the dynamic mapping for the four types that used to
//! register `map_meta_cap = false` (`podcast`, `software`, `aplicacion`,
//! `capitulo`): an admin edits and deletes a published podcast, a subscriber
//! is denied editing and reading a private one, and an author cannot edit or
//! delete another author's published podcast but can edit their own. They
//! also check `/wp/v2/types?context=edit` exposes the `map_meta_cap = true`
//! signature (`edit_post` stays the singular literal next to `read`,
//! `edit_published_posts`, ...).
//!
//! `install_plugin_content` fills process-wide `OnceLock`s, so the whole
//! scenario lives in a single `#[test]` (mirrors `dynamic_rest_routes.rs`).
//!
//! Run with `cargo test -p wprs-runtime --features sqlite --test cpt_meta_caps`.

#![cfg(feature = "sqlite")]

mod common;

use common::{
    AUTHOR, NewPost, SUBSCRIBER, Site, User, body_object, expect_error, expect_status, insert_post,
    insert_user, int_field, raw_title, text_field,
};
use wprs_model::post_defs::PostTypeDef;
use wprs_php::Value;
use wprs_runtime::{Ctx, install_plugin_content};
use wprs_sdk::{Plugin, PluginMeta, PluginRegistry};

const PODCAST_ITEM: &[u8] = b"/wp/v2/podcast/42";
/// The published podcast, owned by the admin.
const PODCAST_ID: i64 = 42;
/// A private podcast of the admin, for the `read_private_posts` mapping.
const PRIVATE_PODCAST_ID: i64 = 43;
/// A published podcast owned by the author, for the own-post mapping.
const OWN_PODCAST_ID: i64 = 44;
/// `GET /wp/v2/types/podcast?context=edit` caps of the corrected registration.
const PODCAST_TYPE: &[u8] = b"/wp/v2/types/podcast";

/// An administrator: the capabilities `wp-admin/includes/schema.php` grants to
/// the role, the subset the scenario reads.
const ADMIN: User = User {
    id: 1,
    login: "admin",
    pass: "$P$Bharnessadmin",
};

const ADMIN_CAPS: &[&str] = &[
    "read",
    "edit_posts",
    "edit_others_posts",
    "edit_published_posts",
    "publish_posts",
    "delete_posts",
    "delete_others_posts",
    "delete_published_posts",
    "read_private_posts",
    "upload_files",
    "manage_options",
];

/// The WordPress author role: `edit_published_posts` and
/// `delete_published_posts`, but neither `edit_others_posts` nor
/// `delete_others_posts` — the caps the mapper demands for other authors'
/// published posts.
const AUTHOR_CAPS: &[&str] = &[
    "read",
    "upload_files",
    "edit_posts",
    "edit_published_posts",
    "publish_posts",
    "delete_posts",
    "delete_published_posts",
];

/// The plugin fixture: the four CPTs that used to register
/// `map_meta_cap = false`, with the corrected registration —
/// `capability_type ("post", "posts")` and `map_meta_cap = true`, like the
/// fixed `atareao-functionality`.
struct MetaCapsPlugin;

impl Plugin<Ctx> for MetaCapsPlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta::new("meta-caps", "Meta Caps", "1.0.0")
    }

    fn load(&self, _cx: &mut Ctx) {}

    fn post_types(&self) -> Vec<PostTypeDef> {
        ["podcast", "software", "aplicacion", "capitulo"]
            .into_iter()
            .map(|name| {
                let mut def = PostTypeDef::new(name).expect("a valid post type key");
                def.capability_type = ("post".to_owned(), "posts".to_owned());
                def.map_meta_cap = true;
                def.rest_base = Some(name.to_owned());
                def
            })
            .collect()
    }
}

/// `current_user_can($cap, $id)` for the seeded user.
fn can(site: &Site, user: u64, cap: &[u8], post: i64) -> bool {
    let connection = site
        .boot()
        .database
        .connection()
        .expect("checkout a connection");
    let mut ctx = Ctx::booted(site.boot(), "GET", connection);
    ctx.current_user = user;
    wprs_auth::capabilities::current_user_can(&mut ctx, cap, &[Value::Int(post)])
        .expect("map the meta capability")
}

/// A capability property of the `capabilities` object the edit context of
/// `/wp/v2/types` exposes.
fn type_cap(body: &serde_json::Value, name: &str) -> Result<String, String> {
    body["capabilities"][name]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| {
            format!(
                "capabilities.{name} missing or not a string in {}",
                serde_json::to_string(body).unwrap_or_default()
            )
        })
}

/// Scenario label -> failed checks, so a failed run lists every gap.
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
            "{} meta-cap scenario check(s) failed:\n{}",
            self.failures.len(),
            self.failures.join("\n")
        );
    }
}

#[test]
fn cpts_with_map_meta_cap_resolve_meta_caps_dynamically() {
    let mut registry = PluginRegistry::new();
    registry
        .register(std::sync::Arc::new(MetaCapsPlugin))
        .expect("register the meta caps plugin");
    install_plugin_content(&registry).expect("install the plugin content");

    let site = Site::new("cpt-meta-caps", |database, connection| {
        insert_user(database, connection, ADMIN, ADMIN_CAPS);
        insert_user(database, connection, AUTHOR, AUTHOR_CAPS);
        insert_user(database, connection, SUBSCRIBER, &["read"]);
        insert_post(
            database,
            connection,
            &NewPost::published(PODCAST_ID, "episodio final", "podcast"),
        );
        // The admin's podcasts of the types that used to break, plus a
        // private one for the `read_private_posts` mapping.
        for post in [
            NewPost::published(45, "un software", "software"),
            NewPost::published(46, "una aplicacion", "aplicacion"),
            NewPost::published(47, "un capitulo", "capitulo"),
            NewPost {
                id: PRIVATE_PODCAST_ID,
                title: "episodio privado",
                post_type: "podcast",
                status: "private",
                author: i64::try_from(ADMIN.id).expect("admin id fits i64"),
            },
        ] {
            insert_post(database, connection, &post);
        }
        // The author's own published podcast: the mapper must allow the
        // author's edit and delete through `edit_published_posts` and
        // `delete_published_posts`.
        insert_post(
            database,
            connection,
            &NewPost {
                id: OWN_PODCAST_ID,
                title: "episodio del author",
                post_type: "podcast",
                status: "publish",
                author: i64::try_from(AUTHOR.id).expect("author id fits i64"),
            },
        );
    });

    let mut checks = Checks::new();

    // R1: the meta caps resolve per author and status, the WP way.
    checks.scenario("R1 current_user_can");
    for (name, id) in [
        ("podcast", PODCAST_ID),
        ("software", 45),
        ("aplicacion", 46),
        ("capitulo", 47),
    ] {
        checks.check(
            &format!("admin current_user_can('edit_post', {name}) is true"),
            || {
                if can(&site, ADMIN.id, b"edit_post", id) {
                    Ok(())
                } else {
                    Err(format!(
                        "the admin is denied edit_post on a published {name}"
                    ))
                }
            },
        );
        checks.check(
            &format!("admin current_user_can('delete_post', {name}) is true"),
            || {
                if can(&site, ADMIN.id, b"delete_post", id) {
                    Ok(())
                } else {
                    Err(format!(
                        "the admin is denied delete_post on a published {name}"
                    ))
                }
            },
        );
    }
    checks.check(
        "subscriber current_user_can('edit_post', 42) is false",
        || {
            if can(&site, SUBSCRIBER.id, b"edit_post", PODCAST_ID) {
                return Err("a subscriber passes edit_post on a published podcast".to_owned());
            }
            Ok(())
        },
    );
    checks.check(
        "subscriber current_user_can('delete_post', 42) is false",
        || {
            if can(&site, SUBSCRIBER.id, b"delete_post", PODCAST_ID) {
                return Err("a subscriber passes delete_post on a published podcast".to_owned());
            }
            Ok(())
        },
    );
    checks.check(
        "subscriber current_user_can('read_post', 43 private) is false",
        || {
            if can(&site, SUBSCRIBER.id, b"read_post", PRIVATE_PODCAST_ID) {
                return Err("a subscriber reads a private podcast of another author".to_owned());
            }
            Ok(())
        },
    );
    checks.check(
        "subscriber current_user_can('read_post', 42) is true",
        || {
            // `read_post` of a published post resolves to `read`, which the
            // subscriber holds.
            if can(&site, SUBSCRIBER.id, b"read_post", PODCAST_ID) {
                Ok(())
            } else {
                Err("a subscriber is denied read_post on a published podcast".to_owned())
            }
        },
    );
    checks.check(
        "author current_user_can('edit_post', 42 other) is false",
        || {
            if can(&site, AUTHOR.id, b"edit_post", PODCAST_ID) {
                return Err("an author edits a published podcast of another author".to_owned());
            }
            Ok(())
        },
    );
    checks.check(
        "author current_user_can('delete_post', 42 other) is false",
        || {
            if can(&site, AUTHOR.id, b"delete_post", PODCAST_ID) {
                return Err("an author deletes a published podcast of another author".to_owned());
            }
            Ok(())
        },
    );
    checks.check(
        "author current_user_can('edit_post', 44 own) is true",
        || {
            if can(&site, AUTHOR.id, b"edit_post", OWN_PODCAST_ID) {
                Ok(())
            } else {
                Err("an author is denied edit_post on their own published podcast".to_owned())
            }
        },
    );
    checks.check(
        "author current_user_can('delete_post', 44 own) is true",
        || {
            if can(&site, AUTHOR.id, b"delete_post", OWN_PODCAST_ID) {
                Ok(())
            } else {
                Err("an author is denied delete_post on their own published podcast".to_owned())
            }
        },
    );
    checks.check(
        "admin current_user_can('read_post', 43 private) is true",
        || {
            if can(&site, ADMIN.id, b"read_post", PRIVATE_PODCAST_ID) {
                Ok(())
            } else {
                Err("the admin is denied read_post on a private podcast".to_owned())
            }
        },
    );

    // R2: the REST write paths of the type honour the resolved caps.
    // The DELETE of podcast 42 runs last: it trashes it.
    checks.scenario("R2 REST writes");
    checks.check(
        "PATCH /wp/v2/podcast/42 as admin returns 200 and applies",
        || {
            let reply = site.request(
                "PATCH",
                PODCAST_ITEM,
                b"",
                Some(br#"{"title":"episodio final (editado)"}"#),
                Some(ADMIN),
            );
            expect_status(&reply, 200)?;
            let body = body_object(&reply)?;
            if int_field(&body, "id")? != PODCAST_ID {
                return Err(format!("unexpected id in {body}"));
            }
            if raw_title(&body)? != "episodio final (editado)" {
                return Err(format!("the title was not updated in {body}"));
            }
            Ok(())
        },
    );
    checks.check("PATCH /wp/v2/podcast/42 as subscriber returns 403", || {
        expect_error(
            &site.request(
                "PATCH",
                PODCAST_ITEM,
                b"",
                Some(br#"{"title":"x"}"#),
                Some(SUBSCRIBER),
            ),
            403,
            "rest_cannot_edit",
        )
    });
    checks.check(
        "PATCH /wp/v2/podcast/42 as author (other) returns 403",
        || {
            expect_error(
                &site.request(
                    "PATCH",
                    PODCAST_ITEM,
                    b"",
                    Some(br#"{"title":"x"}"#),
                    Some(AUTHOR),
                ),
                403,
                "rest_cannot_edit",
            )
        },
    );
    checks.check(
        "PATCH /wp/v2/podcast/44 as author (own) returns 200",
        || {
            let reply = site.request(
                "PATCH",
                b"/wp/v2/podcast/44",
                b"",
                Some(br#"{"title":"episodio del author (editado)"}"#),
                Some(AUTHOR),
            );
            expect_status(&reply, 200)?;
            if raw_title(&body_object(&reply)?)? != "episodio del author (editado)" {
                return Err("the author's title was not updated".to_owned());
            }
            Ok(())
        },
    );
    checks.check(
        "DELETE /wp/v2/podcast/44 as author (own) returns 200",
        || {
            let reply = site.request("DELETE", b"/wp/v2/podcast/44", b"", None, Some(AUTHOR));
            expect_status(&reply, 200)?;
            if text_field(&body_object(&reply)?, "status")? != "trash" {
                return Err("the author's own podcast was not trashed".to_owned());
            }
            Ok(())
        },
    );
    checks.check(
        "DELETE /wp/v2/podcast/42 as author (other) returns 403",
        || {
            expect_error(
                &site.request("DELETE", PODCAST_ITEM, b"", None, Some(AUTHOR)),
                403,
                "rest_cannot_delete",
            )
        },
    );
    checks.check("DELETE /wp/v2/podcast/42 as subscriber returns 403", || {
        expect_error(
            &site.request("DELETE", PODCAST_ITEM, b"", None, Some(SUBSCRIBER)),
            403,
            "rest_cannot_delete",
        )
    });
    checks.check("DELETE /wp/v2/podcast/42 as admin returns 200", || {
        let reply = site.request("DELETE", PODCAST_ITEM, b"", None, Some(ADMIN));
        expect_status(&reply, 200)?;
        let body = body_object(&reply)?;
        if int_field(&body, "id")? != PODCAST_ID {
            return Err(format!("unexpected id in {body}"));
        }
        if text_field(&body, "status")? != "trash" {
            return Err(format!("the podcast was not trashed in {body}"));
        }
        Ok(())
    });

    // R3: `/wp/v2/types?context=edit` exposes the `map_meta_cap = true`
    // signature: the singular-based literal `edit_post` stays (WP never
    // remaps it to the plural primitives), next to the caps that only exist
    // for a mapped type.
    checks.scenario("R3 /wp/v2/types caps");
    checks.check(
        "GET /wp/v2/types/podcast?context=edit as admin returns 200",
        || {
            let reply = site.request("GET", PODCAST_TYPE, b"context=edit", None, Some(ADMIN));
            expect_status(&reply, 200)?;
            let body = body_object(&reply)?;
            // The literal of the singular base: get_post_type_capabilities
            // points the meta caps at it unconditionally.
            for (name, expected) in [
                ("edit_post", "edit_post"),
                ("read_post", "read_post"),
                ("delete_post", "delete_post"),
                ("edit_posts", "edit_posts"),
                ("create_posts", "edit_posts"),
            ] {
                let value = type_cap(&body, name)?;
                if value != expected {
                    return Err(format!(
                        "capabilities.{name} is {value:?}, not {expected:?}"
                    ));
                }
            }
            // The extended caps only a mapped type carries.
            for name in [
                "read",
                "edit_others_posts",
                "edit_published_posts",
                "delete_published_posts",
                "edit_private_posts",
            ] {
                type_cap(&body, name)?;
            }
            Ok(())
        },
    );

    checks.finish();
}
