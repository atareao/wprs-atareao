---
# Spec: plugin `atareao-functionality` — rewrites y redirects (S2.1)

## Module
`wp-content/plugins/atareao-functionality/src/rewrites.rs` (nuevo) · `src/lib.rs` (`load`) · `src/cpts.rs`

## Contratos

```rust
/// Registra tags, permastruct, reglas, query vars y filtros. Llamado desde `Plugin::load`.
pub fn register<C: AtareaoContext>(cx: &mut C);

/// Filtro `post_type_link` para `capitulo`: sustituye `%tutorial_slug%`.
pub fn chapter_permalink(link: &str, tutorial_slug: Option<&str>) -> String;

/// Filtro `request`: redirects 301 por número y filtro de temporada.
pub fn on_request<C: AtareaoContext>(cx: &mut C, vars: PhpArray) -> PhpArray;
```

`lib.rs` deja de ser genérico sin bounds:
```rust
impl<C: AtareaoContext> Plugin<C> for AtareaoFunctionalityPlugin {
    fn meta(&self) -> PluginMeta { Self::plugin_meta() }
    fn load(&self, cx: &mut C) { rewrites::register(cx) }
    fn post_types(&self) -> Vec<PostTypeDef> { cpts::defs() }
}
```

## Mapa de URLs (verificado contra producción, 2026-12-05)
| Contenido | Single | Archivo |
|---|---|---|
| `tutorial` | `/tutorial/<slug>/` | `/tutoriales/` |
| `capitulo` | `/tutorial/<tutorial_slug>/<slug>/` | — |
| `aplicacion` | `/aplicacion/<slug>/` | `/aplicaciones/` |
| `podcast` | `/podcast/<slug>/` | `/podcast/` |
| `software` | `/software/<slug>/` | `/software/` |

Verificación en producción: `/tutoriales/`, `/aplicaciones/`, `/podcast/`, `/software/` → 200; `/podcast/temporada/1/` y `/2/` → 200; `/podcast/400/` y `/podcast/42/` → 301 al permalink del episodio; capítulo real: `/tutorial/tutorial-de-opencode/que-es-opencode-del-equipo-sst-a-165k-estrellas/`.

## Registro (`rewrites::register`)
```rust
// tag y query vars
cx.register_rewrite_tag("%tutorial_slug%", "([^/]+)", "tutorial_slug=");
cx.register_query_var("tutorial_slug");
cx.register_query_var("chapter");
cx.register_query_var("episode_number");
cx.register_query_var("season");

// El permastruct de `capitulo` no se registra aquí: el core S2.0 lo deriva
// de `PostTypeDef.rewrite_slug = "tutorial/%tutorial_slug%"`. El plugin sólo
// aporta el tag `%tutorial_slug%` que ese permastruct necesita.

// reglas top, en este orden
cx.register_rewrite_rule(
    r"^tutorial/([^/]+)/([0-9]+)/?$",
    "index.php?chapter=$matches[2]&tutorial_slug=$matches[1]",
    "top",
);
cx.register_rewrite_rule(
    r"^podcast/temporada/([0-9]+)/?$",
    "index.php?post_type=podcast&season=$matches[1]",
    "top",
);
cx.register_rewrite_rule(
    r"^podcast/([0-9]+)/?$",
    "index.php?episode_number=$matches[1]",
    "top",
);
```
Los archivos y los singles los genera el core desde `PostTypeDef` (S2.0): el plugin sólo declara en `cpts.rs` `archive_slug` (`tutoriales`, `aplicaciones`) y `map_meta_cap`.

## Filtros
- **`post_type_link`** (`capitulo`): sustituye `%tutorial_slug%` por el slug del tutorial padre. Resolución del padre: meta `tutorial-id`; si falta, `post_parent`. Si no se resuelve, el tag se deja intacto (no se inventan URLs). El padre resuelto debe ser de tipo `tutorial`; si no lo es, se intenta `post_parent` y, si tampoco resuelve, el tag se deja intacto.
- **`request`**, en este orden:
  1. `chapter` presente → tutorial por `tutorial_slug` (`host_query_posts` con `slug`) y capítulo por meta `numero-capitulo = chapter` + `tutorial-id = tutorial_id`; si existe → `host_redirect(permalink, 301)`.
  2. `episode_number` presente → podcast por meta `number` → `host_redirect(permalink, 301)`.
  3. `season` presente → añade `meta_key = "season"` y `meta_value = <n>` a las vars y devuelve el array (el archivo filtra por meta).
- Los callbacks deben devolver las `vars` sin cambios salvo el caso 3.

## `map_meta_cap`
`cpts.rs`: `map_meta_cap = true` sólo en `tutorial`; `false` en `capitulo`, `aplicacion`, `podcast` y `software` (igual que el legacy).

## Scenarios (BDD)
1. **Redirect de capítulo**: Given tutorial `linux-basico` (ID 42) y capítulo ID 100 con `numero-capitulo=3`, `tutorial-id=42`, `post_name=capitulo-3`; When `GET /tutorial/linux-basico/3/`; Then 301, `Location: /tutorial/linux-basico/capitulo-3/`, body vacío.
2. **Capítulo inexistente**: When `GET /tutorial/linux-basico/9/` sin `numero-capitulo=9`; Then 404, sin redirect y sin 500.
3. **Single de tutorial**: When `GET /tutorial/linux-basico/`; Then 200 y single del tutorial (la regla numérica no lo captura).
4. **Permalink de capítulo**: When `GET /tutorial/linux-basico/capitulo-3/`; Then 200 y `get_permalink(100)` = esa URL con `%tutorial_slug%` resuelto.
5. **Archivo por temporada**: Given 5 episodios con `season=2`; When `GET /podcast/temporada/2/`; Then 200, `is_post_type_archive("podcast")`, `get_query_var("season") == "2"` y sólo esos 5 episodios.
6. **Redirect de episodio**: Given podcast ID 200 con meta `number=42`; When `GET /podcast/42/`; Then 301 al permalink de 200.
7. **Temporada vacía**: When `GET /podcast/temporada/9/` sin episodios; Then 200 con archivo vacío (nunca 404).
8. **Archivos**: When `GET /tutoriales/` y `GET /aplicaciones/`; Then 200 con `is_post_type_archive` y `get_post_type_archive_link` devolviendo esos slugs.
9. **Capacidades**: Then `map_meta_cap` es `true` sólo para `tutorial`.

## Casos límite
- Slug con guiones/unicode → `([^/]+)` y urldecode del core.
- Número con ceros (`03`) → 3 (parseo entero).
- Tutorial llamado `temporada` no rompe `/podcast/temporada/2/`: la regla de podcast es más específica y va en `top`.
- `/podcast/temporada/abc/` no matchea la regla (regex numérica) → 404.
- Capítulo o episodio con `post_name` numérico (p. ej. `3` / `42`) → el redirect no se emite: el destino volvería a matchear la regla numérica y provocaría un bucle 301. Un contenido así no es servible con este mapa.
- Capítulo legado sin `post_parent` ni meta `tutorial-id` que caiga más allá de los 200 primeros candidatos con el mismo `numero-capitulo`: el redirect no se emite (404 en vez de 301). Aceptado porque el legacy puebla `post_parent`/`tutorial-id` y el desempate real es por meta.
- `number` de episodio repetido entre temporadas: el redirect va al primero por `menu_order, ID`; la URL no codifica temporada, así que la ambigüedad es la del legacy.

## Non-Goals
- Taxonomía `season`: el legacy usa post meta.
- Feeds por temporada.
- Redirects de URLs del WordPress antiguo (`.html`, IDs de adjuntos): fase de migración de contenido.
---