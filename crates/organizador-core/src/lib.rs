//! Núcleo del organizador de archivos.
//!
//! - [`categorias`], [`olfato`], [`clasificar`], [`reglas`]: a qué carpeta va cada archivo.
//! - [`fechas`]: de cuándo es, para ordenar por fecha.
//! - [`protegidos`], [`grupos`], [`lugares`]: qué no se toca y qué tiene que quedar junto.
//! - [`nucleo`]: planificar, aplicar y deshacer (sin imprimir nada).
//! - [`historial`]: operaciones guardadas, recuperación y búsqueda.
//! - [`controlador`]: varias carpetas a la vez; lo que usan las interfaces.
//! - [`duplicados`], [`automatico`]: apartar copias y mantener carpetas ordenadas.
//!
//! Todos los tipos de datos son `Send`, así que se pueden usar desde un hilo de trabajo.
#![forbid(unsafe_code)]

pub mod apartadas;
pub mod automatico;
pub mod categorias;
pub mod clasificar;
pub mod controlador;
pub mod disco;
pub mod duplicados;
pub mod error;
pub mod fechas;
pub mod fnmatch;
pub mod grupos;
pub mod historial;
mod lector;
pub mod lugares;
pub mod nucleo;
pub mod olfato;
pub mod protegidos;
pub mod reglas;
pub mod rutas;
pub mod textos;
pub mod unicode;
mod unicode_datos;

pub use error::{Error, Resultado};
