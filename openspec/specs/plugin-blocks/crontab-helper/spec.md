# plugin-blocks/crontab-helper Specification

## Purpose
Este bloque proporciona funcionalidad de ayuda de crontab para Gutenberg, permitiendo a los usuarios definir expresiones cron y visualizar las próximas ejecuciones en el editor y en el frontend.

## Requirements

### Requirement: Registro del bloque atareao/crontab-helper
El sistema SHALL registrar el bloque `atareao/crontab-helper` en `block.json` con `apiVersion: 3` y atributos `expression`, `timezone`, `showNextRuns` y `locale`.

#### Scenario: Bloque registrado correctamente
- **WHEN** el plugin se carga
- **THEN** el bloque `atareao/crontab-helper` está disponible en el registro de Gutenberg

### Requirement: Validación de expresión en el Editor
El editor SHALL validar la expresión cron en tiempo real; una expresión válida muestra la descripción (cronstrue) y el preview de próximas N; una expresión inválida muestra un error inline visible y no permite guardar/actualizar el estado de error.

#### Scenario: Expresión válida
- **WHEN** el usuario ingresa una expresión válida (ej: `0 2 * * MON-FRI`)
- **THEN** el editor muestra la descripción y el preview de próximas N ejecuciones

#### Scenario: Expresión inválida
- **WHEN** el usuario ingresa una expresión inválida (ej: `99 99 * * *`)
- **THEN** el editor muestra un error inline visible y no permite guardar

### Requirement: Cálculo de próximas ejecuciones en Frontend
El frontend SHALL pintar la expresión (SSR) y calcular/pintar las próximas N ejecuciones en cliente usando la TZ del navegador.

#### Scenario: Cálculo en cliente con TZ del navegador
- **WHEN** la página se carga en un navegador con TZ específica
- **THEN** el `view.js` calcula y muestra las próximas N ejecuciones basadas en esa TZ

### Requirement: Contrato de Assets
El bloque SHALL definir 6 handles de assets con scopes correctos: `atareao-crontab-helper-editor-script` (Editor), `atareao-crontab-helper-editor-style` (Editor), `atareao-crontab-helper-style` (Both), `atareao-crontab-helper-view-script` (Front), `atareao-crontab-helper-cronstrue` (Both), y `atareao-crontab-helper-cron` (Both). El `view-script` depende de `cronstrue` + calculador por orden de inserción, y no debe usar `onclick` inline.

#### Scenario: Assets definidos con scopes correctos
- **WHEN** se revisa el registro de assets del bloque
- **THEN** los 4 handles están definidos con sus scopes correctos y el `view-script` no usa `onclick` inline
