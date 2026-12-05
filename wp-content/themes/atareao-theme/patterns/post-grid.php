<?php
/**
 * Title: Post Grid
 * Slug: atareao-theme/post-grid
 * Categories: posts, featured
 * Inserter: yes
 */
?>
<!-- wp:query {"queryId":1,"query":{"perPage":6,"pages":0,"offset":0,"postType":"post","order":"desc","orderBy":"date","inherit":false},"layout":{"type":"default"}} -->
<div class="wp-block-query">
	<!-- wp:post-template {"className":"post-grid","layout":{"type":"grid","columnCount":3}} -->
		<!-- wp:post-featured-image {"isLink":true} /-->

		<!-- wp:post-title {"isLink":true,"level":2} /-->

		<!-- wp:post-date {"fontSize":"small"} /-->

		<!-- wp:post-excerpt {"moreText":"Leer más"} /-->
	<!-- /wp:post-template -->

	<!-- wp:query-pagination -->
		<!-- wp:query-pagination-previous /-->
		<!-- wp:query-pagination-numbers /-->
		<!-- wp:query-pagination-next /-->
	<!-- /wp:query-pagination -->

	<!-- wp:query-no-results -->
		<!-- wp:paragraph -->
		<p>No hay entradas disponibles todavía.</p>
		<!-- /wp:paragraph -->
	<!-- /wp:query-no-results -->
</div>
<!-- /wp:query -->
