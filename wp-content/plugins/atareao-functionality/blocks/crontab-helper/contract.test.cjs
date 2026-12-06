/**
 * Test de contrato del bloque `atareao/crontab-helper` (estático, sin navegador).
 *
 * Verifica invariantes de seguridad y de empaquetado leyendo los assets reales
 * con `fs`: sin `eval`, sin `innerHTML` con datos, sin manejadores inline y con
 * el global `atareaoCron` asignado de verdad (no solo mencionado en un comentario).
 *
 * Ejecutar con: `node --test wp-content/plugins/atareao-functionality/blocks/crontab-helper/contract.test.cjs`
 */
'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const here = __dirname;

/** Todos los `.js` del bloque, incluido `vendor/` (recursivo). */
function sourceFiles(dir) {
    const found = [];
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
        const full = path.join(dir, entry.name);
        if (entry.isDirectory()) {
            found.push(...sourceFiles(full));
        } else if (entry.isFile() && entry.name.endsWith('.js')) {
            found.push(full);
        }
    }
    return found;
}

const JS_FILES = sourceFiles(here);
const CRON = fs.readFileSync(path.join(here, 'cron.js'), 'utf8');
const VIEW = fs.readFileSync(path.join(here, 'view.js'), 'utf8');

test('cron.js asigna de verdad `atareaoCron =` (no solo en un comentario)', () => {
    const code = CRON.split('\n')
        .filter((line) => !/^\s*(\*|\/\/|\/\*)/.test(line))
        .join('\n');
    assert.ok(
        /atareaoCron\s*=/.test(code),
        'cron.js debe asignar globalThis.atareaoCron en código ejecutable'
    );
    assert.ok(
        /module\.exports\s*=/.test(code),
        'cron.js debe exportar para los tests de Node'
    );
});

test('view.js no usa `innerHTML =` ni `insertAdjacentHTML`', () => {
    assert.ok(!/innerHTML\s*=/.test(VIEW), 'view.js no asigna innerHTML');
    assert.ok(!/insertAdjacentHTML/.test(VIEW), 'view.js no usa insertAdjacentHTML');
});

test('ningún asset del bloque contiene `onclick=` ni `eval(`', () => {
    assert.ok(JS_FILES.length >= 3, 'hay al menos index.js, view.js y cron.js');
    for (const file of JS_FILES) {
        const source = fs.readFileSync(file, 'utf8');
        const name = path.relative(here, file);
        assert.ok(!/onclick\s*=/.test(source), name + ': sin manejadores inline');
        assert.ok(!/\beval\s*\(/.test(source), name + ': sin eval');
    }
});
