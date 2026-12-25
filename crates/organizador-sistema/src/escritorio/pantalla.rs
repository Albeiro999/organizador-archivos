//! La pantalla, las preferencias visuales del sistema y el marco de la ventana.

/// Lugar libre del monitor donde se va a abrir la ventana, sin la barra de tareas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zona {
    /// Ancho en puntos (ya dividido por la escala).
    pub ancho: f32,
    /// Alto en puntos.
    pub alto: f32,
    /// Escala del monitor (1.0, 1.25, 1.5...).
    pub escala: f32,
}

/// Lugar libre del monitor donde está el mouse, si el sistema lo informa.
pub fn zona_util() -> Option<Zona> {
    None
}

/// `false` si la persona pidió al sistema que no haya animaciones.
pub fn animaciones() -> bool {
    true
}

/// Pinta la barra de título de los colores del programa (Windows 11; en Windows 10 solo
/// elige clara u oscura). `ventana` es el `HWND`.
pub fn pintar_barra(_ventana: isize, _fondo: [u8; 3], _texto: [u8; 3], _oscuro: bool) {}
