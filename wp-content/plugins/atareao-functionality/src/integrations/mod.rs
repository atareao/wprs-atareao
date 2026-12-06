//! Integraciones externas del plugin.
//!
//! `matrix` entrega los mensajes del formulario de contacto y alberga la
//! configuración canónica que comparte la página de administración. `settings`
//! centraliza la decodificación de opciones JSON para que no haya dos copias.

pub mod matrix;
pub(crate) mod settings;
