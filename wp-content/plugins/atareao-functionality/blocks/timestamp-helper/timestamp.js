/**
 * Bloque Timestamp Helper — conversión de timestamps Unix (UMD, sin build).
 *
 * Expone `atareaoTimestamp = { humanize, toIso, toRfc2822, toUnix, formatAll, VALID_FORMATS }`.
 * En el navegador se asigna a `window.atareaoTimestamp`; en Node, además
 * `module.exports` para los tests (`node --test timestamp.test.cjs`).
 *
 * Contrato (ver openspec/changes/atareao-timestamp-helper/specs/plugin-blocks/timestamp-helper/spec.md):
 * - `humanize(nowUnix, tsUnix)` → texto relativo en español (mismos vectores que Rust).
 * - `toUnix(value)` → entero truncado hacia cero; basura → 0.
 * - `toIso(tsUnix, timezone)` → ISO 8601 con la zona indicada; zona no IANA → UTC.
 * - `toRfc2822(tsUnix, timezone)` → RFC 2822 con la zona indicada; zona no IANA → UTC.
 * - `formatAll(tsUnix, timezone, nowUnix, format)` → { unix, iso, rfc2822, human, primary }.
 *
 * Sin DOM: se comparte entre editor y frontend.
 */
(function (root) {
    'use strict';

    /** Formatos admitidos, en el orden del enum del manifiesto. */
    var VALID_FORMATS = ['iso', 'rfc2822', 'unix', 'human'];

    /**
     * Texto relativo determinista.
     * @param {number} nowUnix
     * @param {number} tsUnix
     * @returns {string}
     */
    function humanize(nowUnix, tsUnix) {
        void nowUnix;
        void tsUnix;
        throw new Error('RED: not implemented');
    }

    /**
     * ISO 8601 en la zona indicada (fallback UTC).
     * @param {number} tsUnix
     * @param {string} timezone
     * @returns {string}
     */
    function toIso(tsUnix, timezone) {
        void tsUnix;
        void timezone;
        throw new Error('RED: not implemented');
    }

    /**
     * RFC 2822 en la zona indicada (fallback UTC).
     * @param {number} tsUnix
     * @param {string} timezone
     * @returns {string}
     */
    function toRfc2822(tsUnix, timezone) {
        void tsUnix;
        void timezone;
        throw new Error('RED: not implemented');
    }

    /**
     * Entero Unix truncado hacia cero; basura → 0.
     * @param {unknown} value
     * @returns {number}
     */
    function toUnix(value) {
        void value;
        throw new Error('RED: not implemented');
    }

    /**
     * Las cuatro representaciones más la fila principal.
     * @param {unknown} tsUnix
     * @param {string} timezone
     * @param {number} nowUnix
     * @param {string} [format]
     * @returns {{ unix: number, iso: string, rfc2822: string, human: string, primary: string }}
     */
    function formatAll(tsUnix, timezone, nowUnix, format) {
        void tsUnix;
        void timezone;
        void nowUnix;
        void format;
        throw new Error('RED: not implemented');
    }

    var api = {
        humanize: humanize,
        toIso: toIso,
        toRfc2822: toRfc2822,
        toUnix: toUnix,
        formatAll: formatAll,
        VALID_FORMATS: VALID_FORMATS
    };

    if (typeof window !== 'undefined') {
        window.atareaoTimestamp = api;
    } else if (root) {
        root.atareaoTimestamp = api;
    }

    if (typeof module !== 'undefined' && module.exports) {
        module.exports = api;
    }
})(typeof globalThis !== 'undefined' ? globalThis : undefined);
