//! Lo que se deja donde está: archivos que al moverse dejan de servir (accesos
//! directos, descargas a medias, piezas de programas) y carpetas que son una unidad.

use std::borrow::Cow;
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::Path;

use organizador_sistema::archivos::Atributos;
use serde::{Deserialize, Serialize};

use crate::categorias::categoria_de;
use crate::textos::{miles, segun};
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
    /// Una regla de la persona dice que no se mueve, o que va a la carpeta en la que está.
    Regla,
    /// La carpeta que se ordena ya es la de los archivos de ese tipo, y se llama así: una foto
    /// en Imágenes.
    YaEsta(&'static str),
    /// Es este mismo programa.
    EstePrograma,
    /// En la carpeta de destino ya hay otro con ese nombre y a este no se le puede cambiar.
    NombreOcupado,
    /// El nombre no se podría anotar para deshacer, o Windows no lo entiende.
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
            Motivo::YaEsta(en) => {
                return format!("{} que ya {} en {en}", miles(n), segun(n, "está", "están"));
            }
            Motivo::EstePrograma => ("de este programa", "de este programa"),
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
            Motivo::DescargaSinTerminar => {
                "Si se mueve algo a medio bajar, la descarga puede fallar."
            }
            Motivo::Temporal => "Los usa un programa mientras está abierto.",
            Motivo::InternoDePrograma => "Un programa los necesita al lado para funcionar.",
            Motivo::Programa => "Si se separan sus archivos, el programa deja de abrir.",
            Motivo::Proyecto => "Sus archivos dependen de estar juntos.",
            Motivo::PaginaGuardada => "La página necesita la carpeta que tiene al lado.",
            Motivo::DatosDePrograma => "Otro programa espera encontrarlos ahí.",
            Motivo::Personal => "El sistema y tus programas esperan encontrarla ahí.",
            Motivo::Excluido => "Lo pediste en «No mover nunca».",
            Motivo::Regla => "Lo decidiste en «Tus reglas», en Ajustes.",
            Motivo::YaEsta(_) => "Esta carpeta ya es la de ese tipo de archivos.",
            Motivo::EstePrograma => "Es el programa que estás usando.",
            Motivo::NombreOcupado => {
                "En la carpeta de destino ya hay otros con ese nombre, y estos se nombran entre \
                 ellos: si se les cambia, dejan de funcionar."
            }
            Motivo::NombreRaro => {
                "El sistema no admite ese nombre: si se movieran, no se podrían devolver."
            }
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

/// Si Windows entendería otra cosa al leer ese nombre: le saca el punto o el espacio del final, y
/// `aux.txt` es un aparato. Hay archivos así (los crea quien descomprime sin usar el Explorador), y
/// al moverlos por su nombre se podría estar moviendo otro.
pub(crate) fn confunde_a_windows(nombre: &str) -> bool {
    const APARATOS: &[&str] = &["con", "prn", "aux", "nul", "conin$", "conout$"];
    let base = nombre.split('.').next().unwrap_or(nombre).trim_end();
    let base = base.to_ascii_lowercase();
    let con_numero = ["com", "lpt"].iter().any(|p| {
        base.strip_prefix(p).is_some_and(|n| {
            n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c))
        })
    });
    nombre.ends_with(['.', ' ']) || APARATOS.contains(&base.as_str()) || con_numero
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

/// Cómo se va a llamar una descarga a medias cuando termine: `peli.mkv` para
/// `peli.mkv.crdownload`.
pub fn al_terminar(nombre: &str) -> &str {
    DESCARGAS
        .iter()
        .find_map(|e| {
            let (base, fin) = nombre.split_at_checked(nombre.len().checked_sub(e.len())?)?;
            fin.eq_ignore_ascii_case(e).then_some(base)
        })
        .unwrap_or(nombre)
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
    ".vscode",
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
/// Carpetas que en una Mac son un archivo: un programa, una biblioteca de fotos.
const PROGRAMAS_DE_MAC: &str = ".app";
const PAQUETES_DE_MAC: &[&str] = &[
    ".band",
    ".logicx",
    ".fcpbundle",
    ".imovielibrary",
    ".photoslibrary",
    ".xcodeproj",
    ".xcworkspace",
    ".rtfd",
    ".pages",
    ".numbers",
    ".key",
];

/// Motivo para no entrar en una carpeta, por su nombre.
pub fn motivo_por_nombre(nombre: &str, vecinos: &Vecinos) -> Option<Motivo> {
    let n = casefold(nombre);
    if CARPETAS_DE_PROYECTO.contains(&n.as_str()) || termina_en(&n, PAQUETES_DE_MAC) {
        return Some(Motivo::Proyecto);
    }
    if CARPETAS_DE_PROGRAMAS.contains(&n.as_str()) || termina_en(&n, &[PROGRAMAS_DE_MAC]) {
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

fn termina_en(nombre: &str, lista: &[&str]) -> bool {
    lista
        .iter()
        .any(|e| nombre.ends_with(e) && nombre.len() > e.len())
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

// Qué delata a un programa o a un proyecto. Casi nada alcanza solo: un `package.json` o una
// `.dll` perdidos entre cien descargas no hacen de esa carpeta un proyecto ni un programa. Por
// eso se cuenta cuánto hay de lo suyo y cuánto que no tiene nada que ver.

/// Alcanzan solas, estén con lo que estén.
const SEGURAS_DE_PROYECTO: &[&str] = &[
    ".git",
    ".svn",
    ".hg",
    "node_modules",
    ".venv",
    "venv",
    "pyvenv.cfg",
    "project.godot",
    "projectsettings", // Unity
];
/// Lo que dejan los editores de código en cualquier carpeta que se abra con ellos.
const DE_UN_EDITOR: &[&str] = &[".vscode", ".idea", ".vs", "__pycache__"];
/// Archivos que describen un proyecto de programación.
const MARCAS_DE_CODIGO: &[&str] = &[
    "package.json",
    "cargo.toml",
    "pyproject.toml",
    "requirements.txt",
    "setup.py",
    "manage.py",
    "pipfile",
    "go.mod",
    "composer.json",
    "makefile",
    "cmakelists.txt",
    "build.gradle",
    "build.gradle.kts",
    "pom.xml",
    "gemfile",
    "pubspec.yaml",
    "platformio.ini",
];
const EXT_DE_CODIGO: &[&str] = &[
    ".sln",
    ".slnx",
    ".csproj",
    ".vbproj",
    ".fsproj",
    ".vcproj",
    ".vcxproj",
    ".cbp",
    ".uproject",
    ".xcodeproj",
    ".xcworkspace",
    ".code-workspace",
    ".iml",
    ".ino",
    ".pde",
];
/// Lo que suele haber al lado de esas marcas.
const COMPANIA_DE_CODIGO: &[&str] = &[
    // Carpetas.
    "src",
    "source",
    "include",
    "lib",
    "libs",
    "app",
    "test",
    "tests",
    "public",
    "assets",
    "dist",
    "build",
    "obj",
    "target",
    "vendor",
    "packages",
    "scripts",
    "properties",
    "debug",
    "release",
    "x64",
    "static",
    "templates",
    "css",
    "js",
    // Archivos.
    ".gitignore",
    ".gitattributes",
    ".editorconfig",
    ".env",
    "dockerfile",
    "docker-compose.yml",
    "readme.md",
    "license",
    "license.md",
    "license.txt",
    "package-lock.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "cargo.lock",
    "composer.lock",
    "go.sum",
    "tsconfig.json",
    "gradlew",
];
/// Carpetas de una página web, al lado de su `index.html`.
const DE_UNA_WEB: &[&str] = &[
    "css",
    "js",
    "img",
    "images",
    "imagenes",
    "imágenes",
    "assets",
    "styles",
    "scripts",
    "static",
    "fonts",
];
/// Proyectos que buscan lo que usan (videos, sonidos, piezas) donde estaba.
const EXT_DE_EDICION: &[&str] = &[
    ".prproj",
    ".aep",
    ".aepx",
    ".sesx",
    ".veg",
    ".drp",
    ".kdenlive",
    ".mlt",
    ".osp",
    ".camproj",
    ".tscproj",
    ".wlmp",
    ".mswmm",
    ".als",
    ".flp",
    ".rpp",
    ".aup",
    ".aup3",
    ".cpr",
    ".ptx",
    ".lrcat",
    ".sldasm",
    ".iam",
];

/// Lo que solo tiene un documento de LaTeX, o deja el programa que lo convierte en PDF.
const DE_LATEX: &[&str] = &[".bib", ".sty", ".cls", ".bst", ".aux", ".bbl", ".toc"];

/// Alcanzan para decir que es un programa, aunque el `.exe` esté en otra carpeta.
const SEGURAS_DE_PROGRAMA: &[&str] = &[
    "steam_api.dll",
    "steam_api64.dll",
    "unityplayer.dll",
    "app.asar",
];
/// Lo que solo sirve adentro de un programa.
const EXT_DE_PIEZAS: &[&str] = &[".dll", ".asar", ".ocx", ".so", ".dylib"];
/// Los datos de un juego. Sin él son un archivo más: hay quien junta mapas o mods.
const EXT_DE_DATOS: &[&str] = &[".pak", ".wad"];
/// Lo mismo, pero solo si se llama como el programa: Godot, Java, juegos viejos.
const EXT_CON_SU_NOMBRE: &[&str] = &[".pck", ".jar", ".dat"];
const CARPETAS_DE_UN_PROGRAMA: &[&str] = &[
    "bin",
    "data",
    "lib",
    "libs",
    "jre",
    "runtime",
    "resources",
    "locales",
    "lang",
    "languages",
    "plugins",
    "engine",
    "x64",
    "x86",
    "win64",
    "win32",
    "redist",
    "_redist",
    "_commonredist",
    "_internal",
    "mono",
    "monobleedingedge",
    "www",
];
/// Al lado de `bin`, dicen que es un programa entero.
const JUNTO_A_BIN: &[&str] = &[
    "data",
    "lib",
    "lib64",
    "libexec",
    "share",
    "include",
    "etc",
    "plugins",
    "obs-plugins",
    "resources",
];

/// Lo que hay directamente en una carpeta, con los nombres en minúsculas.
#[derive(Debug, Default)]
struct Nivel<'a> {
    /// Cómo se llama ella.
    nombre: String,
    carpetas: Vec<Cow<'a, str>>,
    archivos: Vec<Cow<'a, str>>,
}

/// Cuántos archivos hay de cada clase.
#[derive(Debug, Default, Clone, Copy)]
struct Cuenta {
    codigo: usize,
    dibujos: usize,
    fotos: usize,
    /// Videos y música.
    medios: usize,
    /// Los que usan los juegos adentro.
    sonidos: usize,
    pdf: usize,
    /// Documentos, comprimidos, instaladores: lo que hay en cualquier Descargas.
    varios: usize,
    exe: usize,
}

impl<'a> Nivel<'a> {
    fn nuevo(
        nombre: &str,
        carpetas: impl Iterator<Item = &'a str>,
        archivos: impl Iterator<Item = &'a str>,
    ) -> Self {
        Nivel {
            nombre: casefold(nombre),
            carpetas: carpetas.map(Cow::from).collect(),
            archivos: archivos.map(Cow::from).collect(),
        }
    }

    fn contar(&self) -> Cuenta {
        let mut c = Cuenta::default();
        for n in &self.archivos {
            // Las marcas se cuentan aparte.
            if termina_en(n, EXT_DE_CODIGO) || MARCAS_DE_CODIGO.contains(&n.as_ref()) {
                continue;
            }
            let ext = n.rsplit_once('.').map_or("", |(_, e)| e);
            let cual = match ext {
                "exe" => &mut c.exe,
                "ogg" | "wav" | "ogv" | "bik" => &mut c.sonidos,
                "jpg" | "jpeg" | "heic" => &mut c.fotos,
                // Están en cualquier lado: no dicen nada.
                "txt" | "md" | "html" | "htm" | "xml" | "log" | "tex" | "bib" | "csv" | "json"
                | "ini" | "inf" | "cfg" | "conf" | "config" | "yml" | "yaml" | "toml" | "bat"
                | "cmd" | "reg" | "properties" | "jar" | "pak" | "wad" => continue,
                _ => match categoria_de(n) {
                    "Código" => &mut c.codigo,
                    "Imágenes" | "Diseño" => &mut c.dibujos,
                    "Videos" | "Música" => &mut c.medios,
                    "PDF" => &mut c.pdf,
                    "Documentos"
                    | "Hojas de cálculo"
                    | "Presentaciones"
                    | "Comprimidos"
                    | "Programas e instaladores"
                    | "Libros electrónicos"
                    | "Correo y contactos"
                    | "Enlaces y torrents" => &mut c.varios,
                    _ => continue,
                },
            };
            *cual += 1;
        }
        c
    }

    /// Si un archivo se llama como la carpeta: `Robot/Robot.ino`. No está ahí de casualidad.
    fn es_el_principal(&self, archivo: &str) -> bool {
        !self.nombre.is_empty()
            && archivo
                .rsplit_once('.')
                .is_some_and(|(base, _)| base == self.nombre)
    }

    /// Cuánto pesan los archivos con alguna de estas terminaciones.
    fn marcas(&self, extensiones: &[&str]) -> usize {
        self.archivos
            .iter()
            .chain(&self.carpetas)
            .filter(|n| termina_en(n, extensiones))
            .map(|n| if self.es_el_principal(n) { 4 } else { 1 })
            .sum()
    }

    fn cuantos(&self, lista: &[&str]) -> usize {
        let todos = self.carpetas.iter().chain(&self.archivos);
        todos.filter(|n| lista.contains(&n.as_ref())).count()
    }

    fn hay_carpeta(&self, lista: &[&str]) -> usize {
        self.carpetas
            .iter()
            .filter(|n| lista.contains(&n.as_ref()))
            .count()
    }

    /// Por qué lo que hay acá es una unidad. `elegida`: es la carpeta que se quiere ordenar;
    /// si la persona la eligió, hay que estar más seguro para decirle que no conviene.
    fn motivo(&self, elegida: bool) -> Option<Motivo> {
        if self.cuantos(SEGURAS_DE_PROYECTO) > 0 {
            return Some(Motivo::Proyecto);
        }
        if self.es_de_codigo(elegida) || self.es_de_edicion(elegida) {
            return Some(Motivo::Proyecto);
        }
        self.es_programa(elegida).then_some(Motivo::Programa)
    }

    fn es_de_codigo(&self, elegida: bool) -> bool {
        let mut marcas = self.cuantos(MARCAS_DE_CODIGO)
            + self.marcas(EXT_DE_CODIGO)
            + 2 * self.cuantos(DE_UN_EDITOR);
        // Una página web hecha a mano: `index.html` con su `css/` o su `estilo.css`.
        if self.cuantos(&["index.html", "index.htm"]) > 0 {
            let suyos = self
                .archivos
                .iter()
                .filter(|n| termina_en(n, &[".css", ".js"]));
            if self.hay_carpeta(DE_UNA_WEB) + suyos.count() > 0 {
                marcas += 1;
            }
        }
        if marcas == 0 {
            return false;
        }
        let c = self.contar();
        let propios = marcas + self.cuantos(COMPANIA_DE_CODIGO) + c.codigo.min(5);
        // Una página puede tener fotos al lado; cien son las de las vacaciones.
        let muchas_fotos = (c.fotos + c.dibujos) / 10;
        let ajenos = c.varios + c.pdf + c.medios + c.sonidos + c.exe + muchas_fotos;
        if propios == 1 {
            // Un solo archivo no dice nada si está entre otras cosas.
            return ajenos + c.fotos + c.dibujos == 0;
        }
        ajenos * if elegida { 2 } else { 1 } <= propios
    }

    fn es_de_edicion(&self, elegida: bool) -> bool {
        let edicion = self.marcas(EXT_DE_EDICION);
        let tex = self.marcas(&[".tex"]);
        if edicion + tex == 0 {
            return false;
        }
        let c = self.contar();
        let medios = c.fotos + c.dibujos;
        let (propios, ajenos) = if edicion > 0 {
            (medios + c.medios + c.sonidos, c.varios + c.pdf + c.exe)
        } else if self.es_un_latex() {
            // Con sus figuras, que también pueden ser PDF.
            (medios + c.pdf, c.varios + c.exe + c.medios)
        } else if elegida {
            return false; // un `.tex` perdido
        } else {
            (medios, c.varios + c.exe + c.medios + c.pdf)
        };
        let propios = edicion + tex + propios.min(10);
        if elegida {
            ajenos * 6 <= propios
        } else {
            ajenos <= propios.div_ceil(3)
        }
    }

    /// Si al lado de un `.tex` está el PDF que sale de él, o algo más que lo delate.
    fn es_un_latex(&self) -> bool {
        self.marcas(DE_LATEX) > 0
            || self.archivos.iter().any(|n| {
                n.strip_suffix(".tex").is_some_and(|base| {
                    let suyo = |x: &Cow<str>| x.strip_suffix(".pdf") == Some(base);
                    self.archivos.iter().any(suyo)
                })
            })
    }

    fn es_programa(&self, elegida: bool) -> bool {
        let exe: Vec<&str> = self
            .archivos
            .iter()
            .filter_map(|n| n.strip_suffix(".exe"))
            .collect();
        let seguras = self.cuantos(SEGURAS_DE_PROGRAMA)
            // Muchos pendrives tienen un `autorun.inf` en la raíz y no son un programa.
            + usize::from(!elegida && !exe.is_empty() && self.archivos.iter().any(|n| n == "autorun.inf"))
            + exe.iter().filter(|n| n.starts_with("unins")).count()
            // `Juego.exe` y `Juego_Data`: Unity.
            + self
                .carpetas
                .iter()
                .filter(|n| n.strip_suffix("_data").is_some_and(|b| exe.contains(&b)))
                .count()
            // Un servidor de Minecraft y parecidos.
            + usize::from(
                self.archivos.iter().any(|n| n.ends_with(".jar"))
                    && self.cuantos(&["libraries", "eula.txt", "server.properties"]) > 0,
            );
        let sueltas = self
            .archivos
            .iter()
            .filter(|n| {
                termina_en(n, EXT_DE_PIEZAS)
                    || (!exe.is_empty() && termina_en(n, EXT_DE_DATOS))
                    || (termina_en(n, EXT_CON_SU_NOMBRE)
                        && n.rsplit_once('.').is_some_and(|(b, _)| exe.contains(&b)))
            })
            .count();
        let mut piezas = seguras * 2 + sueltas;
        // Entre varios instaladores, una carpeta `data` no es de ninguno.
        if (1..=2).contains(&exe.len()) || sueltas > 0 {
            piezas += self.hay_carpeta(CARPETAS_DE_UN_PROGRAMA);
        }
        let es_un_arbol = self.hay_carpeta(&["bin"]) > 0 && self.hay_carpeta(JUNTO_A_BIN) > 0;
        if piezas == 0 && !es_un_arbol {
            return false;
        }
        let c = self.contar();
        let mut ajenos = c.varios + c.pdf + c.medios + c.fotos;
        if exe.is_empty() && seguras == 0 {
            let nada_mas = ajenos + c.sonidos == 0;
            return nada_mas && (es_un_arbol || (sueltas > 1 && c.dibujos == 0));
        }
        // Muchos programas con pocas piezas son una colección de instaladores.
        ajenos += exe.len().saturating_sub(piezas + 2);
        if elegida {
            ajenos * 2 <= piezas
        } else if seguras + sueltas == 0 {
            // Solo por tener al lado una carpeta que se llama `data`.
            ajenos <= piezas
        } else {
            ajenos <= piezas * 3
        }
    }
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
    // Primero lo de más arriba: es donde suelen estar las marcas.
    let mut pendientes = VecDeque::from([ruta.to_path_buf()]);
    let mut vistas = 0usize;
    while let Some(d) = pendientes.pop_front() {
        let Ok(entradas) = fs::read_dir(&d) else {
            continue;
        };
        let mut nivel = Nivel {
            nombre: d
                .file_name()
                .map_or(String::new(), |n| casefold(&n.to_string_lossy())),
            ..Nivel::default()
        };
        for e in entradas.flatten() {
            vistas += 1;
            let n = casefold(&e.file_name().to_string_lossy()).into();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                nivel.carpetas.push(n);
                pendientes.push_back(e.path());
            } else {
                nivel.archivos.push(n);
            }
        }
        if let Some(m) = nivel.motivo(false) {
            return Some(m);
        }
        if vistas > LIMITE_DE_RAMA {
            break;
        }
    }
    None
}

/// Si la carpeta que se quiere ordenar parece ser, ella misma, un programa o un proyecto:
/// separar lo que tiene suelto lo puede romper. `carpetas` y `archivos` son los nombres de lo
/// que tiene en el primer nivel, en minúsculas.
pub fn parece<'a>(
    nombre: &str,
    carpetas: impl Iterator<Item = &'a str>,
    archivos: impl Iterator<Item = &'a str>,
) -> Option<Motivo> {
    Nivel::nuevo(nombre, carpetas, archivos).motivo(true)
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
    nombre: &str,
    carpetas: impl Iterator<Item = &'a str>,
    archivos: impl Iterator<Item = &'a str>,
) -> Option<Motivo> {
    Nivel::nuevo(nombre, carpetas, archivos).motivo(false)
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
    fn nombres_que_windows_entiende_mal() {
        for si in [
            "informe.",
            "foto.jpg ",
            "aux.txt",
            "CON",
            "nul.tar.gz",
            "Com1.jpg",
            "lpt².x",
            "con .a",
        ] {
            assert!(confunde_a_windows(si), "{si}");
        }
        for no in [
            "informe.pdf",
            " a.jpg",
            "auxilio.txt",
            "com10.txt",
            "contrato",
            ".con",
            "com.txt",
        ] {
            assert!(!confunde_a_windows(no), "{no}");
        }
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

    /// El motivo con `cosas` directamente en la carpeta (las que terminan en `/` son carpetas):
    /// como subcarpeta y como carpeta elegida.
    fn nivel(nombre: &str, cosas: &str) -> (Option<Motivo>, Option<Motivo>) {
        let nombres: Vec<String> = cosas.split_whitespace().map(casefold).collect();
        let carpetas = || nombres.iter().filter_map(|n| n.strip_suffix('/'));
        let archivos = || {
            nombres
                .iter()
                .map(String::as_str)
                .filter(|n| !n.ends_with('/'))
        };
        let n = Nivel {
            nombre: casefold(nombre),
            carpetas: carpetas().map(Cow::from).collect(),
            archivos: archivos().map(Cow::from).collect(),
        };
        (n.motivo(false), parece(nombre, carpetas(), archivos()))
    }

    #[test]
    fn proyectos() {
        for cosas in [
            ".git/ informe.pdf foto.jpg a.zip b.docx c.exe",
            ".svn/ a.pdf",
            ".hg/ a.pdf",
            "package.json",
            "package.json package-lock.json src/ public/ README.md logo.png manual.pdf",
            "requirements.txt main.py datos.csv salida.png",
            "go.mod main.go",
            "composer.json index.php vendor/",
            "Makefile main.c util.c util.h",
            ".vscode/ tp1.py notas.txt",
            ".idea/ Main.java",
            "Juego.sln Juego/ packages/",
            "Juego.vcxproj main.cpp recursos.rc",
            "index.html estilo.css foto1.jpg foto2.jpg",
            "index.html css/ img/ contacto.html",
            "Assets/ ProjectSettings/ Packages/",
            "Boda.prproj clip1.mp4 clip2.mp4 música.mp3 título.png",
            "intro.aep logo.ai fondo.jpg",
            "video.kdenlive a.mp4",
            "video.veg a.mp4",
            "tema.als Samples/",
            "tema.flp bombo.wav",
            "tema.rpp voz.wav",
            "charla.aup3",
            "tesis.tex tesis.pdf tesis.bib figura1.png figura2.jpg portada.cls",
            "main.tex refs.bib figura1.pdf figura2.pdf",
            "Mundo.uproject Content/ Config/",
            "App.xcodeproj/ App/",
        ] {
            let p = Some(Motivo::Proyecto);
            assert_eq!(nivel("cosas", cosas), (p, p), "{cosas}");
        }
        // En una subcarpeta alcanza con menos, y si se llama igual que ella, con casi nada.
        for (nombre, cosas) in [
            ("Robot", "Robot.ino circuito.png informe.pdf"),
            ("Corto", "Corto.prproj guion.docx presupuesto.xlsx a.mp4"),
            ("TP 1", "main.c Makefile enunciado.pdf informe.pdf"),
        ] {
            assert_eq!(nivel(nombre, cosas).0, Some(Motivo::Proyecto), "{cosas}");
        }
    }

    #[test]
    fn programas() {
        for cosas in [
            "obs64.exe obs.dll w32-pthreads.dll locale/",
            "bin/ data/ obs-plugins/",
            "Juego.exe Juego.pck",
            "Juego.exe UnityPlayer.dll Juego_Data/ MonoBleedingEdge/",
            "Viejo.exe Viejo_Data/",
            "App.exe resources/ locales/ icudtl.dat ffmpeg.dll chrome_100_percent.pak",
            "Editor.exe Editor.jar jre/",
            "Programa.exe _internal/",
            "unins000.exe unins000.dat Programa.exe manual.pdf",
            "steam_api64.dll datos.bin",
            "server.jar eula.txt server.properties world/",
            "ffmpeg.exe ffplay.exe ffprobe.exe avcodec-60.dll avutil-58.dll",
        ] {
            let p = Some(Motivo::Programa);
            assert_eq!(nivel("cosas", cosas), (p, p), "{cosas}");
        }
        let sub = |cosas| nivel("cosas", cosas).0;
        assert_eq!(sub("autorun.inf setup.exe"), Some(Motivo::Programa));
        assert_eq!(sub("a.dll b.dll leeme.txt"), Some(Motivo::Programa));
        assert_eq!(
            sub("juego.exe motor.dll intro.mp4 tapa.jpg manual.pdf"),
            Some(Motivo::Programa)
        );
    }

    /// Lo que hay en cualquier carpeta, con algo perdido que sería de un programa o de un
    /// proyecto.
    #[test]
    fn una_carpeta_comun_no_es_un_proyecto() {
        const COMUN: &str = "foto.jpg IMG_0001.jpg informe.pdf factura.pdf tarea.docx \
            planilla.xlsx peli.mkv tema.mp3 fotos.zip ChromeSetup.exe Zoom.exe nota.txt Viaje/";
        for perdido in [
            "",
            "package.json",
            "package.json package-lock.json",
            "requirements.txt main.py",
            "Makefile",
            "go.mod",
            "composer.json",
            ".vscode/",
            ".idea/",
            "Robot.ino",
            "Juego.vcxproj",
            "Juego.sln",
            "tesis.tex tesis.pdf",
            "corto.prproj",
            "intro.aep",
            "corto.drp",
            "video.veg",
            "video.kdenlive",
            "tema.als",
            "tema.flp",
            "tema.rpp",
            "Mundo.uproject",
            "index.html estilo.css",
            "msvcp140.dll",
            "d3dx9_43.dll vcruntime140.dll",
            "autorun.inf",
            "data/",
            "bin/ lib/",
            "optifine.jar",
            "a.pak b.pak",
        ] {
            let cosas = format!("{COMUN} {perdido}");
            assert_eq!(nivel("cosas", &cosas), (None, None), "{perdido}");
        }
        // Lo mismo, con pocas cosas.
        for cosas in [
            "package.json foto.jpg informe.pdf setup.exe",
            "corto.prproj foto.jpg informe.pdf setup.exe",
            "Makefile a.docx b.docx",
            "Robot.ino foto.jpg informe.pdf",
            "index.html foto.jpg",
            // Lo que dejan algunos pendrives y las mochilas de mods.
            "autorun.inf a.pdf b.pdf c.docx d.jpg",
            "autorun.inf foto.jpg",
            "a.pak b.pak c.wad leeme.txt",
            "bin/ data/ a.ogg b.ogg",
            // Libros, con un `.tex` que quedó por ahí.
            "a.pdf b.pdf c.pdf d.pdf apunte.tex",
        ] {
            assert_eq!(nivel("cosas", cosas), (None, None), "{cosas}");
        }
        // Muchas fotos no son las figuras de un trabajo ni las de una página.
        let fotos: String = (0..60).map(|i| format!("IMG_{i}.jpg ")).collect();
        for perdido in [
            ".vscode/",
            "package.json license.txt",
            "index.html estilo.css",
            "apunte.tex",
        ] {
            let cosas = format!("{fotos}{perdido}");
            assert_eq!(nivel("cosas", &cosas).1, None, "{perdido}");
        }
    }

    #[test]
    fn juntar_instaladores_no_es_un_programa() {
        for cosas in [
            "setup.exe",
            "setup.exe setup(1).exe Zoom.exe Chrome.exe",
            "Zoom.exe office.msi winrar.exe drivers.zip manual.pdf",
            "a.exe b.exe c.exe d.exe e.exe f.exe g.exe msvcp140.dll",
            "a.exe b.exe c.exe data/ bin/",
            "forge.jar optifine.jar Minecraft.exe",
        ] {
            assert_eq!(nivel("cosas", cosas), (None, None), "{cosas}");
        }
    }

    #[test]
    fn carpetas_que_se_reconocen_por_el_nombre() {
        let v = Vecinos::nuevo(["Nota.html"]);
        let m = |n| motivo_por_nombre(n, &v);
        assert_eq!(m("Zoom.app"), Some(Motivo::Programa));
        assert_eq!(m("Fotos.photoslibrary"), Some(Motivo::Proyecto));
        assert_eq!(m(".vscode"), Some(Motivo::Proyecto));
        assert_eq!(m("VIDEO_TS"), Some(Motivo::DatosDePrograma));
        assert_eq!(m("Nota_archivos"), Some(Motivo::PaginaGuardada));
        assert_eq!(m("Fotos"), None);
        assert_eq!(m(".app"), None);
    }

    #[test]
    fn textos() {
        assert_eq!(Motivo::AccesoDirecto.contar(1), "1 acceso directo");
        assert_eq!(Motivo::AccesoDirecto.contar(1200), "1.200 accesos directos");
        assert!(Motivo::DelSistema.discreto() && !Motivo::AccesoDirecto.discreto());
    }
}
