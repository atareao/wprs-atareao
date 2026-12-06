# atareao/timestamp-helper Block

## 📝 Qué es

El bloque `atareao/timestamp-helper` convierte un timestamp Unix en cuatro representaciones —Unix, ISO 8601, RFC 2822 y relativo humano— respetando una zona horaria IANA. El SSR en Rust pinta las cuatro filas para SEO y para navegadores sin JS; `view.js` recalcula solo el texto relativo con el reloj del cliente. Cierra T3.11–T3.13 de la Fase 3 de la migración.

## 📂 Ficheros implicados

- **SSR (Rust):** `wp-content/plugins/atareao-functionality/src/timestamp_helper.rs`
- **Plugin core:** `src/lib.rs` (`BlockDef`, `asset_defs()`, `register_timestamp_render_callback` en `load()`)
- **Manifiesto:** `blocks/timestamp-helper/block.json`
- **JS/Frontend:** `blocks/timestamp-helper/{index.js,view.js,timestamp.js,editor.css,style.css}`
- **Tests:** `src/timestamp_helper.rs` (`#[cfg(test)]`, 17+), `tests/timestamp_assets.rs` (contrato), `blocks/timestamp-helper/timestamp.test.cjs` (`node --test`)
- **Deps nuevas:** `chrono` (`default-features = false`, `std`) y `chrono-tz 0.10`, ya presentes en el workspace.

## ⚙️ Cómo funciona

1. **SSR:** Rust parsea los atributos, satura el timestamp a `MIN_TIMESTAMP..=MAX_TIMESTAMP` y, antes de convertir a la zona, lo recorta a una ventana segura de ±2 días (`ZONE_MARGIN`) para que `with_timezone` no pueda salirse de `NaiveDateTime`. Emite `<div class="atareao-timestamp-helper" data-timestamp data-format data-timezone>` con un `<dl>` de cuatro `<div data-format>` (`<dt>`/`<dd>`/`<time datetime="<ISO>">`). La fila del atributo `format` lleva `data-primary="true"`.
2. **Editor:** `index.js` registra el bloque (`apiVersion: 3`, `supports.html: false`, `save: () => null`) con inspector (`timestamp` numérico, `format` en `SelectControl`, `timezone` en `TextControl`) y preview que reutiliza `timestamp.js`, con el mismo markup que el SSR.
3. **Frontend:** `view.js` recorre `.atareao-timestamp-helper` y reescribe únicamente el `<time>` de la fila `[data-format="human"]` (texto y `datetime` ISO) con el reloj del navegador; un bloque roto no interrumpe el resto.
4. **Assets:** cinco handles en `asset_defs()`, todos con `for_block`: `atareao-timestamp-timestamp` (Both), `atareao-timestamp-editor-script` (Editor), `atareao-timestamp-editor-style` (Editor), `atareao-timestamp-style` (Both), `atareao-timestamp-view-script` (Front). Ningún script declara `deps`: el printer de tema clásico rechaza dependencias (`ThemeError::Unsupported` → 501) y el orden del vector expresa la dependencia (`timestamp.js` va primero).

## 📐 Decisiones Clave

- **D1 — `chrono` + `chrono-tz`:** ya en el workspace; evita reimplementar calendario y offsets, y cubre DST.
- **D2 — Reparto SSR/cliente:** los formatos absolutos solo se calculan en Rust (deterministas); el relativo se calcula en servidor y se refresca en cliente para no congelar «hace 2 años» con la fecha del post.
- **D3 — Semántica de `format`:** se emiten siempre las cuatro filas; `format` solo marca la principal (`data-primary`). El contrato original era ambiguo (enum de formato vs. Scenario 5 mostrando los cuatro).
- **D4 — Humano determinista:** `humanize(now, ts)` pura, con `now` inyectado, escalera excluyente: `<45 s` ahora mismo · `<60 s` segundos · `<1 h` minutos · `<1 d` horas · `<30 d` días · `<365 d` meses (`Δ/2 592 000`) · años (`Δ/31 536 000`); futuro `dentro de N …`. Rust y JS comparten los mismos vectores de test.
- **D5 — Sin vendor JS:** la lógica de formato/offset es propia (`Intl.DateTimeFormat` con `timeZoneName: "longOffset"` y fallback por delta).
- **D6 — Parseo total:** basura → defaults, fraccionarios truncados, pre-1970 válido, `timezone` validado por `chrono_tz::Tz::from_str` y `data-timezone` con el nombre canónico (nunca el atributo crudo), `format` fuera del enum → `human`.

## 🛠️ Configuración y Atributos

| Atributo | Tipo | Default | Notas |
|---|---|---|---|
| `timestamp` | number | `0` | Unix en segundos; se trunca y se satura a `MIN/MAX_TIMESTAMP` |
| `format` | string (`iso`/`rfc2822`/`unix`/`human`) | `human` | Marca la fila principal |
| `timezone` | string (IANA) | `UTC` | Valor inválido → `UTC` |

## 🚀 Habilitación y Despliegue

Se habilita registrando el bloque y sus assets en `src/lib.rs` (ya hecho) y aparece en el insertador bajo la categoría *tools*. No requiere configuración de servidor ni variables de entorno; no hay red en juego.

## ⚠️ Limitaciones

- **RFC 2822 no usa `to_rfc2822()`**: chrono 0.4.45 emite el día sin relleno (`Mon, 1 Jan`), así que se usa `format("%a, %d %b %Y %H:%M:%S %z")`, que además no panica con años fuera de 0..=9999. Bajo saturación extrema el año puede renderizarse con signo (`+262142`), fuera de RFC 2822.
- **Relativo no localizado**: los textos del SSR están en español fijo; `wp-i18n` solo cubre los textos del inspector.
- **Sin MutationObserver** en `view.js`: contenido inyectado tras la carga (AJAX/infinite scroll) conserva el relativo del SSR hasta una recarga.
- **`icon: calendar-alt`** es un Dashicon heredado del contrato de migración; se sustituirá si el proyecto migra a iconos de bloque.
- **`for_block`** solo se aplica tras el bloque principal: el editor puede cargar `timestamp.js` en cualquier pantalla con el planner actual.

## 🔗 Related

[[docs/crontab-helper-block.md]]
[[docs/opengist-block.md]]
[[docs/blocks-extension-registry.md]]
