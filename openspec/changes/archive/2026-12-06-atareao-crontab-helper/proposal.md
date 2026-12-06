# Proposal

## Why

Este bloque resuelve la necesidad de integrar la funcionalidad de crontab en Gutenberg, permitiendo a los usuarios definir expresiones cron y visualizar las próximas ejecuciones de manera nativa, mejorando la usabilidad de la funcionalidad en el editor y en el frontend.

## What Changes

Se introduce el bloque `atareao/crontab-helper` y su infraestructura de assets. Se implementa un flujo SSR + cliente para el cálculo de próximas ejecuciones. Se utiliza una estrategia de vendorización de librerías JS (cronstrue + calculador propio) para asegurar la autonomía y seguridad.

## Capabilities

### New Capabilities
- `plugin-blocks/crontab-helper`: Implementación del bloque Gutenberg `atareao/crontab-helper` con soporte para expresiones cron, visualización de próximas ejecuciones y definición de assets.

### Modified Capabilities
- (Ninguna)

## Impact

Afecta a `crates/wprs-sdk/src/plugin.rs` (registro de bloques/assets) y a la capa de frontend/editor de Gutenberg (`wp-content/plugins/atareao-functionality/blocks/opengist/`).