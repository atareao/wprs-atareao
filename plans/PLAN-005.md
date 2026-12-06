# PLAN-005 — Implementación de páginas de administración para atareao (T3.8)

- **Issue:** #17 — «atareao-admin-pages» (abierto)
- **Rama base:** `development`
- **Ramas de trabajo:** `feature/atareao-admin-pages`
- **Change OpenSpec:** `openspec/changes/atareao-admin-pages` (delta `specs/plugin-admin-pages/spec.md`)
- **Estado:** BORRADOR v1 — Artefactos OpenSpec creados (proposal, specs, design, tasks); pendiente de revisión de especificaciones y verificación de tests existentes.

## 0. Decisiones tomadas
<!-- Basado en el código recuperado de stash -->
- **D1 (implementado):** Uso de `wprs_sdk::register_admin_page` para las 3 integraciones (Matrix, PocketID, Mastodon).
- **D2 (implementado):** Almacenamiento de settings como JSON en `wp_options` (clave por integración).
- **D3 (implementado):** Seguridad mediante `manage_options` (403) y nonce por página (`atareao_{slug}_manage`).
- **D4 (implementado):** Flujo GET (formulario + `notice=saved`) / POST (guardar + redirigir) con escapado HTML de entradas.

## 1. Objetivo
1. Permitir la configuración de las integraciones Matrix, PocketID y Mastodon desde la interfaz `wp-admin`.
2. Asegurar la seguridad de la configuración mediante permisos (`manage_options`) y nonce por página.
3. Garantizar la persistencia de los settings en `wp_options` con manejo de errores y feedback al usuario.

## 2. Hallazgos verificados
<!-- Basado en el código recuperado de stash -->
- **Páginas:** Tres slugs definidos: `atareao-matrix`, `atareao-pocketid`, `atareao-mastodon`.
- **Settings:** Definidos los campos específicos para cada integración (e.g., `homeserver`, `issuer_url`, `instance_url`).
- **Seguridad:** Nonce verificados en POST; 403 si no tiene `manage_options`.
- **Flujo:** GET renderiza formulario + `notice=saved`; POST guarda y redirige a `admin.php?page=...&notice=saved`.
- **Validación:** Escapado HTML de entradas (`esc`) aplicado.

## 3. Alcance
- **Incluye:** Registro de las 3 páginas, manejo de settings en `wp_options`, lógica de seguridad (nonce/capability), flujo GET/POST.
- **No Incluye:** Auditoría de seguridad externa, documentación completa (eso es tarea pendiente), refactorización de código existente (solo se lee de stash).

## 4. Estrategia de entrega
1. **OpenSpec:** Revisar `proposal.md`, `specs/**/*.md`, `design.md`, `tasks.md` para asegurar cobertura completa de requisitos y escenarios BDD.
2. **Verificación:** Ejecutar `openspec validate` y `openspec status` para confirmar la integridad de los artefactos.
3. **TDD:** Ejecutar `cargo test` y `npx vitest run` (si aplica) para verificar los 13 tests existentes.
4. **Revisión:** Iniciar `@rust-reviewer` sobre `wp-content/plugins/atareao-functionality/src/admin_pages.rs` y `src/lib.rs`.
5. **Documentación:** Crear `docs/admin-pages.md` (referenciando el alcance y las decisiones).
6. **Cierre:** Crear PR a `development` y archivar el plan.

## 5. Riesgos
- **Riesgo de seguridad:** Dependencia de la correcta implementación del nonce y `manage_options`. Mitigación: Auditoría de seguridad externa o revisión profunda por `@rust-reviewer`.
- **Riesgo de persistencia:** Fallo en la lógica de guardado JSON en `wp_options` puede llevar a datos inconsistentes. Mitigación: Test de error de guardado y re-render con aviso.

## 6. Próximos pasos
- Revisar y aprobar los artefactos OpenSpec.
- Ejecutar `openspec validate atareao-admin-pages`.
- Ejecutar `openspec status --change atareao-admin-pages`.
- Iniciar TDD (verificación de tests existentes).
- Crear `docs/admin-pages.md`.
- Abrir PR.
