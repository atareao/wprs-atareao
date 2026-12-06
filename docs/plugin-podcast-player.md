# Bloque atareao/podcast-player — Documentación

## 📝 Qué es

El bloque dinámico `atareao/podcast-player` es un componente de WordPress (WPRS) que renderiza **server-side** un reproductor de audio (`<audio>`) para episodios de podcast. Utiliza el *enclosure* (URL de audio) y la duración formateada, y soporta **Block Bindings** (`episodeId`) para obtener metadatos del CPT `podcast`.

## 📂 Ficheros implicados

- **SSR (Rust):** `src/podcast_player.rs` (Lógica de render, tipos), `src/html.rs` (`escape_html`), `src/lib.rs` (`BlockDef` + handles).
- **Rest Fields:** `src/rest_fields.rs` (clave `id` para bindings).
- **Manifiesto:** `blocks/podcast-player/block.json` (Define `apiVersion: 3`, `category media`, `icon mic`, `supports.html=false`, `supports.align=["wide","full"]`).
- **Frontend:** `blocks/podcast-player/{index.js,player.js,editor.css,style.css}`.
- **Tests:** `tests/podcast_assets.rs` (contrato de assets), unitarios en `src/podcast_player.rs` y `src/rest_fields.rs`.

## ⚙️ Cómo funciona

1. **SSR:** La función `render_podcast_player_html` genera el HTML completo: `<div class="wp-block-atareao-podcast-player" data-theme="…">` + `<audio controls preload="metadata" src="…"` (con `autoplay` si `autoPlay`) `>` + `<div class="duration">3:45</div>` + `<a class="download" href="…" download>` (si `showDownload` y `_download_url` válida). Fallback: `<div class="fallback">No audio available</div>`.
2. **Resolución del Episodio:** `episodeId` (acepta número o cadena numérica estricta tipo `u32`, también float integral) → `postId` → fallback.
3. **Metadatos:** El CPT `podcast` expone `mp3-url` (enclosure), `duration` (**segundos**, decimales) y `_download_url`.
4. **Duración:** `theme` fuera del enum → `auto`; duración inválida → `0:00`. El formato es `m:ss` acumulado (ej. 7500 s → `125:00`), **no** horas. Nota: un `duration` con formato `"00:42:10"` no se interpreta (se esperan **segundos**; daría `0:00`) y queda como follow-up si aparecen datos así.
5. **Seguridad:** `is_safe_url` exige `http`/`https` con host, aplicado independientemente a enclosure y `_download_url`. Se decidió prevenir `_download_url = javascript:` por riesgo de seguridad.
6. **Block Bindings:** `atareao/podcast` (`src/rest_fields.rs`) devuelve `id` como `PhpValue::Int`. La resolución sigue el orden: `args.post_id` → `block_context.postId` → post de la petición. Clave desconocida → `None` → fallback.

Ejemplo de `metadata.bindings` en `single-podcast`:
```json
{"bindings":{"episodeId":{"source":"atareao/podcast","args":{"key":"id"}}}}
```
7. **Editor:** El editor usa `useSelect` (`getEntityRecords("postType","atareao/podcast",...)`) con `SelectControl` (incluye "Sin episodio" y ID actual incluso fuera de 100). El registro es resiliente: intento síncrono → `DOMContentLoaded` → 5 reintentos (50ms) → `console.error`.
8. **Assets:** Los tres handles (`atareao-podcast-player-editor-script` Editor, `-editor-style` Editor, `-style` Both) se registran con `deps: &[]`; los scripts además con `in_footer: true`. El motivo de `deps: &[]`: el printer del tema clásico rechaza scripts con dependencias en el front, y el orden del vector expresa la dependencia (mismo criterio que `crontab-helper` y `timestamp-helper`).

## 📐 Decisiones Clave

- **D1 — SSR:** Renderizado exclusivo en Rust; no hay JS en el frontend para el render principal.
- **D2 — Binding:** El binding se resuelve en SSR, pero el panel de bindings del editor no expone la fuente del plugin (follow-up en Rust).
- **D3 — Duración:** Formato `m:ss` acumulado, no horas.
- **D4 — Seguridad:** Validación estricta de URL (`is_safe_url`) para ambos enlaces.

## 🛠️ Variables / Config

Ninguna variable de entorno o configuración adicional. El bloque consume:
- `PodcastEpisode { id, enclosure_url: Option<String>, duration_seconds: Option<u32> }`
- `PodcastPlayerAttributes { episode_id: u32 }`

## 🚀 Habilitación y Despliegue

## 🚀 Habilitación y Despliegue

El bloque se declara en `blocks/podcast-player/block.json`, y el plugin Rust lo registra como `BlockDef` dinámico (`src/lib.rs`, con el filtro `render_block_atareao/podcast-player`) y engancha sus tres assets; no hay configuración de servidor ni variables de entorno. El REST field `atareao/podcast` expone los metadatos del CPT `podcast`.

## ⚠️ Limitaciones

- El `supports.align` declarado no emite `alignwide/alignfull` en SSR (pendiente de implementación/retiro).
- Las fuentes de binding de plugins en el editor son un problema de runtime (pendiente de solución en Rust).
- T3.14–T3.16 (inserter, edición real, gate completo) requieren validación en WP real.

## 🔗 Related

[[docs/timestamp-helper-block.md]]
[[docs/blocks-extension-registry.md]]