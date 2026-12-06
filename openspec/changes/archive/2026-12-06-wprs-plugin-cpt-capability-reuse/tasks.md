# Tasks

## 1. TDD — RED
- [x] 1.1 Ampliar el test único `install_capability_map_registers_dynamic_cpt_and_role_caps` con CPT base `("post","posts")` (`software` map=false, `aplicacion` map=true) y afirmar `Ok` + caps reutilizadas.
- [x] 1.2 `cargo test -p wprs-auth` → rojo→verde tras el fix.

## 2. GREEN — implementación mínima
- [x] 2.1 `install_capability_map_with_flags`: conflicto solo por `name`.
- [x] 2.2 Si `singular` es integrado, entrada `name`-keyed con las caps del integrado (sin duplicar bajo `singular`).
- [x] 2.3 `pairs` de rol filtran CPT reutilizadores (WP no toca roles del integrado).
- [x] 2.4 `cargo test -p wprs-auth` → verde.

## 3. REFACTOR / verificación
- [x] 3.1 `cargo test -p wprs-runtime --test content_boot` → verde.
- [x] 3.2 `cargo clippy -p wprs-auth --all-targets -- -D warnings` y `cargo fmt --all -- --check` limpios.
- [x] 3.3 Smoke real: `wprs --version` (`wprs 1.1.0`), `install`+`serve` OK (home 200, templates 200).
- [x] 3.4 `@rust-reviewer` APTO CON CAMBIOS → aplicados (filtrado de pares + coverage).

## 4. Entrega (hotfix)
- [x] 4.1 PR #47 (fix) y #48 (bump 1.1.1) → `main`; `development` sincronizada.
- [x] 4.2 Tag `v1.1.1` + re-`Release` (`version=v1.1.1, draft=false`) verificado (5/5 jobs, release no-draft, binario publicado `wprs 1.1.1`).
- [ ] 4.3 Archivar OpenSpec.
