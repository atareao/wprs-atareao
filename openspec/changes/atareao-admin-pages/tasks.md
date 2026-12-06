# Tasks

## 1. Registro y seguridad
- [x] 1.1 Registrar las 3 páginas (`atareao-matrix`, `atareao-pocketid`, `atareao-mastodon`) vía `register_admin_page` (`AdminPageMeta`/`AdminPageRegistration`).
- [x] 1.2 Capability `manage_options` (`REQUIRED_CAP`) en las metas y en el check interno de los 3 handlers (403 si no).
- [x] 1.3 Nonce por página (`atareao_{matrix,pocketid,mastodon}_manage`) verificado en POST antes de parsear/escribir (403 si inválido/expirado).
- [x] 1.4 Settings como JSON en `wp_options` con `#[serde(default)]` (evolución de esquema sin perder config).
- [x] 1.5 `load_*` tolerante a JSON crudo preexistente (`Value::Array`/`Object`) con `tracing::warn!` en fallback.
- [x] 1.6 Autoload `off` (`PhpValue::Bool(false)`) para opciones con secretos.

## 2. Handlers y render
- [x] 2.1 GET: formulario + aviso `notice=saved`.
- [x] 2.2 POST: verificar nonce → parsear → guardar → redirigir a `admin.php?page=…&notice=saved`.
- [x] 2.3 Re-render con el borrador del POST ante error de guardado (no perder lo escrito).
- [x] 2.4 Escapado HTML de todos los valores dinámicos (notice, error, `value=`, etc.).

## 3. Verificación
- [x] 3.1 Tests: registro, capability (GET y POST), nonce inválido/cruzado, round-trip (incl. `auto_toot=false`), error de save con re-render, escapado XSS, JSON crudo.
- [x] 3.2 `cargo test/clippy/fmt` del plugin y `cargo test --workspace --all-features` en verde.
- [x] 3.3 `@rust-reviewer` (APTO CON CAMBIOS) y correcciones aplicadas (M1/M2/M3, m2/m3/m6).

## 4. Docs y entrega
- [x] 4.1 Artefactos OpenSpec (`proposal`, `specs/plugin-admin-pages`, `design`, `tasks`) válidos.
- [x] 4.2 `plans/PLAN-005.md`.
- [x] 4.3 `docs/admin-pages.md`.
- [x] 4.4 PR a `development` (refs #17): #18.

## 5. Follow-ups (no implementados)
- [ ] 5.1 Enmascarar secretos en el HTML (hoy `type=password` pero `value` en claro).
- [ ] 5.2 Recalcular `redirect_uri` de PocketID en servidor (no confiar en el POST `readonly`).
- [ ] 5.3 Validar URLs (`homeserver`, `issuer_url`, `instance_url`) al guardar.
- [ ] 5.4 Sustituir `esc` propio por helpers de escapado del SDK.
- [ ] 5.5 Extraer trait común para los 3 tríos (load/save/render/handler) y reducir duplicación.
