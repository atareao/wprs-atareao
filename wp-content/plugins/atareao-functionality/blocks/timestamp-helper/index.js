/**
 * Bloque Timestamp Helper — editor (sin build, globals `wp.*`).
 *
 * Bloque dinámico: `save` devuelve `null` y el HTML definitivo lo genera el
 * servidor (SSR en Rust). Este script declara atributos, inspector y una vista
 * previa que reutiliza `window.atareaoTimestamp` con el mismo markup que el SSR
 * (`.atareao-timestamp-helper-formats` + `data-primary`), sin `innerHTML`.
 *
 * Los formatos absolutos no dependen del reloj del visitante; el relativo sí,
 * y lo refresca `view.js` en el front.
 */
(function (wp) {
    'use strict';

    var registerBlockType = wp.blocks.registerBlockType;
    var el = wp.element.createElement;
    var useMemo = wp.element.useMemo;
    var __ = wp.i18n.__;

    var blockEditor = wp.blockEditor;
    var InspectorControls = blockEditor.InspectorControls;
    var useBlockProps = blockEditor.useBlockProps;

    var components = wp.components;
    var PanelBody = components.PanelBody;
    var TextControl = components.TextControl;
    var SelectControl = components.SelectControl;
    var Notice = components.Notice;

    // `NumberControl` es estable en WP reciente; en versiones antiguas solo
    // existe con prefijo experimental. Fallback final: TextControl numérico.
    var NumberControl = components.NumberControl ||
        components.__experimentalNumberControl ||
        null;

    var TEXTDOMAIN = 'atareao-functionality';

    // Cotas representables de `chrono`, idénticas a `MIN_TIMESTAMP` y
    // `MAX_TIMESTAMP` en `src/timestamp_helper.rs`: la vista previa satura
    // donde satura el SSR, sin divergencias en los extremos.
    var TS_MIN = -8334601228800;
    var TS_MAX = 8210266876799;

    var ATTRIBUTES = {
        timestamp: { type: 'number', default: 0 },
        format: {
            type: 'string',
            enum: ['iso', 'rfc2822', 'unix', 'human'],
            default: 'human'
        },
        timezone: { type: 'string', default: 'UTC' }
    };

    var FORMAT_OPTIONS = [
        { label: 'ISO 8601', value: 'iso' },
        { label: 'RFC 2822', value: 'rfc2822' },
        { label: 'Unix', value: 'unix' },
        { label: __('Relativo', TEXTDOMAIN), value: 'human' }
    ];

    /** Filas del SSR, en el mismo orden de documento. */
    var ROWS = [
        { slug: 'unix', label: __('Unix', TEXTDOMAIN) },
        { slug: 'iso', label: __('ISO 8601', TEXTDOMAIN) },
        { slug: 'rfc2822', label: __('RFC 2822', TEXTDOMAIN) },
        { slug: 'human', label: __('Relativo', TEXTDOMAIN) }
    ];

    /** `window.atareaoTimestamp` o `null` si el asset no se ha cargado. */
    function timestampApi() {
        var api = window.atareaoTimestamp;
        if (!api || typeof api.formatAll !== 'function') {
            return null;
        }
        return api;
    }

    /**
     * Entero truncado hacia cero y acotado a [min, max]; `fallback` si no es
     * numérico. Mismo criterio que `clamp_timestamp` en Rust.
     */
    function clampInt(value, min, max, fallback) {
        var parsed = typeof value === 'number' ? value : Number(value);
        if (!Number.isFinite(parsed)) {
            return fallback;
        }
        var truncated = parsed < 0 ? Math.ceil(parsed) : Math.floor(parsed);
        return Math.min(max, Math.max(min, truncated));
    }

    /** Formato del bloque o `human` si el atributo viene corrupto. */
    function safeFormat(format) {
        for (var i = 0; i < FORMAT_OPTIONS.length; i += 1) {
            if (FORMAT_OPTIONS[i].value === format) {
                return format;
            }
        }
        return 'human';
    }

    /**
     * Campo numérico con soporte para NumberControl y fallback TextControl.
     * Recibe `min`/`max` reales (`TS_MIN`/`TS_MAX`) para que el propio input
     * acote lo que el usuario teclea.
     */
    function renderNumberField(props) {
        if (NumberControl) {
            return el(NumberControl, props);
        }
        return el(TextControl, {
            label: props.label,
            help: props.help,
            type: 'number',
            step: 1,
            min: props.min,
            max: props.max,
            value: String(props.value),
            onChange: function (value) {
                props.onChange(value);
            }
        });
    }

    /**
     * Valor visible y `datetime` de cada fila (igual que el SSR): el `datetime`
     * siempre es ISO 8601, también en la fila unix, nunca el entero.
     */
    function rowValue(slug, formats) {
        if (slug === 'unix') {
            return { text: String(formats.unix), datetime: formats.iso };
        }
        if (slug === 'iso') {
            return { text: formats.iso, datetime: formats.iso };
        }
        if (slug === 'rfc2822') {
            return { text: formats.rfc2822, datetime: formats.iso };
        }
        return { text: formats.human, datetime: formats.iso };
    }

    registerBlockType('atareao/timestamp-helper', {
        apiVersion: 3,
        title: __('Timestamp Helper', TEXTDOMAIN),
        category: 'tools',
        icon: 'calendar-alt',
        attributes: ATTRIBUTES,
        supports: { html: false },

        edit: function (props) {
            var attributes = props.attributes;
            var setAttributes = props.setAttributes;

            var timestamp = clampInt(
                attributes.timestamp,
                TS_MIN,
                TS_MAX,
                0
            );
            var timezone = typeof attributes.timezone === 'string'
                ? attributes.timezone
                : 'UTC';
            var format = safeFormat(attributes.format);

            // Memoizado: evita recalcular con `Intl` en re-renders que no
            // cambian `timestamp`, `timezone` ni `format` (seleccionar el
            // bloque, abrir paneles). Sí depende de la zona: cada pulsación
            // en el campo recalcula. `useMemo` va antes de cualquier
            // early-return para no romper el orden de hooks.
            var formats = useMemo(function () {
                var api = timestampApi();
                if (!api) {
                    return null;
                }
                try {
                    return api.formatAll(
                        timestamp,
                        timezone,
                        Math.floor(Date.now() / 1000),
                        format
                    );
                } catch (e) {
                    return null;
                }
            }, [timestamp, timezone, format]);

            var blockProps = useBlockProps({
                className: 'atareao-timestamp-helper atareao-timestamp-helper-editor'
            });

            var inspector = el(
                InspectorControls,
                {},
                el(
                    PanelBody,
                    { title: __('Timestamp', TEXTDOMAIN), initialOpen: true },
                    renderNumberField({
                        label: __('Segundos desde la época Unix', TEXTDOMAIN),
                        help: __(
                            'Entero en segundos (puede ser negativo). 0 es 1970-01-01T00:00:00Z.',
                            TEXTDOMAIN
                        ),
                        value: timestamp,
                        min: TS_MIN,
                        max: TS_MAX,
                        step: 1,
                        onChange: function (value) {
                            setAttributes({ timestamp: clampInt(value, TS_MIN, TS_MAX, 0) });
                        }
                    }),
                    el(SelectControl, {
                        label: __('Formato principal', TEXTDOMAIN),
                        value: format,
                        options: FORMAT_OPTIONS,
                        help: __(
                            'Las cuatro representaciones se muestran siempre; esta marca solo la fila principal.',
                            TEXTDOMAIN
                        ),
                        onChange: function (value) {
                            setAttributes({ format: safeFormat(value) });
                        }
                    }),
                    el(TextControl, {
                        label: __('Zona horaria (IANA)', TEXTDOMAIN),
                        value: timezone,
                        placeholder: 'UTC',
                        help: __(
                            'Afecta a ISO 8601 y RFC 2822. Si no es una zona IANA válida se usa UTC.',
                            TEXTDOMAIN
                        ),
                        onChange: function (value) {
                            setAttributes({ timezone: value });
                        }
                    })
                )
            );

            var preview = null;
            if (formats) {
                // `<div>` dentro de `<dl>`: un `<li>` hijo directo de `<dl>`
                // es HTML inválido (Requirement 2 de la spec).
                preview = el(
                    'dl',
                    { className: 'atareao-timestamp-helper-formats' },
                    ROWS.map(function (row) {
                        var value = rowValue(row.slug, formats);
                        var isPrimary = formats.primary === row.slug;
                        return el(
                            'div',
                            {
                                key: 'row-' + row.slug,
                                'data-format': row.slug,
                                'data-primary': isPrimary ? 'true' : undefined,
                                className: isPrimary ? 'atareao-timestamp-helper-primary' : undefined
                            },
                            el('dt', {}, row.label),
                            el(
                                'dd',
                                {},
                                el(
                                    'time',
                                    { dateTime: value.datetime },
                                    value.text
                                )
                            )
                        );
                    })
                );
            } else {
                preview = el(
                    Notice,
                    {
                        status: 'warning',
                        isDismissible: false,
                        className: 'atareao-timestamp-helper-notice'
                    },
                    __('No se pudo cargar el conversor de timestamps.', TEXTDOMAIN)
                );
            }

            return el(
                'div',
                blockProps,
                inspector,
                preview,
                el(
                    'p',
                    { className: 'atareao-timestamp-helper-editor-hint' },
                    __('Los formatos absolutos los fija el servidor; el relativo se recalcula en el navegador del visitante.', TEXTDOMAIN)
                )
            );
        },

        save: function () {
            return null;
        }
    });
})(window.wp);
