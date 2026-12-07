## 1. Red (tests primero)
- [x] 1.1 Test: menú HTML contiene `edit.php?post_type=podcast` + submenu All/Add para los 5 CPTs (given plugin activo)
- [x] 1.2 Test: post type sin show_ui no genera entrada
- [x] 1.3 Test: parent_file/submenu_file en edit.php y post-new.php de un CPT — verificado: edit.rs:733-735 fija `edit.php?post_type=<name>` para CPTs no jerárquicos (wp_block/page tienen ramas propias) y editor.rs:329-333 los de post-new.php; el lado menú (get_admin_page_parent + current) queda cubierto por el test `custom_type_screens_mark_their_menu_entry_current`
## 2. Implementación
- [x] 2.1 Iterar el registro de post types en `menu.rs::build()` y construir entradas (labels, icono, caps, posiciones 5..26)
- [x] 2.2 nopriv handling para tipos sin capacidad — via el filtro de caps existente (submenu filter + menu_nopriv), cubierto por el test del subscriber
- [x] 2.3 parent_file/submenu_file en las pantallas edit.php/post-new.php de CPTs — ya existía (edit.rs:716-735, editor.rs:329-333); verificado
## 3. Verificación
- [x] 3.1 `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check` — clippy/fmt limpios; `cargo test --workspace` verde (93 targets); `cargo test -p wprs-runtime --features sqlite --lib` = 78 pasan + los 6 fallos pre-existentes de mysql en config/setup_config (conocidos, idénticos en tree limpio)
- [ ] 3.2 E2E local: 5 menús visibles, crear un podcast desde wp-admin (post-new → publish → visible en /podcast/)
