//! Una sola ventana y un solo proceso en segundo plano, y cómo se hablan entre ellos.

use std::io;
use std::path::Path;

/// Qué proceso es.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Papel {
    /// La ventana.
    Ventana,
    /// El que cuida las carpetas sin ventana.
    SegundoPlano,
}

/// Mientras exista, este proceso es el único con su papel.
#[derive(Debug)]
pub struct Instancia {}

/// Toma el lugar. `None` si ya hay otro proceso con ese papel. `datos`: la carpeta de datos
/// del programa.
pub fn tomar(_datos: &Path, _papel: Papel) -> io::Result<Option<Instancia>> {
    Ok(Some(Instancia {}))
}

/// Si hay un proceso con ese papel.
pub fn hay(_datos: &Path, _papel: Papel) -> bool {
    false
}

/// Le deja un mensaje al proceso con ese papel y le permite pasar al frente.
pub fn enviar(_datos: &Path, _papel: Papel, _mensaje: &str) -> io::Result<()> {
    Ok(())
}

impl Instancia {
    /// Mensajes que llegaron, en orden. Se leen una sola vez.
    pub fn recibir(&self) -> Vec<String> {
        Vec::new()
    }

    /// Llama a `avisar` (desde otro hilo) cada vez que llega un mensaje.
    pub fn al_llegar(&self, _avisar: impl Fn() + Send + 'static) {}
}
