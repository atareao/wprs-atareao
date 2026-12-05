//! S2.0: dynamic post types with an archive generate WordPress's top rules
//! and a single permastruct without touching the built-in rule set.
//!
//! `install_content` is process-global, so the install and every assertion
//! live in this single test binary.

use wprs_model::post_defs::{ContentDefs, PostTypeDef};
use wprs_model::registry;
use wprs_query::rewrite::{Matcher, Rewrite};

fn def(name: &str, rewrite: Option<&str>, archive: Option<&str>, has_archive: bool) -> PostTypeDef {
    let mut def = PostTypeDef::new(name).expect("valid post type");
    def.public = true;
    def.publicly_queryable = true;
    def.has_archive = has_archive;
    def.rewrite_slug = rewrite.map(str::to_owned);
    def.archive_slug = archive.map(str::to_owned);
    def
}

#[test]
fn dynamic_post_types_generate_archive_rules_and_single_permastruct() {
    let defs = ContentDefs {
        post_types: vec![
            def("tutorial", Some("tutorial"), Some("tutoriales"), true),
            def("capitulo", Some("tutorial/%tutorial_slug%"), None, false),
        ],
        taxonomies: Vec::new(),
    };
    assert_eq!(registry::install_content(&defs), Ok(()));

    let rw = Rewrite::new("/%postname%/", "", "", 0, true);
    let rules = rw.rewrite_rules();
    let find = |rule: &str| {
        rules
            .0
            .iter()
            .find(|(key, _)| key == rule)
            .map(|(_, value)| value.clone())
    };

    // Four archive rules, expressed exactly as add_rewrite_rule(..., 'top').
    assert_eq!(
        find("tutoriales/?$").as_deref(),
        Some("index.php?post_type=tutorial")
    );
    assert_eq!(
        find("tutoriales/page/?([0-9]{1,})/?$").as_deref(),
        Some("index.php?post_type=tutorial&paged=$matches[1]")
    );
    assert_eq!(
        find("tutoriales/feed/(feed|rdf|rss|rss2|atom)/?$").as_deref(),
        Some("index.php?post_type=tutorial&feed=$matches[1]")
    );
    assert_eq!(
        find("tutoriales/(feed|rdf|rss|rss2|atom)/?$").as_deref(),
        Some("index.php?post_type=tutorial&feed=$matches[1]")
    );

    // `/tutoriales/` and `/tutoriales/page/2/` resolve through those rules.
    let mut matcher = Matcher::new();
    assert_eq!(
        matcher.matches("tutoriales/?$", b"tutoriales/"),
        Some(vec![b"tutoriales/".to_vec()])
    );
    assert_eq!(
        matcher.matches("tutoriales/page/?([0-9]{1,})/?$", b"tutoriales/page/2/"),
        Some(vec![b"tutoriales/page/2/".to_vec(), b"2".to_vec()])
    );

    // Single permastruct: {permalink_base}/%{name}%.
    assert_eq!(
        rw.extra_permastruct("tutorial"),
        Some("tutorial/%tutorial%")
    );
    assert_eq!(
        rw.extra_permastruct("capitulo"),
        Some("tutorial/%tutorial_slug%/%capitulo%")
    );

    // Built-ins keep their rules: `post` has no archive and no extra permastruct.
    assert!(rw.extra_permastruct("post").is_none());
    assert!(
        !rules
            .0
            .iter()
            .any(|(_, value)| value.contains("post_type=post"))
    );
    assert!(
        rules
            .0
            .iter()
            .any(|(_, value)| value.starts_with("index.php?name="))
    );
}
