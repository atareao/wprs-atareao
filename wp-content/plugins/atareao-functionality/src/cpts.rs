//! Declarative custom post types contributed by `atareao-functionality`.
//!
//! Since S0, plugins expose post types through `Plugin::post_types` and the
//! core installs them once at boot. These definitions only declare the content
//! model: names, labels, REST exposure, editor supports and capability mapping.
//! They do **not** create routes, permalinks or archives by themselves.
//!
//! `has_archive` is a boolean and `rewrite_slug` is model metadata that S0 does
//! not consume for URL generation. S2 registers rewrite tags, permalinks and
//! the `/tutoriales/` and `/aplicaciones/` archives (with their archive links)
//! through `ExtensionContext`, without changing `PostTypeDef`.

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
    def.rewrite_slug = Some(APLICACION.to_owned());
    def
}

fn podcast() -> PostTypeDef {
    let mut def = base(PODCAST, "Podcast");
    def.has_archive = true;
    def.rewrite_slug = Some(PODCAST.to_owned());
    def
}

fn software() -> PostTypeDef {
    let mut def = base(SOFTWARE, "Software");
    def.has_archive = true;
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
        // S2.0 model fields; the plugin's rewrite/archive tuning is S2.1.
        archive_slug: None,
        map_meta_cap: false,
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
    use std::collections::HashSet;
    use wprs_sdk::Plugin;
    use wprs_sdk::model::post_defs::MAX_POST_TYPE_NAME_LEN;

    fn post_types() -> Vec<PostTypeDef> {
        <AtareaoFunctionalityPlugin as Plugin<()>>::post_types(&AtareaoFunctionalityPlugin)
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
        assert_eq!(def.supports, legacy_supports());
    }

    #[test]
    fn capitulo_cpt_uses_singular_rest_base_and_adds_page_attributes() {
        let def = declared(CAPITULO);
        assert_common(&def, "capitulo", "tutorial/%tutorial_slug%");
        assert!(!def.has_archive);
        let mut supports = legacy_supports();
        supports.push(PostTypeFeature::PageAttributes);
        assert_eq!(def.supports, supports);
    }

    #[test]
    fn aplicacion_cpt_uses_singular_rest_base_and_legacy_supports() {
        let def = declared(APLICACION);
        assert_common(&def, "aplicacion", "aplicacion");
        assert!(def.has_archive);
        assert_eq!(def.supports, legacy_supports());
    }

    #[test]
    fn podcast_cpt_uses_singular_rest_base_and_legacy_supports() {
        let def = declared(PODCAST);
        assert_common(&def, "podcast", "podcast");
        assert!(def.has_archive);
        assert_eq!(def.supports, legacy_supports());
    }

    #[test]
    fn software_cpt_uses_singular_rest_base_and_legacy_supports() {
        let def = declared(SOFTWARE);
        assert_common(&def, "software", "software");
        assert!(def.has_archive);
        assert_eq!(def.supports, legacy_supports());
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
            <AtareaoFunctionalityPlugin as Plugin<()>>::taxonomies(&AtareaoFunctionalityPlugin)
                .is_empty()
        );
    }
}
