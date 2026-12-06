/**
 * Reexporta el helper puro del editor de `atareao/podcast-player`.
 *
 * `index.js` es la única fuente de verdad: es un script UMD que no toca `wp.*`
 * en tiempo de carga y publica su helper por `module.exports` cuando corre en
 * Node. Este módulo existe solo para que `player.test.cjs` requiera el contrato
 * sin registrar el bloque y sin duplicar la lógica.
 *
 * Decisión: el shim expone **solo lo que cubre `player.test.cjs`**. Helpers
 * internos del editor como `episodeTitleFor` (título de la preview) y
 * `normalizeTheme` (enum de `theme`) quedan privados en `index.js`: siguen
 * disponibles en `window.atareaoPodcastPlayer` para depurar en el navegador,
 * pero no se publican aquí como contrato sin test.
 *
 * No lo referencia `block.json`: el navegador descarga únicamente `index.js`.
 */
'use strict';

var source = require('./index.js');

module.exports = {
    episodeOptions: source.episodeOptions,
    parseEpisodeId: source.parseEpisodeId,
    hasEntityRecords: source.hasEntityRecords
};
