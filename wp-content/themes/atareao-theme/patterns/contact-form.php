<?php
/**
 * Title: Contact Form
 * Slug: atareao-theme/contact-form
 * Categories: call-to-action, featured
 * Inserter: yes
 */
?>
<!-- wp:group {"className":"contact-form-section","layout":{"type":"constrained"}} -->
<div class="wp-block-group contact-form-section">
	<!-- wp:heading {"level":2} -->
	<h2 class="wp-block-heading">Ponte en contacto</h2>
	<!-- /wp:heading -->

	<!-- wp:paragraph -->
	<p>¿Tienes una duda, una sugerencia o quieres proponer un tema? Rellena el formulario y te responderé lo antes posible.</p>
	<!-- /wp:paragraph -->

	<!-- wp:paragraph {"fontSize":"small"} -->
	<p class="has-small-font-size"><em>Nota: este es un formulario estático de muestra. En la Fase 2 será sustituido por el bloque atareao/contact-form, con envío real y validación. Ahora mismo no envía datos.</em></p>
	<!-- /wp:paragraph -->

	<!-- wp:html -->
	<form class="contact-form" action="#" method="post" novalidate>
		<p>
			<label for="cf-name">Nombre</label><br/>
			<input id="cf-name" name="name" type="text" autocomplete="name" required/>
		</p>
		<p>
			<label for="cf-email">Email</label><br/>
			<input id="cf-email" name="email" type="email" autocomplete="email" required/>
		</p>
		<p>
			<label for="cf-subject">Asunto</label><br/>
			<input id="cf-subject" name="subject" type="text" required/>
		</p>
		<p>
			<label for="cf-message">Mensaje</label><br/>
			<textarea id="cf-message" name="message" rows="6" required></textarea>
		</p>
		<p>
			<button type="submit" class="wp-element-button">Enviar</button>
		</p>
	</form>
	<!-- /wp:html -->

	<!-- Fase 2: el bloque dinámico atareao/contact-form gestionará el envío y la validación en el servidor. -->
</div>
<!-- /wp:group -->
