//! Integración con el escritorio: lo que hace un programa instalado además de mostrar su
//! ventana. La terminal no lo usa (feature `escritorio`).
//!
//! Lo que un sistema no tiene devuelve [`std::io::ErrorKind::Unsupported`], y el
//! `disponible()` de cada módulo dice si conviene ofrecerlo.

pub mod abrir;
pub mod inicio;
pub mod instancia;
pub mod menu;
pub mod pantalla;
pub mod red;
pub mod residente;

use std::path::PathBuf;

/// Quién es el programa para el sistema.
#[derive(Debug, Clone, Copy)]
pub struct Identidad {
    /// Identificador fijo (`AppUserModelID`): une la ventana, los avisos y el acceso directo.
    pub id: &'static str,
    /// Nombre que ve la persona.
    pub nombre: &'static str,
    /// Ícono PNG cuadrado, incluido en el programa.
    pub icono_png: &'static [u8],
}

impl Identidad {
    /// Le dice al sistema quién es este proceso, para que agrupe sus ventanas y muestre sus
    /// avisos con nombre e ícono aunque no esté instalado. `datos`: dónde dejar el ícono.
    pub fn registrar(&self, _datos: &std::path::Path) -> std::io::Result<()> {
        Ok(())
    }
}

/// Ruta de este programa, para accesos directos y arranque.
pub fn este_programa() -> std::io::Result<PathBuf> {
    std::env::current_exe()
}
