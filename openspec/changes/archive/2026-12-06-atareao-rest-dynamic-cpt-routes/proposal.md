# Proposal

## Why

Un CPT o una taxonomía registrados por un plugin ya aparecen en `/wp/v2/types` y en `/wp/v2/taxonomies` con su `rest_base`, pero sus rutas de colección e ítem (`/wp/v2/<rest_base>` y `/wp/v2/<rest_base>/<id>`) no existen y responden 404. El editor de bloques (Gutenberg) pide la colección del post type para listar y editar contenido, así que hoy no puede editar ni consultar los CPTs dinámicos; es el follow-up T0.14 declarado en la R2 de `wprs-sdk-content-registry`.

## What Changes

- La tabla de rutas REST deja de ser únicamente la constante generada `routes::ROUTES` y pasa a componerse en runtime como `builtins + rutas de CPTs/taxonomías registrados` con `show_in_rest` y `rest_base`.
- Se introduce una identidad de ruta explícita (`RouteEntry`: patrón + métodos + origen `Builtin | PostType | Taxonomy`) que sustituye al índice de `routes::ROUTES` como identidad en el pipeline.
- `PostType` deja de ser 100 % `&'static` para poder construirse desde el registro de contenido; los builtin conservan su comportamiento actual.
- Handlers, permissions y validators de posts y terms pasan a ser genéricos sobre `rest_base`, resolviendo el `PostType` al atender la petición, en vez de estar duplicados por tipo.
- La validación de params usa la tabla genérica del controlador cuando la ruta no es builtin.
- `/wp/v2/types` y `/wp/v2/taxonomies` solo anuncian `wp:items` cuando la ruta existe realmente.
- Sin **BREAKING** changes: las rutas builtin mantienen patrón, métodos, precedencia y respuestas byte a byte.

## Capabilities

### New Capabilities

- `wprs-rest/dynamic-routes`: rutas REST de colección e ítem generadas en runtime para CPTs y taxonomías registrados, con la misma semántica (campos, contexto, paginación, filtros, escritura y errores) que sus equivalentes builtin, y anuncio honesto en `/wp/v2/types` y `/wp/v2/taxonomies`.

### Modified Capabilities

- Ninguna. La spec `wprs-sdk-content-registry` vive en el change aún no archivado `atareao-migration`, no en `openspec/specs/`, así que no se puede declarar un `MODIFIED` sobre ella. Su requirement **R2** (línea 112) dice literalmente que las rutas de colección e ítem «no existen todavía: es el follow-up T0.14»; al archivar `atareao-migration` habrá que actualizar ese texto para reflejar que este change ya las implementa. Se deja constancia aquí como tarea de sincronización, no como delta de este change.

## Impact

- **Código afectado**: `crates/wprs-rest` (`routes.rs`, `lib.rs`, `handlers.rs`, `params.rs`, `type_objects.rs`, `endpoints/wp_rest_posts_controller/read.rs`, `endpoints/wp_rest_terms_controller/read.rs`).
- **Dependencias**: `crates/wprs-model` se consume en **solo lectura** (registry de post types/taxonomías). No se añaden dependencias externas nuevas.
- **Tests**: nuevos tests unitarios en el crate y de integración con un plugin que registre un CPT (`atareao/podcast`); los tests existentes de rutas builtin no se editan y deben seguir pasando.
- **APIs públicas**: sin cambios para rutas builtin. Se añaden rutas y respuestas nuevas para CPTs/taxonomías dinámicos. Sin breaking changes para clientes existentes.
- **Rendimiento**: la tabla de rutas se compila una sola vez por proceso desde el registro, que es inmutable tras el arranque de plugins; no hay recompilación por petición.
