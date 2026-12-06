# Spec: atareao-functionality Gutenberg Blocks (Reescritura)

## Module
`wp-content/plugins/atareao-functionality/src/blocks/` — 4 bloques reescritos en JS moderno + block.json

## Contracts

### Block 1: atareao/podcast-player
```json
// block.json
{
  "name": "atareao/podcast-player",
  "title": "Podcast Player",
  "category": "media",
  "icon": "mic",
  "apiVersion": 3,
  "attributes": {
    "postId": { "type": "number", "default": 0 },
    "episodeId": { "type": "number", "default": 0 },
    "autoPlay": { "type": "boolean", "default": false },
    "showDownload": { "type": "boolean", "default": true },
    "theme": { "type": "string", "enum": ["light", "dark", "auto"], "default": "auto" }
  },
  "supports": {
    "html": false,
    "align": ["wide", "full"],
    "blockBindings": {
      "attributes": {
        "episodeId": { "type": "number", "sources": ["atareao/podcast"] }
      }
    }
  },
  "editorScript": "file:./index.js",
  "editorStyle": "file:./editor.css",
  "style": "file:./style.css",
  "render": "file:./render.php"
}
```

**Editor (index.js)**: `useBlockProps`, `useSelect`, `useEntityProp`, `InspectorControls`, `PanelBody`, `SelectControl`, `ToggleControl`, `PostTypePicker` para elegir episodio.

**Frontend (render.php / server-side render via REST)**: 
```php
// render_callback en PHP no existe en wprs → server-side render via REST en block registration
// wprs usa render_callback Rust o client-side render
```

**Client-side render (save.js)**: Retorna `null` (server-side render), o componente React que usa `wp.apiFetch` para obtener `podcast_meta` y renderiza `<audio controls>`.

### Block 2: atareao/opengist
```json
{
  "name": "atareao/opengist",
  "title": "OpenGist",
  "category": "widgets",
  "icon": "code",
  "apiVersion": 3,
  "attributes": {
    "gistId": { "type": "string", "default": "" },
    "filename": { "type": "string", "default": "" },
    "height": { "type": "number", "default": 400 },
    "theme": { "type": "string", "enum": ["light", "dark"], "default": "light" }
  },
  "supports": { "html": false, "align": ["wide"] },
  "editorScript": "file:./index.js",
  "style": "file:./style.css"
}
```
**Frontend**: `<script src="https://gist.example.com/embed.js">` o fetch directo a Gist API + highlight.js

### Block 3: atareao/crontab-helper
```json
{
  "name": "atareao/crontab-helper",
  "title": "Crontab Helper",
  "category": "tools",
  "icon": "clock",
  "apiVersion": 3,
  "attributes": {
    "expression": { "type": "string", "default": "* * * * *" },
    "timezone": { "type": "string", "default": "UTC" },
    "showNextRuns": { "type": "number", "default": 5 },
    "locale": { "type": "string", "default": "es" }
  },
  "supports": { "html": false },
  "editorScript": "file:./index.js",
  "editorStyle": "file:./editor.css",
  "style": "file:./style.css"
}
```
**Editor**: Input cron expression + validación visual (cronstrue) + next runs preview
**Frontend**: Render estático con explicación + próximos 5 ejecuciones (JS cliente calcula)

### Block 4: atareao/timestamp-helper
```json
{
  "name": "atareao/timestamp-helper",
  "title": "Timestamp Helper",
  "category": "tools",
  "icon": "calendar-alt",
  "apiVersion": 3,
  "attributes": {
    "timestamp": { "type": "number", "default": 0 },
    "format": { "type": "string", "enum": ["iso", "rfc2822", "unix", "human"], "default": "human" },
    "timezone": { "type": "string", "default": "UTC" }
  },
  "supports": { "html": false },
  "editorScript": "file:./index.js",
  "style": "file:./style.css"
}
```
**Editor**: Input timestamp + selector formato + preview conversión
**Frontend**: Display conversión múltiples formatos

## Scenarios (BDD)

### Scenario 1: Podcast Player en editor
**Given** editor de bloques, post tipo podcast
**When** usuario añade bloque "Podcast Player"
**Then** Inspector muestra: selector episodio (PostTypePicker podcast), checkbox autoPlay, toggle download, selector tema
**When** usuario selecciona episodio existente
**Then** `episodeId` attribute actualizado
**When** usuario guarda post
**Then** bloque renderiza en frontend con player `<audio>` funcional

### Scenario 2: Podcast Player Block Bindings
**Given** bloque "Podcast Player" en plantilla single-podcast
**When** usuario vincula `episodeId` a binding `atareao/podcast` → `id`
**Then** bloque usa ID del post actual automáticamente
**When** usuario cambia de episodio en editor
**Then** player actualiza sin tocar bloque

### Scenario 3: OpenGist renderiza gist
**Given** bloque OpenGist con `gistId="abc123"`, `filename="script.sh"`
**When** render frontend
**Then** HTML incluye `<script src="https://gist.github.com/abc123.js?file=script.sh">`
**And** fallback `<nosense>` con link directo si JS deshabilitado

### Scenario 4: Crontab Helper valida expresión
**Given** editor, bloque Crontab Helper
**When** usuario escribe `0 2 * * MON-FRI`
**Then** preview muestra "Próximas ejecuciones: Lun 2:00, Mar 2:00, Mié 2:00, Jue 2:00, Vie 2:00"
**When** usuario escribe expresión inválida `invalid cron`
**Then** error visual inline, no guarda

### Scenario 5: Timestamp Helper conversión
**Given** bloque Timestamp Helper con `timestamp=1704067200` (2024-01-01 00:00:00 UTC)
**When** render frontend
**Then** muestra: Unix: 1704067200, ISO: 2024-01-01T00:00:00Z, RFC2822: Mon, 01 Jan 2024 00:00:00 +0000, Human: "hace 2 años"

## Technical Notes

### Server-Side Render en wprs
wprs no tiene PHP `render_callback`. Opciones:
1. **Client-side render (React)**: `save()` retorna componente que fetch REST en mount
2. **Rust render_callback**: Registrar `render_block` filter en plugin Rust que genera HTML
3. **Dynamic block**: `serverSideRender` component en editor, `render_callback` en Rust

**Decisión**: Opción 3 — `serverSideRender` en editor + `render_block` filter Rust para frontend. Consistente con wprs-core.

### Assets
Cada bloque en `blocks/{nombre}/`:
- `block.json` (manifiesto)
- `index.js` (editor script)
- `editor.css` (estilos editor)
- `style.css` (estilos frontend)
- `render.rs` (Rust render callback, opcional)

### Build
`wp-scripts` no necesario — wprs sirve `assets/` estáticos directo. JS moderno (ES modules) + CSS custom properties.

## Non-Goals
- No bloques legacy (clase `WP_Block` PHP)
- No `wp-scripts` / webpack / babel
- No React en editor (wprs usa Preact + `@wordpress/element` compat)
