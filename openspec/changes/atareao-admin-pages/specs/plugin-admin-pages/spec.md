# Spec Delta

## Purpose

This capability defines the contract for registering and managing administrative configuration pages for atareao integrations (Matrix, PocketID, Mastodon) within the WordPress admin interface.

## ADDED Requirements

### Requirement: Matrix page registration and settings management
The system SHALL allow registration of the Matrix admin page (`atareao-matrix`) and manage its settings (`homeserver`, `room_id`, `access_token`, `template`).

#### Scenario: Successful Matrix page load
- **WHEN** a user with `manage_options` capability navigates to `/wp-admin/admin.php?page=atareao-matrix`
- **THEN** the page renders the configuration form and displays `notice=saved` if settings were recently saved.

#### Scenario: Successful Matrix settings save
- **WHEN** a user submits the Matrix settings form with valid nonce and data
- **THEN** the settings are saved to `wp_options` under `atareao_matrix_settings` and the user is redirected with `notice=saved`.

### Requirement: PocketID page registration and settings management
The system SHALL allow registration of the PocketID admin page (`atareao-pocketid`) and manage its settings (`issuer_url`, `client_id`, `client_secret`, `redirect_uri`).

#### Scenario: Successful PocketID page load
- **WHEN** a user with `manage_options` capability navigates to `/wp-admin/admin.php?page=atareao-pocketid`
- **THEN** the page renders the configuration form and displays `notice=saved` if settings were recently saved.

#### Scenario: Successful PocketID settings save
- **WHEN** a user submits the PocketID settings form with valid nonce and data
- **THEN** the settings are saved to `wp_options` under `atareao_pocketid_settings` and the user is redirected with `notice=saved`.

### Requirement: Mastodon page registration and settings management
The system SHALL allow registration of the Mastodon admin page (`atareao-mastodon`) and manage its settings (`instance_url`, `client_id`, `client_secret`, `access_token`, `webhook_secret`, `auto_toot`).

#### Scenario: Successful Mastodon page load
- **WHEN** a user with `manage_options` capability navigates to `/wp-admin/admin.php?page=atareao-mastodon`
- **THEN** the page renders the configuration form and displays `notice=saved` if settings were recently saved.

#### Scenario: Successful Mastodon settings save
- **WHEN** a user submits the Mastodon settings form with valid nonce and data
- **THEN** the settings are saved to `wp_options` under `atareao_mastodon_settings` and the user is redirected with `notice=saved`.

## MODIFIED Requirements

<!-- No existing capabilities are being modified; this is a new feature. -->

## REMOVED Requirements

<!-- No requirements are being removed. -->