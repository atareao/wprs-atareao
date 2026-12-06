//! Declarative post type and taxonomy definitions contributed by plugins.
//!
//! These types are the authoring surface: a plugin returns them from
//! `wprs_sdk::Plugin::post_types`/`taxonomies`, the registry aggregates them
//! into [`ContentDefs`], and the core installs them once at boot.

use std::fmt;

/// Maximum length of a post type name, matching `register_post_type` keys.
pub const MAX_POST_TYPE_NAME_LEN: usize = 20;

/// Maximum length of a taxonomy name, matching `register_taxonomy` keys.
pub const MAX_TAXONOMY_NAME_LEN: usize = 32;

/// Editor features a post type supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostTypeFeature {
    /// Post title field.
    Title,
    /// Block editor / classic editor body.
    Editor,
    /// Featured image.
    Thumbnail,
    /// Manual excerpt.
    Excerpt,
    /// Comments and trackbacks.
    Comments,
    /// Revision history.
    Revisions,
    /// Custom fields meta box.
    CustomFields,
    /// Page attributes (parent, order, template).
    PageAttributes,
    /// Author selector.
    Author,
}

/// Declarative definition of a custom post type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostTypeDef {
    /// Post type key: 1 to 20 characters from `[a-z0-9_-]`.
    pub name: String,
    /// Human-readable singular label; defaults to `name`.
    pub label: String,
    /// Whether the post type is intended for public consumption.
    pub public: bool,
    /// Whether the post type is queryable on the front end.
    pub publicly_queryable: bool,
    /// Whether the post type is excluded from search results and sitemaps.
    pub exclude_from_search: bool,
    /// Whether posts of this type can have parents.
    pub hierarchical: bool,
    /// Whether the post type exposes a date archive.
    pub has_archive: bool,
    /// Slug of the archive when it differs from the permalink base
    /// (WordPress's `has_archive` string form); `None` derives it from
    /// `rewrite_slug` or `name`.
    pub archive_slug: Option<String>,
    /// Whether generic capabilities map to their meta capabilities
    /// (WordPress: `false` by default for custom post types).
    pub map_meta_cap: bool,
    /// Public query variable; `None` is WordPress's `false`.
    pub query_var: Option<String>,
    /// Rewrite slug for permalinks and archives; `None` uses `name`.
    pub rewrite_slug: Option<String>,
    /// REST route base; `None` resolves to `name + "s"`.
    pub rest_base: Option<String>,
    /// Editor features enabled for this post type.
    pub supports: Vec<PostTypeFeature>,
    /// `(singular, plural)` base used to derive capabilities.
    pub capability_type: (String, String),
    /// Whether the post type is exposed through REST.
    pub show_in_rest: bool,
}

impl PostTypeDef {
    /// Build a definition with WordPress defaults for a valid post type key.
    pub fn new(name: &str) -> Result<Self, PostTypeDefError> {
        let plural = format!("{name}s");
        let def = Self {
            name: name.to_owned(),
            label: name.to_owned(),
            public: true,
            publicly_queryable: true,
            exclude_from_search: false,
            hierarchical: false,
            has_archive: false,
            archive_slug: None,
            map_meta_cap: false,
            query_var: None,
            rewrite_slug: None,
            rest_base: Some(plural.clone()),
            supports: vec![PostTypeFeature::Title, PostTypeFeature::Editor],
            capability_type: (name.to_owned(), plural),
            show_in_rest: true,
        };
        def.validate()?;
        Ok(def)
    }

    /// Re-check a definition that may have been built field by field: the name
    /// must still be a valid key and the REST base must not be empty or contain
    /// slashes or whitespace.
    pub fn validate(&self) -> Result<(), PostTypeDefError> {
        validate_post_type_name(&self.name)?;
        if let Some(base) = &self.rest_base {
            validate_rest_base(base)?;
        }
        if let Some(slug) = &self.rewrite_slug {
            validate_rewrite_slug(slug)?;
        }
        if let Some(slug) = &self.archive_slug {
            validate_archive_slug(slug)?;
        }
        Ok(())
    }

    /// Override the REST route base, rejecting empty values, slashes and spaces.
    pub fn with_rest_base(mut self, base: impl Into<String>) -> Result<Self, PostTypeDefError> {
        let base = base.into();
        validate_rest_base(&base)?;
        self.rest_base = Some(base);
        Ok(self)
    }

    /// REST route base actually used: the override, or `name + "s"`.
    pub fn effective_rest_base(&self) -> String {
        self.rest_base
            .clone()
            .unwrap_or_else(|| format!("{}s", self.name))
    }
}

/// Errors produced while validating a [`PostTypeDef`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostTypeDefError {
    /// The post type key is empty.
    EmptyName,
    /// The post type key exceeds [`MAX_POST_TYPE_NAME_LEN`] characters.
    NameTooLong {
        /// Character count of the rejected key.
        len: usize,
    },
    /// The post type key contains characters outside `[a-z0-9_-]`.
    InvalidName {
        /// The rejected key.
        name: String,
    },
    /// The REST base is empty or contains slashes or whitespace.
    InvalidRestBase {
        /// The rejected REST base.
        base: String,
    },
    /// The rewrite slug is empty, contains whitespace, or has unbalanced `%`.
    InvalidRewriteSlug {
        /// The rejected rewrite slug.
        slug: String,
    },
    /// The archive slug is empty, contains whitespace, or contains `%`.
    InvalidArchiveSlug {
        /// The rejected archive slug.
        slug: String,
    },
}

impl fmt::Display for PostTypeDefError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "post type name must not be empty"),
            Self::NameTooLong { len } => write!(
                f,
                "post type name is {len} characters long, maximum is {MAX_POST_TYPE_NAME_LEN}"
            ),
            Self::InvalidName { name } => write!(
                f,
                "post type name {name:?} must contain only [a-z0-9_-] characters"
            ),
            Self::InvalidRestBase { base } => write!(f, "invalid REST base: {base:?}"),
            Self::InvalidRewriteSlug { slug } => write!(
                f,
                "invalid rewrite slug {slug:?}: it must be non-empty, contain no whitespace, and pair every '%' as a '%tag%' placeholder"
            ),
            Self::InvalidArchiveSlug { slug } => write!(
                f,
                "invalid archive slug {slug:?}: it must be non-empty, contain no whitespace, and no '%'"
            ),
        }
    }
}

impl std::error::Error for PostTypeDefError {}

/// Declarative definition of a custom taxonomy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaxonomyDef {
    /// Taxonomy key: 1 to 32 characters from `[a-z0-9_-]`.
    pub name: String,
    /// Human-readable singular label; defaults to `name`.
    pub label: String,
    /// Post types the taxonomy is attached to.
    pub object_types: Vec<String>,
    /// Whether terms can have parents.
    pub hierarchical: bool,
    /// Whether the taxonomy is intended for public consumption.
    pub public: bool,
    /// Whether the taxonomy is exposed through REST.
    pub show_in_rest: bool,
    /// Rewrite slug for term permalinks; `None` uses `name`.
    pub rewrite_slug: Option<String>,
    /// REST route base; `None` resolves to `name`.
    pub rest_base: Option<String>,
}

impl TaxonomyDef {
    /// Build a definition with WordPress defaults for a valid taxonomy key.
    ///
    /// `object_types` entries must be well-formed post type keys; whether they
    /// exist is checked by `wprs_sdk::PluginRegistry::content_defs`.
    pub fn new(name: &str, object_types: Vec<String>) -> Result<Self, TaxonomyDefError> {
        for object_type in &object_types {
            if object_type.is_empty()
                || object_type.chars().count() > MAX_POST_TYPE_NAME_LEN
                || !is_valid_key(object_type)
            {
                return Err(TaxonomyDefError::UnknownObjectType {
                    post_type: object_type.clone(),
                });
            }
        }
        let def = Self {
            name: name.to_owned(),
            label: name.to_owned(),
            object_types,
            hierarchical: false,
            public: true,
            show_in_rest: true,
            rewrite_slug: None,
            rest_base: None,
        };
        def.validate()?;
        Ok(def)
    }

    /// Re-check a definition that may have been built field by field: the name
    /// must still be a valid key and the REST base must not be empty or contain
    /// slashes or whitespace.
    pub fn validate(&self) -> Result<(), TaxonomyDefError> {
        validate_taxonomy_name(&self.name)?;
        if let Some(base) = &self.rest_base
            && !is_valid_rest_base(base)
        {
            return Err(TaxonomyDefError::InvalidRestBase { base: base.clone() });
        }
        Ok(())
    }
}

/// Errors produced while validating a [`TaxonomyDef`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaxonomyDefError {
    /// The taxonomy key is empty.
    EmptyName,
    /// The taxonomy key is too long or contains invalid characters.
    InvalidName {
        /// The rejected key.
        name: String,
    },
    /// A taxonomy is attached to a post type that is neither built-in nor declared.
    UnknownObjectType {
        /// The offending post type key.
        post_type: String,
    },
    /// The REST base is empty or contains slashes or whitespace.
    InvalidRestBase {
        /// The rejected REST base.
        base: String,
    },
}

impl fmt::Display for TaxonomyDefError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "taxonomy name must not be empty"),
            Self::InvalidName { name } => write!(
                f,
                "taxonomy name {name:?} must be 1 to {MAX_TAXONOMY_NAME_LEN} characters of [a-z0-9_-]"
            ),
            Self::UnknownObjectType { post_type } => {
                write!(f, "unknown post type {post_type:?}")
            }
            Self::InvalidRestBase { base } => write!(f, "invalid REST base: {base:?}"),
        }
    }
}

impl std::error::Error for TaxonomyDefError {}

/// Content definitions aggregated from every registered plugin.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContentDefs {
    /// Custom post types in plugin registration order.
    pub post_types: Vec<PostTypeDef>,
    /// Custom taxonomies in plugin registration order.
    pub taxonomies: Vec<TaxonomyDef>,
}

/// Errors produced while aggregating content definitions across plugins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentDefsError {
    /// Two or more plugins declare the same post type.
    DuplicatePostType {
        /// The duplicated post type key.
        name: String,
        /// Plugin slugs declaring it, in registration order.
        owners: Vec<String>,
    },
    /// Two or more plugins declare the same taxonomy.
    DuplicateTaxonomy {
        /// The duplicated taxonomy key.
        name: String,
        /// Plugin slugs declaring it, in registration order.
        owners: Vec<String>,
    },
    /// The key collides with a built-in post type or taxonomy.
    ConflictsWithBuiltin {
        /// The conflicting key.
        name: String,
    },
    /// A plugin returned an invalid post type definition.
    InvalidPostType(PostTypeDefError),
    /// A plugin returned an invalid taxonomy definition.
    InvalidTaxonomy(TaxonomyDefError),
}

impl fmt::Display for ContentDefsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicatePostType { name, owners } => write!(
                f,
                "post type {name:?} is declared by multiple plugins: {}",
                owners.join(", ")
            ),
            Self::DuplicateTaxonomy { name, owners } => write!(
                f,
                "taxonomy {name:?} is declared by multiple plugins: {}",
                owners.join(", ")
            ),
            Self::ConflictsWithBuiltin { name } => {
                write!(
                    f,
                    "{name:?} conflicts with a built-in post type or taxonomy"
                )
            }
            Self::InvalidPostType(error) => {
                write!(f, "invalid post type definition: {error}")
            }
            Self::InvalidTaxonomy(error) => {
                write!(f, "invalid taxonomy definition: {error}")
            }
        }
    }
}

impl std::error::Error for ContentDefsError {}

fn is_valid_key(key: &str) -> bool {
    key.bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

/// A REST base must be a non-empty slug: no slashes and no whitespace.
fn is_valid_rest_base(base: &str) -> bool {
    !base.is_empty() && !base.contains('/') && !base.chars().any(char::is_whitespace)
}

fn validate_rest_base(base: &str) -> Result<(), PostTypeDefError> {
    if is_valid_rest_base(base) {
        return Ok(());
    }
    Err(PostTypeDefError::InvalidRestBase {
        base: base.to_owned(),
    })
}

/// A rewrite slug (permalink base) may embed `%tag%` placeholders, as in
/// `tutorial/%tutorial_slug%`. It must be non-empty, contain no whitespace, and
/// pair every `%` around a non-empty tag name; a stray or unbalanced `%` would
/// be emitted into the rewrite rule verbatim.
fn is_valid_rewrite_slug(slug: &str) -> bool {
    if slug.is_empty() || slug.chars().any(char::is_whitespace) {
        return false;
    }
    let mut rest = slug;
    while let Some(start) = rest.find('%') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            return false;
        };
        if end == 0 {
            return false;
        }
        rest = &after[end + 1..];
    }
    true
}

/// An archive slug is a literal path base, so it accepts no `%`.
fn is_valid_archive_slug(slug: &str) -> bool {
    !slug.is_empty() && !slug.contains('%') && !slug.chars().any(char::is_whitespace)
}

fn validate_rewrite_slug(slug: &str) -> Result<(), PostTypeDefError> {
    if is_valid_rewrite_slug(slug) {
        return Ok(());
    }
    Err(PostTypeDefError::InvalidRewriteSlug {
        slug: slug.to_owned(),
    })
}

fn validate_archive_slug(slug: &str) -> Result<(), PostTypeDefError> {
    if is_valid_archive_slug(slug) {
        return Ok(());
    }
    Err(PostTypeDefError::InvalidArchiveSlug {
        slug: slug.to_owned(),
    })
}

fn validate_post_type_name(name: &str) -> Result<(), PostTypeDefError> {
    let len = name.chars().count();
    if len == 0 {
        return Err(PostTypeDefError::EmptyName);
    }
    if len > MAX_POST_TYPE_NAME_LEN {
        return Err(PostTypeDefError::NameTooLong { len });
    }
    if !is_valid_key(name) {
        return Err(PostTypeDefError::InvalidName {
            name: name.to_owned(),
        });
    }
    Ok(())
}

fn validate_taxonomy_name(name: &str) -> Result<(), TaxonomyDefError> {
    let len = name.chars().count();
    if len == 0 {
        return Err(TaxonomyDefError::EmptyName);
    }
    if len > MAX_TAXONOMY_NAME_LEN || !is_valid_key(name) {
        return Err(TaxonomyDefError::InvalidName {
            name: name.to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_type_new_applies_wordpress_defaults() {
        let def = PostTypeDef::new("tutorial").unwrap();
        assert_eq!(def.name, "tutorial");
        assert_eq!(def.label, "tutorial");
        assert!(def.public);
        assert!(def.publicly_queryable);
        assert!(!def.exclude_from_search);
        assert!(!def.hierarchical);
        assert!(!def.has_archive);
        assert_eq!(def.query_var, None);
        assert_eq!(def.rewrite_slug, None);
        assert_eq!(def.rest_base.as_deref(), Some("tutorials"));
        assert!(def.show_in_rest);
        assert_eq!(
            def.supports,
            vec![PostTypeFeature::Title, PostTypeFeature::Editor]
        );
        assert_eq!(
            def.capability_type,
            ("tutorial".to_owned(), "tutorials".to_owned())
        );
    }

    #[test]
    fn post_type_new_defaults_archive_slug_and_map_meta_cap() {
        let def = PostTypeDef::new("tutorial").unwrap();
        assert_eq!(def.archive_slug, None);
        assert!(!def.map_meta_cap);
    }

    #[test]
    fn post_type_keeps_explicit_archive_slug_and_map_meta_cap() {
        let mut def = PostTypeDef::new("tutorial").unwrap();
        def.archive_slug = Some("tutoriales".to_owned());
        def.map_meta_cap = true;
        assert_eq!(def.archive_slug.as_deref(), Some("tutoriales"));
        assert!(def.map_meta_cap);
    }

    #[test]
    fn post_type_new_accepts_twenty_chars() {
        let name = "a".repeat(20);
        let def = PostTypeDef::new(&name).unwrap();
        assert_eq!(def.name, name);
    }

    #[test]
    fn post_type_new_rejects_empty_name() {
        assert_eq!(PostTypeDef::new(""), Err(PostTypeDefError::EmptyName));
    }

    #[test]
    fn post_type_new_rejects_name_longer_than_twenty() {
        let name = "a".repeat(21);
        assert_eq!(
            PostTypeDef::new(&name),
            Err(PostTypeDefError::NameTooLong { len: 21 })
        );
    }

    #[test]
    fn post_type_new_rejects_uppercase_name() {
        assert_eq!(
            PostTypeDef::new("Tutorial"),
            Err(PostTypeDefError::InvalidName {
                name: "Tutorial".to_owned()
            })
        );
    }

    #[test]
    fn post_type_new_rejects_spaces_and_slashes() {
        for name in ["two words", "tutorial/slug", "tutorial.slug"] {
            assert_eq!(
                PostTypeDef::new(name),
                Err(PostTypeDefError::InvalidName {
                    name: name.to_owned()
                })
            );
        }
    }

    #[test]
    fn post_type_new_rejects_non_ascii_name() {
        assert_eq!(
            PostTypeDef::new("tuto\u{00e1}rio"),
            Err(PostTypeDefError::InvalidName {
                name: "tuto\u{00e1}rio".to_owned()
            })
        );
    }

    #[test]
    fn effective_rest_base_defaults_to_plural_name() {
        let mut def = PostTypeDef::new("tutorial").unwrap();
        def.rest_base = None;
        assert_eq!(def.effective_rest_base(), "tutorials");
    }

    #[test]
    fn effective_rest_base_returns_override() {
        let def = PostTypeDef::new("tutorial")
            .unwrap()
            .with_rest_base("lecciones")
            .unwrap();
        assert_eq!(def.effective_rest_base(), "lecciones");
    }

    #[test]
    fn rest_base_with_slash_is_rejected() {
        assert_eq!(
            PostTypeDef::new("tutorial")
                .unwrap()
                .with_rest_base("tutorials/v2"),
            Err(PostTypeDefError::InvalidRestBase {
                base: "tutorials/v2".to_owned()
            })
        );
    }

    #[test]
    fn rest_base_with_space_is_rejected() {
        assert_eq!(
            PostTypeDef::new("tutorial")
                .unwrap()
                .with_rest_base("tutorials v2"),
            Err(PostTypeDefError::InvalidRestBase {
                base: "tutorials v2".to_owned()
            })
        );
    }

    #[test]
    fn rewrite_slug_with_space_is_rejected() {
        let mut def = PostTypeDef::new("tutorial").unwrap();
        def.rewrite_slug = Some("two words".to_owned());
        assert_eq!(
            def.validate(),
            Err(PostTypeDefError::InvalidRewriteSlug {
                slug: "two words".to_owned()
            })
        );
    }

    #[test]
    fn rewrite_slug_empty_is_rejected() {
        let mut def = PostTypeDef::new("tutorial").unwrap();
        def.rewrite_slug = Some(String::new());
        assert_eq!(
            def.validate(),
            Err(PostTypeDefError::InvalidRewriteSlug {
                slug: String::new()
            })
        );
    }

    #[test]
    fn rewrite_slug_with_balanced_tag_is_accepted() {
        // A CPT nested under another CPT's permastruct: `%tutorial_slug%` is a
        // valid tag placeholder, not a stray percent.
        let mut def = PostTypeDef::new("capitulo").unwrap();
        def.rewrite_slug = Some("tutorial/%tutorial_slug%".to_owned());
        assert_eq!(def.validate(), Ok(()));
    }

    #[test]
    fn rewrite_slug_with_stray_percent_is_rejected() {
        for slug in ["tutorial/%slug", "tutorial/%%/x", "tutorial/%"] {
            let mut def = PostTypeDef::new("tutorial").unwrap();
            def.rewrite_slug = Some(slug.to_owned());
            assert_eq!(
                def.validate(),
                Err(PostTypeDefError::InvalidRewriteSlug {
                    slug: slug.to_owned()
                })
            );
        }
    }

    #[test]
    fn archive_slug_with_percent_is_rejected() {
        // Archive bases are literal paths: a `%tag%` there would never expand.
        let mut def = PostTypeDef::new("tutorial").unwrap();
        def.has_archive = true;
        def.archive_slug = Some("%tutorial%".to_owned());
        assert_eq!(
            def.validate(),
            Err(PostTypeDefError::InvalidArchiveSlug {
                slug: "%tutorial%".to_owned()
            })
        );
    }

    #[test]
    fn archive_slug_with_space_is_rejected() {
        let mut def = PostTypeDef::new("tutorial").unwrap();
        def.has_archive = true;
        def.archive_slug = Some("tuto riales".to_owned());
        assert_eq!(
            def.validate(),
            Err(PostTypeDefError::InvalidArchiveSlug {
                slug: "tuto riales".to_owned()
            })
        );
    }

    #[test]
    fn taxonomy_new_accepts_known_format() {
        let def = TaxonomyDef::new("tema", vec!["tutorial".to_owned()]).unwrap();
        assert_eq!(def.name, "tema");
        assert_eq!(def.label, "tema");
        assert_eq!(def.object_types, vec!["tutorial".to_owned()]);
        assert!(!def.hierarchical);
        assert!(def.public);
        assert!(def.show_in_rest);
        assert_eq!(def.rewrite_slug, None);
        assert_eq!(def.rest_base, None);
    }

    #[test]
    fn taxonomy_new_rejects_empty_name() {
        assert_eq!(
            TaxonomyDef::new("", vec!["post".to_owned()]),
            Err(TaxonomyDefError::EmptyName)
        );
    }

    #[test]
    fn taxonomy_new_rejects_invalid_name() {
        assert_eq!(
            TaxonomyDef::new("Tema", vec!["post".to_owned()]),
            Err(TaxonomyDefError::InvalidName {
                name: "Tema".to_owned()
            })
        );
    }

    #[test]
    fn taxonomy_new_rejects_name_longer_than_thirty_two() {
        let name = "a".repeat(33);
        assert_eq!(
            TaxonomyDef::new(&name, vec!["post".to_owned()]),
            Err(TaxonomyDefError::InvalidName { name })
        );
    }

    #[test]
    fn taxonomy_new_rejects_malformed_object_type() {
        assert_eq!(
            TaxonomyDef::new("tema", vec!["Not Valid".to_owned()]),
            Err(TaxonomyDefError::UnknownObjectType {
                post_type: "Not Valid".to_owned()
            })
        );
    }
}
