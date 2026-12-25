//! Qué es un archivo, mirando sus primeros bytes.
//!
//! Se usa solo cuando el nombre no alcanza: sin extensión, con una desconocida o con una
//! que comparten dos cosas distintas (`.key` es una presentación de Apple o la clave de una
//! firma electrónica). Lee unos pocos KB y, ante la duda, no opina.

use std::io::{Read, Seek};
use std::path::Path;

use crate::lector::{Lector, Orden::Intel, Orden::Motorola};

/// Cuánto se mira del comienzo.
const CABEZA: usize = 8 * 1024;
/// Cuánto se lee en total, como mucho: al comienzo se le suma el índice de los `.zip`, que
/// está al final.
const TOPE: usize = 24 * 1024;

const IMAGENES: &str = "Imágenes";
const DOCUMENTOS: &str = "Documentos";
const HOJAS: &str = "Hojas de cálculo";
const PRESENTACIONES: &str = "Presentaciones";
const PDF: &str = "PDF";
const VIDEOS: &str = "Videos";
const MUSICA: &str = "Música";
const COMPRIMIDOS: &str = "Comprimidos";
const PROGRAMAS: &str = "Programas e instaladores";
const CODIGO: &str = "Código";
const FUENTES: &str = "Fuentes";
const LIBROS: &str = "Libros electrónicos";
const DISENO: &str = "Diseño";
const CORREO: &str = "Correo y contactos";
const DATOS: &str = "Datos y copias de seguridad";
const CERTIFICADOS: &str = "Certificados y claves";
const JUEGOS: &str = "Juegos";
const ENLACES: &str = "Enlaces y torrents";

/// Extensiones conocidas que igual hay que mirar por dentro. Las últimas son páginas web:
/// muchos sitios mandan un PDF o una foto que se guarda como `comprobante.aspx`.
const AMBIGUAS: &[&str] = &[
    "ts", "mts", "key", "pub", "sav", "cue", "gpx", "lrf", "3ds", "dff", "vhd", "mm", "php", "asp",
    "aspx", "jsp",
];

/// Comienzo de los documentos de Office anteriores a 2007.
const OLE2: &[u8] = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1";

/// Comienzos inconfundibles: dónde, qué bytes y a qué categoría corresponden.
const FIRMAS: &[(usize, &[u8], &str)] = &[
    (0, b"\xFF\xD8\xFF", IMAGENES),
    (0, b"\x89PNG\r\n\x1A\n", IMAGENES),
    (0, b"GIF87a", IMAGENES),
    (0, b"GIF89a", IMAGENES),
    // TIFF y las fotos sin revelar de casi todas las cámaras.
    (0, b"II*\0", IMAGENES),
    (0, b"MM\0*", IMAGENES),
    (0, b"IIRO", IMAGENES),
    (0, b"IIRS", IMAGENES),
    (0, b"IIU\0", IMAGENES),
    (0, b"FUJIFILMCCD-RAW", IMAGENES),
    (0, b"\0\0\0\x0CJXL \r\n\x87\n", IMAGENES),
    (0, b"\0\0\0\x0CjP  \r\n\x87\n", IMAGENES),
    (128, b"DICM", IMAGENES),
    (0, b"8BPS\0", DISENO),
    (0, b"gimp xcf ", DISENO),
    (0, b"AC10", DISENO), // AutoCAD
    (0, b"BLENDER", DISENO),
    (0, b"\x1A\x45\xDF\xA3", VIDEOS), // Matroska y WebM
    (0, b"FLV\x01", VIDEOS),
    (0, b".RMF", VIDEOS),
    (0, b"\0\0\x01\xBA", VIDEOS), // MPEG
    (0, b"\0\0\x01\xB3", VIDEOS),
    (4, b"moov", VIDEOS), // QuickTime viejo, sin `ftyp`
    (4, b"mdat", VIDEOS),
    (4, b"wide", VIDEOS),
    (0, b"fLaC", MUSICA),
    (0, b"MThd", MUSICA),
    (0, b"#!AMR", MUSICA),
    (0, b"MAC ", MUSICA),
    (0, b"wvpk", MUSICA),
    (0, b"7z\xBC\xAF\x27\x1C", COMPRIMIDOS),
    (0, b"Rar!\x1A\x07", COMPRIMIDOS),
    (0, b"\x1F\x8B\x08", COMPRIMIDOS),
    (0, b"\xFD7zXZ\0", COMPRIMIDOS),
    (0, b"\x28\xB5\x2F\xFD", COMPRIMIDOS),
    (4, b"1AY&SY", COMPRIMIDOS), // bzip2
    (257, b"ustar", COMPRIMIDOS),
    (0, b"MSCF\0\0\0\0", COMPRIMIDOS),
    (0, OLE2, DOCUMENTOS),
    (0, b"SQLite format 3\0", DATOS),
    (4, b"Standard Jet DB\0", DATOS), // Access
    (4, b"Standard ACE DB\0", DATOS),
    (0, b"ANDROID BACKUP\n", DATOS),
    (0, b"OTTO\0", FUENTES),
    (0, b"ttcf\0", FUENTES),
    (0, b"wOFF", FUENTES),
    (0, b"wOF2", FUENTES),
    (60, b"BOOKMOBI", LIBROS),
    (0, b"AT&TFORM", LIBROS),         // DjVu
    (0, b"\x78\x9F\x3E\x22", CORREO), // winmail.dat
    (0, b"d8:announce", ENLACES),
    // Un CD copiado sector por sector.
    (
        0,
        b"\0\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\0",
        PROGRAMAS,
    ),
];

/// Lo que delata qué es en realidad un `.zip`: cómo empieza el nombre de algo que tiene
/// adentro.
const DENTRO_DE_UN_ZIP: &[(&[u8], &str)] = &[
    (b"word/document", DOCUMENTOS),
    (b"xl/workbook", HOJAS),
    (b"ppt/presentation", PRESENTACIONES),
    (b"visio/document", DOCUMENTOS),
    (b"Index/Slide", PRESENTACIONES), // Keynote
    (b"META-INF/container.xml", LIBROS),
    (b"AndroidManifest.xml", PROGRAMAS),
    (b"META-INF/MANIFEST.MF", PROGRAMAS), // Java
    (b"AppxManifest.xml", PROGRAMAS),
    (b"Payload/", PROGRAMAS), // iPhone
    (b"doc.kml", DATOS),      // Google Earth
];

/// Si la extensión de `nombre` la comparten dos cosas distintas y hay que mirar adentro.
pub fn es_ambigua(nombre: &str) -> bool {
    nombre
        .rsplit_once('.')
        .is_some_and(|(_, e)| AMBIGUAS.iter().any(|a| a.eq_ignore_ascii_case(e)))
}

/// Categoría de un archivo según lo que tiene adentro. `None` si no se puede abrir o no se
/// reconoce: entonces manda el nombre.
///
/// No hay que usarla con lo que está solo en la nube, porque al leerlo se descarga.
pub fn mirar(ruta: &Path, nombre: &str) -> Option<&'static str> {
    let ext = nombre.rsplit_once('.').map_or("", |(_, e)| e);
    reconocer(
        &mut Lector::abrir(ruta, TOPE).ok()?,
        &ext.to_ascii_lowercase(),
    )
}

/// `ext` va sin punto y en minúsculas.
fn reconocer<R: Read + Seek>(l: &mut Lector<R>, ext: &str) -> Option<&'static str> {
    let b = l.hasta(0, CABEZA).to_vec();
    if b.is_empty() {
        return None;
    }
    let texto = texto(&b);
    let dice = |s: &[u8]| texto.as_deref().is_some_and(|t| contiene(t, s));
    match ext {
        // TypeScript o televisión grabada. Mejor preguntar si es texto que buscar la marca del
        // video: una grabación puede empezar cortada.
        "ts" | "mts" => Some(if texto.is_some() { CODIGO } else { VIDEOS }),
        "key" if b.starts_with(b"PK") => Some(PRESENTACIONES),
        "key" => (b[0] == 0x30 || dice(b"-----begin ")).then_some(CERTIFICADOS),
        "pub" if b.starts_with(OLE2) => Some(DOCUMENTOS),
        "pub" => texto.as_deref().and_then(clave).map(|_| CERTIFICADOS),
        // Encuestas de SPSS o partidas guardadas.
        "sav" if b.starts_with(b"$FL2") || b.starts_with(b"$FL3") => Some(DATOS),
        "sav" => Some(JUEGOS),
        // El índice de un disco de música o el de una copia de un CD.
        "cue" if dice(b" binary") => None,
        "cue" => (dice(b" wave") || dice(b" mp3") || dice(b" aiff")).then_some(MUSICA),
        // Recorridos de GPS o partituras de Guitar Pro.
        "gpx" => (b.starts_with(b"BCFZ") || b.starts_with(b"BCFS")).then_some(MUSICA),
        // Videos livianos de los drones o libros de Sony.
        "lrf" => b.starts_with(b"L\0R\0F\0").then_some(LIBROS),
        // Juegos de Nintendo o modelos en 3D.
        "3ds" => b.starts_with(b"MM").then_some(DISENO),
        // Modelos de los GTA o música en DSD.
        "dff" => b.starts_with(b"FRM8").then_some(MUSICA),
        // Discos virtuales o circuitos en VHDL.
        "vhd" => texto.is_some().then_some(CODIGO),
        // Mapas mentales o código de Apple.
        "mm" => dice(b"<map ").then_some(DOCUMENTOS),
        "php" | "asp" | "aspx" | "jsp" if dice(b"<?php") || dice(b"<%") => None,
        _ => {
            // En `J. Pérez` y en `Factura 0001.2024` lo que sigue al punto no es una extensión.
            let sin_extension = ext.bytes().all(|c| c.is_ascii_digit())
                || !ext.bytes().all(|c| c.is_ascii_alphanumeric());
            general(l, &b, texto.as_deref(), sin_extension)
        }
    }
}

/// Lo que se puede decir sin ayuda del nombre.
fn general<R: Read + Seek>(
    l: &mut Lector<R>,
    b: &[u8],
    texto: Option<&[u8]>,
    sin_extension: bool,
) -> Option<&'static str> {
    // Algunos sitios mandan los PDF con renglones en blanco adelante.
    let sin_marca = b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(b);
    if sin_marca.trim_ascii_start().starts_with(b"%PDF-") {
        return Some(PDF);
    }
    // Primero descartar el texto: «BMW es un auto» empieza como una imagen, y «MZ», como un
    // programa.
    if let Some(t) = texto {
        return de_texto(t, sin_extension);
    }
    let en = |i: usize, s: &[u8]| b.get(i..).is_some_and(|x| x.starts_with(s));
    if let Some((_, _, c)) = FIRMAS.iter().find(|(i, s, _)| en(*i, s)) {
        return Some(c);
    }
    if en(4, b"ftyp") {
        return Some(match b.get(8..12)? {
            b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" | b"mif1" | b"msf1"
            | b"avif" | b"avis" | b"crx " => IMAGENES,
            b"M4A " | b"M4B " | b"M4P " => MUSICA,
            _ => VIDEOS,
        });
    }
    if en(0, b"RIFF") {
        return match b.get(8..12)? {
            b"WEBP" => Some(IMAGENES),
            b"AVI " | b"CDXA" => Some(VIDEOS),
            b"WAVE" | b"RMID" => Some(MUSICA),
            _ => None,
        };
    }
    if en(0, b"FORM") {
        return matches!(b.get(8..12)?, b"AIFF" | b"AIFC").then_some(MUSICA);
    }
    if en(0, b"OggS") {
        let video = contiene(b, b"theora") || contiene(b, b"\x01video");
        return Some(if video { VIDEOS } else { MUSICA });
    }
    if en(0, b"\x30\x26\xB2\x75\x8E\x66\xCF\x11") {
        // Windows Media: adentro dice si lo que trae es audio, video o los dos.
        let pista = |tipo: &[u8]| contiene(b, tipo);
        let video = pista(b"\xC0\xEF\x19\xBC\x4D\x5B\xCF\x11")
            || !pista(b"\x40\x9E\x69\xF8\x4D\x5B\xCF\x11");
        return Some(if video { VIDEOS } else { MUSICA });
    }
    if en(0, b"PK\x03\x04") || en(0, b"PK\x05\x06") || en(0, b"PK\x07\x08") {
        return Some(zip(l, b));
    }
    if en(0, b"MZ") {
        return es_programa(l, b).then_some(PROGRAMAS);
    }
    if en(0, b"\x7FELF") {
        return sin_extension.then_some(PROGRAMAS);
    }
    if es_bmp(b) || es_ico(b) {
        return Some(IMAGENES);
    }
    if es_letra(b) {
        return Some(FUENTES);
    }
    if es_ts(b) {
        return Some(VIDEOS);
    }
    (es_id3(b) || son_cuadros_de_audio(b)).then_some(MUSICA)
}

fn contiene(b: &[u8], s: &[u8]) -> bool {
    b.windows(s.len()).any(|v| v == s)
}

/// El comienzo como texto, en minúsculas, o `None` si no es texto. Entiende UTF-8 y lo que
/// guardaba el Bloc de notas: ANSI y UTF-16.
fn texto(b: &[u8]) -> Option<Vec<u8>> {
    /// Un carácter que no aparece en un texto.
    const RARO: u8 = 1;
    let de_16 = |b: &[u8], bajo: usize| -> Vec<u8> {
        b.chunks_exact(2)
            .map(|p| match p[1 - bajo] {
                0 => p[bajo],
                1..0x30 => b'?', // letras con adornos, comillas, otros alfabetos
                _ => RARO,
            })
            .collect()
    };
    let t = match b {
        [0xFF, 0xFE, resto @ ..] => de_16(resto, 0),
        [0xFE, 0xFF, resto @ ..] => de_16(resto, 1),
        [0xEF, 0xBB, 0xBF, resto @ ..] => resto.to_vec(),
        _ => b.to_vec(),
    };
    let raros = t
        .iter()
        .filter(|c| c.is_ascii_control() && !matches!(c, b'\t' | b'\n' | b'\r' | 0x0C | 0x1B))
        .count();
    (!t.contains(&0) && raros * 64 <= t.len()).then(|| t.to_ascii_lowercase())
}

/// Si un texto es una clave o un certificado.
fn clave(t: &[u8]) -> Option<&'static str> {
    [
        b"-----begin ".as_slice(),
        b"---- begin ",
        b"ssh-",
        b"ecdsa-",
    ]
    .iter()
    .any(|c| t.trim_ascii_start().starts_with(c))
    .then_some(CERTIFICADOS)
}

/// Un texto común no dice nada: puede ser cualquier cosa.
fn de_texto(t: &[u8], sin_extension: bool) -> Option<&'static str> {
    let t = t.trim_ascii_start();
    let es = |c: &[u8]| t.starts_with(c);
    if es(b"begin:vcard") || es(b"begin:vcalendar") {
        return Some(CORREO);
    }
    if es(b"{\\rtf") || es(b"%!ps") {
        return Some(DOCUMENTOS);
    }
    if es(b"#!") {
        return Some(CODIGO);
    }
    if es(b"<") {
        let pagina = contiene(t, b"<html") || es(b"<!doctype html");
        return if contiene(t, b"<svg") && !pagina {
            Some(IMAGENES)
        } else if contiene(t, b"<fictionbook") {
            Some(LIBROS)
        } else if pagina || (es(b"<?xml") && sin_extension) {
            Some(DOCUMENTOS)
        } else {
            None
        };
    }
    clave(t)
}

/// Qué es en realidad un `.zip`: los documentos de Office, los libros y las aplicaciones de
/// Android son uno con otro nombre.
fn zip<R: Read + Seek>(l: &mut Lector<R>, b: &[u8]) -> &'static str {
    let delata = |nombre: &[u8]| {
        DENTRO_DE_UN_ZIP
            .iter()
            .find(|(n, _)| nombre.starts_with(n))
            .map(|(_, c)| *c)
    };
    // Los primeros archivos, mientras entren en lo que ya se leyó.
    let mut resto = b;
    while resto.starts_with(b"PK\x03\x04") {
        let largo = |i| Intel.u16(resto, i).map(usize::from);
        let (Some(n), Some(extra), Some(datos)) = (largo(26), largo(28), Intel.u32(resto, 18))
        else {
            break;
        };
        let Some((nombre, sigue)) = resto.get(30..).and_then(|r| r.split_at_checked(n)) else {
            break;
        };
        let Some(sigue) = sigue.get(extra..) else {
            break;
        };
        // Los de LibreOffice y los libros lo dicen con todas las letras.
        if nombre == b"mimetype" {
            if let Some(c) = de_mimetype(sigue) {
                return c;
            }
        }
        if let Some(c) = delata(nombre) {
            return c;
        }
        // Con ese aviso, cuánto ocupa se anota recién después de los datos.
        if resto[6] & 8 != 0 {
            break;
        }
        let Some(sigue) = sigue.get(datos as usize..) else {
            break;
        };
        resto = sigue;
    }
    // Si no alcanzó, el índice del final tiene todos los nombres.
    let indice = indice_de_zip(l).unwrap_or_default();
    let mut resto = indice.as_slice();
    while resto.starts_with(b"PK\x01\x02") {
        let largo = |i| Intel.u16(resto, i).map(usize::from);
        let (Some(n), Some(extra), Some(nota)) = (largo(28), largo(30), largo(32)) else {
            break;
        };
        let Some((nombre, sigue)) = resto.get(46..).and_then(|r| r.split_at_checked(n)) else {
            break;
        };
        if let Some(c) = delata(nombre) {
            return c;
        }
        resto = sigue.get(extra + nota..).unwrap_or_default();
    }
    COMPRIMIDOS
}

fn de_mimetype(m: &[u8]) -> Option<&'static str> {
    if m.starts_with(b"application/epub") {
        return Some(LIBROS);
    }
    if m.starts_with(b"image/openraster") || m.starts_with(b"application/x-krita") {
        return Some(DISENO);
    }
    let m = m.strip_prefix(b"application/vnd.oasis.opendocument.")?;
    Some(if m.starts_with(b"spreadsheet") {
        HOJAS
    } else if m.starts_with(b"presentation") {
        PRESENTACIONES
    } else {
        DOCUMENTOS
    })
}

/// El comienzo del índice de un `.zip`.
fn indice_de_zip<R: Read + Seek>(l: &mut Lector<R>) -> Option<Vec<u8>> {
    const COLA: usize = 4096;
    let largo = l.largo()?;
    let cola = l.hasta(largo.saturating_sub(COLA as u64), COLA);
    let fin = cola.windows(4).rposition(|v| v == b"PK\x05\x06")?;
    let inicio = Intel.u32(cola, fin + 16)?;
    Some(l.hasta(inicio.into(), CABEZA).to_vec())
}

/// Si es un `.exe`. Las piezas de programas (`.dll` y parecidas) empiezan igual, pero están
/// marcadas.
fn es_programa<R: Read + Seek>(l: &mut Lector<R>, b: &[u8]) -> bool {
    Intel
        .u32(b, 60)
        .and_then(|i| l.pedir::<24>(i.into()))
        .is_some_and(|h| h.starts_with(b"PE\0\0") && h[23] & 0x20 == 0)
}

fn es_bmp(b: &[u8]) -> bool {
    b.starts_with(b"BM")
        && Intel.u32(b, 6) == Some(0)
        && matches!(
            Intel.u32(b, 14),
            Some(12 | 16 | 40 | 52 | 56 | 64 | 108 | 124)
        )
}

/// Un ícono: el primer dibujo empieza justo donde termina la lista de dibujos.
fn es_ico(b: &[u8]) -> bool {
    b.starts_with(b"\0\0\x01\0")
        && Intel.u16(b, 4).is_some_and(|n| {
            (1..=64).contains(&n) && Intel.u32(b, 18) == Some(6 + 16 * u32::from(n))
        })
}

/// Una letra TrueType: después de la marca, dos números que tienen que coincidir.
fn es_letra(b: &[u8]) -> bool {
    b.starts_with(b"\0\x01\0\0")
        && matches!(
            (Motorola.u16(b, 4), Motorola.u16(b, 6)),
            (Some(n @ 4..=64), Some(m)) if m == 16 << n.ilog2()
        )
}

/// Televisión grabada (MPEG-TS): la misma marca cada 188 bytes, o cada 192 en las cámaras de
/// video. Puede empezar en la mitad de un paquete.
fn es_ts(b: &[u8]) -> bool {
    [188, 192].iter().any(|&paso| {
        b.len() >= 5 * paso && (0..paso).any(|i| b[i..].iter().step_by(paso).all(|c| *c == 0x47))
    })
}

/// Las etiquetas de un MP3: después de `ID3`, versión y largo tienen que ser posibles.
fn es_id3(b: &[u8]) -> bool {
    matches!(b, [b'I', b'D', b'3', 2..=4, v, _, l @ ..]
        if *v < 0xFF && l.len() >= 4 && l[..4].iter().all(|c| *c < 0x80))
}

/// MP3 o AAC sin etiquetas: varios cuadros seguidos, cada uno donde termina el anterior.
fn son_cuadros_de_audio(b: &[u8]) -> bool {
    let mut resto = b;
    let mut seguidos = 0;
    while seguidos < 4 {
        // Todos tienen que ser del mismo tipo que el primero.
        if resto.get(1) != b.get(1) {
            return false;
        }
        let Some(sigue) = largo_de_cuadro(resto).and_then(|n| resto.get(n..)) else {
            return false;
        };
        resto = sigue;
        seguidos += 1;
    }
    true
}

/// Cuánto ocupa el cuadro de MP3 o de AAC con el que empieza `b`.
fn largo_de_cuadro(b: &[u8]) -> Option<usize> {
    let &[0xFF, tipo, datos, x, y, z, ..] = b else {
        return None;
    };
    if tipo & 0xF6 == 0xF0 {
        // AAC: el largo está escrito.
        let n = usize::from(x & 3) << 11 | usize::from(y) << 3 | usize::from(z >> 5);
        return (n > 7).then_some(n);
    }
    // MP3: se calcula con la calidad y la frecuencia.
    const MPEG1: [usize; 14] = [
        32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    const MPEG2: [usize; 14] = [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    let (tabla, muestras, divisor) = match tipo & 0xFE {
        0xFA => (MPEG1, 144, 1),
        0xF2 => (MPEG2, 72, 2),
        0xE2 => (MPEG2, 72, 4),
        _ => return None,
    };
    let kbps = tabla.get(usize::from(datos >> 4).checked_sub(1)?)?;
    let hz = [44_100, 48_000, 32_000].get(usize::from(datos >> 2 & 3))? / divisor;
    Some(muestras * kbps * 1000 / hz + usize::from(datos >> 1 & 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::categorias;
    use std::io::{Cursor, SeekFrom};

    fn de(ext: &str, b: &[u8]) -> Option<&'static str> {
        reconocer(&mut Lector::nuevo(Cursor::new(b), TOPE), ext)
    }

    /// `inicio` y ceros, como cualquier archivo que no es de texto.
    fn con(inicio: &[u8]) -> Vec<u8> {
        let mut b = inicio.to_vec();
        b.resize(1000, 0);
        b
    }

    fn poner(b: &mut [u8], en: usize, que: &[u8]) {
        b[en..en + que.len()].copy_from_slice(que);
    }

    /// Un `.zip` sin comprimir, con su índice.
    fn zip(contenido: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut b, mut indice) = (Vec::new(), Vec::new());
        for (nombre, datos) in contenido {
            let inicio = b.len() as u32;
            let mut comun = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            comun.extend((datos.len() as u32).to_le_bytes());
            comun.extend((datos.len() as u32).to_le_bytes());
            comun.extend((nombre.len() as u16).to_le_bytes());
            comun.extend([0, 0]);
            b.extend(b"PK\x03\x04");
            b.extend(&comun);
            b.extend(nombre.as_bytes());
            b.extend(*datos);
            indice.extend(b"PK\x01\x02\x14\0");
            indice.extend(&comun);
            indice.extend([0; 10]);
            indice.extend(inicio.to_le_bytes());
            indice.extend(nombre.as_bytes());
        }
        let inicio = b.len() as u32;
        b.extend(&indice);
        b.extend(b"PK\x05\x06\0\0\0\0");
        b.extend((contenido.len() as u16).to_le_bytes());
        b.extend((contenido.len() as u16).to_le_bytes());
        b.extend((indice.len() as u32).to_le_bytes());
        b.extend(inicio.to_le_bytes());
        b.extend([0, 0]);
        b
    }

    fn exe(caracteristicas: u16) -> Vec<u8> {
        let mut b = con(b"MZ");
        poner(&mut b, 60, &128u32.to_le_bytes());
        poner(&mut b, 128, b"PE\0\0");
        poner(&mut b, 150, &caracteristicas.to_le_bytes());
        b
    }

    fn bmp() -> Vec<u8> {
        let mut b = con(b"BM\xE8\x03\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0");
        b[30..].fill(200);
        b
    }

    /// Televisión grabada que empieza en la mitad de un paquete.
    fn ts(desfase: usize) -> Vec<u8> {
        (0..4000)
            .map(|i| {
                if (i + desfase).is_multiple_of(188) {
                    0x47
                } else {
                    0
                }
            })
            .collect()
    }

    /// Cuadros de MP3 de 128 kbps a 44.100 Hz.
    fn mp3(cuadros: usize) -> Vec<u8> {
        let mut uno = vec![0x55; 417];
        poner(&mut uno, 0, b"\xFF\xFB\x90\0");
        uno.repeat(cuadros)
    }

    fn utf16(t: &str) -> Vec<u8> {
        let mut b = vec![0xFF, 0xFE];
        b.extend(t.encode_utf16().flat_map(u16::to_le_bytes));
        b
    }

    #[test]
    fn sin_ayuda_del_nombre() {
        let mut dicom = con(b"");
        poner(&mut dicom, 128, b"DICM");
        let mut tar = con(b"carpeta/");
        poner(&mut tar, 257, b"ustar");
        let mut kindle = con(b"Un libro");
        poner(&mut kindle, 60, b"BOOKMOBI");
        let mut ico = con(b"\0\0\x01\0\x02\0");
        poner(&mut ico, 18, &38u32.to_le_bytes());
        let aac: Vec<u8> = [0xFF, 0xF1, 0x50, 0x80, 0x06, 0x40]
            .into_iter()
            .chain([7; 44])
            .cycle()
            .take(500)
            .collect();
        let casos: Vec<(&str, Vec<u8>)> = vec![
            (PDF, b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n\0".to_vec()),
            (PDF, b"\xEF\xBB\xBF\r\n\r\n%PDF-1.4 ...".to_vec()),
            (IMAGENES, con(b"\xFF\xD8\xFF\xE0\0\x10JFIF")),
            (IMAGENES, con(b"\x89PNG\r\n\x1A\n\0\0\0\x0DIHDR")),
            (IMAGENES, con(b"GIF89a\x01\0")),
            (IMAGENES, con(b"RIFF\x24\0\0\0WEBPVP8 ")),
            (IMAGENES, con(b"II*\0\x08\0\0\0")),
            (IMAGENES, con(b"\0\0\0\x18ftypheic\0\0\0\0")),
            (IMAGENES, con(b"\0\0\0\x1Cftypavif\0\0\0\0")),
            (IMAGENES, dicom),
            (IMAGENES, bmp()),
            (IMAGENES, ico),
            (
                IMAGENES,
                b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec(),
            ),
            (
                IMAGENES,
                b"<?xml version='1.0'?>\n<!-- x -->\n<svg width='1'/>".to_vec(),
            ),
            (DISENO, con(b"8BPS\0\x01")),
            (VIDEOS, con(b"\0\0\0\x20ftypisom\0\0\x02\0")),
            (VIDEOS, con(b"\0\0\0\x14ftypqt  ")),
            (VIDEOS, con(b"\0\0\0\x08wide\0\x12\x34\x56mdat")),
            (VIDEOS, con(b"\x1A\x45\xDF\xA3\x01\0")),
            (VIDEOS, con(b"RIFF\0\0\x01\0AVI LIST")),
            (VIDEOS, con(b"OggS\0\x02\0\0\x80theora")),
            (VIDEOS, ts(0)),
            (VIDEOS, ts(10)),
            (MUSICA, con(b"\0\0\0\x20ftypM4A \0\0\0\0")),
            (MUSICA, con(b"RIFF\0\0\x01\0WAVEfmt ")),
            (MUSICA, con(b"OggS\0\x02\0\0OpusHead")),
            (MUSICA, con(b"fLaC\0\0\0\x22")),
            (MUSICA, con(b"ID3\x04\0\0\0\x01\x2A\x7F")),
            (MUSICA, mp3(5)),
            (MUSICA, aac),
            (COMPRIMIDOS, con(b"7z\xBC\xAF\x27\x1C\0\x04")),
            (COMPRIMIDOS, con(b"Rar!\x1A\x07\x01\0")),
            (COMPRIMIDOS, b"\x1F\x8B\x08\x08abcd".to_vec()),
            (COMPRIMIDOS, tar),
            (COMPRIMIDOS, zip(&[])),
            (COMPRIMIDOS, zip(&[("fotos/a.jpg", b"x"), ("b.txt", b"")])),
            (DOCUMENTOS, con(OLE2)),
            (DOCUMENTOS, b"  <!DOCTYPE html><title>x".to_vec()),
            (DOCUMENTOS, b"<!-- guardada de... -->\n<HTML>".to_vec()),
            (
                DOCUMENTOS,
                b"<?xml version=\"1.0\"?><cfdi:Comprobante/>".to_vec(),
            ),
            (DOCUMENTOS, b"{\\rtf1\\ansi hola}".to_vec()),
            (DOCUMENTOS, utf16("<html><body>ma\u{f1}ana</body></html>")),
            (
                DOCUMENTOS,
                zip(&[
                    ("mimetype", b"application/vnd.oasis.opendocument.text"),
                    ("content.xml", b""),
                ]),
            ),
            (
                HOJAS,
                zip(&[(
                    "mimetype",
                    b"application/vnd.oasis.opendocument.spreadsheet",
                )]),
            ),
            (LIBROS, zip(&[("mimetype", b"application/epub+zip")])),
            (LIBROS, zip(&[("META-INF/container.xml", b"")])),
            (LIBROS, kindle),
            (
                PRESENTACIONES,
                zip(&[
                    ("[Content_Types].xml", b"<x/>"),
                    ("ppt/presentation.xml", b""),
                ]),
            ),
            (
                PROGRAMAS,
                zip(&[("AndroidManifest.xml", b""), ("classes.dex", b"")]),
            ),
            (
                PROGRAMAS,
                zip(&[("META-INF/", b""), ("META-INF/MANIFEST.MF", b"")]),
            ),
            (PROGRAMAS, exe(0x0102)),
            (DATOS, con(b"SQLite format 3\0")),
            (DATOS, con(b"\0\x01\0\0Standard Jet DB\0")),
            (FUENTES, con(b"\0\x01\0\0\0\x0C\0\x80")),
            (CORREO, b"BEGIN:VCARD\r\nVERSION:3.0".to_vec()),
            (CERTIFICADOS, b"-----BEGIN CERTIFICATE-----\nMII".to_vec()),
            (CODIGO, b"#!/bin/sh\necho hola".to_vec()),
        ];
        for (n, (esperada, b)) in casos.iter().enumerate() {
            let inicio = String::from_utf8_lossy(&b[..b.len().min(24)]);
            assert_eq!(de("", b), Some(*esperada), "caso {n}: {inicio:?}");
        }
    }

    #[test]
    fn lo_que_no_se_reconoce_queda_como_estaba() {
        let mut casi_bmp = bmp();
        casi_bmp[14] = 41;
        let mut casi_exe = exe(0x0102);
        casi_exe[128] = 0;
        let mut casi_mp3 = mp3(5);
        casi_mp3[417 * 2] = 0;
        let casos: Vec<Vec<u8>> = vec![
            vec![],
            b"x".to_vec(),
            b"BMW es un auto lindo".to_vec(),
            b"MZ nota de texto".to_vec(),
            b"ID3 como texto".to_vec(),
            b"PK no es un comprimido".to_vec(),
            b"a\xF1o y coraz\xF3n en ANSI".to_vec(),
            utf16("el a\u{f1}o pas\u{f3} \u{201c}r\u{e1}pido\u{201d}"),
            b"all: programa\n\tcc -o programa x.c".to_vec(),
            con(b"BM\x01\x02\x03\x04\x05\x06\x07\x08"),
            con(b"MZ"),
            con(b"ID3\xFF\xFF"),
            con(b"RIFF\0\0\0\0????"),
            con(b"\0\0\x01\0\xFF\xFF"),
            con(b""),
            vec![0xFF; 5000],
            casi_bmp,
            casi_exe,
            casi_mp3,
            exe(0x2102), // una .dll
        ];
        for b in casos {
            let inicio = String::from_utf8_lossy(&b[..b.len().min(24)]).into_owned();
            assert_eq!(de("", &b), None, "{inicio:?}");
            assert_eq!(de("xyz", &b), None, "{inicio:?}");
        }
        // Un XML con una extensión que no se conoce es de algún programa, no una factura.
        assert_eq!(de("resx", b"<?xml version='1.0'?><root/>"), None);
        assert_eq!(
            de(" p\u{e9}rez", b"<?xml version='1.0'?><root/>"),
            Some(DOCUMENTOS)
        );
        assert_eq!(
            de("2024", b"<?xml version='1.0'?><root/>"),
            Some(DOCUMENTOS)
        );
    }

    #[test]
    fn extensiones_que_comparten_dos_cosas() {
        let codigo = b"export const total = 3; // a\xC3\xB1o\n".repeat(400);
        for (ext, b, esperada) in [
            ("ts", codigo.as_slice(), Some(CODIGO)),
            ("ts", b"x", Some(CODIGO)),
            ("ts", &utf16("let x = 1;"), Some(CODIGO)),
            ("ts", &ts(0), Some(VIDEOS)),
            ("ts", &ts(10), Some(VIDEOS)),
            ("mts", &con(b"\0\0\0\0\x47"), Some(VIDEOS)),
            (
                "key",
                &zip(&[("Index/Document.iwa", b"")]),
                Some(PRESENTACIONES),
            ),
            ("key", b"\x30\x82\x05\x0D\x30\x57", Some(CERTIFICADOS)),
            ("key", b"\x30\x77\x02\x01\x01\x04", Some(CERTIFICADOS)),
            (
                "key",
                b"-----BEGIN PRIVATE KEY-----\nMII",
                Some(CERTIFICADOS),
            ),
            (
                "key",
                b"Bag Attributes\n  friendlyName: yo\n-----BEGIN PRIVATE KEY-----\n",
                Some(CERTIFICADOS),
            ),
            ("key", b"x", None),
            ("pub", &con(OLE2), Some(DOCUMENTOS)),
            ("pub", b"ssh-ed25519 AAAAC3 yo@casa", Some(CERTIFICADOS)),
            (
                "pub",
                b"---- BEGIN SSH2 PUBLIC KEY ----",
                Some(CERTIFICADOS),
            ),
            ("pub", b"x", None),
            ("sav", &con(b"$FL2@(#) SPSS DATA FILE"), Some(DATOS)),
            ("sav", &con(b"\x01\x02"), Some(JUEGOS)),
            (
                "cue",
                b"FILE \"a.flac\" WAVE\n TRACK 01 AUDIO",
                Some(MUSICA),
            ),
            ("cue", b"FILE \"a.bin\" BINARY\n TRACK 01 MODE1/2352", None),
            ("cue", b"FILE \"a.bin\" BINARY\nFILE \"b.wav\" WAVE", None),
            ("gpx", b"BCFZ\x01\x02\0\0", Some(MUSICA)),
            ("gpx", b"<?xml version='1.0'?><gpx>", None),
            ("aspx", b"%PDF-1.5\n\0", Some(PDF)),
            ("php", &con(b"\xFF\xD8\xFF\xE1"), Some(IMAGENES)),
            ("aspx", b"<html><body>Comprobante", Some(DOCUMENTOS)),
            ("php", b"<html><?php echo 1; ?>", None),
            ("aspx", b"<%@ Page Language=\"C#\" %><html>", None),
            ("php", b"<?php phpinfo();", None),
        ] {
            assert_eq!(de(ext, b), esperada, ".{ext}: {:?}", &b[..b.len().min(20)]);
        }
        assert!(es_ambigua("a.ts") && es_ambigua("firma.KEY") && es_ambigua("x.y.Pub"));
        assert!(!es_ambigua("ts") && !es_ambigua("a.txt") && !es_ambigua("a.ts.txt"));
    }

    #[test]
    fn un_docx_que_empieza_con_algo_grande() {
        // Algunos programas ponen primero una imagen: hay que buscar en el índice del final.
        let foto = vec![9u8; 300_000];
        let b = zip(&[
            ("word/media/foto.png", &foto),
            ("[Content_Types].xml", b""),
            ("word/document.xml", b""),
        ]);
        assert_eq!(de("", &b), Some(DOCUMENTOS));
        assert_eq!(de("", &b[..200_000]), Some(COMPRIMIDOS));
    }

    #[test]
    fn nombres_de_categorias_que_existen() {
        let firmas = FIRMAS.iter().map(|(_, _, c)| *c);
        let dentro = DENTRO_DE_UN_ZIP.iter().map(|(_, c)| *c);
        for c in firmas
            .chain(dentro)
            .chain([HOJAS, CODIGO, CERTIFICADOS, JUEGOS])
        {
            assert_eq!(categorias::por_nombre(c).map(|x| x.nombre), Some(c));
        }
        for a in AMBIGUAS {
            let c = categorias::categoria_de(&format!("x.{a}"));
            assert_ne!(
                c,
                categorias::OTROS,
                "{a}: tiene que estar también en la tabla"
            );
        }
    }

    #[test]
    fn archivos_danados() {
        // Cada muestra, cortada en todos lados y con bytes cambiados: nunca un pánico.
        let muestras = [
            zip(&[("mimetype", b"application/epub+zip"), ("a/b", b"xyz")]),
            zip(&[("word/a", b"12"), ("xl/workbook.xml", b"")]),
            exe(0x0102)[..200].to_vec(),
            bmp()[..64].to_vec(),
            ts(3)[..1200].to_vec(),
            mp3(5)[..1300].to_vec(),
            con(b"\0\0\0\x20ftypisom")[..40].to_vec(),
            con(b"\0\x01\0\0\0\x0C\0\x80")[..40].to_vec(),
            utf16("<html>"),
        ];
        let mut n = 0;
        for m in &muestras {
            for corte in 0..m.len() {
                de("", &m[..corte]);
                n += 1;
            }
            for i in 0..m.len().min(300) {
                for v in [0, 1, 0x7F, 0x80, 0xFF] {
                    let mut b = m.clone();
                    b[i] = v;
                    for ext in ["", "key", "aspx"] {
                        de(ext, &b);
                    }
                    n += 1;
                }
            }
        }
        assert!(n > 5000, "{n}");
    }

    /// Un archivo enorme que cuenta cuánto se lee de él.
    struct Contador {
        pos: u64,
        leido: usize,
        inicio: Vec<u8>,
    }
    impl Read for Contador {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            for (i, b) in buf.iter_mut().enumerate() {
                let p = usize::try_from(self.pos).unwrap() + i;
                // El final, por si buscan ahí el índice de un .zip.
                *b = *self.inicio.get(p).unwrap_or(&b"PK\x05\x06"[p % 4]);
            }
            self.pos += buf.len() as u64;
            self.leido += buf.len();
            Ok(buf.len())
        }
    }
    impl Seek for Contador {
        fn seek(&mut self, a: SeekFrom) -> std::io::Result<u64> {
            self.pos = match a {
                SeekFrom::Start(p) => p,
                SeekFrom::End(d) => (10u64 << 30).saturating_add_signed(d),
                SeekFrom::Current(d) => self.pos.saturating_add_signed(d),
            };
            Ok(self.pos)
        }
    }

    #[test]
    fn lee_poco_aunque_pese_mucho() {
        for inicio in [&b"PK\x03\x04"[..], b"MZ", b"\0\0", b"%PDF-", b"OggS"] {
            let mut inicio = con(inicio);
            poner(&mut inicio, 60, &0x7000_0000u32.to_le_bytes());
            let mut c = Contador {
                pos: 0,
                leido: 0,
                inicio,
            };
            reconocer(&mut Lector::nuevo(&mut c, TOPE), "");
            assert!((1..=TOPE).contains(&c.leido), "{}", c.leido);
        }
    }
}
