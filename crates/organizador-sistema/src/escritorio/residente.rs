//! El proceso en segundo plano: ícono junto al reloj, avisos y un bucle que duerme hasta que
//! pasa algo.

use std::io;
use std::path::Path;
use std::time::Duration;

use super::instancia::Instancia;
use super::Identidad;

/// Un renglón del menú del ícono.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Renglon {
    /// Se puede elegir: llega como [`Evento::Menu`] con `id`.
    Opcion {
        /// Identificador.
        id: String,
        /// Lo que se lee.
        texto: String,
        /// Si se puede elegir.
        activa: bool,
    },
    /// Una línea que separa.
    Linea,
}

/// Un aviso del sistema.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Aviso {
    /// Primera línea.
    pub titulo: String,
    /// El resto.
    pub texto: String,
    /// Acción al tocar el aviso; llega como [`Evento::Aviso`].
    pub accion: String,
    /// Botones: texto y acción.
    pub botones: Vec<(String, String)>,
}

/// Lo que puede pasar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evento {
    /// Pasó el tiempo pedido.
    Tiempo,
    /// Doble clic (o clic) en el ícono.
    Icono,
    /// Se eligió una opción del menú.
    Menu(String),
    /// Se tocó un aviso o uno de sus botones.
    Aviso(String),
    /// Llegó un mensaje de otro proceso del programa.
    Mensaje(String),
    /// La sesión se cierra: hay que terminar ya.
    Terminar,
}

/// Qué hacer después de un evento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Siguiente {
    /// Dormir como mucho este tiempo.
    Esperar(Duration),
    /// Terminar el proceso.
    Salir,
}

/// Lo que se puede hacer mientras corre.
#[derive(Debug)]
pub struct Residente {}

impl Residente {
    /// Texto al pasar el mouse por el ícono.
    pub fn estado(&mut self, _texto: &str) {}

    /// Cambia el menú del ícono.
    pub fn menu(&mut self, _renglones: &[Renglon]) {}

    /// Muestra un aviso.
    pub fn avisar(&mut self, _aviso: &Aviso) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// Si este sistema puede mostrar un ícono junto al reloj.
pub fn disponible() -> bool {
    false
}

/// Muestra el ícono y llama a `al` con cada evento hasta que devuelva [`Siguiente::Salir`].
/// El primer evento es [`Evento::Tiempo`], apenas arranca.
pub fn correr(
    _identidad: &Identidad,
    _datos: &Path,
    _instancia: &Instancia,
    _al: &mut dyn FnMut(&mut Residente, Evento) -> Siguiente,
) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}
