# PLAN-011 — Pipeline de trash/borrado de posts (issue #56)

Referencia: https://github.com/atareao/wprs-atareao/issues/56
Change OpenSpec: openspec/changes/posts-trash-pipeline/

## Goal
Implementar trash (soft delete), restore y borrado permanente de posts, vía admin (post.php action=trash/untrash) y REST (delete_item del wp_rest_posts_controller), alineado con WP trunk y con hooks de ciclo de vida.

## Tareas
1. SDD: propuesta + delta spec + tasks en openspec/changes/posts-trash-pipeline/ (este plan). Aprobación del usuario antes de código.
2. TDD RED: tests de trash/restore/delete con caps y hooks (tasks 1.1–1.7 del change).
3. TDD GREEN: estado trash + handlers admin + REST delete_item + borrado permanente + hooks (tasks 2.1–2.5).
4. REFACTOR: clippy -D warnings, fmt, suite completa verde.
5. Auditoría @rust-reviewer, PR a development, E2E local con el post id 43, archive del change y cierre del issue #56.

## Criterios de aceptación
Los de la issue #56: trash/restore/delete funcionan por admin y REST, tests cubren happy path y error cases, clippy/fmt limpios.

## Riesgos
- Contrastar caps con WP trunk (lección de #52: review rechazó ampliación de permisos por suposición).
- `cargo test -p wprs-runtime --lib` sin features tiene 6 fallos pre-existentes conocidos (config/mysql), no tocar.
