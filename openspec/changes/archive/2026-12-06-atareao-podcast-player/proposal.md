# Proposal

## Why

Último bloque de la Fase 3 (T3.1–T3.4). El sitio publica episodios como CPT `atareao/podcast` con el audio en el meta `mp3-url`, pero el frontend no tiene reproductor: el usuario debe abrir el enlace. El código de render ya existe (`src/podcast_player.rs`, 293 líneas, 11 tests) pero **está huérfano**: no hay bloque ni filtro que lo invoque, y sus atributos se ignoran (`_attrs`).

## What Changes

- Nuevo bloque `atareao/podcast-player` (`blocks/podcast-player/`): `block.json`, `index.js`, `editor.css`, `style.css`.
- `src/podcast_player.rs`: extender `PodcastPlayerAttributes` (`episode_id`, `auto_play`, `show_download`, `theme`) y el render (`autoplay`, enlace de descarga, `data-theme`, fallback); resolver el episodio desde los metas `mp3-url`, `duration`, `_download_url`; `render_block_atareao/podcast-player` que respeta `metadata.bindings`.
- `src/rest_fields.rs`: la fuente `atareao/podcast` (ya registrada) gana la clave `id` para que `episodeId` se pueda vincular al post actual.
- Registro del `BlockDef` y de los assets en `AtareaoFunctionalityPlugin`.
- Tests: contrato/manifiesto, SSR (autoPlay, descarga, tema, escapado, fallback), binding `id`, y `node --test` del helper JS del editor.

## Capabilities

### New Capabilities
- `plugin-blocks/podcast-player`: bloque reproductor de episodios con SSR, binding al post del CPT `atareao/podcast` y selector de episodio en el editor.

### Modified Capabilities
- `plugin-blocks`: la fuente de Block Bindings `atareao/podcast` de `atareao-functionality` amplía sus claves resueltas con `id`.

## Impact

`src/lib.rs`, `src/podcast_player.rs`, `src/rest_fields.rs`, `blocks/podcast-player/`, `openspec/changes/atareao-migration/tasks.md` (T3.1–T3.4). Sin cambios en `crates/wprs-sdk`: el soporte de `register_block_bindings_source`, `BlockBindingSource` y la resolución de `metadata.bindings` ya existen.
