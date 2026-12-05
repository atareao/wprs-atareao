/**
 * Atareao Theme — minimal front-end behaviour.
 * No dependencies. Progressive enhancement only.
 *
 *  1. Mobile navigation toggle (`.menu-toggle` ↔ `.site-nav`).
 *  2. Smooth scrolling for in-page anchor links (`a[href^="#"]`).
 */
(function () {
	'use strict';

	/* 1. Mobile navigation toggle */
	var toggle = document.querySelector('.menu-toggle');
	var nav = document.querySelector('.site-nav') || document.querySelector('.main-navigation');

	if (toggle && nav) {
		var setExpanded = function (expanded) {
			toggle.setAttribute('aria-expanded', expanded ? 'true' : 'false');
			nav.classList.toggle('is-open', expanded);
		};

		toggle.addEventListener('click', function () {
			setExpanded(toggle.getAttribute('aria-expanded') !== 'true');
		});

		// Close the menu when a link is activated (useful for anchor links).
		nav.addEventListener('click', function (event) {
			if (event.target.closest('a')) {
				setExpanded(false);
			}
		});

		// Reset state when resizing back to desktop.
		window.addEventListener('resize', function () {
			if (window.innerWidth > 781) {
				setExpanded(false);
			}
		});
	}

	/* 2. Smooth scroll for same-page anchors */
	var prefersReducedMotion =
		window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;

	if (prefersReducedMotion) {
		return;
	}

	document.addEventListener('click', function (event) {
		var link = event.target.closest('a[href^="#"]');
		if (!link) {
			return;
		}

		var hash = link.getAttribute('href');
		if (!hash || hash === '#') {
			return;
		}

		var target;
		try {
			target = document.querySelector(hash);
		} catch (error) {
			return;
		}

		if (!target) {
			return;
		}

		event.preventDefault();
		target.scrollIntoView({ behavior: 'smooth', block: 'start' });

		// Keep the URL in sync without triggering a jump.
		if (history.pushState) {
			history.pushState(null, '', hash);
		}
	});
})();
