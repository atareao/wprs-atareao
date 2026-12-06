//! Plugin trait, metadata, registry, SDK version check, and panic isolation (SPEC §9.4–9.5).

use std::{
    any::Any,
    collections::{HashMap, HashSet},
    fmt,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use wprs_model::post_defs::{ContentDefs, ContentDefsError, PostTypeDef, TaxonomyDef};

pub use wprs_model::block_defs::BlockDef;

/// Current `wprs-sdk` crate version, checked against plugin manifests and metadata.
pub const SDK_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Metadata describing a compiled-in Rust WordPress plugin.
///
/// Matches WordPress's `get_plugin_data()` header keys and `[package.metadata.wprs]`
/// in `wp-content/plugins/<slug>/Cargo.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginMeta {
    /// Folder slug under `wp-content/plugins/<slug>` (e.g. `"reading-time"`).
    pub slug: String,
    /// WordPress plugin file identifier (e.g. `"reading-time/reading-time.php"` or `"reading-time/lib.rs"`).
    pub file: String,
    /// Human-readable plugin name (e.g. `"Reading Time"`).
    pub name: String,
    /// Plugin version string (e.g. `"1.0.0"`).
    pub version: String,
    /// Short description shown on `wp-admin/plugins.php` and `/wp/v2/plugins`.
    pub description: String,
    /// Plugin author name.
    pub author: String,
    /// Author homepage URL.
    pub author_uri: String,
    /// Plugin homepage URL.
    pub plugin_uri: String,
    /// i18n text domain (defaults to `slug`).
    pub text_domain: String,
    /// Minimum WordPress version required (e.g. `"6.5"`).
    pub requires_wp: String,
    /// Minimum PHP version metadata (kept for WordPress API compatibility).
    pub requires_php: String,
    /// `wprs-sdk` version this plugin was written against (SPEC §9.5).
    pub sdk_version: String,
}

impl PluginMeta {
    /// Construct minimal metadata for a plugin with conventional defaults.
    pub fn new(
        slug: impl Into<String>,
        name: impl Into<String>,
        version: impl Into<String>,
    ) -> Self {
        let slug = slug.into();
        let file = format!("{slug}/{slug}.php");
        let text_domain = slug.clone();
        Self {
            slug,
            file,
            name: name.into(),
            version: version.into(),
            description: String::new(),
            author: String::new(),
            author_uri: String::new(),
            plugin_uri: String::new(),
            text_domain,
            requires_wp: "7.1".into(),
            requires_php: String::new(),
            sdk_version: SDK_VERSION.into(),
        }
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    pub fn with_author(mut self, author: impl Into<String>) -> Self {
        self.author = author.into();
        self
    }

    pub fn with_text_domain(mut self, text_domain: impl Into<String>) -> Self {
        self.text_domain = text_domain.into();
        self
    }

    pub fn with_file(mut self, file: impl Into<String>) -> Self {
        self.file = file.into();
        self
    }

    pub fn with_sdk_version(mut self, sdk_version: impl Into<String>) -> Self {
        self.sdk_version = sdk_version.into();
        self
    }
}

/// Trait implemented by every compiled-in WPRS plugin (SPEC §9.4).
///
/// `C` is the request context (`Ctx` in the `wprs` server, or a test context in
/// unit tests). Implementations must be `Send + Sync` because the registry is
/// shared across worker threads while `load` runs on each request's owned `C`.
pub trait Plugin<C>: Send + Sync {
    /// Static metadata surfaced in `wp-admin/plugins.php`, `/wp/v2/plugins`, and `wprs wp plugin`.
    fn meta(&self) -> PluginMeta;

    /// Runs once when the plugin is activated (`register_activation_hook`).
    fn activate(&self, _cx: &mut C) {}

    /// Runs once when the plugin is deactivated (`register_deactivation_hook`).
    fn deactivate(&self, _cx: &mut C) {}

    /// Runs once when the plugin is uninstalled (`register_uninstall_hook`).
    fn uninstall(&self, _cx: &mut C) {}

    /// Runs on each request when the plugin is active to register hooks, blocks,
    /// shortcodes, REST routes, and admin screens.
    fn load(&self, cx: &mut C);

    /// Custom post types this plugin contributes. Called once at boot, before
    /// any request is served; not on every request.
    fn post_types(&self) -> Vec<PostTypeDef> {
        Vec::new()
    }

    /// Custom taxonomies this plugin contributes. Called once at boot, before
    /// any request is served; not on every request.
    fn taxonomies(&self) -> Vec<TaxonomyDef> {
        Vec::new()
    }

    /// Block types this plugin declares. Default: none.
    fn blocks(&self) -> Vec<BlockDef> {
        Vec::new()
    }

    /// Script and style assets this plugin contributes. Default: none.
    fn assets(&self) -> Vec<Asset> {
        Vec::new()
    }
}

/// Where an asset is enqueued: the public front end, the block editor, or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetScope {
    /// Enqueued only on public front-end requests (`wp_enqueue_scripts`).
    Front,
    /// Enqueued only in the block editor (`enqueue_block_editor_assets`).
    Editor,
    /// Enqueued on both the front end and the block editor.
    Both,
}

/// A JavaScript asset a plugin can enqueue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptAsset {
    /// WordPress script handle (unique per plugin).
    pub handle: &'static str,
    /// Path relative to the plugin directory; published under
    /// `/wp-content/plugins/<slug>/<src>`.
    pub src: &'static str,
    /// Handles this script depends on.
    pub deps: &'static [&'static str],
    /// Whether to print the script in the document footer.
    pub in_footer: bool,
    /// Front end, editor, or both.
    pub scope: AssetScope,
    /// With `Some(block)`, only enqueued when the queried post content contains
    /// `<!-- wp:<block>`.
    pub for_block: Option<&'static str>,
}

/// A stylesheet asset a plugin can enqueue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleAsset {
    /// WordPress style handle (unique per plugin).
    pub handle: &'static str,
    /// Path relative to the plugin directory; published under
    /// `/wp-content/plugins/<slug>/<src>`.
    pub src: &'static str,
    /// Handles this style depends on.
    pub deps: &'static [&'static str],
    /// Front end, editor, or both.
    pub scope: AssetScope,
    /// With `Some(block)`, only enqueued when the queried post content contains
    /// `<!-- wp:<block>`.
    pub for_block: Option<&'static str>,
}

/// Either a script or a style asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asset {
    Script(ScriptAsset),
    Style(StyleAsset),
}

/// Errors produced by plugin registration, version validation, or isolated execution.
///
/// `#[non_exhaustive]`: new failure modes may be added without a breaking
/// change, so callers must use a wildcard arm when matching exhaustively.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PluginError {
    DuplicateSlug(String),
    DuplicateFile(String),
    /// Two active plugins declare a block with the same `name`.
    DuplicateBlock(String),
    NotFound(String),
    IncompatibleSdk {
        slug: String,
        required: String,
        current: String,
    },
    Panicked {
        slug: String,
        phase: &'static str,
        message: String,
    },
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateSlug(slug) => write!(f, "duplicate plugin slug: {slug}"),
            Self::DuplicateFile(file) => write!(f, "duplicate plugin file: {file}"),
            Self::DuplicateBlock(name) => write!(f, "duplicate block name: {name}"),
            Self::NotFound(id) => write!(f, "plugin not found: {id}"),
            Self::IncompatibleSdk {
                slug,
                required,
                current,
            } => write!(
                f,
                "plugin {slug:?} requires wprs-sdk {required}, but server uses {current}"
            ),
            Self::Panicked {
                slug,
                phase,
                message,
            } => write!(f, "plugin {slug:?} panicked during {phase}: {message}"),
        }
    }
}

impl std::error::Error for PluginError {}

/// Check semver compatibility between a plugin's required `wprs-sdk` version and `current`.
///
/// Follows Cargo's caret compatibility rule: for `0.y.z`, major and minor must match
/// and patch must be `>=` required; for `>= 1.0.0`, major must match and `(minor, patch)`
/// must be `>=` required.
pub fn is_sdk_compatible(required: &str, current: &str) -> bool {
    let parse = |s: &str| -> Option<(u64, u64, u64)> {
        let s = s.trim().trim_start_matches('^').trim_start_matches('=');
        let mut parts = s.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().unwrap_or("0").parse().ok()?;
        let patch = parts
            .next()
            .unwrap_or("0")
            .split(['-', '+'])
            .next()
            .unwrap_or("0")
            .parse()
            .ok()?;
        Some((major, minor, patch))
    };
    let (Some((req_maj, req_min, req_pat)), Some((cur_maj, cur_min, cur_pat))) =
        (parse(required), parse(current))
    else {
        return required.trim() == current.trim();
    };
    if req_maj == 0 {
        cur_maj == 0 && cur_min == req_min && cur_pat >= req_pat
    } else {
        cur_maj == req_maj && (cur_min, cur_pat) >= (req_min, req_pat)
    }
}

fn panic_message(payload: Box<dyn Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic payload".to_owned()
    }
}

/// Run a plugin callback inside a panic boundary so a faulty plugin returns an
/// error rather than taking down the server process (SPEC §9.5).
pub fn run_isolated<R>(
    slug: &str,
    phase: &'static str,
    f: impl FnOnce() -> R,
) -> Result<R, PluginError> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|payload| PluginError::Panicked {
        slug: slug.to_owned(),
        phase,
        message: panic_message(payload),
    })
}

/// Immutable-at-serve registry of compiled-in plugins.
pub struct PluginRegistry<C> {
    plugins: Vec<(PluginMeta, Arc<dyn Plugin<C>>)>,
    by_slug: HashMap<String, usize>,
    by_file: HashMap<String, usize>,
}

impl<C> Default for PluginRegistry<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C> PluginRegistry<C> {
    pub fn new() -> Self {
        Self {
            plugins: Vec::new(),
            by_slug: HashMap::new(),
            by_file: HashMap::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    /// Register a compiled-in plugin, rejecting duplicate slugs/files and
    /// incompatible `wprs-sdk` version pins (SPEC §9.5).
    pub fn register(&mut self, plugin: Arc<dyn Plugin<C>>) -> Result<(), PluginError> {
        let meta = plugin.meta();
        if !is_sdk_compatible(&meta.sdk_version, SDK_VERSION) {
            return Err(PluginError::IncompatibleSdk {
                slug: meta.slug,
                required: meta.sdk_version,
                current: SDK_VERSION.to_owned(),
            });
        }
        if self.by_slug.contains_key(&meta.slug) {
            return Err(PluginError::DuplicateSlug(meta.slug));
        }
        if self.by_file.contains_key(&meta.file) {
            return Err(PluginError::DuplicateFile(meta.file));
        }
        let idx = self.plugins.len();
        self.by_slug.insert(meta.slug.clone(), idx);
        self.by_file.insert(meta.file.clone(), idx);
        self.plugins.push((meta, plugin));
        Ok(())
    }

    /// Return metadata for all registered plugins in registration order.
    pub fn list(&self) -> Vec<PluginMeta> {
        self.plugins.iter().map(|(meta, _)| meta.clone()).collect()
    }

    /// Look up a plugin by its WordPress plugin file (`"slug/slug.php"`) or slug (`"slug"`).
    pub fn get(&self, file_or_slug: &str) -> Option<&Arc<dyn Plugin<C>>> {
        let idx = self
            .by_file
            .get(file_or_slug)
            .or_else(|| self.by_slug.get(file_or_slug))?;
        Some(&self.plugins[*idx].1)
    }

    /// Look up plugin metadata by file or slug.
    pub fn meta(&self, file_or_slug: &str) -> Option<&PluginMeta> {
        let idx = self
            .by_file
            .get(file_or_slug)
            .or_else(|| self.by_slug.get(file_or_slug))?;
        Some(&self.plugins[*idx].0)
    }

    /// Invoke a plugin's activation hook inside a panic boundary.
    pub fn activate(&self, file_or_slug: &str, cx: &mut C) -> Result<(), PluginError> {
        let idx = self
            .by_file
            .get(file_or_slug)
            .or_else(|| self.by_slug.get(file_or_slug))
            .copied()
            .ok_or_else(|| PluginError::NotFound(file_or_slug.to_owned()))?;
        let (meta, plugin) = &self.plugins[idx];
        run_isolated(&meta.slug, "activate", || plugin.activate(cx))
    }

    /// Invoke a plugin's deactivation hook inside a panic boundary.
    pub fn deactivate(&self, file_or_slug: &str, cx: &mut C) -> Result<(), PluginError> {
        let idx = self
            .by_file
            .get(file_or_slug)
            .or_else(|| self.by_slug.get(file_or_slug))
            .copied()
            .ok_or_else(|| PluginError::NotFound(file_or_slug.to_owned()))?;
        let (meta, plugin) = &self.plugins[idx];
        run_isolated(&meta.slug, "deactivate", || plugin.deactivate(cx))
    }

    /// Invoke a plugin's uninstall hook inside a panic boundary.
    pub fn uninstall(&self, file_or_slug: &str, cx: &mut C) -> Result<(), PluginError> {
        let idx = self
            .by_file
            .get(file_or_slug)
            .or_else(|| self.by_slug.get(file_or_slug))
            .copied()
            .ok_or_else(|| PluginError::NotFound(file_or_slug.to_owned()))?;
        let (meta, plugin) = &self.plugins[idx];
        run_isolated(&meta.slug, "uninstall", || plugin.uninstall(cx))
    }

    /// Load all active plugins in `active_files` order. Any plugin panic is
    /// caught and returned in the error list without aborting subsequent plugins.
    pub fn load_active(&self, active_files: &[String], cx: &mut C) -> Vec<PluginError> {
        let mut errors = Vec::new();
        for file in active_files {
            let Some(&idx) = self.by_file.get(file).or_else(|| self.by_slug.get(file)) else {
                continue;
            };
            let (meta, plugin) = &self.plugins[idx];
            if let Err(err) = run_isolated(&meta.slug, "load", || plugin.load(cx)) {
                errors.push(err);
            }
        }
        errors
    }

    /// Aggregate the block definitions declared by every active plugin, in
    /// `active_files` order. A block name declared twice is
    /// [`PluginError::DuplicateBlock`]; a plugin whose `blocks()` panics yields
    /// [`PluginError::Panicked`] with phase `"blocks"`.
    pub fn block_defs_active(&self, active_files: &[String]) -> Result<Vec<BlockDef>, PluginError> {
        let mut defs: Vec<BlockDef> = Vec::new();
        for file in active_files {
            let Some(&idx) = self.by_file.get(file).or_else(|| self.by_slug.get(file)) else {
                continue;
            };
            let (meta, plugin) = &self.plugins[idx];
            let declared = run_isolated(&meta.slug, "blocks", || plugin.blocks())?;
            for def in declared {
                if defs.iter().any(|existing| existing.name == def.name) {
                    return Err(PluginError::DuplicateBlock(def.name.to_owned()));
                }
                // The owning plugin always wins: the folder served under
                // `/wp-content/plugins/<slug>/` is the plugin slug, never the
                // block namespace. A `plugin_slug` the plugin set in its
                // `BlockDef` is overwritten here.
                defs.push(BlockDef {
                    plugin_slug: meta.slug.clone(),
                    ..def
                });
            }
        }
        Ok(defs)
    }

    /// Aggregate the post types and taxonomies declared by every registered
    /// plugin, rejecting duplicates, built-in collisions and taxonomies
    /// attached to post types that no built-in or plugin declares.
    pub fn content_defs(&self) -> Result<ContentDefs, ContentDefsError> {
        let mut post_types: Vec<(PostTypeDef, String)> = Vec::new();
        let mut taxonomies: Vec<(TaxonomyDef, String)> = Vec::new();
        for (meta, plugin) in &self.plugins {
            for def in plugin.post_types() {
                def.validate().map_err(ContentDefsError::InvalidPostType)?;
                if wprs_model::registry::post_type(def.name.as_bytes()).is_some() {
                    return Err(ContentDefsError::ConflictsWithBuiltin { name: def.name });
                }
                post_types.push((def, meta.slug.clone()));
            }
            for def in plugin.taxonomies() {
                def.validate().map_err(ContentDefsError::InvalidTaxonomy)?;
                if wprs_model::registry::taxonomy(def.name.as_bytes()).is_some() {
                    return Err(ContentDefsError::ConflictsWithBuiltin { name: def.name });
                }
                taxonomies.push((def, meta.slug.clone()));
            }
        }

        if let Some((name, owners)) =
            first_duplicate(post_types.iter().map(|(def, owner)| (&def.name, owner)))
        {
            return Err(ContentDefsError::DuplicatePostType { name, owners });
        }
        if let Some((name, owners)) =
            first_duplicate(taxonomies.iter().map(|(def, owner)| (&def.name, owner)))
        {
            return Err(ContentDefsError::DuplicateTaxonomy { name, owners });
        }

        let known: HashSet<&str> = wprs_model::registry::POST_TYPES
            .iter()
            .map(|builtin| builtin.name)
            .chain(post_types.iter().map(|(def, _)| def.name.as_str()))
            .collect();
        for (def, _) in &taxonomies {
            if let Some(missing) = def
                .object_types
                .iter()
                .find(|object_type| !known.contains(object_type.as_str()))
            {
                return Err(ContentDefsError::InvalidTaxonomy(
                    wprs_model::post_defs::TaxonomyDefError::UnknownObjectType {
                        post_type: missing.clone(),
                    },
                ));
            }
        }

        Ok(ContentDefs {
            post_types: post_types.into_iter().map(|(def, _)| def).collect(),
            taxonomies: taxonomies.into_iter().map(|(def, _)| def).collect(),
        })
    }
}

/// Return the first name declared more than once, with its owners in order.
fn first_duplicate<'a>(
    entries: impl Iterator<Item = (&'a String, &'a String)>,
) -> Option<(String, Vec<String>)> {
    let entries: Vec<(&str, &str)> = entries
        .map(|(name, owner)| (name.as_str(), owner.as_str()))
        .collect();
    for (index, (name, _)) in entries.iter().enumerate() {
        if entries[..index].iter().any(|(other, _)| other == name) {
            continue;
        }
        let owners: Vec<String> = entries
            .iter()
            .filter(|(other, _)| other == name)
            .map(|(_, owner)| (*owner).to_owned())
            .collect();
        if owners.len() > 1 {
            return Some(((*name).to_owned(), owners));
        }
    }
    None
}

#[cfg(test)]
mod content_defs_tests {
    use super::*;
    use wprs_model::post_defs::{
        ContentDefs, ContentDefsError, PostTypeDef, PostTypeDefError, TaxonomyDef, TaxonomyDefError,
    };

    struct TestPlugin {
        meta: PluginMeta,
        post_types: Vec<PostTypeDef>,
        taxonomies: Vec<TaxonomyDef>,
        blocks: Vec<BlockDef>,
    }

    impl TestPlugin {
        fn new(slug: &str) -> Self {
            Self {
                meta: PluginMeta::new(slug, slug, "1.0.0"),
                post_types: Vec::new(),
                taxonomies: Vec::new(),
                blocks: Vec::new(),
            }
        }

        fn with_post_type(mut self, def: PostTypeDef) -> Self {
            self.post_types.push(def);
            self
        }

        fn with_taxonomy(mut self, def: TaxonomyDef) -> Self {
            self.taxonomies.push(def);
            self
        }

        fn with_block(mut self, block: BlockDef) -> Self {
            self.blocks.push(block);
            self
        }
    }

    impl Plugin<()> for TestPlugin {
        fn meta(&self) -> PluginMeta {
            self.meta.clone()
        }

        fn load(&self, _cx: &mut ()) {}

        fn post_types(&self) -> Vec<PostTypeDef> {
            self.post_types.clone()
        }

        fn taxonomies(&self) -> Vec<TaxonomyDef> {
            self.taxonomies.clone()
        }

        fn blocks(&self) -> Vec<BlockDef> {
            self.blocks.clone()
        }
    }

    fn registry(plugins: Vec<TestPlugin>) -> PluginRegistry<()> {
        let mut registry = PluginRegistry::new();
        for plugin in plugins {
            registry
                .register(Arc::new(plugin))
                .expect("test plugin registers");
        }
        registry
    }

    #[test]
    fn content_defs_aggregates_declared_types_and_taxonomies() {
        let registry = registry(vec![
            TestPlugin::new("academy")
                .with_post_type(PostTypeDef::new("tutorial").unwrap())
                .with_taxonomy(TaxonomyDef::new("tema", vec!["tutorial".to_owned()]).unwrap()),
        ]);

        let defs = registry.content_defs().unwrap();

        assert_eq!(
            defs,
            ContentDefs {
                post_types: vec![PostTypeDef::new("tutorial").unwrap()],
                taxonomies: vec![TaxonomyDef::new("tema", vec!["tutorial".to_owned()]).unwrap()],
            }
        );
    }

    #[test]
    fn content_defs_rejects_post_type_declared_by_two_plugins() {
        let registry = registry(vec![
            TestPlugin::new("alpha").with_post_type(PostTypeDef::new("podcast").unwrap()),
            TestPlugin::new("beta").with_post_type(PostTypeDef::new("podcast").unwrap()),
        ]);

        assert_eq!(
            registry.content_defs(),
            Err(ContentDefsError::DuplicatePostType {
                name: "podcast".to_owned(),
                owners: vec!["alpha".to_owned(), "beta".to_owned()],
            })
        );
    }

    #[test]
    fn content_defs_rejects_post_type_named_like_a_builtin() {
        let registry = registry(vec![
            TestPlugin::new("alpha").with_post_type(PostTypeDef::new("page").unwrap()),
        ]);

        assert_eq!(
            registry.content_defs(),
            Err(ContentDefsError::ConflictsWithBuiltin {
                name: "page".to_owned(),
            })
        );
    }

    #[test]
    fn content_defs_rejects_taxonomy_over_unknown_post_type() {
        let registry =
            registry(vec![TestPlugin::new("alpha").with_taxonomy(
                TaxonomyDef::new("tema", vec!["tutorial".to_owned()]).unwrap(),
            )]);

        assert_eq!(
            registry.content_defs(),
            Err(ContentDefsError::InvalidTaxonomy(
                TaxonomyDefError::UnknownObjectType {
                    post_type: "tutorial".to_owned(),
                }
            ))
        );
    }

    #[test]
    fn content_defs_revalidates_struct_literal_post_type_name() {
        let mut def = PostTypeDef::new("tutorial").unwrap();
        def.name = "Mal Nombre".to_owned();
        let registry = registry(vec![TestPlugin::new("alpha").with_post_type(def)]);

        assert_eq!(
            registry.content_defs(),
            Err(ContentDefsError::InvalidPostType(
                PostTypeDefError::InvalidName {
                    name: "Mal Nombre".to_owned(),
                }
            ))
        );
    }

    #[test]
    fn content_defs_revalidates_struct_literal_post_type_rest_base() {
        let mut def = PostTypeDef::new("tutorial").unwrap();
        def.rest_base = Some("tutorials/v2".to_owned());
        let registry = registry(vec![TestPlugin::new("alpha").with_post_type(def)]);

        assert_eq!(
            registry.content_defs(),
            Err(ContentDefsError::InvalidPostType(
                PostTypeDefError::InvalidRestBase {
                    base: "tutorials/v2".to_owned(),
                }
            ))
        );
    }

    #[test]
    fn content_defs_revalidates_struct_literal_taxonomy_name() {
        let mut def = TaxonomyDef::new("tema", vec!["post".to_owned()]).unwrap();
        def.name = "Mal Nombre".to_owned();
        let registry = registry(vec![TestPlugin::new("alpha").with_taxonomy(def)]);

        assert_eq!(
            registry.content_defs(),
            Err(ContentDefsError::InvalidTaxonomy(
                TaxonomyDefError::InvalidName {
                    name: "Mal Nombre".to_owned(),
                }
            ))
        );
    }

    #[test]
    fn content_defs_accepts_taxonomy_over_builtin_post_type() {
        let registry =
            registry(vec![TestPlugin::new("alpha").with_taxonomy(
                TaxonomyDef::new("tema", vec!["post".to_owned()]).unwrap(),
            )]);

        let defs = registry.content_defs().unwrap();

        assert_eq!(defs.taxonomies.len(), 1);
        assert_eq!(defs.taxonomies[0].name, "tema");
    }

    #[test]
    fn content_defs_rejects_duplicate_taxonomy() {
        let registry = registry(vec![
            TestPlugin::new("alpha")
                .with_taxonomy(TaxonomyDef::new("tema", vec!["post".to_owned()]).unwrap()),
            TestPlugin::new("beta")
                .with_taxonomy(TaxonomyDef::new("tema", vec!["post".to_owned()]).unwrap()),
        ]);

        assert_eq!(
            registry.content_defs(),
            Err(ContentDefsError::DuplicateTaxonomy {
                name: "tema".to_owned(),
                owners: vec!["alpha".to_owned(), "beta".to_owned()],
            })
        );
    }

    #[test]
    fn content_defs_of_empty_registry_is_empty() {
        let registry: PluginRegistry<()> = PluginRegistry::new();

        assert_eq!(registry.content_defs(), Ok(ContentDefs::default()));
    }

    #[test]
    fn post_type_def_error_is_reported_through_content_defs_error() {
        let err = ContentDefsError::InvalidPostType(PostTypeDefError::EmptyName);

        assert_eq!(
            err.to_string(),
            "invalid post type definition: post type name must not be empty"
        );
    }

    const BLOCK_JSON: &str = r#"{"name":"atareao/opengist","title":"Opengist"}"#;

    fn opengist_block() -> BlockDef {
        BlockDef {
            name: "atareao/opengist",
            json: BLOCK_JSON,
            dir: "blocks/opengist",
            plugin_slug: String::new(),
            dynamic: true,
        }
    }

    #[test]
    fn blocks_default_is_empty() {
        assert!(TestPlugin::new("alpha").blocks().is_empty());
    }

    #[test]
    fn block_defs_active_aggregates_active_plugins_in_registration_order() {
        let registry = registry(vec![
            TestPlugin::new("alpha")
                .with_block(opengist_block())
                .with_block(BlockDef {
                    name: "atareao/second",
                    json: BLOCK_JSON,
                    dir: "blocks/second",
                    plugin_slug: String::new(),
                    dynamic: false,
                }),
            TestPlugin::new("beta").with_block(BlockDef {
                name: "atareao/inactive",
                json: BLOCK_JSON,
                dir: "blocks/inactive",
                plugin_slug: String::new(),
                dynamic: false,
            }),
        ]);

        let defs = registry
            .block_defs_active(&["alpha/alpha.php".to_owned()])
            .expect("active blocks aggregate");

        assert_eq!(
            defs.iter().map(|b| b.name).collect::<Vec<_>>(),
            vec!["atareao/opengist", "atareao/second"],
        );
    }

    #[test]
    fn block_defs_active_ignores_unregistered_files_and_accepts_slugs() {
        let registry = registry(vec![TestPlugin::new("alpha").with_block(opengist_block())]);

        let by_file = registry
            .block_defs_active(&["alpha/alpha.php".to_owned()])
            .expect("aggregates by plugin file");
        let by_slug = registry
            .block_defs_active(&["alpha".to_owned()])
            .expect("aggregates by plugin slug");
        let unknown = registry
            .block_defs_active(&["ghost/ghost.php".to_owned()])
            .expect("unknown files are ignored");

        assert_eq!(by_file, by_slug);
        assert_eq!(by_file.len(), 1);
        assert!(unknown.is_empty());
    }

    #[test]
    fn block_defs_active_injects_the_plugin_meta_slug() {
        let registry = registry(vec![
            TestPlugin::new("atareao-functionality").with_block(opengist_block()),
        ]);

        let defs = registry
            .block_defs_active(&["atareao-functionality/atareao-functionality.php".to_owned()])
            .expect("active blocks aggregate");

        assert_eq!(defs[0].plugin_slug, "atareao-functionality");
    }

    #[test]
    fn block_defs_active_overwrites_a_declared_plugin_slug() {
        let declared = BlockDef {
            name: "atareao/opengist",
            json: BLOCK_JSON,
            dir: "blocks/opengist",
            plugin_slug: "wrong-slug".to_owned(),
            dynamic: true,
        };
        let registry = registry(vec![
            TestPlugin::new("atareao-functionality").with_block(declared),
        ]);

        let defs = registry
            .block_defs_active(&["atareao-functionality/atareao-functionality.php".to_owned()])
            .expect("active blocks aggregate");

        assert_eq!(defs[0].plugin_slug, "atareao-functionality");
    }

    #[test]
    fn block_defs_active_rejects_duplicate_block_names() {
        let registry = registry(vec![
            TestPlugin::new("alpha").with_block(opengist_block()),
            TestPlugin::new("beta").with_block(opengist_block()),
        ]);

        assert_eq!(
            registry.block_defs_active(&["alpha/alpha.php".to_owned(), "beta/beta.php".to_owned()]),
            Err(PluginError::DuplicateBlock("atareao/opengist".to_owned())),
        );
    }

    struct PanickyBlocks;

    impl Plugin<()> for PanickyBlocks {
        fn meta(&self) -> PluginMeta {
            PluginMeta::new("panicky-blocks", "Panicky Blocks", "1.0.0")
        }

        fn load(&self, _cx: &mut ()) {}

        fn blocks(&self) -> Vec<BlockDef> {
            panic!("boom inside plugin blocks");
        }
    }

    #[test]
    fn block_defs_active_isolates_a_panicking_blocks() {
        let mut registry = PluginRegistry::<()>::new();
        registry
            .register(Arc::new(PanickyBlocks))
            .expect("register panicky plugin");

        let error = registry
            .block_defs_active(&["panicky-blocks/panicky-blocks.php".to_owned()])
            .expect_err("a panicking blocks() must surface as an error");

        assert!(
            matches!(
                &error,
                PluginError::Panicked { slug, phase: "blocks", message }
                    if slug == "panicky-blocks"
                        && message.contains("boom inside plugin blocks")
            ),
            "unexpected error: {error:?}"
        );
    }
}

// Reusable asset-enqueueing helpers for the declarative `Plugin::assets()` surface.
// Kept `pub` so the runtime/admin wiring (B2b) can share the exact same rules.

/// Whether an asset with `scope` is enqueued for the current request.
///
/// `Front` assets load only on public front-end requests, `Editor` assets only in
/// the block editor, and `Both` assets in either context.
pub fn scope_matches(scope: AssetScope, is_editor: bool) -> bool {
    match scope {
        AssetScope::Front => !is_editor,
        AssetScope::Editor => is_editor,
        AssetScope::Both => true,
    }
}

/// Whether an asset gated by `for_block` applies to `post_content`.
///
/// An asset with no `for_block` is always eligible; otherwise it is eligible only
/// when the content contains a `<!-- wp:<block>` marker with a boundary right
/// after the block name (whitespace, `{`, `/`, `>` or end of input). A prefix
/// such as `atareao/open` therefore does not match `atareao/opengist`.
pub fn block_required_matches(for_block: Option<&str>, post_content: &str) -> bool {
    const MARKER: &str = "<!-- wp:";
    let Some(block) = for_block else {
        return true;
    };
    let bytes = post_content.as_bytes();
    let block = block.as_bytes();
    let mut from = 0;
    while let Some(offset) = post_content[from..].find(MARKER) {
        let name_start = from + offset + MARKER.len();
        let name_end = name_start + block.len();
        if bytes.get(name_start..name_end) == Some(block) {
            match bytes.get(name_end) {
                None => return true,
                Some(&byte) if byte.is_ascii_whitespace() || matches!(byte, b'{' | b'/' | b'>') => {
                    return true;
                }
                Some(_) => {}
            }
        }
        from = name_start;
    }
    false
}

/// Absolute published URL for a plugin asset.
///
/// Joins `site_url`, the plugin `slug`, and the asset `src` under
/// `/wp-content/plugins/`, normalising surrounding slashes, dropping `.`
/// segments and resolving `..` without ever escaping the plugin directory, so
/// the URL never leaks a disk-absolute path or traverses into another plugin.
pub fn asset_url(site_url: &str, slug: &str, src: &str) -> String {
    let site_url = site_url.trim_end_matches('/');
    let slug: Vec<&str> = slug
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != "." && *segment != "..")
        .collect();
    let mut normalized: Vec<&str> = Vec::new();
    for segment in src.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                normalized.pop();
            }
            segment => normalized.push(segment),
        }
    }
    let src = normalized.join("/");
    format!("{site_url}/wp-content/plugins/{}/{src}", slug.join("/"))
}

/// Handles with duplicates removed, preserving first-seen order.
pub fn dedup_handles(handles: &[&str]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut unique = Vec::with_capacity(handles.len());
    for handle in handles {
        if seen.insert(*handle) {
            unique.push((*handle).to_owned());
        }
    }
    unique
}

// B1 contract tests for the declarative asset-enqueueing surface.
#[cfg(test)]
mod opengist_asset_tests {
    use super::*;

    /// Minimal plugin used to exercise the default `assets()` implementation.
    struct NoAssetsPlugin {
        meta: PluginMeta,
    }

    impl NoAssetsPlugin {
        fn new() -> Self {
            Self {
                meta: PluginMeta::new("no-assets", "no-assets/no-assets.php", "1.0.0"),
            }
        }
    }

    impl Plugin<()> for NoAssetsPlugin {
        fn meta(&self) -> PluginMeta {
            self.meta.clone()
        }

        fn load(&self, _cx: &mut ()) {}
    }

    #[test]
    fn assets_default_is_empty() {
        let plugin = NoAssetsPlugin::new();
        assert!(
            plugin.assets().is_empty(),
            "a plugin that declares no assets must return an empty Vec"
        );
    }

    #[test]
    fn front_scope_is_not_enqueued_in_editor() {
        assert!(
            !scope_matches(AssetScope::Front, true),
            "Front-scoped assets must not load in the block editor"
        );
    }

    #[test]
    fn editor_scope_is_not_enqueued_on_front() {
        assert!(
            !scope_matches(AssetScope::Editor, false),
            "Editor-scoped assets must not load on the public front end"
        );
    }

    #[test]
    fn both_scope_is_enqueued_in_both_contexts() {
        assert!(
            scope_matches(AssetScope::Both, false),
            "Both-scoped assets must load on the public front end"
        );
        assert!(
            scope_matches(AssetScope::Both, true),
            "Both-scoped assets must load in the block editor"
        );
    }

    #[test]
    fn for_block_matches_when_comment_present() {
        let content = "<!-- wp:atareao/opengist {\"gist\":\"abc\"} /-->";
        assert!(
            block_required_matches(Some("atareao/opengist"), content),
            "for_block must match when the post content contains `<!-- wp:<block>`"
        );
    }

    #[test]
    fn for_block_misses_when_comment_absent() {
        let content = "<!-- wp:paragraph --><p>no gist here</p><!-- /wp:paragraph -->";
        assert!(
            !block_required_matches(Some("atareao/opengist"), content),
            "for_block must not match when the block comment is absent"
        );
    }

    #[test]
    fn for_block_requires_a_boundary_after_the_block_name() {
        let content = "<!-- wp:atareao/opengist {\"gistId\":\"abc\"} /-->";
        // A name that is a prefix of the real block must not match.
        assert!(
            !block_required_matches(Some("atareao/open"), content),
            "for_block must not match a prefix of the block name"
        );
        // The exact name matches with attributes and with the closed form.
        assert!(
            block_required_matches(Some("atareao/opengist"), content),
            "for_block must match the block with attributes"
        );
        assert!(
            block_required_matches(Some("atareao/opengist"), "<!-- wp:atareao/opengist -->"),
            "for_block must match the closed block comment"
        );
    }

    #[test]
    fn for_block_none_always_matches() {
        assert!(
            block_required_matches(None, ""),
            "an asset with no for_block must always be eligible"
        );
        assert!(
            block_required_matches(None, "<!-- wp:paragraph /-->"),
            "an asset with no for_block must always be eligible"
        );
    }

    #[test]
    fn asset_url_is_public_plugin_path() {
        let url = asset_url(
            "https://x.test",
            "atareao-functionality",
            "blocks/opengist/index.js",
        );
        assert_eq!(
            url, "https://x.test/wp-content/plugins/atareao-functionality/blocks/opengist/index.js",
            "asset URLs must be published under /wp-content/plugins/<slug>/<src>"
        );
    }

    #[test]
    fn asset_url_never_contains_disk_absolute_path() {
        let url = asset_url(
            "https://x.test",
            "atareao-functionality",
            "blocks/opengist/index.js",
        );
        assert!(
            !url.contains(env!("CARGO_MANIFEST_DIR")),
            "published asset URLs must never leak absolute disk paths: {url}"
        );
    }

    #[test]
    fn asset_url_does_not_escape_the_plugin_directory() {
        assert_eq!(
            asset_url(
                "https://x.test",
                "atareao-functionality",
                "../../wp-config.php"
            ),
            "https://x.test/wp-content/plugins/atareao-functionality/wp-config.php",
            "`..` segments must not escape the plugin directory"
        );
        assert_eq!(
            asset_url(
                "https://x.test",
                "atareao-functionality",
                "blocks/../opengist/./index.js"
            ),
            "https://x.test/wp-content/plugins/atareao-functionality/opengist/index.js",
            "inner `.`/`..` segments must be normalised"
        );
    }

    #[test]
    fn dedup_handles_keeps_each_once() {
        let handles = ["opengist-block", "wp-hooks", "opengist-block", "wp-hooks"];
        let deduped = dedup_handles(&handles);
        assert_eq!(
            deduped,
            vec!["opengist-block".to_owned(), "wp-hooks".to_owned()],
            "duplicate handles must collapse to a single entry, preserving first-seen order"
        );
    }
}
