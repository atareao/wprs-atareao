# wprs-rest/dynamic-routes Specification

## Purpose
Expone en `/wp/v2/<rest_base>` las colecciones e ítems de los post types y taxonomías que los plugins registran en runtime, con la misma semántica que las rutas builtin, para que clientes REST como el editor de bloques puedan listar, leer y editar ese contenido.

## Requirements

### Requirement: Tabla de rutas compuesta en runtime

El servidor SHALL construir su tabla de rutas REST como la unión de las rutas builtin y las rutas derivadas de los post types y taxonomías registrados que declaren `show_in_rest` y un `rest_base` válido, una sola vez por proceso a partir de un registro que es inmutable una vez arrancados los plugins.

- Las rutas builtin SHALL conservar su posición y precedencia originales; una coincidencia con una ruta builtin SHALL tener prioridad sobre cualquier ruta dinámica.
- Las rutas dinámicas SHALL evaluarse en el orden de registro del contenido, y la primera coincidencia gana.
- Una ruta dinámica cuyo `rest_base` colisione con el `rest_base` de un builtin SHALL descartarse, registrando un aviso, sin provocar pánico ni afectar al arranque.
- Un `rest_base` vacío o que no forme una ruta válida (`/`, espacios, caracteres de control) SHALL descartarse igualmente sin panic.

#### Scenario: Unión de builtin y CPT dinámico

- **Given** un servidor con las rutas builtin de WordPress y un CPT `podcast` registrado con `show_in_rest = true` y `rest_base = "podcast"`
- **When** el servidor construye su tabla de rutas
- **Then** la tabla contiene `/wp/v2/podcast` y `/wp/v2/podcast/(?P<id>[\d]+)` además de las builtin
- **And** `/wp/v2/posts` sigue resolviendo a la ruta builtin

#### Scenario: Colisión de rest_base con un builtin

- **Given** un CPT registrado con `rest_base = "posts"`
- **When** el servidor construye su tabla de rutas
- **Then** la ruta dinámica se descarta, se emite un aviso y `/wp/v2/posts` sigue atendiendo como la ruta builtin
- **And** el proceso arranca y sirve peticiones con normalidad

#### Scenario: rest_base inválido

- **Given** un CPT con `show_in_rest = true` y `rest_base = "mi base/x"`
- **When** el servidor construye su tabla de rutas
- **Then** no se registra ninguna ruta para ese tipo y no se produce pánico

### Requirement: Colección de un CPT dinámico

`GET /wp/v2/<rest_base>` SHALL atender la colección de un post type dinámico con los mismos campos, contextos, paginación y filtros que la colección de `posts`.

- La respuesta SHALL ser una lista JSON con los objetos del tipo, en el mismo formato (campos principales, `_links`) que el controlador de posts.
- SHALL aceptar `context=view`, `context=edit` y `context=embed`; un contexto no permitido para el usuario SHALL responder con el mismo error que en posts.
- SHALL aplicar la paginación estándar (`page`, `per_page`) y SHALL emitir las cabeceras `X-WP-Total`, `X-WP-TotalPages` y `Link` calculadas sobre el total del tipo, no de todos los posts.
- SHALL soportar los filtros de colección habituales (`search`, `status` y los `orderby`/`order` válidos para una colección), con los mismos códigos de error de parámetro inválido.

#### Scenario: Listado paginado

- **Given** un CPT `podcast` con 12 publicaciones y `rest_base = "podcast"`
- **When** se solicita `GET /wp/v2/podcast?per_page=5&page=2`
- **Then** la respuesta es 200 con 5 objetos del tipo `podcast`
- **And** las cabeceras son `X-WP-Total: 12` y `X-WP-TotalPages: 3` y la cabecera `Link` apunta a las páginas 1 y 3

#### Scenario: Contexto edit

- **Given** un usuario con capacidad para editar el CPT y al menos una publicación de ese tipo
- **When** se solicita `GET /wp/v2/podcast?context=edit`
- **Then** la respuesta es 200 e incluye los campos propios de `edit` (contenido sin renderizar, `status` real)

#### Scenario: Filtro de búsqueda

- **Given** un CPT `podcast` con dos publicaciones y solo una cuyo título contiene "episodio"
- **When** se solicita `GET /wp/v2/podcast?search=episodio`
- **Then** la respuesta contiene exactamente la publicación coincidente y `X-WP-Total: 1`

### Requirement: Ítem de un CPT dinámico

`GET /wp/v2/<rest_base>/<id>` SHALL devolver el objeto del post type dinámico con el mismo formato que `GET /wp/v2/posts/<id>`.

- Un `id` que exista y pertenezca al tipo SHALL responder 200 con el objeto y sus `_links`.
- Un `id` inexistente SHALL responder 404 con código `rest_post_invalid_id`.
- Un `id` existente que pertenezca a otro post type SHALL responder 404 con código `rest_post_invalid_id`.

#### Scenario: Ítem correcto

- **Given** un CPT `podcast` y una publicación publicada de ese tipo con id 42
- **When** se solicita `GET /wp/v2/podcast/42`
- **Then** la respuesta es 200 con `id: 42`, `type: "podcast"` y sus `_links`

#### Scenario: Ítem de otro tipo

- **Given** una entrada `post` con id 7 y un CPT `podcast`
- **When** se solicita `GET /wp/v2/podcast/7`
- **Then** la respuesta es 404 con código `rest_post_invalid_id`

#### Scenario: Ítem inexistente

- **Given** un CPT `podcast` sin ninguna publicación con id 999999
- **When** se solicita `GET /wp/v2/podcast/999999`
- **Then** la respuesta es 404 con código `rest_post_invalid_id`

### Requirement: Escrituras sobre un CPT dinámico

Los métodos `POST`, `PUT`, `PATCH` y `DELETE` sobre las rutas de un CPT dinámico SHALL respetar las capacidades (`capability_type` y `map_meta_cap`) declaradas en el registro del tipo y los campos que el tipo soporte.

- Los campos editables SHALL corresponder a los soportados por el tipo: `title`, `content`, `excerpt`, `status` y las meta registradas; un campo no soportado SHALL ignorarse o rechazarse como en el controlador de posts.
- La creación (`POST /wp/v2/<rest_base>`) SHALL exigir la capacidad de creación equivalente (`create_<plural>` / `edit_<plural>`) y, si falta, SHALL responder no autorizado con el mismo código y estado que WordPress usa en posts.
- Un usuario autenticado sin capacidad SHALL recibir 401 o 403, según el caso, igual que en posts; un usuario anónimo SHALL recibir el mismo 401 que en posts.
- `DELETE` SHALL exigir la capacidad de borrado del tipo y, si está habilitado, respetar el borrado a papelera.

#### Scenario: Crear publicación del tipo

- **Given** un usuario con la capacidad de creación del CPT `podcast`
- **When** se envía `POST /wp/v2/podcast` con `title`, `content` y `status = "draft"`
- **Then** la respuesta es 201 con el objeto creado de `type: "podcast"`

#### Scenario: Creación sin capacidad

- **Given** un usuario autenticado sin la capacidad de creación del CPT `podcast`
- **When** se envía `POST /wp/v2/podcast`
- **Then** la respuesta es 401 o 403 con el mismo código y cuerpo que devolvería `POST /wp/v2/posts` para ese usuario

#### Scenario: Actualizar y borrar

- **Given** una publicación publicada del CPT `podcast` con id 42 y un usuario con capacidad de edición y borrado
- **When** se envía `PATCH /wp/v2/podcast/42` con `title` nuevo y después `DELETE /wp/v2/podcast/42`
- **Then** el `PATCH` responde 200 con el título actualizado
- **And** el `DELETE` responde 200 con el objeto borrado (`deleted: true`) o pasa a papelera según configuración

#### Scenario: Campo no soportado

- **Given** un CPT `podcast` que no soporta `excerpt`
- **When** se envía `POST /wp/v2/podcast` con `excerpt`
- **Then** la respuesta no incorpora el `excerpt` al objeto creado

### Requirement: Tipos no expuestos a REST

Un post type o taxonomía con `show_in_rest = false` SHALL no exponer rutas de colección ni de ítem y SHALL no aparecer en `/wp/v2/types` ni en `/wp/v2/taxonomies`.

- Los tipos internos o con `show_in_rest = false` SHALL conservar su comportamiento actual: no ganan rutas nuevas.
- Un `rest_base` inválido SHALL impedir únicamente la ruta, sin retirar al tipo del índice de tipos si el tipo sí es visible en REST.

#### Scenario: Tipo oculto a REST

- **Given** un CPT `software` con `show_in_rest = false`
- **When** se solicita `GET /wp/v2/softwares` y `GET /wp/v2/types`
- **Then** ambas respuestas no contienen la ruta ni la entrada del tipo (404 en la ruta y ausente del índice)

#### Scenario: Tipo visible con rest_base inválido

- **Given** un CPT con `show_in_rest = true` y `rest_base` que no forma una ruta válida
- **When** se solicita `GET /wp/v2/types`
- **Then** el tipo aparece en el índice con su `rest_base` declarado
- **And** `/wp/v2/<ese rest_base>` responde 404, sin anunciarse como `wp:items`

### Requirement: Anuncio honesto en los índices de tipos y taxonomías

`/wp/v2/types` y `/wp/v2/taxonomies` SHALL anunciar el enlace `wp:items` de un tipo o taxonomía solo cuando la ruta de colección correspondiente exista realmente en la tabla de rutas.

- Para un tipo builtin con ruta propia, `wp:items` SHALL seguir apuntando a la ruta builtin como hasta ahora.
- Para un tipo dinámico con ruta válida, `wp:items` SHALL apuntar a `/wp/v2/<rest_base>`.
- Para un tipo cuya ruta no exista (oculto a REST, `rest_base` inválido o en colisión), `wp:items` SHALL omitirse.

#### Scenario: Builtin sin cambios

- **Given** el índice `/wp/v2/types`
- **When** se inspecciona la entrada de `post`
- **Then** `wp:items` apunta a `/wp/v2/posts`, igual que antes del cambio

#### Scenario: Dinámico con ruta

- **Given** un CPT `podcast` visible en REST con `rest_base = "podcast"`
- **When** se solicita `GET /wp/v2/types`
- **Then** la entrada de `podcast` incluye `wp:items` apuntando a `/wp/v2/podcast`

#### Scenario: Dinámico sin ruta

- **Given** un CPT visible en REST cuyo `rest_base` colisiona con un builtin
- **When** se solicita `GET /wp/v2/types`
- **Then** la entrada del tipo no incluye `wp:items`

### Requirement: Rutas de taxonomías dinámicas

Una taxonomía registrada con `show_in_rest = true` y `rest_base` SHALL exponer `GET /wp/v2/<rest_base>` (colección de términos) y `GET /wp/v2/<rest_base>/<id>` con campos, contextos, paginación y errores equivalentes a `categories`.

- La colección SHALL devolver los términos del tipo (`id`, `count`, `description`, `link`, `name`, `slug`, `taxonomy`, `meta` y `parent` cuando la taxonomía es jerárquica).
- SHALL emitir `X-WP-Total`, `X-WP-TotalPages` y `Link` con el total de términos de esa taxonomía.
- Un `id` de término inexistente o de otra taxonomía SHALL responder 404 con el código `rest_term_invalid`.

#### Scenario: Colección de términos

- **Given** una taxonomía `tema` asociada a `podcast`, con 7 términos y `rest_base = "temas"`
- **When** se solicita `GET /wp/v2/temas`
- **Then** la respuesta es 200 con los 7 términos, cada uno con `taxonomy: "tema"`
- **And** `X-WP-Total: 7`

#### Scenario: Término de otra taxonomía

- **Given** un término de `post_tag` con id 9 y la taxonomía `tema`
- **When** se solicita `GET /wp/v2/temas/9`
- **Then** la respuesta es 404 con código `rest_term_invalid`

### Requirement: Sin regresiones en las rutas builtin

Las rutas builtin SHALL conservar exactamente su patrón, métodos, precedencia y respuestas (cuerpo, cabeceras, códigos y errores) tras el cambio.

- El orden de precedencia entre literales y rutas con parámetros SHALL ser el mismo que antes del cambio.
- Las rutas deshabilitadas o condicionadas SHALL seguir devolviendo su error actual (404/501) sin cambios.
- Los tests existentes que validan rutas builtin SHALL pasar sin ser editados.

#### Scenario: Suite de rutas builtin

- **Given** el estado actual de `development`
- **When** se ejecuta `cargo test --workspace --all-features`
- **Then** todos los tests pasan sin modificar los tests existentes

#### Scenario: Ruta condicionada

- **Given** una ruta builtin gated por una condición del sitio que no se cumple
- **When** se solicita esa ruta
- **Then** responde con el mismo 404 o 501 que antes del cambio
