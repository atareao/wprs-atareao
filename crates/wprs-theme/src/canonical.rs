//! wp_redirect() for the URL redirect_canonical (redirect.rs) chose.
use crate::ThemeError;
use wprs_feeds::Response;
use wprs_hooks::apply_filters;
use wprs_php::Value;
use wprs_query::wp_query::WpQuery;

fn text(value: &[u8]) -> Value {
    Value::String(value.to_vec())
}
fn string(value: Value) -> Result<Vec<u8>, ThemeError> {
    match value {
        Value::String(s) => Ok(s),
        Value::Bool(false) | Value::Null => Ok(Vec::new()),
        _ => Err(ThemeError::Unsupported(
            "canonical filter string coercion".into(),
        )),
    }
}
/// wp_redirect() with status 301 after redirect_canonical chose `target`.
pub fn redirect_response<C: crate::ThemeContext>(
    ctx: &mut C,
    main: &WpQuery,
    target: &[u8],
) -> Result<Option<Response>, ThemeError> {
    redirect_response_with_status(ctx, Some(main), target, 301)
}

/// The default HTML `Content-Type` header (`blog_charset` / `html_type`).
fn html_content_type<C: crate::ThemeContext>(ctx: &mut C) -> Result<(String, String), ThemeError> {
    let charset = string(wprs_options::get(ctx, "blog_charset", None)?)?;
    let mime = string(wprs_options::get(ctx, "html_type", None)?)?;
    Ok((
        "Content-Type".into(),
        format!(
            "{}; charset={}",
            String::from_utf8_lossy(&mime),
            String::from_utf8_lossy(&charset)
        ),
    ))
}

/// wp_redirect() with `status`, for a redirect a plugin requested.
///
/// `main: None` skips the header logic tied to the main query (feed
/// Content-Type, 404/login no-cache headers) and sends the default HTML
/// Content-Type. An input `status` outside `300..=399` is a no-op (`Ok(None)`)
/// so the request continues. A Location the sanitizer would rewrite (an unsafe
/// URL supplied by the request itself, e.g. with CR/LF or a space) is dropped
/// and the request continues. A `wp_redirect` or `wp_redirect_status` filter
/// that yields a different Location or an unusable status is refused.
pub fn redirect_response_with_status<C: crate::ThemeContext>(
    ctx: &mut C,
    main: Option<&WpQuery>,
    target: &[u8],
    status: u16,
) -> Result<Option<Response>, ThemeError> {
    if !(300..=399).contains(&status) {
        return Ok(None);
    }
    let location = string(apply_filters(
        ctx,
        "wp_redirect",
        text(target),
        &[Value::Int(i64::from(status))],
    ))?;
    let status = apply_filters(
        ctx,
        "wp_redirect_status",
        Value::Int(i64::from(status)),
        &[text(&location)],
    )
    .to_int();
    // R4: a filter that rewrites the Location is not supported.
    if location != target {
        return Err(ThemeError::Unsupported(
            "filtered redirect sanitization/status".into(),
        ));
    }
    if location.is_empty() || location == b"0" {
        return Ok(None);
    }
    // An unsafe Location from the request is dropped, not an error: the request
    // continues instead of turning the whole response into a 500.
    if location.iter().any(|b| matches!(b, b'\r' | b'\n' | 0))
        || !sanitize_redirect_keeps(&location)
    {
        return Ok(None);
    }
    if !(300..400).contains(&status) {
        return Err(ThemeError::Unsupported(
            "filtered redirect sanitization/status".into(),
        ));
    }
    let mut headers: Vec<(String, String)> = match main {
        Some(main) => {
            // WP::send_headers ran before template_redirect: a feed request
            // already carries the feed Content-Type, Last-Modified and ETag.
            let mut headers: Vec<(String, String)> =
                match wprs_feeds::rss2::send_headers_feed(ctx, &main.vars)
                    .map_err(|error| ThemeError::Unsupported(error.to_string()))?
                {
                    Some(feed_headers) => feed_headers,
                    None => vec![html_content_type(ctx)?],
                };
            // WP::send_headers ran before template_redirect: nocache for the
            // 404s WP::handle_404 sent, for logged-in viewers and for a
            // singular post that has a password.
            let protected_singular = main.flags.is_singular
                && !main.flags.is_404
                && main.posts.first().is_some_and(|post| {
                    !wprs_feeds::content::field(post, "post_password").is_empty()
                });
            if ctx.theme_state().sent_404 || ctx.current_user_id() != 0 || protected_singular {
                headers.push(("Expires".into(), "Wed, 11 Jan 1984 05:00:00 GMT".into()));
                headers.push((
                    "Cache-Control".into(),
                    "no-cache, must-revalidate, max-age=0, no-store, private".into(),
                ));
            }
            headers
        }
        None => vec![html_content_type(ctx)?],
    };
    headers.push((
        "Location".into(),
        String::from_utf8_lossy(&location).into_owned(),
    ));
    if let Value::String(by) = apply_filters(
        ctx,
        "x_redirect_by",
        text(b"WordPress"),
        &[Value::Int(status), text(&location)],
    ) {
        headers.push((
            "X-Redirect-By".into(),
            String::from_utf8_lossy(&by).into_owned(),
        ));
    }
    Ok(Some(Response {
        status: status as u16,
        headers,
        body: Vec::new(),
    }))
}

/// Whether pluggable.php::wp_sanitize_redirect returns `location` unchanged:
/// no spaces or UTF-8 to encode, nothing outside
/// `[a-z0-9-~+_.?#=&;,/:%!*\[\]()@]` (case-insensitive), and no %0D/%0A.
fn sanitize_redirect_keeps(location: &[u8]) -> bool {
    location.iter().all(|b| {
        b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'-' | b'~'
                    | b'+'
                    | b'_'
                    | b'.'
                    | b'?'
                    | b'#'
                    | b'='
                    | b'&'
                    | b';'
                    | b','
                    | b'/'
                    | b':'
                    | b'%'
                    | b'!'
                    | b'*'
                    | b'['
                    | b']'
                    | b'('
                    | b')'
                    | b'@'
            )
    }) && !location
        .windows(3)
        .any(|w| w[0] == b'%' && w[1] == b'0' && matches!(w[2], b'd' | b'D' | b'a' | b'A'))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use wprs_hooks::Callback;
    use wprs_php::Value;

    use super::redirect_response_with_status;
    use crate::test_support::MockThemeCtx;

    fn header<'a>(response: &'a wprs_feeds::Response, name: &str) -> Option<&'a str> {
        response
            .headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    #[test]
    fn default_take_pending_redirect_is_none() {
        use crate::ThemeContext;

        let mut ctx = MockThemeCtx::new();
        assert_eq!(ctx.take_pending_redirect(), None);
    }

    #[test]
    fn redirect_without_main_query_answers_301_with_html_content_type() {
        let mut ctx = MockThemeCtx::new();
        let response =
            redirect_response_with_status(&mut ctx, None, b"/tutorial/linux-basico/3/", 301)
                .expect("redirect accepted")
                .expect("redirect returned");

        assert_eq!(response.status, 301);
        assert_eq!(
            header(&response, "Location"),
            Some("/tutorial/linux-basico/3/")
        );
        assert_eq!(
            header(&response, "Content-Type"),
            Some("text/html; charset=UTF-8")
        );
        assert!(response.body.is_empty());
    }

    #[test]
    fn redirect_with_invalid_input_status_continues_the_request() {
        let mut ctx = MockThemeCtx::new();
        assert!(
            redirect_response_with_status(&mut ctx, None, b"/somewhere/", 200)
                .expect("invalid status is a no-op, not an error")
                .is_none()
        );
    }

    #[test]
    fn redirect_with_empty_location_continues_the_request() {
        let mut ctx = MockThemeCtx::new();
        assert!(
            redirect_response_with_status(&mut ctx, None, b"", 301)
                .expect("empty location is a no-op, not an error")
                .is_none()
        );
    }

    #[test]
    fn redirect_with_unsafe_input_location_is_dropped() {
        // An unsafe URL coming from the request itself must not abort the
        // request with a 500: it is dropped and the request continues.
        let mut ctx = MockThemeCtx::new();
        assert!(
            redirect_response_with_status(&mut ctx, None, b"/x\n/", 301)
                .expect("an unsafe request Location is dropped, not an error")
                .is_none()
        );
        let mut ctx = MockThemeCtx::new();
        assert!(
            redirect_response_with_status(&mut ctx, None, b"/has space/", 301)
                .expect("a Location the sanitizer would rewrite is dropped")
                .is_none()
        );
    }

    #[test]
    fn redirect_filter_that_introduces_a_newline_is_refused() {
        // Exercises the `location != target` branch: a filter rewriting the
        // Location with a newline is refused. The input CR/LF check itself is
        // covered by `redirect_with_unsafe_input_location_is_dropped`.
        let mut ctx = MockThemeCtx::new();
        ctx.hooks.add(
            "wp_redirect",
            "test",
            10,
            Callback {
                accepted_args: 2,
                function: Arc::new(|_ctx: &mut MockThemeCtx, _args: &[Value]| {
                    Value::String(b"/bad\nLocation/".to_vec())
                }),
            },
        );
        assert!(redirect_response_with_status(&mut ctx, None, b"/somewhere/", 301).is_err());
    }

    #[test]
    fn wp_redirect_status_filter_can_select_302() {
        let mut ctx = MockThemeCtx::new();
        ctx.hooks.add(
            "wp_redirect_status",
            "test",
            10,
            Callback {
                accepted_args: 2,
                function: Arc::new(|_ctx: &mut MockThemeCtx, _args: &[Value]| Value::Int(302)),
            },
        );
        let response = redirect_response_with_status(&mut ctx, None, b"/somewhere/", 301)
            .expect("redirect accepted")
            .expect("redirect returned");
        assert_eq!(response.status, 302);
        assert_eq!(header(&response, "Location"), Some("/somewhere/"));
    }
}
