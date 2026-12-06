/**
 * Bloque Timestamp Helper — front.
 *
 * El SSR pinta las cuatro representaciones; este script solo refresca la fila
 * relativa (`data-format="human"`) con el reloj del cliente. Las filas
 * absolutas (unix, ISO 8601, RFC 2822) no se tocan.
 *
 * Sin dependencias declaradas: el orden de inserción de assets garantiza que
 * `timestamp.js` (`window.atareaoTimestamp`) ya está cargado. Si no lo está, o
 * el markup no trae `<time>`, el bloque se queda como lo pintó el servidor.
 */
(function () {
    'use strict';

    var CONTAINER_SELECTOR = '.atareao-timestamp-helper';
    var HUMAN_ROW_SELECTOR = '[data-format="human"]';

    /** Entero o `null` si el atributo no es numérico. */
    function readInt(value) {
        var parsed = parseInt(value, 10);
        return isFinite(parsed) ? parsed : null;
    }

    /** Refresca la fila relativa de un contenedor. */
    function refresh(root, api) {
        var row = root.querySelector(HUMAN_ROW_SELECTOR);
        if (!row) {
            return;
        }

        var time = row.querySelector('time');
        if (!time) {
            return;
        }

        var timestamp = readInt(root.getAttribute('data-timestamp'));
        if (timestamp === null) {
            return;
        }

        var timezone = root.getAttribute('data-timezone') || 'UTC';
        var now = Math.floor(Date.now() / 1000);

        var text = api.humanize(now, timestamp);
        if (typeof text === 'string' && text !== '' && time.textContent !== text) {
            time.textContent = text;
        }

        if (typeof api.toIso === 'function') {
            var iso = api.toIso(timestamp, timezone);
            if (typeof iso === 'string' && iso !== '' && time.getAttribute('datetime') !== iso) {
                time.setAttribute('datetime', iso);
            }
        }
    }

    function init() {
        var api = window.atareaoTimestamp;
        if (!api || typeof api.humanize !== 'function') {
            return;
        }

        var roots = document.querySelectorAll(CONTAINER_SELECTOR);
        for (var i = 0; i < roots.length; i += 1) {
            // Un bloque corrupto no debe impedir refrescar el resto.
            try {
                refresh(roots[i], api);
            } catch (e) {
                // Silencio deliberado: queda el markup SSR.
            }
        }
    }

    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', init);
    } else {
        init();
    }
})();
