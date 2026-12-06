# Tasks

## 1. Setup
- [x] 1.1 Verificar la infraestructura de `atareao/opengist` (PR #16) y el registro de bloques/assets en `crates/wprs-sdk/src/plugin.rs`.

## 2. Contrato y Registro
- [x] 2.1 Implementar el contrato de assets definitivo (6 handles): `atareao-crontab-helper-cronstrue` (Editor + Front), `atareao-crontab-helper-cron` (Editor + Front), `atareao-crontab-helper-editor-script` (Editor), `atareao-crontab-helper-editor-style` (Editor), `atareao-crontab-helper-style` (Both), y `atareao-crontab-helper-view-script` (Front). Verificar que el `view-script` depende de `cronstrue`+calculador por orden de inserción (no por `deps`) y no usa `onclick` inline.
- [x] 2.2 Registrar el bloque `atareao/crontab-helper` en `block.json` con atributos: `expression`, `timezone`, `showNextRuns`, `locale`.

## 3. Implementación y Validación (RED/GREEN)
- [x] 3.1 **C1 (RED)** Test de contrato de assets: Verificar que `block.json` parsea atributos y que el registro de assets es correcto.
- [x] 3.2 **C2 (RED)** Test de validación de expresión (válida/inválida) y cálculo de próximas ejecuciones (función JS pura testeable). Verificación por contrato (test Rust) + test del calculador mediante `node --test` (si disponible) o revisión manual.
- [x] 3.3 **C3 (GREEN)** Implementar `blocks()`/`assets()` en el plugin.
- [x] 3.4 **C4 (GREEN)** Implementar el flujo SSR (Rust) + `view.js` (cliente).

## 4. Finalización
- [x] 4.1 **C5 (GREEN)** Test de ruta estática (MIME) reutilizando el harness existente.
- [ ] 4.2 **C6** Verificación final, revisión, documentación (`docs/crontab-helper-block.md`) y PR a `development`.