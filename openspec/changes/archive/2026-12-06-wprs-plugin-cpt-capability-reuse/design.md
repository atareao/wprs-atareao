# Design

## Contrato modificado

`install_capability_map_with_flags(types: &[(name, singular, plural, map_meta_cap)])`

### Antes
Rechaza si `name|singular|plural ∈ POST_TYPES`.

### Después
1. Rechaza solo si `name ∈ POST_TYPES` (conflicto real de post type).
2. Si `singular ∈ POST_TYPES` (base de capacidad integrada):
   - localiza su `PostTypeCaps` integrado;
   - añade una entrada indexada por `name` con `capability_type = singular`
     y `cap = <caps integradas>`;
   - no crea entrada bajo `singular` (evita sombrear el integrado).
3. En otro caso, comportamiento actual (`dynamic_post_type(singular, plural)`).

## Notas

- `POST_TYPES` es `'static`; reutilizar el slice de caps no requiere leaks nuevos.
- El test es único por los `OnceLock` de proceso; la nueva aserción va dentro
  del mismo test de instalación.
- Sin cambios en `wprs-runtime::install_plugin_content` ni en `cpts.rs`.
