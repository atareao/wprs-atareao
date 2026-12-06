# Bloque `atareao/podcast-player` — Documentación

## Qué es

Bloque dinámico de WordPress (WPRS) que renderiza **server-side** un reproductor de audio `<audio>` para episodios de podcast, usando el enclosure (URL de audio) y la duración formateada. Incluye fallback sin enclosure y soporte para **Block Bindings** (`episodeId`).

## Ficheros implicados

- `src/podcast_player.rs` — Lógica de render, formateo y tipos.
- `src/lib.rs` — Re-exporta `pub mod podcast_player;`.
- `openspec/changes/atareao-migration/specs/plugin-podcast-player/spec.md` — Spec SDD.
- `tests/` — Tests de integración (si los hay).

## Cómo funciona

### Render server-side

La función `render_podcast_player_html` genera el HTML completo del bloque:

```html
<!-- Con enclosure -->
<div class="wp-block-atareao-podcast-player">
  <audio controls src="https://.../episode.mp3"></audio>
  <div class="duration">3:45</div>
</div>

<!-- Fallback sin enclosure -->
<div class="wp-block-atareao-podcast-player">
  <div class="no-enclosure">Episodio sin audio disponible</div>
</div>
```

### Formato de duración

`format_duration(Option<u32>) -> String`:
- Entrada: segundos totales (`Some(225)` → `"3:45"`).
- `None` o `0` → `"0:00"`.
- Formato: **minutos acumulados : segundos** (`m:ss`); **no** convierte a horas (ej. 7500s → `"125:00"`).

### Binding `episodeId`

El bloque declara el atributo `episodeId` (u32). Si el bloque está enlazado vía **Block Bindings** en el editor, el valor de `episode_id` proviene del *source* del binding (REST field / meta) y **no** del atributo serializado en el markup.

### Fallback

- Sin enclosure (`None` o `Some("")`) → render `Fallback` (sin `<audio>`).
- `episode_id` inexistente → `Fallback` sin error (no panic, no 500).

## Variables / Config

Ninguna variable de entorno ni config adicional. El bloque consume:
- `PodcastEpisode { id, enclosure_url: Option<String>, duration_seconds: Option<u32> }`
- `PodcastPlayerAttributes { episode_id: u32 }` (con `#[non_exhaustive]` para futuros atributos como `autoplay`, `preload`, etc.).

## Cómo habilitar / desplegar

1. El bloque se registra vía `block.json` en el tema/plugin PHP (WPRS convención) con `"renderCallback"` apuntando a la lógica Rust expuesta.
2. El REST field `atareao/podcast` (en `rest_fields.rs`) expone los metas `mp3-url`, `duration`, `anchor-guid` del CPT `podcast`.
3. No requiere migraciones de BD ni harness SQLite.

## Decisiones y follow-ups

| Decisión | Razón |
|----------|-------|
| Server-side render only | Simplicidad, SEO, rendimiento; JS legacy (formatTime, fetch) fuera de scope. |
| `m:ss` acumulado | Estándar en podcasts; evita ambigüedad H:MM:SS vs M:SS. |
| `escape_html` en URL | Defensa en profundidad aunque la URL venga de BD confiable. |
| `#[non_exhaustive]` en Attributes | Permite añadir `autoplay`, `preload`, `style` sin breaking change. |
| Sin endpoint REST nuevo | Reutiliza `atareao/podcast` binding source existente. |

**Follow-ups**:
- [ ] Registrar `block.json` en PHP/tema si no existe.
- [ ] Añadir atributos `autoplay`/`preload` cuando el editor lo requiera.
- [ ] Validar integración end-to-end contra WP real (sin harness SQLite).