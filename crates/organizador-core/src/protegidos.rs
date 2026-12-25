//! Lo que se deja donde está: archivos que al moverse dejan de servir (accesos
//! directos, descargas a medias, piezas de programas) y carpetas que son una unidad.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use organizador_sistema::archivos::Atributos;
use serde::{Deserialize, Serialize};

use crate::textos::miles;
use crate::unicode::casefold;

/// Por qué algo se queda en su lugar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Motivo {
    /// Un acceso directo: el ícono que abre un programa o una página.
    AccesoDirecto,
    /// Una descarga que todavía no terminó.
    DescargaSinTerminar,
    /// Un archivo temporal o de bloqueo.
    Temporal,
    /// Una pieza de un programa (`.dll` y similares).
    InternoDePrograma,
    /// Una carpeta con un programa o un juego adentro.
    Programa,
    /// Una carpeta de un proyecto de programación o de edición.
    Proyecto,
    /// Una página web guardada, con su carpeta de archivos.
    PaginaGuardada,
    /// Una carpeta donde otro programa guarda sus datos (partidas, correo).
    DatosDePrograma,
    /// Una de las carpetas del sistema (Documentos, Escritorio), o una que la contiene.
    Personal,
    /// La persona pidió no mover los que se llaman así.
    Excluido,
    /// Una regla de la persona dice que no se mueve.
    Regla,
    /// Es este mismo programa.
    EstePrograma,
    /// En la carpeta de destino ya hay otro con ese nombre y a este no se le puede cambiar.
    NombreOcupado,
    /// El nombre tiene caracteres que no se podrían anotar para deshacer.
    NombreRaro,
    /// El destino pasaría el límite de largo de Windows.
    NombreLargo,
    /// Es de Windows o de macOS (`desktop.ini`).
    DelSistema,
    /// Es un archivo oculto.
    Oculto,
}

impl Motivo {
    /// Si no vale la pena mencionarlo: están en casi todas las carpetas.
    pub fn discreto(self) -> bool {
        matches!(self, Motivo::DelSistema | Motivo::Oculto)
    }

    /// Si tiene sentido ofrecer «Mover igual» para un archivo.
    pub fn se_puede_forzar(self) -> bool {
        matches!(
            self,
            Motivo::AccesoDirecto | Motivo::Temporal | Motivo::InternoDePrograma | Motivo::Excluido
        )
    }

    /// «1 acceso directo», «3 descargas sin terminar».
    pub fn contar(self, n: usize) -> String {
        let (uno, varios) = match self {
            Motivo::AccesoDirecto => ("acceso directo", "accesos directos"),
            Motivo::DescargaSinTerminar => ("descarga sin terminar", "descargas sin terminar"),
            Motivo::Temporal => ("archivo temporal", "archivos temporales"),
            Motivo::InternoDePrograma => ("pieza de un programa", "piezas de programas"),
            Motivo::Programa => ("carpeta de un programa", "carpetas de programas"),
            Motivo::Proyecto => ("carpeta de un proyecto", "carpetas de proyectos"),
            Motivo::PaginaGuardada => ("página guardada", "páginas guardadas"),
            Motivo::DatosDePrograma => (
                "carpeta con datos de un programa",
                "carpetas con datos de programas",
            ),
            Motivo::Personal => ("carpeta personal", "carpetas personales"),
            Motivo::Excluido => ("que pediste no mover", "que pediste no mover"),
            Motivo::Regla => ("por una regla tuya", "por reglas tuyas"),
            Motivo::EstePrograma => ("es este programa", "son de este programa"),
            Motivo::NombreOcupado => ("con el nombre ocupado", "con el nombre ocupado"),
            Motivo::NombreRaro => ("con un nombre ilegible", "con nombres ilegibles"),
            Motivo::NombreLargo => (
                "con un nombre demasiado largo",
                "con nombres demasiado largos",
            ),
            Motivo::DelSistema => ("archivo del sistema", "archivos del sistema"),
            Motivo::Oculto => ("archivo oculto", "archivos ocultos"),
        };
        format!("{} {}", miles(n), if n == 1 { uno } else { varios })
    }

    /// Por qué conviene dejarlo, en una frase.
    pub fn explicacion(self) -> &'static str {
        match self {
            Motivo::AccesoDirecto => "Son los íconos que abren tus programas y páginas.",
            Motivo::DescargaSinTerminar => "Si se mueven, la descarga puede fallar.",
            Motivo::Temporal => "Los usa un programa mientras está abierto.",
            Motivo::InternoDePrograma => "Un programa los necesita al lado para funcionar.",
            Motivo::Programa => "Si se separan sus archivos, el programa deja de abrir.",
            Motivo::Proyecto => "Sus archivos dependen de estar juntos.",
            Motivo::PaginaGuardada => "La página necesita la carpeta que tiene al lado.",
            Motivo::DatosDePrograma => "Otro programa espera encontrarlos ahí.",
            Motivo::Personal => "El sistema y tus programas esperan encontrarla ahí.",
            Motivo::Excluido => "Coinciden con lo que escribiste en «No mover».",
            Motivo::Regla => "Lo decidiste con «Siempre así».",
            Motivo::EstePrograma => "Es el programa que estás usando.",
            Motivo::NombreOcupado => {
                "En la carpeta de destino ya hay otros con ese nombre, y estos se nombran entre \
                 ellos: si se les cambia, dejan de funcionar."
            }
            Motivo::NombreRaro => "No se podría deshacer: el nombre tiene caracteres inválidos.",
            Motivo::NombreLargo => "Windows no los podría abrir en la carpeta nueva.",
            Motivo::DelSistema => "Los usa el sistema para mostrar la carpeta.",
            Motivo::Oculto => "El sistema no los muestra normalmente.",
        }
    }
}

/// Nombres (en minúsculas) de todo lo que hay en una carpeta, para reconocer archivos
/// que dependen de otro que tienen al lado.
#[derive(Debug, Clone, Default)]
pub struct Vecinos {
    nombres: HashSet<String>,
    /// Los que terminan en `.part`, sin esa terminación.
    descargas: Vec<String>,
}

impl Vecinos {
    /// A partir de los nombres de la carpeta.
    pub fn nuevo<S: AsRef<str>>(nombres: impl IntoIterator<Item = S>) -> Self {
        let mut v = Vecinos::default();
        for n in nombres {
            let n = casefold(n.as_ref());
            if let Some(b) = n.strip_suffix(".part") {
                v.descargas.push(b.to_string());
            }
            v.nombres.insert(n);
        }
        v
    }

    /// Si hay algo con ese nombre (ya en minúsculas).
    pub fn hay(&self, nombre: &str) -> bool {
        self.nombres.contains(nombre)
    }
}

/// Descargas a medias de los navegadores y programas de descarga más usados.
const DESCARGAS: &[&str] = &[
    ".crdownload",
    ".part",
    ".partial",
    ".opdownload",
    ".brave-download",
    ".download",
    ".fdmdownload",
    ".aria2",
    ".filepart",
    ".!ut",
    ".!qb",
    ".bc!",
];
const ACCESOS: &[&str] = &[
    ".lnk",
    ".url",
    ".website",
    ".webloc",
    ".desktop",
    ".appref-ms",
];
const TEMPORALES: &[&str] = &[
    ".tmp",
    ".temp",
    ".dmp",
    ".etl",
    ".lock",
    ".lck",
    ".swp",
    ".laccdb",
    ".ldb",
    ".dwl",
    ".dwl2",
    ".library-ms",
    ".search-ms",
    ".icloud",
];
const INTERNOS: &[&str] = &[
    ".dll", ".sys", ".ocx", ".drv", ".mui", ".cpl", ".lib", ".pdb", ".winmd",
];
const DEL_SISTEMA: &[&str] = &[
    "desktop.ini",
    "thumbs.db",
    "ehthumbs.db",
    "ehthumbs_vista.db",
    "iconcache.db",
    "autorun.inf",
    "pagefile.sys",
    "hiberfil.sys",
    "swapfile.sys",
    ".ds_store",
    ".localized",
    ".directory",
    "icon\r",
];

/// Motivo para no mover un archivo, según su nombre, su tamaño y lo que tiene al lado.
/// No mira si está oculto (eso depende de las opciones).
pub fn motivo_archivo(
    nombre: &str,
    tamano: u64,
    atributos: Atributos,
    vecinos: &Vecinos,
) -> Option<Motivo> {
    let n = casefold(nombre);
    if atributos.sistema
        || DEL_SISTEMA.contains(&n.as_str())
        || n.starts_with("ntuser.")
        || n.starts_with("._")
    {
        return Some(Motivo::DelSistema);
    }
    let termina = |lista: &[&str]| lista.iter().any(|e| n.ends_with(e) && n.len() > e.len());
    if termina(DESCARGAS) || descarga_al_lado(&n, tamano, vecinos) {
        return Some(Motivo::DescargaSinTerminar);
    }
    if n.starts_with("~$") || n.starts_with(".~lock.") || termina(TEMPORALES) {
        return Some(Motivo::Temporal);
    }
    if termina(ACCESOS) {
        return Some(Motivo::AccesoDirecto);
    }
    if termina(INTERNOS) {
        return Some(Motivo::InternoDePrograma);
    }
    None
}

/// Si `n` es el lugar reservado de una descarga en curso: Firefox deja un archivo
/// vacío con el nombre final mientras baja el contenido en otro que termina en `.part`.
fn descarga_al_lado(n: &str, tamano: u64, vecinos: &Vecinos) -> bool {
    [".part", ".crdownload", ".aria2", ".partial"]
        .iter()
        .any(|e| vecinos.hay(&format!("{n}{e}")))
        || (tamano == 0 && {
            let base = n.split('.').next().unwrap_or(n);
            !base.is_empty() && vecinos.descargas.iter().any(|d| d.starts_with(base))
        })
}

/// Carpetas que no se abren nunca, estén donde estén.
const CARPETAS_DE_PROYECTO: &[&str] = &[
    ".git",
    ".svn",
    ".hg",
    "node_modules",
    ".venv",
    "venv",
    "__pycache__",
    ".vs",
    ".idea",
];
const CARPETAS_DE_PROGRAMAS: &[&str] = &[
    "steamapps",
    "steamlibrary",
    "windowsapps",
    "xboxgames",
    "epic games",
    "gog games",
    "riot games",
    "program files",
    "program files (x86)",
];
const CARPETAS_CON_DATOS: &[&str] = &[
    "appdata",
    ".config",
    ".organizador",
    "my games",
    "mis juegos",
    "saved games",
    "juegos guardados",
    "archivos de outlook",
    "outlook files",
    "plantillas personalizadas de office",
    "custom office templates",
    "blocs de notas de onenote",
    "onenote notebooks",
    "windowspowershell",
    "powershell",
    "video_ts",
    "audio_ts",
    "bdmv",
];
/// Sufijos con los que los navegadores nombran la carpeta de una página guardada,
/// según el idioma.
const SUFIJOS_DE_PAGINA: &[&str] = &[
    "_files",
    "_archivos",
    ".files",
    "_arquivos",
    "_ficheiros",
    "_fichiers",
    "_fitxers",
    "_file",
    "-dateien",
    "_bestanden",
];
/// Archivos cuya presencia indica que la carpeta es un proyecto.
const MARCAS_DE_PROYECTO: &[&str] = &[
    ".git",
    ".svn",
    ".hg",
    "node_modules",
    "package.json",
    "cargo.toml",
    "pyvenv.cfg",
    "pyproject.toml",
    "cmakelists.txt",
    "build.gradle",
    "pom.xml",
    "project.godot",
    ".venv",
];
const EXT_DE_PROYECTO: &[&str] = &[
    ".sln",
    ".csproj",
    ".prproj",
    ".als",
    ".flp",
    ".aup3",
    ".aup",
    ".lrcat",
    ".drp",
    ".uproject",
    ".xcodeproj",
    ".kdenlive",
];
/// Archivos cuya presencia indica que la carpeta es de un programa o un juego.
const MARCAS_DE_PROGRAMA: &[&str] = &[
    "steam_api.dll",
    "steam_api64.dll",
    "unityplayer.dll",
    "autorun.inf",
    "app.asar",
];

/// Motivo para no entrar en una carpeta, por su nombre.
pub fn motivo_por_nombre(nombre: &str, vecinos: &Vecinos) -> Option<Motivo> {
    let n = casefold(nombre);
    if CARPETAS_DE_PROYECTO.contains(&n.as_str()) {
        return Some(Motivo::Proyecto);
    }
    if CARPETAS_DE_PROGRAMAS.contains(&n.as_str()) {
        return Some(Motivo::Programa);
    }
    if CARPETAS_CON_DATOS.contains(&n.as_str()) || n.ends_with(".lrdata") {
        return Some(Motivo::DatosDePrograma);
    }
    for s in SUFIJOS_DE_PAGINA {
        if let Some(base) = n.strip_suffix(s) {
            if vecinos.hay(&format!("{base}.html")) || vecinos.hay(&format!("{base}.htm")) {
                return Some(Motivo::PaginaGuardada);
            }
        }
    }
    None
}

/// Si `nombre` es la página de una carpeta que tiene al lado (`Boleto.html` y
/// `Boleto_archivos`): se quedan los dos.
pub fn es_pagina_con_carpeta(nombre: &str, vecinos: &Vecinos) -> bool {
    let n = casefold(nombre);
    let Some(base) = n.strip_suffix(".html").or_else(|| n.strip_suffix(".htm")) else {
        return false;
    };
    SUFIJOS_DE_PAGINA
        .iter()
        .any(|s| vecinos.hay(&format!("{base}{s}")))
}

/// Motivo por el que lo que hay **directamente** en una carpeta indica que es una unidad.
fn motivo_por_contenido(nombres: &[String]) -> Option<Motivo> {
    let mut exe = false;
    let mut pieza = false;
    for n in nombres {
        let n = n.as_str();
        if MARCAS_DE_PROYECTO.contains(&n) || EXT_DE_PROYECTO.iter().any(|e| n.ends_with(e)) {
            return Some(Motivo::Proyecto);
        }
        if MARCAS_DE_PROGRAMA.contains(&n) || (n.starts_with("unins") && n.ends_with(".exe")) {
            return Some(Motivo::Programa);
        }
        exe |= n.ends_with(".exe");
        pieza |= n.ends_with(".dll") || n.ends_with(".pak") || n.ends_with(".asar");
    }
    (exe && pieza).then_some(Motivo::Programa)
}

/// Cuántas entradas se revisan como mucho antes de dar por buena una rama.
const LIMITE_DE_RAMA: usize = 20_000;

/// Motivo para dejar entera una subcarpeta: por su nombre, o porque en ella o en
/// cualquiera de las que contiene hay un programa o un proyecto.
///
/// Se mira toda la rama a propósito: en `App/bin/app.exe` y `App/res/icono.png`, la
/// carpeta `App` no tiene nada que la delate, pero separar sus partes la rompe.
pub fn motivo_rama(ruta: &Path, nombre: &str, vecinos: &Vecinos) -> Option<Motivo> {
    if let Some(m) = motivo_por_nombre(nombre, vecinos) {
        return Some(m);
    }
    let mut pendientes = vec![ruta.to_path_buf()];
    let mut vistas = 0usize;
    while let Some(d) = pendientes.pop() {
        let Ok(entradas) = fs::read_dir(&d) else {
            continue;
        };
        let mut nombres = Vec::new();
        for e in entradas.flatten() {
            vistas += 1;
            let n = casefold(&e.file_name().to_string_lossy());
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                pendientes.push(e.path());
            }
            nombres.push(n);
        }
        if let Some(m) = motivo_por_contenido(&nombres) {
            return Some(m);
        }
        if vistas > LIMITE_DE_RAMA {
            break;
        }
    }
    None
}

/// Si la carpeta que se quiere ordenar parece ser, ella misma, un programa o un proyecto:
/// separar lo que tiene suelto lo puede romper. `nombres` es lo que tiene en el primer
/// nivel, en minúsculas.
pub fn parece<'a>(nombres: impl Iterator<Item = &'a str>) -> Option<Motivo> {
    // Muchos pendrives tienen uno en la raíz y no son un programa.
    let nombres: Vec<String> = nombres
        .filter(|n| *n != "autorun.inf")
        .map(str::to_string)
        .collect();
    motivo_por_contenido(&nombres)
}

/// Si la carpeta elegida es, sin ninguna duda, un proyecto: ahí ni se ofrece entrar en las
/// subcarpetas.
pub fn motivo_raiz(ruta: &Path) -> Option<Motivo> {
    [".git", "node_modules", ".svn", ".hg"]
        .iter()
        .any(|m| fs::symlink_metadata(ruta.join(m)).is_ok())
        .then_some(Motivo::Proyecto)
}

/// Motivo para dejar entera una subcarpeta por lo que tiene **directamente** adentro, sin
/// mirar más abajo. Los nombres van en minúsculas.
pub fn motivo_de_nivel<'a>(
    _nombre: &str,
    carpetas: impl Iterator<Item = &'a str>,
    archivos: impl Iterator<Item = &'a str>,
) -> Option<Motivo> {
    let nombres: Vec<String> = carpetas.chain(archivos).map(str::to_string).collect();
    motivo_por_contenido(&nombres)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archivo(nombre: &str, vecinos: &[&str]) -> Option<Motivo> {
        motivo_archivo(
            nombre,
            10,
            Atributos::default(),
            &Vecinos::nuevo(vecinos.iter().copied()),
        )
    }

    #[test]
    fn archivos_que_se_quedan() {
        use Motivo::*;
        for (n, m) in [
            ("desktop.ini", DelSistema),
            ("Thumbs.db", DelSistema),
            ("NTUSER.DAT", DelSistema),
            ("._foto.jpg", DelSistema),
            ("Peli.mkv.crdownload", DescargaSinTerminar),
            ("Sin confirmar 12345.crdownload", DescargaSinTerminar),
            ("archivo.zip.part", DescargaSinTerminar),
            ("~$informe.docx", Temporal),
            (".~lock.informe.odt#", Temporal),
            ("x.TMP", Temporal),
            ("Google Chrome.lnk", AccesoDirecto),
            ("YouTube.url", AccesoDirecto),
            ("motor.dll", InternoDePrograma),
        ] {
            assert_eq!(archivo(n, &[]), Some(m), "{n}");
        }
        for n in [
            "foto.jpg",
            "setup.exe",
            "part",
            "tmp",
            "url.txt",
            "lnk",
            ".part",
            "notas.dll.txt",
        ] {
            assert_eq!(archivo(n, &[]), None, "{n}");
        }
    }

    #[test]
    fn el_lugar_reservado_de_una_descarga() {
        assert_eq!(
            archivo("video.mp4", &["video.mp4", "video.mp4.part"]),
            Some(Motivo::DescargaSinTerminar)
        );
        let v = Vecinos::nuevo(["peli.mkv", "peli.AbC1.mkv.part"]);
        assert_eq!(
            motivo_archivo("peli.mkv", 0, Atributos::default(), &v),
            Some(Motivo::DescargaSinTerminar)
        );
        assert_eq!(
            motivo_archivo("peli.mkv", 5, Atributos::default(), &v),
            None
        );
        assert_eq!(
            motivo_archivo("vacio.txt", 0, Atributos::default(), &v),
            None
        );
    }

    #[test]
    fn atributo_de_sistema() {
        let a = Atributos {
            sistema: true,
            ..Atributos::default()
        };
        assert_eq!(
            motivo_archivo("cualquiera.jpg", 1, a, &Vecinos::default()),
            Some(Motivo::DelSistema)
        );
    }

    #[test]
    fn ramas_que_son_una_unidad() {
        let t = tempfile::tempdir().unwrap();
        let crear = |r: &str| {
            let p = t.path().join(r);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, "x").unwrap();
        };
        for r in [
            "Portable/obs.exe",
            "Portable/obs.dll",
            "Profunda/bin/app.exe",
            "Profunda/bin/q.dll",
            "Profunda/res/i.png",
            "web/package.json",
            "Video/corto.prproj",
            "Instaladores/setup.exe",
            "Instaladores/otro.exe",
            "Fotos/2024/a.jpg",
            "My Games/Skyrim/p.ess",
            "Boleto_archivos/logo.png",
            "Sola_archivos/logo.png",
            "Boleto.html",
        ] {
            crear(r);
        }
        let v = Vecinos::nuevo(["Boleto.html", "Boleto_archivos", "Sola_archivos"]);
        let m = |n: &str| motivo_rama(&t.path().join(n), n, &v);
        assert_eq!(m("Portable"), Some(Motivo::Programa));
        assert_eq!(m("Profunda"), Some(Motivo::Programa));
        assert_eq!(m("web"), Some(Motivo::Proyecto));
        assert_eq!(m("Video"), Some(Motivo::Proyecto));
        assert_eq!(m("Instaladores"), None);
        assert_eq!(m("Fotos"), None);
        assert_eq!(m("My Games"), Some(Motivo::DatosDePrograma));
        assert_eq!(m("Boleto_archivos"), Some(Motivo::PaginaGuardada));
        assert_eq!(m("Sola_archivos"), None);
        assert!(es_pagina_con_carpeta("Boleto.html", &v));
        assert!(!es_pagina_con_carpeta("Otra.html", &v));
    }

    #[test]
    fn textos() {
        assert_eq!(Motivo::AccesoDirecto.contar(1), "1 acceso directo");
        assert_eq!(Motivo::AccesoDirecto.contar(1200), "1.200 accesos directos");
        assert!(Motivo::DelSistema.discreto() && !Motivo::AccesoDirecto.discreto());
    }
}
