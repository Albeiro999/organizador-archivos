//! Abrir carpetas, archivos y páginas con el programa que corresponda.

use std::io;
use std::path::Path;

/// Abre una carpeta o un archivo como si la persona le hiciera doble clic.
pub fn abrir(_ruta: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Abre la carpeta que contiene a `ruta` y lo deja seleccionado.
pub fn mostrar_en_carpeta(_ruta: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Abre una dirección en el navegador. Solo acepta `https://`.
pub fn abrir_enlace(_url: &str) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}
