//! La opción «Ordenar con Organizador» al hacer clic derecho en una carpeta.

use std::io;
use std::path::Path;

/// Si este sistema lo permite.
pub fn disponible() -> bool {
    false
}

/// Si está puesta y apunta a `exe`.
pub fn activo(_exe: &Path) -> bool {
    false
}

/// La agrega para esta persona. Al elegirla se ejecuta `exe "<carpeta>"`.
pub fn activar(_exe: &Path, _texto: &str) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// La quita.
pub fn desactivar() -> io::Result<()> {
    Ok(())
}
