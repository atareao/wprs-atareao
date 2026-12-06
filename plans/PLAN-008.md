# PLAN-008 — Bloque Podcast Player (T3.1–T3.4)

Issue: #25 · Change OpenSpec: `atareao-podcast-player` · Rama: `feature/atareao-podcast-player` (desde `development`)

## 0. Hallazgos verificados

- Block Bindings **sí existen**: `BlockBindingSource` + `register_block_bindings_source` (`crates/wprs-sdk/src/extensions.rs:186,616`), resolución en runtime (`crates/wprs-runtime/src/lib.rs:3349-3380`) y motor en `crates/wprs-blocks/src/bindings.rs:187`. Patrón: `wp-content/plugins/wprs-cf/src/integrations.rs:19-35`.
- La fuente `atareao/podcast` **ya está registrada** (`src/rest_fields.rs:74-86`) y resuelve `mp3-url`, `number`, `season`, `duration`, `guid`, `post_views`; **le falta `id`**.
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

- [x] 1.1 RED unitarios `podcast_player.rs` (parseo, autoPlay, descarga, tema, escapado, `javascript:`, fallback, sin episodio).
- [x] 1.2 RED unitario `resolve_podcast_binding` con `key: "id"` y clave desconocida.
- [x] 1.3 RED `tests/podcast_assets.rs` (manifiesto, 3 handles, ficheros).
- [x] 1.4 RED `blocks/podcast-player/player.test.cjs` (helper del editor).
- [x] 1.5 CLI: solo fallan los nuevos.
- [x] 2.1 GREEN `rest_fields.rs` (`id`).
- [x] 2.2 GREEN `podcast_player.rs` (attrs + HTML + filtro + episodio desde meta).
- [x] 2.3 GREEN `block.json`.
- [x] 2.4 GREEN registro en `lib.rs` + tests de contrato actualizados.
- [ ] 2.5 GREEN `index.js`, `editor.css`, `style.css`.
- [ ] 3.1 fmt + clippy + node en verde.
- [ ] 3.2 Auditoría `@rust-reviewer` + `@react-reviewer` y correcciones.
- [ ] 3.3 `cargo test --workspace --all-features` en verde.
- [ ] 4.1 `docs/podcast-player-block.md`.
- [ ] 4.2 Marcar T3.1–T3.4 en `openspec/changes/atareao-migration/tasks.md`.
- [ ] 4.3 Validar y archivar el change; PR a `development`; archivar plan; `HANDOFF.md`.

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
