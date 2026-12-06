# PLAN-006 — Bloque Crontab Helper (T3.8–T3.10)
 
- **Issue:** #19 — «atareao-crontab-helper» (abierto)
- **Rama base:** `development`
- **Ramas de trabajo:** `feature/atareao-crontab-helper`
- **Change OpenSpec:** `openspec/changes/atareao-migration` (delta `specs/plugin-blocks/spec.md` L71-92, Scenario 4 L139-144)
- **Estado:** C1–C5 completados, C6 pendiente (PR)
 
## 0. Decisiones APROBADAS

- **D1 — Librerías JS:** Vendorizar `cronstrue` + calculador propio acotado para próximas ejecuciones (5 campos, soporta `*`, `,`, `-`, `/`, nombres de día/mes).
- **D2 — SSR vs cliente:** SSR (Rust) pinta la expresión; `view.js` calcula y pinta las próximas N ejecuciones en cliente.
- **D3 — Timezone:** Cálculo por defecto con la TZ del navegador; atributo `timezone` documentado.
- **D4 — Handles de Assets:** El contrato de assets se amplió de 4 a 6 handles (`cronstrue` + `cron.js` compartidos entre editor y front), necesario para la librería compartida.
 
## 1. Objetivo
 
1. Entregar el bloque `atareao/crontab-helper` (T3.8–T3.10) reutilizando la infraestructura de `atareao/opengist` (registro de blocks y assets).
2. Asegurar que el bloque sea funcional, seguro y cumpla con los estándares de TDD (RED/GREEN).
 
## 2. Hallazgos verificados
 
- **Infraestructura:** Reutiliza `Plugin::blocks()`/`BlockDef` y `Plugin::assets()` (`ScriptAsset`/`StyleAsset`/`AssetScope`/`for_block`) de `atareao/opengist` (PR #16).
- **Registro:** `crates/wprs-sdk/src/plugin.rs` provee la base para el registro server-side.
- **Assets:** `wp-content/plugins/atareao-functionality/blocks/opengist/` contiene plantillas (`block.json`, `index.js`, `style.css`, `view.js`).
- **Docs:** `docs/opengist-block.md` y `docs/blocks-extension-registry.md` definen el patrón de declaración y limitaciones.
 
## 3. Alcance
 
### Incluye
- Declaración del bloque `atareao/crontab-helper` en `blocks()` y `assets()` del plugin.
- Implementación de `block.json` con atributos (expresión default `* * * * *`, timezone `UTC`, showNextRuns `5`, locale `es`).
- Definición de handles de assets: editor-script Editor, editor-style Editor, style Both, view-script Front (con vendor de cronstrue + calculador).
- Implementación del flujo SSR + `view.js` para cálculo de próximas ejecuciones.
 
### Non-goals
- Refactorización de la infraestructura de `atareao/opengist` (PR #16).
- Solución definitiva de las decisiones D1-D3 (requiere aprobación).
- Modificación de caminos de encolado de assets en el tema clásico/admin (se reutiliza la infraestructura existente).
 
## 4. Contrato / Assets
 
| Atributo | Valor Default | Descripción |
| :--- | :--- | :--- |
| `expression` | `* * * * *` | Expresión cron. |
| `timezone` | `UTC` | Zona horaria para el cálculo. |
| `showNextRuns` | `5` | Número de próximas ejecuciones a mostrar. |
| `locale` | `es` | Idioma de la descripción. |
 
**Handles de Assets (6):**
- `atareao-crontab-helper-cronstrue` (Editor + Front, `for_block: atareao/crontab-helper`)
- `atareao-crontab-helper-cron` (Editor + Front, `for_block: atareao/crontab-helper`)
- `atareao-crontab-helper-editor-script` (Scope: Editor)
- `atareao-crontab-helper-editor-style` (Scope: Editor)
- `atareao-crontab-helper-style` (Scope: Both)
- `atareao-crontab-helper-view-script` (Scope: Front, `for_block: atareao/crontab-helper`)
 
## 5. Checklist de tareas (TDD)
 
### PR ÚNICO: `feature/atareao-crontab-helper`
- [x] **C1 (RED)** Tests de contrato de assets: `block.json` parsea atributos, `name`/`attributes` coinciden, `index.js` registra `atareao/crontab-helper`, sin `onclick=`, `style.css`/`editor.css` presentes.
- [x] **C2 (RED)** Test de validación de expresión (válida/inválida) y cálculo de próximas ejecuciones (función JS pura testeable). Verificación por contrato (test Rust) + test del calculador mediante `node --test` (si disponible) o revisión manual.
- [x] **C3 (GREEN)** `blocks()`/`assets()` del plugin añaden `crontab-helper`.
- [x] **C4 (GREEN)** Implementación SSR (si aplica) + `view.js`.
- [x] **C5 (GREEN)** Test de ruta estática (MIME) reutilizando el harness existente.
- [ ] **C6** Verificación final + review + docs + PR.
 
## 6. Verificación
 
- `cargo test --workspace --all-features`
- `clippy -D warnings`
- `fmt --check`
 
## 7. Entrega
 
- Documentación: Crear `docs/crontab-helper-block.md` (propuesta de fichero propio).
- Marcar T3.8–T3.10 en `openspec/changes/atareao-migration/tasks.md`.
- PR a `development` ref #19.
 
[LEGACY - INSPECT] Plan creado. Awaiting user approval for D1-D3.