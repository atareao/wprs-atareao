# Spec Delta

## Purpose

Contrato de instalación del mapa de capacidades de tipos de contenido (CPT)
declarados por plugins, incluyendo CPT que reutilizan las capacidades de un
tipo integrado (WordPress `capability_type => 'post'`).

## ADDED Requirements

### Requirement: Reutilización de capacidades integradas en CPT dinámicos

El sistema SHALL permitir que un CPT dinámico declare como base de capacidad
(`capability_type`) el nombre de un tipo integrado (p.ej. `post`), reutilizando
su mapa de capacidades en lugar de abortar el arranque.

Un CPT cuyo **nombre** (`name`) coincida con un tipo integrado SHALL seguir
considerándose un conflicto.

#### Scenario: CPT con capability_type 'post' se instala sin error
- **GIVEN** la definición `(name="software", singular="post", plural="posts", map_meta_cap=false)`
- **WHEN** se llama `install_capability_map_with_flags` una vez por proceso
- **THEN** devuelve `Ok(())` y `post_type(b"software")` resuelve a las
  capacidades integradas de `post` (`edit_posts == "edit_posts"`,
  `capability_type == "post"`).

#### Scenario: Conflicto real por nombre de post type
- **GIVEN** la definición `(name="page", singular="page", plural="pages", true)`
- **WHEN** se llama `install_capability_map_with_flags`
- **THEN** devuelve `Err(ConflictsWithBuiltin { name: "page" })`.

#### Scenario: Instalación única por proceso se preserva
- **GIVEN** una instalación ya realizada
- **WHEN** se vuelve a llamar `install_capability_map_with_flags`
- **THEN** devuelve `Err(AlreadyInstalled)`.

#### Scenario: Arranque real con los cinco CPT de atareao-functionality
- **GIVEN** el registro de plugins compilados con `AtareaoFunctionalityPlugin`
- **WHEN** se ejecuta `install_plugin_content`
- **THEN** devuelve `Ok(())` y el binario `wprs --version` responde sin abortar.

## MODIFIED Requirements

<!-- Ninguna -->

## REMOVED Requirements

<!-- Ninguna -->
