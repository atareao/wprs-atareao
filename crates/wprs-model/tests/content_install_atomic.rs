//! Install-time validation is atomic and ordered: a rejected batch must leave
//! the process-global registry untouched, duplicate names are reported before
//! archive clashes, and reserved core bases are refused.
//!
//! The overlay `OnceLock` is process-global, so the whole scenario lives in one
//! test.

use wprs_model::post_defs::{ContentDefs, PostTypeDef};
use wprs_model::registry::{self, ContentInstallError};

fn with_archive(name: &str, rewrite: Option<&str>, archive: Option<&str>) -> PostTypeDef {
    let mut def = PostTypeDef::new(name).expect("valid post type name");
    def.has_archive = true;
    def.rewrite_slug = rewrite.map(str::to_owned);
    def.archive_slug = archive.map(str::to_owned);
    def
}

#[test]
fn install_content_is_atomic_and_reports_the_root_cause() {
    let builtin_count = registry::all_post_types().count();

    // 1. A batch with one valid and one invalid definition must install nothing:
    //    the invalid `rewrite_slug` (a space) fails validation before mutation.
    let valid = with_archive("revista", Some("revista"), None);
    let mut invalid = PostTypeDef::new("malo").expect("valid post type name");
    invalid.rewrite_slug = Some("bad slug".to_owned());
    let atomic_batch = ContentDefs {
        post_types: vec![valid, invalid],
        taxonomies: Vec::new(),
    };
    match registry::install_content(&atomic_batch) {
        Err(ContentInstallError::InvalidDefinition { name, .. }) => {
            assert_eq!(name, "malo");
        }
        other => panic!("expected InvalidDefinition, got {other:?}"),
    }
    // Nothing was installed, not even the valid sibling.
    assert!(registry::post_type(b"revista").is_none());
    assert_eq!(registry::all_post_types().count(), builtin_count);

    // 1b. An archive base derived from a `rewrite_slug` with a `%tag%`
    //     placeholder is refused before mutation: it would leak a literal `%`
    //     into the archive rules and link. The registry stays installable.
    let mut tutorial_tag = PostTypeDef::new("tutorial").expect("valid post type name");
    tutorial_tag.has_archive = true;
    tutorial_tag.rewrite_slug = Some("tutorial/%tutorial_slug%".to_owned());
    let percent_batch = ContentDefs {
        post_types: vec![tutorial_tag],
        taxonomies: Vec::new(),
    };
    match registry::install_content(&percent_batch) {
        Err(ContentInstallError::InvalidArchiveSlug { slug }) => {
            assert_eq!(slug, "tutorial/%tutorial_slug%");
        }
        other => panic!("expected InvalidArchiveSlug, got {other:?}"),
    }
    assert!(registry::post_type(b"tutorial").is_none());
    assert_eq!(registry::all_post_types().count(), builtin_count);

    // 2. The same valid definition installs cleanly once the batch is fixed.
    let valid_only = ContentDefs {
        post_types: vec![with_archive("revista", Some("revista"), None)],
        taxonomies: Vec::new(),
    };
    assert_eq!(registry::install_content(&valid_only), Ok(()));
    assert!(registry::post_type(b"revista").is_some());

    // 3. Duplicate names are reported before an archive clash that the same
    //    batch would also trigger (both types share name and archive base).
    let duplicate_names = ContentDefs {
        post_types: vec![
            with_archive("dup", Some("dup"), Some("same")),
            with_archive("dup", Some("dup"), Some("same")),
        ],
        taxonomies: Vec::new(),
    };
    assert_eq!(
        registry::install_content(&duplicate_names),
        Err(ContentInstallError::Duplicate {
            name: "dup".to_owned()
        })
    );

    // 4. A plugin archive must not reuse a reserved core base.
    for reserved in ["category", "tag", "search", "wp-json"] {
        let reserved_batch = ContentDefs {
            post_types: vec![with_archive("revista2", Some(reserved), None)],
            taxonomies: Vec::new(),
        };
        assert_eq!(
            registry::install_content(&reserved_batch),
            Err(ContentInstallError::DuplicateArchiveSlug {
                slug: reserved.to_owned()
            }),
            "reserved base {reserved}"
        );
    }
}
