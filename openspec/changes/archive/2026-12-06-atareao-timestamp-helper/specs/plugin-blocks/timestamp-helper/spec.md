# plugin-blocks/timestamp-helper Specification

## ADDED Requirements

> Capability nueva: bloque Gutenberg `atareao/timestamp-helper`, que convierte un timestamp Unix en cuatro representaciones (unix, ISO 8601, RFC 2822, humano relativo) respetando una zona horaria IANA, con SSR en Rust y refresco del relativo en cliente.

### Requirement: Registro del bloque atareao/timestamp-helper

El plugin `atareao-functionality` DEBE declarar el bloque `atareao/timestamp-helper` como dinámico y servir su manifiesto desde `blocks/timestamp-helper/block.json`.

El manifiesto DEBE cumplir:

| Campo | Valor |
|---|---|
| `name` | `atareao/timestamp-helper` |
| `title` | `Timestamp Helper` |
| `category` | `tools` |
| `icon` | `calendar-alt` |
| `apiVersion` | `3` |
| `attributes.timestamp` | `{ "type": "number", "default": 0 }` |
| `attributes.format` | `{ "type": "string", "enum": ["iso","rfc2822","unix","human"], "default": "human" }` |
| `attributes.timezone` | `{ "type": "string", "default": "UTC" }` |
| `supports.html` | `false` |
| `editorScript` | `file:./index.js` |
| `editorStyle` | `file:./editor.css` |
| `style` | `file:./style.css` |

#### Scenario: Bloque registrado correctamente
- **Given** el plugin `atareao-functionality` cargado
- **When** se enumeran sus bloques
- **Then** existe un `BlockDef` con `name == "atareao/timestamp-helper"`, `dir == "blocks/timestamp-helper"` y `dynamic == true`
- **And** su `json` parsea y satisface la tabla anterior
- **And** `editorScript`/`style` apuntan a ficheros existentes en `blocks/timestamp-helper/`

### Requirement: Conversión de formatos en SSR

El callback `render_block_atareao/timestamp-helper` DEBE emitir las cuatro representaciones como lista de definición, calculadas con `timezone` (IANA, defecto `UTC`).

Contrato de salida:

```html
<div class="atareao-timestamp-helper" data-timestamp="1704067200" data-format="human" data-timezone="UTC">
  <dl class="atareao-timestamp-helper-formats">
    <div data-format="unix"><dt>Unix</dt><dd><time datetime="2024-01-01T00:00:00Z">1704067200</time></dd></div>
    <div data-format="iso"><dt>ISO 8601</dt><dd><time datetime="2024-01-01T00:00:00Z">2024-01-01T00:00:00Z</time></dd></div>
    <div data-format="rfc2822"><dt>RFC 2822</dt><dd><time datetime="2024-01-01T00:00:00Z">Mon, 01 Jan 2024 00:00:00 +0000</time></dd></div>
    <div data-format="human" data-primary="true"><dt>Relativo</dt><dd><time datetime="2024-01-01T00:00:00Z">hace 2 años</time></dd></div>
  </dl>
</div>
```

El atributo `format` DEBE limitarse a marcar la fila principal (`data-primary="true"`); las cuatro filas se emiten siempre. Cada fila DEBE ser un `<div>` envoltorio con sus `<dt>`/`<dd>` (un `<li>` hijo directo de `<dl>` es HTML inválido) y el `datetime` de todo `<time>` DEBE ser ISO 8601, nunca el entero unix.

#### Scenario: Timestamp fijo en UTC (Scenario 5 del change de migración)
- **Given** el bloque con `timestamp=1704067200`, `format=human`, `timezone=UTC`
- **When** se renderiza en frontend
- **Then** la fila `unix` muestra `1704067200`
- **And** la fila `iso` muestra `2024-01-01T00:00:00Z`
- **And** la fila `rfc2822` muestra `Mon, 01 Jan 2024 00:00:00 +0000`
- **And** la fila `human` muestra `hace 2 años` (reloj de referencia 2026-12-06T00:00:00Z)

#### Scenario: Zona horaria distinta de UTC
- **Given** `timestamp=1704067200` y `timezone=Europe/Madrid`
- **When** se renderiza
- **Then** la fila `iso` muestra `2024-01-01T01:00:00+01:00`
- **And** la fila `rfc2822` muestra `Mon, 01 Jan 2024 01:00:00 +0100`
- **And** la fila `unix` sigue siendo `1704067200`

#### Scenario: Marca de formato principal
- **Given** `timestamp=1704067200` y `format=iso`
- **When** se renderiza
- **Then** la fila `iso` lleva `data-primary="true"` y la clase `atareao-timestamp-helper-primary`
- **And** ninguna otra fila lleva `data-primary`

#### Scenario: Relativo en futuro
- **Given** `timestamp` mayor que el reloj de referencia en 90 000 s y `format=human`
- **When** se renderiza
- **Then** la fila `human` muestra `dentro de 1 día`

### Requirement: Tolerancia y seguridad de atributos

El parseo de atributos DEBE ser total: nunca entra en pánico y nunca permite inyección de HTML.

- `timestamp` ausente, `null`, booleano, cadena no numérica u objeto → `0` (1970-01-01T00:00:00Z en UTC).
- `timestamp` fraccionario → truncado hacia cero; negativo → válido (fechas pre-1970).
- `timestamp` fuera del rango representable → saturación a `MIN_TIMESTAMP`/`MAX_TIMESTAMP`.
- `timezone` ausente, cadena vacía o no IANA → `UTC`; el `data-timezone` emitido es el nombre canónico.
- La saturación DEBE aplicarse **antes** de convertir a la zona: ninguna combinación de timestamp saturado (`MIN/MAX_TIMESTAMP`) con una TZ IANA válida puede entrar en pánico; si el desplazamiento local se sale del rango representable, la fecha se recorta a una ventana segura y se emite la representación del borde.
- `format` fuera del enum o de tipo incorrecto → `human`.

#### Scenario: Atributos basura
- **Given** atributos `{ "timestamp": "no-es-numero", "format": 42, "timezone": "<script>alert(1)</script>" }`
- **When** se renderiza
- **Then** no entra en pánico y el HTML contiene `data-timestamp="0"`, `data-format="human"` y `data-timezone="UTC"`
- **And** el HTML no contiene el texto `<script>`

#### Scenario: Timestamp pre-1970 y fraccionario
- **Given** `timestamp=-86400.9`
- **When** se renderiza con `timezone=UTC`
- **Then** la fila `unix` muestra `-86400`
- **And** la fila `iso` muestra `1969-12-31T00:00:00Z`

### Requirement: Humano relativo determinista

El texto relativo DEBE calcularse con una función pura `humanize(now_unix, ts_unix) -> String` con estas reglas, en español:

| Δ = |now − ts| (segundos) | Texto |
|---|---|
| < 45 | `ahora mismo` |
| < 60 | `hace N segundo(s)` — N = Δ (45…59) |
| < 3 600 | `hace N minuto(s)` — N = Δ / 60 |
| < 86 400 | `hace N hora(s)` — N = Δ / 3 600 |
| < 2 592 000 (30 d) | `hace N día(s)` — N = Δ / 86 400 |
| < 31 536 000 (365 d) | `hace N mes(es)` — N = Δ / 2 592 000 |
| resto | `hace N año(s)` — N = Δ / 31 536 000 |

Los umbrales son **excluyentes y monótonos**: cada fila se evalúa solo si no se cumplió la anterior, y la división es entera por truncamiento (así Δ = 90 000 s → `hace 1 día` y Δ = 2 592 000 s → `hace 1 mes`).

Si `ts > now`, el texto es `dentro de N <unidad>` con las mismas unidades. Singular con N = 1, plural en otro caso; `mes` → `meses`.

La implementación JS (`blocks/timestamp-helper/timestamp.js`) DEBE producir exactamente los mismos textos para los mismos vectores que la implementación Rust.

#### Scenario: Vectores compartidos Rust/JS
- **Given** `now = 1800000000` (2027-01-15T08:00:00Z)
- **When** se evalúa `humanize` con Δ de 0 s, 1 s, 10 s, 44 s, 45 s, 59 s, 60 s, 3599 s, 3600 s, 86399 s, 86400 s, 2592000 s, 31536000 s, 63072000 s
- **Then** Rust y JS devuelven `ahora mismo`, `ahora mismo`, `ahora mismo`, `ahora mismo`, `hace 45 segundos`, `hace 59 segundos`, `hace 1 minuto`, `hace 59 minutos`, `hace 1 hora`, `hace 23 horas`, `hace 1 día`, `hace 1 mes`, `hace 1 año`, `hace 2 años`
- **And** la banda `< 45 s` no admite excepciones: `Δ = 1 s` es `ahora mismo` en ambas implementaciones

### Requirement: Contrato de Assets

El plugin DEBE declarar exactamente estos cinco handles, todos con `for_block = Some("atareao/timestamp-helper")`:

| handle | tipo | src | scope |
|---|---|---|---|
| `atareao-timestamp-timestamp` | Script | `blocks/timestamp-helper/timestamp.js` | `Both` |
| `atareao-timestamp-editor-script` | Script | `blocks/timestamp-helper/index.js` | `Editor` |
| `atareao-timestamp-editor-style` | Style | `blocks/timestamp-helper/editor.css` | `Editor` |
| `atareao-timestamp-view-script` | Script | `blocks/timestamp-helper/view.js` | `Front` |
| `atareao-timestamp-style` | Style | `blocks/timestamp-helper/style.css` | `Both` |

Todos los scripts y estilos DEBEN declarar `deps: &[]` (el printer de tema clásico rechaza dependencias) y `in_footer: true`; `timestamp.js` DEBE aparecer antes que `editor-script`, `editor-style` y `view-script` en el vector de assets.

#### Scenario: Assets definidos con scopes correctos
- **Given** el plugin `atareao-functionality`
- **When** se enumeran sus assets
- **Then** los cinco handles de la tabla existen una sola vez, con su `src`, `scope` y `for_block`
- **And** el índice de `atareao-timestamp-timestamp` es menor que el de `atareao-timestamp-editor-script` y el de `atareao-timestamp-view-script`
- **And** cada `src` existe en disco y no está vacío, y `block.json` parsea como JSON (el MIME lo garantiza el runtime por extensión, `crates/wprs-runtime/src/server/assets.rs`)

### Requirement: Editor y refresco en cliente

`index.js` DEBE registrar el bloque con inspector (control numérico para `timestamp`, `SelectControl` para `format`, `TextControl` para `timezone`) y una vista previa que reutilice `timestamp.js`. `view.js` DEBE recalcular solo las filas con `data-format="human"` a partir de `data-timestamp`, `data-timezone` y el reloj del cliente, sin tocar las filas absolutas.

#### Scenario: Editor con valores por defecto
- **Given** el bloque recién insertado
- **When** se abre el inspector
- **Then** `timestamp` vale `0`, `format` vale `human` y `timezone` vale `UTC`
- **And** la vista previa muestra las cuatro filas sin errores de consola

#### Scenario: Refresco del relativo en cliente
- **Given** HTML SSR con `data-timestamp="1704067200"` y `data-format="human"`
- **When** `view.js` se ejecuta con un reloj de referencia de 2026-12-06T00:00:00Z
- **Then** la fila `human` pasa a mostrar el texto de `humanize(now, 1704067200)`
- **And** las filas `unix`, `iso` y `rfc2822` no cambian
- **And** con `prefers-reduced-motion` o sin `<time>`, `view.js` no lanza excepciones
