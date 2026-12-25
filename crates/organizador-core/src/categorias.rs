//! Categorías de archivos y sus extensiones.
//!
//! Las extensiones se escriben en minúsculas y con el punto inicial. La
//! comparación es siempre insensible a mayúsculas. Se soportan extensiones
//! dobles como `.tar.gz`.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::unicode::{casefold, lower};

/// Nombre de la categoría para lo que no se reconoce.
pub const OTROS: &str = "Otros";
/// Carpeta donde se apartan las copias repetidas. No es una categoría.
pub const COPIAS: &str = "Copias para revisar";
/// Carpeta donde se juntan, enteras, las carpetas sueltas. No es una categoría.
pub const CARPETAS: &str = "Carpetas";
/// Carpeta para lo que no se sabe de cuándo es, al ordenar por fecha. No es una categoría.
pub const SIN_FECHA: &str = "Sin fecha";

/// Una carpeta de destino y lo que va en ella.
#[derive(Debug, PartialEq, Eq)]
pub struct Categoria {
    /// Nombre de la carpeta.
    pub nombre: &'static str,
    /// Nombre de la carpeta cuando la persona prefiere pocas.
    pub simple: &'static str,
    /// Extensiones, con punto y en minúsculas.
    pub extensiones: &'static [&'static str],
}

/// Tabla de categorías. El orden se usa para mostrarlas.
#[rustfmt::skip]
pub static CATEGORIAS: &[Categoria] = &[
    Categoria {
        nombre: "Imágenes",
        simple: "Imágenes",
        extensiones: &[".jpg", ".jpeg", ".jpe", ".jfif", ".jif", ".png", ".apng", ".gif", ".bmp", ".dib", ".tif", ".tiff", ".webp", ".heic", ".heif", ".hif", ".avif", ".svg", ".svgz", ".ico", ".cur", ".icns", ".tga", ".jxl", ".jp2", ".j2k", ".jpf", ".jpx", ".jxr", ".wdp", ".hdr", ".exr", ".qoi", ".pcx", ".ppm", ".pgm", ".pbm", ".wmf", ".emf", ".raw", ".cr2", ".cr3", ".crw", ".nef", ".nrw", ".arw", ".srf", ".sr2", ".dng", ".orf", ".rw2", ".raf", ".pef", ".srw", ".x3f", ".3fr", ".erf", ".kdc", ".mrw", ".rwl", ".iiq", ".mpo", ".pnm", ".insp", ".gpr", ".aae", ".thm", ".dcm"],
    },
    Categoria {
        nombre: "Documentos",
        simple: "Documentos",
        extensiones: &[".doc", ".docx", ".docm", ".dot", ".dotx", ".dotm", ".odt", ".ott", ".fodt", ".rtf", ".txt", ".md", ".markdown", ".rst", ".tex", ".pages", ".wps", ".wpd", ".wri", ".log", ".xps", ".oxps", ".one", ".onepkg", ".onetoc2", ".pub", ".vsd", ".vsdx", ".vsdm", ".vst", ".vstx", ".mpp", ".odg", ".otg", ".odf", ".sxw", ".hwp", ".hwpx", ".abw", ".ps", ".gdoc", ".gdraw", ".gform", ".mht", ".mhtml", ".webarchive", ".maff", ".nfo", ".xmind", ".mmap", ".enex", ".pkpass", ".html", ".htm", ".xhtml", ".xml", ".wbk", ".asd", ".bib", ".ris", ".enw", ".nbib", ".drawio", ".ggb", ".pkt", ".pka", ".apkg", ".sdoc", ".sdocx", ".goodnotes"],
    },
    Categoria {
        nombre: "Hojas de cálculo",
        simple: "Documentos",
        extensiones: &[".xls", ".xlsx", ".xlsm", ".xlsb", ".xlt", ".xltx", ".xltm", ".xlam", ".ods", ".ots", ".fods", ".csv", ".tsv", ".numbers", ".sxc", ".gsheet", ".et", ".xla", ".xlk"],
    },
    Categoria {
        nombre: "Presentaciones",
        simple: "Documentos",
        extensiones: &[".ppt", ".pptx", ".pptm", ".pps", ".ppsx", ".ppsm", ".pot", ".potx", ".potm", ".odp", ".otp", ".fodp", ".key", ".sxi", ".gslides", ".ppam", ".dps", ".notebook", ".flipchart"],
    },
    Categoria {
        nombre: "PDF",
        simple: "Documentos",
        extensiones: &[".pdf"],
    },
    Categoria {
        nombre: "Videos",
        simple: "Videos",
        extensiones: &[".mp4", ".mkv", ".avi", ".mov", ".wmv", ".flv", ".f4v", ".webm", ".m4v", ".mpg", ".mpeg", ".mpe", ".m1v", ".m2v", ".3gp", ".3g2", ".ogv", ".ogm", ".mts", ".m2ts", ".m2t", ".vob", ".divx", ".xvid", ".asf", ".rm", ".rmvb", ".mxf", ".qt", ".dv", ".amv", ".dav", ".h264", ".h265", ".hevc", ".y4m", ".wtv", ".trp", ".insv", ".lrv", ".srt", ".ass", ".ssa", ".sub", ".idx", ".vtt", ".sbv", ".sup", ".ttml", ".dfxp", ".smi", ".ts", ".3gpp", ".m2p", ".tod", ".ifo", ".bup", ".dvr-ms", ".lrf", ".swf"],
    },
    Categoria {
        nombre: "Música",
        simple: "Música",
        extensiones: &[".mp3", ".wav", ".flac", ".aac", ".ogg", ".oga", ".m4a", ".m4b", ".m4p", ".m4r", ".wma", ".opus", ".aiff", ".aif", ".aifc", ".mid", ".midi", ".amr", ".ape", ".mka", ".alac", ".wv", ".tta", ".tak", ".dsf", ".ac3", ".eac3", ".dts", ".mp2", ".mpc", ".spx", ".caf", ".voc", ".aax", ".kar", ".sf2", ".sf3", ".m3u", ".m3u8", ".pls", ".wpl", ".xspf", ".lrc", ".3ga", ".awb", ".ra", ".ram", ".cdg", ".kfn", ".gp", ".gp3", ".gp4", ".gp5", ".gp7", ".gtp", ".ptb", ".mscz", ".mscx", ".musicxml", ".mxl", ".sib", ".musx"],
    },
    Categoria {
        nombre: "Comprimidos",
        simple: "Comprimidos",
        extensiones: &[".zip", ".zipx", ".rar", ".7z", ".tar", ".gz", ".bz2", ".xz", ".zst", ".br", ".lz4", ".tgz", ".tbz", ".tbz2", ".txz", ".tzst", ".lz", ".lzma", ".cab", ".z", ".arj", ".lzh", ".lha", ".ace", ".alz", ".egg", ".sit", ".sitx", ".uue", ".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst", ".tar.lz", ".tar.lzma", ".tar.z", ".rev"],
    },
    Categoria {
        nombre: "Programas e instaladores",
        simple: "Programas",
        extensiones: &[".exe", ".msi", ".msix", ".msixbundle", ".appx", ".appxbundle", ".appinstaller", ".msu", ".msp", ".dmg", ".pkg", ".deb", ".rpm", ".apk", ".apkm", ".apks", ".xapk", ".aab", ".ipa", ".appimage", ".iso", ".img", ".nrg", ".mds", ".ccd", ".cue", ".toast", ".wim", ".esd", ".vhd", ".vhdx", ".vmdk", ".vdi", ".qcow2", ".ova", ".ovf", ".vbox", ".vmx", ".run", ".snap", ".flatpak", ".flatpakref", ".jar", ".jnlp", ".crx", ".xpi", ".vsix", ".scr", ".obb", ".ipsw", ".air", ".vbox-extpack", ".themepack", ".deskthemepack"],
    },
    Categoria {
        nombre: "Código",
        simple: "Otros",
        extensiones: &[".py", ".pyw", ".ipynb", ".js", ".mjs", ".cjs", ".jsx", ".tsx", ".cts", ".java", ".class", ".c", ".h", ".cpp", ".cc", ".cxx", ".hpp", ".cs", ".csproj", ".sln", ".vb", ".vbs", ".fs", ".go", ".rs", ".rb", ".php", ".asp", ".aspx", ".jsp", ".swift", ".m", ".mm", ".kt", ".kts", ".scala", ".sh", ".bash", ".zsh", ".fish", ".ps1", ".psm1", ".bat", ".cmd", ".reg", ".sql", ".css", ".scss", ".sass", ".less", ".json", ".jsonc", ".json5", ".jsonl", ".ndjson", ".xsd", ".xsl", ".xslt", ".yml", ".yaml", ".toml", ".ini", ".inf", ".cfg", ".conf", ".env", ".properties", ".lua", ".pl", ".pm", ".r", ".rmd", ".dart", ".vue", ".svelte", ".asm", ".gradle", ".ahk", ".au3", ".diff", ".patch", ".proto", ".graphql", ".wasm", ".ino", ".pde", ".psc", ".sb2", ".sb3", ".aia", ".pas", ".bas", ".cls", ".cbp", ".dev", ".vcxproj", ".vbproj", ".config", ".jl", ".f90", ".hs", ".slx", ".mlx", ".vhdl"],
    },
    Categoria {
        nombre: "Fuentes",
        simple: "Otros",
        extensiones: &[".ttf", ".ttc", ".otf", ".otc", ".woff", ".woff2", ".eot", ".fon", ".fnt", ".pfb", ".pfm", ".afm", ".dfont"],
    },
    Categoria {
        nombre: "Libros electrónicos",
        simple: "Documentos",
        extensiones: &[".epub", ".mobi", ".prc", ".azw", ".azw3", ".azw4", ".kfx", ".fb2", ".djvu", ".djv", ".cbz", ".cbr", ".cb7", ".cbt", ".lit", ".acsm", ".ibooks", ".chm", ".jwpub"],
    },
    Categoria {
        nombre: "Diseño",
        simple: "Imágenes",
        extensiones: &[".psd", ".psb", ".pdd", ".ai", ".ait", ".eps", ".indd", ".indt", ".indb", ".idml", ".xd", ".fig", ".sketch", ".afdesign", ".afphoto", ".afpub", ".cdr", ".cdt", ".cmx", ".xcf", ".kra", ".clip", ".sai", ".sai2", ".procreate", ".psp", ".pspimage", ".pdn", ".ora", ".abr", ".atn", ".aco", ".ase", ".asl", ".gpl", ".pat", ".cube", ".3dl", ".lrtemplate", ".blend", ".fbx", ".obj", ".mtl", ".stl", ".3mf", ".amf", ".ply", ".glb", ".gltf", ".usdz", ".usd", ".usda", ".usdc", ".dae", ".max", ".c4d", ".ztl", ".zpr", ".lwo", ".gcode", ".bgcode", ".ctb", ".chitubox", ".lys", ".dwg", ".dxf", ".dwt", ".dwf", ".dgn", ".rvt", ".rfa", ".ifc", ".skp", ".skb", ".step", ".stp", ".iges", ".igs", ".sldprt", ".sldasm", ".slddrw", ".ipt", ".iam", ".idw", ".f3d", ".f3z", ".fcstd", ".scad", ".3dm", ".catpart", ".catproduct", ".plt", ".studio3", ".fla", ".dwfx", ".pdsprj", ".fzz", ".kicad_pcb", ".kicad_sch", ".lbrn", ".lbrn2"],
    },
    Categoria {
        nombre: "Proyectos de edición",
        simple: "Documentos",
        extensiones: &[".prproj", ".prtl", ".aep", ".aepx", ".aet", ".mogrt", ".veg", ".vep", ".sesx", ".drp", ".dra", ".fcpxml", ".camproj", ".tscproj", ".wfp", ".mlt", ".kdenlive", ".osp", ".mswmm", ".wlmp", ".als", ".alp", ".adg", ".flp", ".fst", ".cpr", ".npr", ".ptx", ".ptf", ".band", ".rpp", ".rpp-bak", ".aup", ".aup3", ".rns", ".cwp", ".lrcat", ".lrdata", ".cocatalog", ".edl"],
    },
    Categoria {
        nombre: "Correo y contactos",
        simple: "Documentos",
        extensiones: &[".eml", ".emlx", ".msg", ".oft", ".mbox", ".pst", ".ost", ".olm", ".ics", ".ical", ".ifb", ".vcs", ".vcf", ".vcard", ".contact"],
    },
    Categoria {
        nombre: "Datos y copias de seguridad",
        simple: "Otros",
        extensiones: &[".db", ".db3", ".sqlite", ".sqlite3", ".s3db", ".accdb", ".accde", ".accdt", ".mdb", ".mde", ".dbf", ".odb", ".ldf", ".bak", ".bkf", ".bkp", ".old", ".gho", ".tib", ".tibx", ".mrimg", ".adi", ".pbd", ".crypt12", ".crypt14", ".crypt15", ".dump", ".rdata", ".rds", ".sav", ".sps", ".spv", ".dta", ".parquet", ".feather", ".hdf5", ".arff", ".gpx", ".kml", ".kmz", ".tcx", ".fit", ".geojson", ".osm", ".pbf", ".shp", ".shx", ".prj", ".qgz", ".qgs", ".mbtiles", ".gpkg", ".ofx", ".qfx", ".qif", ".gnucash", ".pbix", ".pbit", ".twb", ".twbx", ".fdb", ".fbk", ".mwb", ".crypt", ".crypt7", ".crypt8", ".crypt9", ".crypt10", ".jwlibrary"],
    },
    Categoria {
        nombre: "Certificados y claves",
        simple: "Documentos",
        extensiones: &[".p12", ".pfx", ".cer", ".crt", ".der", ".pem", ".csr", ".crl", ".p7b", ".p7c", ".p7m", ".asc", ".sig", ".gpg", ".pgp", ".kdbx", ".kdb", ".ppk", ".jks", ".keystore", ".ovpn", ".rdp", ".p7s", ".req", ".sdg", ".ren"],
    },
    Categoria {
        nombre: "Juegos",
        simple: "Programas",
        extensiones: &[".mcpack", ".mcworld", ".mcaddon", ".mctemplate", ".mcstructure", ".mcmeta", ".mrpack", ".litematic", ".schematic", ".schem", ".rbxl", ".rbxlx", ".rbxm", ".rbxmx", ".pak", ".vpk", ".bsp", ".wad", ".pk3", ".pk4", ".esp", ".esm", ".bsa", ".ba2", ".sims3pack", ".package", ".ts4script", ".nes", ".sfc", ".smc", ".gb", ".gbc", ".gba", ".nds", ".cia", ".n64", ".z64", ".v64", ".nsp", ".xci", ".nsz", ".wbfs", ".rvz", ".gcm", ".gcz", ".cso", ".chd", ".pbp", ".osz", ".osk", ".osr", ".osu", ".unitypackage", ".uasset", ".ggpk", ".srm", ".sfs", ".esl", ".3ds", ".dff", ".txd", ".w3x", ".ips", ".ups", ".bps"],
    },
    Categoria {
        nombre: "Enlaces y torrents",
        simple: "Otros",
        extensiones: &[".torrent", ".magnet", ".metalink", ".meta4", ".nzb", ".lnk", ".url", ".website", ".webloc", ".desktop", ".appref-ms"],
    },
    Categoria {
        nombre: OTROS,
        simple: OTROS,
        extensiones: &[],
    },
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
        let todas = || {
            CATEGORIAS
                .iter()
                .flat_map(|c| c.extensiones.iter().map(move |e| (*e, c.nombre)))
        };
        let mut compuestas: Vec<&'static str> = todas()
            .map(|(e, _)| e)
            .filter(|e| e.matches('.').count() > 1)
            .collect();
        compuestas.sort_by_key(|e| std::cmp::Reverse(e.len()));
        Indices {
            por_extension: todas().collect(),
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
    let simple = splitext(nombre);
    if !simple.0.contains('.') {
        return simple; // sin otro punto antes no puede ser doble
    }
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
    simple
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

/// Categoría de una extensión ya en minúsculas.
fn de_extension(ext: &str) -> Option<&'static str> {
    indices().por_extension.get(ext).copied()
}

/// Devuelve la categoría de un archivo según su nombre (`Otros` si no se conoce).
///
/// Entiende las partes de un archivo dividido (`peli.r00`, `copia.7z.001`) y los nombres
/// que deforman algunas descargas (`foto.jpg(1)`, `libro.pdf.1`).
pub fn categoria_de(nombre: &str) -> &'static str {
    let (base, ext) = separar_extension(nombre);
    let ext = lower(ext);
    if let Some(c) = de_extension(&ext) {
        return c;
    }
    if es_volumen(&ext) {
        return "Comprimidos";
    }
    // `.1`, `.001`: es de la extensión anterior.
    if ext.len() > 1 && ext[1..].bytes().all(|b| b.is_ascii_digit()) {
        return de_extension(&lower(separar_extension(base).1)).unwrap_or(OTROS);
    }
    let limpio = sin_agregados(nombre);
    if limpio.len() < nombre.len() {
        return de_extension(&lower(separar_extension(limpio).1)).unwrap_or(OTROS);
    }
    OTROS
}

/// `.r00`, `.z01`, `.s15`: partes de un `.rar` o un `.zip` dividido. Más allá de la `u` haría
/// falta que fueran más de 400, y `Contrato.v02` es otra cosa.
fn es_volumen(ext: &str) -> bool {
    let b = ext.as_bytes();
    b.len() == 4
        && matches!(b[1], b'r'..=b'u' | b'z')
        && b[2].is_ascii_digit()
        && b[3].is_ascii_digit()
}

/// Quita lo que algunas descargas agregan después de la extensión: ` (1)`, `_`, espacios.
fn sin_agregados(nombre: &str) -> &str {
    let n = nombre.trim_end_matches([' ', '_', '~']);
    match n.strip_suffix(')').and_then(|x| x.rsplit_once('(')) {
        Some((antes, num)) if !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()) => {
            antes.trim_end()
        }
        _ => n,
    }
}

/// Lista de los nombres de todas las categorías, en orden.
pub fn nombres_de_categorias() -> Vec<&'static str> {
    CATEGORIAS.iter().map(|c| c.nombre).collect()
}

/// Nombres de las carpetas cuando la persona prefiere pocas, en orden y sin repetir.
pub fn nombres_simples() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for c in CATEGORIAS {
        if !v.contains(&c.simple) {
            v.push(c.simple);
        }
    }
    v
}

/// Carpeta «simple» de una categoría.
pub fn simple(nombre: &str) -> &'static str {
    por_nombre(nombre).map_or(OTROS, |c| c.simple)
}

/// Las categorías cuyos archivos ya están en su lugar en una carpeta que se llama así, y con
/// qué nombre se la reconoció. En `Imágenes` están las imágenes. Con menos carpetas, los PDF van
/// a `Documentos`: ahí ya están, pero también en una que se llame `PDF`.
pub fn que_van_en(
    se_llama: impl Fn(&str) -> bool,
    simples: bool,
) -> HashMap<&'static str, &'static str> {
    let de = |c: &'static Categoria| {
        // «Programas» es el nombre corto de «Programas e instaladores» y de nadie más.
        let corto = || {
            let primera = CATEGORIAS.iter().find(|x| x.simple == c.simple);
            simples || (primera == Some(c) && por_nombre(c.simple).is_none())
        };
        if se_llama(c.nombre) {
            Some((c.nombre, c.nombre))
        } else if se_llama(c.simple) && corto() {
            Some((c.nombre, c.simple))
        } else {
            None
        }
    };
    CATEGORIAS.iter().filter_map(de).collect()
}

/// Busca una categoría por el nombre de su carpeta, sin distinguir mayúsculas.
pub fn por_nombre(nombre: &str) -> Option<&'static Categoria> {
    CATEGORIAS.iter().find(|c| c.nombre == nombre).or_else(|| {
        let n = casefold(nombre);
        CATEGORIAS.iter().find(|c| casefold(c.nombre) == n)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn categorias_requeridas() {
        // Las de la 1.0 siguen estando con el mismo nombre: quien ya ordenó con ella no
        // termina con dos carpetas para lo mismo.
        let nombres = nombres_de_categorias();
        for v1 in [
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
        ] {
            assert!(nombres.contains(&v1), "{v1}");
        }
        assert_eq!(nombres.len(), 20);
        assert_eq!(nombres[0], "Imágenes");
        assert_eq!(nombres[19], OTROS);
        assert_eq!(nombres.iter().collect::<HashSet<_>>().len(), 20);
        assert_eq!(
            nombres_simples(),
            [
                "Imágenes",
                "Documentos",
                "Videos",
                "Música",
                "Comprimidos",
                "Programas",
                "Otros"
            ]
        );
        assert_eq!(simple("Juegos"), "Programas");
        assert_eq!(por_nombre("música").map(|c| c.nombre), Some("Música"));
        assert!(por_nombre("Facturas").is_none());
    }

    #[test]
    fn lo_que_ya_esta_en_su_carpeta() {
        let en = |carpeta: &str, simples| {
            let mut v: Vec<_> = que_van_en(|n| n == carpeta, simples).into_iter().collect();
            v.sort();
            v
        };
        for simples in [false, true] {
            assert_eq!(en("PDF", simples), [("PDF", "PDF")]);
            assert_eq!(en("Videos", simples), [("Videos", "Videos")]);
            assert!(en("Descargas", simples).is_empty() && en("", simples).is_empty());
        }
        // Un PDF tiene su carpeta adentro de Documentos, salvo que se prefieran pocas.
        assert_eq!(en("Documentos", false), [("Documentos", "Documentos")]);
        assert_eq!(en("Documentos", true).len(), 8);
        assert!(en("Documentos", true).contains(&("PDF", "Documentos")));
        assert_eq!(
            en("Programas", false),
            [("Programas e instaladores", "Programas")]
        );
        assert_eq!(en("Programas", true).len(), 2);
        assert_eq!(en("Otros", false), [(OTROS, OTROS)]);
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
            // Lo que dejan algunas descargas.
            ("foto.jpg(1)", "Imágenes"),
            ("foto.jpg (2)", "Imágenes"),
            ("foto.jpg ", "Imágenes"),
            ("libro.pdf.1", "PDF"),
            ("a.pdf_", "PDF"),
            ("informe (final)", "Otros"),
            // Partes de un archivo dividido.
            ("peli.r00", "Comprimidos"),
            ("peli.z01", "Comprimidos"),
            ("copia.7z.001", "Comprimidos"),
            ("raro.001", "Otros"),
            ("peli.s15", "Comprimidos"),
            // Versiones, no partes.
            ("Contrato.v01", "Otros"),
            ("Tesis.x64", "Otros"),
            // Nuevas en la 2.0.
            ("factura.xml", "Documentos"),
            ("pagina.html", "Documentos"),
            ("cumple.ics", "Correo y contactos"),
            ("peli.srt", "Videos"),
            ("tema.flp", "Proyectos de edición"),
            ("mundo.mcworld", "Juegos"),
            ("serie.torrent", "Enlaces y torrents"),
            ("firma.p12", "Certificados y claves"),
            ("base.sqlite", "Datos y copias de seguridad"),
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
            .flat_map(|c| c.extensiones.iter().copied())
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
