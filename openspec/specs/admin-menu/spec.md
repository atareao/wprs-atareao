# admin-menu Specification

## Purpose
TBD - created by archiving change atareao-cpt-admin-menu. Update Purpose after archive.

## Requirements

### Requirement: Menú de admin para post types de plugins
El pipeline del menú de wp-admin genera una entrada superior por cada post type
registrado con `show_ui` y `show_in_menu` truthy (excluyendo `post` y `page`,
que tienen entradas dedicadas).

#### Scenario: CPT público aparece en el menú
- **Given** el plugin `atareao-functionality` activo con sus 5 CPTs
- **When** un admin con `edit_posts` carga `wp-admin/index.php`
- **Then** el HTML contiene, por cada CPT, un ítem de menú `edit.php?post_type=<name>`
  con el label plural y `menu_icon`/dashicon, y un submenú con
  "All <label>" → `edit.php?post_type=<name>` y "Add <label>" →
  `post-new.php?post_type=<name>`

#### Scenario: CPT sin show_ui no aparece
- **Given** un post type registrado con `show_ui = false`
- **When** se construye el menú
- **Then** no hay entrada de menú para ese tipo

#### Scenario: Sin capacidad no aparece (nopriv)
- **Given** un usuario sin `edit_posts` para un tipo con capability_type `post`
- **When** se construye el menú
- **Then** la entrada va a `submenu_nopriv`/`menu_nopriv` o se omite

### Requirement: Estado activo del menú en pantallas CPT
- **Given** un CPT con entrada de menú
- **When** el admin navega a `edit.php?post_type=tutorial` o `post-new.php?post_type=podcast`
- **Then** `parent_file` = `edit.php?post_type=<name>` y el ítem se resalta
  como actual (`wp-has-current-submenu wp-current` / `current`)

### Requirement: Posición y orden compatibles con WordPress
- **Given** los 5 CPTs del plugin registrados
- **When** se renderiza el menú
- **Then** las entradas CPT se insertan en posiciones libres del rango
  default de WP (5..26, entre Posts/Pages y Comments) sin colisionar con
  Dashboard/Posts/Pages/Comments, respetando el orden de registro
