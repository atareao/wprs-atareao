/**
 * Bloque Crontab Helper — editor (sin build, globals `wp.*`).
 *
 * Bloque dinámico: `save` devuelve `null` y el HTML lo genera el servidor
 * (el SSR pinta la expresión). Este script declara atributos, inspector y una
 * vista previa local con `window.atareaoCron` (descripción + próximas N).
 *
 * Cálculo en la zona horaria del navegador (D3): el atributo `timezone` es
 * informativo y se muestra como referencia; no se usa para convertir fechas.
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
    var Placeholder = components.Placeholder;

    // `NumberControl` es estable en WP reciente; en versiones antiguas solo
    // existe con prefijo experimental. Fallback final: TextControl numérico.
    var NumberControl = components.NumberControl ||
        components.__experimentalNumberControl ||
        null;

    var TEXTDOMAIN = 'atareao-functionality';

    var ATTRIBUTES = {
        expression: { type: 'string', default: '* * * * *' },
        timezone: { type: 'string', default: 'UTC' },
        showNextRuns: { type: 'number', default: 5 },
        locale: { type: 'string', default: 'es' }
    };

    var LOCALE_OPTIONS = [
        { label: 'Español', value: 'es' },
        { label: 'English', value: 'en' },
        { label: 'Français', value: 'fr' },
        { label: 'Deutsch', value: 'de' },
        { label: 'Português', value: 'pt' },
        { label: 'Italiano', value: 'it' }
    ];

    var INTL_LOCALES = {
        es: 'es-ES',
        en: 'en-GB',
        fr: 'fr-FR',
        de: 'de-DE',
        pt: 'pt-PT',
        it: 'it-IT'
    };

    var EMPTY_TEXT = {
        es: 'Sin próximas ejecuciones en los próximos 366 días.',
        en: 'No upcoming runs within the next 366 days.',
        fr: 'Aucune exécution dans les 366 prochains jours.',
        de: 'Keine Ausführungen in den nächsten 366 Tagen.',
        pt: 'Sem execuções nos próximos 366 dias.',
        it: 'Nessuna esecuzione nei prossimi 366 giorni.'
    };

    /**
     * ¿`map` tiene `key` como propiedad propia? Evita heredar claves como
     * `constructor` o `toString` si `locale` llega corrupto desde los atributos.
     * @param {Record<string, string>} map
     * @param {string} key
     * @returns {boolean}
     */
    function own(map, key) {
        return Object.prototype.hasOwnProperty.call(map, key);
    }

    /** Texto traducido de `EMPTY_TEXT` con fallback al español. */
    function emptyText(locale) {
        return own(EMPTY_TEXT, locale) ? EMPTY_TEXT[locale] : EMPTY_TEXT.es;
    }

    /** Fecha legible en el locale, con fallback silencioso. */
    function formatDate(date, locale) {
        var intlLocale = own(INTL_LOCALES, locale) ? INTL_LOCALES[locale] : 'es-ES';
        try {
            return new Intl.DateTimeFormat(intlLocale, {
                weekday: 'short',
                day: '2-digit',
                month: 'short',
                year: 'numeric',
                hour: '2-digit',
                minute: '2-digit',
                hour12: false
            }).format(date);
        } catch (e) {
            return date.toISOString();
        }
    }

    /** Entero acotado a [min, max]; `fallback` si no es numérico. */
    function clampInt(value, min, max, fallback) {
        var parsed = typeof value === 'number' ? value : parseInt(value, 10);
        if (!isFinite(parsed)) {
            return fallback;
        }
        return Math.min(max, Math.max(min, Math.floor(parsed)));
    }

    /** `window.atareaoCron` o `null` si el asset no se ha cargado. */
    function cronApi() {
        var api = window.atareaoCron;
        if (!api || typeof api.parse !== 'function' || typeof api.nextRuns !== 'function') {
            return null;
        }
        return api;
    }

    /** Estado derivado del bloque: validez, descripción y próximas fechas. */
    function evaluate(expression, locale, count) {
        var api = cronApi();
        if (!api) {
            return { valid: true, error: '', description: expression, runs: [] };
        }

        var parsed;
        try {
            parsed = api.parse(expression);
        } catch (e) {
            parsed = { valid: false, error: __('No se pudo interpretar la expresión cron.', TEXTDOMAIN) };
        }

        if (!parsed || parsed.valid !== true) {
            return {
                valid: false,
                error: (parsed && parsed.error) || __('Expresión cron inválida.', TEXTDOMAIN),
                description: '',
                runs: []
            };
        }

        var description = expression;
        try {
            description = typeof api.describe === 'function'
                ? api.describe(expression, locale)
                : expression;
        } catch (e) {
            description = expression;
        }

        var runs = [];
        try {
            runs = api.nextRuns(expression, count, new Date()) || [];
        } catch (e) {
            runs = [];
        }

        return { valid: true, error: '', description: description, runs: runs };
    }

    /** Campo numérico con soporte para NumberControl y fallback TextControl. */
    function renderNumberField(props) {
        if (NumberControl) {
            return el(NumberControl, props);
        }
        return el(TextControl, {
            label: props.label,
            help: props.help,
            type: 'number',
            min: props.min,
            max: props.max,
            value: String(props.value),
            onChange: function (value) {
                props.onChange(value);
            }
        });
    }

    registerBlockType('atareao/crontab-helper', {
        apiVersion: 3,
        title: __('Crontab Helper', TEXTDOMAIN),
        category: 'tools',
        icon: 'clock',
        attributes: ATTRIBUTES,

        edit: function (props) {
            var attributes = props.attributes;
            var setAttributes = props.setAttributes;

            var expression = typeof attributes.expression === 'string' && attributes.expression !== ''
                ? attributes.expression
                : '* * * * *';
            var timezone = attributes.timezone || 'UTC';
            var locale = attributes.locale || 'es';
            var count = clampInt(attributes.showNextRuns, 1, 50, 5);

            // Memoizado: teclear en `timezone` (atributo informativo) no debe
            // recalcular descripción ni próximas ejecuciones. `useMemo` va
            // antes de cualquier early-return para no romper el orden de hooks.
            var state = useMemo(function () {
                return evaluate(expression, locale, count);
            }, [expression, locale, count]);

            var blockProps = useBlockProps({
                className: 'atareao-crontab-helper-editor' +
                    (state.valid ? '' : ' atareao-crontab-helper-editor--error')
            });

            var inspector = el(
                InspectorControls,
                {},
                el(
                    PanelBody,
                    { title: __('Expresión cron', TEXTDOMAIN), initialOpen: true },
                    el(TextControl, {
                        label: __('Expresión', TEXTDOMAIN),
                        value: attributes.expression,
                        placeholder: '* * * * *',
                        help: __(
                            'Cinco campos: minuto hora día-mes mes día-semana. Admite *, listas, rangos, pasos y nombres (MON, JAN).',
                            TEXTDOMAIN
                        ),
                        className: 'atareao-crontab-helper-expression-input',
                        onChange: function (value) {
                            setAttributes({ expression: value });
                        }
                    }),
                    renderNumberField({
                        label: __('Próximas ejecuciones', TEXTDOMAIN),
                        help: __(
                            'Cuántas fechas mostrar (1-50). Se listan hasta N ejecuciones dentro de los próximos ~366 días; una expresión muy dispersa puede devolver menos.',
                            TEXTDOMAIN
                        ),
                        min: 1,
                        max: 50,
                        value: count,
                        onChange: function (value) {
                            setAttributes({ showNextRuns: clampInt(value, 1, 50, 5) });
                        }
                    }),
                    el(SelectControl, {
                        label: __('Idioma de la descripción', TEXTDOMAIN),
                        value: locale,
                        options: LOCALE_OPTIONS,
                        onChange: function (value) {
                            setAttributes({ locale: value || 'es' });
                        }
                    }),
                    el(TextControl, {
                        label: __('Zona horaria (referencia)', TEXTDOMAIN),
                        value: attributes.timezone,
                        placeholder: 'UTC',
                        help: __(
                            'Informativa. Las próximas ejecuciones se calculan con la zona horaria del navegador.',
                            TEXTDOMAIN
                        ),
                        onChange: function (value) {
                            setAttributes({ timezone: value });
                        }
                    })
                )
            );

            var preview = null;
            if (state.valid) {
                var items = state.runs.length > 0
                    ? state.runs.map(function (date, index) {
                        return el(
                            'li',
                            { key: 'run-' + index, className: 'atareao-crontab-helper-next-run' },
                            formatDate(date, locale)
                        );
                    })
                    : [el(
                        'li',
                        { key: 'empty', className: 'atareao-crontab-helper-next-runs-empty' },
                        emptyText(locale)
                    )];

                preview = el(
                    'div',
                    { className: 'atareao-crontab-helper-preview' },
                    el(
                        'code',
                        { className: 'atareao-crontab-helper-expression' },
                        expression
                    ),
                    el(
                        'p',
                        { className: 'atareao-crontab-helper-description' },
                        state.description
                    ),
                    el(
                        'ol',
                        { className: 'atareao-crontab-helper-next-runs' },
                        items
                    )
                );
            }

            var body = el(
                'div',
                blockProps,
                inspector,
                state.valid ? preview : el(
                    Notice,
                    {
                        status: 'error',
                        isDismissible: false,
                        className: 'atareao-crontab-helper-notice'
                    },
                    state.error
                ),
                el(
                    'p',
                    { className: 'atareao-crontab-helper-editor-hint' },
                    __('La expresión se publica tal cual; la descripción y las próximas ejecuciones se calculan en el navegador del visitante.', TEXTDOMAIN)
                )
            );

            if (attributes.expression === '') {
                return el(
                    'div',
                    blockProps,
                    inspector,
                    el(
                        Placeholder,
                        {
                            icon: 'clock',
                            label: __('Crontab Helper', TEXTDOMAIN),
                            instructions: __('Escribe una expresión cron para ver su descripción y las próximas ejecuciones.', TEXTDOMAIN)
                        },
                        el(TextControl, {
                            value: attributes.expression,
                            placeholder: '* * * * *',
                            onChange: function (value) {
                                setAttributes({ expression: value });
                            }
                        })
                    )
                );
            }

            return body;
        },

        save: function () {
            return null;
        }
    });
})(window.wp);
