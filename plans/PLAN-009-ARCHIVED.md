# PLAN-009 — Rutas REST de colección e ítem para CPTs y taxonomías dinámicos (T0.14)

Issue: #4 · Change OpenSpec: `atareao-rest-dynamic-cpt-routes` (spec `wprs-rest/dynamic-routes`) · Rama: `feature/atareao-rest-dynamic-cpt-routes` (desde `development`)

## 0. Hallazgos verificados

- `crates/wprs-rest/src/routes.rs:12`: `ROUTES: &[(&str, &[&str])]` es una tabla estática generada de WP 7.1.4 y **el índice de la tabla es la identidad de la ruta** en todo el pipeline (`lib.rs:834, 860, 976, 1342-1465, 1571, 1604`).
- `lib.rs:669-728`: `compiled_routes()` compila `ROUTES` a regex dentro de un `OnceLock`, con atajo `exact_safe` y comentario de shadowing en `:711-722` (la primera coincidencia gana).
- `endpoints/wp_rest_posts_controller/read.rs:39-71`: `PostType` es todo `&'static` (`name`, `rest_base`, `taxonomies: &'static [(&'static str, &'static str)]`); handlers/permissions/validators se registran con patrones literales (`read.rs:1970-2090`).
- `params.rs:482, 528, 641-721, 1207-1253`: la validación hace `match` sobre patrones literales; un `rest_base` dinámico no cae en ninguna rama.
- Ya existe `install_content_types` (`type_objects.rs:1334-1412`) con overlay REST (`rest_base`, `RestType`, `RestTaxonomy`); `wp:items` se genera en `discovery.rs:224-231` (`route_items`) y hoy se vacía a propósito.
- Handlers de términos: `endpoints/wp_rest_terms_controller/read.rs:955-990` y `term_writes.rs:1208-1245`; `taxonomy_controllers.rs` no registra handlers.
- `openspec/changes/atareao-migration/specs/wprs-sdk-content-registry/spec.md:112` (R2) dice que estas rutas «no existen todavía: es el follow-up T0.14». Esa capability aún no está en `openspec/specs/`, así que no se puede declarar `MODIFIED`; al archivar `atareao-migration` hay que corregir su R2.

## 1. Objetivo

Que un CPT o taxonomía registrado en runtime por un plugin tenga rutas REST operativas de colección e ítem (`/wp/v2/<rest_base>` y `/wp/v2/<rest_base>/<id>`), con los mismos campos, paginación, permisos y errores que los tipos builtin, y que los índices de tipos anuncien sólo rutas que existen.

## 2. Alcance

**Incluye**: tabla de rutas compuesta en runtime, descriptor de ruta con origen, `PostType` propio (builtin prestado + dinámico desde el overlay), handlers/permissions/validators genéricos para rutas dinámicas, `params` genérico, `route_items` honesto, rutas de términos dinámicas, documentación.

**Non-goals**: unificar los handlers builtin con los dinámicos (follow-up), recompilar la tabla por petición, rutas de revisiones/autosaves para CPTs dinámicos, cambios en `crates/wprs-model` (sólo lectura del registro).

## 3. Decisiones

- **D1** Tabla compuesta = builtins primero + dinámicas del overlay en orden de registro; colisión de `rest_base` con un builtin → se descarta la dinámica con `tracing::warn!`, nunca panic ni abort del arranque.
- **D2** Identidad de ruta por descriptor `RouteEntry`/`RouteOrigin` (`Builtin` | `PostType(name)` | `Taxonomy(name)`), no por índice.
- **D3** `PostType` con `&'static`: los builtin siguen siendo `const` y el dinámico se construye con `Box::leak` de arranque, como ya hace el overlay (memoria de vida del proceso, sin `Cow`).
- **D4** Handlers builtin **intactos**; los dinámicos se registran aparte y resuelven el tipo por `Call.route`. Byte-compat por construcción.
- **D5** `params.rs`: rama genérica por `RouteOrigin` que reutiliza la tabla de posts/terms, sin enumerar patrones nuevos.
- **D6** `discovery::route_items` consulta la tabla compuesta: `wp:items` sólo si la ruta existe.
- **D7** Tipos con `show_in_rest = false` no generan ruta ni entrada en `/wp/v2/types`; `rest_base` inválido no genera ruta (el tipo puede seguir listado).
- **D8** La tabla se compila una vez por proceso a partir del registro tras `install_content_types`; nada de recompilar por petición.

## 4. Checklist (TDD)

### PR único: `feature/atareao-rest-dynamic-cpt-routes`

- [x] 1.1 RED R1: tabla compuesta (builtin + dinámico, colisión descartada con aviso, `rest_base` inválido sin panic).
- [x] 1.2 RED R2/R3: colección e ítem de CPT dinámico (campos, `context=view|edit|embed`, `X-WP-Total`/`X-WP-TotalPages`/`Link`, `search`, 404 `rest_post_invalid_id`).
- [x] 1.3 RED R4: escrituras (201 con capacidad, 401/403 sin ella, `PATCH`, `DELETE`, campo no soportado).
- [x] 1.4 RED R5: `show_in_rest=false` sin ruta ni entrada en `/wp/v2/types`; `rest_base` inválido sin ruta.
- [x] 1.5 RED R6: `wp:items` sólo con ruta real (builtin y dinámico).
- [x] 1.6 RED R7: colección/ítem de términos dinámicos y 404 `rest_term_invalid`.
- [x] 1.7 RED R8: regresión builtin (nace en verde y debe seguir en verde).
- [x] 2.1 GREEN `RouteOrigin`/`RouteEntry` en `routes.rs` con `builtin_index` preservado.
- [x] 2.2 GREEN `compiled_routes()` compuesta desde el overlay, con descarte y `tracing::warn!`.
- [x] 2.3 GREEN `Matched.entry` y adaptación de los usos de `routes::ROUTES[matched.index]`.
- [x] 2.4 GREEN precedencia y atajo `exact_safe` verificado.
- [x] 3.1 GREEN `PostType` con `&'static` + `Box::leak` de arranque y builtins equivalentes.
- [x] 3.2 GREEN `PostType` dinámico desde `PostTypeArgs` + `supports`.
- [x] 3.3 GREEN resolución por `rest_base` (builtin + overlay).
- [x] 3.4 GREEN `_links`/paginación por `ty.rest_base` (`read.rs:1306`, `:1929-1948`).
- [x] 4.1 GREEN handlers genéricos de colección/ítem para rutas dinámicas.
- [x] 4.2 GREEN permissions genéricas de lectura y `context`.
- [x] 4.3 GREEN escrituras genéricas (`save.rs`, `post_deletes.rs`) con `capability_type`/`map_meta_cap`.
- [x] 4.4 GREEN handlers genéricos de términos.
- [x] 4.5 GREEN builtin sin cambios (handlers/permissions/validators).
- [x] 5.1 GREEN rama genérica en `route_args` (`params.rs:254`).
- [x] 5.2 GREEN `context=edit` sin enumerar patrones (`params.rs:1207-1253`).
- [x] 5.3 GREEN validators genéricos.
- [x] 5.4 GREEN `discovery::route_items` contra la tabla compuesta.
- [x] 6.1 REFACTOR helper único para rutas dinámicas de posts y taxonomías.
- [x] 6.2 REFACTOR documentar orden `install_content_types` → `compiled_routes` con `debug_assert!` y test de arranque.
- [x] 6.3 `docs/rest-dynamic-routes.md` (precedencia, colisiones, verificación con `curl`, decisiones y follow-ups).
- [x] 6.4 `cargo fmt --all --check` y `cargo clippy --workspace --all-features -- -D warnings`.
- [x] 7.1 `cargo test --workspace --all-features` 100 % verde sin editar tests existentes.
- [x] 7.2 Integración de arranque con el CPT `atareao/podcast` (colección, ítem, escrituras, 404, `_links`).
- [x] 7.3 Auditoría `@rust-reviewer` y correcciones (primera auditoría NO-GO con 2 bloqueantes; corregidos B1 create_cap y B2 caps de taxonomías; re-auditoría GO).
- [x] 7.4 `openspec validate atareao-rest-dynamic-cpt-routes --strict` exit 0.

## 5. Verificación

```
cargo test --workspace --all-features
cargo clippy --workspace --all-features -- -D warnings
cargo fmt --all --check
openspec validate atareao-rest-dynamic-cpt-routes --strict
```

## 6. Entrega

PR a `development` (`✨ feat(rest): rutas de CPTs y taxonomías dinámicos (T0.14)`, `Closes #4`), archivo del change, plan archivado como `plans/PLAN-009-ARCHIVED.md` y `HANDOFF.md` actualizado.

## 7. Cierre

- Change archivado: `openspec/changes/archive/2026-12-06-atareao-rest-dynamic-cpt-routes/` → spec viva en `openspec/specs/wprs-rest/dynamic-routes/spec.md`.
- PR #28 fusionado en `development` (merge `aa94520`); issue #4 cerrado con comentario de trazabilidad.
- Auditoría: `@rust-reviewer` NO-GO inicial (B1 `create_cap` ignoraba `capability_type`, B2 taxonomías de plugin sin caps en `wprs-auth`); ambos corregidos y re-auditados a GO. Colisión parcial de `rest_base` corregida también.
- Verificación final: `cargo test --workspace --all-features` sin fallos, `cargo clippy --workspace --all-targets --all-features -- -D warnings` limpio, `cargo fmt --all --check` ok, `openspec validate atareao-rest-dynamic-cpt-routes --strict` válido.
- Follow-ups: unificar handlers builtin/dinámicos; rutas de revisiones/autosaves de CPTs dinámicos; corregir R2 de `wprs-sdk-content-registry` al archivar `atareao-migration`.
