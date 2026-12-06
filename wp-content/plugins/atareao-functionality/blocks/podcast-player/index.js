/**
 * Bloque Podcast Player — editor (sin build, globals `wp.*`).
 *
 * Bloque dinámico: `save` devuelve `null` y el `<audio>` completo lo emite el
 * SSR en Rust (`render_block_atareao/podcast-player`), así que el frontend no
 * carga JavaScript. Este único script hace dos cosas:
 *
 * 1. Define el helper puro del contrato de `player.test.cjs`
 *    (`episodeOptions`, `parseEpisodeId`, `hasEntityRecords`) y lo publica por
 *    `module.exports` (Node) y `window.atareaoPodcastPlayer` (navegador).
 * 2. Registra el bloque con inspector (selector real de episodios vía
 *    `getEntityRecords`, degradación a `TextControl` numérico) y una vista
 *    previa informativa en el lienzo.
 *
 * Nada de `wp.*` en tiempo de carga: el helper se puede requerir desde Node
 * (`player.js` lo reexporta) y el bloque solo se registra cuando `window.wp`
 * ya existe.
 */
(function (root) {
    'use strict';

    /** Nombre del bloque; el mismo que declara `block.json`. */
    var BLOCK_NAME = 'atareao/podcast-player';

    /** CPT del episodio, tal y como lo registra el plugin. */
    var CPT = 'atareao/podcast';

    /** Techo de `u32`: `"\u002b42"` sí, `"4294967296"` no (Rust haría overflow). */
    var U32_MAX = 4294967295;

    /** Temas admitidos, en el orden del enum del manifiesto. */
    var THEMES = ['light', 'dark', 'auto'];

    /** Lista vacía estable: devolver `[]` nuevo en cada render rompería `useSelect`. */
    var EMPTY_RECORDS = [];

    /**
     * Convierte un valor en id de episodio estricto, igual que
     * `"42".parse::<u32>()` en Rust:
     * - entero positivo finito dentro de `u32` (número o cadena numérica),
     * - `"42abc"`, `"4.2"`, `"0x10"`, `-7`, `0`, `NaN`, `Infinity`, `''`,
     *   `null`, `undefined` → `0` (sin episodio).
     *
     * `parseInt`/`Number` a secas son laxos (`parseInt('42abc') === 42`), de ahí
     * la validación previa con expresión regular.
     *
     * @param {unknown} value Valor del atributo o de la store.
     * @returns {number} Id `u32` válido o `0`.
     */
    function parseEpisodeId(value) {
        if (typeof value === 'number') {
            if (!isFinite(value) || Math.floor(value) !== value) {
                return 0;
            }
            return value > 0 && value <= U32_MAX ? value : 0;
        }

        if (typeof value === 'string') {
            var trimmed = value.trim();
            // `u32::from_str` admite un `+` inicial y solo dígitos ASCII.
            if (!/^\+?[0-9]+$/.test(trimmed)) {
                return 0;
            }
            var parsed = Number(trimmed);
            return parsed > 0 && parsed <= U32_MAX ? parsed : 0;
        }

        return 0;
    }

    /**
     * Título de un registro de la store, sin HTML ni espacios sobrantes.
     * `title` puede ser cadena o `{ raw, rendered }` según el contexto de la
     * petición; ambos caminos se soportan.
     *
     * @param {object} record Registro de `getEntityRecords`.
     * @returns {string} Título limpio o cadena vacía.
     */
    function recordTitle(record) {
        var title = record && record.title;

        if (typeof title === 'string') {
            return title.trim();
        }

        if (title && typeof title === 'object') {
            if (typeof title.rendered === 'string' && title.rendered.trim() !== '') {
                return title.rendered.trim();
            }
            if (typeof title.raw === 'string' && title.raw.trim() !== '') {
                return title.raw.trim();
            }
        }

        return '';
    }

    /**
     * Opciones del `SelectControl` a partir de los registros del CPT.
     * Descarta registros sin id usable y usa `Episodio <id>` cuando no hay
     * título (mismo texto que el SSR cuando falta el dato).
     *
     * Sin `__()` a propósito: es el contrato probado en Node, sin `wp.*`.
     *
     * @param {unknown} records Resultado de `getEntityRecords`.
     * @returns {Array<{value: number, label: string}>}
     */
    function episodeOptions(records) {
        if (!Array.isArray(records)) {
            return [];
        }

        var options = [];

        for (var i = 0; i < records.length; i += 1) {
            var record = records[i];

            if (!record || typeof record !== 'object') {
                continue;
            }

            var id = parseEpisodeId(record.id);

            if (id === 0) {
                continue;
            }

            var title = recordTitle(record);
            options.push({
                value: id,
                label: (title === '' ? 'Episodio ' + id : title) + ' (#' + id + ')'
            });
        }

        return options;
    }

    /**
     * Título del episodio elegido, para la vista previa del lienzo.
     *
     * @param {unknown} records Resultado de `getEntityRecords`.
     * @param {number} episodeId Id ya normalizado con `parseEpisodeId`.
     * @returns {string} Título o cadena vacía si no está en la lista.
     */
    function episodeTitleFor(records, episodeId) {
        if (!Array.isArray(records) || episodeId === 0) {
            return '';
        }

        for (var i = 0; i < records.length; i += 1) {
            var record = records[i];

            if (record && typeof record === 'object' && parseEpisodeId(record.id) === episodeId) {
                return recordTitle(record);
            }
        }

        return '';
    }

    /**
     * Detecta si la store `core` expone `getEntityRecords` (puede faltar en
     * editores restringidos o en el CPT no público).
     *
     * @param {unknown} select Selector de `wp.data`.
     * @returns {boolean}
     */
    function hasEntityRecords(select) {
        return !!select && typeof select.getEntityRecords === 'function';
    }

    /**
     * Normaliza el atributo `theme` al enum del manifiesto.
     *
     * @param {unknown} value Valor del atributo.
     * @returns {'light'|'dark'|'auto'}
     */
    function normalizeTheme(value) {
        return THEMES.indexOf(value) === -1 ? 'auto' : value;
    }

    // ---------------------------------------------------------------------
    // Exportación del helper puro (Node) y global para el editor (navegador)
    // ---------------------------------------------------------------------

    var helper = {
        episodeOptions: episodeOptions,
        parseEpisodeId: parseEpisodeId,
        hasEntityRecords: hasEntityRecords,
        episodeTitleFor: episodeTitleFor,
        normalizeTheme: normalizeTheme,
        BLOCK_NAME: BLOCK_NAME,
        CPT: CPT
    };

    if (typeof module !== 'undefined' && module.exports) {
        module.exports = helper;
    }

    if (typeof window !== 'undefined') {
        window.atareaoPodcastPlayer = helper;
    }

    // ---------------------------------------------------------------------
    // Registro del bloque: solo en el editor, nunca en Node
    // ---------------------------------------------------------------------

    if (
        typeof window === 'undefined' ||
        !window.wp ||
        !window.wp.blocks ||
        typeof window.wp.blocks.registerBlockType !== 'function'
    ) {
        return;
    }

    registerBlock(window.wp);

    /**
     * Declara el bloque en el editor. Los valores de `attributes` repiten el
     * `block.json` (fuente de verdad): se mantienen aquí para que el script
     * siga funcionando si el bootstrap de metadatos del servidor no llega.
     *
     * @param {object} wp Objeto `window.wp` ya disponible.
     */
    function registerBlock(wp) {
        var registerBlockType = wp.blocks.registerBlockType;
        var el = wp.element.createElement;
        var Fragment = wp.element.Fragment;
        var useMemo = wp.element.useMemo;
        var __ = wp.i18n.__;

        var blockEditor = wp.blockEditor;
        var useBlockProps = blockEditor.useBlockProps;
        var InspectorControls = blockEditor.InspectorControls;

        var components = wp.components;
        var PanelBody = components.PanelBody;
        var Placeholder = components.Placeholder;
        var SelectControl = components.SelectControl;
        var TextControl = components.TextControl;
        var ToggleControl = components.ToggleControl;

        var useSelect = wp.data.useSelect;

        var TEXTDOMAIN = 'atareao-functionality';

        // Referencias constantes: `useSelect` compara resultados y `createSelector`
        // de `core-data` memoiza por argumentos, así que el array no debe recrearse.
        var POST_QUERY = { per_page: 100, status: 'publish' };
        var RESOLUTION_ARGS = ['getEntityRecords', ['postType', CPT, POST_QUERY]];

        var THEME_OPTIONS = [
            { label: __('Automático (según el tema del sitio)', TEXTDOMAIN), value: 'auto' },
            { label: __('Claro', TEXTDOMAIN), value: 'light' },
            { label: __('Oscuro', TEXTDOMAIN), value: 'dark' }
        ];

        /** `select('core')` protegido: un editor no estándar no debe romper el bloque. */
        function coreSelect(select) {
            try {
                return select('core');
            } catch (error) {
                return null;
            }
        }

        registerBlockType(BLOCK_NAME, {
            attributes: {
                postId: { type: 'number', default: 0 },
                episodeId: { type: 'number', default: 0 },
                autoPlay: { type: 'boolean', default: false },
                showDownload: { type: 'boolean', default: true },
                theme: { type: 'string', enum: ['light', 'dark', 'auto'], default: 'auto' }
            },

            edit: function (props) {
                var attributes = props.attributes;
                var setAttributes = props.setAttributes;

                var episodeId = parseEpisodeId(attributes.episodeId);
                var theme = normalizeTheme(attributes.theme);

                // Tres suscripciones a primitivas / referencias estables.
                var available = useSelect(function (select) {
                    return hasEntityRecords(coreSelect(select));
                }, []);

                var records = useSelect(function (select) {
                    var core = coreSelect(select);
                    return hasEntityRecords(core)
                        ? core.getEntityRecords('postType', CPT, POST_QUERY) || EMPTY_RECORDS
                        : EMPTY_RECORDS;
                }, []);

                var loading = useSelect(function (select) {
                    var core = coreSelect(select);

                    if (!hasEntityRecords(core) || typeof core.hasFinishedResolution !== 'function') {
                        return false;
                    }

                    return !core.hasFinishedResolution(RESOLUTION_ARGS[0], RESOLUTION_ARGS[1]);
                }, []);

                var options = useMemo(function () {
                    return episodeOptions(records);
                }, [records]);

                var selectedTitle = useMemo(function () {
                    return episodeTitleFor(records, episodeId);
                }, [records, episodeId]);

                var blockProps = useBlockProps({
                    className: 'atareao-podcast-player-preview'
                });

                // `SelectControl` con el id actual aunque no esté entre los 100
                // primeros: evita un desplegable en blanco.
                var selectOptions = [{ label: __('— Sin episodio —', TEXTDOMAIN), value: '0' }].concat(options);

                if (episodeId !== 0) {
                    var listed = options.some(function (option) {
                        return option.value === episodeId;
                    });

                    if (!listed) {
                        selectOptions.push({ label: '#' + episodeId, value: episodeId });
                    }
                }

                var episodeControl = available
                    ? el(SelectControl, {
                          label: __('Episodio del podcast', TEXTDOMAIN),
                          value: String(episodeId),
                          options: selectOptions,
                          onChange: function (value) {
                              setAttributes({ episodeId: parseEpisodeId(value) });
                          },
                          help: loading
                              ? __('Cargando episodios…', TEXTDOMAIN)
                              : __('Lista limitada a los 100 episodios más recientes.', TEXTDOMAIN)
                      })
                    : el(TextControl, {
                          label: __('ID del episodio', TEXTDOMAIN),
                          type: 'number',
                          min: 1,
                          value: episodeId === 0 ? '' : String(episodeId),
                          onChange: function (value) {
                              setAttributes({ episodeId: parseEpisodeId(value) });
                          },
                          help: __(
                              'La lista de episodios no está disponible en este editor; escribe el ID del episodio.',
                              TEXTDOMAIN
                          )
                      });

                var inspector = el(
                    InspectorControls,
                    null,
                    el(
                        PanelBody,
                        { title: __('Episodio', TEXTDOMAIN), initialOpen: true },
                        episodeControl
                    ),
                    el(
                        PanelBody,
                        { title: __('Reproducción', TEXTDOMAIN), initialOpen: false },
                        el(ToggleControl, {
                            label: __('Reproducir automáticamente', TEXTDOMAIN),
                            help: __(
                                'Los navegadores pueden bloquear la reproducción automática sin interacción del visitante.',
                                TEXTDOMAIN
                            ),
                            checked: attributes.autoPlay === true,
                            onChange: function (value) {
                                setAttributes({ autoPlay: value === true });
                            }
                        }),
                        el(ToggleControl, {
                            label: __('Mostrar enlace de descarga', TEXTDOMAIN),
                            help: __('Solo aparece si el episodio declara una URL de descarga.', TEXTDOMAIN),
                            checked: attributes.showDownload !== false,
                            onChange: function (value) {
                                setAttributes({ showDownload: value === true });
                            }
                        }),
                        el(SelectControl, {
                            label: __('Tema del reproductor', TEXTDOMAIN),
                            value: theme,
                            options: THEME_OPTIONS,
                            onChange: function (value) {
                                setAttributes({ theme: normalizeTheme(value) });
                            }
                        })
                    )
                );

                var status;

                if (episodeId === 0) {
                    status = __(
                        'Sin episodio seleccionado: el frontend mostrará el aviso de que no hay audio.',
                        TEXTDOMAIN
                    );
                } else if (selectedTitle !== '') {
                    status = __('Episodio seleccionado:', TEXTDOMAIN) + ' ' + selectedTitle + ' (#' + episodeId + ')';
                } else {
                    status = __('Episodio seleccionado:', TEXTDOMAIN) + ' #' + episodeId;
                }

                var hints = [];

                if (!available) {
                    hints.push(
                        el(
                            'p',
                            { key: 'store', className: 'atareao-podcast-player-preview__hint' },
                            __(
                                'La lista de episodios no está disponible aquí; usa el campo numérico del inspector.',
                                TEXTDOMAIN
                            )
                        )
                    );
                }

                hints.push(
                    el(
                        'p',
                        { key: 'ssr', className: 'atareao-podcast-player-preview__hint' },
                        __(
                            'El reproductor de audio se renderiza en el frontend (SSR): el sitio no carga JavaScript.',
                            TEXTDOMAIN
                        )
                    )
                );

                return el(
                    Fragment,
                    null,
                    inspector,
                    el(
                        'div',
                        blockProps,
                        el(
                            Placeholder,
                            {
                                icon: 'mic',
                                label: __('Podcast Player', TEXTDOMAIN),
                                instructions: __('Configura el episodio en el inspector.', TEXTDOMAIN)
                            },
                            el('p', { className: 'atareao-podcast-player-preview__status' }, status),
                            hints
                        )
                    )
                );
            },

            // Bloque dinámico: el HTML lo genera el SSR en Rust.
            save: function () {
                return null;
            }
        });
    }
})(typeof globalThis !== 'undefined' ? globalThis : this);
