//! REST fields and Block Bindings sources for `atareao-functionality`.
//!
//! Two read-only REST fields mirror the legacy `register_rest_field` calls:
//! `metadata` on `podcast` and `seo_description` on posts, pages and the five
//! CPTs. The `all_metadata` alias the legacy also registered is a duplicate with
//! no consumers and is not ported (documented deviation).
//!
//! Two Block Bindings sources (`atareao/podcast`, `atareao/seo`) are new: the
//! legacy theme consumed these values through PHP filters, not bindings.

use crate::AtareaoContext;
use crate::meta::{
    AUDIO_META, DURATION_META, GUID_META, NUMBER_META, POST_VIEWS_META, SEASON_META,
    seo_description,
};
use std::sync::Arc;
use wprs_sdk::php::{Key, PhpArray, Value as PhpValue};
use wprs_sdk::{
    BlockBindingSource, RestPostFieldRegistration, register_block_bindings_source,
    register_rest_post_field,
};

/// Post types exposing `seo_description` (the legacy `$seo_endpoints` list).
const SEO_POST_TYPES: &[&str] = &[
    "post",
    "page",
    "podcast",
    "capitulo",
    "tutorial",
    "aplicacion",
    "software",
];

/// `episodeId` binding key: the post id itself, emitted as a number so the
/// `number` block attribute accepts it without coercion.
const ID_BINDING_KEY: &str = "id";

/// Keys resolved by the `atareao/podcast` Block Bindings source.
const PODCAST_BINDING_KEYS: &[&str] = &[
    ID_BINDING_KEY,
    AUDIO_META,
    NUMBER_META,
    SEASON_META,
    DURATION_META,
    GUID_META,
    POST_VIEWS_META,
];

/// Register the two REST fields and the two Block Bindings sources.
pub fn register<C: AtareaoContext + 'static>(cx: &mut C) {
    register_rest_post_field(
        cx,
        RestPostFieldRegistration {
            field_name: "metadata".into(),
            post_types: vec![crate::cpts::PODCAST.into()],
            get_callback: Arc::new(|cx: &mut C, post_id, _post_type| {
                Some(metadata_value(cx, post_id))
            }),
            // Read-only, like the legacy `register_rest_field` mapping.
            update_callback: None,
        },
    );
    register_rest_post_field(
        cx,
        RestPostFieldRegistration {
            field_name: "seo_description".into(),
            post_types: SEO_POST_TYPES
                .iter()
                .map(|post_type| (*post_type).to_owned())
                .collect(),
            get_callback: Arc::new(|cx: &mut C, post_id, _post_type| {
                seo_description_value(cx, post_id)
            }),
            update_callback: None,
        },
    );
    register_block_bindings_source(
        cx,
        BlockBindingSource {
            name: "atareao/podcast".into(),
            label: "Atareao Podcast Fields".into(),
            get_value: Arc::new(|cx: &mut C, args, block_context, _attribute| {
                resolve_podcast_binding(cx, args, block_context)
            }),
        },
    );
    register_block_bindings_source(
        cx,
        BlockBindingSource {
            name: "atareao/seo".into(),
            label: "Atareao SEO Fields".into(),
            get_value: Arc::new(|cx: &mut C, args, block_context, _attribute| {
                resolve_seo_binding(cx, args, block_context)
            }),
        },
    );
}

/// Build the `metadata` REST array, omitting absent or empty keys.
fn metadata_value<C: AtareaoContext>(cx: &mut C, post_id: i64) -> PhpValue {
    let mut map = PhpArray::new();
    for key in [AUDIO_META, NUMBER_META, SEASON_META, POST_VIEWS_META] {
        if let Some(value) = non_empty_meta(cx, post_id, key) {
            map.insert(
                Key::from_bytes(key.as_bytes().to_vec()),
                PhpValue::String(value.into_bytes()),
            );
        }
    }
    PhpValue::Array(map)
}

/// `seo_description` is always present, falling back to an empty string.
fn seo_description_value<C: AtareaoContext>(cx: &mut C, post_id: i64) -> Option<PhpValue> {
    let description = seo_description(cx, post_id).unwrap_or_default();
    Some(PhpValue::String(description.into_bytes()))
}

/// Resolve `atareao/podcast`: the post id or one of the episode meta keys.
fn resolve_podcast_binding<C: AtareaoContext>(
    cx: &mut C,
    args: &PhpArray,
    block_context: &PhpArray,
) -> Option<PhpValue> {
    let key = php_str(args, "key")?;
    let key = key.trim();
    if !PODCAST_BINDING_KEYS.contains(&key) {
        return None;
    }
    let post_id = resolve_binding_post(cx, args, block_context)?;
    if key == ID_BINDING_KEY {
        return Some(PhpValue::Int(post_id));
    }
    non_empty_meta(cx, post_id, key).map(|value| PhpValue::String(value.into_bytes()))
}

/// Resolve `atareao/seo`: only `description` is exposed.
fn resolve_seo_binding<C: AtareaoContext>(
    cx: &mut C,
    args: &PhpArray,
    block_context: &PhpArray,
) -> Option<PhpValue> {
    if php_str(args, "key")?.trim() != "description" {
        return None;
    }
    let post_id = resolve_binding_post(cx, args, block_context)?;
    seo_description(cx, post_id).map(|value| PhpValue::String(value.into_bytes()))
}

/// `args.post_id` -> `block_context.postId` -> the current request post.
fn resolve_binding_post<C: AtareaoContext>(
    cx: &mut C,
    args: &PhpArray,
    block_context: &PhpArray,
) -> Option<i64> {
    php_int(args, "post_id")
        .or_else(|| php_int(block_context, "postId"))
        .or_else(|| cx.host_current_post_id())
}

/// Read a meta value, dropping `None` and empty strings.
fn non_empty_meta<C: AtareaoContext>(cx: &mut C, post_id: i64, key: &str) -> Option<String> {
    cx.host_get_post_meta(post_id, key)
        .filter(|value| !value.trim().is_empty())
}

fn php_str(arr: &PhpArray, name: &str) -> Option<String> {
    match arr.get(&Key::from_bytes(name.as_bytes().to_vec())) {
        Some(PhpValue::String(bytes)) => Some(String::from_utf8_lossy(bytes).into_owned()),
        Some(PhpValue::Int(value)) => Some(value.to_string()),
        _ => None,
    }
}

fn php_int(arr: &PhpArray, name: &str) -> Option<i64> {
    match arr.get(&Key::from_bytes(name.as_bytes().to_vec())) {
        Some(PhpValue::Int(value)) => Some(*value),
        Some(PhpValue::String(bytes)) => String::from_utf8_lossy(bytes).trim().parse().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpts::{CAPITULO, PODCAST};
    use crate::test_support::{MockPost, TestCtx};
    use wprs_sdk::{BlockBindingSource, ExtensionContext, RestPostFieldRegistration};

    fn post(cx: &mut TestCtx, id: i64, post_type: &str) {
        cx.add_post(MockPost::new(
            id,
            post_type,
            &format!("post-{id}"),
            &format!("http://example.com/post-{id}"),
        ));
    }

    fn array(pairs: &[(&str, PhpValue)]) -> PhpArray {
        let mut arr = PhpArray::new();
        for (key, value) in pairs {
            arr.insert(Key::from_bytes(key.as_bytes().to_vec()), value.clone());
        }
        arr
    }

    fn string(value: &str) -> PhpValue {
        PhpValue::String(value.as_bytes().to_vec())
    }

    fn rest_field(cx: &TestCtx, name: &str) -> RestPostFieldRegistration<TestCtx> {
        cx.extensions_ref()
            .rest_post_fields
            .iter()
            .find(|field| field.field_name == name)
            .unwrap_or_else(|| panic!("REST field {name:?} is not registered"))
            .clone()
    }

    fn binding_source(cx: &TestCtx, name: &str) -> BlockBindingSource<TestCtx> {
        cx.extensions_ref()
            .block_binding_sources
            .iter()
            .find(|source| source.name == name)
            .unwrap_or_else(|| panic!("binding source {name:?} is not registered"))
            .clone()
    }

    fn get_rest(cx: &mut TestCtx, field: &str, post_id: i64, post_type: &str) -> Option<PhpValue> {
        let registration = rest_field(cx, field);
        (registration.get_callback)(cx, post_id, post_type)
    }

    fn get_binding(
        cx: &mut TestCtx,
        source: &str,
        args: &PhpArray,
        block_context: &PhpArray,
    ) -> Option<PhpValue> {
        let registration = binding_source(cx, source);
        (registration.get_value)(cx, args, block_context, "content")
    }

    fn value_of(value: Option<PhpValue>) -> Option<String> {
        match value {
            Some(PhpValue::String(bytes)) => Some(String::from_utf8_lossy(&bytes).into_owned()),
            _ => None,
        }
    }

    /// A numeric binding value (`PhpValue::Int`), the shape `episodeId` needs.
    fn int_of(value: Option<PhpValue>) -> Option<i64> {
        match value {
            Some(PhpValue::Int(value)) => Some(value),
            _ => None,
        }
    }

    fn key_of<'a>(arr: &'a PhpArray, key: &str) -> Option<&'a PhpValue> {
        arr.get(&Key::from_bytes(key.as_bytes().to_vec()))
    }

    #[test]
    fn metadata_rest_field_returns_the_public_keys() {
        let mut cx = TestCtx::new();
        register(&mut cx);
        post(&mut cx, 200, PODCAST);
        cx.set_meta(200, AUDIO_META, "https://cdn/x.mp3");
        cx.set_meta(200, NUMBER_META, "42");
        cx.set_meta(200, SEASON_META, "9");
        cx.set_meta(200, POST_VIEWS_META, "7");

        let Some(PhpValue::Array(map)) = get_rest(&mut cx, "metadata", 200, PODCAST) else {
            panic!("metadata must be an array");
        };
        assert_eq!(key_of(&map, AUDIO_META), Some(&string("https://cdn/x.mp3")));
        assert_eq!(key_of(&map, NUMBER_META), Some(&string("42")));
        assert_eq!(key_of(&map, SEASON_META), Some(&string("9")));
        assert_eq!(key_of(&map, POST_VIEWS_META), Some(&string("7")));
    }

    #[test]
    fn metadata_rest_field_omits_empty_keys() {
        let mut cx = TestCtx::new();
        register(&mut cx);
        post(&mut cx, 201, PODCAST);
        cx.set_meta(201, AUDIO_META, "https://cdn/y.mp3");
        cx.set_meta(201, SEASON_META, "");

        let Some(PhpValue::Array(map)) = get_rest(&mut cx, "metadata", 201, PODCAST) else {
            panic!("metadata must be an array");
        };
        assert_eq!(key_of(&map, AUDIO_META), Some(&string("https://cdn/y.mp3")));
        assert!(key_of(&map, SEASON_META).is_none());
        assert!(key_of(&map, NUMBER_META).is_none());
    }

    #[test]
    fn metadata_and_seo_fields_are_read_only() {
        let mut cx = TestCtx::new();
        register(&mut cx);

        assert!(rest_field(&cx, "metadata").update_callback.is_none());
        assert!(rest_field(&cx, "seo_description").update_callback.is_none());
    }

    #[test]
    fn seo_description_rest_field_uses_the_legacy_source_order() {
        let mut cx = TestCtx::new();
        register(&mut cx);
        post(&mut cx, 10, "post");
        cx.set_meta(10, "_aioseo_description", "AIOSEO");
        cx.set_meta(10, "rank_math_description", "RankMath");
        cx.set_meta(10, "_yoast_wpseo_metadesc", "Descripción de Yoast");

        assert_eq!(
            value_of(get_rest(&mut cx, "seo_description", 10, "post")),
            Some("Descripción de Yoast".to_owned())
        );

        cx.set_meta(10, "_genesis_description", "Génesis");
        assert_eq!(
            value_of(get_rest(&mut cx, "seo_description", 10, "post")),
            Some("Génesis".to_owned())
        );
    }

    #[test]
    fn seo_description_rest_field_returns_an_empty_string_without_sources() {
        let mut cx = TestCtx::new();
        register(&mut cx);
        post(&mut cx, 11, "post");

        assert_eq!(
            value_of(get_rest(&mut cx, "seo_description", 11, "post")),
            Some(String::new())
        );
    }

    #[test]
    fn podcast_binding_returns_present_meta_and_none_for_empty() {
        let mut cx = TestCtx::new();
        register(&mut cx);
        post(&mut cx, 200, PODCAST);
        cx.set_meta(200, DURATION_META, "00:42:10");
        cx.set_meta(200, SEASON_META, "");

        let args = array(&[("key", string("duration")), ("post_id", string("200"))]);
        assert_eq!(
            value_of(get_binding(
                &mut cx,
                "atareao/podcast",
                &args,
                &PhpArray::new()
            )),
            Some("00:42:10".to_owned())
        );

        let missing = array(&[("key", string("anchor-guid")), ("post_id", string("200"))]);
        assert_eq!(
            value_of(get_binding(
                &mut cx,
                "atareao/podcast",
                &missing,
                &PhpArray::new()
            )),
            None
        );

        let empty = array(&[("key", string("season")), ("post_id", string("200"))]);
        assert_eq!(
            value_of(get_binding(
                &mut cx,
                "atareao/podcast",
                &empty,
                &PhpArray::new()
            )),
            None
        );
    }

    #[test]
    fn podcast_binding_resolves_the_post_three_ways() {
        let mut cx = TestCtx::new();
        register(&mut cx);
        post(&mut cx, 200, PODCAST);
        cx.set_meta(200, DURATION_META, "00:42:10");

        // 1. `args.post_id` as a numeric string.
        let args = array(&[("key", string("duration")), ("post_id", string("200"))]);
        assert_eq!(
            value_of(get_binding(
                &mut cx,
                "atareao/podcast",
                &args,
                &PhpArray::new()
            )),
            Some("00:42:10".to_owned())
        );

        // 2. `block_context.postId` as an Int.
        let args = array(&[("key", string("duration"))]);
        let context = array(&[("postId", PhpValue::Int(200))]);
        assert_eq!(
            value_of(get_binding(&mut cx, "atareao/podcast", &args, &context)),
            Some("00:42:10".to_owned())
        );

        // 3. The current post of the request.
        cx.set_current_post_id(Some(200));
        let args = array(&[("key", string("duration"))]);
        assert_eq!(
            value_of(get_binding(
                &mut cx,
                "atareao/podcast",
                &args,
                &PhpArray::new()
            )),
            Some("00:42:10".to_owned())
        );
    }

    #[test]
    fn podcast_binding_rejects_an_unknown_key_or_a_missing_post() {
        let mut cx = TestCtx::new();
        register(&mut cx);
        post(&mut cx, 200, PODCAST);
        cx.set_meta(200, DURATION_META, "00:42:10");

        let unknown = array(&[("key", string("bogus")), ("post_id", string("200"))]);
        assert_eq!(
            value_of(get_binding(
                &mut cx,
                "atareao/podcast",
                &unknown,
                &PhpArray::new()
            )),
            None
        );

        // No post id anywhere: nothing to resolve.
        let no_post = array(&[("key", string("duration"))]);
        assert_eq!(
            value_of(get_binding(
                &mut cx,
                "atareao/podcast",
                &no_post,
                &PhpArray::new()
            )),
            None
        );
    }

    /// `key: "id"` se resuelve como número (no como cadena): lo consume
    /// `episodeId`, un atributo `number` del bloque.
    #[test]
    fn podcast_binding_resolves_id_as_a_number() {
        let mut cx = TestCtx::new();
        register(&mut cx);
        post(&mut cx, 200, PODCAST);

        let args = array(&[("key", string("id")), ("post_id", string("200"))]);
        let value = get_binding(&mut cx, "atareao/podcast", &args, &PhpArray::new());

        assert_eq!(int_of(value), Some(200));
    }

    /// `id` comparte el orden de resolución del resto de claves:
    /// `args.post_id` -> `block_context.postId` -> el post de la petición.
    #[test]
    fn podcast_binding_resolves_id_with_the_shared_post_order() {
        let mut cx = TestCtx::new();
        register(&mut cx);
        post(&mut cx, 200, PODCAST);
        post(&mut cx, 201, PODCAST);
        post(&mut cx, 202, PODCAST);

        // 1. `args.post_id` gana aunque exista `block_context.postId`.
        let args = array(&[("key", string("id")), ("post_id", string("200"))]);
        let context = array(&[("postId", PhpValue::Int(201))]);
        assert_eq!(
            int_of(get_binding(&mut cx, "atareao/podcast", &args, &context)),
            Some(200)
        );

        // 2. Sin `args`, resuelve `block_context.postId`.
        let args = array(&[("key", string("id"))]);
        assert_eq!(
            int_of(get_binding(&mut cx, "atareao/podcast", &args, &context)),
            Some(201)
        );

        // 3. Sin ninguno de los dos, el post de la petición.
        cx.set_current_post_id(Some(202));
        assert_eq!(
            int_of(get_binding(
                &mut cx,
                "atareao/podcast",
                &args,
                &PhpArray::new()
            )),
            Some(202)
        );
    }

    /// Escenario «Clave desconocida»: la fuente devuelve `None` y el bloque cae
    /// al fallback.
    #[test]
    fn podcast_binding_returns_none_for_the_unknown_key_no_existe() {
        let mut cx = TestCtx::new();
        register(&mut cx);
        post(&mut cx, 200, PODCAST);

        let args = array(&[("key", string("no-existe")), ("post_id", string("200"))]);

        assert_eq!(
            get_binding(&mut cx, "atareao/podcast", &args, &PhpArray::new()),
            None
        );
    }

    #[test]
    fn seo_binding_resolves_description_and_rejects_unknown_keys() {
        let mut cx = TestCtx::new();
        register(&mut cx);
        post(&mut cx, 10, "post");
        cx.set_meta(10, "_genesis_description", "Hola");

        let args = array(&[("key", string("description")), ("post_id", string("10"))]);
        assert_eq!(
            value_of(get_binding(&mut cx, "atareao/seo", &args, &PhpArray::new())),
            Some("Hola".to_owned())
        );

        let unknown = array(&[("key", string("meta_title")), ("post_id", string("10"))]);
        assert_eq!(
            value_of(get_binding(
                &mut cx,
                "atareao/seo",
                &unknown,
                &PhpArray::new()
            )),
            None
        );

        // No description at all -> `None` so the block keeps its fallback.
        post(&mut cx, 11, "post");
        let empty = array(&[("key", string("description")), ("post_id", string("11"))]);
        assert_eq!(
            value_of(get_binding(
                &mut cx,
                "atareao/seo",
                &empty,
                &PhpArray::new()
            )),
            None
        );
    }

    #[test]
    fn register_declares_the_two_fields_and_two_sources() {
        let mut cx = TestCtx::new();
        register(&mut cx);

        let fields = &cx.extensions_ref().rest_post_fields;
        assert_eq!(fields.len(), 2);

        let metadata = rest_field(&cx, "metadata");
        assert_eq!(metadata.post_types, [PODCAST]);

        let seo = rest_field(&cx, "seo_description");
        assert_eq!(
            seo.post_types,
            [
                "post",
                "page",
                "podcast",
                "capitulo",
                "tutorial",
                "aplicacion",
                "software"
            ]
        );

        let sources = &cx.extensions_ref().block_binding_sources;
        assert_eq!(sources.len(), 2);
        assert_eq!(
            binding_source(&cx, "atareao/podcast").label,
            "Atareao Podcast Fields"
        );
        assert_eq!(
            binding_source(&cx, "atareao/seo").label,
            "Atareao SEO Fields"
        );

        // `capitulo` is one of the SEO endpoints, not a podcast metadata field.
        assert!(seo.matches_post_type(CAPITULO));
        assert!(!metadata.matches_post_type(CAPITULO));
    }
}
