## 1. Red
- [x] 1.1 Test plugin (`cpts.rs`): `assert!(def.map_meta_cap)` para los cinco
      CPTs; renombrar `only_tutorial_maps_meta_capabilities`
- [x] 1.2 Test runtime (`crates/wprs-runtime/tests/cpt_meta_caps.rs`): mapeo
      dinámico para los 4 tipos corregidos — admin edita/borra un podcast
      publicado, subscriber denegado al editar y al leer uno privado, author
      no edita/borra un podcast ajeno (sí el propio) — y caps de
      `/wp/v2/types?context=edit`

## 2. Implementación
- [x] 2.1 `base()` → `map_meta_cap: true`; `tutorial()` deja de marcarlo aparte
- [x] 2.2 Espejo del registro en `crates/wprs-admin/src/screens/menu.rs`
      (`plugin_defs()`)

## 3. Verificación
- [x] 3.1 `cargo test -p wprs-plugin-atareao-functionality` (329 ok, rojo
      antes del fix) y `cargo test -p wprs-runtime --features sqlite --test
      cpt_meta_caps` (ok; 17 checks en rojo con el fixture en
      `map_meta_cap=false`)
- [x] 3.2 `cargo test --workspace` verde; `cargo fmt` aplicado;
      `cargo clippy --workspace --all-targets -- -D warnings` con un único
      warning pre-existente de otro crate (`manual_contains` en
      `crates/wprs-admin/src/screens/menu.rs:2054`, código del PR #51,
      presente en origin — reportado, sin tocar)

