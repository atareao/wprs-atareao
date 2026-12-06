//! Enqueueing of the assets declared by active plugins (`Plugin::assets()`).
//!
//! Declarative surface owned by the SDK (`wprs_sdk::plugin`); the runtime maps
//! it onto the two queues a request has:
//!
//! * the front end's classic-theme `WP_Scripts`/`WP_Styles` queues, filled at
//!   `wp_loaded` (before `wp_enqueue_scripts` and the template print);
//! * the block editor's `Admin.scripts`/`Admin.styles` registries, filled by
//!   `enqueue_block_editor_assets`.
//!
//! B2b scope: `Front`/`Both` assets are gated by `for_block` against the
//! queried post content, `Editor`/`Both` assets are not (the editor must be able
//! to insert the block). Block metadata enqueueing
//! (`wp_enqueue_registered_block_scripts_and_styles`) is out of scope.
//!
//! The front end's queue is the classic theme's, the only front-end asset
//! printer ported so far: block themes still render through
//! `wprs_theme::template_canvas`, which keeps `wp_enqueue_scripts` unhooked.

use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use wprs_sdk::PluginRegistry;
use wprs_sdk::plugin::{
    Asset, AssetScope, ScriptAsset, StyleAsset, asset_url, block_required_matches, scope_matches,
};

use crate::Ctx;

/// Whether a planned asset goes into a script or a style queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    Script,
    Style,
}

/// One declared asset resolved to the handle and URL a queue receives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedAsset {
    pub kind: AssetKind,
    /// WordPress handle (`ScriptAsset::handle`/`StyleAsset::handle`).
    pub handle: String,
    /// Published URL (`asset_url()`): `/wp-content/plugins/<slug>/<src>`.
    pub src: String,
    pub deps: Vec<String>,
    /// Owning plugin's version, used as the queue's `ver`.
    pub version: String,
    /// `ScriptAsset::in_footer`; always false for styles.
    pub in_footer: bool,
}

/// The assets of the active plugins that apply to one request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginAssetPlan {
    pub scripts: Vec<PlannedAsset>,
    pub styles: Vec<PlannedAsset>,
}

impl PluginAssetPlan {
    /// Whether the plan enqueues anything.
    pub fn is_empty(&self) -> bool {
        self.scripts.is_empty() && self.styles.is_empty()
    }
}

/// A request-owned script/style queue the plan is applied to.
///
/// Implemented by the front end's classic-theme queues ([`Ctx`]) and by the
/// block editor's `Admin` registries; tests use a recording queue.
pub trait AssetQueue {
    /// Register (when needed) and enqueue one planned asset.
    fn enqueue_plugin_asset(&mut self, asset: &PlannedAsset) -> Result<(), String>;
}

/// Collect the assets of `active` plugins that apply to `is_editor`/`post_content`.
///
/// `Front` assets are eligible only outside the editor and, with a `for_block`,
/// only when `post_content` contains `<!-- wp:<block`. `Editor` assets are
/// eligible only in the editor and never filtered by `for_block`. `Both` assets
/// are eligible in either place. Handles are deduplicated per kind, first
/// declaration wins.
pub fn plan_plugin_assets(
    plugins: &PluginRegistry<Ctx>,
    active: &[String],
    site_url: &str,
    is_editor: bool,
    post_content: &str,
) -> PluginAssetPlan {
    let mut scripts = Vec::new();
    let mut styles = Vec::new();
    for file in active {
        let (Some(plugin), Some(meta)) = (plugins.get(file), plugins.meta(file)) else {
            continue;
        };
        // A panicking `assets()` must not take the request down: the plugin is
        // skipped and the rest of the page still renders (SDK isolation
        // contract, phase "assets").
        let Ok(declared) = catch_unwind(AssertUnwindSafe(|| plugin.assets())) else {
            tracing::error!(
                slug = meta.slug.as_str(),
                "Plugin panicked in assets(); its assets are skipped"
            );
            continue;
        };
        for asset in declared {
            match asset {
                Asset::Script(script) => {
                    if let Some(planned) = plan_script(
                        &script,
                        &meta.slug,
                        &meta.version,
                        site_url,
                        is_editor,
                        post_content,
                    ) {
                        scripts.push(planned);
                    }
                }
                Asset::Style(style) => {
                    if let Some(planned) = plan_style(
                        &style,
                        &meta.slug,
                        &meta.version,
                        site_url,
                        is_editor,
                        post_content,
                    ) {
                        styles.push(planned);
                    }
                }
            }
        }
    }
    PluginAssetPlan {
        scripts: dedup_first(&scripts),
        styles: dedup_first(&styles),
    }
}

/// S10/S7 eligibility for one script; `None` means "not for this request".
fn plan_script(
    script: &ScriptAsset,
    slug: &str,
    version: &str,
    site_url: &str,
    is_editor: bool,
    post_content: &str,
) -> Option<PlannedAsset> {
    if !applies(script.scope, script.for_block, is_editor, post_content) {
        return None;
    }
    Some(PlannedAsset {
        kind: AssetKind::Script,
        handle: script.handle.to_owned(),
        src: asset_url(site_url, slug, script.src),
        deps: script.deps.iter().map(|dep| (*dep).to_owned()).collect(),
        version: version.to_owned(),
        in_footer: script.in_footer,
    })
}

/// S10/S7 eligibility for one stylesheet; `None` means "not for this request".
fn plan_style(
    style: &StyleAsset,
    slug: &str,
    version: &str,
    site_url: &str,
    is_editor: bool,
    post_content: &str,
) -> Option<PlannedAsset> {
    if !applies(style.scope, style.for_block, is_editor, post_content) {
        return None;
    }
    Some(PlannedAsset {
        kind: AssetKind::Style,
        handle: style.handle.to_owned(),
        src: asset_url(site_url, slug, style.src),
        deps: style.deps.iter().map(|dep| (*dep).to_owned()).collect(),
        version: version.to_owned(),
        in_footer: false,
    })
}

/// Shared scope/`for_block` rule: the editor never filters by `for_block`.
fn applies(
    scope: AssetScope,
    for_block: Option<&str>,
    is_editor: bool,
    post_content: &str,
) -> bool {
    scope_matches(scope, is_editor)
        && (is_editor || block_required_matches(for_block, post_content))
}

/// Handles with duplicates removed, keeping the first declared asset.
fn dedup_first(planned: &[PlannedAsset]) -> Vec<PlannedAsset> {
    let mut seen = HashSet::with_capacity(planned.len());
    let mut unique = Vec::with_capacity(planned.len());
    for asset in planned {
        if seen.insert(asset.handle.as_str()) {
            unique.push(asset.clone());
        }
    }
    unique
}

/// Apply a plan to a queue, reporting the first failure without stopping.
pub fn apply_plugin_assets<Q: AssetQueue + ?Sized>(
    queue: &mut Q,
    plan: &PluginAssetPlan,
) -> Result<(), String> {
    let mut failure: Option<String> = None;
    for asset in plan.scripts.iter().chain(plan.styles.iter()) {
        if let Err(error) = queue.enqueue_plugin_asset(asset)
            && failure.is_none()
        {
            failure = Some(error);
        }
    }
    match failure {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// The front end's classic-theme queues receive the planned asset.
impl AssetQueue for Ctx {
    fn enqueue_plugin_asset(&mut self, asset: &PlannedAsset) -> Result<(), String> {
        let deps: Vec<&str> = asset.deps.iter().map(String::as_str).collect();
        match asset.kind {
            AssetKind::Script => {
                let script = wprs_theme::classic::head::Script {
                    handle: asset.handle.clone(),
                    src: Some(asset.src.as_bytes().to_vec()),
                    deps: asset.deps.clone(),
                    ver: Some(asset.version.clone()),
                    in_footer: asset.in_footer,
                    strategy: None,
                };
                wprs_theme::classic::head::wp_enqueue_script(self, Some(script), &asset.handle)
                    .map_err(|error| error.to_string())
            }
            AssetKind::Style => wprs_theme::classic::head::wp_enqueue_style(
                self,
                &asset.handle,
                Some(asset.src.as_bytes()),
                &deps,
                Some(asset.version.as_str()),
                "all",
            )
            .map_err(|error| error.to_string()),
        }
    }
}

/// The block editor's `Admin` registries receive the planned asset.
struct AdminAssetQueue<'a> {
    admin: &'a mut crate::admin::page::Admin,
}

impl AssetQueue for AdminAssetQueue<'_> {
    fn enqueue_plugin_asset(&mut self, asset: &PlannedAsset) -> Result<(), String> {
        let deps: Vec<&str> = asset.deps.iter().map(String::as_str).collect();
        match asset.kind {
            AssetKind::Script => {
                self.admin.scripts.add(wprs_scripts::Dependency::new(
                    &asset.handle,
                    Some(&asset.src),
                    &deps,
                    wprs_scripts::Ver::Text(asset.version.clone()),
                    asset.in_footer,
                ));
                self.admin
                    .enqueue_script(&asset.handle)
                    .map_err(|error| error.to_string())
            }
            AssetKind::Style => {
                self.admin.styles.add(wprs_scripts::Dependency::new(
                    &asset.handle,
                    Some(&asset.src),
                    &deps,
                    wprs_scripts::Ver::Text(asset.version.clone()),
                    false,
                ));
                self.admin
                    .enqueue_style(&asset.handle)
                    .map_err(|error| error.to_string())
            }
        }
    }
}

/// Registers the request's front-end enqueue callback.
///
/// Request-owned hooks, mirrored from `install_plugin_blocks`'s boot wiring:
/// called after `load_active` on every request. The callback hangs off
/// `wp_loaded` (fired by `wprs_theme::classic::init`), which runs before
/// `wp_enqueue_scripts` and before the template prints anything, and it enqueues
/// directly into the classic theme's queues — it does not add a
/// `wp_enqueue_scripts` callback. That ordering is deliberate: block themes
/// still render through `wprs_theme::template_canvas`, whose renderer requires
/// `wp_enqueue_scripts` to stay unhooked, so a block theme never registers the
/// callback (the `classic::loaded` guard returns early) and its queues are left
/// untouched.
pub fn install_plugin_assets(ctx: &mut Ctx) {
    if ctx.loaded_plugin_files.is_empty() {
        return;
    }
    install_plugin_asset_hooks(ctx, front_enqueue_hook);
}

/// The front-end `wp_loaded` callback: the `Front`/`Both` assets.
fn front_enqueue_hook(ctx: &mut Ctx) {
    if wprs_theme::classic::loaded(ctx).is_none() {
        return;
    }
    if let Err(error) = enqueue_front_plugin_assets(ctx) {
        tracing::warn!(%error, "Could not enqueue the plugin assets on the front end");
    }
}

/// Adds the front-end enqueue callback once a classic theme is loaded.
fn install_plugin_asset_hooks<C: wprs_hooks::HookContext + 'static>(
    ctx: &mut C,
    enqueue: impl Fn(&mut C) + Send + Sync + 'static,
) {
    let function: wprs_hooks::CallbackFn<C> = Arc::new(move |ctx, _args| {
        enqueue(ctx);
        wprs_php::Value::Null
    });
    ctx.hooks().add(
        "wp_loaded",
        "install_plugin_assets",
        10,
        wprs_hooks::Callback {
            function,
            accepted_args: 0,
        },
    );
}

/// Enqueues the `Front`/`Both` assets, gated by `for_block` against the
/// queried post's content (S10).
///
/// Limitation: the gate reads only the queried main post (`ctx.feed.post`), the
/// same row a singular request sets up. On archives or any loop that renders
/// other posts, a post containing the block but not the main one may leave its
/// assets unqueued.
fn enqueue_front_plugin_assets(ctx: &mut Ctx) -> Result<(), String> {
    let site_url = wprs_sdk::PluginHost::host_site_url(ctx);
    let content = ctx
        .feed
        .post
        .as_ref()
        .map(|post| wprs_feeds::content::field(post, "post_content"))
        .unwrap_or_default();
    let content = String::from_utf8_lossy(&content);
    let plan = plan_plugin_assets(
        &ctx.plugins,
        &ctx.loaded_plugin_files,
        &site_url,
        false,
        &content,
    );
    apply_plugin_assets(ctx, &plan)
}

/// Enqueues the `Editor`/`Both` assets in the `Admin` registries (S7).
///
/// Called from `enqueue_block_editor_assets`; the editor never filters by
/// `for_block`, so the post content is irrelevant here.
pub fn enqueue_editor_plugin_assets(
    ctx: &mut Ctx,
    admin: &mut crate::admin::page::Admin,
) -> Result<(), String> {
    let site_url = wprs_sdk::PluginHost::host_site_url(ctx);
    let plan = plan_plugin_assets(&ctx.plugins, &ctx.loaded_plugin_files, &site_url, true, "");
    if plan.is_empty() {
        return Ok(());
    }
    let mut queue = AdminAssetQueue { admin };
    apply_plugin_assets(&mut queue, &plan)
}

#[cfg(test)]
mod tests {
    use super::install_plugin_asset_hooks;
    use wprs_hooks::{HookContext, Hooks};

    /// Minimal hook carrier: the installer only touches the hook registry.
    #[derive(Default)]
    struct HookProbe {
        hooks: Hooks<Self>,
        fired: usize,
    }

    impl HookContext for HookProbe {
        fn hooks(&mut self) -> &mut Hooks<Self> {
            &mut self.hooks
        }
    }

    fn count(probe: &mut HookProbe) {
        probe.fired += 1;
    }

    /// `wp_enqueue_scripts` is added at `wp_loaded`, the point where the classic
    /// theme (and only the classic theme) has loaded.
    #[test]
    fn front_hook_is_installed_on_wp_loaded() {
        let mut probe = HookProbe::default();
        install_plugin_asset_hooks(&mut probe, count);
        assert!(
            probe
                .hooks
                .has("wp_loaded", Some("install_plugin_assets"), Some(10))
                .to_bool()
        );

        wprs_hooks::do_action(&mut probe, "wp_loaded", &[]);
        assert_eq!(probe.fired, 1);
        wprs_hooks::do_action(&mut probe, "wp_loaded", &[]);
        assert_eq!(probe.fired, 2);
    }

    /// End-to-end guard for the B2b front-end path: the real plugin's
    /// `assets()` go through the real classic-theme queues and printers.
    ///
    /// The classic printer rejects any script with `deps`
    /// (`ThemeError::Unsupported` -> 501). This test fails if the plugin's
    /// front-end scripts regain dependencies, or if a future printer change
    /// makes the declared assets unprintable while keeping `highlight` before
    /// `view`.
    #[cfg(feature = "sqlite")]
    mod classic_theme_end_to_end {
        use std::sync::Arc;
        use std::time::{SystemTime, UNIX_EPOCH};

        use wprs_sdk::PluginRegistry;

        use crate::Ctx;

        const MARKER: &str = "<!-- wp:atareao/opengist {\"gistId\":\"abc\"} /-->";

        /// A request owned by a classic theme, with the real plugin active.
        fn classic_ctx() -> Ctx {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or_default();
            let path = std::env::temp_dir().join(format!(
                "wprs-plugin-assets-e2e-{}-{nanos}.sqlite",
                std::process::id()
            ));
            let config = wprs_db::DatabaseConfig::sqlite(path.to_string_lossy().into_owned());
            // A real schema with the version markers and the options the
            // document actions read (the front end runs without mocking).
            wprs_db::Database::initialize_fresh(&config, |database, mut connection| {
                let mut result = Ok(());
                for (name, value) in [
                    (
                        b"wprs_db_version".as_slice(),
                        wprs_db::WPRS_DB_VERSION.as_bytes(),
                    ),
                    (b"db_version".as_slice(), wprs_db::DB_VERSION.as_bytes()),
                    (b"siteurl".as_slice(), b"https://example.test".as_slice()),
                    (b"home".as_slice(), b"https://example.test".as_slice()),
                    (b"blog_charset".as_slice(), b"UTF-8".as_slice()),
                    (b"html_type".as_slice(), b"text/html".as_slice()),
                    (b"template".as_slice(), b"twentytwentyfive".as_slice()),
                    (b"stylesheet".as_slice(), b"twentytwentyfive".as_slice()),
                    (b"blogname".as_slice(), b"Example".as_slice()),
                ] {
                    if let Err(error) =
                        database.insert_option_row(&mut connection, name, value, b"on")
                    {
                        result = Err(error);
                        break;
                    }
                }
                (connection, result)
            })
            .expect("initialise the temporary sqlite schema");
            let database =
                Arc::new(wprs_db::Database::connect(&config).expect("connect the temporary db"));
            let connection = database.connection().expect("checkout a connection");
            let mut ctx = Ctx::new("GET", database, connection);

            let mut registry: PluginRegistry<Ctx> = PluginRegistry::new();
            registry
                .register(Arc::new(
                    wprs_plugin_atareao_functionality::AtareaoFunctionalityPlugin,
                ))
                .expect("register atareao-functionality");
            ctx.plugins = Arc::new(registry);
            ctx.loaded_plugin_files =
                vec!["atareao-functionality/atareao-functionality.php".to_owned()];
            ctx.feed.post = Some(vec![(
                "post_content".to_owned(),
                Some(MARKER.as_bytes().to_vec()),
            )]);
            ctx.theme.main = Some(wprs_query::wp_query::WpQuery::default());
            ctx.theme.classic.loaded = true;
            ctx.theme.classic.theme = Some(("twentytwentyfive", "twentytwentyfive"));
            ctx
        }

        fn output(ctx: &Ctx) -> String {
            String::from_utf8_lossy(&ctx.theme.classic.output.concat()).into_owned()
        }

        #[test]
        fn classic_theme_prints_the_plugin_assets() {
            let mut ctx = classic_ctx();
            // The plugin enqueues through the real `wp_loaded` hook; the
            // classic theme registers and runs its printers afterwards.
            super::super::install_plugin_assets(&mut ctx);
            wprs_hooks::do_action(&mut ctx, "wp_loaded", &[]);
            wprs_theme::classic::head::register_defaults(&mut ctx);

            wprs_theme::classic::head::wp_head(&mut ctx)
                .expect("wp_head must not reject the plugin assets");
            // A real request opens the template enhancement buffer at
            // `wp_before_include_template`; its `_started` action runs
            // wp_hoist_late_printed_styles(), which swaps in the footer
            // printer that captures late styles. Without it, a global style
            // enqueued at `wp_footer` would trip the unhoisted late-style
            // guard.
            wprs_hooks::do_action(
                &mut ctx,
                "wp_template_enhancement_output_buffer_started",
                &[],
            );
            wprs_theme::classic::head::wp_footer(&mut ctx)
                .expect("wp_footer must not reject the plugin assets");

            let html = output(&ctx);
            let style = html
                .find("/blocks/opengist/style.css")
                .unwrap_or_else(|| panic!("style.css missing from the head: {html}"));
            let highlight = html
                .find("/blocks/opengist/vendor/highlight.min.js")
                .unwrap_or_else(|| panic!("highlight script missing from the footer: {html}"));
            let view = html
                .find("/blocks/opengist/view.js")
                .unwrap_or_else(|| panic!("view script missing from the footer: {html}"));
            assert!(
                style < highlight,
                "style.css must be printed in the head, before the footer scripts: {html}"
            );
            assert!(
                highlight < view,
                "highlight must be printed before view: {html}"
            );
        }
    }
}
