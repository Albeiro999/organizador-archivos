//! Tamaños y fechas como los diría una persona.

use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveDateTime, Timelike};
use organizador_core::textos::miles;

/// `3,4 MB`. Cuenta de a 1024, como el Explorador de Windows.
pub fn tamano(bytes: u64) -> String {
    const UNIDADES: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return if bytes == 1 {
            "1 byte".into()
        } else {
            format!("{bytes} bytes")
        };
    }
    let mut v = bytes as f64 / 1024.0;
    let mut u = 0;
    // Pasa a la unidad siguiente antes de escribir «1.024 KB».
    while v >= 999.5 && u < UNIDADES.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    let numero = if v < 9.95 {
        let t = format!("{v:.1}").replace('.', ",");
        t.strip_suffix(",0").map(str::to_string).unwrap_or(t)
    } else {
        miles(v.round() as usize)
    };
    format!("{numero} {}", UNIDADES[u])
}

const MESES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
const DIAS: [&str; 7] = [
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
    "domingo",
];

/// `15 de agosto` o, si no es de este año, `15 de agosto de 2024`.
pub fn dia(f: NaiveDate, hoy: NaiveDate) -> String {
    let base = format!("{} de {}", f.day(), MESES[f.month0() as usize]);
    if f.year() == hoy.year() {
        base
    } else {
        format!("{base} de {}", f.year())
    }
}

/// Fecha de un archivo a partir de sus milisegundos desde 1970. `None` si es imposible.
pub fn fecha_de_archivo(ms: i64) -> Option<NaiveDate> {
    let f = DateTime::from_timestamp_millis(ms)?
        .with_timezone(&Local)
        .date_naive();
    // Los discos sin fecha dicen 1601, 1970 o 1980: mejor no mostrar nada.
    (f.year() > 1980).then_some(f)
}

/// Interpreta `AAAA-MM-DDTHH:MM:SS`, como lo guarda el historial.
pub fn leer_momento(iso: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(iso, "%Y-%m-%dT%H:%M:%S").ok()
}

/// `hoy a las 9:20`, `ayer a las 18:05`, `el martes a las 11:40`, `el 12 de diciembre`.
pub fn momento(f: NaiveDateTime, ahora: NaiveDateTime) -> String {
    let hora = format!("{}:{:02}", f.hour(), f.minute());
    // La hora 1 y la 13 se escriben distinto de las demás.
    let a_las = if f.hour() == 1 { "a la" } else { "a las" };
    match (ahora.date() - f.date()).num_days() {
        0 => format!("hoy {a_las} {hora}"),
        1 => format!("ayer {a_las} {hora}"),
        2..=6 => format!(
            "el {} {a_las} {hora}",
            DIAS[f.weekday().num_days_from_monday() as usize]
        ),
        _ => format!("el {}", dia(f.date(), ahora.date())),
    }
}

/// Cuándo va a pasar algo: `hoy a las 15:20`, `mañana a las 9:20`, `el martes a las 11:40`,
/// `el 12 de diciembre a las 18:05`.
pub fn momento_que_viene(f: NaiveDateTime, ahora: NaiveDateTime) -> String {
    let que_dia = match (f.date() - ahora.date()).num_days() {
        1 => "mañana".to_string(),
        2..=6 => format!("el {}", DIAS[f.weekday().num_days_from_monday() as usize]),
        // Sin el año: nada de lo que se anuncia está tan lejos.
        n if n > 6 => format!("el {}", dia(f.date(), f.date())),
        _ => return momento(f, ahora),
    };
    momento(f, f).replacen("hoy", &que_dia, 1)
}

/// Lo mismo, para encabezar una fila: `Hoy, 9:20`, `Martes, 11:40`, `12 de diciembre`,
/// `12 dic 2025`.
pub fn momento_corto(f: NaiveDateTime, ahora: NaiveDateTime) -> String {
    let hora = format!("{}:{:02}", f.hour(), f.minute());
    match (ahora.date() - f.date()).num_days() {
        0 => format!("Hoy, {hora}"),
        1 => format!("Ayer, {hora}"),
        2..=6 => {
            let d = DIAS[f.weekday().num_days_from_monday() as usize];
            format!("{}, {hora}", mayuscula(d))
        }
        _ if f.year() != ahora.year() => {
            let mes: String = MESES[f.month0() as usize].chars().take(3).collect();
            format!("{} {mes} {}", f.day(), f.year())
        }
        _ => dia(f.date(), ahora.date()),
    }
}

/// Con la primera letra en mayúscula.
pub fn mayuscula(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|p| p.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Este momento, en hora local.
pub fn ahora() -> NaiveDateTime {
    Local::now().naive_local()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tamanos() {
        for (b, t) in [
            (0, "0 bytes"),
            (1, "1 byte"),
            (1023, "1023 bytes"),
            (1024, "1 KB"),
            (1536, "1,5 KB"),
            (10_240, "10 KB"),
            (1_023_000, "999 KB"),
            (1_023_900, "1 MB"),
            (3_565_158, "3,4 MB"),
            (1_717_986_918, "1,6 GB"),
            (5_000_000_000_000_000, "4.547 TB"),
        ] {
            assert_eq!(tamano(b), t, "{b}");
        }
    }

    #[test]
    fn momentos() {
        let m = |s| leer_momento(s).unwrap();
        let ahora = m("2026-12-25T10:00:00"); // viernes
        for (f, largo, corto) in [
            ("2026-12-25T09:20:07", "hoy a las 9:20", "Hoy, 9:20"),
            ("2026-12-24T01:05:00", "ayer a la 1:05", "Ayer, 1:05"),
            (
                "2026-12-22T11:40:00",
                "el martes a las 11:40",
                "Martes, 11:40",
            ),
            (
                "2026-12-18T11:40:00",
                "el 18 de diciembre",
                "18 de diciembre",
            ),
            (
                "2025-02-01T00:00:00",
                "el 1 de febrero de 2025",
                "1 feb 2025",
            ),
            // Un reloj que se atrasó: sin «hace -1 días».
            (
                "2026-12-26T08:00:00",
                "el 26 de diciembre",
                "26 de diciembre",
            ),
        ] {
            assert_eq!(momento(m(f), ahora), largo);
            assert_eq!(momento_corto(m(f), ahora), corto);
        }
        assert!(leer_momento("ayer").is_none());
        for (f, texto) in [
            ("2026-12-25T11:00:00", "hoy a las 11:00"),
            ("2026-12-26T01:30:00", "mañana a la 1:30"),
            ("2026-12-29T18:05:00", "el martes a las 18:05"),
            ("2027-01-01T10:00:00", "el 1 de enero a las 10:00"),
        ] {
            assert_eq!(momento_que_viene(m(f), ahora), texto);
        }
    }

    #[test]
    fn fechas_de_archivo() {
        assert!(fecha_de_archivo(0).is_none());
        assert!(fecha_de_archivo(i64::MAX).is_none());
        let f = fecha_de_archivo(1_723_730_000_000).unwrap();
        assert_eq!((f.year(), f.month()), (2024, 8));
        assert_eq!(mayuscula("árbol"), "Árbol");
        assert_eq!(mayuscula(""), "");
    }
}
