//! Errores del núcleo. El mensaje (`Display`) está en español y se puede mostrar tal cual.

use std::io;

/// Error de cualquier operación del núcleo.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// La carpeta indicada no se puede organizar.
    #[error("{0}")]
    CarpetaInvalida(String),
    /// Modo de ordenamiento desconocido.
    #[error("Modo desconocido: {} (opciones: tipo, fecha, tipo-fecha)", crate::nucleo::repr_str(.0))]
    ModoDesconocido(String),
    /// Error al buscar o leer operaciones del historial.
    #[error("{0}")]
    Historial(String),
    /// No se puede hacer lo pedido, por ejemplo deshacer algo ya deshecho.
    #[error("{0}")]
    OperacionInvalida(String),
    /// Otra ventana o el modo automático está moviendo archivos.
    #[error("Organizador ya está moviendo archivos. Esperá a que termine y volvé a intentar.")]
    Ocupado,
    /// La carpeta de la operación no se puede abrir ahora (disco o red desconectados).
    /// No se tocó nada: ni los archivos ni el historial.
    #[error("La carpeta '{0}' no está disponible. Si es de un pendrive, un disco externo o la red, conectalo; si le cambiaste el nombre, volvé a ponerle el que tenía.")]
    NoDisponible(String),
    /// No se pudo preparar el historial, así que no se movió ningún archivo.
    #[error(
        "No se movió ningún archivo: no se pudo guardar el historial para poder deshacer ({0})."
    )]
    SinHistorial(String),
    /// La persona cambió de idea mientras se analizaba la carpeta.
    #[error("Se canceló el análisis.")]
    Cancelado,
    /// Error de entrada/salida.
    #[error("{}", crate::textos::strerror(.0))]
    Io(#[from] io::Error),
}

/// Resultado con el error del núcleo.
pub type Resultado<T> = Result<T, Error>;
