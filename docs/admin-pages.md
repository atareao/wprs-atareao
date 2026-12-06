# Páginas de Administración de Atareao

## Qué
Este módulo implementa tres páginas de configuración en el área de administración de WordPress (`wp-admin/admin.php?page=atareao-*`): Matrix, PocketID y Mastodon. Estas páginas están registradas y gestionadas a través del SDK de Atareao.

## Ficheros implicados
*   `wp-content/plugins/atareao-functionality/src/admin_pages.rs`: Contiene la lógica de implementación y pruebas de las páginas de administración.
*   `wp-content/plugins/atareao-functionality/src/lib.rs`: Gestiona el cableado, incluyendo la función `register_admin_pages` que se ejecuta en el evento `load`.

## Cómo funciona
Las páginas se registran mediante `AdminPageMeta`, especificando el slug, títulos y la capacidad requerida (`capability: "manage_options"`). El *handler* utiliza `Arc<...>` para manejar la lógica.
*   **GET:** Renderiza el formulario de configuración, incluyendo un `notice=saved` tras un guardado exitoso.
*   **POST:** Verifica el nonce específico por página (ej. `atareao_matrix_manage`), parsea los datos, los guarda en `wp_options` y redirige.
*   **Seguridad:** La comprobación de capacidad (`manage_options`) se realiza tanto en el *dispatch* del SDK como dentro del *handler*.
*   **Configuración:** Los settings se almacenan como JSON en `wp_options` utilizando `#[serde(default)]` para permitir la evolución del esquema. La función `load_*` es tolerante a JSON crudo de migraciones (`Value::Array/Object`).
*   **Experiencia de usuario:** Se re-renderiza el formulario con el borrador POST si el guardado falla.

## Configuración y Variables
| Integración | Slug | Clave de Opción | Campos Clave |
| :--- | :--- | :--- | :--- |
| Matrix | `atareao-matrix` | `atareao_matrix_settings` | `homeserver`, `room_id`, `access_token`, `template` |
| PocketID | `atareao-pocketid` | `atareao_pocketid_settings` | `issuer_url`, `client_id`, `client_secret`, `redirect_uri` |
| Mastodon | `atareao-mastodon` | `atareao_mastodon_settings` | `instance_url`, `client_id`, `client_secret`, `access_token`, `webhook_secret`, `auto_toot` |

**Variables de seguridad:** La capacidad requerida es `manage_options`. Los nonces son `atareao_{matrix,pocketid,mastodon}_manage`. Los secretos se almacenan en `wp_options`.

## Cómo habilitar/desplegar
El plugin compilado registra automáticamente las páginas en el evento `load` de WordPress. Las páginas son accesibles desde `wp-admin` únicamente para usuarios con la capacidad `manage_options`.

## Decisiones
1.  Utilizar una opción JSON por integración para centralizar la configuración.
2.  Implementar un nonce único por página para mayor seguridad.
3.  Usar `serde(default)` para manejar la evolución del esquema de opciones.
4.  Deshabilitar el autoload de opciones que contienen secretos (`autoload: off`).
5.  Definir la capacidad constante `REQUIRED_CAP` (`manage_options`).

## Follow-ups (Pendientes de Implementación)
*   **m1:** Enmascarar secretos en el HTML (actualmente `type=password`, pero el `value` se muestra en claro).
*   **m4:** Recalcular `redirect_uri` en el servidor.
*   **m5:** Validar URLs al guardar la configuración.
*   **m7:** Usar helpers de escapado del SDK en lugar de la función `esc` propia.
*   **n1:** Extraer un *trait* común para los tres tríos (load/save/render/handler) para reducir la duplicación de código (aproximadamente 500 líneas).

---
*Fin de la documentación de las páginas de administración.*