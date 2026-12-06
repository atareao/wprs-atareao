# Tasks — atareao/podcast-player (T3.1–T3.4)

Issue: [#25](https://github.com/atareao/wprs-atareao/issues/25) · Plan: `plans/PLAN-008.md` · Rama: `feature/atareao-podcast-player`

## 1. RED — tests primero

- [ ] 1.1 `src/podcast_player.rs`: unitarios de `parse_podcast_attributes` (defaults, números, cadenas numéricas, basura, `theme` fuera del enum) y de `render_podcast_player_html` (autoPlay, showDownload con y sin `_download_url`, tema, escapado, `javascript:` rechazado, fallback, `episodeId=0`/`postId=0`).
- [ ] 1.2 `src/rest_fields.rs`: unitario de `resolve_podcast_binding` con `key: "id"` (número), clave desconocida → `None`, y resolución por `args.post_id` y `block_context.postId`.
- [ ] 1.3 `tests/podcast_assets.rs`: manifiesto completo (tabla del Requirement 1), 3 handles con scope/`for_block`, existencia y no-vacío de los `src`.
- [ ] 1.4 `blocks/podcast-player/player.test.cjs`: helper puro del editor (etiqueta de episodio, normalización de la lista de la store, `parseInt` seguro) — contrato compartido con la preview.
- [ ] 1.5 CLI: los tests nuevos fallan; el resto sigue verde (`cargo test --workspace --all-features`, `node --test`).

## 2. GREEN — implementación mínima

- [ ] 2.1 `src/rest_fields.rs`: añadir `id` a `PODCAST_BINDING_KEYS` y devolverlo como número en `resolve_podcast_binding`.
- [ ] 2.2 `src/podcast_player.rs`: `PodcastPlayerAttributes { episode_id, auto_play, show_download, theme }` + `PodcastTheme`, parseo tolerante, `render_podcast_player_html` con `data-theme`, `autoplay`, descarga y validación de esquema, `episode_from_meta`, `register_podcast_render_callback`.
- [ ] 2.3 `blocks/podcast-player/block.json` conforme a la tabla del Requirement 1.
- [ ] 2.4 `src/lib.rs`: `BlockDef` + 3 assets + registro del filtro en `load()`; actualizar `block_definitions_match_contract` y `assets_match_contract`.
- [ ] 2.5 `blocks/podcast-player/index.js` (inspector con `getEntityRecords` + fallback `TextControl`, preview con el título del episodio), `editor.css`, `style.css`.

## 3. REFACTOR y verificación

- [ ] 3.1 `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `node --test` en verde.
- [ ] 3.2 Auditoría `@rust-reviewer` y `@react-reviewer`; corregir hallazgos y re-verificar.
- [ ] 3.3 `cargo test --workspace --all-features` 100% verde.

## 4. Entrega

- [ ] 4.1 `docs/podcast-player-block.md` (atributos, binding, fallbacks, decisiones D1–D6, limitaciones).
- [ ] 4.2 Marcar T3.1–T3.4 en `openspec/changes/atareao-migration/tasks.md`.
- [ ] 4.3 `openspec validate atareao-podcast-player --strict` + archivar el change.
- [ ] 4.4 Commits gitmoji, PR a `development` (`Closes #25`), archivar plan, `HANDOFF.md` y cierre de Fase 3.
