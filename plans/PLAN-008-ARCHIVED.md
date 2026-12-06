# PLAN-008 — Bloque Podcast Player (T3.1–T3.4)

Issue: #25 · Change OpenSpec: `atareao-podcast-player` · Rama: `feature/atareao-podcast-player` (desde `development`)

## 0. Hallazgos verificados

- Block Bindings **sí existen**: `BlockBindingSource` + `register_block_bindings_source` (`crates/wprs-sdk/src/extensions.rs:186,616`), resolución en runtime (`crates/wprs-runtime/src/lib.rs:3349-3380`) y motor en `crates/wprs-blocks/src/bindings.rs:187`. Patrón: `wp-content/plugins/wprs-cf/src/integrations.rs:19-35`.
- La fuente `atareao/podcast` **ya está registrada** (`src/rest_fields.rs:74-86`) y resuelve `mp3-url`, `duration`, `guid`, `post_views`; **le falta `id`**.
- `src/podcast_player.rs` (293 líneas, 11 tests) renderiza `<audio>` y `format_duration`, pero está **huérfano**: sin `BlockDef` ni filtro, con `_attrs` ignorado.
- Metas: `mp3-url`, `duration`, `_download_url` (`src/meta.rs:15-22`).
- No hay `PostTypePicker` en el entorno JS; se usa `wp.data` directo (`blocks/opengist/index.js:44`).

## 1. Objetivo

Entregar `atareao/podcast-player` (T3.1–T3.4) reutilizando el render existente, declarando el binding `episodeId ← atareao/podcast → id` y cerrando la Fase 3 de bloques.

## 2. Alcance

**Incluye**: `blocks/podcast-player/{block.json,index.js,editor.css,style.css}`, extensión de `src/podcast_player.rs` (atributos, HTML, filtro, episodio desde meta), clave `id` en `src/rest_fields.rs`, registro en `src/lib.rs`, tests de contrato/SSR/binding/JS y `docs/podcast-player-block.md`.

**Non-goals**: reproductor React en cliente, capítulos, RSS/enclosures, cambios en `crates/*`.

## 3. Decisiones

- **D1** Extender `podcast_player.rs`, no reescribir.
- **D2** `episodeId` (binding a `id`) > `postId` > fallback; `parse` acepta número o cadena numérica.
- **D3** Editor con `getEntityRecords("postType","atareao/podcast")` + `SelectControl`, y `TextControl` numérico como reserva si la store no está disponible.
- **D4** Sin JS en frontend: `<audio>` completo en SSR.
- **D5** `src` validado (`http`/`https`) y escapado; fallback sin audio si no es válida; `theme` inválido → `auto`.
- **D6** 3 handles sin `deps` (editor-script, editor-style, style Both).

## 4. Checklist (TDD)

### PR único: `feature/atareao-podcast-player`

- [x] 1.1 `src/podcast_player.rs`: unitarios de `parse_podcast_attributes` (defaults, números, cadenas numéricas, basura, `theme` fuera del enum) y de `render_podcast_player_html` (autoPlay, showDownload con y sin `_download_url`, tema, escapado, `javascript:` rechazado, fallback, `episodeId=0`/`postId=0`.
- [x] 1.2 `src/rest_fields.rs`: unitario de `resolve_podcast_binding` con `key: "id"` y clave desconocida.
- [x] 1.3 `tests/podcast_assets.rs`: manifiesto completo (tabla del Requirement 1), 3 handles con scope/`for_block`, existencia y no-vacío de los `src`.
- [x] 1.4 `blocks/podcast-player/player.test.cjs`: helper puro del editor (etiqueta de episodio, normalización de la lista de la store, `parseInt` seguro) — contrato compartido con la preview.
- [x] 1.5 CLI: solo fallan los nuevos.
- [x] 2.1 `src/rest_fields.rs`: añadir `id` a `PODCAST_BINDING_KEYS` y devolverlo como número en `resolve_podcast_binding`.
- [x] 2.2 `src/podcast_player.rs`: `PodcastPlayerAttributes { episode_id, auto_play, show_download, theme }` + `PodcastTheme`, parseo tolerante, `render_podcast_player_html` con `data-theme`, `autoplay`, descarga y validación de esquema, `episode_from_meta`, `register_podcast_render_callback`.
- [x] 2.3 `blocks/podcast-player/block.json` conforme a la tabla del Requirement 1.
- [x] 2.4 `src/lib.rs`: `BlockDef` + 3 assets + registro del filtro en `load()`; actualizar `block_definitions_match_contract` y `assets_match_contract`.
- [x] 2.5 `blocks/podcast-player/index.js` (inspector con `getEntityRecords` + fallback `TextControl`, preview con el título del episodio), `editor.css`, `style.css`.
- [x] 3.1 fmt + clippy + node en verde.
- [x] 3.2 Auditoría `@rust-reviewer` y `@react-reviewer`; corregir hallazgos y re-verificar.
- [x] 3.3 `cargo test --workspace --all-features` en verde.
- [x] 4.1 `docs/podcast-player-block.md`.
- [x] 4.2 Marcar T3.1–T3.4 en `openspec/changes/atareao-migration/tasks.md`.
- [x] 4.3 Validar y archivar el change; PR a `development`; archivar plan; `HANDOFF.md`.

## 5. Verificación

```
cargo test -p wprs-plugin-atareao-functionality --all-features
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
node --test wp-content/plugins/atareao-functionality/blocks/podcast-player/*.test.cjs
openspec validate atareao-podcast-player --strict
```

## 6. Entrega

PR a `development` (`✨ feat(blocks): bloque Podcast Player (T3.1–T3.4)`, `Closes #25`) y cierre de la Fase 3 de bloques.

## 7. Cierre

PR #26, commits (`8c3095a` docs spec+plan, `e5c7501` RED, `6b11258` feat, `4b4e0f2` fix editor, `0654cb5` tests, `65a2eec` docs, `6c54054` archive), y los follow-ups: (a) `duration` en segundos — un `"00:42:10"` daría `0:00`; (b) `supports.align` declarado pero el SSR no emite `alignwide/alignfull`; (c) el runtime no fusiona `BlockDef` ni fuentes de binding de plugins en el editor (`crates/wprs-admin/src/screens/edit_form_blocks.rs:1045`, `crates/wprs-blocks/src/editor_data.rs`) — afecta también a `wprs-cf`; (d) `T3.14–T3.16` pendientes de prueba en WP real; (e) no se unificó `block_attrs_json` con `timestamp_helper::php_attrs_to_json` (políticas de conversión distintas).