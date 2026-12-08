# posts Specification

## Purpose
TBD - created by archiving change posts-trash-pipeline. Update Purpose after archive.

## Requirements

### Requirement: Trash de post vía admin
El sistema SHALL mover el post a status `trash` al recibir `post.php?action=trash&post=<id>` con permiso `delete_post` sobre el post.

#### Scenario: Trash con permisos
- Given un post publicado y un usuario con caps `delete_post`
- When se solicita `post.php?action=trash&post=<id>` con nonce válido
- Then el post queda con status `trash` y status previo guardado para restore

#### Scenario: Trash sin permisos
- Given un usuario sin caps `delete_post` sobre el post
- When se solicita trash
- Then se responde con error de permisos (403-equivalente), sin modificar el post

### Requirement: Trash vía REST
`DELETE /wp/v2/posts/<id>` SHALL poner el post en status `trash`. Con `?force=true` SHALL borrarlo permanentemente.

#### Scenario: DELETE simple hace trash
- Given un post con status `publish`
- When DELETE /wp/v2/posts/<id>
- Then el post queda en `trash` y la respuesta refleja el nuevo estado

#### Scenario: DELETE force=true borra permanentemente
- Given un post con status `trash`
- When DELETE /wp/v2/posts/<id>?force=true
- Then el post se elimina de la BD junto con meta, comentarios y revisiones

#### Scenario: DELETE force=true desde fuera de trash
- Given un post con status `publish`
- When DELETE /wp/v2/posts/<id>?force=true
- Then el post se elimina de la BD junto con meta, comentarios y revisiones, y la respuesta es `deleted:true` con el estado previo (paridad con WP trunk: `delete_item` con `force=true` llama `wp_delete_post( $id, true )` desde cualquier status, sin pasar por `wp_trash_post`)

### Requirement: Restore desde trash
El sistema SHALL permitir devolver el post a su status previo vía `post.php?action=untrash&post=<id>` y vía REST.

#### Scenario: Restore exitoso
- Given un post en `trash` con status previo guardado
- When se solicita untrash con permisos y nonce válidos
- Then el post vuelve a su status previo (p. ej. `publish`)

### Requirement: Hooks de ciclo de vida
Al trash/borrar/restore el sistema SHALL disparar los hooks WP correspondientes (`wp_trash_post` antes, `trashed_post` después; `before_delete_post` antes del borrado permanente; `untrashed_post` tras restore).

#### Scenario: Hooks en trash permanente
- Given un post en trash
- When se borra permanentemente
- Then se disparan `before_delete_post` y `delete_post`
