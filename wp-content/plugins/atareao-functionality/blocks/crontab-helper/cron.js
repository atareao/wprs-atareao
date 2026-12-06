/**
 * Bloque Crontab Helper — parser y calculador de expresiones cron (UMD, sin build).
 *
 * Expone `globalThis.atareaoCron = { parse, validate, nextRuns, describe }`.
 * En Node, además `module.exports` para los tests (`node --test cron.test.cjs`).
 *
 * Semántica:
 * - 5 campos: minuto hora día-mes mes día-semana.
 * - `*`, listas `,`, rangos `a-b`, pasos `* / n` y `a-b/n`, nombres de mes
 *   (JAN-DEC) y día (SUN-SAT), insensibles a mayúsculas. dow 0 y 7 = domingo.
 * - DOM/DOW: si ambos están restringidos, casa si cualquiera coincide (OR);
 *   si uno es comodín, manda el otro.
 * - Zona horaria: local del navegador (`Date` local), sin conversiones.
 * - `describe` usa `cronstrue` (i18n, locale `es`) si está cargado; si no,
 *   devuelve la propia expresión. Alias de locale: `pt` → `pt_BR` (el vendor
 *   no trae `pt` y caería al inglés con un `console.warn`).
 */
(function (root) {
    'use strict';

    var FIELD_DEFS = [
        { key: 'minute', label: 'minuto', min: 0, max: 59 },
        { key: 'hour', label: 'hora', min: 0, max: 23 },
        { key: 'dom', label: 'día del mes', min: 1, max: 31 },
        { key: 'month', label: 'mes', min: 1, max: 12, names: 'MONTHS' },
        { key: 'dow', label: 'día de la semana', min: 0, max: 7, names: 'DAYS' }
    ];

    var MONTH_NAMES = {
        JAN: 1, FEB: 2, MAR: 3, APR: 4, MAY: 5, JUN: 6,
        JUL: 7, AUG: 8, SEP: 9, OCT: 10, NOV: 11, DEC: 12
    };

    var DAY_NAMES = {
        SUN: 0, MON: 1, TUE: 2, WED: 3, THU: 4, FRI: 5, SAT: 6
    };

    var MAX_MINUTES = 366 * 24 * 60; // ventana de búsqueda: ~366 días (presupuesto total)

    /**
     * Alias de locale para `cronstrue`: el vendor no trae `pt`, solo
     * `pt_BR` y `pt_PT`. El `<select>` del editor sigue ofreciendo `pt`;
     * aquí se resuelve al vuelo para no caer al inglés con un `console.warn`.
     */
    var LOCALE_ALIASES = { pt: 'pt_BR' };

    /** Nombre (JAN, mon...) → número; null si no es nombre conocido. */
    function nameToNumber(value, names) {
        var table = names === 'MONTHS' ? MONTH_NAMES : DAY_NAMES;
        var upper = value.toUpperCase();
        return Object.prototype.hasOwnProperty.call(table, upper) ? table[upper] : null;
    }

    /** Valor de un token simple: número o nombre de la tabla del campo. */
    function resolveValue(token, def) {
        if (/^\d+$/.test(token)) {
            return parseInt(token, 10);
        }
        if (def.names) {
            return nameToNumber(token, def.names);
        }
        return null;
    }

    /** Error con etiqueta del campo, para mensajes homogéneos. */
    function fieldError(def, token) {
        return 'Campo «' + def.label + '» inválido: "' + token + '" (rango ' +
            def.min + '-' + def.max + ').';
    }

    /**
     * Expande un campo a un Set de valores válidos.
     * Devuelve `{ values: Set }` o `{ error: string }`.
     */
    function expandField(raw, def) {
        var values = new Set();
        var parts = raw.split(',');
        var i;
        var j;

        for (i = 0; i < parts.length; i += 1) {
            var item = parts[i];
            if (item === '') {
                return { error: fieldError(def, raw) };
            }

            var step = 1;
            var body = item;
            var slash = item.indexOf('/');
            if (slash !== -1) {
                body = item.slice(0, slash);
                var stepToken = item.slice(slash + 1);
                if (!/^\d+$/.test(stepToken)) {
                    return { error: fieldError(def, item) };
                }
                step = parseInt(stepToken, 10);
                if (step < 1) {
                    return { error: 'Paso inválido en «' + def.label + '»: "' + item + '" (debe ser ≥ 1).' };
                }
                if (body === '') {
                    return { error: fieldError(def, item) };
                }
            }

            var start;
            var end;
            var dash = body.indexOf('-');

            if (body === '*') {
                start = def.min;
                end = def.max;
            } else if (dash !== -1) {
                var left = body.slice(0, dash);
                var right = body.slice(dash + 1);
                if (left === '' || right === '' || right.indexOf('-') !== -1) {
                    return { error: fieldError(def, item) };
                }
                start = resolveValue(left, def);
                end = resolveValue(right, def);
                if (start === null || end === null) {
                    return { error: fieldError(def, item) };
                }
                if (start < def.min || end > def.max || start > end) {
                    return { error: fieldError(def, item) };
                }
            } else if (slash !== -1) {
                // `a/n` no tiene forma en cron salvo tras `*` o rango.
                return { error: fieldError(def, item) };
            } else {
                start = resolveValue(body, def);
                end = start;
                if (start === null || start < def.min || start > def.max) {
                    return { error: fieldError(def, item) };
                }
            }

            for (j = start; j <= end; j += step) {
                values.add(def.key === 'dow' && j === 7 ? 0 : j);
            }
        }

        if (values.size === 0) {
            return { error: fieldError(def, raw) };
        }
        return { values: values };
    }

    /** Tamaño del dominio lógico del campo (dow: 7 días, 0-6). */
    function domainSize(def) {
        return def.key === 'dow' ? 7 : def.max - def.min + 1;
    }

    /** Compila la expresión. Devuelve el objeto de matching o `{ error }`. */
    function compile(expr) {
        if (typeof expr !== 'string') {
            return { error: 'La expresión cron debe ser una cadena de texto.' };
        }
        var trimmed = expr.trim();
        if (trimmed === '') {
            return { error: 'La expresión cron está vacía.' };
        }

        var fields = trimmed.split(/\s+/);
        if (fields.length !== 5) {
            return {
                error: 'La expresión cron debe tener exactamente 5 campos ' +
                    '(minuto hora día-mes mes día-semana); se encontraron ' +
                    fields.length + '.'
            };
        }

        var expanded = {};
        for (var i = 0; i < FIELD_DEFS.length; i += 1) {
            var def = FIELD_DEFS[i];
            var result = expandField(fields[i], def);
            if (result.error) {
                return { error: result.error };
            }
            expanded[def.key] = result.values;
        }

        return {
            minute: expanded.minute,
            hour: expanded.hour,
            dom: expanded.dom,
            month: expanded.month,
            dow: expanded.dow,
            domRestricted: expanded.dom.size < domainSize(FIELD_DEFS[2]),
            dowRestricted: expanded.dow.size < domainSize(FIELD_DEFS[4])
        };
    }

    /** ¿La fecha (local) casa con la expresión compilada? */
    function matches(compiled, date) {
        if (!compiled.month.has(date.getMonth() + 1)) {
            return false;
        }
        if (!compiled.hour.has(date.getHours())) {
            return false;
        }
        if (!compiled.minute.has(date.getMinutes())) {
            return false;
        }

        var domOk = compiled.dom.has(date.getDate());
        var dowOk = compiled.dow.has(date.getDay());

        if (compiled.domRestricted && compiled.dowRestricted) {
            return domOk || dowOk;
        }
        return domOk && dowOk;
    }

    /**
     * Valida una expresión cron.
     * @param {string} expr
     * @returns {{ valid: true } | { valid: false, error: string }}
     */
    function parse(expr) {
        var compiled = compile(expr);
        if (compiled.error) {
            return { valid: false, error: compiled.error };
        }
        return { valid: true };
    }

    /** @returns {boolean} */
    function validate(expr) {
        return compile(expr).error === undefined;
    }

    /**
     * Próximas ejecuciones (estrictamente posteriores a `fromDate`).
     *
     * Ventana: se buscan como máximo ~366 días (366 * 24 * 60 minutos) desde
     * `fromDate`. Por tanto devuelve **hasta `count`** ejecuciones, no
     * necesariamente `count`: una expresión muy dispersa (p. ej. `0 0 1 1 *`)
     * puede devolver menos —o ninguna, como el 29 de febrero lejano—.
     *
     * @param {string} expr Expresión cron de 5 campos.
     * @param {number} [count=5] Máximo de ejecuciones a devolver.
     * @param {Date} [fromDate=new Date()] Instante de partida.
     * @returns {Date[]} hasta `count` fechas futuras y ordenadas; vacío si la
     *   expresión es inválida o no hay ninguna dentro de la ventana.
     */
    function nextRuns(expr, count, fromDate) {
        var wanted = typeof count === 'number' && isFinite(count) && count > 0
            ? Math.floor(count)
            : 5;

        var compiled = compile(expr);
        if (compiled.error) {
            return [];
        }

        var from = fromDate instanceof Date && !isNaN(fromDate.getTime())
            ? fromDate
            : new Date();

        // Un único Date mutado: evitar miles de instancias intermedias.
        var slot = new Date(from.getTime());
        slot.setSeconds(0, 0);
        slot.setTime(slot.getTime() + 60000); // siguiente minuto completo

        var runs = [];
        var iterations = 0;
        while (runs.length < wanted && iterations < MAX_MINUTES) {
            if (matches(compiled, slot)) {
                runs.push(new Date(slot.getTime()));
            }
            slot.setTime(slot.getTime() + 60000);
            iterations += 1;
        }
        return runs;
    }

    /**
     * Locale efectivo para `cronstrue`: resuelve alias (`pt` → `pt_BR`) y
     * aplica `es` por defecto. No valida contra el vendor: si el locale no
     * existe, `cronstrue` ya cae a inglés por su cuenta.
     * @param {string} [locale]
     * @returns {string}
     */
    function resolveLocale(locale) {
        var value = typeof locale === 'string' && locale !== '' ? locale : 'es';
        return Object.prototype.hasOwnProperty.call(LOCALE_ALIASES, value)
            ? LOCALE_ALIASES[value]
            : value;
    }

    /**
     * Descripción natural de la expresión (`cronstrue`, locale `es`).
     * Fallback: la propia expresión si cronstrue no está disponible.
     * @param {string} expr
     * @param {string} [locale='es']
     * @returns {string}
     */
    function describe(expr, locale) {
        var value = typeof expr === 'string' ? expr : '';
        var cronstrue = root.cronstrue;

        if (value.trim() === '' || !cronstrue || typeof cronstrue.toString !== 'function') {
            return value;
        }

        try {
            var description = cronstrue.toString(value, {
                locale: resolveLocale(locale),
                use24HourTimeFormat: true
            });
            if (typeof description === 'string' && description !== '') {
                return description;
            }
        } catch (e) {
            /* expresión no soportada por cronstrue: fallback */
        }
        return value;
    }

    var api = {
        parse: parse,
        validate: validate,
        nextRuns: nextRuns,
        describe: describe,
        resolveLocale: resolveLocale
    };

    root.atareaoCron = api;
    if (typeof module !== 'undefined' && module.exports) {
        module.exports = api;
    }
})(typeof globalThis !== 'undefined' ? globalThis : window);
