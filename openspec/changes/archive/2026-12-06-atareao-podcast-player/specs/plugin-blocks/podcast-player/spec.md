# plugin-blocks/podcast-player Specification

## ADDED Requirements

> Capability nueva: bloque `atareao/podcast-player`, que reproduce el audio de un episodio del CPT `atareao/podcast` con SSR en Rust y permite vincular el episodio al post actual mediante Block Bindings.

### Requirement: Registro del bloque atareao/podcast-player

El plugin SHALL declarar `atareao/podcast-player` como bloque dinámico con el manifiesto de `blocks/podcast-player/block.json`:

| Campo | Valor |
|---|---|
| `name` | `atareao/podcast-player` |
| `title` | `Podcast Player` |
| `category` | `media` |
| `icon` | `mic` |
| `apiVersion` | `3` |
| `attributes.postId` | `{ "type": "number", "default": 0 }` |
| `attributes.episodeId` | `{ "type": "number", "default": 0 }` |
| `attributes.autoPlay` | `{ "type": "boolean", "default": false }` |
| `attributes.showDownload` | `{ "type": "boolean", "default": true }` |
| `attributes.theme` | `{ "type": "string", "enum": ["light","dark","auto"], "default": "auto" }` |
| `supports.html` | `false` |
| `supports.align` | `["wide","full"]` |
| `supports.blockBindings.attributes.episodeId` | `{ "type": "number", "sources": ["atareao/podcast"] }` |
| `editorScript` | `file:./index.js` |
| `editorStyle` | `file:./editor.css` |
| `style` | `file:./style.css` |

#### Scenario: Bloque registrado correctamente
- **Given** el plugin cargado
- **When** se enumeran sus bloques
- **Then** existe un `BlockDef` `atareao/podcast-player` con `dir == "blocks/podcast-player"` y `dynamic == true`
- **And** su `json` satisface la tabla anterior y los cuatro ficheros referenciados existen

### Requirement: SSR del reproductor

El callback `render_block_atareao/podcast-player` SHALL resolver el episodio y emitir HTML sin JavaScript.

Resolución del episodio, en orden: `episodeId` (soportando binding) → `postId` → ninguno (fallback). El episodio se construye desde los metas `mp3-url` (enclosure), `duration` (segundos) y `_download_url`.

- Con URL válida (`http`/`https`): `<div class="wp-block-atareao-podcast-player" data-theme="{theme}">` con `<audio controls preload="metadata" src="{src}">` (más `autoplay` si `autoPlay`), `<div class="duration">{m:ss}</div>` y, si `showDownload` y existe `_download_url`, `<a class="download" href="{url}" download>Descargar</a>`.
- El enlace de descarga SHALL emitirse solo con una `_download_url` `http`/`https`: una URL de otro esquema (`javascript:`, `data:`) omite el enlace y no degrada el reproductor.
- Sin URL válida: `<div class="wp-block-atareao-podcast-player" data-theme="{theme}"><div class="fallback">No audio available</div></div>`.
- `theme` fuera del enum o de tipo incorrecto → `auto`; `duration` inválida → `0:00`.

#### Scenario: Episodio con enclosure y descarga
- **Given** un episodio con `mp3-url = https://cdn.example/ep1.mp3`, `duration = 225`, `_download_url = https://cdn.example/ep1.mp3?dl=1`
- **When** se renderiza con `showDownload=true`, `autoPlay=false`, `theme="dark"`
- **Then** el HTML contiene `data-theme="dark"`, `<audio controls preload="metadata" src="https://cdn.example/ep1.mp3">`, `3:45` y un enlace de descarga con la URL escapada
- **And** no contiene `autoplay`

#### Scenario: autoPlay y tema inválido
- **Given** el mismo episodio con `autoPlay=true` y `theme="neón"`
- **When** se renderiza
- **Then** el `<audio>` lleva `autoplay` y el contenedor `data-theme="auto"`

#### Scenario: Fallback sin enclosure
- **Given** un episodio sin `mp3-url` (o con `javascript:alert(1)`)
- **When** se renderiza
- **Then** el HTML es el fallback `No audio available`
- **And** no contiene `<audio>` ni la URL original

#### Scenario: Descarga con URL no segura
- **Given** un episodio con `mp3-url` válido y `_download_url = javascript:alert(1)`
- **When** se renderiza con `showDownload=true`
- **Then** el HTML no contiene el enlace de descarga ni la URL original
- **And** el `<audio>` del episodio sigue emitiéndose (no cae al fallback)

#### Scenario: Sin episodio resoluble
- **Given** `episodeId = 0` y `postId = 0` en un contexto sin post actual
- **When** se renderiza
- **Then** el HTML es el fallback y no hay errores ni panics

### Requirement: Block Bindings atareao/podcast → id

La fuente `atareao/podcast` SHALL resolver la clave `id` devolviendo el identificador del post como número, con el mismo orden de resolución que el resto de claves (`args.post_id` → `block_context.postId` → post de la petición).

#### Scenario: episodeId vinculado en plantilla single-podcast
- **Given** una plantilla `single-podcast` con el bloque y `metadata.bindings.episodeId = { source: "atareao/podcast", args: { key: "id" } }`
- **When** se renderiza la plantilla para un episodio con audio
- **Then** el bloque emite el `<audio>` de ese episodio sin fijar `episodeId` a mano

#### Scenario: Clave desconocida
- **Given** `args.key = "no-existe"`
- **When** se resuelve el binding
- **Then** la fuente devuelve `None` y el bloque cae al fallback

#### Scenario: Cadena numérica en episodeId
- **Given** `episodeId = "42"` como cadena (camino de binding)
- **When** se parsean los atributos
- **Then** `episode_id` vale 42; valores no numéricos → 0

### Requirement: Editor con selector de episodios

`index.js` SHALL registrar el bloque con inspector: selector de episodios leído de `core` (`getEntityRecords("postType","atareao/podcast")`), `ToggleControl` para `autoPlay` y `showDownload`, y `SelectControl` para `theme`.

#### Scenario: Editor con episodios disponibles
- **Given** existen episodios publicados
- **When** se inserta el bloque y se abre el inspector
- **Then** el selector lista los episodios por título e ID y al elegir uno se actualiza `episodeId`
- **And** el lienzo muestra el título del episodio elegido o un aviso de que el reproductor se renderiza en el frontend

#### Scenario: Store no disponible
- **Given** la store `core` sin `getEntityRecords` para el CPT
- **When** se abre el inspector
- **Then** se muestra un `TextControl` numérico para `episodeId` y el editor no lanza excepciones

### Requirement: Contrato de Assets

El plugin SHALL declarar exactamente estos handles, todos con `for_block = Some("atareao/podcast-player")`, `deps: &[]` y scripts con `in_footer: true`:

| handle | tipo | src | scope |
|---|---|---|---|
| `atareao-podcast-player-editor-script` | Script | `blocks/podcast-player/index.js` | `Editor` |
| `atareao-podcast-player-editor-style` | Style | `blocks/podcast-player/editor.css` | `Editor` |
| `atareao-podcast-player-style` | Style | `blocks/podcast-player/style.css` | `Both` |

#### Scenario: Assets definidos con scopes correctos
- **Given** el plugin cargado
- **When** se enumeran sus assets
- **Then** los tres handles existen una sola vez con su `src`, `scope` y `for_block`
- **And** cada `src` existe en disco y no está vacío
