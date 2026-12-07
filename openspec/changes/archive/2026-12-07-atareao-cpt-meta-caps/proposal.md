# Change: `map_meta_cap` true en los CPTs de atareao-functionality

## Why
El intento anterior (remap de meta-caps a primitivos en `wprs-auth::capabilities`)
fue **rechazado en review**: amplía permisos — quien tenga `edit_posts` podría
editar o borrar posts ajenos del tipo sin `edit_others_posts` — y no es fiel a
WP trunk: `get_post_type_capabilities()` apunta `edit_post` a la base singular
incondicionalmente (para `capability_type 'post'`, el literal `edit_post`). La
válvula de escape de WP no está ahí, sino en `WP_Post_Type::set_props`: si no
se pasan `capabilities` ni `map_meta_cap` y `capability_type` es `post`/`page`,
`map_meta_cap` pasa a `true` automáticamente (misma regla que ya replica
`crates/wprs-model/src/post/type_api.rs` para el registro PHP-style).

Causa raíz real: el plugin `atareao-functionality` registra podcast, software,
aplicacion y capitulo con `map_meta_cap: false` cuando WP real los tendría en
`true` — el legacy registra `'capability_type' => 'post'` sin `map_meta_cap`
explícito, y el comentario de `tutorial` en `cpts.rs` confirma que el legacy
mapeaba caps. Con `false`, el mapper de `map_meta_cap()` resuelve `edit_post`
al literal `edit_post`, que ningún rol posee, de modo que editar o borrar
cualquier post importado de esos tipos responde 403 incluso al admin.

## What Changes
- `wp-content/plugins/atareao-functionality/src/cpts.rs`: `base()` pone
  `map_meta_cap: true`; `tutorial()` deja de marcarlo aparte (los cinco CPTs
  quedan en `true`).
- Espejo del registro en los tests de `crates/wprs-admin/src/screens/menu.rs`
  (`plugin_defs()`): los cinco tipos en `true`.
- Tests del plugin: `assert!(def.map_meta_cap)` para los cinco; renombrar
  `only_tutorial_maps_meta_capabilities`.
- `crates/wprs-runtime/tests/cpt_meta_caps.rs`: reescrito para verificar el
  mapeo dinámico de meta caps (autoría/estado) de los tipos corregidos y los
  caps expuestos por `/wp/v2/types?context=edit`.
- Sin cambios en `wprs-auth`: el remap rechazado queda fuera del árbol.

## Impact
- Plugin `atareao-functionality` (registro de CPTs) y sus tests.
- Tests de integración de `wprs-runtime` (arnés `cpt_meta_caps`).
- Comportamiento: admin vuelve a poder editar/borrar posts publicados de los
  4 CPTs afectados; author edita/borra solo los suyos; subscriber queda
  denegado. Sin cambios de API ni de esquema.
