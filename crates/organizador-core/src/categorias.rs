//! Categorías de archivos y sus extensiones.
//!
//! Las extensiones se escriben en minúsculas y con el punto inicial. La
//! comparación es siempre insensible a mayúsculas. Se soportan extensiones
//! dobles como `.tar.gz`.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::unicode::lower;

/// Nombre de la categoría para lo que no se reconoce.
pub const OTROS: &str = "Otros";

/// Tabla de categorías, en orden de inserción (el orden se usa para mostrar).
pub static CATEGORIAS: &[(&str, &[&str])] = &[
    (
        "Imágenes",
        &[
            ".jpg", ".jpeg", ".jpe", ".jfif", ".png", ".apng", ".gif", ".bmp", ".tif", ".tiff",
            ".webp", ".heic", ".heif", ".avif", ".svg", ".ico", ".icns", ".tga", ".jxl", ".raw",
            ".cr2", ".cr3", ".nef", ".arw", ".dng", ".orf", ".rw2", ".raf",
        ],
    ),
    (
        "Documentos",
        &[
            ".doc",
            ".docx",
            ".docm",
            ".dot",
            ".dotx",
            ".odt",
            ".ott",
            ".rtf",
            ".txt",
            ".md",
            ".markdown",
            ".rst",
            ".tex",
            ".pages",
            ".wps",
            ".wpd",
            ".log",
        ],
    ),
    (
        "Hojas de cálculo",
        &[
            ".xls", ".xlsx", ".xlsm", ".xlsb", ".xlt", ".xltx", ".ods", ".csv", ".tsv", ".numbers",
        ],
    ),
    (
        "Presentaciones",
        &[
            ".ppt", ".pptx", ".pptm", ".pps", ".ppsx", ".pot", ".potx", ".odp", ".key",
        ],
    ),
    ("PDF", &[".pdf"]),
    (
        "Videos",
        &[
            ".mp4", ".mkv", ".avi", ".mov", ".wmv", ".flv", ".webm", ".m4v", ".mpg", ".mpeg",
            ".3gp", ".ogv", ".mts", ".m2ts", ".vob", ".divx",
        ],
    ),
    (
        "Música",
        &[
            ".mp3", ".wav", ".flac", ".aac", ".ogg", ".oga", ".m4a", ".wma", ".opus", ".aiff",
            ".aif", ".mid", ".midi", ".amr", ".ape", ".mka",
        ],
    ),
    (
        "Comprimidos",
        &[
            ".zip",
            ".rar",
            ".7z",
            ".tar",
            ".gz",
            ".bz2",
            ".xz",
            ".zst",
            ".tgz",
            ".tbz2",
            ".txz",
            ".lz",
            ".lzma",
            ".cab",
            ".z",
            ".arj",
            ".tar.gz",
            ".tar.bz2",
            ".tar.xz",
            ".tar.zst",
            ".tar.lz",
            ".tar.lzma",
            ".tar.z",
        ],
    ),
    (
        "Programas e instaladores",
        &[
            ".exe",
            ".msi",
            ".msix",
            ".appx",
            ".dmg",
            ".pkg",
            ".deb",
            ".rpm",
            ".apk",
            ".ipa",
            ".appimage",
            ".iso",
            ".img",
            ".run",
            ".snap",
            ".flatpak",
            ".jar",
        ],
    ),
    (
        "Código",
        &[
            ".py", ".pyw", ".ipynb", ".js", ".mjs", ".cjs", ".jsx", ".ts", ".tsx", ".java", ".c",
            ".h", ".cpp", ".cc", ".cxx", ".hpp", ".cs", ".go", ".rs", ".rb", ".php", ".swift",
            ".kt", ".kts", ".scala", ".sh", ".bash", ".zsh", ".ps1", ".bat", ".cmd", ".sql",
            ".html", ".htm", ".css", ".scss", ".sass", ".less", ".json", ".xml", ".yml", ".yaml",
            ".toml", ".ini", ".cfg", ".conf", ".lua", ".pl", ".r", ".dart", ".vue", ".svelte",
            ".asm", ".gradle",
        ],
    ),
    (
        "Fuentes",
        &[
            ".ttf", ".otf", ".woff", ".woff2", ".eot", ".fon", ".fnt", ".pfb",
        ],
    ),
    (
        "Libros electrónicos",
        &[
            ".epub", ".mobi", ".azw", ".azw3", ".fb2", ".djvu", ".cbz", ".cbr", ".lit",
        ],
    ),
    (
        "Diseño",
        &[
            ".psd",
            ".psb",
            ".ai",
            ".eps",
            ".indd",
            ".idml",
            ".xd",
            ".fig",
            ".sketch",
            ".afdesign",
            ".afphoto",
            ".cdr",
            ".xcf",
            ".kra",
            ".blend",
            ".fbx",
            ".obj",
            ".stl",
            ".3ds",
            ".dwg",
            ".dxf",
            ".skp",
        ],
    ),
    (OTROS, &[]),
];

struct Indices {
    /// extensión -> categoría
    por_extension: HashMap<&'static str, &'static str>,
    /// Extensiones dobles, de la más larga a la más corta (estable).
    compuestas: Vec<&'static str>,
}

fn indices() -> &'static Indices {
    static INDICES: OnceLock<Indices> = OnceLock::new();
    INDICES.get_or_init(|| {
        let mut por_extension = HashMap::new();
        for (cat, exts) in CATEGORIAS {
            for ext in *exts {
                // La tabla se valida en las pruebas (sin duplicados).
                por_extension.entry(*ext).or_insert(*cat);
            }
        }
        let mut compuestas: Vec<&'static str> = CATEGORIAS
            .iter()
            .flat_map(|(_, exts)| exts.iter().copied())
            .filter(|e| e.matches('.').count() > 1)
            .collect();
        // Orden estable por longitud descendente, igual que `sorted(..., reverse=True)`
        // de Python (que conserva el orden original entre iguales).
        compuestas.sort_by_key(|e| std::cmp::Reverse(e.len()));
        Indices {
            por_extension,
            compuestas,
        }
    })
}

/// Separa `nombre` en (base, extensión) respetando extensiones dobles.
///
/// `"a.tar.gz"` -> `("a", ".tar.gz")`; `"foto.JPG"` -> `("foto", ".JPG")`.
/// La extensión conserva sus mayúsculas originales. Las longitudes cuentan
/// caracteres (puntos de código), igual que en Python.
pub fn separar_extension(nombre: &str) -> (&str, &str) {
    let bajo = lower(nombre);
    let n_chars = nombre.chars().count();
    for ext in &indices().compuestas {
        // Las extensiones de la tabla son ASCII: len() == nº de caracteres.
        if bajo.ends_with(ext) && n_chars > ext.len() {
            let corte = nombre
                .char_indices()
                .nth(n_chars - ext.len())
                .map_or(nombre.len(), |(i, _)| i);
            return (&nombre[..corte], &nombre[corte..]);
        }
    }
    splitext(nombre)
}

/// Equivalente a `os.path.splitext` de Python para un nombre de archivo.
fn splitext(p: &str) -> (&str, &str) {
    let es_sep = |c: char| c == '/' || (cfg!(windows) && c == '\\');
    let sep_index = p.rfind(es_sep).map_or(-1, |i| i as isize);
    if let Some(dot) = p.rfind('.') {
        if dot as isize > sep_index {
            let inicio = (sep_index + 1) as usize;
            // Los puntos iniciales no cuentan como separador de extensión.
            if p[inicio..dot].bytes().any(|b| b != b'.') {
                return (&p[..dot], &p[dot..]);
            }
        }
    }
    (p, "")
}

/// Devuelve la categoría de un archivo según su nombre (`Otros` si no se conoce).
pub fn categoria_de(nombre: &str) -> &'static str {
    let (_, ext) = separar_extension(nombre);
    indices()
        .por_extension
        .get(lower(ext).as_str())
        .copied()
        .unwrap_or(OTROS)
}

/// Lista de los nombres de todas las categorías, en orden de inserción.
pub fn nombres_de_categorias() -> Vec<&'static str> {
    CATEGORIAS.iter().map(|(c, _)| *c).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn categorias_requeridas() {
        let esperadas: HashSet<&str> = [
            "Imágenes",
            "Documentos",
            "Hojas de cálculo",
            "Presentaciones",
            "PDF",
            "Videos",
            "Música",
            "Comprimidos",
            "Programas e instaladores",
            "Código",
            "Fuentes",
            "Libros electrónicos",
            "Diseño",
            "Otros",
        ]
        .into_iter()
        .collect();
        let reales: HashSet<&str> = nombres_de_categorias().into_iter().collect();
        assert_eq!(reales, esperadas);
        assert_eq!(nombres_de_categorias().len(), 14);
        assert_eq!(nombres_de_categorias()[0], "Imágenes");
        assert_eq!(nombres_de_categorias()[13], "Otros");
    }

    #[test]
    fn categoria_de_casos() {
        let casos = [
            ("foto.jpg", "Imágenes"),
            ("FOTO.JPG", "Imágenes"),
            ("a.PnG", "Imágenes"),
            ("informe.docx", "Documentos"),
            ("notas.txt", "Documentos"),
            ("datos.xlsx", "Hojas de cálculo"),
            ("datos.csv", "Hojas de cálculo"),
            ("charla.pptx", "Presentaciones"),
            ("libro.pdf", "PDF"),
            ("LIBRO.PDF", "PDF"),
            ("peli.mkv", "Videos"),
            ("tema.mp3", "Música"),
            ("a.zip", "Comprimidos"),
            ("setup.exe", "Programas e instaladores"),
            ("script.py", "Código"),
            ("letra.ttf", "Fuentes"),
            ("novela.epub", "Libros electrónicos"),
            ("logo.psd", "Diseño"),
            ("raro.xyz", "Otros"),
            ("sinextension", "Otros"),
            (".bashrc", "Otros"),
            ("termina.", "Otros"),
        ];
        for (nombre, esperada) in casos {
            assert_eq!(categoria_de(nombre), esperada, "{nombre}");
        }
    }

    #[test]
    fn extensiones_dobles() {
        for nombre in [
            "backup.tar.gz",
            "BACKUP.TAR.GZ",
            "x.tar.bz2",
            "x.tar.xz",
            "v1.2.3.tar.zst",
        ] {
            assert_eq!(categoria_de(nombre), "Comprimidos", "{nombre}");
        }
    }

    #[test]
    fn separar_extension_casos() {
        assert_eq!(separar_extension("a.tar.gz"), ("a", ".tar.gz"));
        assert_eq!(separar_extension("Foto.JPG"), ("Foto", ".JPG"));
        assert_eq!(separar_extension("README"), ("README", ""));
        assert_eq!(separar_extension("v1.2.zip"), ("v1.2", ".zip"));
        // Como os.path.splitext
        assert_eq!(separar_extension(".bashrc"), (".bashrc", ""));
        assert_eq!(separar_extension("termina."), ("termina", "."));
        assert_eq!(separar_extension("a.b.c"), ("a.b", ".c"));
        assert_eq!(separar_extension("..x"), ("..x", ""));
        // ".tar.gz" sin base no es compuesta: queda ".gz"
        assert_eq!(separar_extension(".tar.gz"), (".tar", ".gz"));
    }

    #[test]
    fn separar_extension_cuenta_puntos_de_codigo() {
        // Con caracteres no ASCII antes de la extensión doble.
        assert_eq!(
            separar_extension("ñandú 😀.TAR.GZ"),
            ("ñandú 😀", ".TAR.GZ")
        );
        // 'İ' en minúscula ocupa dos puntos de código; el corte usa el nombre original.
        assert_eq!(separar_extension("İ.tar.gz"), ("İ", ".tar.gz"));
    }

    #[test]
    fn sin_extensiones_duplicadas() {
        let todas: Vec<&str> = CATEGORIAS
            .iter()
            .flat_map(|(_, e)| e.iter().copied())
            .collect();
        let unicas: HashSet<&str> = todas.iter().copied().collect();
        assert_eq!(todas.len(), unicas.len());
        assert!(todas
            .iter()
            .all(|e| *e == lower(e) && e.starts_with('.') && e.is_ascii()));
    }

    #[test]
    fn compuestas_de_mas_larga_a_mas_corta() {
        let c = &indices().compuestas;
        assert_eq!(c[0], ".tar.lzma");
        assert!(c.windows(2).all(|w| w[0].len() >= w[1].len()));
        assert_eq!(c.len(), 7);
    }
}
