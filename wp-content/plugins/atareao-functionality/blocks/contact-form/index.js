/**
 * Bloque Contact Form — editor (sin build, globals `wp.*`).
 *
 * Bloque dinámico: `save` devuelve `null` y el `<form>` completo lo emite el
 * SSR en Rust (`render_block_atareao/contact-form`), así que el frontend no
 * carga JavaScript. Este único script:
 *
 * 1. Registra el bloque con un inspector mínimo: un `TextControl` por etiqueta
 *    y un `ToggleControl` para `requireSubject`.
 * 2. Pinta una previsualización **no interactiva** del formulario en el lienzo
 *    con los cuatro campos y el botón. Usa EXACTAMENTE las clases del SSR
 *    (`atareao-contact-field`, `atareao-contact-submit`, …) y el wrapper
 *    `.wp-block-atareao-contact-form` en el propio `<form>`, para que editor y
 *    front se vean idénticos (WYSIWYG).
 *
 * Nada de `wp.*` en tiempo de carga: el bloque se registra en cuanto
 * `window.wp.blocks` existe. Como el asset va sin `deps`, el registro se
 * reintenta de forma acotada y nunca falla en silencio.
 */
(function (root) {
    'use strict';

    /** Nombre del bloque; el mismo que declara `block.json`. */
    var BLOCK_NAME = 'atareao/contact-form';

    // ---------------------------------------------------------------------
    // Registro del bloque: solo en el editor, nunca en Node
    // ---------------------------------------------------------------------

    if (typeof window === 'undefined') {
        return;
    }

    registerWhenReady();

    /** `true` cuando `wp.blocks.registerBlockType` ya es utilizable. */
    function wpReady() {
        return !!(
            window.wp &&
            window.wp.blocks &&
            typeof window.wp.blocks.registerBlockType === 'function'
        );
    }

    /**
     * Registra el bloque en cuanto `wp.blocks` está disponible, una sola vez.
     * Presupuesto: intento síncrono y, si el documento sigue cargando, espera
     * a `DOMContentLoaded`; después, hasta 5 reintentos de 50 ms.
     */
    function registerWhenReady() {
        var MAX_RETRIES = 5;
        var RETRY_MS = 50;
        var retries = 0;
        var doc = typeof document !== 'undefined' ? document : null;

        function attempt() {
            if (!wpReady()) {
                return false;
            }
            registerBlock(window.wp);
            return true;
        }

        function retry() {
            if (attempt()) {
                return;
            }

            retries += 1;

            if (retries > MAX_RETRIES) {
                if (window.console && typeof window.console.error === 'function') {
                    window.console.error('[atareao/contact-form] wp.blocks no disponible');
                }
                return;
            }

            window.setTimeout(retry, RETRY_MS);
        }

        if (attempt()) {
            return;
        }

        if (doc && doc.readyState === 'loading') {
            doc.addEventListener('DOMContentLoaded', retry, { once: true });
            return;
        }

        window.setTimeout(retry, RETRY_MS);
    }

    /**
     * Declara el bloque en el editor.
     *
     * El manifiesto de `block.json` no llega al cliente, así que se repiten
     * aquí, idénticos, los datos que el editor necesita: metadatos visibles,
     * `supports` y `attributes`.
     *
     * @param {object} wp Objeto `window.wp` ya disponible.
     */
    function registerBlock(wp) {
        var registerBlockType = wp.blocks.registerBlockType;
        var el = wp.element.createElement;
        var Fragment = wp.element.Fragment;
        var __ = wp.i18n.__;

        var blockEditor = wp.blockEditor;
        var useBlockProps = blockEditor.useBlockProps;
        var InspectorControls = blockEditor.InspectorControls;

        var components = wp.components;
        var PanelBody = components.PanelBody;
        var TextControl = components.TextControl;
        var ToggleControl = components.ToggleControl;

        var TEXTDOMAIN = 'atareao-functionality';

        /**
         * Etiqueta efectiva de un campo: usa el atributo si es una cadena no
         * vacía y cae al `default` de `block.json` si no. Mantiene la vista del
         * editor alineada con el render SSR.
         *
         * @param {unknown} value Valor del atributo.
         * @param {string} fallback Texto por defecto.
         * @returns {string}
         */
        function label(value, fallback) {
            return typeof value === 'string' && value.trim() !== '' ? value : fallback;
        }

        /** Previsualización de un campo de texto no editable (mismas clases SSR). */
        function field(id, type, text, autoComplete, required, extra) {
            var inputProps = {
                id: id,
                name: id.replace('atareao-contact-', ''),
                type: type,
                autoComplete: autoComplete,
                readOnly: true,
                required: required,
                'aria-required': required ? 'true' : undefined
            };

            if (extra && typeof extra === 'object') {
                inputProps = Object.assign(inputProps, extra);
            }

            return el(
                'p',
                { key: id, className: 'atareao-contact-field' },
                el('label', { htmlFor: id }, text),
                el('input', inputProps)
            );
        }

        registerBlockType(BLOCK_NAME, {
            // Espejo de `block.json` (el manifiesto no llega al cliente).
            apiVersion: 3,
            title: 'Contact Form',
            category: 'widgets',
            icon: 'email',
            description: __('Formulario de contacto que entrega el mensaje a una sala de Matrix', TEXTDOMAIN),
            keywords: ['contact', 'contacto', 'form', 'matrix'],

            supports: {
                html: false,
                anchor: true,
                align: ['wide', 'full']
            },

            attributes: {
                nameLabel: { type: 'string', default: 'Nombre' },
                emailLabel: { type: 'string', default: 'Correo electrónico' },
                subjectLabel: { type: 'string', default: 'Asunto' },
                messageLabel: { type: 'string', default: 'Mensaje' },
                submitLabel: { type: 'string', default: 'Enviar' },
                requireSubject: { type: 'boolean', default: true }
            },

            edit: function (props) {
                var attributes = props.attributes;
                var setAttributes = props.setAttributes;

                var nameLabel = label(attributes.nameLabel, 'Nombre');
                var emailLabel = label(attributes.emailLabel, 'Correo electrónico');
                var subjectLabel = label(attributes.subjectLabel, 'Asunto');
                var messageLabel = label(attributes.messageLabel, 'Mensaje');
                var submitLabel = label(attributes.submitLabel, 'Enviar');
                var requireSubject = attributes.requireSubject !== false;

                var inspector = el(
                    InspectorControls,
                    null,
                    el(
                        PanelBody,
                        { title: __('Etiquetas', TEXTDOMAIN), initialOpen: true },
                        el(TextControl, {
                            label: __('Nombre', TEXTDOMAIN),
                            value: attributes.nameLabel,
                            onChange: function (value) {
                                setAttributes({ nameLabel: value });
                            }
                        }),
                        el(TextControl, {
                            label: __('Correo electrónico', TEXTDOMAIN),
                            value: attributes.emailLabel,
                            onChange: function (value) {
                                setAttributes({ emailLabel: value });
                            }
                        }),
                        el(TextControl, {
                            label: __('Asunto', TEXTDOMAIN),
                            value: attributes.subjectLabel,
                            onChange: function (value) {
                                setAttributes({ subjectLabel: value });
                            }
                        }),
                        el(TextControl, {
                            label: __('Mensaje', TEXTDOMAIN),
                            value: attributes.messageLabel,
                            onChange: function (value) {
                                setAttributes({ messageLabel: value });
                            }
                        }),
                        el(TextControl, {
                            label: __('Botón de envío', TEXTDOMAIN),
                            value: attributes.submitLabel,
                            onChange: function (value) {
                                setAttributes({ submitLabel: value });
                            }
                        })
                    ),
                    el(
                        PanelBody,
                        { title: __('Validación', TEXTDOMAIN), initialOpen: false },
                        el(ToggleControl, {
                            label: __('Asunto obligatorio', TEXTDOMAIN),
                            help: requireSubject
                                ? __('El asunto es obligatorio.', TEXTDOMAIN)
                                : __('El asunto es opcional.', TEXTDOMAIN),
                            checked: requireSubject,
                            onChange: function (value) {
                                setAttributes({ requireSubject: value === true });
                            }
                        })
                    )
                );

                // `useBlockProps` va en el propio `<form>` para que reciba la
                // clase `wp-block-atareao-contact-form`, igual que el SSR.
                var blockProps = useBlockProps({
                    className: 'atareao-contact-form-preview'
                });

                var formProps = Object.assign({}, blockProps, {
                    method: 'post',
                    action: '#atareao-contact-form-preview',
                    onSubmit: function (event) {
                        event.preventDefault();
                    },
                    'aria-label': __('Previsualización del formulario de contacto', TEXTDOMAIN)
                });

                // Previsualización no interactiva pero con el MISMO markup que el
                // SSR: campos `readonly` y botón deshabilitado.
                var form = el(
                    'form',
                    formProps,
                    field('atareao-contact-name', 'text', nameLabel, 'name', true),
                    field('atareao-contact-email', 'email', emailLabel, 'email', true),
                    field('atareao-contact-subject', 'text', subjectLabel, 'off', requireSubject),
                    el(
                        'p',
                        { key: 'atareao-contact-message', className: 'atareao-contact-field' },
                        el('label', { htmlFor: 'atareao-contact-message' }, messageLabel),
                        el('textarea', {
                            id: 'atareao-contact-message',
                            name: 'message',
                            rows: 5,
                            readOnly: true,
                            required: true,
                            'aria-required': 'true'
                        })
                    ),
                    el(
                        'button',
                        {
                            type: 'submit',
                            className: 'atareao-contact-submit',
                            disabled: true
                        },
                        submitLabel
                    )
                );

                return el(Fragment, null, inspector, form);
            },

            // Bloque dinámico: el HTML lo genera el SSR en Rust.
            save: function () {
                return null;
            }
        });
    }
})(typeof globalThis !== 'undefined' ? globalThis : this);
