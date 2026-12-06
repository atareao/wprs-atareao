# PLAN-003 — S4: bloque atareao/podcast-player (T3.1–T3.4)

- **Issue:** #11 (https://github.com/atareao/wprs-atareao/issues/11)
- **Rama:** feature/atareao-podcast-player (desde development)
- **Spec madre:** openspec/changes/atareao-migration/
- **Legacy de referencia:** /data/php/atareao.es/wp-content/plugins/atareao-functionality/

## Objetivo

Implementar el bloque dinámico `atareao/podcast-player` en el plugin Rust wprs-atareao, migrando la funcionalidad del plugin legacy atareao-functionality.

## Tareas

- [x] 1. Crear rama feature/atareao-podcast-player desde development.
- [x] 2. Spec SDD: openspec/changes/atareao-migration/specs/plugin-podcast-player/spec.md (contratos Rust + escenarios BDD Given/When/Then: render con enclosure, fallback sin enclosure, binding episodeId). Gate de aprobación del usuario antes de código.
- [x] 3. TDD RED: tests Rust fallidos para los escenarios de la spec (cargo test).
- [x] 4. TDD GREEN: implementación mínima (render server-side con <audio> desde enclosure, duración formateada, fallback sin enclosure, binding episodeId, registro del bloque). cargo test + cargo check.
- [x] 5. TDD REFACTOR: clippy -D warnings, fmt --check, tests en verde.
- [x] 6. Auditoría @rust-reviewer; corregir bloqueantes.
- [x] 7. Docs: docs/plugin-podcast-player.md.
- [x] 8. PR a development (gh, gitflow) y cierre del issue #11.

## Criterios de aceptación

- Spec con contratos y escenarios BDD en specs/plugin-podcast-player/spec.md.
- Tests TDD que cubran render con enclosure, fallback y binding.
- cargo test / clippy -D warnings / fmt --check en verde.
- Auditoría @rust-reviewer sin bloqueantes.
- PR fusionada a development; issue #11 cerrado.

## Notas

- Sin harness SQLite: persistencia real solo se valida contra base real.
- openspec validate --strict falla preexistente en todas las specs del change (sin CI).
- gh requiere -R atareao/wprs-atareao (upstream resuelve a cullenwebber/wprs).
- HANDOFF.md no se commitea (gitignored).
