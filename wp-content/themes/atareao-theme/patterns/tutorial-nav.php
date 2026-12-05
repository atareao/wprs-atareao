<?php
/**
 * Title: Tutorial Navigation
 * Slug: atareao-theme/tutorial-nav
 * Categories: navigation, featured
 * Inserter: yes
 */
?>
<!-- wp:group {"className":"tutorial-nav","layout":{"type":"constrained"}} -->
<div class="wp-block-group tutorial-nav">
	<!-- wp:heading {"level":2} -->
	<h2 class="wp-block-heading">Contenido del tutorial</h2>
	<!-- /wp:heading -->

	<!-- wp:query {"queryId":2,"query":{"perPage":50,"pages":0,"offset":0,"postType":"capitulo","order":"asc","orderBy":"menu_order","inherit":false},"layout":{"type":"default"}} -->
	<div class="wp-block-query">
		<!-- wp:post-template {"layout":{"type":"default"}} -->
			<!-- wp:post-title {"isLink":true,"level":3,"fontSize":"medium"} /-->
		<!-- /wp:post-template -->

		<!-- wp:query-no-results -->
			<!-- wp:paragraph -->
			<p>Este tutorial todavía no tiene capítulos.</p>
			<!-- /wp:paragraph -->
		<!-- /wp:query-no-results -->
	</div>
	<!-- /wp:query -->

	<!-- wp:buttons -->
	<div class="wp-block-buttons">
		<!-- wp:button {"className":"is-style-outline"} -->
		<div class="wp-block-button is-style-outline"><a class="wp-block-button__link wp-element-button" href="#">Anterior</a></div>
		<!-- /wp:button -->

		<!-- wp:button -->
		<div class="wp-block-button"><a class="wp-block-button__link wp-element-button" href="#">Siguiente</a></div>
		<!-- /wp:button -->
	</div>
	<!-- /wp:buttons -->

	<!-- Fase 2: la navegación Anterior/Siguiente real entre capítulos (prev/next contextual por menu_order) se implementará más adelante. Ahora son botones placeholder. -->
</div>
<!-- /wp:group -->
