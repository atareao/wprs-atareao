/**
 * Tests de `cron.js` (parser + próximas ejecuciones + descripción).
 *
 * Ejecutar con: `node --test wp-content/plugins/atareao-functionality/blocks/crontab-helper/cron.test.cjs`
 * Sin red, sin navegador.
 */
'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const here = __dirname;
const cron = require('./cron.js');

/** Date local: 1 ene 2024 00:00:00. */
function localDate(year, month, day, hour, minute) {
    return new Date(year, month - 1, day, hour || 0, minute || 0, 0, 0);
}

const VENDOR_PATH = path.join(here, 'vendor', 'cronstrue-i18n.min.js');

/** En inglés (lo que devuelve cronstrue cuando el locale no existe). */
const ENGLISH_DESCRIPTION = 'At 02:00, Monday through Friday';

/**
 * Locales realmente ofertados en el editor. Se leen de `index.js`
 * (LOCALE_OPTIONS) para que el test falle si alguien añade un idioma nuevo
 * sin comprobar que el vendor lo soporta.
 * @returns {string[]}
 */
function offeredLocales() {
    const source = fs.readFileSync(path.join(here, 'index.js'), 'utf8');
    const start = source.indexOf('var LOCALE_OPTIONS');
    const end = source.indexOf('var INTL_LOCALES');
    assert.ok(start !== -1 && end > start, 'LOCALE_OPTIONS localizable en index.js');
    const block = source.slice(start, end);
    return Array.from(block.matchAll(/value:\s*'([^']+)'/g), (match) => match[1]);
}

/**
 * Ejecuta `cron.describe` con el vendor cargado y devuelve el texto junto al
 * número de `console.warn` emitidos (cronstrue avisa cuando cae a inglés).
 * @param {string} expr
 * @param {string} locale
 * @returns {{ description: string, warnings: number }}
 */
function describeWithVendor(expr, locale) {
    const vendor = require(VENDOR_PATH);
    const previous = globalThis.cronstrue;
    const originalWarn = console.warn;
    let warnings = 0;

    globalThis.cronstrue = vendor;
    console.warn = function () {
        warnings += 1;
    };

    try {
        return { description: cron.describe(expr, locale), warnings: warnings };
    } finally {
        console.warn = originalWarn;
        if (previous === undefined) {
            delete globalThis.cronstrue;
        } else {
            globalThis.cronstrue = previous;
        }
    }
}

const hasVendor = fs.existsSync(VENDOR_PATH);

test('parse acepta una expresión válida con nombres de día', () => {
    const result = cron.parse('0 2 * * MON-FRI');
    assert.equal(result.valid, true);
    assert.equal(result.error, undefined);
    assert.equal(cron.validate('0 2 * * MON-FRI'), true);
});

test('parse rechaza valores fuera de rango', () => {
    const result = cron.parse('99 99 * * *');
    assert.equal(result.valid, false);
    assert.equal(typeof result.error, 'string');
    assert.ok(result.error.length > 0);
    assert.equal(cron.validate('99 99 * * *'), false);
});

test('parse exige exactamente cinco campos', () => {
    assert.equal(cron.parse('* * * *').valid, false);
    assert.equal(cron.parse('* * * * * *').valid, false);
    assert.equal(cron.parse('').valid, false);
    assert.equal(cron.parse('   ').valid, false);
    assert.equal(
        cron.parse('0 0 1 1 0').valid,
        true,
        'cinco campos mínimos con dow 0 es válido'
    );
});

test('parse rechaza rangos invertidos, pasos cero y basura', () => {
    assert.equal(cron.parse('0 0 * * *').valid, true);
    assert.equal(cron.parse('5-1 * * * *').valid, false);
    assert.equal(cron.parse('*/0 * * * *').valid, false);
    assert.equal(cron.parse('a * * * *').valid, false);
    assert.equal(cron.parse('1,,2 * * * *').valid, false);
    assert.equal(cron.parse('0-60 * * * *').valid, false);
    assert.equal(cron.parse('0 24 * * *').valid, false);
    assert.equal(cron.parse('0 0 0 * *').valid, false);
    assert.equal(cron.parse('0 0 * 13 *').valid, false);
    assert.equal(cron.parse('0 0 * * 8').valid, false);
});

test('names: meses y días, mayúsculas y minúsculas', () => {
    assert.equal(cron.parse('0 0 1 JAN *').valid, true);
    assert.equal(cron.parse('0 0 1 jan *').valid, true);
    assert.equal(cron.parse('0 0 * * sun').valid, true);
    assert.equal(cron.parse('0 0 * * SUN-SAT').valid, true);
    assert.equal(cron.parse('0 0 1 FEB-DEC *').valid, true);
    assert.equal(cron.parse('0 0 1 NOTAMONTH *').valid, false);
});

test('nextRuns: */15 produce cuatro ejecuciones por hora', () => {
    const runs = cron.nextRuns('*/15 * * * *', 12, localDate(2024, 1, 1, 0, 0));
    assert.equal(runs.length, 12);

    const perHour = new Map();
    for (const run of runs) {
        const key = run.getHours();
        perHour.set(key, (perHour.get(key) || 0) + 1);
    }
    // 00:15, 00:30, 00:45, 01:00... → tres horas completas de 4 y la última con 3.
    assert.equal(perHour.get(0), 3);
    assert.equal(perHour.get(1), 4);
    assert.equal(perHour.get(2), 4);

    const firstTwelve = cron.nextRuns('*/15 * * * *', 4, localDate(2024, 1, 1, 0, 0));
    assert.deepEqual(
        firstTwelve.map((d) => d.getMinutes()),
        [15, 30, 45, 0]
    );
    assert.deepEqual(
        firstTwelve.map((d) => d.getHours()),
        [0, 0, 0, 1]
    );
});

test('nextRuns devuelve `count` fechas estrictamente futuras y ordenadas', () => {
    const from = localDate(2024, 3, 10, 12, 34);
    const runs = cron.nextRuns('*/5 * * * *', 7, from);
    assert.equal(runs.length, 7);
    let previous = from.getTime();
    for (const run of runs) {
        assert.ok(run instanceof Date);
        assert.ok(run.getTime() > previous, 'cada ejecución es futura y creciente');
        previous = run.getTime();
    }
    assert.equal(runs[0].getMinutes(), 35);
});

test('nextRuns usa 5 ejecuciones por defecto', () => {
    const runs = cron.nextRuns('0 2 * * *', undefined, localDate(2024, 1, 1, 0, 0));
    assert.equal(runs.length, 5);
});

test('nextRuns devuelve [] para expresiones inválidas', () => {
    assert.deepEqual(cron.nextRuns('99 99 * * *', 5, localDate(2024, 1, 1, 0, 0)), []);
    assert.deepEqual(cron.nextRuns('', 5, localDate(2024, 1, 1, 0, 0)), []);
});

test('nextRuns disperso: hasta `count` ejecuciones dentro de ~366 días', () => {
    // Contrato documentado: la ventana es de ~366 días, así que una expresión
    // anual devuelve menos de `count` (aquí 1). Nunca más de lo pedido.
    const from = localDate(2024, 1, 1, 0, 0);
    const yearly = cron.nextRuns('0 0 1 1 *', 50, from);

    assert.ok(yearly.length <= 50, 'nunca devuelve más de count');
    assert.ok(yearly.length >= 1, 'hay al menos las próximas dentro de la ventana');
    assert.ok(yearly.length < 50, 'expresión anual dispersa: menos de count');

    let previous = from.getTime();
    for (const run of yearly) {
        assert.ok(run instanceof Date);
        assert.ok(run.getTime() > previous, 'todas futuras y ordenadas');
        previous = run.getTime();
    }
    assert.equal(yearly[0].getMonth(), 0);
    assert.equal(yearly[0].getDate(), 1);
    assert.equal(yearly[0].getFullYear(), 2025);
});

test('nextRuns denso cumple `count` exacto (50)', () => {
    const from = localDate(2024, 1, 1, 0, 0);
    const runs = cron.nextRuns('0 0 * * *', 50, from);
    assert.equal(runs.length, 50);

    let previous = from.getTime();
    for (const run of runs) {
        assert.ok(run.getTime() > previous, 'futuras y estrictamente crecientes');
        previous = run.getTime();
    }
    assert.equal(runs[0].getHours(), 0);
    assert.equal(runs[0].getMinutes(), 0);
    assert.equal(runs[0].getDate(), 2);
});

test('semántica DOM/DOW: ambos restringidos → OR (día 1 o lunes)', () => {
    const from = localDate(2024, 1, 1, 0, 0); // lunes 1 de enero de 2024
    const runs = cron.nextRuns('0 0 1 * MON', 12, from);
    assert.ok(runs.length > 0);

    let dayOnes = 0;
    let mondays = 0;
    for (const run of runs) {
        const isFirst = run.getDate() === 1;
        const isMonday = run.getDay() === 1;
        assert.ok(isFirst || isMonday, 'cada ejecución casa por día 1 o por lunes');
        assert.equal(run.getHours(), 0);
        assert.equal(run.getMinutes(), 0);
        if (isFirst) dayOnes += 1;
        if (isMonday) mondays += 1;
    }
    assert.ok(dayOnes > 0, 'hay alguna ejecución el día 1');
    assert.ok(mondays > 0, 'hay alguna ejecución en lunes');
    assert.ok(
        runs.some((d) => d.getDate() !== 1 && d.getDay() === 1),
        'algún lunes que no es día 1 (prueba del OR)'
    );
    assert.ok(
        runs.some((d) => d.getDate() === 1 && d.getDay() !== 1),
        'algún día 1 que no es lunes (prueba del OR)'
    );
});

test('semántica DOM/DOW: un campo `*` manda y el otro restringe', () => {
    // dom restringido, dow libre: solo día 1.
    const dayOnes = cron.nextRuns('0 0 1 * *', 6, localDate(2024, 1, 1, 0, 0));
    for (const run of dayOnes) {
        assert.equal(run.getDate(), 1);
    }
    // dow restringido, dom libre: solo lunes.
    const mondays = cron.nextRuns('0 0 * * MON', 6, localDate(2024, 1, 1, 0, 0));
    for (const run of mondays) {
        assert.equal(run.getDay(), 1);
    }
});

test('rangos, listas y pasos en horas y minutos', () => {
    const runs = cron.nextRuns('5,10,15 * * * *', 6, localDate(2024, 1, 1, 0, 0));
    assert.deepEqual(
        runs.map((d) => d.getMinutes()),
        [5, 10, 15, 5, 10, 15]
    );

    const hours = cron.nextRuns('0 9-17/4 * * *', 4, localDate(2024, 1, 1, 0, 0));
    assert.deepEqual(
        hours.map((d) => d.getHours()),
        [9, 13, 17, 9]
    );

    const weekdays = cron.nextRuns('0 8 * * MON-FRI', 5, localDate(2024, 1, 5, 12, 0)); // viernes
    for (const run of weekdays) {
        const day = run.getDay();
        assert.ok(day >= 1 && day <= 5, 'solo lun-vie');
        assert.equal(run.getHours(), 8);
    }
});

test('dow 7 es domingo y equivale a 0', () => {
    const from = localDate(2024, 1, 1, 0, 0);
    const withSeven = cron.nextRuns('0 12 * * 7', 3, from);
    const withZero = cron.nextRuns('0 12 * * 0', 3, from);
    assert.deepEqual(
        withSeven.map((d) => d.toISOString()),
        withZero.map((d) => d.toISOString())
    );
    for (const run of withSeven) {
        assert.equal(run.getDay(), 0);
    }
});

test('límite de búsqueda: 29 de febrero lejano → []', () => {
    const runs = cron.nextRuns('0 0 29 2 *', 1, localDate(2024, 3, 1));
    assert.deepEqual(runs, []);
});

test('describe sin cronstrue devuelve la propia expresión (fallback)', () => {
    const previous = globalThis.cronstrue;
    try {
        delete globalThis.cronstrue;
        assert.equal(cron.describe('0 2 * * MON-FRI'), '0 2 * * MON-FRI');
        assert.equal(cron.describe('99 99 * * *'), '99 99 * * *');
    } finally {
        if (previous !== undefined) {
            globalThis.cronstrue = previous;
        }
    }
});

test('describe usa globalThis.cronstrue con locale es si está disponible', () => {
    const vendorPath = path.join(here, 'vendor', 'cronstrue-i18n.min.js');
    if (!fs.existsSync(vendorPath)) {
        return; // vendor ausente (sin red): fallback ya cubierto arriba.
    }

    const previous = globalThis.cronstrue;
    try {
        delete globalThis.cronstrue;
        const cronstrue = require(vendorPath);
        globalThis.cronstrue = cronstrue || previous;
        const description = cron.describe('0 2 * * MON-FRI', 'es');
        assert.equal(typeof description, 'string');
        assert.notEqual(description, '0 2 * * MON-FRI');
        assert.ok(description.length > 0);
    } finally {
        if (previous === undefined) {
            delete globalThis.cronstrue;
        } else {
            globalThis.cronstrue = previous;
        }
    }
});

test('describe no lanza con expresiones raras', () => {
    const previous = globalThis.cronstrue;
    try {
        delete globalThis.cronstrue;
        assert.doesNotThrow(() => cron.describe(null));
        assert.doesNotThrow(() => cron.describe('not a cron'));
    } finally {
        if (previous !== undefined) {
            globalThis.cronstrue = previous;
        }
    }
});

test('describe cubre TODOS los locales ofertados en el editor (sin caer a inglés)', () => {
    if (!hasVendor) {
        return; // vendor ausente (sin red): fallback ya cubierto arriba.
    }

    const locales = offeredLocales();
    assert.ok(locales.length >= 2, 'LOCALE_OPTIONS con varios idiomas');

    for (const locale of locales) {
        const { description, warnings } = describeWithVendor('0 2 * * MON-FRI', locale);

        assert.equal(typeof description, 'string', locale + ': devuelve cadena');
        assert.ok(description.length > 0, locale + ': descripción no vacía');
        assert.notEqual(description, '0 2 * * MON-FRI', locale + ': no es el fallback');
        assert.equal(warnings, 0, locale + ': cronstrue no avisa (locale soportado)');

        if (locale !== 'en') {
            assert.notEqual(
                description,
                ENGLISH_DESCRIPTION,
                locale + ': no cae al texto inglés del vendor'
            );
        }
    }
});

test('describe pt y pt_BR devuelven la descripción portuguesa', () => {
    if (!hasVendor) {
        return;
    }

    const pt = describeWithVendor('0 2 * * MON-FRI', 'pt');
    const ptBr = describeWithVendor('0 2 * * MON-FRI', 'pt_BR');

    // `pt` no existe en el vendor: cron.js lo mapea a `pt_BR` sin avisar.
    assert.equal(pt.warnings, 0, 'pt no dispara el aviso de cronstrue');
    assert.notEqual(pt.description, ENGLISH_DESCRIPTION, 'pt no cae a inglés');
    assert.match(pt.description, /segunda-feira/, 'pt usa el texto portugués');

    assert.equal(ptBr.warnings, 0, 'pt_BR no dispara el aviso de cronstrue');
    assert.match(ptBr.description, /segunda-feira/, 'pt_BR usa el texto portugués');
    assert.equal(pt.description, ptBr.description, 'pt y pt_BR describen igual');
});
