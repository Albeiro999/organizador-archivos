//! Reglas de la persona: «los .xml van a Facturas», «si el nombre dice recibo, va a
//! Casa/Recibos», «los .blend no se mueven».

use serde::{Deserialize, Serialize};

use crate::categorias::separar_extension;
use crate::unicode::casefold;

/// Qué hacer con los archivos que coinciden con una regla.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Accion {
    /// Guardarlos en esta carpeta, dentro de la que se ordena. Puede ser una de las
    /// categorías, un nombre propio o una subcarpeta (`Casa/Recibos`).
    Carpeta(String),
    /// Dejarlos siempre donde están.
    NoMover,
}

/// Una regla. Si tiene extensión y texto, se tienen que cumplir los dos.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Regla {
    /// Extensión con punto y en minúsculas (`.xml`, `.tar.gz`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    /// Texto que tiene que aparecer en el nombre, sin distinguir mayúsculas ni tildes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contiene: Option<String>,
    /// Qué hacer.
    pub accion: Accion,
}

impl Regla {
    /// Si la regla se aplica a un archivo con ese nombre.
    pub fn coincide(&self, nombre: &str) -> bool {
        if self.extension.is_none() && self.contiene.is_none() {
            return false;
        }
        let (base, ext) = separar_extension(nombre);
        // `copia.tar.gz` también termina en `.gz`.
        let termina = |e: &str| {
            let e = casefold(e);
            e == casefold(ext) || e == casefold(&ext[ext.rfind('.').unwrap_or(0)..])
        };
        // Sin un punto en el texto, la terminación no cuenta: «pdf» no son todos los `.pdf`.
        let contiene = |t: &str| {
            let t = sin_tildes(t.trim());
            sin_tildes(if t.contains('.') { nombre } else { base }).contains(&t)
        };
        self.extension.as_deref().is_none_or(termina)
            && self.contiene.as_deref().is_none_or(contiene)
    }

    /// Si las dos hablan de los mismos archivos, aunque hagan otra cosa con ellos.
    pub fn mismos_archivos(&self, otra: &Regla) -> bool {
        let igual = |a: &Option<String>, b: &Option<String>| {
            sin_tildes(a.as_deref().unwrap_or_default().trim())
                == sin_tildes(b.as_deref().unwrap_or_default().trim())
        };
        igual(&self.extension, &otra.extension) && igual(&self.contiene, &otra.contiene)
    }

    /// Cuánto precisa la regla: la más precisa gana cuando coinciden varias.
    fn precision(&self) -> (bool, usize) {
        (
            self.contiene.is_some(),
            self.contiene.as_deref().map_or(0, str::len)
                + self.extension.as_deref().map_or(0, str::len),
        )
    }

    /// Qué tiene de malo la regla, si algo.
    pub fn problema(&self) -> Option<String> {
        let vacio = |t: &Option<String>| t.as_deref().is_none_or(|s| s.trim().is_empty());
        if vacio(&self.extension) && vacio(&self.contiene) {
            return Some("Falta decir a qué archivos se aplica.".into());
        }
        match &self.accion {
            Accion::NoMover => None,
            Accion::Carpeta(c) => problema_de_carpeta(c),
        }
    }
}

/// La regla que corresponde a `nombre`: la más precisa y, entre iguales, la última.
pub fn elegir<'a>(reglas: &'a [Regla], nombre: &str) -> Option<&'a Regla> {
    reglas
        .iter()
        .filter(|r| r.coincide(nombre))
        .max_by_key(|r| r.precision())
}

/// Minúsculas y sin tildes, para buscar como escribe la gente.
pub fn sin_tildes(s: &str) -> String {
    casefold(s)
        .chars()
        .filter_map(|c| {
            Some(match c {
                'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
                'é' | 'è' | 'ë' | 'ê' => 'e',
                'í' | 'ì' | 'ï' | 'î' => 'i',
                'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
                'ú' | 'ù' | 'ü' | 'û' => 'u',
                'ñ' => 'n',
                'ç' => 'c',
                // Tildes sueltas: macOS guarda «á» como «a» más una tilde.
                '\u{300}'..='\u{36f}' => return None,
                c => c,
            })
        })
        .collect()
}

/// Qué impide usar `extension` en una regla, o `None` si sirve. Una que ningún archivo puede
/// tener (dos juntas, `.jpg, .png`, o un nombre entero) dejaría una regla que no hace nada.
pub fn problema_de_extension(extension: &str) -> Option<String> {
    let raro = |c: char| c.is_whitespace() || c.is_control() || ",;<>:\"/\\|?*".contains(c);
    let nombre = format!("a{extension}");
    (extension.contains(raro) || separar_extension(&nombre).1 != extension).then(|| {
        "Va una sola terminación, como .jpg. Si son varias, hacé una regla para cada una.".into()
    })
}

/// El nombre de carpeta que alguien escribió, como lo usa el programa: `Casa \ Recibos` es
/// `Casa/Recibos`.
pub fn carpeta_escrita(escrita: &str) -> String {
    let partes: Vec<&str> = escrita.split(['/', '\\']).map(str::trim).collect();
    partes.join("/")
}

/// Qué impide usar `carpeta` como nombre de destino en Windows, o `None` si sirve.
/// Acepta subcarpetas separadas por `/` o `\`.
pub fn problema_de_carpeta(carpeta: &str) -> Option<String> {
    let limpia = carpeta.trim();
    if limpia.is_empty() {
        return Some("Escribí un nombre para la carpeta.".into());
    }
    if limpia.starts_with(['/', '\\']) || limpia.get(1..2) == Some(":") {
        return Some("Escribí solo el nombre: la carpeta se crea dentro de la que ordenás.".into());
    }
    if limpia.chars().count() > 80 {
        return Some("El nombre es demasiado largo.".into());
    }
    for parte in limpia.split(['/', '\\']) {
        if parte.trim().is_empty() {
            return Some("Hay una barra de más.".into());
        }
        if parte == "." || parte == ".." {
            return Some("La carpeta tiene que estar dentro de la que ordenás.".into());
        }
        if let Some(c) = parte
            .chars()
            .find(|c| "<>:\"|?*".contains(*c) || c.is_control())
        {
            return Some(format!("Windows no permite «{c}» en un nombre de carpeta."));
        }
        if parte.ends_with('.') {
            return Some("El nombre no puede terminar con un punto.".into());
        }
        if parte.trim() != parte {
            return Some("El nombre no puede empezar ni terminar con un espacio.".into());
        }
        let base = casefold(parte.split('.').next().unwrap_or_default());
        let reservado = matches!(base.as_str(), "con" | "prn" | "aux" | "nul")
            || (base.len() == 4
                && (base.starts_with("com") || base.starts_with("lpt"))
                && base.ends_with(|c: char| c.is_ascii_digit() && c != '0'));
        if reservado {
            return Some(format!("Windows reserva el nombre «{parte}»."));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(c: &str) -> Accion {
        Accion::Carpeta(c.into())
    }
    fn regla(ext: Option<&str>, contiene: Option<&str>, accion: Accion) -> Regla {
        Regla {
            extension: ext.map(Into::into),
            contiene: contiene.map(Into::into),
            accion,
        }
    }

    #[test]
    fn coincide_por_extension_y_por_texto() {
        let r = regla(Some(".xml"), None, a("Facturas"));
        assert!(r.coincide("F-001.XML"));
        assert!(!r.coincide("xml"));
        let r = regla(None, Some("liquidación"), a("Sueldos"));
        assert!(r.coincide("LIQUIDACION marzo.pdf"));
        assert!(r.coincide("Mi liquidacio\u{301}n.pdf"));
        assert!(!r.coincide("marzo.liquidacion"), "la extensión no cuenta");
        let r = regla(Some(".pdf"), Some("recibo"), a("Casa/Recibos"));
        assert!(r.coincide("Recibo luz.pdf"));
        assert!(!r.coincide("Recibo luz.jpg"));
        assert!(!r.coincide("Luz.pdf"));
        assert!(!regla(None, None, Accion::NoMover).coincide("a.txt"));
    }

    /// Lo que se lee al escribirla: «los que terminen en», «los que tengan en el nombre».
    #[test]
    fn hace_lo_que_dice() {
        let r = |e: &str| regla(Some(e), None, a("x"));
        assert!(r(".gz").coincide("copia.TAR.GZ") && r(".gz").coincide("copia.gz"));
        assert!(r(".tar.gz").coincide("copia.tar.gz") && !r(".tar.gz").coincide("copia.gz"));
        assert!(!r(".tar").coincide("copia.tar.gz") && !r(".gz").coincide("gz"));
        let dos = [r(".tar.gz"), regla(Some(".gz"), None, a("y"))];
        assert_eq!(elegir(&dos, "copia.tar.gz").unwrap().accion, a("x"));
        let t = |t: &str| regla(None, Some(t), a("x"));
        assert!(t("Presupuesto.xlsx").coincide("presupuesto.XLSX"));
        assert!(!t("presupuesto.xlsx").coincide("presupuesto.pdf"));
        assert!(!t("pdf").coincide("luz.pdf") && t("v1.2").coincide("plano v1.2.dwg"));
    }

    #[test]
    fn gana_la_mas_precisa_y_despues_la_ultima() {
        let reglas = [
            regla(Some(".pdf"), Some("recibo"), a("1")),
            regla(None, Some("recibo"), a("2")),
            regla(Some(".pdf"), None, a("3")),
            regla(Some(".pdf"), None, a("4")),
        ];
        assert_eq!(elegir(&reglas, "recibo.pdf").unwrap().accion, a("1"));
        assert_eq!(elegir(&reglas, "recibo.jpg").unwrap().accion, a("2"));
        assert_eq!(elegir(&reglas, "otro.pdf").unwrap().accion, a("4"));
        assert!(elegir(&reglas, "otro.jpg").is_none());
    }

    #[test]
    fn terminaciones() {
        for bien in [".xml", ".7z", ".tar.gz", ".c++", ".ñandú"] {
            assert_eq!(problema_de_extension(bien), None, "{bien}");
            let r = regla(Some(bien), None, Accion::NoMover);
            assert!(r.coincide(&format!("algo{bien}")), "{bien}");
        }
        for mal in [
            ".jpg, .png",
            ".jpg png",
            ".jpg,png",
            ".jpg/.png",
            ".factura.xml",
            ".j?g",
            ".x.",
        ] {
            assert!(problema_de_extension(mal).is_some(), "{mal}");
        }
    }

    #[test]
    fn nombres_de_carpeta() {
        for bien in [
            "Facturas",
            "Casa/Recibos",
            "Año 2026",
            "Música\\Vinilos",
            "v1.2",
        ] {
            assert_eq!(problema_de_carpeta(bien), None, "{bien}");
        }
        for mal in [
            "", "  ", "a/", "/a", "C:\\x", "..", "a/../b", "¿qué?", "a:b", "CON", "lpt1.txt",
            "fin.", "a//b", "x\ty",
        ] {
            assert!(problema_de_carpeta(mal).is_some(), "{mal:?}");
        }
        assert_eq!(problema_de_carpeta("com0"), None);
        assert_eq!(carpeta_escrita(" Casa \\ Recibos "), "Casa/Recibos");
        assert_eq!(carpeta_escrita(" / "), "/");
    }

    #[test]
    fn se_guarda_y_se_lee() {
        let r = regla(Some(".xml"), None, a("Facturas"));
        let j = serde_json::to_string(&r).unwrap();
        assert_eq!(j, r#"{"extension":".xml","accion":{"carpeta":"Facturas"}}"#);
        assert_eq!(serde_json::from_str::<Regla>(&j).unwrap(), r);
        let n = regla(None, Some("x"), Accion::NoMover);
        assert_eq!(
            serde_json::to_string(&n).unwrap(),
            r#"{"contiene":"x","accion":"no-mover"}"#
        );
    }
}
