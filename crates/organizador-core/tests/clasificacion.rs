//! Que cada archivo termine en la carpeta que elegiría una persona, con archivos como los de
//! verdad: por lo que tienen adentro, por cuándo se sacó la foto y con quién van.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use chrono::{Datelike, Local};
use common::*;
#[cfg(windows)]
use organizador_core::nucleo::MESES;
use organizador_core::nucleo::{
    aplicar, deshacer, planificar, Modo, Opciones, Plan, Razon, Reacomodar,
};
use organizador_core::protegidos::Motivo;
use organizador_core::reglas::{Accion, Regla};

fn plan(c: &Path, modo: Modo, o: &Opciones) -> Plan {
    planificar(c, modo, o).expect("planificar")
}

fn rec() -> Opciones {
    Opciones {
        recursivo: true,
        ..Opciones::default()
    }
}

/// Nombre de cada archivo que se mueve → a dónde va, desde la carpeta.
fn destinos(p: &Plan) -> BTreeMap<String, String> {
    p.iter()
        .map(|m| {
            let a = m.destino.strip_prefix(&p.raiz).expect("adentro");
            let a: Vec<_> = a.iter().map(|x| x.to_string_lossy()).collect();
            (nombre(&m.origen), a.join("/"))
        })
        .collect()
}

fn escribir(ruta: &Path, b: &[u8], mtime: Option<i64>) {
    crear(ruta, "", None);
    fs::write(ruta, b).unwrap();
    if let Some(t) = mtime {
        poner_fecha(ruta, t);
    }
}

fn poner_fecha(ruta: &Path, t: i64) {
    let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(t as u64);
    let f = fs::File::options().write(true).open(ruta).unwrap();
    f.set_modified(t).unwrap();
}

/// Como el que manda la cámara: el momento en que se sacó va antes que la imagen.
fn jpeg(sacada: &str) -> Vec<u8> {
    let mut t = b"II*\0\x08\0\0\0\x01\0".to_vec();
    t.extend(b"\x69\x87\x04\0\x01\0\0\0\x1A\0\0\0\0\0\0\0"); // a los datos de la cámara
    t.extend(b"\x01\0\x03\x90\x02\0\x14\0\0\0\x2C\0\0\0\0\0\0\0"); // DateTimeOriginal
    t.extend(sacada.as_bytes());
    t.push(0);
    let mut b = b"\xFF\xD8\xFF\xE1".to_vec();
    b.extend((t.len() as u16 + 8).to_be_bytes());
    b.extend(b"Exif\0\0");
    b.extend(&t);
    b.extend(b"\xFF\xDA\0\x02");
    b.extend([0x55; 200]);
    b.extend(b"\xFF\xD9");
    b
}

/// Un video con el encabezado al final, como los que graba un teléfono.
fn mp4(marca: &[u8; 4], utc_desde_1904: u32) -> Vec<u8> {
    let caja = |nombre: &[u8], datos: &[u8]| {
        let mut b = (datos.len() as u32 + 8).to_be_bytes().to_vec();
        b.extend(nombre);
        b.extend(datos);
        b
    };
    let mut fecha = vec![0; 4];
    fecha.extend(utc_desde_1904.to_be_bytes());
    fecha.extend([0; 92]);
    let mut b = caja(b"ftyp", &[&marca[..], b"\0\0\0\0mp42"].concat());
    b.extend(caja(b"mdat", &[7; 5000]));
    b.extend(caja(b"moov", &caja(b"mvhd", &fecha)));
    b
}

/// Un `.zip` sin comprimir y sin el índice del final.
fn zip(nombres: &[&str]) -> Vec<u8> {
    let mut b = Vec::new();
    for n in nombres {
        b.extend(b"PK\x03\x04\x14\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0");
        b.extend((n.len() as u16).to_le_bytes());
        b.extend([0, 0]);
        b.extend(n.as_bytes());
    }
    b
}

fn exe() -> Vec<u8> {
    let mut b = vec![0; 512];
    b[..2].copy_from_slice(b"MZ");
    b[60] = 128;
    b[128..132].copy_from_slice(b"PE\0\0");
    b[150] = 2;
    b
}

// ------------------------------------------------------------------ contenido

#[test]
fn por_lo_que_tienen_adentro() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let ole2 = [&b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1"[..], &[0; 600]].concat();
    let tele: Vec<u8> = (0..3000)
        .map(|i| if i % 188 == 0 { 0x47 } else { 3 })
        .collect();
    let casos: Vec<(&str, Vec<u8>, &str)> = vec![
        (
            "factura",
            b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n1 0 obj".to_vec(),
            "PDF",
        ),
        ("comprobante.aspx", b"%PDF-1.7\n\0\0".to_vec(), "PDF"),
        ("recibo.2024", b"%PDF-1.7\n\0\0".to_vec(), "PDF"),
        ("foto", jpeg("2020:01:02 03:04:05"), "Imágenes"),
        ("video", mp4(b"isom", 0), "Videos"),
        ("tele.ts", tele, "Videos"),
        ("app.ts", b"export const a = 1;\n".to_vec(), "Código"),
        (
            "contrato",
            zip(&["[Content_Types].xml", "word/document.xml"]),
            "Documentos",
        ),
        (
            "cuentas",
            zip(&["_rels/.rels", "xl/workbook.xml"]),
            "Hojas de cálculo",
        ),
        (
            "juego",
            zip(&["AndroidManifest.xml"]),
            "Programas e instaladores",
        ),
        ("cosas", zip(&["fotos/", "fotos/a.jpg"]), "Comprimidos"),
        ("charla.key", zip(&["Index/Document.iwa"]), "Presentaciones"),
        (
            "firma.key",
            b"\x30\x82\x05\x0E\x30\x40\x06\x09".to_vec(),
            "Certificados y claves",
        ),
        ("acta", ole2.clone(), "Documentos"),
        ("folleto.pub", ole2, "Documentos"),
        (
            "id_rsa.pub",
            b"ssh-rsa AAAAB3NzaC1 yo@casa\n".to_vec(),
            "Certificados y claves",
        ),
        ("instalador", exe(), "Programas e instaladores"),
        (
            "pagina",
            b"<!DOCTYPE html><html><body>hola".to_vec(),
            "Documentos",
        ),
        ("lista", "fideos\naceite\nBMW es un auto".into(), "Otros"),
        ("raro.xyz", b"MZ no es un programa".to_vec(), "Otros"),
        ("vacio", Vec::new(), "Otros"),
        // La extensión manda, aunque adentro haya otra cosa.
        ("nota.txt", b"%PDF-1.4".to_vec(), "Documentos"),
    ];
    for (n, b, _) in &casos {
        escribir(&c.join(n), b, None);
    }
    let p = plan(&c, Modo::Tipo, &Opciones::default());
    let d = destinos(&p);
    for (n, _, carpeta) in &casos {
        assert_eq!(d[*n], format!("{carpeta}/{n}"));
    }
    let razon = |n: &str| p.iter().find(|m| nombre(&m.origen) == n).unwrap().razon;
    assert_eq!(razon("factura"), Razon::Contenido);
    assert_eq!(razon("tele.ts"), Razon::Contenido);
    assert_eq!(razon("nota.txt"), Razon::Extension);
    assert_eq!(razon("lista"), Razon::Desconocido);

    let sin_mirar = Opciones {
        mirar_contenido: false,
        ..Opciones::default()
    };
    let d = destinos(&plan(&c, Modo::Tipo, &sin_mirar));
    assert_eq!(d["factura"], "Otros/factura");
    assert_eq!(d["tele.ts"], "Videos/tele.ts");
}

/// Uno que no se puede leer se clasifica por el nombre, sin quejarse.
#[cfg(unix)]
#[test]
fn si_no_se_puede_abrir_manda_el_nombre() {
    use std::os::unix::fs::PermissionsExt;
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["foto.jpg", "firma.key", "factura"] {
        let r = c.join(n);
        mk(&r);
        fs::set_permissions(&r, fs::Permissions::from_mode(0o000)).unwrap();
    }
    let p = plan(&c, Modo::Tipo, &Opciones::default());
    assert!(p.avisos.is_empty());
    let d = destinos(&p);
    assert_eq!(d["foto.jpg"], "Imágenes/foto.jpg");
    assert_eq!(d["firma.key"], "Presentaciones/firma.key");
    assert_eq!(d["factura"], "Otros/factura");
}

// ------------------------------------------------------------------ fechas

#[test]
fn por_cuando_se_saco() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let copiado = Some(ts(2025, 2, 10));
    // El 15/07/2019 al mediodía, contado desde 1904.
    let julio = (ts(2019, 7, 15) + 2_082_844_800) as u32;
    escribir(&c.join("a.jpg"), &jpeg("2021:12:25 23:59:00"), copiado);
    escribir(&c.join("b.mp4"), &mp4(b"isom", julio), copiado);
    escribir(&c.join("c.mov"), &mp4(b"qt  ", 0), copiado); // sin fecha adentro
    escribir(
        &c.join("IMG-20200115-WA0001.jpg"),
        b"\xFF\xD8\xFF\xD9",
        copiado,
    );
    escribir(&c.join("d.jpg"), &jpeg("0000:00:00 00:00:00"), copiado);
    escribir(&c.join("2020-01-15.pdf"), b"%PDF-1.4", copiado);
    let d = destinos(&plan(&c, Modo::Fecha, &Opciones::default()));
    assert_eq!(d["a.jpg"], "2021/12-Diciembre/a.jpg");
    assert_eq!(d["b.mp4"], "2019/07-Julio/b.mp4");
    assert_eq!(d["c.mov"], "2025/02-Febrero/c.mov");
    assert_eq!(
        d["IMG-20200115-WA0001.jpg"],
        "2020/01-Enero/IMG-20200115-WA0001.jpg"
    );
    assert_eq!(d["d.jpg"], "2025/02-Febrero/d.jpg");
    assert_eq!(d["2020-01-15.pdf"], "2025/02-Febrero/2020-01-15.pdf");

    let d = destinos(&plan(&c, Modo::TipoFecha, &Opciones::default()));
    assert_eq!(d["a.jpg"], "Imágenes/2021/a.jpg");
    let sin = Opciones {
        fecha_real: false,
        ..Opciones::default()
    };
    let d = destinos(&plan(&c, Modo::TipoFecha, &sin));
    assert_eq!(d["a.jpg"], "Imágenes/2025/a.jpg");
}

/// Lo que sale de un `.zip` sin fechas dice que es de 1980, y lo de un equipo con la hora mal
/// puede ser del futuro.
#[test]
fn con_una_fecha_imposible_vale_cuando_llego() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let hoy = Local::now();
    crear(&c.join("del zip.pdf"), "x", Some(ts(1980, 1, 1)));
    crear(
        &c.join("del futuro.pdf"),
        "x",
        Some(ts(hoy.year() + 5, 3, 1)),
    );
    let p = plan(&c, Modo::TipoFecha, &Opciones::default());
    assert!(p.avisos.is_empty());
    // Si el sistema no guarda la de creación, o la atrasa como macOS, queda la del último cambio.
    let d = destinos(&p);
    for n in ["del zip.pdf", "del futuro.pdf"] {
        assert_eq!(d[n], format!("PDF/{}/{n}", hoy.year()));
    }
}

/// Lo que descomprime el Explorador de Windows de un `.zip` sin fechas queda con la de creación
/// también en 1980, y a veces en 1601. La del último cambio la pone el disco: es la de verdad.
#[cfg(windows)]
#[test]
fn si_la_de_creacion_tampoco_sirve_vale_la_del_ultimo_cambio() {
    use std::os::windows::fs::FileTimesExt;
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let hoy = Local::now();
    let mes = format!(
        "{}/{:02}-{}",
        hoy.year(),
        hoy.month(),
        MESES[hoy.month0() as usize]
    );
    let dias = |n: u64| std::time::Duration::from_secs(n * 86_400);
    let de_1970 = std::time::UNIX_EPOCH;
    for (n, t) in [
        ("de 1980.pdf", de_1970 + dias(3_652)),
        ("de 1601.pdf", de_1970 - dias(134_773)),
    ] {
        let r = crear(&c.join(n), "x", None);
        let f = fs::File::options().write(true).open(&r).unwrap();
        f.set_times(fs::FileTimes::new().set_modified(t).set_created(t))
            .unwrap();
    }
    let p = plan(&c, Modo::Fecha, &rec());
    let d = destinos(&p);
    for n in ["de 1601.pdf", "de 1980.pdf"] {
        assert_eq!(d[n], format!("{mes}/{n}"));
    }
    let reg = aplicar(&p, true).unwrap();
    assert!(plan(&c, Modo::Fecha, &rec()).is_empty());
    assert!(deshacer(&reg).unwrap().fallos.is_empty());
    assert_eq!(archivos(&c), ["de 1601.pdf", "de 1980.pdf"]);
    // Moverlos también cambia esa fecha: al volver a acomodar, el que se guardó por ella hace
    // años se queda en su mes.
    mk(&c.join("2020/05-Mayo/otro.txt"));
    fs::rename(c.join("de 1980.pdf"), c.join("2020/05-Mayo/de 1980.pdf")).unwrap();
    let todo = Opciones {
        reacomodar: Reacomodar::Todo,
        ..Opciones::default()
    };
    let d = destinos(&plan(&c, Modo::Fecha, &todo));
    assert!(d.contains_key("de 1601.pdf") && !d.contains_key("de 1980.pdf"));
    // Si cambia el criterio, va con los demás.
    let d = destinos(&plan(&c, Modo::TipoFecha, &todo));
    assert_eq!(d["de 1980.pdf"], format!("PDF/{}/de 1980.pdf", hoy.year()));
}

#[test]
fn sin_fecha_es_una_carpeta_del_programa() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("Sin fecha/a.pdf"));
    mk(&c.join("PDF/Sin fecha/b.pdf"));
    assert!(plan(&c, Modo::Fecha, &rec()).is_empty());
    let todo = Opciones {
        reacomodar: Reacomodar::Todo,
        ..Opciones::default()
    };
    let d = destinos(&plan(&c, Modo::Tipo, &todo));
    assert_eq!(d["a.pdf"], "PDF/a.pdf");
    assert_eq!(d["b.pdf"], "PDF/b.pdf");
}

// ------------------------------------------------------------------ grupos

#[test]
fn lo_que_va_junto_no_se_separa() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let grupos: &[(&str, &[&str])] = &[
        (
            "Videos",
            &["Peli.mkv", "peli.es.srt", "Peli.nfo", "Peli-poster.jpg"],
        ),
        ("Comprimidos", &["j.part1.rar", "j.part2.rar"]),
        ("Comprimidos", &["v.zip", "v.z01"]),
        ("Programas e instaladores", &["disco.cue", "disco.bin"]),
        (
            "Programas e instaladores",
            &["gog.exe", "gog-1.bin", "gog-2.bin"],
        ),
        (
            "Programas e instaladores",
            &["setup.exe", "data1.cab", "data1.hdr"],
        ),
        ("Imágenes", &["IMG_0007.HEIC", "IMG_0007.MOV"]),
        ("Imágenes", &["DSC_1.NEF", "DSC_1.JPG", "DSC_1.xmp"]),
        (
            "Datos y copias de seguridad",
            &["m.shp", "m.dbf", "m.shx", "m.cpg"],
        ),
        ("Música", &["Album.flac", "Album.cue"]),
        ("PDF", &["c.pdf", "c.pdf.p7s"]),
    ];
    // Cada uno con otra fecha: por fecha también tienen que ir juntos.
    let mut mes = 0;
    for n in grupos.iter().flat_map(|(_, g)| *g) {
        mes += 1;
        crear(
            &c.join(n),
            n,
            Some(ts(2015 + mes / 12, 1 + (mes % 12) as u32, 5)),
        );
    }
    let antes = archivos(&c);
    for modo in Modo::todos() {
        let p = plan(&c, modo, &Opciones::default());
        let d = destinos(&p);
        for (carpeta, g) in grupos {
            let de = |n: &str| d[n].rsplit_once('/').unwrap().0.to_string();
            for n in *g {
                assert_eq!(de(n), de(g[0]), "{modo}: {n}");
            }
            if modo == Modo::Tipo {
                assert_eq!(de(g[0]), *carpeta, "{}", g[0]);
            }
            let numeros: Vec<_> = p
                .iter()
                .filter(|m| g.contains(&nombre(&m.origen).as_str()))
                .map(|m| (m.grupo.unwrap(), m.razon == Razon::Acompana))
                .collect();
            assert_eq!(numeros.len(), g.len());
            assert!(numeros.iter().all(|(n, _)| *n == numeros[0].0));
            assert_eq!(numeros.iter().filter(|(_, a)| !a).count(), 1);
        }
        let reg = aplicar(&p, true).unwrap();
        assert!(reg.fallos.is_empty(), "{:?}", reg.fallos);
        assert!(plan(&c, modo, &Opciones::default()).is_empty());
        assert!(deshacer(&reg).unwrap().fallos.is_empty());
        assert_eq!(archivos(&c), antes);
    }
}

#[test]
fn si_el_nombre_esta_ocupado_cambian_todos_o_ninguno() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in [
        "Videos/peli.es.srt", // solo el subtítulo choca
        "Comprimidos/j.part2.rar",
        "Programas e instaladores/disco.bin",
        "peli.mkv",
        "peli.es.srt",
        "j.part1.rar",
        "j.part2.rar",
        "disco.cue",
        "disco.bin",
    ] {
        mk(&c.join(n));
    }
    let p = plan(&c, Modo::Tipo, &Opciones::default());
    let d = destinos(&p);
    assert_eq!(d["peli.mkv"], "Videos/peli (1).mkv");
    assert_eq!(d["peli.es.srt"], "Videos/peli (1).es.srt");
    assert_eq!(d["j.part1.rar"], "Comprimidos/j (1).part1.rar");
    assert_eq!(d["j.part2.rar"], "Comprimidos/j (1).part2.rar");
    // El `.cue` dice adentro cómo se llama el `.bin`: se quedan los dos.
    assert!(!d.contains_key("disco.cue") && !d.contains_key("disco.bin"));
    let quietos: Vec<_> = p
        .omitidos
        .iter()
        .map(|o| (nombre(&o.ruta), o.motivo))
        .collect();
    assert_eq!(
        quietos,
        [
            ("disco.cue".to_string(), Motivo::NombreOcupado),
            ("disco.bin".to_string(), Motivo::NombreOcupado)
        ]
    );
}

#[test]
fn llamarse_igual_no_alcanza_para_ir_juntos() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["informe.pdf", "informe.docx", "cumple.jpg", "cumple.mp4"] {
        mk(&c.join(n));
    }
    // Lo que va junto tiene que estar en la misma carpeta.
    mk(&c.join("bajado/peli.mkv"));
    mk(&c.join("otro/peli.srt"));
    let p = plan(&c, Modo::Tipo, &rec());
    assert!(p.iter().all(|m| m.grupo.is_none()));
    let d = destinos(&p);
    assert_eq!(d["informe.docx"], "Documentos/informe.docx");
    assert_eq!(d["cumple.mp4"], "Videos/cumple.mp4");
    assert_eq!(d["peli.srt"], "Videos/peli.srt");
}

#[test]
fn lo_que_decidio_la_persona_vale_para_el_grupo() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["peli.mkv", "peli.srt", "peli.nfo", "disco.cue", "disco.bin"] {
        mk(&c.join(n));
    }
    let con = |excluir: &[&str], reglas: Vec<Regla>| {
        let o = Opciones {
            excluir: excluir.iter().map(|x| x.to_string()).collect(),
            reglas,
            ..Opciones::default()
        };
        plan(&c, Modo::Tipo, &o)
    };
    // Si la película se queda, los subtítulos se quedan con ella; al revés, no.
    let p = con(&["*.mkv"], vec![]);
    assert_eq!(
        destinos(&p).into_keys().collect::<Vec<_>>(),
        ["disco.bin", "disco.cue"]
    );
    assert_eq!(p.omitidos.len(), 3);
    assert!(p.omitidos.iter().all(|o| o.motivo == Motivo::Excluido));
    let d = destinos(&con(&["*.srt"], vec![]));
    assert_eq!(d["peli.nfo"], "Videos/peli.nfo");
    assert!(!d.contains_key("peli.srt"));
    // Un `.cue` sin su `.bin` no sirve.
    let d = destinos(&con(&["*.bin"], vec![]));
    assert!(!d.contains_key("disco.cue") && d.contains_key("peli.mkv"));

    let regla = |extension: &str, accion| Regla {
        extension: Some(extension.to_string()),
        contiene: None,
        accion,
    };
    let d = destinos(&con(
        &[],
        vec![regla(".mkv", Accion::Carpeta("Cine".into()))],
    ));
    assert_eq!(d["peli.srt"], "Cine/peli.srt");
    let d = destinos(&con(
        &[],
        vec![regla(".nfo", Accion::Carpeta("Fichas".into()))],
    ));
    assert_eq!(d["peli.nfo"], "Fichas/peli.nfo");
    assert_eq!(d["peli.srt"], "Videos/peli.srt");
    let d = destinos(&con(&[], vec![regla(".mkv", Accion::NoMover)]));
    assert_eq!(d.len(), 2);
    // Lo mismo con una regla: si el `.bin` se queda, el `.cue` también.
    let p = con(&[], vec![regla(".bin", Accion::NoMover)]);
    assert!(!destinos(&p).contains_key("disco.cue"));
    let quietos = p.omitidos.iter().filter(|o| o.motivo == Motivo::Regla);
    assert_eq!(quietos.count(), 2);
}

/// Si una parte todavía se está bajando, las demás la esperan.
#[test]
fn lo_que_acompana_a_una_descarga_la_espera() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in [
        "disco.cue",
        "disco.bin.crdownload",
        "juego.exe",
        "juego-1.bin",
        "juego-1.bin.part",
        "peli.srt",
        "peli.mkv.!qB",
        "otra.mkv",
        "otra.srt.part",
        "suelto.pdf",
    ] {
        mk(&c.join(n));
    }
    let p = plan(&c, Modo::Tipo, &Opciones::default());
    let d: Vec<String> = destinos(&p).into_keys().collect();
    assert_eq!(d, ["otra.mkv", "suelto.pdf"]);
    assert_eq!(p.omitidos.len(), 8);
    assert!(p
        .omitidos
        .iter()
        .all(|o| o.motivo == Motivo::DescargaSinTerminar));
}

// ------------------------------------------------------------------ carpetas que son una unidad

#[test]
fn no_desarma_programas_ni_proyectos() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in [
        "OBS/bin/64bit/obs64.exe",
        "OBS/bin/64bit/obs.dll",
        "OBS/data/icono.png",
        "Godot/Juego.exe",
        "Godot/Juego.pck",
        "Boda/Boda.prproj",
        "Boda/clip.mp4",
        "Robot/Robot.ino",
        "Robot/informe.pdf",
        // Estas no son una unidad.
        "Instaladores/setup.exe",
        "Instaladores/zoom.exe",
        "Instaladores/office.msi",
        "Varios/package.json",
        "Varios/a.pdf",
        "Varios/b.docx",
        "Varios/c.jpg",
        // Y estas tienen una adentro, que se queda sola.
        "Pelis/Matrix/VIDEO_TS/VTS_01_1.VOB",
        "Pelis/otra.mkv",
        "Bancos/2024/Boleto.html",
        "Bancos/2024/Boleto_archivos/logo.png",
        "Bancos/2024/resumen.pdf",
    ] {
        mk(&c.join(n));
    }
    let p = plan(&c, Modo::Tipo, &rec());
    assert_eq!(
        destinos(&p).into_keys().collect::<Vec<_>>(),
        [
            "a.pdf",
            "b.docx",
            "c.jpg",
            "office.msi",
            "otra.mkv",
            "package.json",
            "resumen.pdf",
            "setup.exe",
            "zoom.exe"
        ]
    );
    let mut quietas: Vec<_> = p
        .omitidos
        .iter()
        .map(|o| (nombre(&o.ruta), o.motivo))
        .collect();
    quietas.sort();
    let q = |n: &str, m| (n.to_string(), m);
    assert_eq!(
        quietas,
        [
            q("Boda", Motivo::Proyecto),
            q("Boleto.html", Motivo::PaginaGuardada),
            q("Boleto_archivos", Motivo::PaginaGuardada),
            q("Godot", Motivo::Programa),
            q("OBS", Motivo::Programa),
            q("Robot", Motivo::Proyecto),
            q("VIDEO_TS", Motivo::DatosDePrograma),
        ]
    );
}

#[test]
fn una_carpeta_comun_no_parece_un_proyecto_por_un_archivo_perdido() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["foto.jpg", "informe.pdf", "tarea.docx", "Zoom.exe", "a.zip"] {
        mk(&c.join(n));
    }
    let parece = || plan(&c, Modo::Tipo, &Opciones::default()).parece;
    assert_eq!(parece(), None);
    for n in ["package.json", "msvcp140.dll", "corto.prproj"] {
        mk(&c.join(n));
        assert_eq!(parece(), None, "{n}");
        fs::remove_file(c.join(n)).unwrap();
    }
    fs::create_dir(c.join(".svn")).unwrap();
    assert_eq!(parece(), Some(Motivo::Proyecto));
    // Si se llama como la carpeta, no está ahí de casualidad.
    let robot = env.tmp.path().join("Robot");
    mk(&robot.join("Robot.ino"));
    mk(&robot.join("plano.pdf"));
    let p = plan(&robot, Modo::Tipo, &Opciones::default());
    assert_eq!(p.parece, Some(Motivo::Proyecto));
}
