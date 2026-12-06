# Proposal

## Why

Desde que `atareao-functionality` (S1) registra sus 5 CPT con
`capability_type = ("post", "posts")` y el plugin se compila en el binario
`wprs`, `main()` aborta SIEMPRE en `install_plugin_content()`:

```
wprs: auth: content type name conflicts with a built-in type: post
```

`crates/wprs-auth/src/capabilities.rs::install_capability_map_with_flags`
trata cualquier coincidencia de `name`, `singular` o `plural` con un tipo
integrado como conflicto. Pero reutilizar `capability_type => 'post'` es el
comportamiento **estándar** de WordPress para heredar las capacidades de
`post`. El binario v1.1.0 queda inoperable (ni `--version`).

Issue: #46.

## What Changes

En `install_capability_map_with_flags`:

1. Rechazar (`ConflictsWithBuiltin`) **solo** cuando el nombre del post type
   (`name`) coincide con un tipo integrado.
2. Si la base de capacidad (`singular`) coincide con un tipo integrado
   (p.ej. `post`), **reutilizar** las capacidades del integrado añadiendo una
   entrada indexada por `name` que apunta a esas caps, sin duplicar ni error.
3. Mantener sin cambios la generación dinámica para el resto de casos.

## Capabilities

### New Capabilities

- `wprs-auth`: contrato de instalación del mapa de capacidades de CPT
  dinámicos con reutilización de capacidades integradas.

### Modified Capabilities

<!-- Ninguna -->

## Impact

- `crates/wprs-auth/src/capabilities.rs` (lógica + tests).
- Desbloquea arranque del binario y la validación manual de #37.
- Requiere hotfix `v1.1.1` para re-publicar artefactos funcionales.
