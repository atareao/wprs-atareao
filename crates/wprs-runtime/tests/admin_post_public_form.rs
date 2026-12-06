#![cfg(feature = "sqlite")]
//! End-to-end tests for the public admin-post form endpoint (issue #38, the
//! prerequisite of #30).
//!
//! Every scenario of
//! `openspec/changes/atareao-migration/specs/wprs-sdk-public-form-endpoint/spec.md`
//! that the boot harness can express runs here, against a throwaway SQLite site
//! booted exactly like the front controller and served through
//! `wprs_runtime::admin::serve`.
//!
//! The process-wide `OnceLock`s behind the boot state mean one install per test
//! binary, so every scenario lives inside a single `#[test]`. Each request gets
//! its own [`Ctx`], so hooks and the pending response are request-scoped.
//!
//! Run with `cargo test -p wprs-runtime --features sqlite --test
//! admin_post_public_form`.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use wprs_db::Field;
use wprs_hooks::{Callback, HookContext};
use wprs_php::Value;
use wprs_runtime::Ctx;
use wprs_sdk::{HostRequest, HostResponse, PluginHost};

use common::Site;

const ADMIN_POST: &str = "/wp-admin/admin-post.php";
const FORM_CONTENT_TYPE: &[u8] = b"application/x-www-form-urlencoded";
const SESSION_TOKEN: &[u8] = b"public-form-session-token";
const SESSION_EXPIRATION: i64 = 4_102_444_800;
const EDITOR_ID: u64 = 1;
const EDITOR_LOGIN: &str = "editor";
const EDITOR_PASS: &str = "$P$Bharnesseditor";

/// The response of one `admin-post.php` request, as the front controller sends
/// it.
type Served = Result<Option<wprs_feeds::Response>, String>;

/// Answers a request through the real admin entry point with a prepared
/// request-scoped context.
fn send(
    site: &Site,
    method: &str,
    query: &str,
    body: Option<&str>,
    prepare: impl FnOnce(&mut Ctx),
) -> Served {
    let connection = site
        .boot()
        .database
        .connection()
        .expect("checkout a connection");
    let mut ctx = Ctx::booted(site.boot(), method, connection);
    if let Some(body) = body {
        ctx.rest_body = (body.as_bytes().to_vec(), Some(FORM_CONTENT_TYPE.to_vec()));
    }
    prepare(&mut ctx);
    wprs_runtime::admin::serve(&mut ctx, ADMIN_POST, query)
}

/// The response a well-formed request must produce.
fn served(response: Served) -> wprs_feeds::Response {
    response
        .expect("admin-post.php must be served, not unsupported")
        .expect("admin-post.php must produce a response")
}

/// A response header value, case-insensitively.
fn header<'a>(response: &'a wprs_feeds::Response, name: &str) -> Option<&'a str> {
    response
        .headers
        .iter()
        .find(|(candidate, _)| candidate.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

/// Registers an action callback that queues `response`.
fn add_response(
    ctx: &mut Ctx,
    hook: &str,
    id: &str,
    priority: i64,
    response: HostResponse,
    calls: Arc<AtomicUsize>,
) {
    ctx.hooks().add(
        hook,
        id,
        priority,
        Callback {
            function: Arc::new(move |ctx: &mut Ctx, _args: &[Value]| {
                calls.fetch_add(1, Ordering::SeqCst);
                ctx.host_set_response(response.clone());
                Value::Null
            }),
            accepted_args: 0,
        },
    );
}

fn html(status: u16, body: &str) -> HostResponse {
    HostResponse::Html {
        status,
        body: body.into(),
    }
}

/// Inserts the editor row the auth cookies sign.
fn seed_editor(site: &Site) {
    let database = &site.boot().database;
    let mut connection = database.connection().expect("checkout a connection");
    database
        .insert_row(
            &mut connection,
            "users",
            &[
                ("ID", Field::Int(EDITOR_ID as i64)),
                ("user_login", Field::text(EDITOR_LOGIN)),
                ("user_pass", Field::text(EDITOR_PASS)),
                ("user_nicename", Field::text(EDITOR_LOGIN)),
                ("user_email", Field::text("editor@example.test")),
                ("user_url", Field::text("")),
                ("user_registered", Field::text("2026-01-01 00:00:00")),
                ("user_activation_key", Field::text("")),
                ("user_status", Field::Int(0)),
                ("display_name", Field::text(EDITOR_LOGIN)),
            ],
        )
        .expect("insert the editor row");

    let mut sessions = wprs_php::PhpArray::new();
    sessions.insert(
        wprs_php::Key::from_bytes(wprs_auth::cookie::sha256_hex(SESSION_TOKEN).into_bytes()),
        Value::Int(SESSION_EXPIRATION),
    );
    let sessions =
        wprs_php::encode_stored(&Value::Array(sessions)).expect("serialise the session tokens");
    database
        .insert_row(
            &mut connection,
            "usermeta",
            &[
                ("user_id", Field::Int(EDITOR_ID as i64)),
                ("meta_key", Field::text("session_tokens")),
                ("meta_value", Field::text(sessions)),
            ],
        )
        .expect("insert the session tokens");
}

/// The `wordpress_*` / `wordpress_logged_in_*` cookie pair that logs the editor
/// in.
fn editor_cookies(ctx: &mut Ctx) -> Vec<(Vec<u8>, Vec<u8>)> {
    let account = wprs_auth::cookie::CookieUser {
        id: EDITOR_ID,
        login: EDITOR_LOGIN.as_bytes().to_vec(),
        pass: EDITOR_PASS.as_bytes().to_vec(),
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
    let names = wprs_auth::cookie::CookieNames::new(common::SITE_HOME.as_bytes());
    vec![
        (names.auth.into_bytes(), auth),
        (names.logged_in.into_bytes(), logged_in),
    ]
}

/// Scenarios 1–9 and 12–15 of the spec, plus the admin-post GET parity check.
#[test]
fn admin_post_public_form_endpoint_scenarios() {
    let site = Site::new("admin-post-form", |_, _| {});
    seed_editor(&site);

    // --- Scenario 1: the hook is dispatched and a 200 HTML response wins.
    let calls = Arc::new(AtomicUsize::new(0));
    let response = served(send(&site, "POST", "", Some("action=contacto"), |ctx| {
        add_response(
            ctx,
            "admin_post_nopriv_contacto",
            "contact_reply",
            10,
            html(200, "ok"),
            Arc::clone(&calls),
        );
    }));
    assert_eq!(calls.load(Ordering::SeqCst), 1, "scenario 1: one dispatch");
    assert_eq!(response.status, 200);
    assert_eq!(response.body, b"ok");
    assert_eq!(
        header(&response, "Content-Type"),
        Some("text/html; charset=UTF-8")
    );

    // --- Scenario 2: a 400 response is propagated, no access_denied fallback.
    let response = served(send(&site, "POST", "", Some("action=contacto"), |ctx| {
        add_response(
            ctx,
            "admin_post_nopriv_contacto",
            "contact_reply",
            10,
            html(400, "invalid"),
            Arc::new(AtomicUsize::new(0)),
        );
    }));
    assert_eq!(response.status, 400);
    assert_eq!(response.body, b"invalid");

    // --- Scenario 3: a 403 response is propagated.
    let response = served(send(&site, "POST", "", Some("action=contacto"), |ctx| {
        add_response(
            ctx,
            "admin_post_nopriv_contacto",
            "contact_reply",
            10,
            html(403, "forbidden"),
            Arc::new(AtomicUsize::new(0)),
        );
    }));
    assert_eq!(response.status, 403);
    assert_eq!(response.body, b"forbidden");

    // --- Scenario 4: a 502 binary response carries its own content type.
    let response = served(send(&site, "POST", "", Some("action=contacto"), |ctx| {
        add_response(
            ctx,
            "admin_post_nopriv_contacto",
            "contact_reply",
            10,
            HostResponse::Bytes {
                status: 502,
                content_type: "text/plain".into(),
                body: b"bad gateway".to_vec(),
            },
            Arc::new(AtomicUsize::new(0)),
        );
    }));
    assert_eq!(response.status, 502);
    assert_eq!(header(&response, "Content-Type"), Some("text/plain"));
    assert_eq!(response.body, b"bad gateway");

    // --- Scenario 5: a 303 redirect has a Location and an empty body.
    let response = served(send(&site, "POST", "", Some("action=contacto"), |ctx| {
        add_response(
            ctx,
            "admin_post_nopriv_contacto",
            "contact_reply",
            10,
            HostResponse::Redirect {
                status: 303,
                location: "/gracias/".into(),
            },
            Arc::new(AtomicUsize::new(0)),
        );
    }));
    assert_eq!(response.status, 303);
    assert_eq!(header(&response, "Location"), Some("/gracias/"));
    assert!(response.body.is_empty());

    // --- Scenario 6: no callback and no action keeps the previous 200 empty.
    for method in ["GET", "POST"] {
        let response = served(send(&site, method, "", None, |_| {}));
        assert_eq!(response.status, 200, "scenario 6: {method} empty action");
        assert!(response.body.is_empty(), "scenario 6: {method} empty body");
        assert_eq!(
            header(&response, "Content-Type"),
            Some("text/html; charset=UTF-8")
        );
    }

    // --- Scenario 7: no callback and an unknown action keeps the 400 page.
    let response = served(send(&site, "POST", "", Some("action=desconocida"), |_| {}));
    assert_eq!(response.status, 400, "scenario 7: unknown action");
    assert!(
        String::from_utf8_lossy(&response.body).contains("id=\"error-page\""),
        "scenario 7: the access_denied page"
    );

    // --- Scenario 8: the first valid response wins, later ones are dropped.
    let first_calls = Arc::new(AtomicUsize::new(0));
    let second_calls = Arc::new(AtomicUsize::new(0));
    let response = served(send(&site, "POST", "", Some("action=contacto"), |ctx| {
        add_response(
            ctx,
            "admin_post_nopriv_contacto",
            "first_reply",
            10,
            html(200, "first"),
            Arc::clone(&first_calls),
        );
        add_response(
            ctx,
            "admin_post_nopriv_contacto",
            "second_reply",
            10,
            html(500, "second"),
            Arc::clone(&second_calls),
        );
    }));
    assert_eq!(
        first_calls.load(Ordering::SeqCst),
        1,
        "scenario 8: first runs"
    );
    assert_eq!(
        second_calls.load(Ordering::SeqCst),
        1,
        "scenario 8: second callback runs too"
    );
    assert_eq!(response.status, 200, "scenario 8: first response wins");
    assert_eq!(response.body, b"first", "scenario 8: second is discarded");

    // --- Scenario 9: a callback without a response leaves the fallback.
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let response = served(send(&site, "POST", "", Some("action=contacto"), |ctx| {
        ctx.hooks().add(
            "admin_post_nopriv_contacto",
            "silent_callback",
            10,
            Callback {
                function: Arc::new(move |_ctx: &mut Ctx, _args: &[Value]| {
                    counter.fetch_add(1, Ordering::SeqCst);
                    Value::Null
                }),
                accepted_args: 0,
            },
        );
    }));
    assert_eq!(calls.load(Ordering::SeqCst), 1, "scenario 9: callback runs");
    assert_eq!(response.status, 400, "scenario 9: fallback stays");

    // --- Scenario 12: anonymous requests dispatch the nopriv hook only.
    let nopriv_calls = Arc::new(AtomicUsize::new(0));
    let priv_calls = Arc::new(AtomicUsize::new(0));
    served(send(&site, "POST", "", Some("action=contacto"), |ctx| {
        add_response(
            ctx,
            "admin_post_nopriv_contacto",
            "nopriv_callback",
            10,
            html(200, "anon"),
            Arc::clone(&nopriv_calls),
        );
        add_response(
            ctx,
            "admin_post_contacto",
            "priv_callback",
            10,
            html(200, "user"),
            Arc::clone(&priv_calls),
        );
    }));
    assert_eq!(nopriv_calls.load(Ordering::SeqCst), 1, "scenario 12: anon");
    assert_eq!(priv_calls.load(Ordering::SeqCst), 0, "scenario 12: anon");

    // --- Scenario 12 (authenticated): only the logged-in hook runs.
    let nopriv_calls = Arc::new(AtomicUsize::new(0));
    let priv_calls = Arc::new(AtomicUsize::new(0));
    let response = served(send(&site, "POST", "", Some("action=contacto"), |ctx| {
        ctx.cookies = editor_cookies(ctx);
        add_response(
            ctx,
            "admin_post_nopriv_contacto",
            "nopriv_callback",
            10,
            html(200, "anon"),
            Arc::clone(&nopriv_calls),
        );
        add_response(
            ctx,
            "admin_post_contacto",
            "priv_callback",
            10,
            html(200, "user"),
            Arc::clone(&priv_calls),
        );
    }));
    assert_eq!(priv_calls.load(Ordering::SeqCst), 1, "scenario 12: user");
    assert_eq!(nopriv_calls.load(Ordering::SeqCst), 0, "scenario 12: user");
    assert_eq!(response.status, 200);

    // --- Scenario 13: the callback reads the form request it was sent.
    let seen: Arc<Mutex<Option<HostRequest>>> = Arc::new(Mutex::new(None));
    let captured = Arc::clone(&seen);
    let response = served(send(
        &site,
        "POST",
        "source=query-only",
        Some("action=contacto&name=Ana&email=ana@example.com"),
        |ctx| {
            ctx.hooks().add(
                "admin_post_nopriv_contacto",
                "read_request",
                10,
                Callback {
                    function: Arc::new(move |ctx: &mut Ctx, _args: &[Value]| {
                        let request = ctx.host_request();
                        assert!(request.is_post(), "scenario 13: is_post");
                        assert_eq!(request.post_param("name").as_deref(), Some("Ana"));
                        assert_eq!(request.param("email").as_deref(), Some("ana@example.com"));
                        assert_eq!(request.param("absent"), None);
                        assert_eq!(request.post_param("source"), None);
                        assert_eq!(
                            request.param("source").as_deref(),
                            Some("query-only"),
                            "scenario 13: query fallback"
                        );
                        if let Ok(mut slot) = captured.lock() {
                            *slot = Some(request);
                        }
                        ctx.host_set_response(html(200, "read"));
                        Value::Null
                    }),
                    accepted_args: 0,
                },
            );
        },
    ));
    assert_eq!(response.status, 200);
    assert!(
        seen.lock().map(|slot| slot.is_some()).unwrap_or(false),
        "scenario 13: the callback ran"
    );

    // --- Scenario 14: invalid responses never reach the wire.
    let response = served(send(&site, "POST", "", Some("action=contacto"), |ctx| {
        add_response(
            ctx,
            "admin_post_nopriv_contacto",
            "invalid_status",
            10,
            html(99, "no"),
            Arc::new(AtomicUsize::new(0)),
        );
        add_response(
            ctx,
            "admin_post_nopriv_contacto",
            "invalid_redirect_status",
            20,
            HostResponse::Redirect {
                status: 200,
                location: "/x/".into(),
            },
            Arc::new(AtomicUsize::new(0)),
        );
        add_response(
            ctx,
            "admin_post_nopriv_contacto",
            "empty_location",
            30,
            HostResponse::Redirect {
                status: 303,
                location: String::new(),
            },
            Arc::new(AtomicUsize::new(0)),
        );
    }));
    assert_eq!(response.status, 400, "scenario 14: fallback stays");

    // --- Scenario 15: the other protected hooks keep their guard.
    let response = send(&site, "POST", "", Some("action=contacto"), |ctx| {
        ctx.hooks().add(
            "sanitize_text_field",
            "unexpected_callback",
            10,
            Callback {
                function: Arc::new(|_ctx: &mut Ctx, _args: &[Value]| Value::Null),
                accepted_args: 0,
            },
        );
    });
    let error = match response {
        Err(error) => error,
        Ok(_) => panic!("scenario 15: sanitize_text_field callbacks must stay unsupported"),
    };
    assert!(
        error.contains("sanitize_text_field callbacks"),
        "scenario 15: {error}"
    );

    // --- Scenario 11 (admin-post half): a GET keeps computing the same hook.
    let calls = Arc::new(AtomicUsize::new(0));
    let response = served(send(&site, "GET", "action=contacto", None, |ctx| {
        add_response(
            ctx,
            "admin_post_nopriv_contacto",
            "get_callback",
            10,
            html(200, "get ok"),
            Arc::clone(&calls),
        );
    }));
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "scenario 11: GET dispatches"
    );
    assert_eq!(response.status, 200);
    assert_eq!(response.body, b"get ok");
}
