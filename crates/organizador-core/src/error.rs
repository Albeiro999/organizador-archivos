//! Errores del núcleo. Cada variante corresponde a una excepción del original en Python.

use std::io;

/// Error de cualquier operación del núcleo.
///
/// El mensaje (`Display`) está en español y es el mismo que mostraba la versión
/// en Python, así que se puede mostrar tal cual al usuario.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// La carpeta indicada no se puede organizar (`CarpetaInvalida` en Python).
    #[error("{0}")]
    CarpetaInvalida(String),
    /// Modo de ordenamiento desconocido (`ValueError` en Python).
    #[error("Modo desconocido: {} (opciones: tipo, fecha, tipo-fecha)", crate::nucleo::repr_str(.0))]
    ModoDesconocido(String),
    /// Error al buscar o leer operaciones del historial (`HistorialError`).
    #[error("{0}")]
    Historial(String),
    /// No se puede hacer lo pedido, por ejemplo deshacer algo ya deshecho
    /// (`OperacionInvalida` en el controlador).
    #[error("{0}")]
    OperacionInvalida(String),
    /// Error de entrada/salida (`OSError` en Python).
    #[error("{}", crate::nucleo::strerror(.0))]
    Io(#[from] io::Error),
}

/// Resultado con el error del núcleo.
pub type Resultado<T> = Result<T, Error>;
