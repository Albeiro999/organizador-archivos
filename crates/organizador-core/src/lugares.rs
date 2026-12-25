//! Las carpetas que casi todo el mundo tiene, con el nombre que se ve en el sistema.

use std::path::{Path, PathBuf};

use crate::nucleo::{norm, resolver};
use crate::reglas::sin_tildes;

/// Una carpeta conocida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lugar {
    /// Cómo la conoce la persona.
    pub nombre: &'static str,
    /// Dónde está. En Windows, `Descargas` es `C:\Users\Ana\Downloads`, y el Escritorio
    /// puede estar dentro de OneDrive.
    pub ruta: PathBuf,
}

/// Las de esta persona. No comprueba que existan.
pub fn conocidos() -> Vec<Lugar> {
    let mut v: Vec<Lugar> = Vec::new();
    for (nombre, ruta) in [
        ("Descargas", dirs::download_dir()),
        ("Escritorio", dirs::desktop_dir()),
        ("Documentos", dirs::document_dir()),
        ("Imágenes", dirs::picture_dir()),
        ("Videos", dirs::video_dir()),
        ("Música", dirs::audio_dir()),
    ] {
        let Some(ruta) = ruta else { continue };
        // En algunos Linux, varias apuntan a la carpeta personal.
        let repetida = v.iter().any(|l| norm(&l.ruta) == norm(&ruta));
        let personal = std::env::home_dir().is_some_and(|h| norm(&h) == norm(&ruta));
        if !repetida && !personal {
            v.push(Lugar { nombre, ruta });
        }
    }
    v
}

/// Las conocidas y, si alguna está detrás de un enlace a otro lado, también con su ruta de
/// verdad: es la que aparece al recorrer el disco.
pub(crate) fn como_sea_que_se_llegue() -> Vec<Lugar> {
    let mut v = conocidos();
    for i in 0..v.len() {
        let real = resolver(&v[i].ruta);
        if norm(&real) != norm(&v[i].ruta) {
            v.push(Lugar {
                nombre: v[i].nombre,
                ruta: real,
            });
        }
    }
    v
}

/// Si `ruta` es una de las conocidas.
pub fn es_conocida(ruta: &Path, conocidos: &[Lugar]) -> bool {
    let clave = norm(ruta);
    conocidos.iter().any(|l| norm(&l.ruta) == clave)
}

/// Si dentro de `carpeta` (o ella misma) está alguna de `rutas`.
pub fn contiene<'a>(carpeta: &Path, mut rutas: impl Iterator<Item = &'a Path>) -> bool {
    let carpeta = PathBuf::from(norm(carpeta));
    rutas.any(|r| Path::new(&norm(r)).starts_with(&carpeta))
}

/// Cómo llamar a una carpeta: el nombre conocido o el que tiene en el disco.
pub fn nombre_de(ruta: &Path, conocidos: &[Lugar]) -> String {
    let clave = norm(ruta);
    if let Some(l) = conocidos.iter().find(|l| norm(&l.ruta) == clave) {
        return l.nombre.to_string();
    }
    ruta.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| ruta.display().to_string())
}

/// Todas las maneras de llamar a una carpeta: la que conoce la persona y la que tiene en el
/// disco. Sirve para no guardar Imágenes adentro de Imágenes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nombres(Vec<String>);

impl Nombres {
    /// Los de `ruta`.
    pub fn de(ruta: &Path, conocidos: &[Lugar]) -> Nombres {
        /// Windows y macOS muestran «Imágenes» pero en el disco dice `Pictures`. Las de un disco
        /// viejo no están entre las conocidas y se ven igual.
        const EN_EL_DISCO: [(&str, &str); 4] = [
            ("pictures", "Imágenes"),
            ("documents", "Documentos"),
            ("music", "Música"),
            ("movies", "Videos"),
        ];
        let suyo = ruta.file_name().unwrap_or_default().to_string_lossy();
        let suyo = sin_tildes(&suyo);
        let traducido = EN_EL_DISCO.iter().find(|(n, _)| *n == suyo);
        let mut v = vec![sin_tildes(&nombre_de(ruta, conocidos))];
        v.extend(traducido.map(|(_, n)| sin_tildes(n)));
        v.push(suyo);
        Nombres(v)
    }

    /// Si se llama así. No distingue mayúsculas ni tildes.
    pub fn es(&self, nombre: &str) -> bool {
        self.0.contains(&sin_tildes(nombre))
    }
}

/// La ruta, corta y legible: `Documentos › Casa › Recibos` si está dentro de una conocida.
pub fn ruta_legible(ruta: &Path, conocidos: &[Lugar]) -> String {
    for l in conocidos {
        if let Ok(resto) = ruta.strip_prefix(&l.ruta) {
            let mut partes = vec![l.nombre.to_string()];
            partes.extend(resto.iter().map(|c| c.to_string_lossy().into_owned()));
            return partes.join(" › ");
        }
    }
    ruta.display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres() {
        let base = std::env::temp_dir();
        let c = [Lugar {
            nombre: "Descargas",
            ruta: base.join("Downloads"),
        }];
        assert_eq!(nombre_de(&base.join("Downloads"), &c), "Descargas");
        assert_eq!(nombre_de(&base.join("Facu"), &c), "Facu");
        assert_eq!(
            ruta_legible(&base.join("Downloads").join("PDF").join("a.pdf"), &c),
            "Descargas › PDF › a.pdf"
        );
        assert!(es_conocida(&base.join("DOWNLOADS"), &c));
        assert!(!es_conocida(&base, &c));
        assert!(contiene(&base, c.iter().map(|l| l.ruta.as_path())));
        assert!(!contiene(
            &base.join("Down"),
            c.iter().map(|l| l.ruta.as_path())
        ));
        let otra = base.join("x");
        assert_eq!(ruta_legible(&otra, &c), otra.display().to_string());
    }

    #[test]
    fn como_se_llama_una_carpeta() {
        let base = std::env::temp_dir();
        let c = [Lugar {
            nombre: "Imágenes",
            ruta: base.join("Bilder"),
        }];
        let es = |carpeta: &str, nombre: &str| Nombres::de(&base.join(carpeta), &c).es(nombre);
        for carpeta in [
            "Bilder",
            "Imágenes",
            "IMÁGENES",
            "imagenes",
            "Ima\u{301}genes",
            "Pictures",
        ] {
            assert!(es(carpeta, "Imágenes"), "{carpeta}");
            assert!(!es(carpeta, "Documentos"), "{carpeta}");
        }
        assert!(es("Bilder", "bilder") && es("Music", "Música") && es("pdf", "PDF"));
        assert!(!es("Imágenes viejas", "Imágenes") && !es("PDF", ""));
        // Un disco entero no se llama de ninguna manera.
        let raiz = base.ancestors().last().unwrap();
        assert!(!Nombres::de(raiz, &c).es("Imágenes"));
    }
}
