# atareao/crontab-helper Block

## 📝 Qué es
El bloque `atareao/crontab-helper` proporciona funcionalidad de ayuda de crontab dentro de Gutenberg, permitiendo definir expresiones cron y visualizar las próximas ejecuciones tanto en el editor como en el frontend.

## 📂 Ficheros implicados
- **SSR (Rust):** `wp-content/plugins/atareao-functionality/src/crontab_helper.rs`
- **Plugin Core:** `src/lib.rs` (registro de bloques y assets)
- **Tests:** `tests/crontab_assets.rs` (6 tests)
- **JS/Frontend:** `wp-content/plugins/atareao-functionality/blocks/crontab-helper/{block.json,index.js,cron.js,view.js,style.css,editor.css,cron.test.cjs,vendor/cronstrue-i18n.min.js}`

## ⚙️ Cómo funciona
1. **SSR:** El código Rust pinta la expresión cron (`<div class="atareao-crontab-helper" data-expression ...>`) para SEO y visualización inicial.
2. **Editor:** `view.js` rellena la descripción y el preview de próximas N ejecuciones, utilizando el calculador propio en `cron.js` (API `globalThis.atareaoCron`). La validación ocurre en tiempo real.
3. **Frontend:** `view.js` calcula y muestra las próximas N ejecuciones basándose en la Zona Horaria (TZ) del navegador.
4. **Registro:** El registro de assets se realiza en `src/lib.rs` mediante `Plugin::assets()`, encolando los 6 handles definidos.

## 📐 Decisiones Clave
- **D4 (Handles de Assets):** El contrato de assets se amplió de 4 a 6 handles (`cronstrue` + `cron.js` compartidos entre editor y front), necesario para la librería compartida.

## 🛠️ Configuración y Atributos
El bloque se configura vía `block.json` con los siguientes atributos:
- `expression`: Expresión cron (default: `* * * * *`).
- `timezone`: Zona horaria para el cálculo (default: `UTC`).
- `showNextRuns`: Número de próximas ejecuciones a mostrar (default: `5`).
- `locale`: Idioma de la descripción (default: `es`).

## 🚀 Habilitación y Despliegue
El bloque se habilita mediante el registro en `src/lib.rs` y su uso en el editor de Gutenberg. El vendorizado de `cronstrue@2.59.0` asegura la disponibilidad de la librería de i18n.

## ⚠️ Limitaciones
- **TZ:** El cálculo de próximas ejecuciones depende de la TZ del navegador, no del atributo `timezone` si este no es respetado por el cliente.
- **Cálculo:** El calculador propio tiene un límite de 366 días.
- **Encolado:** Los temas de bloque aún no encolan assets de plugin automáticamente.
- **Flujo:** La función `for_block` solo se ejecuta después del bloque principal.
- **i18n:** Los textos UI (Expand/Collapse) dependen del i18n de `cronstrue`.

## 🔗 Related
[[docs/opengist-block.md]]
[[docs/blocks-extension-registry.md]]