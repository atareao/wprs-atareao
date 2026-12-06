# OpenGist Block: Funcionalidad y Migración
## 💡 Qué es y a qué reemplaza
El bloque `atareao/opengist` es un componente de renderizado server-side (SSR) que permite incrustar contenido de OpenGist directamente en el sitio. Reemplaza la funcionalidad legacy implementada en PHP (`atareao-functionality`), migrando la lógica a Rust (`wprs-atareao`) para aprovechar la seguridad, el rendimiento y la integración con el runtime de WordPress (WPRS).

## 📚 Ficheros implicados
Los archivos clave en el plugin Rust son:
*   `src/opengist.rs`: Contiene la lógica principal (pipeline, fetch, render).
*   `src/context.rs`: Define `AtareaoContext`, ahora exigiendo `WprsCfContext + WprsSecurityContext + wprs_http_client::HttpContext`.
*   `src/test_support.rs`: Soporte para pruebas de integración.
*   `src/lib.rs`: Punto de entrada del plugin.
*   `Cargo.toml`: Define dependencias y metadatos del plugin.
*   `openspec/changes/atareao-migration/specs/plugin-opengist/spec.md`: Contrato de la migración.

## ⚙️ Cómo funciona (Flujo de ejecución)
El proceso se inicia desde `Plugin::load` y se registra un callback dinámico en WPRS.

```mermaid
flowchart LR
    A[Bloque cargado: Atributos] --> B(parse_opengist_attributes);
    B --> C{resolve_opengist_config};
    C -- Config OK --> D{is_host_allowed/is_internal_host};
    D -- Permitido --> E(fetch_gist_files_with);
    E -- Éxito --> F[Render Gist HTML (Terminal UI)];
    E -- Fallo (Timeout/404) --> G[Render Embed Script (noscript)];
    D -- No Permitido/Interno --> H[Placeholder: "Servidor no permitido"];
    C -- Config Incompleta --> I[Placeholder: "Configuración incompleta"];
```

**Puntos de Placeholder/Embed:**
*   **Placeholder:** Se muestra si la configuración (`username`, `gistId`, etc.) es incompleta (I) o si el servidor efectivo (opciones del sitio) es interno/no permitido (H).
*   **Embed Script:** Se usa como fallback si el fetch falla (timeout, 404) pero el host es permitido (G).

## 🔑 Variables y Configuración
### Atributos del Bloque (`block.json`)
| Atributo | Descripción |
| :--- | :--- |
| `server` | URL del servidor OpenGist. Solo se honra si ya está pre-aprobada en la allowlist; si no (o si es un host interno), se usa el servidor por defecto de las opciones. |
| `username` | Usuario de OpenGist. |
| `gistId` | ID del gist (requerido). |
| `file` | Filtro por nombre de archivo exacto; vacío = todos. |
| `theme` | `auto` \| `light` \| `dark`; cualquier valor desconocido se resuelve a `auto`. |

### Opciones del Sitio (`wp_options`)
| Opción | Descripción |
| :--- | :--- |
| `atareao_opengist_server` | Servidor por defecto (también forma parte de la allowlist). |
| `atareao_opengist_username` | Usuario por defecto. |
| `atareao_opengist_allowed_hosts` | Lista de hosts/URLs permitidos (separados por coma o salto de línea). **Estricta:** además del servidor por defecto, solo los hosts de esta lista son válidos. Una entrada sin esquema se admite solo por `https`, y una entrada sin puerto solo casa con URLs sin puerto (`:8443` debe declararse explícitamente). |

**Nota sobre Puertos:** La comparación de puertos es **exacta**. Una entrada sin puerto solo coincide con una URL sin puerto (ej: `https://host` vs `https://host:8443`).

## 🛡️ Seguridad
*   **SSRF:** Implementado mediante `normalize_host` y `is_internal_host` (RFC1918, RFC6598, link-local, etc.). La defensa en profundidad es `wp_safe_remote_get` (resuelve DNS y filtra rangos).
*   **Allowlist:** Construida **solo** desde `atareao_opengist_server` y `atareao_opengist_allowed_hosts`. El atributo `server` solo es honrado si ya está en la lista de opciones.
*   **Límites:** Timeout de 10s, redirección deshabilitada (`redirection: Some(0)`), límite de respuesta de 2 MiB.
*   **XSS:** Contenido raw está escapado a entidades HTML (`<`, `>`, `&`, `"`, `'`) antes del render.
*   **Trampa Operativa:** Un host permitido en un puerto distinto de 80/443/8080 puede ser rechazado por `wp_http_validate_url` y caer siempre a embed.

## 🚀 Habilitación y Despliegue
1.  **Registro:** El plugin se registra en `Plugin::load` mediante `wprs_sdk::hooks::add_filter_dynamic(cx, "render_block_atareao/opengist", 10, 3, ...)`.
2.  **Requisito de Contexto:** El host que instancia el plugin debe implementar `HttpContext` (el runtime WPRS lo provee).
3.  **Opciones:** Asegurar que `atareao_opengist_server`, `atareao_opengist_username` y `atareao_opengist_allowed_hosts` estén configurados.

## ⚖️ Decisiones Clave
*   **Cliente HTTP:** Se usa el cliente HTTP del workspace (`WpGistFetcher` sobre `wp_safe_remote_get`) en lugar de `reqwest` (motivo: el runtime ya expone `wp_safe_remote_get` con validación SSRF y `pre_http_request` testeable).
*   **Allowlist:** No hay auto-aprobación del atributo `server`; solo se honra si ya está en la lista de opciones.
*   **Puertos:** Coincidencia exacta de puerto.
*   **UI:** El toggle se delega en `view.js` (usando `closest` y `data-filename`), eliminando el uso de `onclick` inline (cumpliendo con CSP estricta).

## ⏭️ Follow-ups (Deuda)
*   **i18n:** Las etiquetas `Expand`/`Collapse` son fijas en inglés (legacy las traducía con `__()`).
*   **Estilo de Bloque:** Pendiente la implementación del estilo de bloque de extensión y `sync_block_styles`.
*   **Encolado en Temas:** Pendiente el encolado de assets del plugin en temas de bloque (`assets_on_demand` aún no lo soporta).
*   **EditorScript:** Pendiente el encolado de `editorScript` registrados (solo en `enqueue_block_editor_assets` para admin).
*   **i18n Expand/Collapse:** Pendiente la internacionalización de las etiquetas de expansión/colapso.
*   **Contexto:** Evaluar separar `AtareaoHttpContext` si aparecen hosts sin HTTP.
*   **Truncado silencioso:** `limit_response_size` recorta a 2 MiB sin devolver error ni marcador; un fichero mayor se renderiza truncado sin aviso.
*   **DNS rebinding:** La allowlist valida el host lógico de la URL, no la IP finalmente resuelta; la barrera de red es `wp_safe_remote_get` → `wp_http_validate_url`, que resuelve DNS y filtra rangos restringidos.
*   **Rangos IPv6 exóticos:** `is_internal_host` no cubre 100::/64 (discard), ni ORCHID 2001:10::/28 / 2001:20::/28; no son alcanzables por DNS público normal.

## 📝 Resumen
Este cambio migra la funcionalidad OpenGist a Rust, reforzando la seguridad (SSRF, allowlist estricta) y la robustez (cliente HTTP del workspace, fallbacks definidos).