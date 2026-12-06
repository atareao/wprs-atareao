# PLAN-010 — Hotfix: reutilización de capacidades integradas en CPT dinámicos

- **Issue:** #46 (desbloquea #37)
- **OpenSpec:** `openspec/changes/wprs-plugin-cpt-capability-reuse`
- **Tipo:** hotfix (bug crítico de arranque, artefactos v1.1.0 inoperables)

## Objetivo
Que `install_capability_map_with_flags` acepte CPT con
`capability_type => 'post'` reutilizando las caps integradas, de modo que el
binario arranque.

## Alcance
- `crates/wprs-auth/src/capabilities.rs` (lógica + test único de instalación).
- Sin cambios en `wprs-runtime`, `cpts.rs` ni `POST_TYPES`.

## Pasos (TDD)
1. RED: ampliar el test de instalación con `(software, post, posts, false)`.
2. GREEN: conflicto solo por `name`; si `singular` es integrado, entrada
   `name`-keyed con caps del integrado.
3. REFACTOR: clippy/fmt; `cargo test -p wprs-runtime`.
4. Smoke: `target/debug/wprs --version`, `install`, `serve`.
5. `@rust-reviewer`.
6. Entrega: PR `hotfix/*` → `main`, bump `1.1.1` (Cargo.toml+Cargo.lock),
   re-release (`gh workflow run Release -f version=v1.1.1 -f draft=false`),
   sync `development`, archivar OpenSpec.

## Criterio de aceptación
- [x] `install_plugin_content` real devuelve `Ok`.
- [x] Conflicto real (`page`) sigue fallando; instalación única intacta.
- [x] Binario arranca; release v1.1.1 con artefactos funcionales.
