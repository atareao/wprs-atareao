//! Declarative custom post types contributed by `atareao-functionality`.
//!
//! Since S0, plugins expose post types through `Plugin::post_types` and the
//! core installs them once at boot; the core also derives each type's single
//! permastruct and archive from these definitions (S2.0). These definitions
//! only declare the atareao.es content model: names, labels, REST exposure,
//! editor supports, archive slugs and capability mapping.
//!
//! The rewrite tags and rules the permastructs need (`%tutorial_slug%`, the
//! chapter permastruct, the numeric redirects) are registered by
//! [`crate::rewrites`], not here.

use wprs_sdk::model::post_defs::{PostTypeDef, PostTypeFeature};

/// Post type key for tutorials.
pub const TUTORIAL: &str = "tutorial";
/// Post type key for tutorial chapters.
pub const CAPITULO: &str = "capitulo";
/// Post type key for applications.
pub const APLICACION: &str = "aplicacion";
/// Post type key for podcast episodes.
pub const PODCAST: &str = "podcast";
/// Post type key for software entries.
pub const SOFTWARE: &str = "software";

/// Return the five post type definitions in menu order.
pub fn defs() -> Vec<PostTypeDef> {
    vec![tutorial(), capitulo(), aplicacion(), podcast(), software()]
}

fn tutorial() -> PostTypeDef {
    let mut def = base(TUTORIAL, "Tutorial");
    def.has_archive = true;
    // `/tutoriales/`, distinct from the `/tutorial/<slug>/` single base.
    def.archive_slug = Some("tutoriales".to_owned());
    def.rewrite_slug = Some(TUTORIAL.to_owned());
    def
}

fn capitulo() -> PostTypeDef {
    let mut def = base(CAPITULO, "Capítulo");
    def.rewrite_slug = Some("tutorial/%tutorial_slug%".to_owned());
    def.supports.push(PostTypeFeature::PageAttributes);
    def
}

fn aplicacion() -> PostTypeDef {
    let mut def = base(APLICACION, "Aplicación");
    def.has_archive = true;
    // `/aplicaciones/`, distinct from the `/aplicacion/<slug>/` single base.
    def.archive_slug = Some("aplicaciones".to_owned());
    def.rewrite_slug = Some(APLICACION.to_owned());
    def
}

fn podcast() -> PostTypeDef {
    let mut def = base(PODCAST, "Podcast");
    def.has_archive = true;
    // No `archive_slug`: the archive lives at the `/podcast/` rewrite base.
    def.rewrite_slug = Some(PODCAST.to_owned());
    def
}

fn software() -> PostTypeDef {
    let mut def = base(SOFTWARE, "Software");
    def.has_archive = true;
    // No `archive_slug`: the archive lives at the `/software/` rewrite base.
    def.rewrite_slug = Some(SOFTWARE.to_owned());
    def
}

fn legacy_supports() -> Vec<PostTypeFeature> {
    vec![
        PostTypeFeature::Title,
        PostTypeFeature::Editor,
        PostTypeFeature::Author,
        PostTypeFeature::Thumbnail,
        PostTypeFeature::Excerpt,
        PostTypeFeature::Comments,
        PostTypeFeature::Revisions,
        PostTypeFeature::CustomFields,
    ]
}

/// Build a definition with the legacy atareao.es defaults shared by every CPT.
fn base(name: &str, label: &str) -> PostTypeDef {
    PostTypeDef {
        name: name.to_owned(),
        label: label.to_owned(),
        public: true,
        publicly_queryable: true,
        exclude_from_search: false,
        hierarchical: false,
        has_archive: false,
        // Archive slug is per type: tutorials and applications archive under
        // a plural slug, podcast/software keep the `rewrite_slug` base
        // (`/podcast/`, `/software/`). See the builders.
        archive_slug: None,
        // The legacy registration is `'capability_type' => 'post'` with no
        // capabilities argument; WordPress's `WP_Post_Type::set_props` turns
        // `map_meta_cap` on for such a core capability type, so the meta caps
        // resolve per author and status (the legacy site maps them too).
        map_meta_cap: true,
        query_var: Some(name.to_owned()),
        rewrite_slug: None,
        // The legacy site does not set `rest_base`, so WordPress exposes the
        // singular post type name (`/wp/v2/tutorial`, not `/wp/v2/tutorials`).
        rest_base: Some(name.to_owned()),
        supports: legacy_supports(),
        // Legacy registers with `'capability_type' => 'post'`.
        capability_type: ("post".to_owned(), "posts".to_owned()),
        show_in_rest: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AtareaoFunctionalityPlugin;
    use crate::test_support::TestCtx;
    use std::collections::HashSet;
    use wprs_sdk::Plugin;
    use wprs_sdk::model::post_defs::MAX_POST_TYPE_NAME_LEN;

    fn post_types() -> Vec<PostTypeDef> {
        defs()
    }

    fn declared(name: &str) -> PostTypeDef {
        post_types()
            .into_iter()
            .find(|def| def.name == name)
            .unwrap_or_else(|| panic!("post type {name:?} is not declared"))
    }

    fn legacy_supports() -> Vec<PostTypeFeature> {
        vec![
            PostTypeFeature::Title,
            PostTypeFeature::Editor,
            PostTypeFeature::Author,
            PostTypeFeature::Thumbnail,
            PostTypeFeature::Excerpt,
            PostTypeFeature::Comments,
            PostTypeFeature::Revisions,
            PostTypeFeature::CustomFields,
        ]
    }

    fn assert_common(def: &PostTypeDef, expected_rest_base: &str, expected_rewrite: &str) {
        assert!(
            def.name.chars().count() <= MAX_POST_TYPE_NAME_LEN,
            "post type {:?} exceeds the 20-character limit",
            def.name
        );
        assert!(
            !def.label.is_empty(),
            "post type {:?} has no label",
            def.name
        );
        assert!(def.public);
        assert!(def.publicly_queryable);
        assert!(def.show_in_rest);
        assert!(!def.hierarchical);
        // WP's `set_props` turns `map_meta_cap` on for a `capability_type`
        // `post` registration without explicit capabilities; the legacy site
        // resolves the meta caps per author and status for every CPT.
        assert!(
            def.map_meta_cap,
            "post type {:?} must map its meta capabilities",
            def.name
        );
        assert_eq!(def.rest_base.as_deref(), Some(expected_rest_base));
        assert_eq!(def.query_var.as_deref(), Some(def.name.as_str()));
        assert_eq!(def.rewrite_slug.as_deref(), Some(expected_rewrite));
        assert_eq!(def.capability_type, ("post".to_owned(), "posts".to_owned()));
        assert_eq!(def.validate(), Ok(()));
    }

    #[test]
    fn tutorial_cpt_uses_singular_rest_base_and_legacy_supports() {
        let def = declared(TUTORIAL);
        assert_common(&def, "tutorial", "tutorial");
        assert!(def.has_archive);
        assert_eq!(def.archive_slug.as_deref(), Some("tutoriales"));
        assert_eq!(def.supports, legacy_supports());
    }

    #[test]
    fn capitulo_cpt_uses_singular_rest_base_and_adds_page_attributes() {
        let def = declared(CAPITULO);
        assert_common(&def, "capitulo", "tutorial/%tutorial_slug%");
        assert!(!def.has_archive);
        assert_eq!(def.archive_slug, None);
        let mut supports = legacy_supports();
        supports.push(PostTypeFeature::PageAttributes);
        assert_eq!(def.supports, supports);
    }

    #[test]
    fn aplicacion_cpt_uses_singular_rest_base_and_legacy_supports() {
        let def = declared(APLICACION);
        assert_common(&def, "aplicacion", "aplicacion");
        assert!(def.has_archive);
        assert_eq!(def.archive_slug.as_deref(), Some("aplicaciones"));
        assert_eq!(def.supports, legacy_supports());
    }

    #[test]
    fn podcast_cpt_uses_singular_rest_base_and_legacy_supports() {
        let def = declared(PODCAST);
        assert_common(&def, "podcast", "podcast");
        assert!(def.has_archive);
        assert_eq!(def.archive_slug, None);
        assert_eq!(def.supports, legacy_supports());
    }

    #[test]
    fn software_cpt_uses_singular_rest_base_and_legacy_supports() {
        let def = declared(SOFTWARE);
        assert_common(&def, "software", "software");
        assert!(def.has_archive);
        assert_eq!(def.archive_slug, None);
        assert_eq!(def.supports, legacy_supports());
    }

    #[test]
    fn every_cpt_maps_meta_capabilities() {
        for def in post_types() {
            assert!(
                def.map_meta_cap,
                "post type {:?} must map its meta capabilities",
                def.name
            );
        }
    }

    #[test]
    fn definitions_have_unique_names_rest_bases_and_rewrite_slugs() {
        let defs = post_types();
        assert_eq!(defs.len(), 5);

        let mut names = HashSet::new();
        let mut rest_bases = HashSet::new();
        let mut rewrite_slugs = HashSet::new();
        for def in &defs {
            assert!(
                def.name.chars().count() <= MAX_POST_TYPE_NAME_LEN,
                "post type {:?} exceeds the 20-character limit",
                def.name
            );
            assert!(
                names.insert(def.name.clone()),
                "duplicate name {:?}",
                def.name
            );
            assert_eq!(
                def.rest_base.as_deref(),
                Some(def.name.as_str()),
                "rest_base must match the singular CPT name"
            );
            assert!(
                rest_bases.insert(def.rest_base.clone().unwrap_or_default()),
                "duplicate rest_base for {:?}",
                def.name
            );
            assert!(
                rewrite_slugs.insert(def.rewrite_slug.clone().unwrap_or_default()),
                "duplicate rewrite_slug for {:?}",
                def.name
            );
            assert_eq!(def.validate(), Ok(()), "invalid CPT {:?}", def.name);
        }

        assert_eq!(
            names,
            HashSet::from([
                TUTORIAL.to_owned(),
                CAPITULO.to_owned(),
                APLICACION.to_owned(),
                PODCAST.to_owned(),
                SOFTWARE.to_owned(),
            ])
        );
        assert!(
            <AtareaoFunctionalityPlugin as Plugin<TestCtx>>::taxonomies(
                &AtareaoFunctionalityPlugin
            )
            .is_empty()
        );
    }
}
