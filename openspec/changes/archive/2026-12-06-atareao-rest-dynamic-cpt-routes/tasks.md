# Tasks

## 1. RED — escenarios de la spec

- [x] 1.1 Escribir los tests de la R1 (tabla compuesta: builtin+dinámico, colisión descartada con aviso, `rest_base` inválido sin panic) y verificar que fallan (`cargo test -p wprs-rest dynamic_routes -- --nocapture`).
- [x] 1.2 Escribir los tests de las R2/R3 (colección e ítem de CPT dinámico: campos, `context=view|edit|embed`, `X-WP-Total`/`X-WP-TotalPages`/`Link`, `search`, 404 `rest_post_invalid_id` para id ajeno/inexistente) y verificar que fallan.
- [x] 1.3 Escribir los tests de la R4 (escrituras: 201 al crear con capacidad, 401/403 sin capacidad, `PATCH`, `DELETE`, campo no soportado ignorado) y verificar que fallan.
- [x] 1.4 Escribir los tests de la R5 (tipo con `show_in_rest=false` sin ruta ni entrada en `/wp/v2/types`; `rest_base` inválido visible pero sin ruta) y verificar que fallan.
- [x] 1.5 Escribir los tests de la R6 (`wp:items` presente sólo con ruta real, para builtin y dinámico) y verificar que fallan.
- [x] 1.6 Escribir los tests de la R7 (colección/ítem de términos dinámicos, campos y 404 `rest_term_invalid`) y verificar que fallan.
- [x] 1.7 Escribir el test de la R8 (regresión: respuestas y errores builtin, orden de precedencia y ruta gated) y verificar que falla sólo si el cambio altera el comportamiento builtin (debe nacer en verde y quedarse verde).

## 2. GREEN — tabla de rutas y descriptores

- [x] 2.1 Añadir `RouteOrigin`/`RouteEntry` en `routes.rs` y verificar con test unitario que cada builtin conserva patrón, métodos y `builtin_index`.
- [x] 2.2 Componer la tabla en `compiled_routes()` (`lib.rs:669-728`) con builtins + dinámicas del overlay, con descarte y `tracing::warn!` de colisiones/`rest_base` inválido; verificar que pasan 1.1 y que no hay panic.
- [x] 2.3 Cambiar `Matched` (`lib.rs:634`) a `entry: &'static RouteEntry` y adaptar los usos `routes::ROUTES[matched.index]` (`lib.rs:834, 860, 976, 1342-1465, 1571, 1604`); verificar con test que el origen y el patrón son correctos para builtin y dinámico.
- [x] 2.4 Verificar precedencia y atajo `exact_safe` con test: `/wp/v2/posts` sigue resolviendo a builtin aunque exista una dinámica con prefijo conflictivo; `cargo test -p wprs-rest`.

## 3. GREEN — `PostType` propio y resolución por tipo

- [x] 3.1 Mantener `PostType` (`read.rs:39-71`) como `&'static` (los builtin siguen siendo `const`) y construir el dinámico con `Box::leak` de arranque, manteniendo sus valores; verificar con test que `POST`/`PAGE`/`WP_BLOCK`/`ATTACHMENT`/`WP_NAVIGATION` producen los mismos campos que antes.
- [x] 3.2 Derivar `PostType` dinámico desde el overlay (`PostTypeArgs` + `supports`) para `formats`, `author`, `thumbnail`, `comments`, `viewable` y taxonomías; verificar con test unitario sobre un CPT fixture con y sin esos supports.
- [x] 3.3 Añadir la resolución por `rest_base` (builtin + overlay) y verificar con test que builtin y dinámico se resuelven y que un `rest_base` desconocido devuelve `None`.
- [x] 3.4 Ajustar las URLs de `_links` y paginación que usan `ty.rest_base` (`read.rs:1306`, `read.rs:1929-1948`) y verificar que un CPT dinámico genera su propia ruta en `Link` y `about`.

## 4. GREEN — handlers genéricos de posts y taxonomías

- [x] 4.1 Registrar handlers genéricos de colección/ítem para cada `RouteEntry` dinámico y resolver el tipo desde `Call.route`; verificar que pasan 1.2 y que los tests builtin siguen verdes (`cargo test -p wprs-rest posts`).
- [x] 4.2 Registrar permissions genéricas (lectura y `context`) para las rutas dinámicas; verificar con test 200/401/403 de `context=edit`.
- [x] 4.3 Registrar escrituras genéricas en `save.rs` (`POST`/`PUT`/`PATCH`) y `post_deletes.rs` (`DELETE`) resolviendo el tipo por ruta y respetando `capability_type`/`map_meta_cap`; verificar que pasa 1.3.
- [x] 4.4 Registrar handlers de términos genéricos en `endpoints/wp_rest_terms_controller/read.rs` y `term_writes.rs`, apoyados en `taxonomy_controllers.rs`; verificar que pasa 1.6.
- [x] 4.5 Verificar que las entradas builtin de handlers/permissions/validators no cambian (`cargo test -p wprs-rest`) y que `/wp/v2/posts` mantiene su respuesta.

## 5. GREEN — params, validators y `_links`

- [x] 5.1 Añadir la rama genérica en `route_args` (`params.rs:254`) por `RouteOrigin`, reutilizando la tabla de posts/terms y sin enumerar patrones; verificar con tests de `per_page`, `search`, `orderby` inválido y `context`.
- [x] 5.2 Permitir `context=edit` para `PostType`/`Taxonomy` sin listar patrones (`params.rs:1207-1253`) y verificar que pasa 1.2 y 1.3.
- [x] 5.3 Registrar validators genéricos donde el controlador de posts los tenga y verificar que un parámetro no soportado da el mismo error que en posts.
- [x] 5.4 Hacer que `discovery::route_items` (`discovery.rs:224-231`) consulte la tabla compuesta y verificar que pasan 1.4 y 1.5.

## 6. REFACTOR y documentación

- [x] 6.1 Unificar la construcción de rutas dinámicas de posts y taxonomías en un solo helper y verificar `cargo test --workspace --all-features` sin cambios de comportamiento.
- [x] 6.2 Documentar el orden de arranque (`install_content_types` antes de `compiled_routes`) con `debug_assert!` y test «instalar → compilar → enrutar».
- [x] 6.3 Crear `docs/rest-dynamic-routes.md` (qué es, ficheros, precedencia, colisiones, cómo verificar con `curl`, decisiones y follow-ups) y verificar que los comandos del documento funcionan tal cual contra el harness.
- [x] 6.4 Ejecutar `cargo fmt --check` y `cargo clippy --workspace --all-features -- -D warnings` y corregir sin cambiar comportamiento.

## 7. Verificación final

- [x] 7.1 Ejecutar `cargo test --workspace --all-features` y confirmar 100 % verde sin tests existentes editados (`git diff --stat -- '*tests*' '*_test.rs'` sin cambios no justificados).
- [x] 7.2 Ejecutar la suite de integración de arranque con el plugin fixture `atareao/podcast` (colección, ítem, escrituras, 404, `_links`) y confirmar el flujo del editor (listar y editar).
- [ ] 7.3 Pasar auditoría `@rust-reviewer` sobre el diff y resolver los hallazgos; re-ejecutar 7.1 (auditoría T0.14 pasada; pendiente la re-auditoría de cierre).
- [x] 7.4 Ejecutar `openspec validate atareao-rest-dynamic-cpt-routes --strict` y confirmar exit 0 antes de pedir aprobación.
