//! Shared harness for the REST integration tests.
//!
//! Each test binary boots a throwaway SQLite site and answers requests through
//! `wprs_rest::serve`, exactly like the front controller does for
//! `rest_api_loaded`. The process-wide `OnceLock`s behind the content registry
//! and the compiled route table mean one install (and in practice one boot) per
//! test binary, so every test file keeps its scenario inside a single `#[test]`.
//!
//! The site is SQLite-backed, so the tests need the `sqlite` feature of the
//! `wprs-db` driver; without it `DatabaseConfig::sqlite` does not exist and the
//! binary would fail to build. Run them with, for example:
//!
//! ```text
//! cargo test -p wprs-runtime --features sqlite --test dynamic_rest_routes
//! ```
//!
//! `Ctx::booted` starts every request without a current user, like a fresh
//! front-controller request. Seeded users log in through the real cookie pair
//! plus the `wp_rest` nonce, because `wprs_rest::serve` rejects a user that was
//! set before REST authentication.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use wprs_db::{DB_VERSION, Field, WPRS_DB_VERSION};

/// `siteurl`/`home` of the throwaway site.
pub const SITE_HOME: &str = "https://example.test";

/// The REST session token shared by every seeded user.
const SESSION_TOKEN: &[u8] = b"rest-harness-session-token";
/// A session expiration far enough ahead for any boot-time clock (2100-01-01).
const SESSION_EXPIRATION: i64 = 4_102_444_800;

/// A seeded user and the password hash its auth cookies sign.
#[derive(Clone, Copy)]
pub struct User {
    pub id: u64,
    pub login: &'static str,
    pub pass: &'static str,
}

/// The editor used for authenticated reads and for the write scenarios.
pub const EDITOR: User = User {
    id: 1,
    login: "editor",
    pass: "$P$Bharnesseditor",
};

/// An authenticated user that holds `edit_posts` but no capability of a CPT
/// registered with its own `capability_type`.
pub const AUTHOR: User = User {
    id: 3,
    login: "author",
    pass: "$P$Bharnessauthor",
};

/// An authenticated user that holds `read` and nothing else.
pub const SUBSCRIBER: User = User {
    id: 2,
    login: "subscriber",
    pass: "$P$Bharnessreader",
};

/// A collection or item route answer as the front controller would send it.
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    /// The body decoded as JSON.
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|error| {
            panic!(
                "body is not JSON ({error}): {}",
                String::from_utf8_lossy(&self.body)
            )
        })
    }

    /// The body as text.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// A header value, or `None` when the header is absent.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(candidate, _)| candidate.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// A header that the scenario requires, with a helpful failure message.
    pub fn expect_header(&self, name: &str) -> String {
        self.header(name)
            .unwrap_or_else(|| panic!("missing {name} header; headers: {:?}", self.headers))
            .to_owned()
    }

    /// `X-WP-Total` as an integer.
    pub fn total(&self) -> i64 {
        self.expect_header("X-WP-Total")
            .parse()
            .expect("X-WP-Total is an integer")
    }

    /// `X-WP-TotalPages` as an integer.
    pub fn total_pages(&self) -> i64 {
        self.expect_header("X-WP-TotalPages")
            .parse()
            .expect("X-WP-TotalPages is an integer")
    }

    /// The body of an error response: `(code, message, data.status)`.
    pub fn error(&self) -> (String, String, u16) {
        let body = self.json();
        (
            body["code"].as_str().expect("error code").to_owned(),
            body["message"].as_str().expect("error message").to_owned(),
            u16::try_from(body["data"]["status"].as_u64().expect("error status"))
                .expect("status fits u16"),
        )
    }
}

/// A booted throwaway site.
pub struct Site {
    boot: Arc<wprs_runtime::Boot>,
    /// Kept so the directory lives as long as the site; never read.
    _dir: PathBuf,
}

impl Drop for Site {
    /// Removes the throwaway directory once the site is gone; best effort, a
    /// failure never fails the test.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self._dir);
    }
}

impl Site {
    /// The booted site state, for tests that answer entry points other than
    /// the REST controllers.
    pub fn boot(&self) -> &Arc<wprs_runtime::Boot> {
        &self.boot
    }

    /// Creates the site database (`seed` runs inside the schema install, so the
    /// tables exist), writes the configuration and boots the runtime.
    pub fn new(
        label: &str,
        seed: impl FnOnce(&wprs_db::Database, &mut wprs_db::Connection),
    ) -> Self {
        let dir = temp_dir(label);
        let db_path = dir.join("site.sqlite");
        let database_config =
            wprs_db::DatabaseConfig::sqlite(db_path.to_string_lossy().into_owned());
        wprs_db::Database::initialize_fresh(&database_config, |database, mut connection| {
            let mut result = Ok(());
            for (name, value) in BASE_OPTIONS {
                if let Err(error) = database.insert_option_row(
                    &mut connection,
                    name.as_bytes(),
                    value.as_bytes(),
                    b"on",
                ) {
                    result = Err(error);
                    break;
                }
            }
            if result.is_ok() {
                seed(&database, &mut connection);
            }
            (connection, result)
        })
        .expect("install the throwaway site schema");

        let config_path = dir.join("wprs.toml");
        std::fs::write(&config_path, config_toml(&db_path)).expect("write wprs.toml");
        let asset_root = dir.join("assets");
        std::fs::create_dir_all(&asset_root).expect("create the asset root");
        let boot = wprs_runtime::boot(&config_path, &asset_root, 1).expect("boot the runtime");
        Self { boot, _dir: dir }
    }

    /// Answers `METHOD route?query` through `wprs_rest::serve`.
    ///
    /// `user` logs the request in with the seeded session cookie pair plus the
    /// `wp_rest` nonce `rest_cookie_check_errors` demands; `None` sends an
    /// anonymous request.
    pub fn request(
        &self,
        method: &str,
        route: &[u8],
        query: &[u8],
        body: Option<&[u8]>,
        user: Option<User>,
    ) -> Reply {
        let connection = self
            .boot
            .database
            .connection()
            .expect("checkout a connection");
        let mut ctx = wprs_runtime::Ctx::booted(&self.boot, method, connection);
        let mut get = wprs_php::functions::parse_str(query).expect("parse the query string");
        if let Some(user) = user {
            ctx.cookies = login_cookies(&mut ctx, user);
            let nonce = wprs_auth::cookie::wp_create_nonce(
                &mut ctx,
                &wprs_php::Value::String(b"wp_rest".to_vec()),
                user.id,
                SESSION_TOKEN,
            )
            .expect("create the wp_rest nonce");
            get.insert(
                wprs_php::Key::from_bytes(b"_wpnonce".to_vec()),
                wprs_php::Value::String(nonce),
            );
        }
        if let Some(body) = body {
            ctx.rest_body = (body.to_vec(), Some(b"application/json".to_vec()));
        }
        let response = wprs_rest::serve(&mut ctx, &wprs_php::Value::String(route.to_vec()), &get)
            .unwrap_or_else(|error| {
                panic!(
                    "{method} {} must be served, not unsupported: {error:?}",
                    String::from_utf8_lossy(route)
                )
            });
        Reply {
            status: response.status,
            headers: response.headers,
            body: response.body,
        }
    }
}

/// A deterministic SQLite path under the shared `wprs-tests` temporary
/// directory, removed again when the [`Site`] is dropped.
fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    let dir = std::env::temp_dir()
        .join("wprs-tests")
        .join(format!("wprs-rest-{label}-{}-{nanos}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the temporary directory");
    dir
}

/// The options a real installation carries: the schema markers, the site
/// identity, the bundled theme and the timezone the write paths read.
const BASE_OPTIONS: &[(&str, &str)] = &[
    ("wprs_db_version", WPRS_DB_VERSION),
    ("db_version", DB_VERSION),
    ("siteurl", SITE_HOME),
    ("home", SITE_HOME),
    ("blogname", "Rest Harness"),
    ("blogdescription", "Just another WPRS site"),
    ("blog_charset", "UTF-8"),
    ("html_type", "text/html"),
    ("permalink_structure", ""),
    ("template", "twentytwentyfive"),
    ("stylesheet", "twentytwentyfive"),
    ("timezone_string", ""),
    ("gmt_offset", "0"),
    ("date_format", "F j, Y"),
    ("time_format", "g:i a"),
    ("start_of_week", "1"),
    ("posts_per_page", "10"),
    ("posts_per_rss", "10"),
    ("default_comment_status", "closed"),
    ("default_ping_status", "closed"),
    ("blog_public", "1"),
    ("show_on_front", "posts"),
    ("uploads_use_yearmonth_folders", "1"),
    ("active_plugins", "a:0:{}"),
];

/// `wprs.toml` with the mandatory cookie secrets.
fn config_toml(db_path: &Path) -> String {
    format!(
        r#"[database]
path = {path:?}

[wordpress]
AUTH_KEY = "harness-auth-key"
SECURE_AUTH_KEY = "harness-secure-auth-key"
LOGGED_IN_KEY = "harness-logged-in-key"
NONCE_KEY = "harness-nonce-key"
AUTH_SALT = "harness-auth-salt"
SECURE_AUTH_SALT = "harness-secure-auth-salt"
LOGGED_IN_SALT = "harness-logged-in-salt"
NONCE_SALT = "harness-nonce-salt"
"#,
        path = db_path.to_string_lossy(),
    )
}

/// The `wordpress_*` / `wordpress_logged_in_*` cookie pair that logs `user` in.
fn login_cookies(ctx: &mut wprs_runtime::Ctx, user: User) -> Vec<(Vec<u8>, Vec<u8>)> {
    let account = wprs_auth::cookie::CookieUser {
        id: user.id,
        login: user.login.as_bytes().to_vec(),
        pass: user.pass.as_bytes().to_vec(),
    };
    let auth = wprs_auth::cookie::wp_generate_auth_cookie(
        ctx,
        &account,
        SESSION_EXPIRATION,
        "auth",
        SESSION_TOKEN,
    )
    .expect("generate the auth cookie");
    let logged_in = wprs_auth::cookie::wp_generate_auth_cookie(
        ctx,
        &account,
        SESSION_EXPIRATION,
        "logged_in",
        SESSION_TOKEN,
    )
    .expect("generate the logged-in cookie");
    let names = wprs_auth::cookie::CookieNames::new(SITE_HOME.as_bytes());
    vec![
        (names.auth.into_bytes(), auth),
        (names.logged_in.into_bytes(), logged_in),
    ]
}

/// A row of the `posts` table as the REST controllers read it.
pub struct NewPost<'a> {
    pub id: i64,
    pub title: &'a str,
    pub post_type: &'a str,
    pub status: &'a str,
    pub author: i64,
}

impl NewPost<'_> {
    /// A published row of `post_type` owned by `author`.
    pub fn published(id: i64, title: &'static str, post_type: &'static str) -> Self {
        Self {
            id,
            title,
            post_type,
            status: "publish",
            author: i64::try_from(EDITOR.id).expect("editor id fits i64"),
        }
    }
}

/// Inserts a post row (the REST controllers only read what WordPress stores).
pub fn insert_post(
    database: &wprs_db::Database,
    connection: &mut wprs_db::Connection,
    post: &NewPost<'_>,
) {
    let id = post.id;
    database
        .insert_row(
            connection,
            "posts",
            &[
                ("ID", Field::Int(id)),
                ("post_author", Field::Int(post.author)),
                ("post_date", Field::text("2026-01-01 00:00:00")),
                ("post_date_gmt", Field::text("2026-01-01 00:00:00")),
                (
                    "post_content",
                    Field::text(format!("body of {}", post.title)),
                ),
                ("post_title", Field::text(post.title)),
                ("post_excerpt", Field::text("")),
                ("post_status", Field::text(post.status)),
                ("comment_status", Field::text("closed")),
                ("ping_status", Field::text("closed")),
                ("post_password", Field::text("")),
                (
                    "post_name",
                    Field::text(post.title.to_lowercase().replace(' ', "-")),
                ),
                ("to_ping", Field::text("")),
                ("pinged", Field::text("")),
                ("post_modified", Field::text("2026-01-01 00:00:00")),
                ("post_modified_gmt", Field::text("2026-01-01 00:00:00")),
                ("post_content_filtered", Field::text("")),
                ("post_parent", Field::Int(0)),
                ("guid", Field::text(format!("{SITE_HOME}/?p={id}"))),
                ("menu_order", Field::Int(0)),
                ("post_type", Field::text(post.post_type)),
                ("post_mime_type", Field::text("")),
                ("comment_count", Field::Int(0)),
            ],
        )
        .expect("insert a post row");
}

/// Inserts a user with the given capabilities and one valid session.
pub fn insert_user(
    database: &wprs_db::Database,
    connection: &mut wprs_db::Connection,
    user: User,
    capabilities: &[&str],
) {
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
        .expect("insert a user row");

    let mut meta = wprs_php::PhpArray::new();
    for capability in capabilities {
        meta.insert(
            wprs_php::Key::from_bytes(capability.as_bytes().to_vec()),
            wprs_php::Value::Bool(true),
        );
    }
    let caps = wprs_php::encode_stored(&wprs_php::Value::Array(meta)).expect("serialise caps");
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
        wprs_php::Key::from_bytes(wprs_auth::cookie::sha256_hex(SESSION_TOKEN).into_bytes()),
        wprs_php::Value::Int(SESSION_EXPIRATION),
    );
    let sessions =
        wprs_php::encode_stored(&wprs_php::Value::Array(sessions)).expect("serialise sessions");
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

/// Inserts a term and its `term_taxonomy` row.
pub fn insert_term(
    database: &wprs_db::Database,
    connection: &mut wprs_db::Connection,
    term_id: i64,
    taxonomy: &str,
    name: &str,
    parent: i64,
) {
    database
        .insert_row(
            connection,
            "terms",
            &[
                ("term_id", Field::Int(term_id)),
                ("name", Field::text(name)),
                ("slug", Field::text(name.to_lowercase().replace(' ', "-"))),
                ("term_group", Field::Int(0)),
            ],
        )
        .expect("insert a term row");
    database
        .insert_row(
            connection,
            "term_taxonomy",
            &[
                ("term_taxonomy_id", Field::Int(term_id)),
                ("term_id", Field::Int(term_id)),
                ("taxonomy", Field::text(taxonomy)),
                ("description", Field::text("")),
                ("parent", Field::Int(parent)),
                ("count", Field::Int(0)),
            ],
        )
        .expect("insert a term_taxonomy row");
}

pub fn expect_status(reply: &Reply, expected: u16) -> Result<(), String> {
    if reply.status == expected {
        return Ok(());
    }
    Err(format!(
        "expected status {expected}, got {} with body {}",
        reply.status,
        reply.text()
    ))
}

pub fn expect_header(reply: &Reply, name: &str, expected: &str) -> Result<(), String> {
    let actual = reply
        .header(name)
        .ok_or_else(|| format!("missing {name} header; headers: {:?}", reply.headers))?;
    if actual == expected {
        return Ok(());
    }
    Err(format!("expected {name}: {expected:?}, got {actual:?}"))
}

pub fn expect_error(reply: &Reply, status: u16, code: &str) -> Result<(), String> {
    expect_status(reply, status)?;
    let (actual_code, message, data_status) = reply.error();
    if actual_code != code {
        return Err(format!(
            "expected error code {code:?}, got {actual_code:?} ({message})"
        ));
    }
    if data_status != status {
        return Err(format!(
            "expected data.status {status}, got {data_status} in {}",
            reply.text()
        ));
    }
    Ok(())
}

pub fn body_json(reply: &Reply) -> Result<Value, String> {
    serde_json::from_slice(&reply.body).map_err(|error| {
        format!(
            "body is not JSON ({error}): {}",
            String::from_utf8_lossy(&reply.body)
        )
    })
}

pub fn body_array(reply: &Reply) -> Result<Vec<Value>, String> {
    match body_json(reply)? {
        Value::Array(items) => Ok(items),
        other => Err(format!("expected a JSON list, got {other}")),
    }
}

pub fn body_object(reply: &Reply) -> Result<Value, String> {
    let json = body_json(reply)?;
    if json.is_object() {
        Ok(json)
    } else {
        Err(format!("expected a JSON object, got {json}"))
    }
}

/// The raw title of an edit-context object.
pub fn raw_title(value: &Value) -> Result<&str, String> {
    value
        .get("title")
        .and_then(|title| title.get("raw"))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing title.raw in {value}"))
}

pub fn text_field<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing string field {key:?} in {value}"))
}

pub fn int_field(value: &Value, key: &str) -> Result<i64, String> {
    value
        .get(key)
        .and_then(Value::as_i64)
        .ok_or_else(|| format!("missing integer field {key:?} in {value}"))
}

/// `_links.<rel>[0].href`, as the controllers emit it.
pub fn link_href<'a>(value: &'a Value, rel: &str) -> Result<&'a str, String> {
    value
        .get("_links")
        .and_then(|links| links.get(rel))
        .and_then(|entries| entries.get(0))
        .and_then(|entry| entry.get("href"))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing _links.{rel}[0].href in {value}"))
}

/// The `wp:items` href an index entry announces, or `None` when it does not.
pub fn items_href(index: &Value, name: &str) -> Result<Option<String>, String> {
    let entry = index
        .get(name)
        .ok_or_else(|| format!("{name} is missing from the index: {index}"))?;
    let Some(items) = entry.get("_links").and_then(|links| links.get("wp:items")) else {
        return Ok(None);
    };
    let href = items
        .get(0)
        .and_then(|item| item.get("href"))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("malformed wp:items for {name}: {items}"))?;
    Ok(Some(href.to_owned()))
}

pub fn expect_items(index: &Value, name: &str, expected: Option<&str>) -> Result<(), String> {
    let actual = items_href(index, name)?;
    match (actual.as_deref(), expected) {
        (Some(actual), Some(expected)) if actual == expected => Ok(()),
        (None, None) => Ok(()),
        (actual, expected) => Err(format!(
            "wp:items for {name}: expected {expected:?}, got {actual:?}"
        )),
    }
}

pub fn expect_same_body(dynamic: &Reply, builtin: &Reply) -> Result<(), String> {
    let dynamic_body = body_json(dynamic)?;
    let builtin_body = body_json(builtin)?;
    if dynamic_body == builtin_body {
        return Ok(());
    }
    Err(format!(
        "error body differs from posts: dynamic {dynamic_body} vs builtin {builtin_body}"
    ))
}
