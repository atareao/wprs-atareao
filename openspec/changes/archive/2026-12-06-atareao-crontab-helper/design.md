# Design

## Context

La implementación se basa en la infraestructura de `atareao/opengist` (PR #16) para el registro de bloques y assets. La motivación es la necesidad de una funcionalidad de crontab nativa en Gutenberg (ver proposal.md).

## Goals / Non-Goals

**Goals:**
- Entregar el bloque `atareao/crontab-helper` funcional y seguro.
- Asegurar la visualización de la expresión (SSR) y el cálculo de próximas ejecuciones (cliente).
- Mantener la autonomía de la funcionalidad sin dependencias externas de red.

**Non-Goals:**
- Refactorización de la infraestructura de `atareao/opengist`.
- Solución definitiva de las decisiones D1-D3 (ya aprobadas, pero su implementación es el foco).

## Decisions

**D1 (Librerías JS):** Se vendoriza `cronstrue` para la descripción y se implementa un calculador propio acotado en JS. Razón: Control total sobre la seguridad y el tamaño del bundle, evitando dependencias externas de red. Alternativa (`cron-parser`) descartada por complejidad de vendorización y tamaño.
**D2 (SSR vs cliente):** SSR (Rust) pinta la expresión estática para SEO; `view.js` calcula y pinta las próximas N en cliente. Razón: Optimización de carga inicial y aprovechamiento de la TZ del navegador.
**D3 (Timezone):** Por defecto, se usa la TZ del navegador. El atributo `timezone` se documenta, pero el cálculo primario es cliente-side. Razón: Mejor experiencia de usuario local sin forzar una TZ global.
**D4 (Handles de Assets):** El contrato de assets se amplió de 4 a 6 handles (`cronstrue` + `cron.js` compartidos entre editor y front), necesario para la librería compartida.

## Risks / Trade-offs

[Risk] La precisión del cálculo depende de la TZ del navegador. → Mitigación: Documentar claramente que el atributo `timezone` es opcional y el navegador prevalece.
[Risk] Tamaño de `cronstrue` en el bundle. → Mitigación: El calculador propio acotado minimiza el impacto.

## Migration Plan

1. Implementar el contrato de assets y el registro del bloque.
2. Desarrollar la lógica de validación de expresión (RED).
3. Implementar el flujo SSR + `view.js` (GREEN).
4. Realizar pruebas de integración y documentación.