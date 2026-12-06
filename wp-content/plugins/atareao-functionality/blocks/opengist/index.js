/**
 * Bloque OpenGist — editor (sin build, globals `wp.*`).
 *
 * Bloque dinámico: `save` devuelve `null` y el HTML lo genera el servidor
 * (render_block_atareao/opengist). Este script solo declara los atributos y
 * pinta el inspector y una vista previa informativa en el canvas.
 *
 * Placeholders y aviso de allowlist salen de `window.atareaoOpengistSettings`
 * (site options `atareao_opengist_server`, `atareao_opengist_username`,
 * `atareao_opengist_allowed_hosts`). Si el global no existe, se intenta leer
 * el registro `root/site` de `wp.data` y, en último caso, queda un
 * placeholder neutro. El markup nunca lleva manejadores inline.
 */
(function (wp) {
    'use strict';

    var registerBlockType = wp.blocks.registerBlockType;
    var el = wp.element.createElement;
    var __ = wp.i18n.__;

    var InspectorControls = wp.blockEditor.InspectorControls;
    var useBlockProps = wp.blockEditor.useBlockProps;
    var PanelBody = wp.components.PanelBody;
    var TextControl = wp.components.TextControl;
    var SelectControl = wp.components.SelectControl;
    var Notice = wp.components.Notice;

    var TEXTDOMAIN = 'atareao-functionality';

    /**
     * Opciones del sitio con las que prellenar el inspector.
     * Prioridad: global explícito → `root/site` de wp.data → vacío.
     */
    function readSiteSettings() {
        var settings = window.atareaoOpengistSettings;
        if (settings && typeof settings === 'object') {
            return {
                server: typeof settings.server === 'string' ? settings.server : '',
                username: typeof settings.username === 'string' ? settings.username : '',
                allowedHosts: typeof settings.allowedHosts === 'string' ? settings.allowedHosts : ''
            };
        }

        var wpData = wp.data;
        // Lectura puntual (no hook) para no romper las reglas de hooks: esto se
        // invoca desde `edit` y las opciones no son reactivas al bloque.
        if (wpData && typeof wpData.select === 'function') {
            try {
                var core = wpData.select('core');
                var record = core && typeof core.getEntityRecord === 'function'
                    ? core.getEntityRecord('root', 'site')
                    : null;
                if (record && typeof record === 'object') {
                    return {
                        server: typeof record.atareao_opengist_server === 'string' ? record.atareao_opengist_server : '',
                        username: typeof record.atareao_opengist_username === 'string' ? record.atareao_opengist_username : '',
                        allowedHosts: typeof record.atareao_opengist_allowed_hosts === 'string' ? record.atareao_opengist_allowed_hosts : ''
                    };
                }
            } catch (e) {
                /* el editor no expone root/site: seguimos con vacíos */
            }
        }

        return { server: '', username: '', allowedHosts: '' };
    }

    /** Normaliza `host[:puerto]` en minúsculas; cadena vacía si no es URL. */
    function normalizeHost(value) {
        if (!value || typeof value !== 'string') {
            return '';
        }
        var trimmed = value.trim();
        if (trimmed === '') {
            return '';
        }
        try {
            var withScheme = /:\/\//.test(trimmed) ? trimmed : 'https://' + trimmed;
            return new URL(withScheme).host.toLowerCase();
        } catch (e) {
            return '';
        }
    }

    /** Host sin puerto y en minúsculas (para el análisis interno). */
    function hostnameOf(value) {
        if (!value || typeof value !== 'string') {
            return '';
        }
        var trimmed = value.trim();
        if (trimmed === '') {
            return '';
        }
        try {
            var withScheme = /:\/\//.test(trimmed) ? trimmed : 'https://' + trimmed;
            return new URL(withScheme).hostname.toLowerCase().replace(/^\[|\]$/g, '');
        } catch (e) {
            return '';
        }
    }

    /** IPv4 en notación a.b.c.d → entero, o null. */
    function ipv4ToInt(host) {
        var parts = host.split('.');
        if (parts.length !== 4) {
            return null;
        }
        var value = 0;
        for (var i = 0; i < 4; i += 1) {
            if (!/^\d{1,3}$/.test(parts[i])) {
                return null;
            }
            var octet = parseInt(parts[i], 10);
            if (octet > 255) {
                return null;
            }
            value = value * 256 + octet;
        }
        return value;
    }

    /**
     * Réplica deliberadamente conservadora de `is_internal_host` (solo para
     * avisar en el editor; la decisión real la toma el servidor).
     */
    function isInternalHost(value) {
        var host = hostnameOf(value);
        if (host === '') {
            return false;
        }

        if (
            host === 'localhost' ||
            host === '::1' ||
            host === '::' ||
            /\.localhost$/.test(host) ||
            /\.local$/.test(host) ||
            /\.internal$/.test(host)
        ) {
            return true;
        }

        var v4 = ipv4ToInt(host);
        if (v4 !== null) {
            var inRange = function (base, mask) {
                return (v4 & mask) === (base & mask);
            };
            return (
                inRange(ipv4ToInt('0.0.0.0'), ipv4ToInt('255.0.0.0')) ||
                inRange(ipv4ToInt('10.0.0.0'), ipv4ToInt('255.0.0.0')) ||
                inRange(ipv4ToInt('127.0.0.0'), ipv4ToInt('255.0.0.0')) ||
                inRange(ipv4ToInt('169.254.0.0'), ipv4ToInt('255.255.0.0')) ||
                inRange(ipv4ToInt('172.16.0.0'), ipv4ToInt('255.240.0.0')) ||
                inRange(ipv4ToInt('192.168.0.0'), ipv4ToInt('255.255.0.0')) ||
                inRange(ipv4ToInt('100.64.0.0'), ipv4ToInt('255.192.0.0')) ||
                inRange(ipv4ToInt('192.0.2.0'), ipv4ToInt('255.255.255.0')) ||
                inRange(ipv4ToInt('192.0.0.0'), ipv4ToInt('255.255.255.0')) ||
                inRange(ipv4ToInt('198.18.0.0'), ipv4ToInt('255.254.0.0')) ||
                inRange(ipv4ToInt('198.51.100.0'), ipv4ToInt('255.255.255.0')) ||
                inRange(ipv4ToInt('203.0.113.0'), ipv4ToInt('255.255.255.0')) ||
                inRange(ipv4ToInt('224.0.0.0'), ipv4ToInt('240.0.0.0')) ||
                inRange(ipv4ToInt('240.0.0.0'), ipv4ToInt('240.0.0.0')) ||
                inRange(ipv4ToInt('255.255.255.255'), ipv4ToInt('255.255.255.255'))
            );
        }

        if (/^(fc|fd)[0-9a-f]{0,2}:/.test(host) || /^fe[89ab][0-9a-f]:/.test(host)) {
            return true;
        }

        return false;
    }

    /** Lista de hosts permitidos: allowlist + host del servidor por defecto. */
    function allowedHostList(settings) {
        var list = (settings.allowedHosts || '')
            .split(/[\r\n,]+/)
            .map(normalizeHost)
            .filter(function (host) {
                return host !== '';
            });

        var defaultHost = normalizeHost(settings.server);
        if (defaultHost && list.indexOf(defaultHost) === -1) {
            list.push(defaultHost);
        }
        return list;
    }

    var ATTRIBUTES = {
        server: { type: 'string', default: '' },
        username: { type: 'string', default: '' },
        gistId: { type: 'string', default: '' },
        file: { type: 'string', default: '' },
        theme: { type: 'string', enum: ['auto', 'light', 'dark'], default: 'auto' }
    };

    registerBlockType('atareao/opengist', {
        apiVersion: 3,
        title: __('OpenGist', TEXTDOMAIN),
        category: 'embed',
        icon: 'editor-code',
        attributes: ATTRIBUTES,

        edit: function (props) {
            var attributes = props.attributes;
            var setAttributes = props.setAttributes;
            var blockProps = useBlockProps({ className: 'atareao-opengist-editor' });

            var settings = readSiteSettings();
            var defaultServer = settings.server || '';
            var defaultUsername = settings.username || '';

            var currentServer = attributes.server || defaultServer;
            var currentUsername = attributes.username || defaultUsername;
            var currentGistId = attributes.gistId || '';
            var currentFile = attributes.file || '';
            var currentTheme = attributes.theme || 'auto';

            var currentHost = normalizeHost(currentServer);
            var blocked = currentServer !== '' && isInternalHost(currentServer);
            var notListed = currentHost !== '' && allowedHostList(settings).indexOf(currentHost) === -1;

            var hostWarning = null;
            if (blocked) {
                hostWarning = __(
                    'Este servidor es un host interno o reservado: se ignorará y se usará el servidor por defecto.',
                    TEXTDOMAIN
                );
            } else if (notListed) {
                hostWarning = __(
                    'Este servidor no está en la allowlist (atareao_opengist_allowed_hosts): se ignorará en el render.',
                    TEXTDOMAIN
                );
            }

            var themeOptions = [
                { label: __('Auto', TEXTDOMAIN), value: 'auto' },
                { label: __('Claro', TEXTDOMAIN), value: 'light' },
                { label: __('Oscuro', TEXTDOMAIN), value: 'dark' }
            ];

            var previewServer = currentServer || __('servidor por defecto', TEXTDOMAIN);
            var previewUsername = currentUsername || __('usuario por defecto', TEXTDOMAIN);
            var previewGistId = currentGistId || __('(sin ID)', TEXTDOMAIN);
            var previewFile = currentFile || __('(todos los archivos)', TEXTDOMAIN);

            return el(
                'div',
                blockProps,
                el(
                    InspectorControls,
                    {},
                    el(
                        PanelBody,
                        { title: __('Configuración del gist', TEXTDOMAIN), initialOpen: true },
                        el(TextControl, {
                            label: __('Servidor', TEXTDOMAIN),
                            value: attributes.server,
                            placeholder: defaultServer || 'https://gist.atareao.es',
                            help: __('Dirección del servidor OpenGist. Vacío para usar el valor por defecto del sitio.', TEXTDOMAIN),
                            onChange: function (value) {
                                setAttributes({ server: value });
                            }
                        }),
                        el(TextControl, {
                            label: __('Usuario', TEXTDOMAIN),
                            value: attributes.username,
                            placeholder: defaultUsername || 'atareao',
                            help: __('Usuario en OpenGist. Vacío para usar el valor por defecto del sitio.', TEXTDOMAIN),
                            onChange: function (value) {
                                setAttributes({ username: value });
                            }
                        }),
                        el(TextControl, {
                            label: __('ID del gist', TEXTDOMAIN),
                            value: attributes.gistId,
                            placeholder: 'f64d17b337ea4cfb973855af42c2c61d',
                            help: __('Identificador único del gist.', TEXTDOMAIN),
                            onChange: function (value) {
                                setAttributes({ gistId: value });
                            }
                        }),
                        el(TextControl, {
                            label: __('Archivo (opcional)', TEXTDOMAIN),
                            value: attributes.file,
                            placeholder: 'ejemplo.py',
                            help: __('Nombre del archivo a mostrar cuando el gist tiene varios.', TEXTDOMAIN),
                            onChange: function (value) {
                                setAttributes({ file: value });
                            }
                        }),
                        el(SelectControl, {
                            label: __('Tema', TEXTDOMAIN),
                            value: currentTheme,
                            options: themeOptions,
                            onChange: function (value) {
                                setAttributes({ theme: value });
                            }
                        })
                    ),
                    hostWarning
                        ? el(
                            PanelBody,
                            { title: __('Aviso de servidor', TEXTDOMAIN), initialOpen: true },
                            el(Notice, { status: 'warning', isDismissible: false }, hostWarning)
                        )
                        : null
                ),
                el(
                    'div',
                    { className: 'atareao-opengist-editor-preview' },
                    el(
                        'div',
                        { className: 'atareao-opengist-editor-header' },
                        el('span', { className: 'atareao-opengist-editor-dot atareao-opengist-editor-dot-red' }),
                        el('span', { className: 'atareao-opengist-editor-dot atareao-opengist-editor-dot-yellow' }),
                        el('span', { className: 'atareao-opengist-editor-dot atareao-opengist-editor-dot-green' }),
                        el('span', { className: 'atareao-opengist-editor-title' }, __('OpenGist', TEXTDOMAIN))
                    ),
                    el(
                        'div',
                        { className: 'atareao-opengist-editor-body' },
                        el(
                            'p',
                            {},
                            __(
                                'El gist se renderiza en la página publicada (bloque dinámico).',
                                TEXTDOMAIN
                            )
                        ),
                        el(
                            'ul',
                            { className: 'atareao-opengist-editor-meta' },
                            el('li', {}, __('Servidor:', TEXTDOMAIN) + ' ' + previewServer),
                            el('li', {}, __('Usuario:', TEXTDOMAIN) + ' ' + previewUsername),
                            el('li', {}, __('Gist:', TEXTDOMAIN) + ' ' + previewGistId),
                            el('li', {}, __('Archivo:', TEXTDOMAIN) + ' ' + previewFile),
                            el('li', {}, __('Tema:', TEXTDOMAIN) + ' ' + currentTheme)
                        )
                    )
                )
            );
        },

        save: function () {
            return null;
        }
    });
})(window.wp);
