/**
 * Tests del helper puro del editor de `atareao/podcast-player`.
 *
 * `player.js` no toca `wp.*` ni el DOM: normaliza la lista de episodios que
 * devuelve `getEntityRecords("postType","atareao/podcast")`, produce las
 * etiquetas del `SelectControl` y detecta la degradación a `TextControl`
 * cuando la store `core` no expone `getEntityRecords`. Así el mismo contrato se
 * comparte con la preview del lienzo y se puede probar sin navegador.
 *
 * Ejecutar con:
 *   node --test wp-content/plugins/atareao-functionality/blocks/podcast-player/*.test.cjs
 * Sin red, sin navegador, sin dependencias.
 */
'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');

const player = require('./player.js');

test('episodeOptions lista los episodios por título e ID', () => {
    const options = player.episodeOptions([
        { id: 42, title: { rendered: 'La Fase 3 de bloques' } },
        { id: 7, title: 'Reproductores en Rust' }
    ]);

    assert.deepEqual(options, [
        { value: 42, label: 'La Fase 3 de bloques (#42)' },
        { value: 7, label: 'Reproductores en Rust (#7)' }
    ]);
});

test('episodeOptions usa `Episodio <id>` cuando el registro no trae título', () => {
    const options = player.episodeOptions([
        { id: 9 },
        { id: 10, title: { rendered: '   ' } },
        { id: 11, title: null }
    ]);

    assert.deepEqual(
        options.map((option) => option.label),
        ['Episodio 9 (#9)', 'Episodio 10 (#10)', 'Episodio 11 (#11)']
    );
});

test('episodeOptions normaliza ids que llegan como cadena numérica', () => {
    const options = player.episodeOptions([{ id: '42', title: 'Episodio 42' }]);

    assert.deepEqual(options, [{ value: 42, label: 'Episodio 42 (#42)' }]);
});

test('episodeOptions descarta registros sin id usable', () => {
    const options = player.episodeOptions([
        { id: 0, title: 'Sin id' },
        { id: -3, title: 'Negativo' },
        { id: 'no-es-numero', title: 'Basura' },
        { title: 'Sin id' },
        null,
        { id: 5, title: 'Válido' }
    ]);

    assert.deepEqual(options, [{ value: 5, label: 'Válido (#5)' }]);
});

test('episodeOptions nunca lanza con listas ausentes o inválidas', () => {
    for (const records of [undefined, null, {}, 'no-es-lista', 42]) {
        assert.deepEqual(player.episodeOptions(records), []);
    }
});

test('parseEpisodeId acepta enteros positivos y cadenas numéricas', () => {
    assert.equal(player.parseEpisodeId(42), 42);
    assert.equal(player.parseEpisodeId('42'), 42);
    assert.equal(player.parseEpisodeId(' 42 '), 42);
});

test('parseEpisodeId rechaza lo que Rust rechazaría en un `u32`', () => {
    // Igual que `"42abc".parse::<u32>()` en Rust: nada de `parseInt` laxo.
    assert.equal(player.parseEpisodeId('42abc'), 0);
    assert.equal(player.parseEpisodeId('4.2'), 0);
    assert.equal(player.parseEpisodeId('0x10'), 0);
    assert.equal(player.parseEpisodeId(-7), 0);
    assert.equal(player.parseEpisodeId(0), 0);
    assert.equal(player.parseEpisodeId(Number.NaN), 0);
    assert.equal(player.parseEpisodeId(Number.POSITIVE_INFINITY), 0);
    assert.equal(player.parseEpisodeId(undefined), 0);
    assert.equal(player.parseEpisodeId(null), 0);
    assert.equal(player.parseEpisodeId(''), 0);
});

test('hasEntityRecords detecta la store `core` disponible', () => {
    const core = { getEntityRecords: () => [] };

    assert.equal(player.hasEntityRecords(core), true);
});

test('hasEntityRecords activa el fallback cuando no hay `getEntityRecords`', () => {
    for (const select of [undefined, null, {}, { getEntities: () => [] }]) {
        assert.equal(player.hasEntityRecords(select), false);
    }
    assert.equal(
        player.hasEntityRecords({ getEntityRecords: 'no-es-funcion' }),
        false
    );
});
