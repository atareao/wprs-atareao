# Tasks — atareao/timestamp-helper (T3.11–T3.13)

Issue: [#22](https://github.com/atareao/wprs-atareao/issues/22) · Plan: `plans/PLAN-007.md` · Rama: `feature/atareao-timestamp-helper`

## 1. RED — tests primero

- [ ] 1.1 `blocks/timestamp-helper/timestamp.test.cjs`: vectores compartidos de `humanize` (tabla de la spec), formatos absolutos (`toIso`, `toRfc2822`, `toUnix`), TZ inválida, `null`/basura → fallo en verde.
- [ ] 1.2 `src/timestamp_helper.rs` `#[cfg(test)]`: parseo tolerante (default, valores reales, basura, pre-1970, fraccionario, saturación), `humanize` (mismos vectores que 1.1), formato principal, TZ `Europe/Madrid`, escapado anti-`<script>`.
- [ ] 1.3 `tests/timestamp_assets.rs`: `block.json` (tabla del Requirement 1), handles/scope/orden (Requirement 5), MIME por `src`.
- [ ] 1.4 CLI: `cargo test --workspace --all-features` falla solo en lo nuevo; `node --test blocks/timestamp-helper/*.test.cjs` falla; resto en verde.

## 2. GREEN — implementación mínima

- [ ] 2.1 `blocks/timestamp-helper/timestamp.js` (lógica pura, sin DOM) hasta pasar 1.1.
- [ ] 2.2 `src/timestamp_helper.rs`: `TimestampHelperAttributes`, `parse_timestamp_attributes`, `humanize`, `render_timestamp_html`, `register_timestamp_render_callback` hasta pasar 1.2.
- [ ] 2.3 `blocks/timestamp-helper/block.json` conforme al manifiesto de la spec.
- [ ] 2.4 `src/lib.rs`: `BlockDef` en `blocks()`, 4 `Asset` en `assets()` (orden de la tabla), `timestamp_helper::register_timestamp_render_callback(cx)` en `register()`, `mod timestamp_helper;` y dep `chrono`/`chrono-tz` en `Cargo.toml` hasta pasar 1.3.
- [ ] 2.5 `blocks/timestamp-helper/index.js` (inspector + preview) y `view.js` (refresco solo `human`); `editor.css` y `style.css`.

## 3. REFACTOR y verificación

- [ ] 3.1 `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` limpios.
- [ ] 3.2 `npx eslint`/formato del repo sobre los JS nuevos (si aplica); `node --test` en verde.
- [ ] 3.3 Auditoría `@rust-reviewer` sobre `src/timestamp_helper.rs` + `lib.rs`; `@react-reviewer` sobre `index.js`/`view.js`.
- [ ] 3.4 `cargo test --workspace --all-features` 100% verde.

## 4. Entrega

- [ ] 4.1 `docs/timestamp-helper-block.md` (qué es, ficheros, atributos, SSR vs cliente, handles, decisiones D1–D6, follow-ups).
- [ ] 4.2 Marcar T3.11–T3.13 en `openspec/changes/atareao-migration/tasks.md`.
- [ ] 4.3 `openspec validate atareao-timestamp-helper --strict`; `openspec archive atareao-timestamp-helper`.
- [ ] 4.4 Commits gitmoji, PR a `development`, cierre de issue #22 y `HANDOFF.md` actualizado.
