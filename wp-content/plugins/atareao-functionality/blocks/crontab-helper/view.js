/**
 * Bloque Crontab Helper — front.
 *
 * El SSR pinta la expresión; este script calcula en el navegador la
 * descripción natural y las próximas N ejecuciones (zona horaria local, D3).
 * Rellena el DOM con `textContent` (nunca `innerHTML` con datos). Idempotente:
 * cada contenedor se marca con `data-enhanced="1"`. Sin manejadores inline.
 */
(function () {
    'use strict';

    var CONTAINER_SELECTOR = '.atareao-crontab-helper';
    var DESCRIPTION_SELECTOR = '.atareao-crontab-helper-description';
    var LIST_SELECTOR = '.atareao-crontab-helper-next-runs';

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
     * `constructor` o `toString` cuando `locale` viene del HTML.
     * @param {Record<string, string>} map
     * @param {string} key
     * @returns {boolean}
     */
    function own(map, key) {
        return Object.prototype.hasOwnProperty.call(map, key);
    }

    /** Fecha legible en el locale; `toISOString` si Intl falla. */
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

    /** Texto de "sin ejecuciones" en el locale, con fallback al español. */
    function emptyText(locale) {
        return own(EMPTY_TEXT, locale) ? EMPTY_TEXT[locale] : EMPTY_TEXT.es;
    }

    /** Entero [min, max] o `fallback`. */
    function clampInt(value, min, max, fallback) {
        var parsed = parseInt(value, 10);
        if (!isFinite(parsed)) {
            return fallback;
        }
        return Math.min(max, Math.max(min, Math.floor(parsed)));
    }

    /** API de cron o `null` si el asset no se cargó. */
    function cronApi() {
        var api = window.atareaoCron;
        if (!api || typeof api.parse !== 'function' || typeof api.nextRuns !== 'function') {
            return null;
        }
        return api;
    }

    /** Vacía un nodo sin `innerHTML`. */
    function clear(node) {
        while (node.firstChild) {
            node.removeChild(node.firstChild);
        }
    }

    /** Rellena un `.atareao-crontab-helper`. */
    function enhance(root) {
        if (!root || root.getAttribute('data-enhanced') === '1') {
            return;
        }

        var api = cronApi();
        if (!api) {
            return; // deja el markup SSR tal cual
        }

        var expression = root.getAttribute('data-expression') || '';
        var locale = root.getAttribute('data-locale') || 'es';
        var count = clampInt(root.getAttribute('data-show-next-runs'), 1, 50, 5);

        var parsed;
        try {
            parsed = api.parse(expression);
        } catch (e) {
            parsed = { valid: false };
        }

        // Expresión inválida: el SSR ya muestra la expresión, no hay preview.
        if (!parsed || parsed.valid !== true) {
            root.setAttribute('data-enhanced', '1');
            return;
        }

        var descriptionNode = root.querySelector(DESCRIPTION_SELECTOR);
        if (descriptionNode) {
            var description = expression;
            try {
                description = typeof api.describe === 'function'
                    ? api.describe(expression, locale)
                    : expression;
            } catch (e) {
                description = expression;
            }
            descriptionNode.textContent = description;
        }

        var listNode = root.querySelector(LIST_SELECTOR);
        if (listNode) {
            clear(listNode);

            var runs = [];
            try {
                runs = api.nextRuns(expression, count, new Date()) || [];
            } catch (e) {
                runs = [];
            }

            if (runs.length === 0) {
                var emptyItem = document.createElement('li');
                emptyItem.className = 'atareao-crontab-helper-next-runs-empty';
                emptyItem.textContent = emptyText(locale);
                listNode.appendChild(emptyItem);
            } else {
                for (var i = 0; i < runs.length; i += 1) {
                    var item = document.createElement('li');
                    item.className = 'atareao-crontab-helper-next-run';
                    item.textContent = formatDate(runs[i], locale);
                    listNode.appendChild(item);
                }
            }
        }

        root.setAttribute('data-enhanced', '1');
    }

    function init() {
        var roots = document.querySelectorAll(CONTAINER_SELECTOR);
        for (var i = 0; i < roots.length; i += 1) {
            enhance(roots[i]);
        }
    }

    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', init);
    } else {
        init();
    }
})();
