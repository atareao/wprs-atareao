/**
 * Bloque OpenGist — front.
 *
 * Dos responsabilidades, sin manejadores inline:
 * 1. Delegación del toggle expandir/colapsar sobre `.atareao-opengist`.
 * 2. Resaltado de sintaxis con highlight.js (`window.hljs`, servido por
 *    `vendor/highlight.min.js`) a partir de `data-filename` del contenedor de
 *    código. Idempotente: un `<code>` ya resaltado no se vuelve a procesar.
 */
(function () {
    'use strict';

    var TOGGLE_SELECTOR = '.atareao-opengist-toggle';
    var FILE_SELECTOR = '.atareao-opengist-file';
    var CONTAINER_SELECTOR = '.atareao-opengist-code-container';
    var CODE_SELECTOR = '.atareao-opengist-code code';
    var TEXT_SELECTOR = '.atareao-opengist-toggle-text';

    /** ext → lenguaje highlight.js; sin match, detección automática. */
    var LANGUAGE_BY_EXTENSION = {
        sh: 'bash',
        bash: 'bash',
        zsh: 'bash',
        rs: 'rust',
        toml: 'ini',
        py: 'python',
        js: 'javascript',
        mjs: 'javascript',
        ts: 'typescript',
        json: 'json',
        md: 'markdown',
        yaml: 'yaml',
        yml: 'yaml',
        html: 'xml',
        css: 'css',
        sql: 'sql',
        php: 'php',
        ini: 'ini',
        diff: 'diff'
    };

    /** Extensión en minúsculas de un nombre de fichero ('' si no tiene). */
    function extension(filename) {
        if (typeof filename !== 'string' || filename === '') {
            return '';
        }
        var base = filename.split(/[\\/]/).pop() || '';
        var dot = base.lastIndexOf('.');
        if (dot === -1 || dot === base.length - 1) {
            return '';
        }
        return base.slice(dot + 1).toLowerCase();
    }

    /** `filename` → `language-xxx` o `null` (dejar que hljs autodetecte). */
    function languageClass(filename) {
        var ext = extension(filename);
        if (ext === '') {
            return null;
        }
        var language = LANGUAGE_BY_EXTENSION[ext];
        return language ? 'language-' + language : null;
    }

    /** Un `<code>` ya procesado por hljs no se vuelve a resaltar. */
    function alreadyHighlighted(code) {
        return (
            code.hasAttribute('data-highlighted') ||
            code.classList.contains('hljs')
        );
    }

    /** Aplica resaltado a un contenedor `.atareao-opengist-code-container`. */
    function highlightContainer(container) {
        if (!container) {
            return;
        }
        var filename = container.getAttribute('data-filename');
        if (!filename) {
            return;
        }

        var code = container.querySelector(CODE_SELECTOR);
        if (!code || alreadyHighlighted(code)) {
            return;
        }

        var language = languageClass(filename);
        if (language) {
            var classes = (code.className || '').split(/\s+/).filter(function (name) {
                return name !== '' && name.indexOf('language-') !== 0;
            });
            classes.push(language);
            code.className = classes.join(' ');
        }

        var hljs = window.hljs;
        if (!hljs || typeof hljs.highlightElement !== 'function') {
            return;
        }
        try {
            hljs.highlightElement(code);
        } catch (e) {
            /* un lenguaje desconocido no debe romper la página */
        }
    }

    /** Resalta todos los contenedores presentes en el documento. */
    function highlightAll() {
        var containers = document.querySelectorAll(CONTAINER_SELECTOR);
        for (var i = 0; i < containers.length; i += 1) {
            highlightContainer(containers[i]);
        }
    }

    /** Expande/colapsa el código del `.atareao-opengist-file` del toggle. */
    function toggleFile(toggle) {
        var file = typeof toggle.closest === 'function'
            ? toggle.closest(FILE_SELECTOR)
            : null;
        if (!file) {
            return;
        }

        var container = file.querySelector(CONTAINER_SELECTOR);
        if (!container) {
            return;
        }

        var expanded = container.classList.toggle('expanded');

        var toggles = file.querySelectorAll(TOGGLE_SELECTOR);
        for (var i = 0; i < toggles.length; i += 1) {
            var button = toggles[i];
            button.classList.toggle('expanded', expanded);
            button.setAttribute('aria-expanded', expanded ? 'true' : 'false');
            var text = button.querySelector(TEXT_SELECTOR);
            if (text) {
                text.textContent = expanded ? 'Collapse' : 'Expand';
            }
        }
    }

    /** Delegación: un solo listener por cada raíz `.atareao-opengist`. */
    function onClick(event) {
        var root = event.currentTarget;
        var target = event.target;
        if (!root || !target || typeof target.closest !== 'function') {
            return;
        }
        if (!root.contains(target)) {
            return;
        }
        var toggle = target.closest(TOGGLE_SELECTOR);
        if (!toggle || !root.contains(toggle)) {
            return;
        }
        event.preventDefault();
        toggleFile(toggle);
    }

    function bindToggles() {
        var roots = document.querySelectorAll('.atareao-opengist');
        for (var i = 0; i < roots.length; i += 1) {
            var root = roots[i];
            if (root.getAttribute('data-atareao-opengist-bound') === '1') {
                continue;
            }
            root.setAttribute('data-atareao-opengist-bound', '1');
            root.addEventListener('click', onClick);
        }
    }

    function init() {
        bindToggles();
        highlightAll();
    }

    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', init);
    } else {
        init();
    }
})();
