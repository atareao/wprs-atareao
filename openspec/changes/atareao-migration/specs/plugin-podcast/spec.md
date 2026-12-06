# Spec: Podcast Features Avanzadas (GUID, Duration, Transcripts, SRT)

## Module
`wp-content/plugins/atareao-functionality/src/podcast/`

## Contracts

### Meta Fields Podcast (extendiendo podcast_meta)
```rust
// En podcast/meta.rs
#[derive(Serialize, Deserialize, Default)]
pub struct PodcastMeta {
    // Básicos (ya en plugin-core)
    pub mp3_url: Option<String>,
    pub duration: Option<String>,      // "HH:MM:SS" o segundos
    pub season: Option<u32>,
    pub number: Option<u32>,
    pub guid: Option<String>,          // UUID único por episodio
    
    // Avanzados (esta spec)
    pub transcript: Option<String>,    // Texto completo transcript
    pub transcript_srt: Option<String>, // Contenido archivo .srt
    pub transcript_vtt: Option<String>, // Contenido archivo .vtt
    pub chapters: Vec<Chapter>,        // Capítulos con timestamps
    pub enclosure_verified: bool,      // Verificación HEAD mp3_url
    pub file_size: Option<u64>,        // Bytes del MP3
    pub explicit: bool,                // Explicit content flag
    pub episode_type: EpisodeType,     // Full | Trailer | Bonus
}

#[derive(Serialize, Deserialize)]
pub struct Chapter {
    pub start: String,      // "00:05:30"
    pub title: String,
    pub url: Option<String>, // Link opcional
}

#[derive(Serialize, Deserialize)]
pub enum EpisodeType { Full, Trailer, Bonus }
```

### SRT/VTT Upload & Parsing
```rust
// En podcast/srt.rs
pub fn handle_srt_upload<C: AtareaoContext>(cx: &mut C, post_id: i64, file: UploadedFile) -> Result<(), String> {
    // Validar MIME: text/plain, application/x-subrip
    // Parsear SRT → Vec<Cue> { index, start, end, text }
    // Generar VTT equivalente
    // Guardar en meta: transcript_srt, transcript_vtt
    // Auto-generar transcript plain text (concatenar cues)
    // Extraer chapters si formato: "00:05:30 Chapter Title"
}

pub fn parse_srt(content: &str) -> Result<Vec<SrtCue>, ParseError> {
    // Implementación robusta: maneja CRLF/LF, timestamps con/sin horas, UTF-8
}

pub fn generate_vtt(cues: &[SrtCue]) -> String {
    // WEBVTT header + cues convertidos
}
```

### GUID Generation & Validation
```rust
// En podcast/guid.rs
pub fn ensure_guid<C: AtareaoContext>(cx: &mut C, post_id: i64) -> String {
    let existing = get_post_meta(cx, post_id, "podcast_guid");
    if let Some(guid) = existing { return guid; }
    let guid = Uuid::new_v4().to_string();
    update_post_meta(cx, post_id, "podcast_guid", &guid);
    guid
}

pub fn validate_guid_uniqueness<C: AtareaoContext>(cx: &mut C, guid: &str, exclude_post: Option<i64>) -> bool {
    // Query wp_postmeta WHERE meta_key='podcast_guid' AND meta_value=guid
    // Excluir exclude_post si Some
}

pub fn export_podcast_feed<C: AtareaoContext>(cx: &mut C) -> String {
    // Genera RSS 2.0 + iTunes + Podcasting 2.0 tags
    // <guid isPermaLink="false">{guid}</guid>
    // <itunes:duration>{duration}</itunes:duration>
    // <podcast:transcript url="..." type="text/srt" />
    // <podcast:chapters url="..." type="application/json" />
}
```

### Duration Parsing & Emission
```rust
// En podcast/duration.rs
pub fn parse_duration(input: &str) -> Option<u32> {
    // Acepta: "45:30", "1:30:45", "5400", "PT1H30M45S" (ISO 8601)
    // Retorna segundos totales
}

pub fn format_duration(seconds: u32) -> String {
    // Formato "HH:MM:SS" o "MM:SS" si < 1h
}

pub fn emit_duration_rss<C: AtareaoContext>(cx: &mut C, post_id: i64) -> String {
    // Para RSS: <itunes:duration>HH:MM:SS</itunes:duration>
}
```

## Scenarios (BDD)

### Scenario 1: GUID auto-generado al crear episodio
**Given** usuario crea nuevo post tipo podcast
**When** guarda como borrador
**Then** meta `podcast_guid` = UUID v4 único
**And** `GET /wp/v2/podcast/{id}` incluye `guid` en `podcast_meta`

### Scenario 2: GUID único validado
**Given** episodio A con GUID "abc-123"
**When** usuario intenta editar episodio B y poner mismo GUID
**Then** error validación "GUID ya existe"
**And** no guarda

### Scenario 3: SRT upload parsea correctamente
**Given** usuario sube archivo `episodio-42.srt` en meta box
**When** archivo contiene:
```
1
00:00:10,000 --> 00:00:15,000
Hola bienvenidos

2
00:00:15,000 --> 00:00:20,000
Al podcast de Linux
```
**Then** meta `transcript_srt` = contenido original
**And** meta `transcript_vtt` = equivalente WebVTT
**And** meta `transcript` = "Hola bienvenidos Al podcast de Linux"
**And** meta `chapters` = [] (no hay formato chapter)

### Scenario 4: SRT con chapters extrae capítulos
**Given** SRT con líneas:
```
1
00:00:00,000 --> 00:00:05,000
00:00:00 Intro

2
00:05:30,000 --> 00:05:35,000
00:05:30 Temas principales
```
**Then** meta `chapters` = [{start:"00:00:00",title:"Intro"},{start:"00:05:30",title:"Temas principales"}]
**And** RSS incluye `<podcast:chapters>` JSON

### Scenario 5: Duration parse multiple formats
| Input | Output (segundos) |
|---|---|
| "45:30" | 2730 |
| "1:30:45" | 5445 |
| "5400" | 5400 |
| "PT1H30M45S" | 5445 |
| "invalid" | None |

### Scenario 6: RSS feed incluye tags Podcasting 2.0
**Given** 3 episodios con GUID, duration, transcript, chapters
**When** `GET /feed/podcast/` (o `/wp-json/wp/v2/podcast?feed=1`)
**Then** XML válido RSS 2.0
**And** Cada `<item>` tiene:
- `<guid isPermaLink="false">{uuid}</guid>`
- `<itunes:duration>HH:MM:SS</itunes:duration>`
- `<itunes:explicit>false</itunes:explicit>`
- `<podcast:transcript url="{site}/wp-content/uploads/transcript-{id}.srt" type="text/srt" />`
- `<podcast:chapters url="{site}/wp-json/atareao/v1/podcast/{id}/chapters" type="application/json" />`

### Scenario 7: Enclosure verification (cron)
**Given** cron `atareao_podcast_verify_enclosures` diario
**When** ejecuta
**Then** HEAD request a cada `mp3_url`
**And** Si 200 + Content-Length: guarda `file_size`, `enclosure_verified=true`
**And** Si 404/timeout: `enclosure_verified=false`, log warning
**And** Admin muestra badge "✓ Verificado" / "✗ Falló" en lista episodios

## REST Endpoints Adicionales
```
GET  /wp-json/atareao/v1/podcast/{id}/transcript     # Devuelve .srt/.vtt/plain
GET  /wp-json/atareao/v1/podcast/{id}/chapters       # JSON chapters array
POST /wp-json/atareao/v1/podcast/{id}/upload-srt     # Upload SRT (multipart)
GET  /wp-json/atareao/v1/podcast/feed                # RSS 2.0 completo
```

## Non-Goals
- No editor de transcripts en bloque (solo upload archivo)
- No síntesis voz-texto (ASR) — solo upload manual
- No hosting audio — solo URL externa (MP3 en CDN/S3)
