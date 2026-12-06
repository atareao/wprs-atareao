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

    /** Meses abreviados en inglés, como los emite `Intl` con locale `en-US`. */
    var MONTH_NAMES = [
        'Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun',
        'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'
    ];

    /** Días de la semana, solo para el fallback UTC sin `Intl`. */
    var DAY_NAMES = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];

    /** `GMT+05:45` → signo, horas y minutos (regex fuera del bucle de `Intl`). */
    var OFFSET_RE = /([+-])(\d{2}):(\d{2})$/;

    /**
     * Literal decimal admitido por `str::parse::<f64>()`: hex, `Infinity`,
     * `NaN` y texto suelto quedan fuera, igual que en Rust.
     */
    var DECIMAL_RE = /^[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?$/;

    /**
     * Escalera de unidades relativas: cada escalón se evalúa solo si el
     * anterior no se cumplió (umbrales excluyentes y monótonos).
     * `size` es el divisor entero de la Δ en segundos.
     */
    var UNITS = [
        { limit: 60, size: 1, singular: 'segundo', plural: 'segundos' },
        { limit: 3600, size: 60, singular: 'minuto', plural: 'minutos' },
        { limit: 86400, size: 3600, singular: 'hora', plural: 'horas' },
        { limit: 2592000, size: 86400, singular: 'día', plural: 'días' },
        { limit: 31536000, size: 2592000, singular: 'mes', plural: 'meses' },
        { limit: Infinity, size: 31536000, singular: 'año', plural: 'años' }
    ];

    /** Truncamiento hacia cero sin depender de `Math.trunc`. */
    function truncate(value) {
        return value < 0 ? Math.ceil(value) : Math.floor(value);
    }

    /** Rellena con ceros a la izquierda hasta `width`. */
    function pad(value, width) {
        var text = String(value);
        while (text.length < width) {
            text = '0' + text;
        }
        return text;
    }

    /** Año ISO con al menos cuatro dígitos, conservando el signo (`-0001`). */
    function formatYear(value) {
        var year = Number(value);
        var text = pad(Math.abs(year), 4);
        return year < 0 ? '-' + text : text;
    }

    /**
     * Texto relativo determinista.
     * @param {number} nowUnix
     * @param {number} tsUnix
     * @returns {string}
     */
    function humanize(nowUnix, tsUnix) {
        var now = toUnix(nowUnix);
        var ts = toUnix(tsUnix);
        var delta = now - ts;
        var abs = delta < 0 ? -delta : delta;

        // Banda estricta: por debajo de 45 s es siempre `ahora mismo`, sin
        // excepciones. De 45 a 59 s ya cae en el escalón de segundos con N = Δ.
        if (abs < 45) {
            return 'ahora mismo';
        }

        var unit = UNITS[UNITS.length - 1];
        for (var i = 0; i < UNITS.length; i += 1) {
            if (abs < UNITS[i].limit) {
                unit = UNITS[i];
                break;
            }
        }

        var count = truncate(abs / unit.size);
        if (count < 1) {
            count = 1;
        }

        var label = count === 1 ? unit.singular : unit.plural;
        var prefix = delta < 0 ? 'dentro de ' : 'hace ';
        return prefix + count + ' ' + label;
    }

    /**
     * Zona IANA validada; cualquier valor vacío o no reconocido cae a `UTC`.
     * @param {unknown} timezone
     * @returns {string}
     */
    function resolveTimeZone(timezone) {
        if (typeof timezone !== 'string' || timezone === '') {
            return 'UTC';
        }
        try {
            new Intl.DateTimeFormat('en-US', { timeZone: timezone });
            return timezone;
        } catch (e) {
            return 'UTC';
        }
    }

    /**
     * Componentes de fecha/hora en la zona pedida, como cadenas ya rellenadas.
     * Si `Intl` no puede representarlos, degrada a UTC con `Date`.
     * @param {number} tsUnix
     * @param {unknown} timezone
     * @returns {{ timeZone: string, year: string, month: string, day: string, hour: string, minute: string, second: string, weekday: string }}
     */
    function zonedParts(tsUnix, timezone) {
        var timeZone = resolveTimeZone(timezone);
        var date = new Date(tsUnix * 1000);
        var found = null;

        try {
            var raw = new Intl.DateTimeFormat('en-US', {
                timeZone: timeZone,
                hourCycle: 'h23',
                year: 'numeric',
                month: '2-digit',
                day: '2-digit',
                hour: '2-digit',
                minute: '2-digit',
                second: '2-digit',
                weekday: 'short'
            }).formatToParts(date);

            found = {};
            for (var i = 0; i < raw.length; i += 1) {
                if (raw[i].type !== 'literal') {
                    found[raw[i].type] = raw[i].value;
                }
            }
        } catch (e) {
            found = null;
        }

        if (!found || !found.year || !found.month || !found.day ||
            !found.hour || !found.minute || !found.second || !found.weekday) {
            timeZone = 'UTC';
            found = {
                year: String(date.getUTCFullYear()),
                month: pad(date.getUTCMonth() + 1, 2),
                day: pad(date.getUTCDate(), 2),
                hour: pad(date.getUTCHours(), 2),
                minute: pad(date.getUTCMinutes(), 2),
                second: pad(date.getUTCSeconds(), 2),
                weekday: DAY_NAMES[date.getUTCDay()]
            };
        }

        // Algunos motores emiten "24" a medianoche pese a `hourCycle: h23`.
        // No basta con forzar "00": el día (y el día de la semana) irían un
        // paso por detrás, así que se rueda el día sobre los componentes ya
        // normalizados, en UTC para no volver a leer la zona.
        var roll = {
            year: formatYear(found.year),
            month: pad(found.month, 2),
            day: pad(found.day, 2),
            hour: pad(found.hour, 2),
            weekday: found.weekday
        };

        if (Number(found.hour) >= 24) {
            var rolled = new Date(0);
            rolled.setUTCFullYear(
                Number(found.year),
                Number(found.month) - 1,
                Number(found.day) + 1
            );
            roll = {
                year: formatYear(rolled.getUTCFullYear()),
                month: pad(rolled.getUTCMonth() + 1, 2),
                day: pad(rolled.getUTCDate(), 2),
                hour: '00',
                weekday: DAY_NAMES[rolled.getUTCDay()]
            };
        }

        return {
            timeZone: timeZone,
            year: roll.year,
            month: roll.month,
            day: roll.day,
            hour: roll.hour,
            minute: pad(found.minute, 2),
            second: pad(found.second, 2),
            weekday: roll.weekday
        };
    }

    /**
     * Offset de la zona como `+HH:MM` / `-HH:MM`, o `''` cuando es UTC.
     *
     * Primero pregunta a `Intl` (`timeZoneName: "longOffset"`, que devuelve
     * `GMT+01:00`, o `GMT` en UTC). En motores sin ese soporte calcula el delta
     * entre los componentes locales leídos como UTC y el instante real; así no
     * hay tabla de zonas ni dependencias.
     * @param {{ timeZone: string, year: string, month: string, day: string, hour: string, minute: string, second: string }} parts
     * @param {number} tsUnix
     * @returns {string}
     */
    function offsetLabel(parts, tsUnix) {
        var date = new Date(tsUnix * 1000);

        try {
            var raw = new Intl.DateTimeFormat('en-US', {
                timeZone: parts.timeZone,
                timeZoneName: 'longOffset'
            }).formatToParts(date);

            for (var i = 0; i < raw.length; i += 1) {
                if (raw[i].type !== 'timeZoneName') {
                    continue;
                }
                var name = raw[i].value;
                if (name === 'GMT' || name === 'UTC') {
                    return '';
                }
                var match = OFFSET_RE.exec(name);
                if (match) {
                    // `+00:00` (UTC con algunas versiones de ICU) equivale a `GMT`.
                    var hours = Number(match[2]) + Number(match[3]) / 60;
                    return hours === 0 ? '' : match[1] + match[2] + ':' + match[3];
                }
                break;
            }
        } catch (e) {
            // Sin `longOffset`: seguimos con el cálculo por delta.
        }

        var shifted = new Date(0);
        shifted.setUTCFullYear(
            Number(parts.year),
            Number(parts.month) - 1,
            Number(parts.day)
        );
        shifted.setUTCHours(
            Number(parts.hour),
            Number(parts.minute),
            Number(parts.second),
            0
        );

        var offsetSeconds = Math.round((shifted.getTime() / 1000 - tsUnix) / 60) * 60;
        if (offsetSeconds === 0) {
            return '';
        }

        var sign = offsetSeconds < 0 ? '-' : '+';
        var absolute = offsetSeconds < 0 ? -offsetSeconds : offsetSeconds;
        return sign + pad(Math.floor(absolute / 3600), 2) + ':' +
            pad(Math.floor((absolute % 3600) / 60), 2);
    }

    /**
     * ISO 8601 en la zona indicada (fallback UTC).
     * @param {number} tsUnix
     * @param {string} timezone
     * @returns {string}
     */
    function toIso(tsUnix, timezone) {
        var ts = toUnix(tsUnix);
        var parts = zonedParts(ts, timezone);
        var offset = offsetLabel(parts, ts);

        return parts.year + '-' + parts.month + '-' + parts.day + 'T' +
            parts.hour + ':' + parts.minute + ':' + parts.second +
            (offset === '' ? 'Z' : offset);
    }

    /**
     * RFC 2822 en la zona indicada (fallback UTC).
     * @param {number} tsUnix
     * @param {string} timezone
     * @returns {string}
     */
    function toRfc2822(tsUnix, timezone) {
        var ts = toUnix(tsUnix);
        var parts = zonedParts(ts, timezone);
        var offset = offsetLabel(parts, ts);
        var month = MONTH_NAMES[Number(parts.month) - 1] || parts.month;

        return parts.weekday + ', ' + parts.day + ' ' + month + ' ' + parts.year + ' ' +
            parts.hour + ':' + parts.minute + ':' + parts.second + ' ' +
            (offset === '' ? '+0000' : offset.replace(':', ''));
    }

    /**
     * Entero Unix truncado hacia cero; basura → 0.
     *
     * Mismo contrato que `str::parse::<f64>()` en Rust: solo literales
     * decimales (`^[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?$`) sobreviven al
     * `trim()`. Hex (`0x10`), `Infinity`, `NaN` y `"123abc"` → 0. `-0` se
     * normaliza a `0`.
     * @param {unknown} value
     * @returns {number}
     */
    function toUnix(value) {
        if (typeof value !== 'number' && typeof value !== 'string') {
            return 0;
        }

        var number;
        if (typeof value === 'string') {
            var text = value.trim();
            if (!DECIMAL_RE.test(text)) {
                return 0;
            }
            number = Number(text);
        } else {
            number = value;
        }

        if (!Number.isFinite(number)) {
            return 0;
        }

        var truncated = truncate(number);
        return truncated === 0 ? 0 : truncated;
    }

    /**
     * Las cuatro representaciones más la fila principal.
     * Nunca lanza: cada representación degrada a su valor seguro.
     * @param {unknown} tsUnix
     * @param {string} timezone
     * @param {number} [nowUnix]
     * @param {string} [format]
     * @returns {{ unix: number, iso: string, rfc2822: string, human: string, primary: string }}
     */
    function formatAll(tsUnix, timezone, nowUnix, format) {
        var ts = toUnix(tsUnix);
        var now = (nowUnix === undefined || nowUnix === null)
            ? Math.floor(Date.now() / 1000)
            : toUnix(nowUnix);
        var primary = VALID_FORMATS.indexOf(format) >= 0 ? format : 'human';

        var iso = '1970-01-01T00:00:00Z';
        var rfc2822 = 'Thu, 01 Jan 1970 00:00:00 +0000';
        var human = 'ahora mismo';

        try {
            iso = toIso(ts, timezone);
        } catch (e) {
            iso = '1970-01-01T00:00:00Z';
        }

        try {
            rfc2822 = toRfc2822(ts, timezone);
        } catch (e) {
            rfc2822 = 'Thu, 01 Jan 1970 00:00:00 +0000';
        }

        try {
            human = humanize(now, ts);
        } catch (e) {
            human = 'ahora mismo';
        }

        return {
            unix: ts,
            iso: iso,
            rfc2822: rfc2822,
            human: human,
            primary: primary
        };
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
