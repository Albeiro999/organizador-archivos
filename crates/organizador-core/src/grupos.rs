//! Archivos que dejan de servir si se separan: una película y sus subtítulos, las
//! partes de un `.rar`, un `.cue` y su `.bin`.
//!
//! Llamarse igual no alcanza: `informe.pdf` e `informe.docx` son dos archivos distintos.
//! Hace falta, además, que esa combinación de extensiones sea de las que van juntas.

use std::collections::HashMap;

use crate::categorias::separar_extension;
use crate::unicode::casefold;

/// Un archivo de un grupo. `base` y `resto` juntos forman su nombre: si hay que agregar
/// ` (1)`, se agrega entre los dos, igual para todo el grupo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Miembro {
    /// Posición en la lista que se pasó a [`agrupar`].
    pub indice: usize,
    /// Comienzo del nombre, común al grupo.
    pub base: String,
    /// Lo que sigue (`.mkv`, `.es.srt`, `.part1.rar`).
    pub resto: String,
}

/// Archivos que viajan juntos. El primero manda: los demás van a su misma carpeta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grupo {
    /// Al menos uno; el primero es el principal.
    pub miembros: Vec<Miembro>,
    /// Se nombran entre ellos por dentro (un `.cue` dice cómo se llama su `.bin`), así que
    /// no se les puede cambiar el nombre.
    pub rigido: bool,
}

impl Grupo {
    /// Un archivo que no acompaña a nadie.
    pub fn suelto(miembro: Miembro) -> Self {
        Grupo {
            miembros: vec![miembro],
            rigido: false,
        }
    }
}

/// Reparte los archivos de **una misma carpeta** en grupos, en el orden en que aparece el
/// primero de cada uno. Los que no acompañan a nadie quedan en un grupo propio.
pub fn agrupar(nombres: &[&str]) -> Vec<Grupo> {
    let archivos: Vec<Archivo> = nombres.iter().map(|n| Archivo::nuevo(n)).collect();
    let indice = Indice::nuevo(&archivos);
    let mut enlaces = Enlaces::nuevo(archivos.len());
    con_el_mismo_nombre(&indice, &mut enlaces);
    con_algo_agregado(&indice, &mut enlaces);
    en_partes(&archivos, &mut enlaces);
    de_un_instalador(&archivos, &mut enlaces);
    de_una_camara_360(&archivos, &mut enlaces);
    con_el_nombre_completo(&archivos, &mut enlaces);
    enlaces.grupos(&archivos)
}

/// Qué papel puede tener un archivo en un grupo, según su extensión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Clase {
    // Películas y videos.
    Mkv,
    Mp4,
    Mov,
    Video,
    Subtitulo,
    Sub,
    Idx,
    Nfo,
    // Fotos.
    Cruda,
    Heic,
    Jpg,
    Imagen,
    Ajustes,
    Aae,
    Miniatura,
    // Cámaras de acción y 360.
    Liviano,
    Insv,
    // Música y copias de discos.
    Audio,
    Letra,
    Cue,
    Log,
    Ccd,
    Mds,
    Bin,
    Img,
    Iso,
    Mdf,
    Ldf,
    // Comprimidos en partes.
    Rar,
    Rev,
    Zip,
    ParteRar,
    ParteZip,
    Numero,
    // Programas y juegos.
    Exe,
    Msi,
    Cab,
    DelExe,
    Rom,
    Partida,
    // Mapas, bases de datos y modelos en 3D.
    Shp,
    DelShp,
    Dbf,
    DelDbf,
    Diario,
    Obj,
    Mtl,
    Gltf,
    // De cualquiera.
    Pdf,
    Xml,
    Json,
    Firma,
    /// No va con nadie por su nombre.
    Ninguna,
}
use Clase::*;

const VIDEOS: &[Clase] = &[Mkv, Mp4, Video, Mov];

impl Clase {
    /// `ext` va sin punto y en minúsculas.
    fn de(ext: &str) -> Clase {
        match ext {
            "mkv" => Mkv,
            "mp4" | "m4v" => Mp4,
            "mov" => Mov,
            "avi" | "wmv" | "mpg" | "mpeg" | "divx" | "webm" | "flv" | "f4v" | "ts" | "mts"
            | "m2ts" | "vob" | "ogv" | "ogm" | "rmvb" | "3gp" | "asf" => Video,
            "srt" | "ass" | "ssa" | "vtt" | "smi" | "sup" | "sbv" | "ttml" | "dfxp" => Subtitulo,
            "sub" => Sub,
            "idx" => Idx,
            "nfo" => Nfo,
            "cr2" | "cr3" | "crw" | "nef" | "nrw" | "arw" | "sr2" | "srf" | "dng" | "orf"
            | "rw2" | "raf" | "pef" | "srw" | "x3f" | "3fr" | "erf" | "kdc" | "mrw" | "rwl"
            | "iiq" | "gpr" => Cruda,
            "heic" | "heif" | "hif" => Heic,
            "jpg" | "jpeg" => Jpg,
            "png" | "webp" | "tif" | "tiff" => Imagen,
            "xmp" | "pp3" | "dop" => Ajustes,
            "aae" => Aae,
            "thm" => Miniatura,
            "lrv" | "lrf" => Liviano,
            "insv" => Insv,
            "flac" | "ape" | "wav" | "wv" | "mp3" | "m4a" | "tak" | "tta" | "aiff" | "ogg"
            | "opus" | "aac" | "wma" => Audio,
            "lrc" | "cdg" => Letra,
            "cue" => Cue,
            "log" => Log,
            "ccd" => Ccd,
            "mds" => Mds,
            "bin" => Bin,
            "img" => Img,
            "iso" => Iso,
            "mdf" => Mdf,
            "ldf" => Ldf,
            "rar" => Rar,
            "rev" => Rev,
            "zip" => Zip,
            "exe" => Exe,
            "msi" => Msi,
            "cab" | "hdr" => Cab,
            // Lo que un programa portátil busca al lado, y las piezas de un `setup.exe` viejo.
            "ini" | "cfg" | "dat" | "config" | "manifest" | "chm" | "hlp" | "inx" | "ins"
            | "isn" | "iss" | "boot" | "skin" | "lid" | "pck" => DelExe,
            "nes" | "sfc" | "smc" | "gb" | "gbc" | "gba" | "nds" | "3ds" | "n64" | "z64"
            | "v64" => Rom,
            "sav" | "srm" | "dsv" => Partida,
            "shp" => Shp,
            "shx" | "prj" | "cpg" | "sbn" | "sbx" | "qix" | "qpj" | "qmd" | "fbn" | "ain"
            | "aih" | "atx" | "ixs" | "mxs" => DelShp,
            "dbf" => Dbf,
            "fpt" | "cdx" | "dbt" => DelDbf,
            "obj" => Obj,
            "mtl" => Mtl,
            "gltf" => Gltf,
            "pdf" => Pdf,
            "xml" => Xml,
            "json" => Json,
            "sig" | "asc" | "p7s" | "minisig" | "sha1" | "sha256" | "sha512" | "md5" => Firma,
            _ if sin_diario(ext).is_some() => Diario,
            _ => match ext.as_bytes() {
                [b'r'..=b'y', a, b] if son_numeros(&[*a, *b]) => ParteRar,
                [b'z', a, b] if son_numeros(&[*a, *b]) => ParteZip,
                n @ [_, _, _] if son_numeros(n) => Numero,
                _ => Ninguna,
            },
        }
    }

    /// A quién acompaña, en orden de preferencia, cuando se llaman igual salvo la extensión.
    fn acompana(self) -> &'static [Clase] {
        match self {
            Subtitulo | Idx | Nfo | Liviano => VIDEOS,
            Sub => &[Ccd, Mkv, Mp4, Video, Mov, Idx],
            // Una «Live Photo» del iPhone es una foto y un video.
            Mov => &[Heic],
            Jpg | Heic => &[Cruda],
            Ajustes | Aae => &[Cruda, Heic, Jpg, Imagen, Mov, Mp4],
            Miniatura => &[Mp4, Mov, Video, Cruda, Jpg],
            Letra | Log => &[Audio],
            // El que nombra a los demás es el que manda.
            Cue => &[Ccd, Audio],
            Bin => &[Cue, Gltf, Exe],
            Img => &[Ccd, Cue],
            Iso => &[Mds, Cue],
            Mdf => &[Mds],
            ParteRar | Rev => &[Rar, Exe],
            ParteZip => &[Zip, Exe],
            Cab => &[Msi, Exe],
            DelExe => &[Exe],
            Partida => &[Rom],
            Dbf | DelShp => &[Shp],
            DelDbf => &[Dbf],
            Mtl => &[Obj],
            // Las facturas electrónicas vienen de a dos: el XML que vale y el PDF para leer.
            Xml => &[Pdf],
            _ => &[],
        }
    }

    /// Si adentro dice cómo se llaman los que lo acompañan.
    fn nombra_a_otros(self) -> bool {
        matches!(self, Cue | Ccd | Mds | Msi | Obj | Gltf | Insv)
    }
}

fn son_numeros(b: &[u8]) -> bool {
    !b.is_empty() && b.iter().all(u8::is_ascii_digit)
}

/// `db-wal` → `db`: lo que una base de datos abierta todavía no guardó en el archivo principal.
fn sin_diario(nombre: &str) -> Option<&str> {
    ["-wal", "-shm", "-journal"]
        .iter()
        .find_map(|s| nombre.strip_suffix(s))
}

/// Lo que se necesita saber de cada nombre.
struct Archivo<'a> {
    nombre: &'a str,
    /// Dónde empieza la extensión.
    corte: usize,
    clase: Clase,
    /// El nombre sin extensión y en minúsculas. Vacío si no va con nadie.
    clave: String,
}

impl<'a> Archivo<'a> {
    fn nuevo(nombre: &'a str) -> Self {
        let (base, ext) = separar_extension(nombre);
        let clase = Clase::de(&ext.trim_start_matches('.').to_ascii_lowercase());
        Archivo {
            nombre,
            corte: base.len(),
            clase,
            clave: if clase == Ninguna {
                String::new()
            } else {
                casefold(base)
            },
        }
    }

    /// Hasta dónde llega lo que comparte con las otras partes: `juego` en `juego.part1.rar`
    /// y `copia` en `copia.7z.001`.
    fn base(&self) -> &'a str {
        let base = &self.nombre[..self.corte];
        match self.clase {
            Numero => separar_extension(base).0,
            Rar | Rev | Exe => parte(&self.clave)
                .and_then(|(b, _)| base.get(..base.len() - (self.clave.len() - b.len())))
                .unwrap_or(base),
            _ => base,
        }
    }

    /// `comun` es el comienzo del nombre del principal.
    fn miembro(&self, indice: usize, comun: &str) -> Miembro {
        let empieza_igual = self
            .nombre
            .get(..comun.len())
            .is_some_and(|c| c.eq_ignore_ascii_case(comun) || casefold(c) == casefold(comun));
        let corte = if empieza_igual {
            comun.len()
        } else {
            self.base().len()
        };
        let (base, resto) = self.nombre.split_at(corte);
        Miembro {
            indice,
            base: base.to_string(),
            resto: resto.to_string(),
        }
    }
}

/// `juego.part2` → (`juego`, 2).
fn parte(clave: &str) -> Option<(&str, u32)> {
    let (base, n) = clave.rsplit_once(".part")?;
    if base.is_empty() || !son_numeros(n.as_bytes()) {
        return None;
    }
    Some((base, n.parse().ok()?))
}

/// Para encontrar los que se llaman igual sin comparar todos con todos.
struct Indice<'a> {
    archivos: &'a [Archivo<'a>],
    /// El primero con cada clave.
    primeros: HashMap<&'a str, usize>,
    /// De cada uno, el que sigue con la misma clave.
    siguiente: Vec<Option<usize>>,
}

impl<'a> Indice<'a> {
    fn nuevo(archivos: &'a [Archivo<'a>]) -> Self {
        let mut primeros = HashMap::with_capacity(archivos.len());
        let mut siguiente = vec![None; archivos.len()];
        for (i, a) in archivos.iter().enumerate().rev() {
            if a.clase != Ninguna {
                siguiente[i] = primeros.insert(a.clave.as_str(), i);
            }
        }
        Indice {
            archivos,
            primeros,
            siguiente,
        }
    }

    fn desde(&self, primero: Option<usize>) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(primero, |i| self.siguiente[*i])
    }

    /// El primero con esa clave que sea de alguna de esas clases, en orden de preferencia.
    fn buscar(&self, clave: &str, clases: &[Clase]) -> Option<usize> {
        let primero = self.primeros.get(clave).copied()?;
        clases.iter().find_map(|c| {
            self.desde(Some(primero))
                .find(|i| self.archivos[*i].clase == *c)
        })
    }
}

/// A quién acompaña cada uno.
struct Enlaces {
    /// Él mismo, si no acompaña a nadie.
    principal: Vec<usize>,
    rigido: Vec<bool>,
}

impl Enlaces {
    fn nuevo(n: usize) -> Self {
        Enlaces {
            principal: (0..n).collect(),
            rigido: vec![false; n],
        }
    }

    /// El que manda en el grupo de `i`.
    fn cabeza(&self, mut i: usize) -> usize {
        while self.principal[i] != i {
            i = self.principal[i];
        }
        i
    }

    fn suelto(&self, i: usize) -> bool {
        self.principal[i] == i
    }

    /// `i` pasa a acompañar a `a`, si todavía no acompaña a nadie. `rigido`: no se les puede
    /// cambiar el nombre.
    fn unir(&mut self, i: usize, a: usize, rigido: bool) {
        if self.suelto(i) && self.cabeza(a) != i {
            self.principal[i] = a;
            self.rigido[i] = rigido;
        }
    }

    fn grupos(&self, archivos: &[Archivo]) -> Vec<Grupo> {
        let mut grupos: Vec<Grupo> = Vec::with_capacity(archivos.len());
        let mut lugar: Vec<Option<usize>> = vec![None; archivos.len()];
        for (i, a) in archivos.iter().enumerate() {
            let p = self.cabeza(i);
            let g = *lugar[p].get_or_insert_with(|| {
                grupos.push(Grupo::suelto(archivos[p].miembro(p, archivos[p].base())));
                grupos.len() - 1
            });
            let g = &mut grupos[g];
            g.rigido |= self.rigido[i];
            if i != p {
                let m = a.miembro(i, &g.miembros[0].base);
                g.miembros.push(m);
            }
        }
        grupos
    }
}

/// `peli.mkv` y `peli.srt`, `disco.cue` y `disco.bin`, `viejo.rar` y `viejo.r00`.
fn con_el_mismo_nombre(indice: &Indice, enlaces: &mut Enlaces) {
    for &inicio in indice.primeros.values() {
        if indice.siguiente[inicio].is_none() {
            continue;
        }
        let clase = |i: usize| indice.archivos[i].clase;
        let iguales = || indice.desde(Some(inicio));
        let mut hay = [None; Ninguna as usize];
        for i in iguales() {
            hay[clase(i) as usize].get_or_insert(i);
        }
        let hay = |c: &Clase| hay[*c as usize];
        let hay_alguno = |c: &[Clase]| c.iter().any(|c| hay(c).is_some());
        let es_pelicula = hay_alguno(&[Mkv, Nfo, Subtitulo, Sub, Idx]);
        let es_de_iphone = es_de_iphone(&indice.archivos[inicio].clave);
        for i in iguales() {
            let candidatos: &[Clase] = match clase(i) {
                // El índice de una copia de un CD, no el de un disco de música.
                Cue if hay_alguno(&[Bin, Img, Iso]) => &[Ccd],
                Log if !hay_alguno(&[Cue]) => &[],
                Mp4 | Mov if es_de_iphone => &[Heic, Jpg, Cruda],
                // Un afiche. `cumple.jpg` y `cumple.mp4`, en cambio, son una foto y un video.
                Imagen if es_pelicula => VIDEOS,
                Jpg if es_pelicula && !hay_alguno(&[Cruda]) => VIDEOS,
                c => c.acompana(),
            };
            if let Some(a) = candidatos.iter().find_map(hay) {
                let rigido = clase(i).nombra_a_otros() || clase(a).nombra_a_otros();
                enlaces.unir(i, a, rigido || matches!(clase(i), Cab | Bin));
            }
        }
        // Partes sin un archivo principal: van con la primera. Si no está, los números no dicen
        // nada: `Acta 1.234` y `Acta 1.567` son dos archivos distintos.
        for (c, primeras) in [
            (Numero, &[".000", ".001"][..]),
            (ParteRar, &[".r00"]),
            (ParteZip, &[".z01"]),
        ] {
            let partes = || iguales().filter(|i| clase(*i) == c);
            let Some(p) = primeras.iter().find_map(|e| {
                partes().find(|i| {
                    let a = &indice.archivos[*i];
                    a.nombre[a.corte..].eq_ignore_ascii_case(e)
                })
            }) else {
                continue;
            };
            for i in partes() {
                enlaces.unir(i, p, false);
            }
        }
    }
}

/// Los nombres que les pone el iPhone a sus fotos: `IMG_1234`, `IMG_E1234` si se editó, y
/// `20240315_101112000_iOS` si la copió OneDrive.
fn es_de_iphone(clave: &str) -> bool {
    let sin_copia = match clave.strip_suffix(')').and_then(|c| c.rsplit_once('(')) {
        Some((antes, n)) if son_numeros(n.as_bytes()) => antes.trim_end(),
        _ => clave,
    };
    sin_copia.ends_with("_ios")
        || sin_copia.strip_prefix("img_").is_some_and(|n| {
            let n = n.strip_prefix('e').unwrap_or(n);
            n.len() == 4 && son_numeros(n.as_bytes())
        })
}

/// El nombre del principal y algo más: `peli.es.srt`, `juego-1.bin`, `peli-poster.jpg`.
fn con_algo_agregado(indice: &Indice, enlaces: &mut Enlaces) {
    for (i, a) in indice.archivos.iter().enumerate() {
        if !enlaces.suelto(i) {
            continue;
        }
        let clave = a.clave.as_str();
        match a.clase {
            Subtitulo | Sub | Idx => {
                if let Some(v) = video_de_un_subtitulo(indice, clave) {
                    enlaces.unir(i, v, false);
                }
            }
            Jpg | Imagen => {
                let video = clave.rsplit_once(['-', '.']).and_then(|(base, que)| {
                    // `empresa-logo.png` y `empresa.mp4` pueden no tener nada que ver.
                    let es_pelicula = || indice.buscar(base, &[Mkv, Nfo, Subtitulo]).is_some();
                    (AFICHES.contains(&que) || (AFICHES_DUDOSOS.contains(&que) && es_pelicula()))
                        .then(|| indice.buscar(base, VIDEOS))?
                });
                if let Some(v) = video {
                    enlaces.unir(i, v, false);
                }
            }
            Bin => {
                // Instaladores en varias partes (los de GOG): `juego.exe` y `juego-1.bin`.
                let programa = clave
                    .trim_end_matches(|c: char| c.is_ascii_lowercase())
                    .rsplit_once('-')
                    .filter(|(_, n)| son_numeros(n.as_bytes()))
                    .and_then(|(base, _)| indice.buscar(base, &[Exe]));
                // Copias de discos con una parte por pista: `disco (Track 2).bin`.
                let disco = || {
                    let (base, pista) = clave.strip_suffix(')')?.rsplit_once(" (track ")?;
                    son_numeros(pista.as_bytes()).then_some(())?;
                    indice.buscar(base, &[Cue])
                };
                if let Some(p) = programa.or_else(disco) {
                    enlaces.unir(i, p, true);
                }
            }
            // SQL Server: el registro es el que dice qué son los dos.
            Ldf => {
                let datos = clave
                    .strip_suffix("_log")
                    .and_then(|base| indice.buscar(base, &[Mdf]));
                if let Some(d) = datos {
                    enlaces.unir(d, i, true);
                }
            }
            // GoPro: `GX010123.MP4` y su copia liviana, `GL010123.LRV`.
            Liviano => {
                let video = clave.strip_prefix("gl").and_then(|n| {
                    ["gx", "gh"]
                        .iter()
                        .find_map(|p| indice.buscar(&format!("{p}{n}"), &[Mp4]))
                });
                if let Some(v) = video {
                    enlaces.unir(i, v, false);
                }
            }
            // Sony: `C0001.MP4` y sus datos, `C0001M01.XML`.
            Xml => {
                let video = clave
                    .strip_suffix("m01")
                    .and_then(|base| indice.buscar(base, &[Mp4]));
                if let Some(v) = video {
                    enlaces.unir(i, v, false);
                }
            }
            _ => {}
        }
    }
}

/// Cómo terminan las imágenes que los reproductores guardan al lado de una película.
const AFICHES: &[&str] = &["poster", "fanart", "backdrop", "clearlogo", "clearart"];

/// Lo mismo, pero con palabras que también usa cualquiera.
const AFICHES_DUDOSOS: &[&str] = &["banner", "thumb", "cover", "landscape", "logo", "disc"];

/// Lo que se le agrega al nombre de un subtítulo, además de lo que va después de un punto.
const IDIOMAS: &[&str] = &[
    "es",
    "esp",
    "spa",
    "spanish",
    "español",
    "espanol",
    "castellano",
    "latino",
    "latam",
    "lat",
    "la",
    "419",
    "mx",
    "en",
    "eng",
    "english",
    "ingles",
    "inglés",
    "pt",
    "por",
    "br",
    "portugues",
    "português",
    "fr",
    "fre",
    "french",
    "frances",
    "francés",
    "it",
    "ita",
    "ja",
    "jpn",
    "forced",
    "forzado",
    "forzados",
    "sdh",
    "cc",
    "sub",
    "subs",
    "subtitulos",
    "subtítulos",
];

/// El video de `peli.es.forced`, `peli_es` o `peli (Latino)`. Gana el de nombre más largo.
fn video_de_un_subtitulo(indice: &Indice, clave: &str) -> Option<usize> {
    let separadores = [' ', '_', '-', '(', ')', '[', ']'];
    let mut clave = clave;
    for _ in 0..4 {
        let mut sin_idioma = clave.trim_end_matches(separadores);
        while let Some((base, ultima)) = sin_idioma.rsplit_once(separadores) {
            if !IDIOMAS.contains(&ultima) {
                break;
            }
            // De a uno: el paréntesis de `peli (2014)` es del nombre.
            sin_idioma = base;
            loop {
                if let Some(v) = indice.buscar(sin_idioma, VIDEOS) {
                    return Some(v);
                }
                let Some(menos) = sin_idioma.strip_suffix(separadores) else {
                    break;
                };
                sin_idioma = menos;
            }
        }
        let (antes, agregado) = clave.rsplit_once('.')?;
        // El subtítulo de un capítulo no es el de la película que se llama como la serie.
        if es_capitulo(agregado) {
            return None;
        }
        clave = antes;
        if let Some(v) = indice.buscar(clave, VIDEOS) {
            return Some(v);
        }
    }
    None
}

/// `s01e02`.
fn es_capitulo(t: &str) -> bool {
    matches!(t.as_bytes(), [b's', n, resto @ ..] if n.is_ascii_digit() && resto.contains(&b'e'))
}

/// `juego.part1.rar`, `juego.part2.rar`… La primera puede ser un `.exe`.
fn en_partes(archivos: &[Archivo], enlaces: &mut Enlaces) {
    let partes = || {
        archivos.iter().enumerate().filter_map(|(i, a)| {
            matches!(a.clase, Rar | Rev | Exe)
                .then(|| parte(&a.clave).map(|(base, n)| (base, (a.clase == Rev, n, i))))?
        })
    };
    let mut primeras = HashMap::new();
    for (base, esta) in partes() {
        let primera = primeras.entry(base).or_insert(esta);
        *primera = esta.min(*primera);
    }
    for (base, (_, _, i)) in partes() {
        enlaces.unir(i, primeras[base].2, false);
    }
}

/// `setup.exe` o un `.msi`, con los `data1.cab` y `data1.hdr` que descomprime.
fn de_un_instalador(archivos: &[Archivo], enlaces: &mut Enlaces) {
    let mut instalador = None;
    let mut piezas = Vec::new();
    for (i, a) in archivos.iter().enumerate() {
        match a.clase {
            Exe if a.clave == "setup" => instalador = Some(i),
            Msi => instalador = instalador.or(Some(i)),
            Cab if ["data", "cab", "disk", "media", "engine", "_sys", "_user"]
                .iter()
                .any(|p| {
                    let numero = a.clave.strip_prefix(p);
                    numero.is_some_and(|n| n.bytes().all(|c| c.is_ascii_digit()))
                }) =>
            {
                piezas.push(i);
            }
            Bin if a.clave == "layout" => piezas.push(i),
            _ => {}
        }
    }
    let Some(instalador) = instalador else {
        return;
    };
    for i in piezas {
        enlaces.unir(i, instalador, true);
    }
}

/// Las Insta360 graban un archivo por lente y uno liviano, y piden no separarlos ni
/// cambiarles el nombre: `VID_20230101_120000_00_001.insv`, `…_10_001.insv` y
/// `LRV_20230101_120000_01_001.lrv`.
fn de_una_camara_360(archivos: &[Archivo], enlaces: &mut Enlaces) {
    let tomas = || {
        archivos.iter().enumerate().filter_map(|(i, a)| {
            if !matches!(a.clase, Insv | Liviano) {
                return None;
            }
            let mut p = a.clave.rsplitn(5, '_');
            let (toma, lente, hora, fecha) = (p.next()?, p.next()?, p.next()?, p.next()?);
            let numeros = |t: &str, largo| t.len() == largo && son_numeros(t.as_bytes());
            (numeros(fecha, 8) && numeros(hora, 6) && numeros(lente, 2))
                .then_some(((fecha, hora, toma), (a.clase == Liviano, lente, i)))
        })
    };
    let mut primeras = HashMap::new();
    for (cual, este) in tomas() {
        let primera = primeras.entry(cual).or_insert(este);
        *primera = este.min(*primera);
    }
    for (cual, (_, _, i)) in tomas() {
        enlaces.unir(i, primeras[&cual].2, true);
    }
}

/// El nombre entero de otro archivo y algo más: `programa.zip.sig`, `foto.jpg.json`,
/// `disco.flac.cue`, `datos.db-wal`.
fn con_el_nombre_completo(archivos: &[Archivo], enlaces: &mut Enlaces) {
    /// Google Fotos la recorta si el nombre es largo.
    const DE_GOOGLE: &str = "supplemental-metadata";

    let mut buscados: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, a) in archivos.iter().enumerate() {
        let de_quien = match a.clase {
            Diario => sin_diario(a.nombre).map(casefold),
            Json => match a.clave.rsplit_once('.') {
                Some((antes, d)) if DE_GOOGLE.starts_with(d) => Some(antes.to_string()),
                _ => Some(a.clave.clone()),
            },
            Firma | Xml | Ajustes | Cue | DelExe => Some(a.clave.clone()),
            _ => None,
        };
        // Sin otro punto no puede ser el nombre completo de nadie.
        if let Some(n) = de_quien.filter(|n| enlaces.suelto(i) && n.contains('.')) {
            buscados.entry(n).or_default().push(i);
        }
    }
    if buscados.is_empty() {
        return;
    }
    for (a, principal) in archivos.iter().enumerate() {
        let Some(acompanantes) = buscados.get(&casefold(principal.nombre)) else {
            continue;
        };
        for &i in acompanantes {
            let van_juntos = match archivos[i].clase {
                Json => matches!(
                    principal.clase,
                    Jpg | Heic | Imagen | Cruda | Mp4 | Mov | Video
                ),
                Ajustes => matches!(principal.clase, Jpg | Heic | Imagen | Cruda | Mp4 | Mov),
                Xml => principal.clase == Shp,
                Cue => principal.clase == Audio,
                DelExe => principal.clase == Exe,
                _ => true,
            };
            if van_juntos {
                enlaces.unir(i, a, archivos[i].clase == Cue);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// Los grupos de más de uno, como `principal + otro + otro`. Con `!` adelante si no se
    /// les puede cambiar el nombre.
    fn juntos(nombres: &[&str]) -> Vec<String> {
        let grupos = agrupar(nombres);
        let mut vistos = vec![0; nombres.len()];
        for m in grupos.iter().flat_map(|g| &g.miembros) {
            vistos[m.indice] += 1;
            assert_eq!(format!("{}{}", m.base, m.resto), nombres[m.indice]);
        }
        assert!(vistos.iter().all(|v| *v == 1), "{nombres:?}: {vistos:?}");
        grupos
            .iter()
            .filter(|g| g.miembros.len() > 1)
            .map(|g| {
                let n: Vec<&str> = g.miembros.iter().map(|m| nombres[m.indice]).collect();
                format!("{}{}", if g.rigido { "!" } else { "" }, n.join(" + "))
            })
            .collect()
    }

    /// Todos van en un solo grupo, con el primero al mando y en ese orden, los pasen como los
    /// pasen.
    fn un_grupo(rigido: bool, nombres: &[&str]) {
        let marca = if rigido { "!" } else { "" };
        let esperado = format!("{marca}{}", nombres.join(" + "));
        assert_eq!(juntos(nombres), [esperado.as_str()]);
        let al_reves: Vec<&str> = nombres.iter().rev().copied().collect();
        let g = juntos(&al_reves);
        assert_eq!(g.len(), 1, "{al_reves:?}: {g:?}");
        assert!(
            g[0].starts_with(&format!("{marca}{} + ", nombres[0])),
            "{al_reves:?}: {g:?}"
        );
        assert_eq!(g[0].len(), esperado.len());
    }

    fn sueltos(nombres: &[&str]) {
        assert_eq!(juntos(nombres), [""; 0], "{nombres:?}");
    }

    #[test]
    fn peliculas() {
        un_grupo(
            false,
            &[
                "Relatos Salvajes (2014).mkv",
                "Relatos Salvajes (2014).srt",
                "Relatos Salvajes (2014).es.srt",
                "Relatos Salvajes (2014).es.forced.srt",
                "Relatos Salvajes (2014)_spa.srt",
                "Relatos Salvajes (2014) (Latino).srt",
                "Relatos Salvajes (2014).nfo",
                "Relatos Salvajes (2014).jpg",
                "Relatos Salvajes (2014)-poster.jpg",
                "Relatos Salvajes (2014)-fanart.png",
                "Relatos Salvajes (2014)-cover.jpg",
            ],
        );
        un_grupo(false, &["peli.mp4", "PELI.SRT"]);
        un_grupo(false, &["peli.mp4", "peli-poster.jpg"]);
        un_grupo(false, &["peli.avi", "peli.idx", "peli.sub"]);
        un_grupo(false, &["Niño.avi", "Nin\u{303}o.srt"]);
        un_grupo(false, &["clase [abc].webm", "clase [abc].es-419.vtt"]);
        un_grupo(false, &["peli.idx", "peli.sub"]);
        // Gana la que más se parece.
        assert_eq!(
            juntos(&["Rocky.mkv", "Rocky.II.mkv", "Rocky.II.es.srt"]),
            ["Rocky.II.mkv + Rocky.II.es.srt"]
        );
    }

    #[test]
    fn cada_capitulo_con_lo_suyo() {
        assert_eq!(
            juntos(&[
                "Serie.S01E01.mkv",
                "Serie.S01E02.mkv",
                "Serie.S01E01.es.srt",
                "Serie.S01E02.es.srt",
                "Serie.S01E10.srt",
            ]),
            [
                "Serie.S01E01.mkv + Serie.S01E01.es.srt",
                "Serie.S01E02.mkv + Serie.S01E02.es.srt"
            ]
        );
        sueltos(&["Serie.mkv", "Serie.S01E01.srt"]);
        sueltos(&["Serie S01E01.mkv", "Serie S01E02.mkv"]);
    }

    #[test]
    fn comprimidos_en_partes() {
        un_grupo(
            false,
            &["juego.part1.rar", "juego.part2.rar", "juego.part10.rar"],
        );
        un_grupo(false, &["juego.part01.exe", "juego.part02.rar"]);
        un_grupo(false, &["viejo.rar", "viejo.r00", "viejo.r01", "viejo.s00"]);
        un_grupo(false, &["mult.zip", "mult.z01", "mult.z02"]);
        un_grupo(false, &["copia.7z.001", "copia.7z.002", "copia.7z.010"]);
        un_grupo(false, &["peli.mkv.001", "peli.mkv.002"]);
        sueltos(&["disco 1.rar", "disco 2.rar", "disco 1.zip"]);
        sueltos(&["juego.part1.rar", "otro.part2.rar"]);
        // Miles con punto, versiones: terminan en números y no son partes.
        sueltos(&["Acta 1.234", "Acta 1.567", "Acta 1.890"]);
        sueltos(&["Contrato.v01", "Contrato.v02"]);
        sueltos(&["informe.2023.pdf", "informe.2024.pdf"]);

        // Si hay que cambiarles el nombre, el número va antes de `.part1`: después, el
        // descompresor no las encuentra.
        let g = agrupar(&["juego.part1.rar", "juego.part2.rar"]);
        for (m, resto) in g[0].miembros.iter().zip([".part1.rar", ".part2.rar"]) {
            assert_eq!((m.base.as_str(), m.resto.as_str()), ("juego", resto));
        }
        let g = agrupar(&["copia.7z.001", "copia.7z.002"]);
        assert_eq!(g[0].miembros[1].base, "copia");
        let g = agrupar(&["peli.mkv", "peli.es.srt"]);
        assert_eq!(g[0].miembros[1].base, "peli");
        let g = agrupar(&["Peli.mkv", "PELI.es.srt"]);
        assert_eq!(g[0].miembros[1].base, "PELI");
    }

    #[test]
    fn copias_de_discos_y_musica() {
        un_grupo(true, &["juego.cue", "juego.bin"]);
        un_grupo(
            true,
            &["juego.cue", "juego (Track 1).bin", "juego (Track 02).bin"],
        );
        un_grupo(true, &["disco.mds", "disco.mdf"]);
        un_grupo(true, &["disco.ccd", "disco.img", "disco.sub", "disco.cue"]);
        // Con música del mismo nombre, manda la música.
        un_grupo(true, &["Álbum.flac", "Álbum.cue", "Álbum.log"]);
        un_grupo(true, &["Álbum.flac", "Álbum.flac.cue"]);
        un_grupo(false, &["tema.mp3", "tema.lrc"]);
        sueltos(&["tema.mp3", "tema.log", "tema.flac", "tema.mp4"]);
        sueltos(&["firmware.bin", "otro.cue", "foto.img"]);
    }

    #[test]
    fn instaladores() {
        un_grupo(
            true,
            &[
                "setup_juego_1.2_(64bit)_(4567).exe",
                "setup_juego_1.2_(64bit)_(4567)-1.bin",
                "setup_juego_1.2_(64bit)_(4567)-2.bin",
                "setup_juego_1.2_(64bit)_(4567)-3a.bin",
            ],
        );
        un_grupo(
            true,
            &[
                "Setup.exe",
                "data1.cab",
                "data1.hdr",
                "data2.cab",
                "layout.bin",
            ],
        );
        un_grupo(true, &["Office.msi", "Data1.cab"]);
        un_grupo(true, &["driver.exe", "driver.cab"]);
        un_grupo(false, &["portable.exe", "portable.ini", "portable.dat"]);
        un_grupo(false, &["app.exe", "app.exe.config"]);
        // Sin nadie que los use, cada uno por su lado.
        sueltos(&["data1.cab", "chrome.exe", "zoom.exe", "a-1.bin"]);
        sueltos(&["setup.exe", "drivers.cab", "ChromeSetup.exe", "7z.msi"]);
    }

    #[test]
    fn fotos_y_camaras() {
        un_grupo(
            false,
            &[
                "DSC_0001.NEF",
                "DSC_0001.JPG",
                "DSC_0001.xmp",
                "DSC_0001.THM",
            ],
        );
        un_grupo(false, &["IMG_1234.HEIC", "IMG_1234.MOV", "IMG_1234.AAE"]);
        un_grupo(false, &["IMG_1234.JPG", "IMG_1234.MOV"]);
        un_grupo(false, &["IMG_1234 (1).JPG", "IMG_1234 (1).MOV"]);
        un_grupo(
            false,
            &["20240315_101112000_iOS.heic", "20240315_101112000_iOS.mov"],
        );
        un_grupo(false, &["foto.jpg", "foto.jpg.json"]);
        un_grupo(false, &["foto.jpg", "foto.jpg.supplemental-metadata.json"]);
        un_grupo(false, &["foto.jpg", "foto.jpg.suppl.json"]);
        un_grupo(false, &["GX010123.MP4", "GL010123.LRV", "GX010123.THM"]);
        un_grupo(false, &["DJI_0001.MP4", "DJI_0001.LRF", "DJI_0001.SRT"]);
        un_grupo(
            true,
            &[
                "VID_20230101_120000_00_001.insv",
                "VID_20230101_120000_10_001.insv",
                "LRV_20230101_120000_01_001.lrv",
            ],
        );
        sueltos(&["foto.jpg", "foto.mp4", "foto.png", "foto.heif"]);
        sueltos(&["IMG_1234.JPG", "IMG_1235.MOV", "IMG_E1234.MOV"]);
        sueltos(&["DSC_0001.JPG", "DSC_0002.JPG", "DSC_0002.MP4"]);
        sueltos(&["foto 1.jpg", "foto 2.jpg", "foto 1.json"]);
        sueltos(&["empresa.mp4", "empresa-logo.png", "empresa-cover.jpg"]);
    }

    #[test]
    fn mapas_firmas_y_facturas() {
        un_grupo(
            false,
            &[
                "rutas.shp",
                "rutas.dbf",
                "rutas.shx",
                "rutas.prj",
                "rutas.cpg",
            ],
        );
        un_grupo(false, &["rutas.shp", "rutas.shp.xml"]);
        un_grupo(
            false,
            &["app.zip", "app.zip.sig", "app.zip.asc", "app.zip.sha256"],
        );
        un_grupo(false, &["contrato.pdf", "contrato.pdf.p7s"]);
        un_grupo(false, &["raro.xyz", "raro.xyz.md5"]);
        un_grupo(false, &["base.db", "base.db-wal", "base.db-shm"]);
        un_grupo(true, &["ventas_log.ldf", "ventas.mdf"]);
        un_grupo(true, &["casa.obj", "casa.mtl"]);
        un_grupo(false, &["factura 12.pdf", "factura 12.xml"]);
        sueltos(&["app.sig", "otra.zip", "SHA256SUMS", "x.asc"]);
        sueltos(&["datos.dbf", "datos.xml", "datos.json", "datos.csv"]);
    }

    #[test]
    fn llamarse_igual_no_alcanza() {
        sueltos(&[
            "informe.pdf",
            "informe.docx",
            "informe.xlsx",
            "informe.txt",
            "informe.jpg",
            "informe.zip",
            "informe",
        ]);
        sueltos(&["proyecto.psd", "proyecto.png", "proyecto.mp4"]);
        sueltos(&["a.py", "a.txt", "a.ts", "a.js", "a.html"]);
        sueltos(&[]);
        sueltos(&["", ".", "..", ".srt", ".part1.rar", ".part2.rar", "-1.bin"]);
        sueltos(&[" .es.srt", "-.srt", "(.srt", ").sub", "_01M01.XML"]);
    }

    #[test]
    fn en_el_orden_en_que_aparecen() {
        let g = agrupar(&["b.srt", "a.txt", "b.mkv", "c.txt", "b.nfo"]);
        let indices: Vec<Vec<usize>> = g
            .iter()
            .map(|g| g.miembros.iter().map(|m| m.indice).collect())
            .collect();
        assert_eq!(indices, [vec![2, 0, 4], vec![1], vec![3]]);
    }

    /// Nombres armados con pedazos al azar: cada archivo tiene que quedar en un grupo y en uno
    /// solo, con su nombre entero.
    #[test]
    fn nombres_al_azar() {
        const PEDAZOS: &[&str] = &[
            "peli",
            "ß",
            "İ",
            "e\u{301}",
            "É",
            ".part1",
            ".part2",
            ".es",
            "-1",
            " (1)",
            " (track 2)",
            "_log",
            "img_1234",
            "gl",
            "gx",
            "s01e01",
            " ",
            ".",
            "-poster",
            "setup",
            "data1",
            "20230101_120000_00_001",
            "vid_",
            ".jpg",
            "日本",
            "\u{1F600}",
        ];
        const EXTENSIONES: &[&str] = &[
            "mkv", "mp4", "mov", "srt", "sub", "idx", "nfo", "jpg", "png", "heic", "nef", "xmp",
            "aae", "thm", "lrv", "insv", "flac", "cue", "log", "ccd", "mds", "mdf", "ldf", "bin",
            "img", "iso", "rar", "rev", "r00", "z01", "zip", "001", "002", "exe", "msi", "cab",
            "ini", "shp", "dbf", "cdx", "db-wal", "db", "obj", "mtl", "gltf", "pdf", "xml", "json",
            "sig", "SRT", "MKV", "x",
        ];
        let mut semilla = 7u64;
        let mut tirar = |n: usize| {
            semilla ^= semilla << 13;
            semilla ^= semilla >> 7;
            semilla ^= semilla << 17;
            (semilla % n as u64) as usize
        };
        for _ in 0..3000 {
            let mut nombres: Vec<String> = (0..tirar(25))
                .map(|_| {
                    let mut n: String = (0..1 + tirar(3))
                        .map(|_| PEDAZOS[tirar(PEDAZOS.len())])
                        .collect();
                    for _ in 0..1 + tirar(2) {
                        n.push('.');
                        n.push_str(EXTENSIONES[tirar(EXTENSIONES.len())]);
                    }
                    n
                })
                .collect();
            nombres.sort();
            nombres.dedup();
            let v: Vec<&str> = nombres.iter().map(String::as_str).collect();
            juntos(&v);
        }
    }

    #[test]
    fn no_tarda_aunque_sean_muchos() {
        let armar = |f: &dyn Fn(usize) -> String| -> Vec<String> { (0..20_000).map(f).collect() };
        let casos = [
            armar(&|i| format!("IMG_{:05}.{}", i / 2, ["jpg", "mp4"][i % 2])),
            armar(&|i| format!("peli {}.{}", i / 4, ["mkv", "es.srt", "nfo", "jpg"][i % 4])),
            armar(&|i| format!("juego.part{i}.rar")),
            armar(&|i| format!("x.{:03}.{:03}", i / 1000, i % 1000)),
            armar(&|i| format!("p{i}{}es.srt", "-".repeat(i % 100))),
            armar(&|i| format!("foto {i}.jpg.json")),
            armar(&|i| format!("data{i}.cab")),
        ];
        for c in &casos {
            let v: Vec<&str> = c.iter().map(String::as_str).collect();
            let t = Instant::now();
            let n: usize = agrupar(&v).iter().map(|g| g.miembros.len()).sum();
            let t = t.elapsed();
            assert_eq!(n, v.len());
            // En release tiene que ser menos de 50 ms. Con margen, por si la máquina está ocupada.
            let limite = if cfg!(debug_assertions) { 10_000 } else { 150 };
            assert!(t.as_millis() < limite, "{}: {t:?}", v[0]);
            println!("{}: {t:?}", v[0]);
        }
    }
}
