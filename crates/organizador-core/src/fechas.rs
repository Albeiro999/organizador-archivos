//! De qué fecha es un archivo.
//!
//! La fecha de modificación de una foto suele ser la del día en que se copió o se
//! recibió, no la del día en que se sacó. Para ordenar por fecha sirve la segunda, que
//! está dentro de la foto (EXIF) o, muchas veces, en el nombre.

use std::io::{BufReader, Cursor, Read, Seek};
use std::path::Path;
use std::time::SystemTime;

use chrono::{DateTime, Datelike, Local, NaiveDate};
use organizador_sistema::archivos::ultimo_cambio;

use crate::lector::{Lector, Orden, Orden::Intel, Orden::Motorola};

/// Cuánto se lee de un archivo buscando su fecha, como mucho.
const TOPE: usize = 256 * 1024;

/// Cuántas partes de un archivo se recorren buscando la que tiene la fecha, como mucho.
const PASOS: usize = 64;

/// De dónde salió la fecha.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fuente {
    /// La guardó la cámara dentro del archivo.
    Camara,
    /// Está en el nombre (`IMG-20240315-WA0001.jpg`).
    Nombre,
    /// Última modificación del archivo.
    Modificacion,
    /// Cuándo llegó a esta computadora: la de modificación no servía.
    Creacion,
    /// La última vez que cambió algo de él en este disco: las otras no servían.
    Cambio,
}

/// De qué día es un archivo, y de dónde salió.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fecha {
    /// Día, en hora local.
    pub dia: NaiveDate,
    /// De dónde salió.
    pub fuente: Fuente,
}

/// La fecha con la que se ordena un archivo.
///
/// Con `real`, para imágenes y videos se prefiere la fecha de la cámara y después la del
/// nombre. `leer` indica si se puede abrir el archivo (no, si está solo en la nube).
/// `None` si no hay ninguna que se pueda creer.
pub fn fecha_para_ordenar(
    ruta: &Path,
    nombre: &str,
    categoria: &str,
    mtime: SystemTime,
    real: bool,
    leer: bool,
) -> Option<Fecha> {
    let de = |fuente| move |dia| Fecha { dia, fuente };
    if real && matches!(categoria, "Imágenes" | "Videos") {
        let camara = if leer { de_camara(ruta) } else { None };
        let mejor = camara
            .map(de(Fuente::Camara))
            .or_else(|| del_nombre(nombre).map(de(Fuente::Nombre)));
        if mejor.is_some() {
            return mejor;
        }
    }
    let creible = |t| local(t).filter(|f| posible(*f));
    // Las dos últimas no abren el archivo: alcanza con preguntarle al sistema, y casi nunca
    // hace falta.
    creible(mtime)
        .map(de(Fuente::Modificacion))
        .or_else(|| {
            let creado = std::fs::symlink_metadata(ruta).and_then(|m| m.created());
            creible(creado.ok()?).map(de(Fuente::Creacion))
        })
        .or_else(|| creible(ultimo_cambio(ruta).ok()?).map(de(Fuente::Cambio)))
}

/// Si el archivo puede ser de ese día. Lo que sale de un `.zip` que no guardó las fechas queda
/// con la de 1980, donde empieza su calendario, y lo que se copió de un equipo con la hora mal
/// puede ser del futuro.
fn posible(f: NaiveDate) -> bool {
    let manana = Local::now().date_naive().succ_opt();
    let principio = NaiveDate::from_ymd_opt(1980, 1, 1);
    principio.is_some_and(|p| f > p) && manana.is_some_and(|m| f <= m)
}

/// Convierte a hora local sin entrar en pánico ante fechas que no se pueden representar.
fn local(t: SystemTime) -> Option<NaiveDate> {
    let ms = crate::nucleo::a_milisegundos(t);
    DateTime::from_timestamp_millis(ms)
        // Al borde del calendario, la diferencia horaria se saldría de él.
        .filter(|u| u.year().abs() < 200_000)
        .map(|u| u.with_timezone(&Local).date_naive())
}

/// Fecha que guardó la cámara adentro de una foto o de un video. Lee unos pocos KB, pese lo
/// que pese el archivo. `None` si no tiene, si está dañado o si la fecha no es creíble.
pub fn de_camara(ruta: &Path) -> Option<NaiveDate> {
    guardada(Lector::abrir(ruta, TOPE).ok()?)
}

fn guardada<R: Read + Seek>(mut l: Lector<R>) -> Option<NaiveDate> {
    let l = &mut l;
    let c: [u8; 16] = l.pedir(0)?;
    match &c {
        [0xFF, 0xD8, ..] => de_jpeg(l, 0),
        // También son así las fotos sin revelar de casi todas las cámaras.
        [b'I', b'I', ..] | [b'M', b'M', ..] => de_tiff(l, 0),
        b"FUJIFILMCCD-RAW " => {
            let muestra = Motorola.u32(&l.pedir::<4>(84)?, 0)?;
            de_jpeg(l, muestra.into())
        }
        [0x89, b'P', b'N', b'G', ..] => de_png(l),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => de_webp(l),
        [_, _, _, _, b'f', b't', b'y', b'p', marca @ ..] => match &marca[..4] {
            b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" | b"mif1" | b"msf1"
            | b"avif" | b"avis" => de_heic(l),
            b"crx " => de_cr3(l),
            _ => de_video(l),
        },
        _ => de_video(l), // los MOV viejos no dicen qué son
    }
}

/// Un JPEG es una lista de bloques; el de la cámara va antes que la imagen.
fn de_jpeg<R: Read + Seek>(l: &mut Lector<R>, inicio: u64) -> Option<NaiveDate> {
    let mut p = inicio + 2;
    for _ in 0..PASOS {
        let [0xFF, bloque, a, b] = l.pedir(p)? else {
            return None;
        };
        match bloque {
            0xFF => {
                p += 1; // relleno
                continue;
            }
            0xD9 | 0xDA => return None, // empieza la imagen
            0xE1 if &l.pedir::<6>(p + 4)? == b"Exif\0\0" => {
                if let Some(f) = de_tiff(l, p + 10) {
                    return Some(f);
                }
            }
            _ => {}
        }
        p += 2 + u64::from(u16::from_be_bytes([a, b]));
    }
    None
}

fn de_png<R: Read + Seek>(l: &mut Lector<R>) -> Option<NaiveDate> {
    let mut p = 8;
    for _ in 0..PASOS {
        let c: [u8; 8] = l.pedir(p)?;
        match &c[4..] {
            b"eXIf" => return de_tiff(l, p + 8),
            b"IDAT" | b"IEND" => return None,
            _ => p += 12 + u64::from(Motorola.u32(&c, 0)?),
        }
    }
    None
}

fn de_webp<R: Read + Seek>(l: &mut Lector<R>) -> Option<NaiveDate> {
    let mut p = 12;
    for _ in 0..PASOS {
        let c: [u8; 8] = l.pedir(p)?;
        if &c[..4] == b"EXIF" {
            // Algunos programas le dejan el encabezado que llevaba en el JPEG.
            let de_mas = &l.pedir::<6>(p + 8)? == b"Exif\0\0";
            return de_tiff(l, p + 8 + if de_mas { 6 } else { 0 });
        }
        let largo = u64::from(Intel.u32(&c, 4)?);
        p += 8 + largo + largo % 2;
    }
    None
}

/// En un HEIC los datos de la cámara están en cualquier parte y hay que seguir un índice: de
/// eso se ocupa la biblioteca. Para los demás formatos no conviene, porque lee el archivo
/// entero, y una foto sin revelar puede pesar 100 MB.
fn de_heic<R: Read + Seek>(l: &mut Lector<R>) -> Option<NaiveDate> {
    let mut r = BufReader::with_capacity(4096, l.entero());
    r.rewind().ok()?;
    let datos = exif::Reader::new()
        .continue_on_error(true)
        .read_from_container(&mut r)
        .or_else(|e| e.distill_partial_result(|_| {}))
        .ok()?;
    de_tiff(&mut Lector::nuevo(Cursor::new(datos.buf()), TOPE), 0)
}

/// Las Canon nuevas guardan lo de la cámara en una caja propia.
fn de_cr3<R: Read + Seek>(l: &mut Lector<R>) -> Option<NaiveDate> {
    let fin = l.largo()?;
    let (a, b) = caja(l, 0, fin, b"moov")?;
    let (a, b) = caja(l, a, b, b"uuid")?;
    let (a, _) = caja(l, a + 16, b, b"CMT2")?;
    de_tiff(l, a)
}

/// Fecha de un bloque con forma de TIFF: así se guardan los datos de la cámara en todos los
/// formatos. Sus posiciones se cuentan desde `base`, donde empieza.
///
/// Se prefiere el momento en que se sacó la foto; si no está, el momento en que se
/// digitalizó y, por último, el de la última edición.
fn de_tiff<R: Read + Seek>(l: &mut Lector<R>, base: u64) -> Option<NaiveDate> {
    const DATOS_DE_LA_CAMARA: u16 = 0x8769;
    const SACADA: u16 = 0x9003;
    const DIGITALIZADA: u16 = 0x9004;
    const EDITADA: u16 = 0x0132;

    let c: [u8; 8] = l.pedir(base)?;
    let orden = match &c[..2] {
        b"II" => Intel,
        b"MM" => Motorola,
        _ => return None,
    };
    let principal = Some(base + u64::from(orden.u32(&c, 4)?));
    let camara = etiqueta(l, orden, principal?, DATOS_DE_LA_CAMARA).map(|d| base + u64::from(d));
    [
        (camara, SACADA),
        (principal, SACADA),
        (camara, DIGITALIZADA),
        (principal, DIGITALIZADA),
        (principal, EDITADA),
    ]
    .into_iter()
    .find_map(|(directorio, cual)| {
        let donde = etiqueta(l, orden, directorio?, cual)?;
        escrita(l.hasta(base + u64::from(donde), 10))
    })
}

/// Valor de una etiqueta en un directorio de un TIFF.
fn etiqueta<R: Read + Seek>(
    l: &mut Lector<R>,
    orden: Orden,
    directorio: u64,
    cual: u16,
) -> Option<u32> {
    let cuantas = orden.u16(&l.pedir::<2>(directorio)?, 0)?;
    for i in 0..u64::from(cuantas.min(512)) {
        let c: [u8; 12] = l.pedir(directorio + 2 + 12 * i)?;
        if orden.u16(&c, 0)? == cual {
            return orden.u32(&c, 8);
        }
    }
    None
}

/// `2024:03:15`, como la escriben las cámaras. Algunas ponen un espacio en lugar del cero.
fn escrita(b: &[u8]) -> Option<NaiveDate> {
    let num = |t: &[u8]| {
        t.iter().try_fold(0, |a, c| match c {
            b'0'..=b'9' => Some(a * 10 + u32::from(c - b'0')),
            b' ' => Some(a * 10),
            _ => None,
        })
    };
    let &[a, b, c, d, s1, m1, m2, s2, d1, d2] = b else {
        return None;
    };
    if s1 != s2 || !s1.is_ascii_punctuation() {
        return None;
    }
    NaiveDate::from_ymd_opt(
        i32::try_from(num(&[a, b, c, d])?).ok()?,
        num(&[m1, m2])?,
        num(&[d1, d2])?,
    )
    .filter(|f| f.year() >= 1900 && creible(*f))
}

/// Las cámaras sin la hora puesta anotan el primer día de su calendario, y las que la tienen
/// mal, a veces, uno del futuro.
fn creible(f: NaiveDate) -> bool {
    let primer_dia = matches!(f.year(), 1904 | 1970 | 1980) && f.ordinal() == 1;
    let manana = Local::now().date_naive().succ_opt();
    !primer_dia && manana.is_some_and(|m| f <= m)
}

/// Fecha de un MP4, un MOV o un 3GP: está en su encabezado, que puede ir al final.
fn de_video<R: Read + Seek>(l: &mut Lector<R>) -> Option<NaiveDate> {
    /// Segundos entre 1904, de donde cuentan estos archivos, y 1970.
    const DE_1904_A_1970: u64 = 2_082_844_800;

    let fin = l.largo()?;
    let (a, b) = caja(l, 0, fin, b"moov")?;
    let (a, _) = caja(l, a, b, b"mvhd")?;
    let c: [u8; 12] = l.pedir(a)?;
    let segundos = match c[0] {
        0 => Motorola.u32(&c, 4)?.into(),
        1 => u64::from_be_bytes(*c.last_chunk()?),
        _ => return None,
    };
    // Algunos programas cuentan desde 1970 igual. Un cero quiere decir que no hay fecha.
    let desde_1970 = segundos.checked_sub(DE_1904_A_1970).unwrap_or(segundos);
    let utc = DateTime::from_timestamp(u32::try_from(desde_1970).ok()?.into(), 0)?;
    Some(utc.with_timezone(&Local).date_naive()).filter(|f| f.year() >= 1990 && creible(*f))
}

/// Busca una «caja» entre `desde` y `hasta`, y devuelve dónde empieza y dónde termina lo que
/// tiene adentro. Los MP4 son eso: cajas con tamaño, nombre y contenido.
fn caja<R: Read + Seek>(
    l: &mut Lector<R>,
    desde: u64,
    hasta: u64,
    nombre: &[u8; 4],
) -> Option<(u64, u64)> {
    let mut p = desde;
    for _ in 0..PASOS {
        let c: [u8; 8] = l.pedir(p)?;
        let (adentro, fin) = match Motorola.u32(&c, 0)? {
            0 => (p + 8, hasta), // ocupa todo lo que queda
            1 => {
                let largo = u64::from_be_bytes(l.pedir(p + 8)?);
                (p + 16, p.checked_add(largo)?)
            }
            largo => (p + 8, p + u64::from(largo)),
        };
        if fin < adentro {
            return None;
        }
        if &c[4..] == nombre {
            return Some((adentro, fin.min(hasta)));
        }
        if fin >= hasta {
            return None;
        }
        p = fin;
    }
    None
}

/// Fecha escrita en el nombre: `IMG_20240315_101112`, `WhatsApp Image 2024-03-15 at…`.
pub fn del_nombre(nombre: &str) -> Option<NaiveDate> {
    let b = nombre.as_bytes();
    let num = |t: &[u8]| -> Option<u32> {
        t.iter()
            .all(u8::is_ascii_digit)
            .then(|| t.iter().fold(0, |a, d| a * 10 + u32::from(d - b'0')))
    };
    let maximo = Local::now().date_naive().succ_opt()?;
    for i in 0..b.len() {
        if i > 0 && b[i - 1].is_ascii_digit() {
            continue;
        }
        for sep in [0usize, 1] {
            let largo = 8 + 2 * sep;
            let Some(t) = b.get(i..i + largo) else {
                continue;
            };
            if b.get(i + largo).is_some_and(u8::is_ascii_digit) {
                continue;
            }
            if sep == 1 && !(t[4] == t[7] && matches!(t[4], b'-' | b'_' | b'.')) {
                continue;
            }
            let (Some(a), Some(m), Some(d)) = (
                num(&t[0..4]),
                num(&t[4 + sep..6 + sep]),
                num(&t[6 + 2 * sep..8 + 2 * sep]),
            ) else {
                continue;
            };
            if a < 1990 {
                continue;
            }
            if let Some(f) = NaiveDate::from_ymd_opt(a as i32, m, d).filter(|f| *f <= maximo) {
                return Some(f);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lector::Enorme;
    use chrono::TimeZone;

    const SACADA: u16 = 0x9003;
    const DIGITALIZADA: u16 = 0x9004;
    const EDITADA: u16 = 0x0132;

    fn fecha(anio: i32, mes: u32, dia: u32, fuente: Fuente) -> Fecha {
        let dia = NaiveDate::from_ymd_opt(anio, mes, dia).unwrap();
        Fecha { dia, fuente }
    }

    fn de(b: &[u8]) -> Option<(i32, u32, u32)> {
        guardada(Lector::nuevo(Cursor::new(b), TOPE)).map(|f| (f.year(), f.month(), f.day()))
    }

    /// Los datos de la cámara: un directorio principal que lleva al de la cámara.
    fn tiff(orden: Orden, principal: &[(u16, &str)], camara: &[(u16, &str)]) -> Vec<u8> {
        let n16 = |n: u16| match orden {
            Intel => n.to_le_bytes(),
            Motorola => n.to_be_bytes(),
        };
        let n32 = |n: usize| match orden {
            Intel => (n as u32).to_le_bytes(),
            Motorola => (n as u32).to_be_bytes(),
        };
        let mut b = match orden {
            Intel => b"II*\0".to_vec(),
            Motorola => b"MM\0*".to_vec(),
        };
        b.extend(n32(8));
        let segundo = 8 + 2 + 12 * (principal.len() + 1) + 4;
        let mut textos = segundo + 2 + 12 * camara.len() + 4;
        let mut cola = Vec::new();
        for (campos, extra) in [(principal, 1), (camara, 0)] {
            b.extend(n16((campos.len() + extra) as u16));
            for (cual, texto) in campos {
                b.extend(n16(*cual));
                b.extend(n16(2));
                b.extend(n32(texto.len() + 1));
                b.extend(n32(textos));
                cola.extend(texto.bytes().chain([0]));
                textos += texto.len() + 1;
            }
            if extra == 1 {
                b.extend(n16(0x8769));
                b.extend(n16(4));
                b.extend(n32(1));
                b.extend(n32(segundo));
            }
            b.extend(n32(0));
        }
        b.extend(cola);
        b
    }

    fn sacada(f: &str) -> Vec<u8> {
        tiff(
            Motorola,
            &[(EDITADA, "2025:01:01 00:00:00")],
            &[(SACADA, f)],
        )
    }

    fn jpeg(datos: &[u8]) -> Vec<u8> {
        let mut b = b"\xFF\xD8\xFF\xE0\0\x10JFIF\0\x01\x01\0\0\x01\0\x01\0\0\xFF".to_vec();
        for (inicio, que) in [
            (&b"http://ns.adobe.com/xap/1.0/\0"[..], &b"<x/>"[..]),
            (b"Exif\0\0", datos),
        ] {
            b.extend(b"\xFF\xE1");
            b.extend(((inicio.len() + que.len() + 2) as u16).to_be_bytes());
            b.extend(inicio);
            b.extend(que);
        }
        b.extend(b"\xFF\xDA\0\x02imagen\xFF\xD9");
        b
    }

    fn png(datos: &[u8]) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1A\n".to_vec();
        for (nombre, que) in [
            (b"IHDR", &[0; 13][..]),
            (b"eXIf", datos),
            (b"IDAT", b"x"),
            (b"IEND", b""),
        ] {
            b.extend((que.len() as u32).to_be_bytes());
            b.extend(nombre);
            b.extend(que);
            b.extend([0; 4]);
        }
        b
    }

    fn webp(datos: &[u8]) -> Vec<u8> {
        let mut b = b"RIFF\0\0\0\0WEBP".to_vec();
        for (nombre, que) in [
            (b"VP8X", &[0; 10][..]),
            (b"VP8 ", b"impar"),
            (b"EXIF", datos),
        ] {
            b.extend(nombre);
            b.extend((que.len() as u32).to_le_bytes());
            b.extend(que);
            b.resize(b.len() + que.len() % 2, 0);
        }
        b
    }

    fn raf(datos: &[u8]) -> Vec<u8> {
        let mut b = b"FUJIFILMCCD-RAW ".to_vec();
        b.resize(84, 0);
        b.extend(148u32.to_be_bytes());
        b.resize(148, 0);
        b.extend(jpeg(datos));
        b
    }

    fn una_caja(nombre: &[u8; 4], partes: &[&[u8]]) -> Vec<u8> {
        let adentro = partes.concat();
        let mut b = (adentro.len() as u32 + 8).to_be_bytes().to_vec();
        b.extend(nombre);
        b.extend(adentro);
        b
    }

    fn cr3(datos: &[u8]) -> Vec<u8> {
        let canon = una_caja(
            b"uuid",
            &[
                &[7; 16],
                &una_caja(b"CNCV", &[b"x"]),
                &una_caja(b"CMT1", &[b""]),
                &una_caja(b"CMT2", &[datos]),
            ],
        );
        [
            una_caja(b"ftyp", &[b"crx \0\0\0\x01crx isom"]),
            una_caja(b"moov", &[&canon]),
        ]
        .concat()
    }

    fn heic(datos: &[u8]) -> Vec<u8> {
        let ftyp = una_caja(b"ftyp", &[b"heic\0\0\0\0mif1heic"]);
        let item = una_caja(b"infe", &[b"\x02\0\0\0\0\x31\0\0Exif\0"]);
        let iinf = una_caja(b"iinf", &[b"\0\0\0\0\0\x01", &item]);
        let meta = |donde: u32| {
            let largo = datos.len() as u32 + 10;
            let iloc = una_caja(
                b"iloc",
                &[
                    b"\x01\0\0\0\x44\0\0\x01\0\x31\0\0\0\0\0\x01",
                    &donde.to_be_bytes(),
                    &largo.to_be_bytes(),
                ],
            );
            una_caja(b"meta", &[&[0; 4], &iinf, &iloc])
        };
        let donde = (ftyp.len() + meta(0).len() + 8) as u32;
        let mdat = una_caja(b"mdat", &[b"\0\0\0\x06Exif\0\0", datos]);
        [ftyp, meta(donde), mdat].concat()
    }

    /// Segundos desde 1904.
    fn desde_1904(anio: i32, mes: u32, dia: u32) -> u64 {
        let f = NaiveDate::from_ymd_opt(anio, mes, dia).unwrap();
        let t = f.and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp();
        (t + 2_082_844_800) as u64
    }

    fn mvhd(segundos: u64) -> Vec<u8> {
        match u32::try_from(segundos) {
            Ok(s) => una_caja(b"mvhd", &[&[0; 4], &s.to_be_bytes(), &[0; 92]]),
            Err(_) => una_caja(
                b"mvhd",
                &[&[1, 0, 0, 0], &segundos.to_be_bytes(), &[0; 100]],
            ),
        }
    }

    fn mp4(segundos: u64) -> Vec<u8> {
        [
            una_caja(b"ftyp", &[b"isom\0\0\x02\0isommp41"]),
            una_caja(b"free", &[]),
            una_caja(b"mdat", &[&[9; 500]]),
            una_caja(b"moov", &[&una_caja(b"udta", &[b"x"]), &mvhd(segundos)]),
        ]
        .concat()
    }

    #[test]
    fn cada_formato_de_foto() {
        let t = sacada("2019:07:14 10:20:30");
        for (n, b) in [
            ("jpeg", jpeg(&t)),
            ("tiff", t.clone()),
            (
                "tiff intel",
                tiff(Intel, &[], &[(SACADA, "2019:07:14 10:20:30")]),
            ),
            ("png", png(&t)),
            ("webp", webp(&t)),
            (
                "webp con encabezado",
                webp(&[b"Exif\0\0", t.as_slice()].concat()),
            ),
            ("raf", raf(&t)),
            (
                "cr3",
                cr3(&tiff(Intel, &[(SACADA, "2019:07:14 10:20:30")], &[])),
            ),
            ("heic", heic(&t)),
        ] {
            assert_eq!(de(&b), Some((2019, 7, 14)), "{n}");
        }
        // Las de Olympus y Panasonic son iguales, con otra marca.
        for marca in [&b"IIRO"[..], b"IIU\0"] {
            let mut b = tiff(Intel, &[], &[(SACADA, "2019:07:14 10:20:30")]);
            b[..4].copy_from_slice(marca);
            assert_eq!(de(&b), Some((2019, 7, 14)));
        }
        for sin_datos in [
            &b""[..],
            b"\xFF\xD8",
            b"\xFF\xD8\xFF\xDA\0\x02xxxxxxxxxxxxx",
            b"GIF89a 1234567890",
            b"una nota cualquiera de texto",
        ] {
            assert_eq!(de(sin_datos), None);
        }
    }

    #[test]
    fn que_fecha_se_prefiere() {
        let f = |principal: &[(u16, &str)], camara: &[(u16, &str)]| {
            de(&jpeg(&tiff(Intel, principal, camara)))
        };
        let (a, b, c) = ("2011:01:01 1", "2012:02:02 2", "2013:03:03 3");
        assert_eq!(
            f(&[(EDITADA, c)], &[(DIGITALIZADA, b), (SACADA, a)]),
            Some((2011, 1, 1))
        );
        assert_eq!(f(&[(EDITADA, c)], &[(DIGITALIZADA, b)]), Some((2012, 2, 2)));
        assert_eq!(f(&[(EDITADA, c)], &[]), Some((2013, 3, 3)));
        assert_eq!(f(&[(0x010F, "Nikon")], &[(0x9000, "0230")]), None);
        // Si una no sirve, vale la que sigue.
        for mala in [
            "0000:00:00 00:00:00",
            "    :  :     :  :  ",
            "2024:13:45 00:00:00",
            "2999:01:01 00:00:00",
            "1970:01:01 00:00:00",
            "1980:01:01 00:00:00",
            "20240315 101112    ",
            "2024:03",
            "",
            "sin fecha, perdón",
        ] {
            assert_eq!(
                f(&[(EDITADA, c)], &[(SACADA, mala)]),
                Some((2013, 3, 3)),
                "{mala:?}"
            );
            assert_eq!(f(&[], &[(SACADA, mala)]), None, "{mala:?}");
        }
        // Las cámaras viejas dejan un espacio en lugar del cero, y las fotos de papel que se
        // pasaron por el escáner son de antes.
        assert_eq!(
            f(&[], &[(SACADA, "2004: 3: 7 10:00:00")]),
            Some((2004, 3, 7))
        );
        assert_eq!(
            f(&[], &[(SACADA, "1965-12-24 00:00:00")]),
            Some((1965, 12, 24))
        );
    }

    #[test]
    fn videos() {
        assert_eq!(de(&mp4(desde_1904(2021, 5, 9))), Some((2021, 5, 9)));
        // Con números de 64 bits, y con programas que cuentan desde 1970.
        let grande = [
            una_caja(b"wide", &[]),
            una_caja(
                b"moov",
                &[&una_caja(
                    b"mvhd",
                    &[
                        &[1, 0, 0, 0],
                        &desde_1904(2021, 5, 9).to_be_bytes(),
                        &[0; 100],
                    ],
                )],
            ),
        ]
        .concat();
        assert_eq!(de(&grande), Some((2021, 5, 9)));
        assert_eq!(
            de(&mp4(desde_1904(2021, 5, 9) - 2_082_844_800)),
            Some((2021, 5, 9))
        );
        for mala in [
            0,
            1,
            2_082_844_800,
            desde_1904(2039, 1, 1),
            u64::MAX,
            u64::MAX / 2,
            1 << 33,
        ] {
            assert_eq!(de(&mp4(mala)), None, "{mala}");
        }
    }

    #[test]
    fn un_video_de_diez_gigas() {
        const LARGO: u64 = 10 << 30;
        let mut inicio = una_caja(b"ftyp", &[b"mp42\0\0\0\0"]);
        let fin = una_caja(b"moov", &[&mvhd(desde_1904(2022, 11, 20))]);
        let imagenes = LARGO - inicio.len() as u64 - fin.len() as u64;
        inicio.extend(1u32.to_be_bytes());
        inicio.extend(b"mdat");
        inicio.extend(imagenes.to_be_bytes());
        let mut a = Enorme::nuevo(LARGO, vec![(0, inicio), (LARGO - fin.len() as u64, fin)]);
        let f = guardada(Lector::nuevo(&mut a, TOPE));
        assert_eq!(f, NaiveDate::from_ymd_opt(2022, 11, 20));
        assert!(a.leido < 10_000, "leyó {}", a.leido);

        // Partes diminutas que no terminan nunca, y tamaños de mentira.
        for repetido in [
            &b"\0\0\0\x08free"[..],
            b"\0\0\0\0",
            b"\xFF\xE1\0\x02",
            b"\xFF",
        ] {
            for marca in [
                &b"\0\0\0\x08ftypisom"[..],
                b"\xFF\xD8",
                b"\0\0\0\x10ftypheic\0\0\0\0",
            ] {
                let b = [marca, &repetido.repeat(100_000)].concat();
                let mut a = Enorme::nuevo(LARGO, vec![(0, b)]);
                assert_eq!(guardada(Lector::nuevo(&mut a, TOPE)), None);
                assert!(a.leido <= TOPE, "leyó {}", a.leido);
            }
        }
    }

    #[test]
    fn archivos_danados() {
        let t = sacada("2019:07:14 10:20:30");
        let muestras = [
            jpeg(&t),
            t.clone(),
            png(&t),
            webp(&t),
            raf(&t),
            cr3(&t),
            heic(&t),
            mp4(desde_1904(2021, 5, 9)),
        ];
        // Pseudoazar fijo, para que una falla se pueda repetir.
        let mut azar = 12_345u32;
        let mut tirar = |hasta: usize| {
            azar = azar.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (azar >> 8) as usize % hasta
        };
        let mut n = 0;
        for m in &muestras {
            for corte in 0..m.len() {
                de(&m[..corte]);
            }
            for i in 0..m.len() {
                for v in [0, 1, 0x7F, 0xFF] {
                    let mut b = m.clone();
                    b[i] = v;
                    de(&b);
                }
            }
            for _ in 0..500 {
                let mut b = m.clone();
                for _ in 0..=tirar(8) {
                    let i = tirar(b.len());
                    b[i] = tirar(256) as u8;
                }
                de(&b);
            }
            n += m.len() * 5 + 500;
        }
        assert!(n > 10_000, "{n}");
    }

    #[test]
    fn la_de_la_camara_gana() {
        let d = tempfile::tempdir().unwrap();
        let ruta = d.path().join("IMG-20200115-WA1.jpg");
        std::fs::write(&ruta, jpeg(&sacada("2019:07:14 10:20:30"))).unwrap();
        let t = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        let f = |ruta: &Path, leer| {
            fecha_para_ordenar(ruta, "IMG-20200115-WA1.jpg", "Imágenes", t, true, leer).unwrap()
        };
        assert_eq!(f(&ruta, true), fecha(2019, 7, 14, Fuente::Camara));
        assert_eq!(f(&ruta, false), fecha(2020, 1, 15, Fuente::Nombre));
        assert_eq!(
            f(&d.path().join("no está"), true),
            fecha(2020, 1, 15, Fuente::Nombre)
        );
    }

    #[test]
    fn fechas_en_el_nombre() {
        let f = |n: &str| del_nombre(n).map(|d| (d.year(), d.month(), d.day()));
        assert_eq!(f("IMG-20240315-WA0001.jpg"), Some((2024, 3, 15)));
        assert_eq!(f("IMG_20240315_101112.jpg"), Some((2024, 3, 15)));
        assert_eq!(f("PXL_20230102_101112345.jpg"), Some((2023, 1, 2)));
        assert_eq!(
            f("WhatsApp Image 2024-03-15 at 10.11.12.jpeg"),
            Some((2024, 3, 15))
        );
        assert_eq!(
            f("Captura de pantalla 2025-12-01 101112.png"),
            Some((2025, 12, 1))
        );
        assert_eq!(f("2024.03.15 asado.jpg"), Some((2024, 3, 15)));
        for no in [
            "foto.jpg",
            "DSC_0001.jpg",
            "123456789012.jpg",
            "20241345.jpg",
            "factura 00012345678.pdf",
            "19000101.jpg",
            "29991231.jpg",
            "2024-03_15.jpg",
        ] {
            assert_eq!(f(no), None, "{no}");
        }
    }

    #[test]
    fn solo_fotos_y_videos_usan_el_nombre() {
        let t = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        let f = |cat, real| {
            fecha_para_ordenar(Path::new("x"), "IMG-20200115-WA1.jpg", cat, t, real, false).unwrap()
        };
        assert_eq!(f("Imágenes", true), fecha(2020, 1, 15, Fuente::Nombre));
        assert_eq!(f("Imágenes", false).dia.year(), 2023);
        assert_eq!(f("PDF", true).fuente, Fuente::Modificacion);
    }

    #[test]
    fn fechas_de_modificacion_que_no_se_pueden_creer() {
        let d = tempfile::tempdir().unwrap();
        let ruta = d.path().join("a.pdf");
        std::fs::write(&ruta, "x").unwrap();
        let creado = std::fs::metadata(&ruta).unwrap().created().ok();
        let hoy = Local::now().date_naive();
        // No todos los sistemas de archivos guardan la de creación; la del último cambio sí.
        let fuente = if creado.is_some() {
            Fuente::Creacion
        } else {
            Fuente::Cambio
        };
        let dia = |a, m, d| {
            let t = Local.with_ymd_and_hms(a, m, d, 12, 0, 0).unwrap();
            SystemTime::from(t)
        };
        let f = |ruta: &Path, t| fecha_para_ordenar(ruta, "a.pdf", "PDF", t, true, true);
        let no_esta = d.path().join("no está");
        for t in [
            dia(1980, 1, 1),
            dia(1975, 6, 1),
            dia(1601, 1, 1),
            dia(hoy.year() + 1, 6, 1),
            SystemTime::UNIX_EPOCH,
        ] {
            assert_eq!(f(&no_esta, t), None);
            assert_eq!(f(&ruta, t), Some(Fecha { dia: hoy, fuente }));
            // Si está en el nombre de una foto, vale la del nombre.
            let foto = fecha_para_ordenar(&ruta, "IMG-20200115.jpg", "Imágenes", t, true, true);
            assert_eq!(foto, Some(fecha(2020, 1, 15, Fuente::Nombre)));
        }
        for t in [dia(1980, 1, 2), dia(1998, 5, 3), SystemTime::now()] {
            assert_eq!(f(&no_esta, t).unwrap().fuente, Fuente::Modificacion);
        }
    }
}
