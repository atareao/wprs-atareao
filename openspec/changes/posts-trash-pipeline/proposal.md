# Proposal: posts-trash-pipeline

## Why
El pipeline de trash/borrado no está implementado: `post.php?action=trash` responde 501 y `delete_item` del `wp_rest_posts_controller` no existe. Es un gap core de WordPress que impide eliminar contenido (issue #56, detectado tras el despliegue con la BD real de atareao.es). No afecta a CPTs ni caps (eso fue #52/#53).

## What Changes
- Implementar `action=trash` en post.php: mueve el post a status `trash` (soft delete), respeta caps `delete_post`.
- Implementar trash en REST: `DELETE /wp/v2/posts/<id>` → trash; `?force=true` → borrado permanente (solo permitido desde status trash).
- Implementar restore: `action=untrash` en post.php y `DELETE /wp/v2/posts/<id>?force=false`-equivalente (untrash vía REST cuando el post está en trash).
- Hooks WP compatibles: `wp_trash_post`, `trashed_post`, `before_delete_post`, `delete_post`, `untrashed_post`.
- Borrado permanente elimina el post, sus meta, comentarios y revisiones asociadas (consistente con WP trunk).

## Impact
- Code: controlador admin de posts (post.php), `wp_rest_posts_controller`.
- Specs: specs/posts/spec.md (delta: trash/delete/restore).
- Datos: la BD SQLite mantiene status `trash`; borrado permanente sí elimina filas.
