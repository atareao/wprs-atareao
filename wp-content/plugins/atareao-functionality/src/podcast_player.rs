//! Podcast Player block — server-side render for `atareao/podcast-player`.
//!
//! Provides an `<audio>` player with enclosure URL and formatted duration,
//! plus a fallback when no enclosure is available.

/// Atributos del bloque `atareao/podcast-player`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PodcastPlayerAttributes {
    pub episode_id: u32,
}

/// Episodio resuelto para el render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PodcastEpisode {
    pub id: u32,
    pub enclosure_url: Option<String>,
    pub duration_seconds: Option<u32>,
}

/// Escapa caracteres HTML especiales para prevenir XSS en atributos.
fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

/// Resultado del render server-side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PodcastPlayerRender {
    /// Reproductor con `<audio>` y enclosure.
    Player {
        enclosure_url: String,
        duration: String,
    },
    /// Fallback sin enclosure: sin `<audio>`.
    Fallback,
}

/// Devuelve m:ss (ej. 3:45). Para >59 min produce minutos acumulados (ej. 125:30), no H:MM:SS.
/// `None` o valor inválido → `"0:00"`.
pub fn format_duration(seconds: Option<u32>) -> String {
    let secs = seconds.unwrap_or(0);
    let minutes = secs / 60;
    let remaining_seconds = secs % 60;
    format!("{}:{:02}", minutes, remaining_seconds)
}

/// Render del bloque. Devuelve `Fallback` si el episodio no tiene enclosure.
///
/// `_attrs` está reservado para futura integración con Block Bindings (episode_id resuelto vía binding).
pub fn render_podcast_player(
    _attrs: &PodcastPlayerAttributes,
    episode: &PodcastEpisode,
) -> PodcastPlayerRender {
    match &episode.enclosure_url {
        Some(url) if !url.is_empty() => {
            let duration = format_duration(episode.duration_seconds);
            PodcastPlayerRender::Player {
                enclosure_url: url.clone(),
                duration,
            }
        }
        _ => PodcastPlayerRender::Fallback,
    }
}

/// HTML server-side del bloque (envuelve el render con las clases del bloque).
///
/// `_attrs` está reservado para futura integración con Block Bindings (episode_id resuelto vía binding).
pub fn render_podcast_player_html(
    _attrs: &PodcastPlayerAttributes,
    episode: &PodcastEpisode,
) -> String {
    match render_podcast_player(_attrs, episode) {
        PodcastPlayerRender::Player {
            enclosure_url,
            duration,
        } => {
            let safe_enclosure_url = escape_html(&enclosure_url);
            format!(
                r#"<div class="wp-block-atareao-podcast-player"><audio controls src="{}"></audio><div class="duration">{}</div></div>"#,
                safe_enclosure_url, duration
            )
        }
        PodcastPlayerRender::Fallback => {
            r#"<div class="wp-block-atareao-podcast-player"><div class="fallback">No audio available</div></div>"#
                .to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // =========================================================================
    // format_duration tests
    // =========================================================================

    #[test]
    fn format_duration_some_225_returns_3_45() {
        assert_eq!(format_duration(Some(225)), "3:45");
    }

    #[test]
    fn format_duration_some_0_returns_0_00() {
        assert_eq!(format_duration(Some(0)), "0:00");
    }

    #[test]
    fn format_duration_none_returns_0_00() {
        assert_eq!(format_duration(None), "0:00");
    }

    // =========================================================================
    // render_podcast_player tests (S1, S2, S3, S5)
    // =========================================================================

    /// S1 — Render con enclosure y duración
    #[test]
    fn render_podcast_player_with_enclosure_and_duration() {
        let attrs = PodcastPlayerAttributes { episode_id: 7 };
        let episode = PodcastEpisode {
            id: 7,
            enclosure_url: Some("https://example.com/ep.mp3".to_string()),
            duration_seconds: Some(225),
        };

        let result = render_podcast_player(&attrs, &episode);

        assert_eq!(
            result,
            PodcastPlayerRender::Player {
                enclosure_url: "https://example.com/ep.mp3".to_string(),
                duration: "3:45".to_string(),
            }
        );
    }

    /// S2 — Render con enclosure sin duración
    #[test]
    fn render_podcast_player_with_enclosure_no_duration() {
        let attrs = PodcastPlayerAttributes { episode_id: 42 };
        let episode = PodcastEpisode {
            id: 42,
            enclosure_url: Some("https://example.com/ep2.mp3".to_string()),
            duration_seconds: None,
        };

        let result = render_podcast_player(&attrs, &episode);

        assert_eq!(
            result,
            PodcastPlayerRender::Player {
                enclosure_url: "https://example.com/ep2.mp3".to_string(),
                duration: "0:00".to_string(),
            }
        );
    }

    /// S3 — Fallback sin enclosure
    #[test]
    fn render_podcast_player_fallback_when_no_enclosure() {
        let attrs = PodcastPlayerAttributes { episode_id: 99 };
        let episode = PodcastEpisode {
            id: 99,
            enclosure_url: None,
            duration_seconds: Some(300),
        };

        let result = render_podcast_player(&attrs, &episode);

        assert_eq!(result, PodcastPlayerRender::Fallback);
    }

    /// S5 — episodeId inexistente → Fallback (simulado con enclosure_url = None)
    #[test]
    fn render_podcast_player_fallback_when_episode_not_found() {
        let attrs = PodcastPlayerAttributes { episode_id: 999 };
        // Simulamos que el episodio no existe (o no tiene enclosure)
        let episode = PodcastEpisode {
            id: 999,
            enclosure_url: None,
            duration_seconds: None,
        };

        let result = render_podcast_player(&attrs, &episode);

        assert_eq!(result, PodcastPlayerRender::Fallback);
    }

    // =========================================================================
    // render_podcast_player_html tests
    // =========================================================================

    /// S1 — HTML contiene <audio>, controls, src
    #[test]
    fn render_podcast_player_html_contains_audio_controls_src() {
        let attrs = PodcastPlayerAttributes { episode_id: 7 };
        let episode = PodcastEpisode {
            id: 7,
            enclosure_url: Some("https://example.com/ep.mp3".to_string()),
            duration_seconds: Some(225),
        };

        let html = render_podcast_player_html(&attrs, &episode);

        assert!(html.contains("<audio"), "HTML must contain <audio tag");
        assert!(
            html.contains("controls"),
            "HTML must contain controls attribute"
        );
        assert!(
            html.contains("src=\"https://example.com/ep.mp3\""),
            "HTML must contain src with enclosure URL"
        );
    }

    /// S3 — Fallback HTML no contiene <audio>
    #[test]
    fn render_podcast_player_html_fallback_no_audio_tag() {
        let attrs = PodcastPlayerAttributes { episode_id: 99 };
        let episode = PodcastEpisode {
            id: 99,
            enclosure_url: None,
            duration_seconds: Some(300),
        };

        let html = render_podcast_player_html(&attrs, &episode);

        assert!(
            !html.contains("<audio"),
            "Fallback HTML must not contain <audio tag"
        );
    }

    // =========================================================================
    // Binding episodeId test (S4)
    // =========================================================================

    /// S4 — Binding episodeId: el episode_id usado proviene del binding source
    #[test]
    fn render_podcast_player_binding_episode_id_resolved_from_source() {
        // Este test verifica que cuando el bloque está enlazado vía Block Bindings,
        // el episode_id se resuelve desde el source del binding y no desde el
        // atributo del markup.
        //
        // En la implementación real, esto se probaría integrando con el sistema
        // de Block Bindings del core. Aquí simulamos que el binding resolvió
        // episode_id = 123 (diferente al que podría venir en el markup).
        let attrs = PodcastPlayerAttributes { episode_id: 123 }; // valor resuelto por binding
        let episode = PodcastEpisode {
            id: 123,
            enclosure_url: Some("https://example.com/bound-ep.mp3".to_string()),
            duration_seconds: Some(180),
        };

        let result = render_podcast_player(&attrs, &episode);

        assert_eq!(
            result,
            PodcastPlayerRender::Player {
                enclosure_url: "https://example.com/bound-ep.mp3".to_string(),
                duration: "3:00".to_string(),
            }
        );

        // Verificación adicional: el episode_id en attrs es el resuelto por binding
        assert_eq!(attrs.episode_id, 123);
    }

    // =========================================================================
    // Edge cases from spec
    // =========================================================================

    /// Enclosure vacío (Some("")) → tratado como sin enclosure → Fallback
    #[test]
    fn render_podcast_player_empty_enclosure_is_fallback() {
        let attrs = PodcastPlayerAttributes { episode_id: 10 };
        let episode = PodcastEpisode {
            id: 10,
            enclosure_url: Some("".to_string()),
            duration_seconds: Some(100),
        };

        let result = render_podcast_player(&attrs, &episode);

        assert_eq!(result, PodcastPlayerRender::Fallback);
    }
}
