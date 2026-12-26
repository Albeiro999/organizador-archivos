//! La pantalla, las preferencias visuales del sistema y el marco de la ventana.

/// Lugar libre del monitor donde se va a abrir la ventana, sin la barra de tareas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zona {
    /// Borde izquierdo en puntos (ya dividido por la escala).
    pub x: f32,
    /// Borde de arriba en puntos.
    pub y: f32,
    /// Ancho en puntos.
    pub ancho: f32,
    /// Alto en puntos.
    pub alto: f32,
    /// Escala del monitor (1.0, 1.25, 1.5...).
    pub escala: f32,
}

/// Lugar libre del monitor principal, que es donde se abren las ventanas, si el sistema lo
/// informa.
pub fn zona_util() -> Option<Zona> {
    interno::zona_util()
}

/// `false` si la persona pidió al sistema que no haya animaciones.
pub fn animaciones() -> bool {
    interno::animaciones()
}

/// Pinta la barra de título de los colores del programa (Windows 11; en Windows 10 solo
/// elige clara u oscura). `ventana` es el `HWND`.
pub fn pintar_barra(ventana: isize, fondo: [u8; 3], texto: [u8; 3], oscuro: bool) {
    interno::pintar_barra(ventana, fondo, texto, oscuro);
}

/// Le pone a la ventana el ícono del `.exe`. `ventana` es el `HWND`.
///
/// Hay que llamarla antes de que se vea: la barra de tareas pregunta por el ícono en ese
/// momento, y si todavía no está muestra uno cualquiera y se lo queda.
pub fn poner_icono(ventana: isize) {
    interno::poner_icono(ventana);
}

#[cfg(windows)]
mod interno {
    use super::Zona;
    use std::{mem, ptr};
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::{
        GetDpiForMonitor, GetDpiForWindow, GetSystemMetricsForDpi, SetThreadDpiAwarenessContext,
        DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        LoadImageW, SendMessageW, SetClassLongPtrW, SystemParametersInfoW, GCLP_HICON, ICON_BIG,
        IMAGE_ICON, LR_DEFAULTCOLOR, SM_CXICON, SPI_GETCLIENTAREAANIMATION,
        USER_DEFAULT_SCREEN_DPI, WM_SETICON,
    };

    pub fn zona_util() -> Option<Zona> {
        // Sin esto, a un programa que todavía no dijo cómo maneja la escala Windows le
        // contesta con medidas inventadas.
        let _escala = EscalaReal::pedir();
        let mut datos = MONITORINFO {
            cbSize: mem::size_of::<MONITORINFO>() as u32,
            // SAFETY: es una estructura de C de números, donde cero vale.
            ..unsafe { mem::zeroed() }
        };
        // SAFETY: no toca memoria, y con esta opción siempre devuelve un monitor.
        let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        // SAFETY: `datos` tiene puesto su tamaño.
        if unsafe { GetMonitorInfoW(monitor, &mut datos) } == 0 {
            return None;
        }
        let (mut ppp, mut igual) = (0, 0);
        // SAFETY: escribe solo en esos dos números.
        let hr = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut ppp, &mut igual) };
        if hr < 0 || ppp == 0 {
            return None;
        }
        let escala = ppp as f32 / USER_DEFAULT_SCREEN_DPI as f32;
        let libre = datos.rcWork;
        Some(Zona {
            x: libre.left as f32 / escala,
            y: libre.top as f32 / escala,
            ancho: (libre.right - libre.left) as f32 / escala,
            alto: (libre.bottom - libre.top) as f32 / escala,
            escala,
        })
    }

    /// Mientras existe, Windows le da a este hilo las medidas de verdad de cada monitor.
    struct EscalaReal(DPI_AWARENESS_CONTEXT);

    impl EscalaReal {
        fn pedir() -> EscalaReal {
            // SAFETY: solo cambia cómo le contestan a este hilo.
            EscalaReal(unsafe {
                SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)
            })
        }
    }

    impl Drop for EscalaReal {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: vuelve a como estaba.
                unsafe { SetThreadDpiAwarenessContext(self.0) };
            }
        }
    }

    pub fn animaciones() -> bool {
        let mut hay: i32 = 1;
        // SAFETY: escribe un BOOL en `hay`. Si falla queda en 1.
        unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                ptr::from_mut(&mut hay).cast(),
                0,
            )
        };
        hay != 0
    }

    pub fn poner_icono(ventana: isize) {
        // El número con el que lo guarda `empaquetado/recursos.rs`.
        const EL_DEL_PROGRAMA: usize = 1;
        // SAFETY: el nombre es un número, no un texto. Si no hay ícono con ese número devuelve
        // nulo, y si `ventana` no es una ventana de este hilo las otras dos no hacen nada. El
        // ícono no se libera: lo usan todas las ventanas hasta que termina el programa.
        unsafe {
            let lado = GetSystemMetricsForDpi(SM_CXICON, GetDpiForWindow(ventana as _));
            let icono = LoadImageW(
                GetModuleHandleW(ptr::null()),
                ptr::without_provenance(EL_DEL_PROGRAMA),
                IMAGE_ICON,
                lado,
                lado,
                LR_DEFAULTCOLOR,
            );
            if icono.is_null() {
                return;
            }
            SendMessageW(ventana as _, WM_SETICON, ICON_BIG as usize, icono as isize);
            // Por si la barra pregunta cuando la ventana está ocupada y no contesta.
            SetClassLongPtrW(ventana as _, GCLP_HICON, icono as isize);
        }
    }

    pub fn pintar_barra(ventana: isize, fondo: [u8; 3], texto: [u8; 3], oscuro: bool) {
        /// El mismo atributo antes de Windows 10 20H1.
        const OSCURO_ANTES: i32 = 19;
        let poner = |atributo: i32, valor: u32| {
            // SAFETY: todos estos atributos son de 4 bytes. Si `ventana` no es una ventana, o
            // esta versión no conoce el atributo, devuelve un error y no pasa nada.
            unsafe {
                DwmSetWindowAttribute(
                    ventana as _,
                    atributo as u32,
                    ptr::from_ref(&valor).cast(),
                    mem::size_of::<u32>() as u32,
                ) >= 0
            }
        };
        let color = |[r, g, b]: [u8; 3]| u32::from_le_bytes([r, g, b, 0]);
        if !poner(DWMWA_USE_IMMERSIVE_DARK_MODE, oscuro.into()) {
            poner(OSCURO_ANTES, oscuro.into());
        }
        poner(DWMWA_CAPTION_COLOR, color(fondo));
        poner(DWMWA_TEXT_COLOR, color(texto));
        // Del mismo color que la barra: el borde de siempre se ve como una raya aparte.
        poner(DWMWA_BORDER_COLOR, color(fondo));
    }
}

#[cfg(not(windows))]
mod interno {
    use super::Zona;

    pub fn poner_icono(_ventana: isize) {}

    pub fn zona_util() -> Option<Zona> {
        None
    }

    pub fn animaciones() -> bool {
        true
    }

    pub fn pintar_barra(_ventana: isize, _fondo: [u8; 3], _texto: [u8; 3], _oscuro: bool) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_zona_es_razonable() {
        let zona = zona_util();
        assert_eq!(zona.is_some(), cfg!(windows));
        if let Some(z) = zona {
            assert!((1.0..=5.0).contains(&z.escala), "{z:?}");
            assert!(z.ancho >= 320.0 && z.alto >= 200.0, "{z:?}");
            assert_eq!(zona_util(), Some(z), "preguntar no cambia nada");
        }
    }

    /// No hay cómo saber qué eligió la persona, pero preguntar no puede romper nada.
    #[test]
    fn no_falla_sin_ventana() {
        animaciones();
        poner_icono(0);
        pintar_barra(0, [1, 2, 3], [4, 5, 6], true);
        pintar_barra(-1, [1, 2, 3], [4, 5, 6], false);
    }
}
