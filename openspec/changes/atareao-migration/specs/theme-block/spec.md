# Spec: atareao-theme Block Theme

## Module
`wp-content/themes/atareao-theme/` — Block Theme puro (theme.json + HTML templates/parts, **sin Rust**)

## Contracts

### theme.json (configuración completa)
```json
{
  "version": 3,
  "name": "atareao/atareao-theme",
  "title": "Atareao Theme",
  "settings": {
    "color": {
      "palette": [
        { "slug": "primary", "color": "#2271b1", "name": "Primary" },
        { "slug": "secondary", "color": "#135e96", "name": "Secondary" },
        { "slug": "background", "color": "#ffffff", "name": "Background" },
        { "slug": "text", "color": "#1d2327", "name": "Text" }
      ],
      "duotone": [],
      "gradients": []
    },
    "typography": {
      "fontFamilies": [
        { "fontFamily": "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif", "slug": "system", "name": "System Font" }
      ],
      "fontSizes": [
        { "slug": "small", "size": "0.875rem", "name": "Small" },
        { "slug": "medium", "size": "1rem", "name": "Medium" },
        { "slug": "large", "size": "1.5rem", "name": "Large" },
        { "slug": "x-large", "size": "2rem", "name": "Extra Large" }
      ]
    },
    "spacing": { "spacingScale": { "steps": 7 } },
    "layout": { "contentSize": "720px", "wideSize": "1200px" }
  },
  "styles": {
    "color": { "background": "var(--wp--preset--color--background)", "text": "var(--wp--preset--color--text)" },
    "typography": { "fontFamily": "var(--wp--preset--font-family--system)" },
    "spacing": { "padding": { "top": "0", "bottom": "0" } },
    "blocks": {
      "core/post-title": { "typography": { "fontSize": "var(--wp--preset--font-size--x-large)" } },
      "core/post-content": { "typography": { "lineHeight": "1.6" } },
      "core/query-pagination": { "layout": { "justifyContent": "center" } }
    }
  },
  "customTemplates": [
    { "name": "Tutorial Single", "title": "Tutorial Single", "postTypes": ["tutorial"] },
    { "name": "Capítulo Single", "title": "Capítulo Single", "postTypes": ["capitulo"] },
    { "name": "Podcast Single", "title": "Podcast Single", "postTypes": ["podcast"] },
    { "name": "Aplicación Single", "title": "Aplicación Single", "postTypes": ["aplicacion"] },
    { "name": "Software Single", "title": "Software Single", "postTypes": ["software"] },
    { "name": "Contact Page", "title": "Contact Page", "postTypes": ["page"] }
  ],
  "templateParts": [
    { "name": "header", "title": "Header", "area": "header" },
    { "name": "footer", "title": "Footer", "area": "footer" },
    { "name": "sidebar", "title": "Sidebar", "area": "uncategorized" }
  ]
}
```

### Templates (HTML + block markup)
```
templates/
├── index.html                    # Home / Blog archive
├── single.html                   # Fallback single
├── single-tutorial.html          # Tutorial single
├── single-capitulo.html          # Capítulo single (con nav tutorial)
├── single-podcast.html           # Podcast single (con player)
├── single-aplicacion.html        # Aplicación single
├── single-software.html          # Software single
├── archive-tutorial.html         # Archive tutorial
├── archive-podcast.html          # Archive podcast (season filter)
├── page-contact.html             # Contact page (form Matrix)
├── search.html                   # Search results
└── 404.html                      # 404 page
```

### Template Parts
```
parts/
├── header.html                   # Site header + nav principal
├── footer.html                   # Site footer + widgets
└── sidebar.html                  # Sidebar (widgets)
```

### Patterns (reutilizables)
```
patterns/
├── hero-section.json             # Hero con título + excerpt + CTA
├── post-grid.json                # Grid de posts (homepage)
├── tutorial-nav.json             # Navegación capítulos tutorial
├── podcast-player.json           # Player episodio + meta
├── software-card.json            # Card aplicación/software
└── contact-form.json             # Formulario contacto Matrix
```

## Scenarios (BDD)

### Scenario 1: Homepage renderiza correctamente
**Given** block theme activo
**And** 10 posts publicados (mix: post, tutorial, podcast, aplicacion, software)
**When** request `GET /`
**Then** status 200
**And** HTML contiene `<main id="main" class="site-main">`
**And** Query Loop Block renderiza últimos 10 posts con templates correctos por tipo
**And** Hero section visible con título del sitio

### Scenario 2: Tutorial single con navegación capítulos
**Given** tutorial "Linux Básico" con 5 capítulos publicados
**And** capítulo 3 actual
**When** request `GET /tutorial/linux-basico/capitulo-3/`
**Then** status 200
**And** Template `single-tutorial.html` usado
**And** Template Part `tutorial-nav` renderiza: Prev (cap 2) | TOC (5 caps) | Next (cap 4)
**And** Bloque `core/post-content` renderiza contenido capítulo

### Scenario 3: Podcast single con player
**Given** episodio podcast con `mp3-url`, `duration`, `season`, `number`
**When** request `GET /podcast/episodio-42/`
**Then** status 200
**And** Template `single-podcast.html` usado
**And** Bloque `atareao/podcast-player` renderiza `<audio controls>` con src=mp3-url
**And** Meta visible: Temporada X, Episodio Y, Duración Z

### Scenario 4: Archive podcast con filtro temporada
**Given** 20 episodios podcast, temporadas 1-3
**When** request `GET /podcast/temporada/2/`
**Then** status 200
**And** Template `archive-podcast.html` usado
**And** Solo episodios season=2 listados
**And** Dropdown filtro temporada visible y funcional (via Block Bindings + REST)

### Scenario 5: Contact page envía a Matrix
**Given** página con template `page-contact.html`
**And** Bloque `atareao/contact-form` con campos: nombre, email, asunto, mensaje
**When** POST `/contact/` con datos válidos
**Then** status 200/302
**And** Webhook Matrix disparado con payload JSON
**And** Usuario ve mensaje "Mensaje enviado"

### Scenario 6: Switch theme no rompe contenido
**Given** contenido creado con block theme activo
**When** activar Twenty Twenty-Five (bundled)
**Then** contenido editable en Site Editor
**And** Bloques custom `atareao/*` siguen disponibles (plugin activo)

### Scenario 7: Dark mode via theme.json
**Given** `settings.color.palette` incluye colores dark
**When** usuario activa dark mode en Site Editor
**Then** CSS variables `--wp--preset--color--*` actualizadas
**And** Frontend refleja cambios sin recargar PHP

## Assets
- `style.css` — Solo cabecera tema + `@import "assets/css/theme.css";`
- `assets/css/theme.css` — CSS migrado desde tema PHP actual (custom properties, grid, utils)
- `assets/js/theme.js` — JS mínimo (mobile nav toggle, smooth scroll)
- `assets/images/` — Logos, favicons, placeholders
- `screenshot.png` — 1200x900 preview

## Non-Goals
- No PHP templates (`.php`) — solo HTML block templates
- No `functions.php` — toda lógica en plugin Rust
- No Customizer PHP — solo Site Editor / theme.json
