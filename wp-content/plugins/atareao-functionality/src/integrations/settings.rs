//! Decodificación de opciones JSON compartida por las integraciones.
//!
//! Las páginas de administración (Matrix, PocketID, Mastodon) y
//! [`matrix`](super::matrix) guardan sus ajustes como JSON en `wp_options`. Una
//! única implementación evita que cada integración interprete de forma distinta
//! un valor ya decodificado por [`wprs_options::get`].

use wprs_php::Value as PhpValue;

/// Decode a settings struct stored as JSON in `wp_options`.
///
/// The value normally arrives as the stored string, but an import or a
/// migration can leave it already decoded by [`wprs_options::get`] into a PHP
/// array/object. Both shapes are re-encoded to JSON before deserializing so a
/// decoded row never silently falls back to defaults. Any parse failure keeps
/// the caller usable with defaults and logs a warning. Absent options (the
/// `get` fallback `false`) decode to defaults without noise.
pub(crate) fn decode_settings<T>(key: &str, value: PhpValue) -> T
where
    T: serde::de::DeserializeOwned + Default,
{
    let json = match &value {
        PhpValue::String(bytes) => std::str::from_utf8(bytes).ok().map(str::to_owned),
        PhpValue::Array(_) | PhpValue::Object { .. } => wprs_php::encode_stored(&value)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok()),
        PhpValue::Null | PhpValue::Bool(_) | PhpValue::Int(_) | PhpValue::Float(_) => {
            return T::default();
        }
    };
    let Some(json) = json else {
        tracing::warn!(
            option = key,
            "atareao settings value is not valid UTF-8 JSON"
        );
        return T::default();
    };
    match serde_json::from_str(&json) {
        Ok(settings) => settings,
        Err(err) => {
            tracing::warn!(option = key, error = %err, "corrupt atareao settings; using defaults");
            T::default()
        }
    }
}
