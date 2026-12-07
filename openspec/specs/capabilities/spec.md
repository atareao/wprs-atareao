# capabilities Specification

## Purpose
TBD - created by archiving change atareao-cpt-meta-caps. Update Purpose after archive.

## Requirements

### Requirement: Los CPTs del plugin registran map_meta_cap true
Los cinco post types de `atareao-functionality` (tutorial, capitulo,
aplicacion, podcast, software) se registran con `map_meta_cap: true` y
`capability_type ("post","posts")` — lo que `WP_Post_Type::set_props` deduce
para el registro legacy `'capability_type' => 'post'` sin argumento de caps.
Con ello `map_meta_cap()` resuelve los meta caps por autoría y estado en vez
de al literal `edit_post`/`read_post`/`delete_post` que nadie posee.

#### Scenario: Admin edita un podcast publicado
- **Given** un post `podcast` publicado cuyo autor es otro usuario
- **When** un admin evalúa `current_user_can('edit_post', <id>)` o envía
  `PATCH /wp/v2/podcast/<id>`
- **Then** `true` y 200 respectivamente, con el título aplicado

#### Scenario: Admin borra un podcast publicado
- **Given** un post `podcast` publicado
- **When** un admin envía `DELETE /wp/v2/podcast/<id>`
- **Then** 200 y el post pasa a `trash`

#### Scenario: Subscriber denegado al editar y al leer un podcast privado
- **Given** un `podcast` publicado y otro `private`, ambos de otro autor, y
  un subscriber cuyo único cap es `read`
- **When** `PATCH /wp/v2/podcast/<id>` del publicado o
  `current_user_can('read_post', <id>)` del privado
- **Then** 403 (`rest_cannot_edit`) y `false`

#### Scenario: Author no puede editar ni borrar un podcast ajeno publicado
- **Given** un post `podcast` publicado de otro autor y un author con los
  caps del rol WP (sin `edit_others_posts` ni `delete_others_posts`)
- **When** `current_user_can('edit_post'/'delete_post', <id>)` o
  `PATCH`/`DELETE /wp/v2/podcast/<id>`
- **Then** `false` y 403; sobre un podcast propio publicado sí puede
  (`edit_published_posts`/`delete_published_posts`)

#### Scenario: Los caps expuestos por /wp/v2/types son coherentes con map_meta_cap
- **Given** `podcast` registrado con `map_meta_cap=true`
- **When** un admin solicita `GET /wp/v2/types/podcast?context=edit`
- **Then** `capabilities` lleva la firma de `map_meta_cap=true`: el literal
  `edit_post: "edit_post"` de la base singular (sin remap a primitivos) junto
  a `read`, `edit_published_posts`, `delete_published_posts` y
  `create_posts: "edit_posts"`
