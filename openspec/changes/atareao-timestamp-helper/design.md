# Design

## Context

Se reutiliza la infraestructura de bloques introducida con `atareao/opengist` y consolidada en `atareao/crontab-helper`: `BlockDef` + `Asset` declarativos en `lib.rs`, `block.json` como contrato, `render_block_<name>` como callback SSR y assets por handle con `for_block`. El contrato del bloque viene fijado por `openspec/changes/atareao-migration/specs/plugin-blocks/spec.md` (Block 4 y Scenario 5).

## Goals / Non-Goals

**Goals**
- Un timestamp → cuatro representaciones exactas (unix, ISO 8601, RFC 2822, humano relativo).
- Respetar `timezone` (IANA) con `UTC` por defecto y degradación segura ante valores inválidos.
- SSR autoritativo (SEO y sin JS) + refresco client-side del relativo.
- Salida HTML escapada, sin dependencias de red.

**Non-Goals**
- Localización del relativo a más idiomas que español (i18n del texto queda para `wp-i18n` del editor, no del SSR).
- Edición inline en el canvas sin inspector (el bloque es `supports.html: false`).
- Calendario/selector visual de fecha.

## Decisions

**D1 — Librería de fechas en Rust: `chrono` + `chrono-tz`.** Ya están en el workspace (`wprs-model`, `wprs-formatting`) y en `Cargo.lock`, con `default-features = false, features = ["std"]`. Evita reimplementar días-desde-civil y el calendario de zonas IANA. Alternativa descartada: `time` (no aporta TZ IANA sin `time-tz`) y conversión manual (riesgo alto en bisiestos y TZ).

**D2 — Reparto SSR/cliente.** Formatos absolutos (unix, ISO, RFC 2822) se calculan **solo** en Rust: son deterministas y no dependen del reloj del navegador. El humano relativo se calcula en Rust con el reloj del servidor y `view.js` lo **recalcula** con el reloj del cliente al cargar, para que "hace 2 años" no quede congelado en la fecha de publicación del post. `timestamp.js` (lógica pura, sin DOM) es compartido por `index.js` y `view.js` y se prueba con `node --test`; su implementación replica exactamente la de Rust (mismos umbrales y textos).

**D3 — Semántica de `format`.** El bloque siempre muestra las cuatro representaciones en una lista de definición; el atributo `format` marca la **principal**, que se marca con `data-primary="true"` y clase `atareao-timestamp-helper-primary`. Esto concilia el contrato (`format` como enum) con Scenario 5 (mostrar las cuatro). Sin `format`, `human` es la principal.

**D4 — Humano relativo: función pura con `now` inyectado.** `humanize(now_unix, ts_unix) -> String`: `ahora mismo` (< 45 s), `hace N segundo(s)/minuto(s)/hora(s)/día(s)/mes(es)/año(s)` con división entera por unidad superior (mes = 30 días, año = 365 días), y `dentro de N …` si `ts > now`. Inyectar `now` permite tests deterministas y evita depender del reloj en los tests.

**D5 — Assets: 4 handles, sin `deps`.** `atareao-timestamp-editor-script` (Editor), `atareao-timestamp-timestamp` (Both, lógica pura, insertado antes), `atareao-timestamp-view-script` (Front), `atareao-timestamp-style` (Both). Como en crontab-helper, el printer de tema clásico rechaza scripts con `deps` (`ThemeError::Unsupported` → 501), así que el orden de inserción expresa la dependencia. No hay vendor JS: la lógica es propia.

**D6 — Tolerancia de atributos.** `timestamp` no numérico o ausente → `0`; fraccionario → truncado; negativo válido (pre-1970); fuera de rango de `chrono` → saturación documentada; `timezone` inválido o ausente → `UTC`; `format` fuera del enum → `human`. Ningún atributo puede inyectar HTML: `timezone` se valida contra `chrono_tz::Tz::from_str` y el `data-timezone` emitido es el nombre canónico del `Tz`, no la entrada cruda.

## Risks / Trade-offs

- **Divergencia Rust/JS del relativo.** Mitigación: tabla de casos compartida en la spec y en ambos tests (`timestamp.test.cjs` con los mismos vectores que los unitarios Rust).
- **Tamaño del bundle del editor** (3,5 KB aprox. de `timestamp.js`): aceptable, sin vendor.
- **`format` ambiguo en el contrato original**: resuelto con D3 y documentado en `docs/timestamp-helper-block.md`.
- **Reloj del servidor en cachés**: el HTML cacheado puede llevar un relativo viejo; `view.js` lo corrige en cliente.

## Migration Plan

1. RED: tests de contrato (`tests/timestamp_assets.rs`) + unitarios de `timestamp_helper` + `node --test` de `timestamp.test.cjs`.
2. GREEN: `timestamp.js`, `src/timestamp_helper.rs`, `block.json`, registro en `lib.rs`, CSS.
3. Refactor + Clippy/fmt + verificación E2E (T3.14–T3.15 se validan al cerrar el cuarto bloque).
4. Docs `docs/timestamp-helper-block.md`, marcar T3.11–T3.13 y archivar el change.
