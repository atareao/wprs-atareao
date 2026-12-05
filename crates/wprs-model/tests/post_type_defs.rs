//! S2.0: the installed definitions back the rewrite layer's accessors.
//!
//! `install_content` is guarded by a process-wide `OnceLock`, so the install
//! and every assertion live in one test.

use wprs_model::post_defs::{ContentDefs, PostTypeDef};
use wprs_model::registry;

#[test]
fn installed_post_type_defs_are_exposed() {
    assert!(registry::post_type_def(b"tutorial").is_none());

    let mut tutorial = PostTypeDef::new("tutorial").expect("valid post type");
    tutorial.has_archive = true;
    tutorial.rewrite_slug = Some("tutorial".to_owned());
    tutorial.archive_slug = Some("tutoriales".to_owned());
    let defs = ContentDefs {
        post_types: vec![tutorial],
        taxonomies: Vec::new(),
    };
    assert_eq!(registry::install_content(&defs), Ok(()));

    let def = registry::post_type_def(b"tutorial").expect("installed definition");
    assert_eq!(def.name, "tutorial");
    assert_eq!(def.rewrite_slug.as_deref(), Some("tutorial"));
    assert_eq!(def.archive_slug.as_deref(), Some("tutoriales"));

    let all: Vec<&str> = registry::all_post_type_defs()
        .map(|def| def.name.as_str())
        .collect();
    assert_eq!(all, vec!["tutorial"]);

    // Built-in types have no declarative definition.
    assert!(registry::post_type_def(b"post").is_none());
}
