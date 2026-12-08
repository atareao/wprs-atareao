//! The posts trash pipeline, end to end (issue #56).
//!
//! One scenario per row of
//! `openspec/changes/posts-trash-pipeline/specs/posts/spec.md`, served through
//! the real entry points: the admin actions through
//! `wprs_runtime::admin::serve` (post.php with the cookie pair and the
//! `{action}-post_<id>` nonce) and the REST deletes through `wprs_rest::serve`
//! (the cookie pair plus the `wp_rest` nonce), against a throwaway SQLite site.
//!
//! | #   | scenario                                                              |
//! |-----|-----------------------------------------------------------------------|
//! | 1.1 | admin trash with `delete_post` and a nonce → 302, trash, saved status |
//! | 1.2 | admin trash without `delete_post` → 403, the post is untouched        |
//! | 1.3 | REST `DELETE /wp/v2/posts/<id>` → trash                               |
//! | 1.4 | REST `DELETE ?force=true` from the trash removes post, meta, comments and revisions |
//! | 1.5 | REST `DELETE ?force=true` from publish deletes outright, as trunk: `wp_delete_post( $id, true )` |
//! | 1.6 | admin untrash restores the previous status; REST refuses the trashed post with 410 and restores through `PUT status=` |
//! | 1.7 | a permanent delete fires `before_delete_post` and `delete_post` for the post and each revision |
//! | 1.8 | untrash to publish recounts the post's terms (trash counted them down) |
//! | 1.9 | a `wp_untrash_post_status` callback answering draft restores the post as a draft |
//! | 1.10 | a `wp_untrash_post_status` callback answering another status is refused and the post stays |
//! | 1.11 | untrash without a saved `_wp_trash_meta_status` restores the default draft |
//! | 1.12 | a corrupted `_wp_trash_meta_status` falls back to draft instead of being written raw |
//!
//! Scenarios 1.8-1.12 pin the review round of the change (the trunk parity
//! gaps the reviewer reported); 1.1-1.7 are the spec rows above.
//!
//! Written test-first (TDD): 1.5, 1.6 and 1.7 pinned behaviour the
//! implementation still owed when the file landed, and the GREEN step ported
//! it; the rest are the regression guard. Scenario 1.6's REST part follows
//! WP trunk — `delete_item` answers a DELETE on a trashed post with 410
//! `rest_already_trashed`, so the restore is covered through the canonical
//! REST write (see `openspec/changes/posts-trash-pipeline/tasks.md`). The Checks pattern
//! (mirrors `cpt_meta_caps.rs`) reports every failing scenario in one run.
//!
//! Run with `cargo test -p wprs-runtime --features sqlite --test posts_trash_pipeline`.

#![cfg(feature = "sqlite")]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{NewPost, Site, User, insert_post, text_field};
use wprs_db::{Connection, Database, Field};
use wprs_hooks::{Callback, HookContext};
use wprs_php::{Key, Value};
use wprs_query::QueryContext as _;
use wprs_runtime::Ctx;

/// post.php, the admin screen the trash and untrash actions come through.
const POST_PHP: &str = "/wp-admin/post.php";
/// The session token every seeded user holds; cookies and nonces sign it.
const SESSION_TOKEN: &[u8] = b"trash-pipeline-session-token";
/// A session expiration far ahead of any test clock (2100-01-01).
const SESSION_EXPIRATION: i64 = 4_102_444_800;
/// The table prefix of the throwaway site (the install default).
const PREFIX: &str = "wp_";

/// The editor: every capability the pipeline demands of a deleter.
const EDITOR: User = User {
    id: 1,
    login: "editor",
    pass: "$P$Bharnesseditor",
};
/// A user with `read` only, denied the admin trash.
const SUBSCRIBER: User = User {
    id: 2,
    login: "subscriber",
    pass: "$P$Bharnessreader",
};

/// The capabilities `wp-admin/includes/schema.php` grants the editor role.
const EDITOR_CAPS: &[&str] = &[
    "read",
    "edit_posts",
    "edit_published_posts",
    "edit_others_posts",
    "publish_posts",
    "delete_posts",
    "delete_published_posts",
    "delete_others_posts",
    "upload_files",
];

/// Seeds `user` with `capabilities` and one valid session under
/// [`SESSION_TOKEN`], the token the cookies and nonces of this file sign.
fn seed_user(database: &Database, connection: &mut Connection, user: User, capabilities: &[&str]) {
    database
        .insert_row(
            connection,
            "users",
            &[
                (
                    "ID",
                    Field::Int(i64::try_from(user.id).expect("user id fits i64")),
                ),
                ("user_login", Field::text(user.login)),
                ("user_pass", Field::text(user.pass)),
                ("user_nicename", Field::text(user.login)),
                (
                    "user_email",
                    Field::text(format!("{}@example.test", user.login)),
                ),
                ("user_url", Field::text("")),
                ("user_registered", Field::text("2026-01-01 00:00:00")),
                ("user_activation_key", Field::text("")),
                ("user_status", Field::Int(0)),
                ("display_name", Field::text(user.login)),
            ],
        )
        .expect("insert the user row");
    let mut meta = wprs_php::PhpArray::new();
    for capability in capabilities {
        meta.insert(
            Key::from_bytes(capability.as_bytes().to_vec()),
            Value::Bool(true),
        );
    }
    let caps = wprs_php::encode_stored(&Value::Array(meta)).expect("serialise the caps");
    database
        .insert_row(
            connection,
            "usermeta",
            &[
                (
                    "user_id",
                    Field::Int(i64::try_from(user.id).expect("user id fits i64")),
                ),
                ("meta_key", Field::text("wp_capabilities")),
                ("meta_value", Field::text(caps)),
            ],
        )
        .expect("insert the capabilities meta");
    let mut sessions = wprs_php::PhpArray::new();
    sessions.insert(
        Key::from_bytes(wprs_auth::cookie::sha256_hex(SESSION_TOKEN).into_bytes()),
        Value::Int(SESSION_EXPIRATION),
    );
    let sessions =
        wprs_php::encode_stored(&Value::Array(sessions)).expect("serialise the sessions");
    database
        .insert_row(
            connection,
            "usermeta",
            &[
                (
                    "user_id",
                    Field::Int(i64::try_from(user.id).expect("user id fits i64")),
                ),
                ("meta_key", Field::text("session_tokens")),
                ("meta_value", Field::text(sessions)),
            ],
        )
        .expect("insert the session tokens meta");
}

/// Inserts one postmeta row.
fn insert_meta(
    database: &Database,
    connection: &mut Connection,
    post_id: i64,
    key: &str,
    value: &str,
) {
    database
        .insert_row(
            connection,
            "postmeta",
            &[
                ("post_id", Field::Int(post_id)),
                ("meta_key", Field::text(key)),
                ("meta_value", Field::text(value)),
            ],
        )
        .expect("insert the post meta");
}

/// Inserts one approved comment on the post.
fn insert_comment(database: &Database, connection: &mut Connection, post_id: i64) {
    database
        .insert_row(
            connection,
            "comments",
            &[
                ("comment_post_ID", Field::Int(post_id)),
                ("comment_author_IP", Field::text("")),
                ("comment_author", Field::text("commenter")),
                ("comment_author_email", Field::text("")),
                ("comment_author_url", Field::text("")),
                ("comment_date", Field::text("2026-01-01 00:00:00")),
                ("comment_date_gmt", Field::text("2026-01-01 00:00:00")),
                ("comment_content", Field::text("hello")),
                ("comment_karma", Field::Int(0)),
                ("comment_approved", Field::text("1")),
                ("comment_agent", Field::text("")),
                ("comment_type", Field::text("comment")),
                ("comment_parent", Field::Int(0)),
                ("user_id", Field::Int(0)),
            ],
        )
        .expect("insert the comment");
}

/// Inserts one `inherit` revision whose parent is the post.
fn insert_revision(database: &Database, connection: &mut Connection, id: i64, parent: i64) {
    database
        .insert_row(
            connection,
            "posts",
            &[
                ("ID", Field::Int(id)),
                ("post_author", Field::Int(1)),
                ("post_date", Field::text("2026-01-01 00:00:00")),
                ("post_date_gmt", Field::text("2026-01-01 00:00:00")),
                ("post_content", Field::text("revision of the pipeline post")),
                ("post_title", Field::text("")),
                ("post_excerpt", Field::text("")),
                ("post_status", Field::text("inherit")),
                ("comment_status", Field::text("closed")),
                ("ping_status", Field::text("closed")),
                ("post_password", Field::text("")),
                ("post_name", Field::text(format!("{parent}-revision-v1"))),
                ("to_ping", Field::text("")),
                ("pinged", Field::text("")),
                ("post_modified", Field::text("2026-01-01 00:00:00")),
                ("post_modified_gmt", Field::text("2026-01-01 00:00:00")),
                ("post_content_filtered", Field::text("")),
                ("post_parent", Field::Int(parent)),
                ("guid", Field::text("")),
                ("menu_order", Field::Int(0)),
                ("post_type", Field::text("revision")),
                ("post_mime_type", Field::text("")),
                ("comment_count", Field::Int(0)),
            ],
        )
        .expect("insert the revision");
}

/// Inserts one term with its `term_taxonomy` row, `count` included.
fn insert_term(
    database: &Database,
    connection: &mut Connection,
    term_id: i64,
    tt_id: i64,
    taxonomy: &str,
    name: &str,
    count: i64,
) {
    database
        .insert_row(
            connection,
            "terms",
            &[
                ("term_id", Field::Int(term_id)),
                ("name", Field::text(name)),
                ("slug", Field::text(name)),
                ("term_group", Field::Int(0)),
            ],
        )
        .expect("insert the term");
    database
        .insert_row(
            connection,
            "term_taxonomy",
            &[
                ("term_taxonomy_id", Field::Int(tt_id)),
                ("term_id", Field::Int(term_id)),
                ("taxonomy", Field::text(taxonomy)),
                ("description", Field::text("")),
                ("parent", Field::Int(0)),
                ("count", Field::Int(count)),
            ],
        )
        .expect("insert the term taxonomy");
}

/// Attaches one post to one term taxonomy row.
fn insert_relationship(database: &Database, connection: &mut Connection, post_id: i64, tt_id: i64) {
    database
        .insert_row(
            connection,
            "term_relationships",
            &[
                ("object_id", Field::Int(post_id)),
                ("term_taxonomy_id", Field::Int(tt_id)),
                ("term_order", Field::Int(0)),
            ],
        )
        .expect("insert the term relationship");
}

/// Seeds the users and the eight posts the scenarios move through the pipeline.
fn seed(database: &Database, connection: &mut Connection) {
    seed_user(database, connection, EDITOR, EDITOR_CAPS);
    seed_user(database, connection, SUBSCRIBER, &["read"]);
    // 41: the admin trash target (1.1). 42: the REST DELETE target (1.3).
    // 43: in the trash with a revision, a comment and meta — the permanent
    //     delete target (1.4). 44 and 45: in the trash with the previous
    //     status saved — the admin and REST restore targets (1.6). 46: in the
    //     trash with a revision — the hooked permanent delete (1.7). 47:
    //     published with a revision, a comment and meta — the force-delete
    //     target (1.5). 48: published, the subscriber's denied trash (1.2).
    //     49: published with a category and a tag — the trash/untrash term
    //     recount (1.8). 50-53: in the trash for the restore-status checks:
    //     50 and 51 with the previous status saved (the wp_untrash_post_status
    //     overrides, 1.9 and 1.10), 52 without the meta (1.11) and 53 with a
    //     corrupted one (1.12).
    for (id, status) in [
        (41, "publish"),
        (42, "publish"),
        (43, "trash"),
        (44, "trash"),
        (45, "trash"),
        (46, "trash"),
        (47, "publish"),
        (48, "publish"),
        (49, "publish"),
        (50, "trash"),
        (51, "trash"),
        (52, "trash"),
        (53, "trash"),
    ] {
        insert_post(
            database,
            connection,
            &NewPost {
                id,
                title: "Pipeline",
                post_type: "post",
                status,
                author: 1,
            },
        );
    }
    // The previous statuses the restore scenarios must return to.
    for id in [44, 45] {
        insert_meta(database, connection, id, "_wp_trash_meta_status", "publish");
    }
    for id in [50, 51] {
        insert_meta(database, connection, id, "_wp_trash_meta_status", "publish");
    }
    // A corrupted previous status: the restore must fall back to draft.
    insert_meta(database, connection, 53, "_wp_trash_meta_status", "bogus");
    // The terms of 49: one category and one tag, each counting the post while
    // it is published (the trash recount must drop it, the untrash restore it).
    insert_term(
        database,
        connection,
        10,
        10,
        "category",
        "Pipeline category",
        1,
    );
    insert_term(database, connection, 11, 11, "post_tag", "pipeline-tag", 1);
    insert_relationship(database, connection, 49, 10);
    insert_relationship(database, connection, 49, 11);
    // The rows a permanent delete must take with it (1.4, 1.5 and 1.7); the
    // meta rows go with the unhooked targets (43 and 47).
    insert_revision(database, connection, 143, 43);
    insert_revision(database, connection, 146, 46);
    insert_revision(database, connection, 147, 47);
    insert_comment(database, connection, 43);
    insert_comment(database, connection, 46);
    insert_comment(database, connection, 47);
    insert_meta(database, connection, 43, "pipeline_key", "pipeline_value");
    insert_meta(database, connection, 47, "pipeline_key", "pipeline_value");
}

/// An action counter whose callback a scenario registers on a request
/// context; the count survives into the check that reads it.
struct HookCount(Arc<AtomicUsize>);

impl HookCount {
    fn new() -> Self {
        Self(Arc::default())
    }

    /// Registers the callback on `hook` of this request's context.
    fn register(&self, ctx: &mut Ctx, hook: &str) {
        let counter = Arc::clone(&self.0);
        ctx.hooks().add(
            hook,
            hook,
            10,
            Callback {
                function: Arc::new(move |_ctx: &mut Ctx, _args: &[Value]| {
                    counter.fetch_add(1, Ordering::SeqCst);
                    Value::Null
                }),
                accepted_args: 0,
            },
        );
    }

    fn fired(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

/// Registers a filter on `hook` that always answers `value`, whatever it
/// receives (the `wp_untrash_post_status` overrides of scenarios 1.9 and 1.10).
fn static_filter(ctx: &mut Ctx, hook: &str, value: &[u8]) {
    let value = value.to_vec();
    ctx.hooks().add(
        hook,
        hook,
        10,
        Callback {
            function: Arc::new(move |_ctx: &mut Ctx, _args: &[Value]| Value::String(value.clone())),
            accepted_args: 2,
        },
    );
}

/// The response of one post.php request, flattened for the checks.
struct AdminReply {
    status: u16,
    location: Option<String>,
    body: String,
}

/// Serves `post.php?post=<id>&action=<action>&_wpnonce=…` as `user`; the
/// cookies and the nonce come from the seeded session, `prepare` registers
/// hooks before the request runs.
fn admin_serve(
    site: &Site,
    id: i64,
    action: &str,
    user: User,
    prepare: impl FnOnce(&mut Ctx),
) -> Result<AdminReply, String> {
    let connection = site
        .boot()
        .database
        .connection()
        .expect("checkout a connection");
    let mut ctx = Ctx::booted(site.boot(), "GET", connection);
    let account = wprs_auth::cookie::CookieUser {
        id: user.id,
        login: user.login.as_bytes().to_vec(),
        pass: user.pass.as_bytes().to_vec(),
    };
    let auth = wprs_auth::cookie::wp_generate_auth_cookie(
        &mut ctx,
        &account,
        SESSION_EXPIRATION,
        "auth",
        SESSION_TOKEN,
    )
    .map_err(|error| format!("auth cookie: {error:?}"))?;
    let logged_in = wprs_auth::cookie::wp_generate_auth_cookie(
        &mut ctx,
        &account,
        SESSION_EXPIRATION,
        "logged_in",
        SESSION_TOKEN,
    )
    .map_err(|error| format!("logged-in cookie: {error:?}"))?;
    let names = wprs_auth::cookie::CookieNames::new(common::SITE_HOME.as_bytes());
    ctx.cookies = vec![
        (names.auth.into_bytes(), auth),
        (names.logged_in.into_bytes(), logged_in),
    ];
    let nonce = wprs_auth::cookie::wp_create_nonce(
        &mut ctx,
        &Value::String(format!("{action}-post_{id}").into_bytes()),
        user.id,
        SESSION_TOKEN,
    )
    .map_err(|error| format!("nonce: {error:?}"))?;
    let query = format!(
        "post={id}&action={action}&_wpnonce={}",
        String::from_utf8_lossy(&nonce)
    );
    prepare(&mut ctx);
    match wprs_runtime::admin::serve(&mut ctx, POST_PHP, &query) {
        Ok(Some(response)) => Ok(AdminReply {
            status: response.status,
            location: response
                .headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("location"))
                .map(|(_, value)| value.clone()),
            body: String::from_utf8_lossy(&response.body).into_owned(),
        }),
        Ok(None) => Err("post.php produced no response".to_owned()),
        Err(error) => Err(format!("post.php refused the request: {error}")),
    }
}

/// A REST reply as `(status, body)`; a refused serve becomes `(0, "ERR …")`
/// so the checks report it instead of panicking mid-scenario.
fn rest(
    site: &Site,
    method: &str,
    route: &str,
    query: &str,
    user: Option<User>,
    prepare: impl FnOnce(&mut Ctx),
) -> (u16, String) {
    let connection = site
        .boot()
        .database
        .connection()
        .expect("checkout a connection");
    let mut ctx = Ctx::booted(site.boot(), method, connection);
    let mut get = wprs_php::functions::parse_str(query.as_bytes()).expect("parse the query string");
    if let Some(user) = user {
        let account = wprs_auth::cookie::CookieUser {
            id: user.id,
            login: user.login.as_bytes().to_vec(),
            pass: user.pass.as_bytes().to_vec(),
        };
        let auth = wprs_auth::cookie::wp_generate_auth_cookie(
            &mut ctx,
            &account,
            SESSION_EXPIRATION,
            "auth",
            SESSION_TOKEN,
        )
        .expect("generate the auth cookie");
        let logged_in = wprs_auth::cookie::wp_generate_auth_cookie(
            &mut ctx,
            &account,
            SESSION_EXPIRATION,
            "logged_in",
            SESSION_TOKEN,
        )
        .expect("generate the logged-in cookie");
        let names = wprs_auth::cookie::CookieNames::new(common::SITE_HOME.as_bytes());
        ctx.cookies = vec![
            (names.auth.into_bytes(), auth),
            (names.logged_in.into_bytes(), logged_in),
        ];
        let nonce = wprs_auth::cookie::wp_create_nonce(
            &mut ctx,
            &Value::String(b"wp_rest".to_vec()),
            user.id,
            SESSION_TOKEN,
        )
        .expect("create the wp_rest nonce");
        get.insert(Key::from_bytes(b"_wpnonce".to_vec()), Value::String(nonce));
    }
    prepare(&mut ctx);
    match wprs_rest::serve(&mut ctx, &Value::String(route.as_bytes().to_vec()), &get) {
        Ok(response) => (
            response.status,
            String::from_utf8_lossy(&response.body).into_owned(),
        ),
        Err(error) => (0, format!("ERR {error:?}")),
    }
}

/// The `post_status` of the post, or `None` once its row is gone.
fn post_status(site: &Site, id: i64) -> Option<String> {
    let connection = site
        .boot()
        .database
        .connection()
        .expect("checkout a connection");
    let mut ctx = Ctx::booted(site.boot(), "GET", connection);
    ctx.query_column(&format!(
        "SELECT post_status FROM {PREFIX}posts WHERE ID = {id}"
    ))
    .ok()?
    .into_iter()
    .next()
    .map(|value| String::from_utf8_lossy(&value).into_owned())
}

/// Every `meta_value` of `key` on the post, in insertion order.
fn meta_values(site: &Site, id: i64, key: &str) -> Vec<String> {
    let connection = site
        .boot()
        .database
        .connection()
        .expect("checkout a connection");
    let mut ctx = Ctx::booted(site.boot(), "GET", connection);
    ctx.query_column(&format!(
        "SELECT meta_value FROM {PREFIX}postmeta WHERE post_id = {id} AND meta_key = '{key}'"
    ))
    .unwrap_or_default()
    .into_iter()
    .map(|value| String::from_utf8_lossy(&value).into_owned())
    .collect()
}

/// The first column of the first row of `sql` as an integer, 0 when absent.
fn count(site: &Site, sql: &str) -> i64 {
    let connection = site
        .boot()
        .database
        .connection()
        .expect("checkout a connection");
    let mut ctx = Ctx::booted(site.boot(), "GET", connection);
    ctx.query_column(sql)
        .unwrap_or_default()
        .into_iter()
        .next()
        .map(|value| Value::String(value).to_int())
        .unwrap_or(0)
}

/// The rows a permanent delete must take with it: `(what, sql)` pairs.
fn rows_of(id: i64) -> [(&'static str, String); 4] {
    [
        (
            "post",
            format!("SELECT COUNT(*) FROM {PREFIX}posts WHERE ID = {id}"),
        ),
        (
            "postmeta",
            format!("SELECT COUNT(*) FROM {PREFIX}postmeta WHERE post_id = {id}"),
        ),
        (
            "comments",
            format!("SELECT COUNT(*) FROM {PREFIX}comments WHERE comment_post_ID = {id}"),
        ),
        (
            "revisions",
            format!(
                "SELECT COUNT(*) FROM {PREFIX}posts WHERE post_parent = {id} AND post_type = 'revision'"
            ),
        ),
    ]
}

/// The reply body decoded as JSON.
fn json(body: &str) -> Result<serde_json::Value, String> {
    serde_json::from_str(body).map_err(|error| format!("the body is not JSON ({error}): {body}"))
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
            "{} trash pipeline scenario check(s) failed:\n{}",
            self.failures.len(),
            self.failures.join("\n")
        );
    }
}

#[test]
fn trash_pipeline_scenarios_match_the_spec() {
    let site = Site::new("posts-trash-pipeline", seed);
    let mut checks = Checks::new();

    // 1.1: post.php?action=trash with `delete_post` and a valid nonce moves
    // the post to the trash, saves the previous status for the restore and
    // fires wp_trash_post before and trashed_post after the update.
    checks.scenario("1.1 admin trash with permission");
    checks.check(
        "trash redirects with trashed=1&ids=41, stores the trash and the previous status",
        || {
            let wp_trash_post = HookCount::new();
            let trashed_post = HookCount::new();
            let reply = admin_serve(&site, 41, "trash", EDITOR, |ctx| {
                wp_trash_post.register(ctx, "wp_trash_post");
                trashed_post.register(ctx, "trashed_post");
            })?;
            if reply.status != 302 {
                return Err(format!(
                    "expected 302, got {} with body {}",
                    reply.status, reply.body
                ));
            }
            let location = reply
                .location
                .as_deref()
                .ok_or("missing the Location header")?;
            for fragment in ["trashed=1", "ids=41"] {
                if !location.contains(fragment) {
                    return Err(format!("Location lacks {fragment:?}: {location}"));
                }
            }
            let status = post_status(&site, 41);
            if status.as_deref() != Some("trash") {
                return Err(format!("post 41 is {status:?}, not trash"));
            }
            let previous = meta_values(&site, 41, "_wp_trash_meta_status");
            if previous != vec!["publish".to_owned()] {
                return Err(format!("the saved previous status is {previous:?}"));
            }
            if meta_values(&site, 41, "_wp_trash_meta_time").is_empty() {
                return Err("the trash time meta is missing".to_owned());
            }
            for (hook, counter) in [
                ("wp_trash_post", &wp_trash_post),
                ("trashed_post", &trashed_post),
            ] {
                if counter.fired() != 1 {
                    return Err(format!("{hook} fired {} times", counter.fired()));
                }
            }
            Ok(())
        },
    );

    // 1.2: without `delete_post` the trash is refused with the 403-equivalent
    // and the post keeps its status.
    checks.scenario("1.2 admin trash without permission");
    checks.check(
        "trash as a subscriber is refused and leaves the post alone",
        || {
            let reply = admin_serve(&site, 48, "trash", SUBSCRIBER, |_| {})?;
            if reply.status != 403 {
                return Err(format!(
                    "expected 403, got {} with body {}",
                    reply.status, reply.body
                ));
            }
            let status = post_status(&site, 48);
            if status.as_deref() != Some("publish") {
                return Err(format!(
                    "post 48 is {status:?}, the trash must not have touched it"
                ));
            }
            Ok(())
        },
    );

    // 1.3: REST DELETE /wp/v2/posts/<id> without force puts the post in the
    // trash and the reply reflects the new status.
    checks.scenario("1.3 REST DELETE trashes");
    checks.check(
        "DELETE /wp/v2/posts/42 replies trash and stores trash",
        || {
            let (status, body) = rest(&site, "DELETE", "/wp/v2/posts/42", "", Some(EDITOR), |_| {});
            if status != 200 {
                return Err(format!("expected 200, got {status}: {body}"));
            }
            let body = json(&body)?;
            if text_field(&body, "status")? != "trash" {
                return Err(format!("the reply is not a trashed post: {body}"));
            }
            let stored = post_status(&site, 42);
            if stored.as_deref() != Some("trash") {
                return Err(format!("post 42 is {stored:?}, not trash"));
            }
            Ok(())
        },
    );

    // 1.4: from the trash, force=true removes the post with its meta,
    // comments and revisions, and replies deleted:true with the previous
    // state.
    checks.scenario("1.4 REST force delete from the trash");
    checks.check(
        "DELETE /wp/v2/posts/43?force=true removes every row and replies deleted:true",
        || {
            let (status, body) = rest(
                &site,
                "DELETE",
                "/wp/v2/posts/43",
                "force=true",
                Some(EDITOR),
                |_| {},
            );
            if status != 200 {
                return Err(format!("expected 200, got {status}: {body}"));
            }
            let body = json(&body)?;
            if body.get("deleted").and_then(serde_json::Value::as_bool) != Some(true) {
                return Err(format!("deleted is not true in {body}"));
            }
            let previous = body
                .get("previous")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            if text_field(&previous, "status")? != "trash" {
                return Err(format!(
                    "the previous state is not a trashed post: {previous}"
                ));
            }
            for (what, sql) in rows_of(43) {
                let actual = count(&site, &sql);
                if actual != 0 {
                    return Err(format!("{what}: expected 0 rows, got {actual}"));
                }
            }
            Ok(())
        },
    );

    // 1.5: from publish, force=true deletes outright, as trunk's delete_item:
    // wp_delete_post( $id, true ) runs from any status, so a published post
    // goes the way a trashed one does — every row with it.
    checks.scenario("1.5 REST force delete from publish");
    checks.check(
        "DELETE /wp/v2/posts/47?force=true removes every row and replies deleted:true",
        || {
            let (status, body) = rest(
                &site,
                "DELETE",
                "/wp/v2/posts/47",
                "force=true",
                Some(EDITOR),
                |_| {},
            );
            if status != 200 {
                return Err(format!("expected 200, got {status}: {body}"));
            }
            let body = json(&body)?;
            if body.get("deleted").and_then(serde_json::Value::as_bool) != Some(true) {
                return Err(format!("deleted is not true in {body}"));
            }
            let previous = body
                .get("previous")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            if text_field(&previous, "status")? != "publish" {
                return Err(format!(
                    "the previous state is not a published post: {previous}"
                ));
            }
            for (what, sql) in rows_of(47) {
                let actual = count(&site, &sql);
                if actual != 0 {
                    return Err(format!("{what}: expected 0 rows, got {actual}"));
                }
            }
            Ok(())
        },
    );

    // 1.6: untrash through post.php?action=untrash returns the post to its
    // saved previous status and fires untrashed_post.
    checks.scenario("1.6 admin untrash restores the previous status");
    checks.check("untrash of 44 redirects and restores publish", || {
        let untrashed_post = HookCount::new();
        let reply = admin_serve(&site, 44, "untrash", EDITOR, |ctx| {
            untrashed_post.register(ctx, "untrashed_post");
        })?;
        if reply.status != 302 {
            return Err(format!(
                "expected 302, got {} with body {}",
                reply.status, reply.body
            ));
        }
        let location = reply
            .location
            .as_deref()
            .ok_or("missing the Location header")?;
        for fragment in ["untrashed=1", "ids=44"] {
            if !location.contains(fragment) {
                return Err(format!("Location lacks {fragment:?}: {location}"));
            }
        }
        let status = post_status(&site, 44);
        if status.as_deref() != Some("publish") {
            return Err(format!(
                "post 44 is {status:?}, not its saved previous status publish"
            ));
        }
        if untrashed_post.fired() != 1 {
            return Err(format!(
                "untrashed_post fired {} times",
                untrashed_post.fired()
            ));
        }
        Ok(())
    });

    // 1.6: and through REST the trashed post answers the DELETE with WP
    // trunk's 410 rest_already_trashed (delete_item refuses before any
    // untrash); the restore goes through the canonical REST write instead —
    // a PUT carrying the restored status, the call the block editor's
    // restore makes through saveEntityRecord.
    checks.scenario("1.6 REST DELETE on a trashed post is refused; PUT restores");
    checks.check(
        "DELETE /wp/v2/posts/45 replies 410 rest_already_trashed, PUT status=publish restores",
        || {
            let (status, body) = rest(&site, "DELETE", "/wp/v2/posts/45", "", Some(EDITOR), |_| {});
            if status != 410 {
                return Err(format!("expected 410, got {status}: {body}"));
            }
            let body = json(&body)?;
            if text_field(&body, "code")? != "rest_already_trashed" {
                return Err(format!("the refusal is not rest_already_trashed: {body}"));
            }
            if post_status(&site, 45).as_deref() != Some("trash") {
                return Err("the refused DELETE moved post 45 out of the trash".to_owned());
            }
            let (status, body) = rest(
                &site,
                "PUT",
                "/wp/v2/posts/45",
                "status=publish",
                Some(EDITOR),
                |_| {},
            );
            if status != 200 {
                return Err(format!("expected 200, got {status}: {body}"));
            }
            let body = json(&body)?;
            if text_field(&body, "status")? != "publish" {
                return Err(format!("the reply is not the restored post: {body}"));
            }
            if post_status(&site, 45).as_deref() != Some("publish") {
                return Err("the PUT left post 45 in the trash".to_owned());
            }
            Ok(())
        },
    );

    // 1.7: the permanent delete of a trashed post with a revision fires
    // before_delete_post before and delete_post on the way out, and the rows
    // still go.
    checks.scenario("1.7 hooks on the permanent delete");
    checks.check(
        "DELETE /wp/v2/posts/46?force=true fires before_delete_post and delete_post and removes the rows",
        || {
            let before_delete_post = HookCount::new();
            let delete_post = HookCount::new();
            let (status, body) = rest(
                &site,
                "DELETE",
                "/wp/v2/posts/46",
                "force=true",
                Some(EDITOR),
                |ctx| {
                    before_delete_post.register(ctx, "before_delete_post");
                    delete_post.register(ctx, "delete_post");
                },
            );
            if status != 200 {
                return Err(format!("expected 200, got {status}: {body}"));
            }
            let body = json(&body)?;
            if body.get("deleted").and_then(serde_json::Value::as_bool) != Some(true) {
                return Err(format!("deleted is not true in {body}"));
            }
            if before_delete_post.fired() != 2 {
                return Err(format!(
                    "before_delete_post fired {} times, expected 2 (the revision and the post)",
                    before_delete_post.fired()
                ));
            }
            if delete_post.fired() != 2 {
                return Err(format!(
                    "delete_post fired {} times, expected 2 (the revision and the post)",
                    delete_post.fired()
                ));
            }
            for (what, sql) in rows_of(46) {
                let actual = count(&site, &sql);
                if actual != 0 {
                    return Err(format!("{what}: expected 0 rows, got {actual}"));
                }
            }
            Ok(())
        },
    );

    // 1.8: the trash counts the post's terms down (it leaves publish, the
    // trunk recount on transition_post_status) and the untrash back to
    // publish must count them up again — trunk goes through wp_insert_post →
    // wp_transition_post_status, so a restored post counts for its terms.
    checks.scenario("1.8 untrash to publish recounts the terms");
    checks.check(
        "trash then untrash of 49 restores the category and the tag counts",
        || {
            let reply = admin_serve(&site, 49, "trash", EDITOR, |_| {})?;
            if reply.status != 302 {
                return Err(format!(
                    "the trash answered {} with body {}",
                    reply.status, reply.body
                ));
            }
            for tt_id in [10, 11] {
                let counted = count(
                    &site,
                    &format!(
                        "SELECT count FROM {PREFIX}term_taxonomy WHERE term_taxonomy_id = {tt_id}"
                    ),
                );
                if counted != 0 {
                    return Err(format!(
                        "in the trash term taxonomy {tt_id} still counts {counted}, expected 0"
                    ));
                }
            }
            let reply = admin_serve(&site, 49, "untrash", EDITOR, |_| {})?;
            if reply.status != 302 {
                return Err(format!(
                    "the untrash answered {} with body {}",
                    reply.status, reply.body
                ));
            }
            if post_status(&site, 49).as_deref() != Some("publish") {
                return Err(format!(
                    "post 49 is {:?}, not publish",
                    post_status(&site, 49)
                ));
            }
            for (tt_id, what) in [(10, "category"), (11, "tag")] {
                let counted = count(
                    &site,
                    &format!(
                        "SELECT count FROM {PREFIX}term_taxonomy WHERE term_taxonomy_id = {tt_id}"
                    ),
                );
                if counted != 1 {
                    return Err(format!(
                        "the restored post is missing from the {what} count: {counted}, expected 1"
                    ));
                }
            }
            Ok(())
        },
    );

    // 1.9: a wp_untrash_post_status callback may answer draft (the value a
    // trunk-style callback returns): the restore must land as a draft even
    // when the saved previous status is publish.
    checks.scenario("1.9 wp_untrash_post_status callback restores as draft");
    checks.check(
        "untrash of 50 with a callback answering draft lands as draft",
        || {
            let reply = admin_serve(&site, 50, "untrash", EDITOR, |ctx| {
                static_filter(ctx, "wp_untrash_post_status", b"draft");
            })?;
            if reply.status != 302 {
                return Err(format!(
                    "expected 302, got {} with body {}",
                    reply.status, reply.body
                ));
            }
            if post_status(&site, 50).as_deref() != Some("draft") {
                return Err(format!(
                    "post 50 is {:?}, not the draft the callback chose",
                    post_status(&site, 50)
                ));
            }
            Ok(())
        },
    );

    // 1.10: a wp_untrash_post_status callback answering anything else than
    // the previous status or draft is refused and the post stays in the
    // trash.
    checks.scenario("1.10 wp_untrash_post_status callback outside draft");
    checks.check(
        "untrash of 51 with a callback answering future is refused and the post stays",
        || {
            let refused = admin_serve(&site, 51, "untrash", EDITOR, |ctx| {
                static_filter(ctx, "wp_untrash_post_status", b"future");
            });
            match refused {
                Err(message) => {
                    if !message.contains("not implemented") {
                        return Err(format!("expected the unsupported refusal, got: {message}"));
                    }
                }
                Ok(reply) => {
                    return Err(format!(
                        "expected a refusal, got {} with body {}",
                        reply.status, reply.body
                    ));
                }
            }
            if post_status(&site, 51).as_deref() != Some("trash") {
                return Err("the refused untrash moved post 51 out of the trash".to_owned());
            }
            Ok(())
        },
    );

    // 1.11: without a saved _wp_trash_meta_status the restore takes the
    // default draft.
    checks.scenario("1.11 untrash without a saved previous status");
    checks.check(
        "untrash of 52 without _wp_trash_meta_status lands as draft",
        || {
            let reply = admin_serve(&site, 52, "untrash", EDITOR, |_| {})?;
            if reply.status != 302 {
                return Err(format!(
                    "expected 302, got {} with body {}",
                    reply.status, reply.body
                ));
            }
            if post_status(&site, 52).as_deref() != Some("draft") {
                return Err(format!(
                    "post 52 is {:?}, not the default draft",
                    post_status(&site, 52)
                ));
            }
            Ok(())
        },
    );

    // 1.12: a corrupted _wp_trash_meta_status must not be written raw:
    // wp_insert_post (the trunk restore path) falls back to draft.
    checks.scenario("1.12 untrash with a corrupted saved status");
    checks.check(
        "untrash of 53 with a corrupted _wp_trash_meta_status lands as draft",
        || {
            let reply = admin_serve(&site, 53, "untrash", EDITOR, |_| {})?;
            if reply.status != 302 {
                return Err(format!(
                    "expected 302, got {} with body {}",
                    reply.status, reply.body
                ));
            }
            if post_status(&site, 53).as_deref() != Some("draft") {
                return Err(format!(
                    "post 53 is {:?}, the corrupted previous status must fall back to draft",
                    post_status(&site, 53)
                ));
            }
            Ok(())
        },
    );

    checks.finish();
}
