//! Qué carpetas se pueden ordenar.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Resultado};
use crate::historial;
use crate::nucleo::lexists;
use crate::rutas::{EstiloRuta, RutaPura};
use crate::unicode::casefold;

const DIRS_SISTEMA_POSIX: &[&str] = &[
    "/etc",
    "/usr",
    "/bin",
    "/sbin",
    "/lib",
    "/lib32",
    "/lib64",
    "/libx32",
    "/boot",
    "/dev",
    "/proc",
    "/sys",
    "/run",
    "/System",
    "/Library",
    "/Applications",
    "/private/etc",
    "/var/lib",
    "/var/log",
    "/var/run",
];

/// Primer nivel de cualquier disco.
const DIRS_SISTEMA_WINDOWS: &[&str] = &[
    "windows",
    "windows.old",
    "$windows.~bt",
    "$windows.~ws",
    "$winreagent",
    "program files",
    "program files (x86)",
    "programdata",
    "$recycle.bin",
    "system volume information",
    "recovery",
    "perflogs",
    "msocache",
    "config.msi",
    "documents and settings",
    "boot",
    "efi",
];

/// En cualquier parte de la ruta: bibliotecas de juegos y de programas de la tienda.
const DIRS_DE_PROGRAMAS: &[&str] = &["steamapps", "steamlibrary", "windowsapps", "xboxgames"];

/// Carpetas de este equipo que hacen falta para decidir. Se pasan como parámetro para
/// que [`motivo_rechazo`] no dependa del disco y se pueda probar con cualquier sistema.
#[derive(Debug, Clone, Default)]
pub struct Lugares {
    /// Carpeta personal.
    pub personal: Option<String>,
    /// Carpeta de archivos temporales. En Windows está dentro de `AppData`, pero adentro
    /// de ella sí se puede ordenar.
    pub temporales: Option<String>,
    /// Carpeta donde este programa guarda sus datos.
    pub datos: Option<String>,
    /// Disco del sistema (`C:`).
    pub disco_sistema: Option<String>,
}

impl Lugares {
    /// Los de este equipo.
    pub fn de_este_equipo() -> Self {
        let texto = |p: PathBuf| resolver(&p).to_string_lossy().into_owned();
        Lugares {
            personal: std::env::home_dir().map(texto),
            // En el navegador no hay, y preguntarlo rompe el programa.
            temporales: (!cfg!(target_family = "wasm")).then(|| texto(std::env::temp_dir())),
            datos: historial::directorio_base().ok().map(texto),
            disco_sistema: std::env::var("SystemDrive").ok(),
        }
    }
}

/// Componentes en minúsculas, para comparar rutas por partes y no por texto (así
/// `C:\Users\Ana2` no se confunde con `C:\Users\Ana`).
fn componentes(ruta: &str, estilo: EstiloRuta) -> Vec<String> {
    RutaPura::nueva(ruta, estilo)
        .partes()
        .iter()
        .map(|p| casefold(p))
        .collect()
}

/// Si `ruta` es `base` o está adentro.
fn dentro(ruta: &[String], base: &[String]) -> bool {
    !base.is_empty() && ruta.len() >= base.len() && ruta[..base.len()] == *base
}

/// Devuelve el motivo por el que `ruta` no se debe organizar, o `None`.
///
/// Función pura (no toca el disco): sirve tanto para rutas POSIX como Windows,
/// desde cualquier sistema operativo.
pub fn motivo_rechazo(ruta: &str, estilo: EstiloRuta, lugares: &Lugares) -> Option<String> {
    let r = RutaPura::nueva(ruta, estilo);
    let texto = r.a_cadena();
    let partes = componentes(ruta, estilo);
    let lugar = |l: &Option<String>| l.as_deref().map(|l| componentes(l, estilo));

    if r.es_raiz() {
        let del_sistema = match estilo {
            EstiloRuta::Posix => true,
            EstiloRuta::Windows => {
                let sistema = casefold(lugares.disco_sistema.as_deref().unwrap_or("C:"));
                let ancla = partes.first().map(String::as_str).unwrap_or_default();
                ancla.is_empty() || ancla == "\\" || ancla.starts_with(sistema.as_str())
            }
        };
        return del_sistema
            .then(|| format!("'{texto}' es la raíz del sistema: elegí una carpeta de adentro."));
    }

    let datos = lugar(&lugares.datos);
    if datos.is_some_and(|d| dentro(&partes, &d)) {
        return Some(format!(
            "'{texto}' es donde Organizador guarda el historial; no se puede ordenar."
        ));
    }
    let en_temporales = lugar(&lugares.temporales).is_some_and(|t| dentro(&partes, &t));

    if let Some(personal) = lugar(&lugares.personal) {
        if partes == personal {
            return Some(format!(
                "'{texto}' es tu carpeta personal; elegí una de adentro, como Descargas o \
                 Documentos."
            ));
        }
        if dentro(&personal, &partes) {
            return Some(format!(
                "'{texto}' contiene las carpetas personales; elegí una más puntual."
            ));
        }
        let (padre, hermana) = (
            personal.split_last().map(|(_, p)| p).unwrap_or_default(),
            partes.split_last().map(|(_, p)| p).unwrap_or_default(),
        );
        let de_personas = padre
            .last()
            .is_some_and(|p| matches!(p.as_str(), "users" | "home"));
        let publica = partes
            .last()
            .is_some_and(|p| matches!(p.as_str(), "public" | "shared"));
        if de_personas && padre == hermana && !publica {
            return Some(format!("'{texto}' es la carpeta personal de otra persona."));
        }
        if dentro(&partes, &personal) && !en_temporales {
            let primera = partes[personal.len()].as_str();
            let interna = primera.starts_with('.')
                || (estilo == EstiloRuta::Windows && primera == "appdata")
                || (cfg!(target_os = "macos") && primera == "library");
            if interna {
                return Some(format!(
                    "'{texto}' guarda datos de tus programas; no se puede ordenar."
                ));
            }
        }
    }

    if partes
        .iter()
        .any(|p| DIRS_DE_PROGRAMAS.contains(&p.as_str()))
    {
        return Some(format!(
            "'{texto}' guarda programas o juegos instalados; no se puede ordenar."
        ));
    }
    let del_sistema = match estilo {
        EstiloRuta::Windows => partes
            .get(1)
            .is_some_and(|p| DIRS_SISTEMA_WINDOWS.contains(&p.as_str())),
        EstiloRuta::Posix => {
            !en_temporales
                && DIRS_SISTEMA_POSIX
                    .iter()
                    .any(|d| dentro(&partes, &componentes(d, estilo)))
        }
    };
    del_sistema.then(|| format!("'{texto}' es una carpeta del sistema; no se puede ordenar."))
}

/// `os.path.expanduser` (solo `~` y `~/...`; `~usuario` en Unix lee `/etc/passwd`).
fn expandir_usuario(s: &str) -> String {
    if !s.starts_with('~') {
        return s.to_string();
    }
    let es_sep = |c: char| c == '/' || (cfg!(windows) && c == '\\');
    let i = s[1..].find(es_sep).map_or(s.len(), |p| p + 1);
    let (usuario, resto) = (&s[1..i], &s[i..]);
    let casa: Option<String> = if usuario.is_empty() {
        std::env::home_dir().map(|p| p.to_string_lossy().into_owned())
    } else if cfg!(unix) {
        fs::read_to_string("/etc/passwd").ok().and_then(|t| {
            t.lines().find_map(|l| {
                let c: Vec<&str> = l.split(':').collect();
                (c.len() > 5 && c[0] == usuario).then(|| c[5].to_string())
            })
        })
    } else {
        None
    };
    match casa {
        None => s.to_string(),
        Some(c) => {
            let c = if cfg!(windows) {
                c
            } else {
                c.trim_end_matches('/').to_string()
            };
            let r = format!("{c}{resto}");
            if r.is_empty() {
                "/".to_string()
            } else {
                r
            }
        }
    }
}

/// La ruta de verdad: sin enlaces en el medio ni nombres cortos de Windows (`JUANPE~1`). Si no
/// se puede saber, la misma.
pub(crate) fn resolver(p: &Path) -> PathBuf {
    fs::canonicalize(p).map_or_else(|_| p.to_path_buf(), sin_prefijo_verbatim)
}

/// Quita el prefijo `\\?\` que agrega `canonicalize` en Windows.
pub(crate) fn sin_prefijo_verbatim(p: PathBuf) -> PathBuf {
    if cfg!(windows) {
        let s = p.to_string_lossy();
        if let Some(r) = s.strip_prefix("\\\\?\\UNC\\") {
            return PathBuf::from(format!("\\\\{r}"));
        }
        if let Some(r) = s.strip_prefix("\\\\?\\") {
            return PathBuf::from(r);
        }
    }
    p
}

/// Valida y devuelve la ruta absoluta (resuelta) de la carpeta a organizar.
pub fn validar_carpeta(carpeta: &Path) -> Resultado<PathBuf> {
    let texto = carpeta.to_string_lossy().into_owned();
    let ruta = if texto.is_empty() {
        PathBuf::from(".")
    } else if texto.starts_with('~') {
        PathBuf::from(expandir_usuario(&texto))
    } else {
        carpeta.to_path_buf()
    };
    if !lexists(&ruta) {
        return Err(Error::CarpetaInvalida(format!(
            "La carpeta '{texto}' no existe."
        )));
    }
    let no_es_carpeta = || Error::CarpetaInvalida(format!("'{texto}' no es una carpeta."));
    let resuelta = match fs::canonicalize(&ruta) {
        Ok(p) => sin_prefijo_verbatim(p),
        // Hay discos virtuales que no saben decir su ruta real.
        Err(_) if ruta.is_dir() => std::path::absolute(&ruta)?,
        Err(_) => return Err(no_es_carpeta()),
    };
    if !resuelta.is_dir() {
        return Err(no_es_carpeta());
    }
    let Some(como_texto) = resuelta.to_str() else {
        // Lo que se guarda en el historial tiene que servir para volver atrás.
        return Err(Error::CarpetaInvalida(format!(
            "El nombre de '{texto}' tiene caracteres que no se pueden guardar; cambialo y \
             volvé a intentar."
        )));
    };
    let estilo = EstiloRuta::host();
    if let Some(motivo) = motivo_rechazo(como_texto, estilo, &Lugares::de_este_equipo()) {
        return Err(Error::CarpetaInvalida(motivo));
    }
    // Un disco que no es el del sistema se puede ordenar, salvo que tenga otro Windows.
    if RutaPura::nueva(como_texto, estilo).es_raiz() && resuelta.join("Windows").is_dir() {
        return Err(Error::CarpetaInvalida(format!(
            "'{como_texto}' tiene un sistema instalado; elegí una carpeta de adentro."
        )));
    }
    Ok(resuelta)
}
