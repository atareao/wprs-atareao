# Change: Menú de wp-admin para post types registrados por plugins

## Why
El plugin `atareao-functionality` registra 5 CPTs públicos (tutorial, capitulo,
aplicacion, podcast, software) con front-end, REST y editor de bloques completos,
pero no aparecen en el menú de wp-admin: la única forma de crearlos es una URL
directa (`post-new.php?post_type=podcast`). Issue #50.

## What Changes
- `crates/wprs-admin/src/screens/menu.rs::build()` genera, para cada post type
  registrado con `show_ui`/`show_in_menu`, una entrada de menú superior
  (`edit.php?post_type=<name>`) con submenú "All X" / "Add X", labels
  plural/singular, icono (`menu_icon` del objeto, fallback `dashicons-admin-post`)
  y capability check según `capability_type`/`map_meta_cap`.
- Las pantallas `edit.php`/`post-new.php` de esos tipos fijan `parent_file` /
  `submenu_file` para resaltar el menú correcto.
- Posiciones de menú compatibles con WP (CPTs entre Posts y Comments).

## Impact
- `crates/wprs-admin/src/screens/menu.rs` (build: en lugar del comentario
  "custom types with a menu are not ported", iterar el registro de post types).
- `crates/wprs-admin/src/screens/editor.rs` / pantalla edit.php (parent_file).
- Tests: nuevos escenarios BDD en el crate admin; verificación HTTP contra la
  instancia local (5 menús visibles, crear un podcast end-to-end).
