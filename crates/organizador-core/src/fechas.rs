//! De qué fecha es un archivo.
//!
//! La fecha de modificación de una foto suele ser la del día en que se copió o se
//! recibió, no la del día en que se sacó. Para ordenar por fecha sirve la segunda, que
//! está dentro de la foto (EXIF) o, muchas veces, en el nombre.

use std::path::Path;
use std::time::SystemTime;

use chrono::{DateTime, Datelike, Local, NaiveDate};

/// De dónde salió la fecha.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fuente {
    /// La guardó la cámara dentro del archivo.
    Camara,
    /// Está en el nombre (`IMG-20240315-WA0001.jpg`).
    Nombre,
    /// Última modificación del archivo.
    Modificacion,
}

/// Año y mes que corresponden a un archivo, y de dónde salieron.
///
/// Con `real`, para imágenes y videos se prefiere la fecha de la cámara y después la del
/// nombre. `leer` indica si se puede abrir el archivo (no, si está solo en la nube).
/// `None` si el sistema informa una fecha imposible.
pub fn fecha_para_ordenar(
    ruta: &Path,
    nombre: &str,
    categoria: &str,
    mtime: SystemTime,
    real: bool,
    leer: bool,
) -> Option<(i32, u32, Fuente)> {
    let modificacion = local(mtime);
    if real && matches!(categoria, "Imágenes" | "Videos") {
        if leer {
            if let Some(f) = de_camara(ruta) {
                return Some((f.year(), f.month(), Fuente::Camara));
            }
        }
        if let Some(f) = del_nombre(nombre) {
            return Some((f.year(), f.month(), Fuente::Nombre));
        }
    }
    modificacion.map(|f| (f.year(), f.month(), Fuente::Modificacion))
}

/// Convierte a hora local sin entrar en pánico ante fechas que no se pueden representar.
fn local(t: SystemTime) -> Option<NaiveDate> {
    let ms = crate::nucleo::a_milisegundos(t);
    DateTime::from_timestamp_millis(ms).map(|u| u.with_timezone(&Local).date_naive())
}

/// Fecha guardada por la cámara.
fn de_camara(_ruta: &Path) -> Option<NaiveDate> {
    None
}

/// Fecha escrita en el nombre: `IMG_20240315_101112`, `WhatsApp Image 2024-03-15 at…`.
pub fn del_nombre(nombre: &str) -> Option<NaiveDate> {
    let b = nombre.as_bytes();
    let num = |t: &[u8]| -> Option<u32> {
        t.iter()
            .all(u8::is_ascii_digit)
            .then(|| t.iter().fold(0, |a, d| a * 10 + u32::from(d - b'0')))
    };
    let maximo = Local::now().date_naive().succ_opt()?;
    for i in 0..b.len() {
        if i > 0 && b[i - 1].is_ascii_digit() {
            continue;
        }
        for sep in [0usize, 1] {
            let largo = 8 + 2 * sep;
            let Some(t) = b.get(i..i + largo) else {
                continue;
            };
            if b.get(i + largo).is_some_and(u8::is_ascii_digit) {
                continue;
            }
            if sep == 1 && !(t[4] == t[7] && matches!(t[4], b'-' | b'_' | b'.')) {
                continue;
            }
            let (Some(a), Some(m), Some(d)) = (
                num(&t[0..4]),
                num(&t[4 + sep..6 + sep]),
                num(&t[6 + 2 * sep..8 + 2 * sep]),
            ) else {
                continue;
            };
            if a < 1990 {
                continue;
            }
            if let Some(f) = NaiveDate::from_ymd_opt(a as i32, m, d).filter(|f| *f <= maximo) {
                return Some(f);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fechas_en_el_nombre() {
        let f = |n: &str| del_nombre(n).map(|d| (d.year(), d.month(), d.day()));
        assert_eq!(f("IMG-20240315-WA0001.jpg"), Some((2024, 3, 15)));
        assert_eq!(f("IMG_20240315_101112.jpg"), Some((2024, 3, 15)));
        assert_eq!(f("PXL_20230102_101112345.jpg"), Some((2023, 1, 2)));
        assert_eq!(
            f("WhatsApp Image 2024-03-15 at 10.11.12.jpeg"),
            Some((2024, 3, 15))
        );
        assert_eq!(
            f("Captura de pantalla 2025-12-01 101112.png"),
            Some((2025, 12, 1))
        );
        assert_eq!(f("2024.03.15 asado.jpg"), Some((2024, 3, 15)));
        for no in [
            "foto.jpg",
            "DSC_0001.jpg",
            "123456789012.jpg",
            "20241345.jpg",
            "factura 00012345678.pdf",
            "19000101.jpg",
            "29991231.jpg",
            "2024-03_15.jpg",
        ] {
            assert_eq!(f(no), None, "{no}");
        }
    }

    #[test]
    fn solo_fotos_y_videos_usan_el_nombre() {
        let t = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        let f = |cat, real| {
            fecha_para_ordenar(Path::new("x"), "IMG-20200115-WA1.jpg", cat, t, real, false).unwrap()
        };
        assert_eq!(f("Imágenes", true), (2020, 1, Fuente::Nombre));
        assert_eq!(f("Imágenes", false).0, 2023);
        assert_eq!(f("PDF", true).0, 2023);
    }
}
