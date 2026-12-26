//! Un reloj que nadie puede cambiar de hora.

use std::time::Duration;

/// Hace cuánto está encendida la computadora, contando el tiempo que estuvo suspendida.
/// Sirve para saber cuánto pasó de verdad aunque cambie la hora del sistema. `None` si acá no
/// se puede saber.
pub fn encendida_hace() -> Option<Duration> {
    sistema::encendida_hace()
}

#[cfg(windows)]
mod sistema {
    use super::Duration;
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;

    pub fn encendida_hace() -> Option<Duration> {
        // SAFETY: no recibe nada y no puede fallar.
        Some(Duration::from_millis(unsafe { GetTickCount64() }))
    }
}

#[cfg(target_os = "linux")]
mod sistema {
    use super::Duration;

    pub fn encendida_hace() -> Option<Duration> {
        let texto = std::fs::read_to_string("/proc/uptime").ok()?;
        let segundos = texto.split_whitespace().next()?.parse().ok()?;
        Duration::try_from_secs_f64(segundos).ok()
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod sistema {
    use super::Duration;

    pub fn encendida_hace() -> Option<Duration> {
        None
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use super::*;

    #[test]
    fn avanza_con_el_tiempo() {
        let antes = encendida_hace().unwrap();
        std::thread::sleep(Duration::from_millis(120));
        let paso = encendida_hace().unwrap() - antes;
        assert!((80..5000).contains(&paso.as_millis()), "{paso:?}");
    }
}
