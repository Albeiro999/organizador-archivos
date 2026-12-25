//! Los errores del sistema, dichos en palabras.

use std::io::{self, ErrorKind};

use serde::{Deserialize, Serialize};

/// Tipo de problema con un archivo. Sirve para agrupar («12 están abiertos en otro
/// programa») y para saber qué ofrecer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClaseFallo {
    /// Otro programa lo está usando.
    Abierto,
    /// El sistema no deja.
    Permiso,
    /// No entra en el disco.
    Espacio,
    /// Alguien lo movió o lo borró mientras tanto.
    NoEsta,
    /// Es otro archivo o cambió desde que se mostró.
    Cambio,
    /// El nombre completo no entra en el límite del sistema.
    RutaLarga,
    /// El disco no se puede escribir.
    SoloLectura,
    /// El disco, el pendrive o la red dejaron de responder.
    Desconectado,
    /// El servicio de la nube no lo permitió.
    Nube,
    /// Cualquier otra cosa. También los que escriba una versión más nueva.
    #[serde(other)]
    Otro,
}

impl ClaseFallo {
    /// Qué pasó, en minúscula y sin punto, para completar «Informe.docx: …».
    pub fn explicacion(self) -> &'static str {
        match self {
            ClaseFallo::Abierto => "está abierto en otro programa",
            ClaseFallo::Permiso => "el sistema no lo permite",
            ClaseFallo::Espacio => "no hay lugar en el disco",
            ClaseFallo::NoEsta => "ya no está en su lugar",
            ClaseFallo::Cambio => "cambió después de mostrar la vista previa",
            ClaseFallo::RutaLarga => "el nombre quedaría demasiado largo",
            ClaseFallo::SoloLectura => "el disco es de solo lectura",
            ClaseFallo::Desconectado => "se desconectó el disco o la red",
            ClaseFallo::Nube => "el servicio de la nube no lo permitió",
            ClaseFallo::Otro => "hubo un error",
        }
    }

    /// Lo mismo para varios archivos: «3 están abiertos en otro programa».
    pub fn contar(self, n: usize) -> String {
        let uno = n == 1;
        let n = miles(n);
        match self {
            ClaseFallo::Abierto if uno => "1 está abierto en otro programa".into(),
            ClaseFallo::Abierto => format!("{n} están abiertos en otro programa"),
            ClaseFallo::Permiso if uno => "1 no se puede mover: el sistema no lo permite".into(),
            ClaseFallo::Permiso => format!("{n} no se pueden mover: el sistema no lo permite"),
            ClaseFallo::Espacio if uno => "1 no entra en el disco".into(),
            ClaseFallo::Espacio => format!("{n} no entran en el disco"),
            ClaseFallo::NoEsta if uno => "1 ya no estaba en la carpeta".into(),
            ClaseFallo::NoEsta => format!("{n} ya no estaban en la carpeta"),
            ClaseFallo::Cambio if uno => "1 cambió mientras tanto".into(),
            ClaseFallo::Cambio => format!("{n} cambiaron mientras tanto"),
            ClaseFallo::RutaLarga if uno => "1 quedaría con un nombre demasiado largo".into(),
            ClaseFallo::RutaLarga => format!("{n} quedarían con un nombre demasiado largo"),
            ClaseFallo::SoloLectura if uno => "1 está en un disco de solo lectura".into(),
            ClaseFallo::SoloLectura => format!("{n} están en un disco de solo lectura"),
            ClaseFallo::Desconectado if uno => {
                "1 quedó sin mover porque se desconectó el disco".into()
            }
            ClaseFallo::Desconectado => {
                format!("{n} quedaron sin mover porque se desconectó el disco")
            }
            ClaseFallo::Nube if uno => "1 no se pudo mover por el servicio de la nube".into(),
            ClaseFallo::Nube => format!("{n} no se pudieron mover por el servicio de la nube"),
            ClaseFallo::Otro if uno => "1 no se pudo mover".into(),
            ClaseFallo::Otro => format!("{n} no se pudieron mover"),
        }
    }

    /// Qué puede hacer la persona, si hay algo que pueda hacer.
    pub fn que_hacer(self) -> Option<&'static str> {
        match self {
            ClaseFallo::Abierto => Some("Cerrá el programa que lo usa y volvé a intentar."),
            ClaseFallo::Permiso => Some(
                "Si tenés activado el acceso controlado a carpetas de Windows, agregá Organizador a las \
                 aplicaciones permitidas.",
            ),
            ClaseFallo::Espacio => Some("Liberá lugar y volvé a intentar."),
            ClaseFallo::Cambio => Some("Mirá de nuevo la vista previa y volvé a ordenar."),
            ClaseFallo::RutaLarga => Some("Acortá el nombre y volvé a intentar."),
            ClaseFallo::Desconectado => Some("Conectalo y volvé a intentar."),
            ClaseFallo::Nube => Some("Fijate que OneDrive esté funcionando."),
            ClaseFallo::NoEsta | ClaseFallo::SoloLectura | ClaseFallo::Otro => None,
        }
    }
}

/// Un problema detectado por el programa (no por el sistema), como `io::Error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Problema(pub ClaseFallo);

impl std::fmt::Display for Problema {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.explicacion())
    }
}

impl std::error::Error for Problema {}

impl From<Problema> for io::Error {
    fn from(p: Problema) -> Self {
        io::Error::other(p)
    }
}

/// De qué tipo es un error del sistema.
pub fn clase_de(e: &io::Error) -> ClaseFallo {
    if let Some(p) = e.get_ref().and_then(|x| x.downcast_ref::<Problema>()) {
        return p.0;
    }
    if let Some(c) = clase_por_codigo(e.raw_os_error()) {
        return c;
    }
    match e.kind() {
        ErrorKind::PermissionDenied => ClaseFallo::Permiso,
        ErrorKind::NotFound => ClaseFallo::NoEsta,
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => ClaseFallo::Espacio,
        ErrorKind::ReadOnlyFilesystem => ClaseFallo::SoloLectura,
        ErrorKind::InvalidFilename => ClaseFallo::RutaLarga,
        ErrorKind::ExecutableFileBusy | ErrorKind::ResourceBusy => ClaseFallo::Abierto,
        ErrorKind::StaleNetworkFileHandle
        | ErrorKind::HostUnreachable
        | ErrorKind::NetworkUnreachable
        | ErrorKind::NetworkDown
        | ErrorKind::NotConnected => ClaseFallo::Desconectado,
        _ => ClaseFallo::Otro,
    }
}

/// Códigos de Windows que la biblioteca estándar no distingue bien.
#[cfg(windows)]
fn clase_por_codigo(codigo: Option<i32>) -> Option<ClaseFallo> {
    Some(match codigo? {
        32 | 33 => ClaseFallo::Abierto,
        5 | 1314 => ClaseFallo::Permiso,
        39 | 112 | 1295 => ClaseFallo::Espacio,
        2 | 3 => ClaseFallo::NoEsta,
        111 | 206 => ClaseFallo::RutaLarga,
        19 => ClaseFallo::SoloLectura,
        15 | 21 | 53 | 55 | 59 | 64 | 67 | 433 | 1117 | 1167 | 1231 => ClaseFallo::Desconectado,
        358..=404 => ClaseFallo::Nube, // ERROR_CLOUD_FILE_*
        _ => return None,
    })
}

/// Códigos de Unix que la biblioteca estándar no distingue bien.
#[cfg(not(windows))]
fn clase_por_codigo(codigo: Option<i32>) -> Option<ClaseFallo> {
    Some(match codigo? {
        5 | 6 | 19 => ClaseFallo::Desconectado, // EIO, ENXIO, ENODEV
        _ => return None,
    })
}

/// El error en palabras. Si no es de los conocidos, el mensaje del sistema sin el
/// sufijo ` (os error N)` que agrega Rust.
pub fn strerror(e: &io::Error) -> String {
    let clase = clase_de(e);
    if clase != ClaseFallo::Otro && e.raw_os_error().is_some() {
        return clase.explicacion().to_string();
    }
    let s = e.to_string();
    if e.raw_os_error().is_some() {
        if let Some(pos) = s.rfind(" (os error ") {
            return s[..pos].to_string();
        }
    }
    s
}

/// `"1 archivo"` / `"2 archivos"`, con punto de miles.
pub fn plural(n: usize, singular: &str, plural_: &str) -> String {
    format!("{} {}", miles(n), if n == 1 { singular } else { plural_ })
}

/// La forma del verbo que corresponde: `segun(1, "Se movió", "Se movieron")`.
pub fn segun<'a>(n: usize, uno: &'a str, varios: &'a str) -> &'a str {
    if n == 1 {
        uno
    } else {
        varios
    }
}

/// `"12 archivos"`, `"3 carpetas"` o `"12 archivos y 3 carpetas"`.
pub fn archivos_y_carpetas(archivos: usize, carpetas: usize) -> String {
    let a = plural(archivos, "archivo", "archivos");
    let c = plural(carpetas, "carpeta", "carpetas");
    match (archivos, carpetas) {
        (_, 0) => a,
        (0, _) => c,
        _ => format!("{a} y {c}"),
    }
}

/// `1210` → `"1.210"`. Como recomienda la RAE, no separa los números de cuatro cifras
/// en los años, pero acá siempre son cantidades.
pub fn miles(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// `["a", "b", "c"]` → `"a, b y c"` (con `e` delante de *i*).
pub fn enumerar<S: AsRef<str>>(partes: &[S]) -> String {
    match partes {
        [] => String::new(),
        [una] => una.as_ref().to_string(),
        [previas @ .., ultima] => {
            let u = ultima.as_ref();
            let bajo = u.to_lowercase();
            let conector =
                if (bajo.starts_with('i') || bajo.starts_with("hi")) && !bajo.starts_with("hie") {
                    "e"
                } else {
                    "y"
                };
            let antes: Vec<&str> = previas.iter().map(AsRef::as_ref).collect();
            format!("{} {conector} {u}", antes.join(", "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeros_y_listas() {
        assert_eq!(miles(0), "0");
        assert_eq!(miles(999), "999");
        assert_eq!(miles(1210), "1.210");
        assert_eq!(miles(1_234_567), "1.234.567");
        assert_eq!(plural(1, "archivo", "archivos"), "1 archivo");
        assert_eq!(plural(1500, "archivo", "archivos"), "1.500 archivos");
        assert_eq!(segun(1, "Se movió", "Se movieron"), "Se movió");
        assert_eq!(segun(0, "Se movió", "Se movieron"), "Se movieron");
        assert_eq!(archivos_y_carpetas(0, 0), "0 archivos");
        assert_eq!(archivos_y_carpetas(2, 0), "2 archivos");
        assert_eq!(archivos_y_carpetas(0, 1), "1 carpeta");
        assert_eq!(archivos_y_carpetas(1, 2), "1 archivo y 2 carpetas");
        assert_eq!(enumerar::<&str>(&[]), "");
        assert_eq!(enumerar(&["a"]), "a");
        assert_eq!(enumerar(&["a", "b"]), "a y b");
        assert_eq!(
            enumerar(&["PDF", "Videos", "Imágenes"]),
            "PDF, Videos e Imágenes"
        );
        assert_eq!(enumerar(&["agua", "hielo"]), "agua y hielo");
    }

    #[test]
    fn errores_en_palabras() {
        let e = io::Error::from_raw_os_error(if cfg!(windows) { 5 } else { 13 });
        assert_eq!(clase_de(&e), ClaseFallo::Permiso);
        assert_eq!(strerror(&e), "el sistema no lo permite");
        let e = io::Error::from_raw_os_error(if cfg!(windows) { 112 } else { 28 });
        assert_eq!(clase_de(&e), ClaseFallo::Espacio);
        // Un mensaje propio se respeta tal cual.
        assert_eq!(strerror(&io::Error::other("algo puntual")), "algo puntual");
        // Lo desconocido conserva el texto del sistema, sin el número.
        let raro = io::Error::from_raw_os_error(if cfg!(windows) { 1 } else { 7 });
        assert!(!strerror(&raro).contains("os error"), "{}", strerror(&raro));
    }

    #[test]
    fn las_fallas_se_cuentan_como_el_resto() {
        let todas = [
            ClaseFallo::Abierto,
            ClaseFallo::Permiso,
            ClaseFallo::Espacio,
            ClaseFallo::NoEsta,
            ClaseFallo::Cambio,
            ClaseFallo::RutaLarga,
            ClaseFallo::SoloLectura,
            ClaseFallo::Desconectado,
            ClaseFallo::Nube,
            ClaseFallo::Otro,
        ];
        for c in todas {
            assert!(c.contar(1).starts_with("1 "), "{}", c.contar(1));
            assert!(c.contar(1200).starts_with("1.200 "), "{}", c.contar(1200));
        }
        assert_eq!(
            ClaseFallo::Permiso.que_hacer(),
            Some(
                "Si tenés activado el acceso controlado a carpetas de Windows, agregá \
                 Organizador a las aplicaciones permitidas."
            )
        );
    }

    #[test]
    fn una_clase_desconocida_no_rompe_la_lectura() {
        let c: ClaseFallo = serde_json::from_str("\"algo-del-futuro\"").unwrap();
        assert_eq!(c, ClaseFallo::Otro);
        assert_eq!(
            serde_json::to_string(&ClaseFallo::RutaLarga).unwrap(),
            "\"ruta-larga\""
        );
    }
}
