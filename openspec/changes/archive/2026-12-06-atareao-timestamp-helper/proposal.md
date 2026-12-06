# Proposal

## Why

Fase 3 de la migración del plugin legacy `atareao-functionality` a Rust: es el penúltimo bloque Gutenberg pendiente (T3.11–T3.13). El sitio publica entradas con referencias temporales (fechas de episodios, caducidad de ofertas, efemérides) y hoy se escriben a mano en cada formato, con errores de zona horaria y de formato RFC 2822. El bloque `atareao/timestamp-helper` centraliza la conversión: un único timestamp Unix y cuatro representaciones coherentes.

## What Changes

- Nuevo bloque `atareao/timestamp-helper` (`blocks/timestamp-helper/`): `block.json`, `index.js` (editor), `view.js` (front), `timestamp.js` (lógica pura compartida), `editor.css`, `style.css`.
- SSR en Rust (`src/timestamp_helper.rs`): parseo tolerante de atributos, conversión autoritativa a Unix/ISO 8601/RFC 2822 y humano relativo, escapado de salida, filtro `render_block_atareao/timestamp-helper`.
- Registro del bloque y de sus handles en `AtareaoFunctionalityPlugin::blocks()` / `assets()`.
- Tests: unitarios Rust (parseo, conversión, escapado), contrato `block.json` + handles + MIME (`tests/timestamp_assets.rs`), y `node --test` de la lógica pura JS.

## Capabilities

### New Capabilities
- `plugin-blocks/timestamp-helper`: bloque Gutenberg de conversión de timestamps con SSR Rust y refresco en cliente del formato relativo.

### Modified Capabilities
- (Ninguna)

## Impact

- `wp-content/plugins/atareao-functionality/src/lib.rs` (registro de bloque, assets, `register()`).
- `wp-content/plugins/atareao-functionality/Cargo.toml` (deps `chrono`, `chrono-tz`, ya presentes en el workspace).
- `openspec/changes/atareao-migration/tasks.md` (T3.11–T3.13).
- Sin cambios en `crates/wprs-sdk`: se reutiliza el contrato de assets existente.
