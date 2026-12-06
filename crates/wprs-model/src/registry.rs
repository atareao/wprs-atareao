//! Core registrations from wp-includes/post.php::create_initial_post_types,
//! taxonomy.php::create_initial_taxonomies and the core post statuses, as
//! resolved by register_post_type/register_taxonomy/register_post_status for a
//! plain-permalink single site. Only the properties the query and request
//! layers read are kept; labels, capabilities and REST settings are not.
//! `query:registry` compares these tables with the PHP runtime registry.
//!
//! Plugins contribute custom post types and taxonomies at boot through
//! [`install_content`]; the built-in tables stay immutable and the dynamic
//! entries live in a process-global overlay consulted by [`post_type`],
//! [`taxonomy`] and [`object_taxonomies`].

use std::fmt;
use std::sync::OnceLock;

use crate::post_defs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostType {
    pub name: &'static str,
    pub public: bool,
    pub publicly_queryable: bool,
    pub exclude_from_search: bool,
    pub hierarchical: bool,
    /// `query_var`; None is `false`.
    pub query_var: Option<&'static str>,
    pub has_archive: bool,
    pub builtin: bool,
}

/// Archive bases owned by WordPress core. A plugin archive must not reuse one,
/// or it shadows the built-in rewrite (categories, tags, author, search, feeds,
/// pagination, oEmbed, REST and the admin/includes paths).
pub const RESERVED_ARCHIVE_BASES: &[&str] = &[
    "category",
    "tag",
    "author",
    "search",
    "feed",
    "page",
    "embed",
    "wp-json",
    "wp-admin",
    "wp-content",
    "wp-includes",
];

const fn hidden(name: &'static str, query_var: Option<&'static str>) -> PostType {
    PostType {
        name,
        public: false,
        publicly_queryable: false,
        exclude_from_search: true,
        hierarchical: false,
        query_var,
        has_archive: false,
        builtin: true,
    }
}

pub const POST_TYPES: &[PostType] = &[
    PostType {
        name: "post",
        public: true,
        publicly_queryable: true,
        exclude_from_search: false,
        hierarchical: false,
        query_var: None,
        has_archive: false,
        builtin: true,
    },
    PostType {
        name: "page",
        public: true,
        publicly_queryable: false,
        exclude_from_search: false,
        hierarchical: true,
        query_var: None,
        has_archive: false,
        builtin: true,
    },
    PostType {
        name: "attachment",
        public: true,
        publicly_queryable: true,
        exclude_from_search: false,
        hierarchical: false,
        query_var: None,
        has_archive: false,
        builtin: true,
    },
    hidden("revision", None),
    hidden("nav_menu_item", None),
    hidden("custom_css", None),
    hidden("customize_changeset", None),
    hidden("oembed_cache", None),
    hidden("user_request", None),
    hidden("wp_block", Some("wp_block")),
    hidden("wp_template", Some("wp_template")),
    hidden("wp_template_part", Some("wp_template_part")),
    hidden("wp_global_styles", Some("wp_global_styles")),
    hidden("wp_navigation", Some("wp_navigation")),
    hidden("wp_font_family", None),
    hidden("wp_font_face", None),
];

/// Errors produced while installing plugin content definitions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentInstallError {
    /// [`install_content`] was called after the overlay was already populated.
    AlreadyInstalled,
    /// Two definitions in the same batch share a name.
    Duplicate {
        /// The duplicated key.
        name: String,
    },
    /// A definition collides with a built-in post type or taxonomy.
    ConflictsWithBuiltin {
        /// The conflicting key.
        name: String,
    },
    /// A post type declares an `archive_slug` without `has_archive`.
    ArchiveSlugWithoutArchive {
        /// The post type declaring the slug.
        name: String,
    },
    /// Two post types produce the same archive base, or one shadows a built-in
    /// post type name.
    DuplicateArchiveSlug {
        /// The duplicated archive base.
        slug: String,
    },
    /// A post type with `has_archive` derives its archive base from a
    /// `rewrite_slug` that still carries a `%tag%` placeholder, which cannot
    /// appear literally in the archive rewrite rules or link.
    InvalidArchiveSlug {
        /// The offending archive base.
        slug: String,
    },
    /// A post type definition fails its own `validate` (bad name, REST base,
    /// rewrite slug or archive slug). Reported before the registry is mutated.
    InvalidDefinition {
        /// Post type key of the offending definition.
        name: String,
        /// Human-readable reason, from [`post_defs::PostTypeDefError`].
        reason: String,
    },
}

impl fmt::Display for ContentInstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyInstalled => write!(f, "content registry was already installed"),
            Self::Duplicate { name } => write!(f, "{name:?} is declared more than once"),
            Self::ConflictsWithBuiltin { name } => {
                write!(
                    f,
                    "{name:?} conflicts with a built-in post type or taxonomy"
                )
            }
            Self::ArchiveSlugWithoutArchive { name } => {
                write!(
                    f,
                    "post type {name:?} declares an archive slug without has_archive"
                )
            }
            Self::DuplicateArchiveSlug { slug } => {
                write!(f, "archive slug {slug:?} is already in use")
            }
            Self::InvalidArchiveSlug { slug } => {
                write!(
                    f,
                    "archive base {slug:?} contains a rewrite placeholder and cannot be used literally"
                )
            }
            Self::InvalidDefinition { name, reason } => {
                write!(f, "invalid post type {name:?}: {reason}")
            }
        }
    }
}

impl std::error::Error for ContentInstallError {}

/// Dynamic post types and taxonomies installed once at boot.
struct ExtraRegistry {
    post_types: Vec<PostType>,
    /// The declarative definitions behind [`Self::post_types`]. The rewrite and
    /// permalink layers need `rewrite_slug`/`archive_slug`, which the compact
    /// [`PostType`] table does not carry.
    post_type_defs: Vec<post_defs::PostTypeDef>,
    taxonomies: Vec<Taxonomy>,
}

static EXTRA: OnceLock<ExtraRegistry> = OnceLock::new();

/// Leaks process-lifetime memory: `PostType`/`Taxonomy` store `&'static str`
/// and content definitions are installed exactly once at boot.
fn leak(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

/// WordPress's archive base for a CPT: the explicit `archive_slug`, else the
/// permalink base (`rewrite_slug` or the type name).
fn archive_base(def: &post_defs::PostTypeDef) -> String {
    def.archive_slug
        .clone()
        .or_else(|| def.rewrite_slug.clone())
        .unwrap_or_else(|| def.name.clone())
}

/// Installs the post types and taxonomies contributed by plugins. Called once
/// at boot; later calls fail with [`ContentInstallError::AlreadyInstalled`].
///
/// Every check runs before the registry is mutated, so a rejected batch leaves
/// it untouched (atomic install). The order is: per-definition validation,
/// builtin conflicts, duplicate names, then archive bases. Duplicate names are
/// reported before archive clashes so the root cause is not masked.
pub fn install_content(defs: &post_defs::ContentDefs) -> Result<(), ContentInstallError> {
    for def in &defs.post_types {
        def.validate()
            .map_err(|error| ContentInstallError::InvalidDefinition {
                name: def.name.clone(),
                reason: error.to_string(),
            })?;
    }
    for def in &defs.post_types {
        if POST_TYPES.iter().any(|t| t.name == def.name.as_str()) {
            return Err(ContentInstallError::ConflictsWithBuiltin {
                name: def.name.clone(),
            });
        }
    }
    for def in &defs.taxonomies {
        if TAXONOMIES.iter().any(|t| t.name == def.name.as_str()) {
            return Err(ContentInstallError::ConflictsWithBuiltin {
                name: def.name.clone(),
            });
        }
    }
    for (index, def) in defs.post_types.iter().enumerate() {
        if defs.post_types[..index]
            .iter()
            .any(|prev| prev.name == def.name)
        {
            return Err(ContentInstallError::Duplicate {
                name: def.name.clone(),
            });
        }
    }
    for (index, def) in defs.taxonomies.iter().enumerate() {
        if defs.taxonomies[..index]
            .iter()
            .any(|prev| prev.name == def.name)
        {
            return Err(ContentInstallError::Duplicate {
                name: def.name.clone(),
            });
        }
    }
    // A CPT's archive lives at `archive_base` and only exists with
    // `has_archive`; two types cannot share it, nor shadow a built-in name or a
    // reserved core base.
    let mut archive_bases: Vec<String> = Vec::new();
    for def in &defs.post_types {
        if def.archive_slug.is_some() && !def.has_archive {
            return Err(ContentInstallError::ArchiveSlugWithoutArchive {
                name: def.name.clone(),
            });
        }
        if !def.has_archive {
            continue;
        }
        let base = archive_base(def);
        if base.contains('%') {
            return Err(ContentInstallError::InvalidArchiveSlug { slug: base });
        }
        if RESERVED_ARCHIVE_BASES.contains(&base.as_str())
            || POST_TYPES.iter().any(|t| t.name == base)
            || archive_bases.contains(&base)
        {
            return Err(ContentInstallError::DuplicateArchiveSlug { slug: base });
        }
        archive_bases.push(base);
    }
    if EXTRA.get().is_some() {
        return Err(ContentInstallError::AlreadyInstalled);
    }

    let post_types: Vec<PostType> = defs
        .post_types
        .iter()
        .map(|def| PostType {
            name: leak(def.name.clone()),
            public: def.public,
            publicly_queryable: def.publicly_queryable,
            exclude_from_search: def.exclude_from_search,
            hierarchical: def.hierarchical,
            query_var: def.query_var.clone().map(leak),
            has_archive: def.has_archive,
            builtin: false,
        })
        .collect();
    let taxonomies: Vec<Taxonomy> = defs
        .taxonomies
        .iter()
        .map(|def| {
            let object_type: &'static [&'static str] = Box::leak(
                def.object_types
                    .iter()
                    .map(|object_type| leak(object_type.clone()))
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            );
            Taxonomy {
                name: leak(def.name.clone()),
                public: def.public,
                publicly_queryable: def.public,
                hierarchical: def.hierarchical,
                query_var: Some(leak(def.name.clone())),
                rewrite_hierarchical: def.hierarchical,
                object_type,
            }
        })
        .collect();

    EXTRA
        .set(ExtraRegistry {
            post_types,
            post_type_defs: defs.post_types.clone(),
            taxonomies,
        })
        .map_err(|_| ContentInstallError::AlreadyInstalled)
}

/// Built-in post types followed by the ones installed from plugins.
pub fn all_post_types() -> impl Iterator<Item = &'static PostType> {
    POST_TYPES.iter().chain(
        EXTRA
            .get()
            .into_iter()
            .flat_map(|extra| extra.post_types.iter()),
    )
}

/// Declarative definitions of the post types installed from plugins, in
/// registration order. Built-in types have no [`post_defs::PostTypeDef`].
pub fn all_post_type_defs() -> impl Iterator<Item = &'static post_defs::PostTypeDef> {
    EXTRA
        .get()
        .into_iter()
        .flat_map(|extra| extra.post_type_defs.iter())
}

/// The installed definition for `name`, or `None` for a built-in or unknown
/// post type. Used by the rewrite and permalink layers for `rewrite_slug` and
/// `archive_slug`.
pub fn post_type_def(name: &[u8]) -> Option<&'static post_defs::PostTypeDef> {
    EXTRA
        .get()?
        .post_type_defs
        .iter()
        .find(|def| def.name.as_bytes() == name)
}

/// Built-in taxonomies followed by the ones installed from plugins.
pub fn all_taxonomies() -> impl Iterator<Item = &'static Taxonomy> {
    TAXONOMIES.iter().chain(
        EXTRA
            .get()
            .into_iter()
            .flat_map(|extra| extra.taxonomies.iter()),
    )
}

pub fn post_type(name: &[u8]) -> Option<&'static PostType> {
    POST_TYPES
        .iter()
        .find(|t| t.name.as_bytes() == name)
        .or_else(|| {
            EXTRA
                .get()?
                .post_types
                .iter()
                .find(|t| t.name.as_bytes() == name)
        })
}

/// post.php::is_post_type_viewable.
pub fn is_post_type_viewable(t: &PostType) -> bool {
    if t.builtin {
        t.public
    } else {
        t.publicly_queryable
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taxonomy {
    pub name: &'static str,
    pub public: bool,
    pub publicly_queryable: bool,
    pub hierarchical: bool,
    pub query_var: Option<&'static str>,
    /// `rewrite['hierarchical']`; rewrite is false without permalinks except
    /// for the category/post_tag/post_format arrays core always keeps.
    pub rewrite_hierarchical: bool,
    pub object_type: &'static [&'static str],
}

pub const TAXONOMIES: &[Taxonomy] = &[
    Taxonomy {
        name: "category",
        public: true,
        publicly_queryable: true,
        hierarchical: true,
        query_var: Some("category_name"),
        rewrite_hierarchical: true,
        object_type: &["post"],
    },
    Taxonomy {
        name: "post_tag",
        public: true,
        publicly_queryable: true,
        hierarchical: false,
        query_var: Some("tag"),
        rewrite_hierarchical: false,
        object_type: &["post"],
    },
    Taxonomy {
        name: "nav_menu",
        public: false,
        publicly_queryable: false,
        hierarchical: false,
        query_var: None,
        rewrite_hierarchical: false,
        object_type: &["nav_menu_item"],
    },
    Taxonomy {
        name: "link_category",
        public: false,
        publicly_queryable: false,
        hierarchical: false,
        query_var: None,
        rewrite_hierarchical: false,
        object_type: &["link"],
    },
    Taxonomy {
        name: "post_format",
        public: true,
        publicly_queryable: true,
        hierarchical: false,
        query_var: Some("post_format"),
        rewrite_hierarchical: false,
        object_type: &["post"],
    },
    Taxonomy {
        name: "wp_theme",
        public: false,
        publicly_queryable: false,
        hierarchical: false,
        query_var: None,
        rewrite_hierarchical: false,
        object_type: &["wp_template", "wp_template_part", "wp_global_styles"],
    },
    Taxonomy {
        name: "wp_template_part_area",
        public: false,
        publicly_queryable: false,
        hierarchical: false,
        query_var: None,
        rewrite_hierarchical: false,
        object_type: &["wp_template_part"],
    },
    Taxonomy {
        name: "wp_pattern_category",
        public: false,
        publicly_queryable: false,
        hierarchical: false,
        query_var: None,
        rewrite_hierarchical: false,
        object_type: &["wp_block"],
    },
];

pub fn taxonomy(name: &[u8]) -> Option<&'static Taxonomy> {
    TAXONOMIES
        .iter()
        .find(|t| t.name.as_bytes() == name)
        .or_else(|| {
            EXTRA
                .get()?
                .taxonomies
                .iter()
                .find(|t| t.name.as_bytes() == name)
        })
}

/// taxonomy.php::get_object_taxonomies for a post type name.
pub fn object_taxonomies(post_type: &str) -> Vec<&'static str> {
    all_taxonomies()
        .filter(|t| t.object_type.contains(&post_type))
        .map(|t| t.name)
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostStatus {
    pub name: &'static str,
    pub public: bool,
    pub protected: bool,
    pub private: bool,
    pub internal: bool,
    pub exclude_from_search: bool,
    pub show_in_admin_all_list: bool,
}

const fn status(name: &'static str, flags: (bool, bool, bool, bool, bool, bool)) -> PostStatus {
    PostStatus {
        name,
        public: flags.0,
        protected: flags.1,
        private: flags.2,
        internal: flags.3,
        exclude_from_search: flags.4,
        show_in_admin_all_list: flags.5,
    }
}

/// Registration order is significant: WP_Query iterates get_post_stati().
pub const POST_STATUSES: &[PostStatus] = &[
    status("publish", (true, false, false, false, false, true)),
    status("future", (false, true, false, false, false, true)),
    status("draft", (false, true, false, false, false, true)),
    status("pending", (false, true, false, false, false, true)),
    status("private", (false, false, true, false, false, true)),
    status("trash", (false, false, false, true, true, false)),
    status("auto-draft", (false, false, false, true, true, false)),
    status("inherit", (false, false, false, true, false, false)),
    status("request-pending", (false, false, false, true, false, false)),
    status(
        "request-confirmed",
        (false, false, false, true, false, false),
    ),
    status("request-failed", (false, false, false, true, false, false)),
    status(
        "request-completed",
        (false, false, false, true, false, false),
    ),
];

pub fn post_status(name: &[u8]) -> Option<&'static PostStatus> {
    POST_STATUSES.iter().find(|s| s.name.as_bytes() == name)
}
