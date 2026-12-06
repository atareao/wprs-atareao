# Spec — plugin-podcast-player (S4)

## Module

Bloque dinámico `atareao/podcast-player` del plugin Rust `wprs-atareao`. Render server-side de un reproductor de audio para episodios de podcast, con enclosure y duración formateada, fallback sin enclosure y binding `episodeId` vía Block Bindings.

## Fuente del contrato

Migración del plugin legacy `atareao-functionality` (`/data/php/atareao.es/wp-content/plugins/atareao-functionality/`):
- `includes/class-podcast-block.php`, `class-podcast-audio.php`, `class-podcast-duration.php`.
- `assets/blocks/podcast-player/block.json`, `podcast-player.js`.
- Legacy: enclosure desde `meta['mp3-url']` (REST `/wp/v2/podcast/<id>`), duración `formatTime()` → `m:ss` con fallback `0:00`, atributo `episodeId`/`selectedId`.

## Contracts

```rust
// src/podcast_player.rs

/// Atributos del bloque atareao/podcast-player.
pub struct PodcastPlayerAttributes {
    pub episode_id: u32,
}

/// Episodio resuelto para el render.
pub struct PodcastEpisode {
    pub id: u32,
    pub enclosure_url: Option<String>,
    pub duration_seconds: Option<u32>,
}

/// Resultado del render server-side.
pub enum PodcastPlayerRender {
    /// Reproductor con <audio> y enclosure.
    Player { enclosure_url: String, duration: String },
    /// Fallback sin enclosure: sin <audio>.
    Fallback,
}

/// Formatea segundos a m:ss. None o valor inválido → "0:00".
pub fn format_duration(seconds: Option<u32>) -> String;

/// Render del bloque. Devuelve Fallback si episode no tiene enclosure.
pub fn render_podcast_player(attrs: &PodcastPlayerAttributes, episode: &PodcastEpisode) -> PodcastPlayerRender;

/// HTML server-side del bloque (envuelve el render con las clases del bloque).
pub fn render_podcast_player_html(attrs: &PodcastPlayerAttributes, episode: &PodcastEpisode) -> String;
```

Binding: `episodeId` es apto para Block Bindings; si el bloque está enlazado, el valor de `episode_id` proviene del source del binding (REST field / meta) y no del atributo del markup.

## Scenarios (BDD)

### S1 — Render con enclosure y duración
- Given un `PodcastEpisode` con `enclosure_url = Some("https://.../ep.mp3")` y `duration_seconds = Some(225)`
- When `render_podcast_player` se ejecuta con `episode_id = 7`
- Then devuelve `Player` con `enclosure_url` intacta y `duration = "3:45"`
- And `render_podcast_player_html` contiene `<audio` con `controls` y `src` igual al enclosure.

### S2 — Render con enclosure sin duración
- Given un episodio con enclosure y `duration_seconds = None`
- When se renderiza
- Then devuelve `Player` con `duration = "0:00"`.

### S3 — Fallback sin enclosure
- Given un episodio con `enclosure_url = None`
- When se renderiza
- Then devuelve `Fallback`
- And el HTML no contiene `<audio`.

### S4 — Binding episodeId
- Given un bloque `atareao/podcast-player` enlazado (Block Bindings) a un source que resuelve `episodeId`
- When se renderiza el post
- Then el `episode_id` usado proviene del binding, no del atributo del markup.

### S5 — episodeId inexistente
- Given un `episode_id` que no resuelve a ningún episodio
- When se renderiza
- Then devuelve `Fallback` sin error (no panic, no 500).

## Error Cases

- `episode_id` inexistente → `Fallback` (S5).
- Enclosure vacío (`Some("")`) → tratado como sin enclosure → `Fallback`.
- Duración negativa o `None` → `"0:00"` (S2).

## Non-Goals (explícitos)

- No se implementa player JS interactivo (solo markup server-side; el JS del legacy queda fuera).
- No se añade endpoint REST nuevo (se reutilizan los campos existentes).
- No se toca la persistencia (sin harness SQLite).
- No se modifica el CSS del legacy.

## Tests

- `format_duration`: Some(225)→"3:45", Some(0)→"0:00", None→"0:00".
- `render_podcast_player`: S1, S2, S3, S5.
- `render_podcast_player_html`: contiene `<audio`, `controls`, `src`; fallback sin `<audio`.
- Binding: test de resolución de `episode_id` desde el source del binding.