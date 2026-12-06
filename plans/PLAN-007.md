# PLAN-007 — Bloque Timestamp Helper (T3.11–T3.13)

Issue: #22 · Change OpenSpec: `atareao-timestamp-helper` · Rama: `feature/atareao-timestamp-helper` (desde `development`)

## 0. Decisiones aprobadas

- **D1** `chrono` + `chrono-tz` (ya en el workspace) para fechas y zonas IANA; sin reimplementar calendario.
- **D2** Absolutos (unix/ISO/RFC 2822) solo en Rust; el relativo se calcula en Rust y se refresca en cliente con `view.js`.
- **D3** `format` marca la fila principal (`data-primary`); las cuatro filas se emiten siempre.
- **D4** `humanize(now, ts)` pura con `now` inyectado; paridad exacta Rust/JS.
- **D5** 4 handles sin `deps` (printer de tema clásico); el orden expresa la dependencia.
- **D6** Parseo total y escapado: nunca pánico, nunca HTML inyectable.

## 1. Objetivo

Entregar el bloque `atareao/timestamp-helper` (conversión de timestamp a unix/ISO 8601/RFC 2822/relativo con TZ IANA) cerrando T3.11–T3.13, reutilizando la infraestructura de `atareao/opengist` y `atareao/crontab-helper`.

## 2. Alcance

**Incluye**
- `blocks/timestamp-helper/{block.json,index.js,view.js,timestamp.js,editor.css,style.css}`.
- `src/timestamp_helper.rs` (parseo, `humanize`, render, filtro `render_block_atareao/timestamp-helper`).
- Registro en `lib.rs` (`blocks()`, `assets()`, `register()`), deps `chrono`/`chrono-tz` en `Cargo.toml`.
- Tests: unitarios Rust, contrato/MIME `tests/timestamp_assets.rs`, `node --test` de `timestamp.test.cjs`.
- `docs/timestamp-helper-block.md`.

**Non-goals**
- i18n del relativo a otros idiomas; selector visual de fecha; cambios en `crates/wprs-sdk`.

## 3. Referencias

- Contrato del bloque y Scenario 5: `openspec/changes/atareao-migration/specs/plugin-blocks/spec.md`.
- Spec delta (fuente de verdad de escenarios): `openspec/changes/atareao-timestamp-helper/specs/plugin-blocks/timestamp-helper/spec.md`.
- Patrón a copiar: `blocks/crontab-helper/` + `src/crontab_helper.rs` + `tests/crontab_assets.rs`.

## 4. Checklist (TDD)

### PR único: `feature/atareao-timestamp-helper`

- [x] 1.1 RED `timestamp.test.cjs` (vectores `humanize` + formatos absolutos + TZ inválida).
- [x] 1.2 RED unitarios `timestamp_helper.rs` (parseo basura, pre-1970, fraccionario, saturación, escapado, TZ Madrid).
- [x] 1.3 RED `tests/timestamp_assets.rs` (manifiesto, 4 handles/scope/orden, MIME).
- [x] 1.4 CLI: tests nuevos fallan; resto verde.
- [x] 2.1 GREEN `timestamp.js`.
- [x] 2.2 GREEN `src/timestamp_helper.rs`.
- [x] 2.3 GREEN `block.json`.
- [x] 2.4 GREEN registro en `lib.rs` + `Cargo.toml`.
- [x] 2.5 GREEN `index.js`, `view.js`, `editor.css`, `style.css`.
- [x] 3.1 `cargo fmt --all --check` + `cargo clippy --workspace --all-targets -- -D warnings`.
- [x] 3.2 `node --test blocks/timestamp-helper/*.test.cjs` en verde.
- [x] 3.3 Auditoría `@rust-reviewer` y `@react-reviewer`; corregir hallazgos.
- [x] 3.4 `cargo test --workspace --all-features` 100% verde.
- [x] 4.1 `docs/timestamp-helper-block.md`.
- [x] 4.2 Marcar T3.11–T3.13 en `openspec/changes/atareao-migration/tasks.md`.
- [x] 4.3 `openspec validate atareao-timestamp-helper --strict` + archivar el change.
- [x] 4.4 Commits gitmoji, PR a `development`, cerrar issue #22, actualizar `HANDOFF.md`.

## 5. Verificación

```
cargo test --workspace --all-features
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
node --test wp-content/plugins/atareao-functionality/blocks/timestamp-helper/*.test.cjs
openspec validate atareao-timestamp-helper --strict
```

## 6. Entrega

PR a `development` con título `✨ feat(blocks): bloque Timestamp Helper (T3.11–T3.13)` y `Closes #22`; al mergear, archivar plan como `plans/PLAN-007-ARCHIVED.md`.
