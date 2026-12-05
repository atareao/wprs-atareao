//! Plugin content install overlay: one test only, because the `OnceLock`
//! backing the overlay is process-global and every test in this binary shares
//! the same process.

use wprs_model::post_defs::{ContentDefs, PostTypeDef, TaxonomyDef};
use wprs_model::registry::{self, ContentInstallError};

#[test]
fn install_content_extends_registry_and_rejects_bad_input() {
    // 1. Baseline: builtins only, no plugin content yet.
    let builtin_count = registry::all_post_types().count();
    assert!(registry::post_type(b"post").is_some());
    assert!(registry::post_type(b"page").is_some());
    assert!(registry::post_type(b"tutorial").is_none());

    // 2. Install one custom post type plus one taxonomy attached to it.
    let mut tutorial_def = PostTypeDef::new("tutorial").expect("valid post type name");
    tutorial_def.has_archive = true;
    let tema_def = TaxonomyDef::new("tema", vec!["tutorial".to_owned()]).expect("valid taxonomy");
    let defs = ContentDefs {
        post_types: vec![tutorial_def],
        taxonomies: vec![tema_def],
    };
    assert_eq!(registry::install_content(&defs), Ok(()));

    // 3. The custom post type is installed with the declared flags.
    let tutorial = registry::post_type(b"tutorial").expect("tutorial installed");
    assert!(!tutorial.builtin);
    assert!(tutorial.has_archive);
    assert!(tutorial.public);

    // 4. Iteration returns builtins plus the dynamic post type.
    assert_eq!(registry::all_post_types().count(), builtin_count + 1);

    // 5. The custom taxonomy is installed and associated with the post type.
    let tema = registry::taxonomy(b"tema").expect("tema installed");
    assert_eq!(tema.name, "tema");
    assert!(registry::object_taxonomies("tutorial").contains(&"tema"));

    // 6. A definition colliding with a builtin key is rejected first.
    let page_def = PostTypeDef::new("page").expect("valid post type name");
    let conflicting = ContentDefs {
        post_types: vec![page_def],
        taxonomies: Vec::new(),
    };
    assert_eq!(
        registry::install_content(&conflicting),
        Err(ContentInstallError::ConflictsWithBuiltin {
            name: "page".to_owned()
        })
    );

    // 7. A second install is rejected because the overlay is already populated.
    let software_def = PostTypeDef::new("software").expect("valid post type name");
    let duplicate_install = ContentDefs {
        post_types: vec![software_def],
        taxonomies: Vec::new(),
    };
    assert_eq!(
        registry::install_content(&duplicate_install),
        Err(ContentInstallError::AlreadyInstalled)
    );

    // 8. `archive_slug` without `has_archive` is rejected. Validation runs
    //    before the already-installed check, so it is still reported here.
    let mut orphan_archive = PostTypeDef::new("capitulo").expect("valid post type name");
    orphan_archive.archive_slug = Some("capitulos".to_owned());
    let orphan_archive_defs = ContentDefs {
        post_types: vec![orphan_archive],
        taxonomies: Vec::new(),
    };
    assert_eq!(
        registry::install_content(&orphan_archive_defs),
        Err(ContentInstallError::ArchiveSlugWithoutArchive {
            name: "capitulo".to_owned()
        })
    );

    // 9. Two CPTs cannot share an archive base, even when one derives it from
    //    `rewrite_slug` and the other sets `archive_slug`.
    let mut tutorials = PostTypeDef::new("tutorial").expect("valid post type name");
    tutorials.has_archive = true;
    tutorials.archive_slug = Some("tutoriales".to_owned());
    let mut applications = PostTypeDef::new("aplicacion").expect("valid post type name");
    applications.has_archive = true;
    applications.rewrite_slug = Some("tutoriales".to_owned());
    let duplicated_archive = ContentDefs {
        post_types: vec![tutorials, applications],
        taxonomies: Vec::new(),
    };
    assert_eq!(
        registry::install_content(&duplicated_archive),
        Err(ContentInstallError::DuplicateArchiveSlug {
            slug: "tutoriales".to_owned()
        })
    );

    // 10. An archive base cannot shadow a built-in post type name.
    let mut shadows_builtin = PostTypeDef::new("notas").expect("valid post type name");
    shadows_builtin.has_archive = true;
    shadows_builtin.rewrite_slug = Some("post".to_owned());
    let shadowing_defs = ContentDefs {
        post_types: vec![shadows_builtin],
        taxonomies: Vec::new(),
    };
    assert_eq!(
        registry::install_content(&shadowing_defs),
        Err(ContentInstallError::DuplicateArchiveSlug {
            slug: "post".to_owned()
        })
    );
}
