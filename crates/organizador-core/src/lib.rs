//! Núcleo del organizador de archivos.
//!
//! - [`categorias`]: tabla de categorías y extensiones.
//! - [`nucleo`]: planificar, aplicar y deshacer (sin imprimir nada).
//! - [`historial`]: operaciones guardadas como JSON (compatible con la versión Python).
//! - [`controlador`]: API de alto nivel pensada para una interfaz gráfica.
//!
//! Todos los tipos de datos son `Send`, así que se pueden usar desde un hilo de trabajo.
#![forbid(unsafe_code)]

pub mod categorias;
pub mod controlador;
pub mod error;
pub mod fnmatch;
pub mod historial;
pub mod nucleo;
pub mod rutas;
pub mod unicode;
mod unicode_datos;

pub use error::{Error, Resultado};
