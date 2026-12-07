# Tasks: posts-trash-pipeline

## 1. RED (tests)
- [x] 1.1 Test: `post.php?action=trash` mueve post publicado a `trash` y guarda status previo
- [x] 1.2 Test: trash sin permiso `delete_post` → error, post sin modificar
- [x] 1.3 Test: REST `DELETE /wp/v2/posts/<id>` → trash
- [x] 1.4 Test: REST `DELETE ...?force=true` desde trash → borrado permanente con meta/comentarios/revisiones
- [x] 1.5 Test: REST `DELETE ...?force=true` desde publish → borrado permanente (paridad trunk)
- [x] 1.6 Test: untrash (admin y REST) restaura status previo
- [x] 1.7 Test: hooks `before_delete_post`/`delete_post`/`trashed_post`/`untrashed_post` se disparan

## 2. GREEN (implementación mínima)
- [x] 2.1 Estado `trash` en ciclo de vida de posts + almacenamiento de status previo (`_wp_trash_meta_status` / `_wp_trash_meta_time` meta)
- [x] 2.2 Handler `action=trash`/`action=untrash` en post.php con caps y nonce
- [x] 2.3 `delete_item` en `wp_rest_posts_controller` (trash/force) con checks de permiso
- [x] 2.4 Borrado permanente: eliminar post + meta + comentarios + revisiones
- [x] 2.5 Disparo de hooks de ciclo de vida

## 3. REFACTOR / CI
- [x] 3.1 `cargo clippy --workspace --all-targets -- -D warnings` limpio
- [x] 3.2 `cargo fmt` aplicado
- [x] 3.3 `cargo test --workspace` verde (excepción conocida: 6 fallos pre-existentes de config/mysql en wprs-runtime sin features)

## 4. Validación
- [ ] 4.1 Auditoría @rust-reviewer antes de abrir PR
- [ ] 4.2 PR feature/* → development, referencia issue #56
- [ ] 4.3 E2E local: trash + restore del post de prueba E2E id 43 (podcast) y borrado permanente
- [ ] 4.4 `openspec archive posts-trash-pipeline`

## Notas de decisión (GREEN, contraste con WP trunk)

Fuentes verificadas contra `wordpress-develop` trunk (7.1-dev, diciembre 2026):
`src/wp-includes/rest-api/endpoints/class-wp-rest-posts-controller.php::delete_item`
y `src/wp-includes/post.php::wp_delete_post/wp_untrash_post/wp_trash_post`.

1. **(c) DELETE sin force sobre post en trash → 410 `rest_already_trashed` (WP trunk gana, test ajustado).**
   WP trunk (`delete_item`, rama `else` no-force) responde `rest_already_trashed` con
   status 410 cuando el post ya está en trash; no existe untrash vía DELETE en core.
   El RED original esperaba 200 + restore por DELETE: se ajustó el test
   (`posts_trash_pipeline.rs`, escenario 1.6 REST) a 410 + post intacto en trash, y el
   restore REST se cubre por la vía canónica que usa el editor de bloques
   (`restorePost` → `saveEntityRecord`): `PUT /wp/v2/posts/<id>` con `status=publish`.
   El save path ya soporta la transición trash→otro status (restaura `_wp_desired_post_slug`,
   `save.rs::wp_save_post_array`).
2. **(a) Paridad con trunk: `force=true` borra permanentemente desde cualquier status.**
   En trunk, `delete_item` con `force=true` llama `wp_delete_post( $id, true )` desde
   cualquier status (la ruta a `wp_trash_post()` en `wp_delete_post` exige
   `! $force_delete`), es decir: trunk SÍ borra permanentemente un post publicado vía
   REST. La decisión revisada del change (borrado permanente solo desde trash; desde
   cualquier otro status `force=true` solo hace trash) se revierte por decisión del
   usuario para mantener paridad exacta con trunk: se elimina el guard
   `if force && status != b"trash"` en `delete()` (`post_deletes.rs`) y el escenario 1.5
   pasa a esperar borrado permanente desde publish (filas post+meta+comentarios+
   revisiones eliminadas, respuesta `deleted:true` con el estado previo).
   `wp_delete_post()` (llamada PHP-equivalente, WP-CLI) mantiene la misma semántica trunk:
   force borra siempre.
3. **(b) `wp_untrash_post` restaura el status previo.** Trunk desde 5.6 alimenta el filtro
   `wp_untrash_post_status` con `'draft'` por defecto y ofrece el helper
   `wp_untrash_post_set_previous_status()` para restaurar el status previo. El port alimenta
   el filtro con el status previo (default = status previo, draft cuando no hay meta) y
   acepta como resultado el status previo o `draft`; cualquier otro valor sigue en
   `Unsupported`. El filtro mantiene la firma trunk `(value, post_id, previous_status)`.4. **(d) `delete_rows` dispara los hooks de borrado también por revisión.** Se elimina el
   gate `require_unhooked` que rechazaba `before_delete_post`/`delete_post`/… cuando el post
   tenía revisiones; ahora cada revisión pasa por la misma secuencia que el post
   (`before_delete_post`, `delete_post`, `deleted_post`, `after_delete_post` y los nombres
   dinámicos `delete_post_{post_type}`/`deleted_post_{post_type}`, que con `post_type`
   `revision` se llaman literalmente `delete_post_revision`/`deleted_post_revision`) y el
   post conserva su limpieza de menu items. El nombre explícito que el port no dispara y
   sigue vigilado por `delete_checks_with` es `wp_delete_post_revision`: es la acción que
   dispara la función `wp_delete_post_revision()` de trunk tras borrar, no un nombre
   dinámico.

## Ronda de review (fixes pre-PR, veredicto: corregir antes de PR)

- [x] R1 (bloqueante) Untrash a `publish` re-cuenta los términos y emula la transición:
  trunk restaura vía `wp_insert_post` → `wp_transition_post_status`, que dispara
  `transition_post_status`/`trash_to_publish`/`publish_post` y re-cuenta términos al entrar
  en publish. `wp_untrash_post` replica el bloque de `trash()` (por taxonomía:
  `object_tt_ids` → `update_term_count`) cuando el status restaurado es `publish`, y
  `transition_post_status`, `trash_to_publish`, `publish_post` y `publish_page` pasan al
  guard `require_unhooked` (el port no dispara esas acciones). Test 1.8.
- [x] R2 Los nombres dinámicos `delete_post_revision`/`deleted_post_revision` salen del
  guard de `delete_checks_with` (ahora `delete_rows` los dispara con `(post_id, $post)`,
  como trunk); se mantiene `wp_delete_post_revision` (nombre explícito, el port no lo
  dispara). Ver la nota 4 corregida.
- [x] R3 Orden de hooks: trunk 7.1 dispara `delete_post_{$post_type}` antes que
  `delete_post` y `deleted_post_{$post_type}` antes que `deleted_post`; reordenado en
  `delete_rows`. Test 1.7 pasa a exigir exactamente 2 disparos (revisión + post).
- [x] R4 `pre_delete_post` se aplica por revisión, como trunk dentro de
  `wp_delete_post($revision_id)` (fuerza `false`): un callback que responde valor conserva
  la revisión y el post se borra igual (el `foreach` de trunk ignora el retorno).
- [x] R5 `clean_post_cache` al borrar: trunk lo ejecuta por cada fila borrada (post y cada
  revisión). `delete_rows` llama `wprs_query::cache::clean_post_cache` tras cada fila y el
  hook `clean_post_cache` entra en el guard de `delete_checks_with` (patrón de las otras
  rutas de escritura: caché inline, hook vigilado).
- [x] R6 `force=true` desde cualquier status: `delete()` y `wp_delete_post()` aceptan con
  force todos los statuses del registro (`wprs_model::registry::POST_STATUSES`); un status
  custom sigue en `Unsupported`. Sin force se mantienen draft/pending/trash/publish/private
  (documentado en el doc del módulo).
- [x] R7 `_wp_trash_meta_status` corrupto: un status inválido se sanea a `draft` (como
  trunk vía `wp_insert_post`) en vez de escribirse crudo en `posts.post_status`. Test 1.12.
  Pins nuevos: 1.9 (callback → draft), 1.10 (callback → valor no soportado → Unsupported),
  1.11 (untrash sin meta → draft por defecto).
