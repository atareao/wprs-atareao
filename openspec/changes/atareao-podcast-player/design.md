# Design

## Context

Hallazgos verificados en el árbol (no supuestos):

- **Block Bindings ya funcionan**: `BlockBindingSource` y `register_block_bindings_source` en `crates/wprs-sdk/src/extensions.rs:186,616`; resolución en runtime `crates/wprs-runtime/src/lib.rs:3349-3380`; motor en `crates/wprs-blocks/src/bindings.rs:187` y `block_objects.rs:753`; patrón de plugin en `wp-content/plugins/wprs-cf/src/integrations.rs:19-35`.
- **La fuente `atareao/podcast` ya existe** (`src/rest_fields.rs:74-86`) y resuelve `mp3-url`, `number`, `season`, `duration`, `guid`, `post_views` desde `args.post_id` → `block_context.postId` → post de la petición. **No resuelve `id`.**
- **El render existe y está probado** (`src/podcast_player.rs`: `format_duration`, `render_podcast_player`, `render_podcast_player_html`, 11 tests) pero **está huérfano**: sin `BlockDef` ni filtro, y con `_attrs` sin usar.
- Metas del CPT (`src/meta.rs`): `AUDIO_META = "mp3-url"`, `DURATION_META = "duration"`, `DOWNLOAD_URL_META = "_download_url"`.
- No existe `PostTypePicker` en el entorno JS del repo; el patrón usado es `wp.data` directo (`blocks/opengist/index.js:44`).

## Goals / Non-Goals

**Goals**: bloque funcional con SSR, binding `episodeId ← atareao/podcast → id`, editor con selector real de episodios, cero JS en frontend.

**Non-Goals**: reproductor React en cliente, capítulos/marcadores, RSS/enclosures (ya cubiertos por `wprs-feeds`), rediseño del CPT.

## Decisions

**D1 — Reutilizar, no reescribir.** `podcast_player.rs` se extiende (atributos + HTML) en vez de crear otro módulo: sus 11 tests siguen siendo la base. Los atributos pasan de `_attrs` ignorado a contrato real.

**D2 — `episodeId` con binding al `id` del post.** Se añade la clave `id` a `PODCAST_BINDING_KEYS` devolviendo el post id como número; `parse_podcast_attributes` acepta número o cadena numérica (los bindings llegan como string en algunos caminos). Orden de resolución del episodio: `episodeId` > `postId` > ninguno (→ fallback).

**D3 — Sin `PostTypePicker`.** El editor usa `wp.data.useSelect`/`select('core').getEntityRecords('postType','atareao/podcast',{per_page:-1,status:'publish'})` con `SelectControl`; si la store no está disponible, cae a un `TextControl` numérico de `episodeId` (degradación explícita, sin romper el editor).

**D4 — Nada de JS en frontend.** El `<audio>` se emite completo en SSR (T3.2); no hay `view.js`. `autoPlay`, `showDownload` y `theme` se resuelven en servidor.

**D5 — Seguridad del audio.** `src` se escapa con `escape_html` (ya existente) y se valida el esquema (`http`/`https`) antes de emitir; URL vacía o inválida → fallback sin `<audio>`. `theme` fuera del enum → `auto`.

**D6 — Assets: 3 handles.** `atareao-podcast-player-editor-script` (Editor), `atareao-podcast-player-editor-style` (Editor), `atareao-podcast-player-style` (Both). Sin `deps` (printer de tema clásico) y con el orden como dependencia.

## Risks / Trade-offs

- **`getEntityRecords` con muchos episodios**: `per_page: -1` puede ser caro; mitigación: `per_page: 100` + nota en docs, y el `TextControl` de reserva para catálogos grandes.
- **`autoplay`**: los navegadores lo bloquean sin interacción; se emite el atributo pero se documenta que no garantiza reproducción.
- **Binding sobre `episodeId` en plantillas**: si el post no es `podcast` el binding no resuelve y el bloque cae al fallback; documentado.
- **HTML del player cambia** respecto al actual (sin bloque): no hay consumidores previos, así que no hay migración.

## Migration Plan

1. RED: contrato `tests/podcast_assets.rs`, unitarios de atributos/render/binding, `player.test.cjs`.
2. GREEN: `rest_fields.rs` (`id`), `podcast_player.rs` (attrs + HTML + filtro + episodio desde meta), `block.json`, `index.js`, CSS, registro en `lib.rs`.
3. REFACTOR + auditoría (`@rust-reviewer`, `@react-reviewer`) + E2E Rust.
4. Docs `docs/podcast-player-block.md`, T3.1–T3.4, archivo del change, PR y cierre de la Fase 3.
