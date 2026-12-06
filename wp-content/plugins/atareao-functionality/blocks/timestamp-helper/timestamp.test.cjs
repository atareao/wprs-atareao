/**
 * Tests de `timestamp.js` (conversión de timestamps Unix, humano relativo).
 *
 * Ejecutar con: `node --test wp-content/plugins/atareao-functionality/blocks/timestamp-helper/timestamp.test.cjs`
 * Sin red, sin navegador, sin dependencias.
 */
'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');

const timestamp = require('./timestamp.js');

/** Reloj de referencia de los vectores compartidos Rust/JS: 2027-01-15T08:00:00Z. */
const NOW = 1800000000;

/** Reloj de referencia del SSR: 2026-12-06T00:00:00Z. */
const SSR_NOW = 1796515200;

test('VALID_FORMATS es exacto y en orden', () => {
    assert.deepEqual(timestamp.VALID_FORMATS, ['iso', 'rfc2822', 'unix', 'human']);
});

test('humanize reproduce los vectores compartidos Rust/JS', () => {
    const vectors = [
        [0, 'ahora mismo'],
        [10, 'ahora mismo'],
        [44, 'ahora mismo'],
        [45, 'hace 45 segundos'],
        [59, 'hace 59 segundos'],
        [60, 'hace 1 minuto'],
        [3599, 'hace 59 minutos'],
        [3600, 'hace 1 hora'],
        [86399, 'hace 23 horas'],
        [86400, 'hace 1 día'],
        [2592000, 'hace 1 mes'],
        [31536000, 'hace 1 año'],
        [63072000, 'hace 2 años']
    ];

    for (const [delta, expected] of vectors) {
        assert.equal(
            timestamp.humanize(NOW, NOW - delta),
            expected,
            'Δ=' + delta + ' s'
        );
    }
});

test('humanize agrupa todo lo menor de 45 s en `ahora mismo`', () => {
    assert.equal(timestamp.humanize(NOW, NOW), 'ahora mismo');
    assert.equal(timestamp.humanize(NOW, NOW - 1), 'ahora mismo');
    assert.equal(timestamp.humanize(NOW, NOW - 44), 'ahora mismo');
    assert.equal(timestamp.humanize(NOW, NOW - 45), 'hace 45 segundos');
    assert.equal(timestamp.humanize(NOW, NOW - 59), 'hace 59 segundos');
});

test('humanize describe el futuro con `dentro de`', () => {
    assert.equal(timestamp.humanize(NOW, NOW + 90000), 'dentro de 1 día');
    assert.equal(timestamp.humanize(NOW, NOW + 3600), 'dentro de 1 hora');
});

test('toUnix trunca hacia cero y devuelve enteros', () => {
    assert.equal(timestamp.toUnix(1704067200), 1704067200);
    assert.equal(timestamp.toUnix(-86400.9), -86400);
});

test('toUnix usa `Number` (no `parseFloat`) y normaliza `-0`', () => {
    // Rust: `"123abc".parse::<f64>()` falla → 0; `parseFloat` daría 123.
    assert.equal(timestamp.toUnix('123abc'), 0);
    assert.equal(timestamp.toUnix('  '), 0);
    assert.equal(timestamp.toUnix(' 123 '), 123);
    assert.equal(timestamp.toUnix(Number.POSITIVE_INFINITY), 0);
    assert.equal(timestamp.toUnix(Number.NaN), 0);
    // `-0` no debe filtrarse como `Object.is(-0, 0) === false`.
    assert.ok(Object.is(timestamp.toUnix(-0.4), 0));
    assert.ok(Object.is(timestamp.toUnix('-0.4'), 0));
});

test('toUnix solo acepta literales decimales, igual que `parse::<f64>`', () => {
    // `Number('0x10')` daría 16; `f64::from_str` en Rust lo rechaza → 0.
    assert.equal(timestamp.toUnix('0x10'), 0);
    assert.equal(timestamp.toUnix('Infinity'), 0);
    assert.equal(timestamp.toUnix('-Infinity'), 0);
    assert.equal(timestamp.toUnix('NaN'), 0);
    assert.equal(timestamp.toUnix('1e3'), 1000);
    assert.equal(timestamp.toUnix(' 123 '), 123);
    assert.equal(timestamp.toUnix('.9'), 0);   // `.9` es válido en Rust → trunca a 0
    assert.equal(timestamp.toUnix('1_000'), 0);
    assert.equal(timestamp.toUnix('+1.9'), 1);
});

test('toIso respeta la zona IANA y cae a UTC si es inválida', () => {
    assert.equal(timestamp.toIso(1704067200, 'UTC'), '2024-01-01T00:00:00Z');
    assert.equal(
        timestamp.toIso(1704067200, 'Europe/Madrid'),
        '2024-01-01T01:00:00+01:00'
    );
    assert.equal(timestamp.toIso(1704067200, '<script>'), '2024-01-01T00:00:00Z');
    assert.equal(timestamp.toIso(-86400, 'UTC'), '1969-12-31T00:00:00Z');
});

test('toRfc2822 respeta la zona IANA', () => {
    assert.equal(
        timestamp.toRfc2822(1704067200, 'UTC'),
        'Mon, 01 Jan 2024 00:00:00 +0000'
    );
    assert.equal(
        timestamp.toRfc2822(1704067200, 'Europe/Madrid'),
        'Mon, 01 Jan 2024 01:00:00 +0100'
    );
});

test('los offsets no enteros se emiten con sus minutos (+05:45)', () => {
    // Asia/Kathmandu: UTC+05:45, el caso que rompía un offset en horas.
    assert.equal(
        timestamp.toIso(1704067200, 'Asia/Kathmandu'),
        '2024-01-01T05:45:00+05:45'
    );
    assert.equal(
        timestamp.toRfc2822(1704067200, 'Asia/Kathmandu'),
        'Mon, 01 Jan 2024 05:45:00 +0545'
    );
});

test('los offsets negativos con minutos se emiten con su signo (-03:30)', () => {
    // America/St_Johns en invierno: UTC-03:30.
    assert.equal(
        timestamp.toIso(1704067200, 'America/St_Johns'),
        '2023-12-31T20:30:00-03:30'
    );
    assert.equal(
        timestamp.toRfc2822(1704067200, 'America/St_Johns'),
        'Sun, 31 Dec 2023 20:30:00 -0330'
    );
});

test('sin `longOffset` el offset se calcula por delta y no cambia el ISO', () => {
    const Original = Intl.DateTimeFormat;

    // Simula un motor sin `timeZoneName: "longOffset"`.
    class NoLongOffset extends Original {
        constructor(locale, options) {
            super(locale, options);
            this.__options = options || {};
        }

        formatToParts(date) {
            if (this.__options.timeZoneName === 'longOffset') {
                throw new RangeError('longOffset no soportado');
            }
            return super.formatToParts(date);
        }
    }

    // Invierno (+01:00) y verano (+02:00) de Europe/Madrid.
    const expected = [
        [1704067200, '2024-01-01T01:00:00+01:00'],
        [1720000000, '2024-07-03T11:46:40+02:00']
    ];

    Intl.DateTimeFormat = NoLongOffset;
    try {
        // El monkey-patch es efectivo: el camino `longOffset` ahora lanza.
        assert.throws(
            () => new Intl.DateTimeFormat('en-US', {
                timeZoneName: 'longOffset'
            }).formatToParts(new Date(1704067200 * 1000)),
            RangeError
        );

        for (const [ts, iso] of expected) {
            assert.equal(timestamp.toIso(ts, 'Europe/Madrid'), iso);
            assert.equal(timestamp.toRfc2822(ts, 'Europe/Madrid').slice(-5),
                iso.slice(-6).replace(':', ''));
        }
    } finally {
        Intl.DateTimeFormat = Original;
    }
});

test('formatAll devuelve las cuatro representaciones y la principal', () => {
    assert.deepEqual(timestamp.formatAll(1704067200, 'UTC', SSR_NOW), {
        unix: 1704067200,
        iso: '2024-01-01T00:00:00Z',
        rfc2822: 'Mon, 01 Jan 2024 00:00:00 +0000',
        human: 'hace 2 años',
        primary: 'human'
    });
});

test('formatAll marca como principal el formato pedido', () => {
    assert.equal(
        timestamp.formatAll(1704067200, 'UTC', SSR_NOW, 'iso').primary,
        'iso'
    );
});

test('formatAll no lanza con basura y sanea los valores', () => {
    let result;
    assert.doesNotThrow(() => {
        result = timestamp.formatAll('no-es-numero', '<script>', SSR_NOW);
    });

    assert.equal(result.unix, 0);
    assert.equal(result.iso, '1970-01-01T00:00:00Z');
    assert.match(result.human, /^hace \d+ años$/);
});
