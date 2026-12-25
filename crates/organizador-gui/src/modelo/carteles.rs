//! Lo que el programa le cuenta a la persona sin interrumpirla: un cartel abajo de la ventana.

use std::path::PathBuf;
use std::time::Instant;

use organizador_core::historial::Encontrado;

/// Con qué tono se dice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tono {
    /// Salió bien.
    Bien,
    /// Un dato.
    Nota,
    /// Algo para mirar.
    Aviso,
    /// Falló.
    Mal,
}

/// Lo que hace un botón de un cartel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accion {
    /// Abrir una carpeta en el explorador de archivos.
    Abrir(PathBuf),
    /// Volver atrás estas operaciones.
    Deshacer(Vec<String>),
    /// Devolver con otro nombre los que tienen su lugar ocupado.
    DevolverConOtroNombre(Vec<String>),
    /// Lo mismo con un solo archivo.
    DevolverUnoConOtroNombre(Encontrado),
    /// Ir al historial.
    VerHistorial,
    /// Abrir la Papelera.
    AbrirPapelera,
    /// Abrir una página.
    Enlace(String),
    /// Copiar un texto.
    Copiar(String),
    /// Crear la regla que se sugirió en la pestaña actual.
    CrearRegla,
    /// Sacar esto de «No mover nunca» en esa carpeta.
    VolverAMover {
        /// La carpeta, tal como está abierta.
        carpeta: PathBuf,
        /// Lo que se había agregado.
        que: String,
    },
    /// Volver a prender el proceso que cuida las carpetas.
    Reiniciar,
}

/// Un cartel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cartel {
    /// Para reemplazarlo o cerrarlo.
    pub id: u64,
    /// Tono.
    pub tono: Tono,
    /// Primera frase.
    pub texto: String,
    /// Lo demás.
    pub detalles: Vec<String>,
    /// Botones: texto y qué hacen.
    pub botones: Vec<(String, Accion)>,
    /// Se va solo a esta hora, si no hay nada que decidir.
    pub hasta: Option<Instant>,
}
