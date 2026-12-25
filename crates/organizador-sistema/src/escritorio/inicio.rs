//! Arrancar junto con la sesión.

use std::io;
use std::path::Path;

/// Si este sistema lo permite.
pub fn disponible() -> bool {
    false
}

/// Cómo está.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arranque {
    /// Va a arrancar con la sesión.
    Activo,
    /// No está configurado (o apunta a un programa que ya no existe).
    Inactivo,
    /// Está configurado, pero la persona lo deshabilitó desde el Administrador de tareas:
    /// solo ella lo puede volver a habilitar.
    Deshabilitado,
}

/// Cómo está ahora para el programa `exe`.
pub fn estado(_exe: &Path) -> Arranque {
    Arranque::Inactivo
}

/// Hace que `exe argumentos` arranque con la sesión de esta persona.
pub fn activar(_exe: &Path, _argumentos: &str) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Lo deja sin efecto.
pub fn desactivar() -> io::Result<()> {
    Ok(())
}
