//! Archivos repetidos: encontrarlos sin equivocarse nunca y apartarlos sin quedarse sin ninguno.

mod common;

use std::cell::Cell;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use common::*;
use organizador_core::categorias::COPIAS;
use organizador_core::controlador::{self as ctl, Aplicacion};
use organizador_core::duplicados::{
    buscar, buscar_con, planes, Avance, Copia, Criterio, Hallazgos, Repetido, Ventaja,
};
use organizador_core::historial::{self, TipoOperacion};
use organizador_core::nucleo::{
    planificar, validar_carpeta, Modo, Opciones, OpcionesDeshacer, Plan, Seguimiento,
};
use organizador_core::protegidos::Motivo;
use organizador_core::reglas::{Accion, Regla};
use organizador_core::textos::ClaseFallo;
use organizador_core::Error;

fn hallar(raices: &[&Path]) -> Hallazgos {
    let raices: Vec<PathBuf> = raices.iter().map(|r| r.to_path_buf()).collect();
    buscar(&raices, &mut |_| {}, &|| false).unwrap()
}

/// Las copias de cada grupo, relativas a `base` y en el orden en que se proponen.
fn grupos(h: &Hallazgos, base: &Path) -> Vec<Vec<String>> {
    let base = fs::canonicalize(base).unwrap();
    let rel = |c: &Copia| {
        let r = fs::canonicalize(&c.ruta).unwrap();
        r.strip_prefix(&base)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/")
    };
    h.grupos
        .iter()
        .map(|g| g.copias.iter().map(rel).collect())
        .collect()
}

/// Todas menos la primera de cada grupo: lo que propone el programa.
fn sobran(h: &Hallazgos) -> Vec<&Copia> {
    h.grupos.iter().flat_map(|g| &g.copias[1..]).collect()
}

fn armar(raices: &[&Path], h: &Hallazgos, sobran: &[&Copia]) -> Vec<Plan> {
    let raices: Vec<PathBuf> = raices.iter().map(|r| r.to_path_buf()).collect();
    planes(&raices, &h.grupos, sobran).unwrap()
}

fn apartar(planes: &[Plan]) -> Aplicacion {
    ctl::aplicar_planes(planes, TipoOperacion::Copias, None)
}

fn deshacer(ids: &[String]) -> ctl::Devolucion {
    ctl::deshacer_ids(
        ids,
        OpcionesDeshacer::default(),
        &mut Seguimiento {
            avance: &mut |_, _| {},
            detener: &|| false,
        },
    )
    .unwrap()
}

fn bytes(ruta: &Path, contenido: &[u8]) -> PathBuf {
    fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    fs::write(ruta, contenido).unwrap();
    ruta.to_path_buf()
}

fn agregar(ruta: &Path, contenido: &str) {
    let mut f = OpenOptions::new().append(true).open(ruta).unwrap();
    f.write_all(contenido.as_bytes()).unwrap();
}

/// Un archivo de `tamano` bytes en cero que casi no ocupa lugar.
fn hueco(ruta: &Path, tamano: u64) -> PathBuf {
    fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    File::create(ruta).unwrap().set_len(tamano).unwrap();
    ruta.to_path_buf()
}

// ------------------------------------------------------------ encontrar

#[test]
fn encuentra_los_identicos_aunque_se_llamen_distinto() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("Asado.jpg"), "una foto", None);
    crear(&c.join("sub/IMG-20261114-WA0032.jpg"), "una foto", None);
    crear(&c.join("factura.pdf"), &"factura ".repeat(100), None);
    crear(&c.join("factura (3).pdf"), &"factura ".repeat(100), None);
    crear(&c.join("mas/f.pdf"), &"factura ".repeat(100), None);
    crear(&c.join("distinta.jpg"), "otra una", None); // mismo tamaño
    crear(&c.join("sola.txt"), "sola", None);
    let h = hallar(&[&c]);
    assert_eq!(h.revisados, 7);
    assert_eq!((h.en_la_nube, h.sin_leer.len()), (0, 0));
    // Primero el que más espacio libera.
    assert_eq!(h.grupos[0].copias.len(), 3);
    assert_eq!((h.grupos[0].tamano, h.grupos[0].categoria), (800, "PDF"));
    assert_eq!(h.grupos[0].sobrante(), 1600);
    assert_eq!(h.grupos[1].categoria, "Imágenes");
    assert_eq!(h.grupos.len(), 2);
}

#[test]
fn sin_repetidos_y_sin_carpetas() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    assert_eq!(hallar(&[&c]), Hallazgos::default());
    assert_eq!(hallar(&[]), Hallazgos::default());
    mk(&c.join("a.txt"));
    let h = hallar(&[&c]);
    assert_eq!((h.revisados, h.grupos.len()), (1, 0));
}

/// Un solo byte distinto, esté donde esté, alcanza para no ser iguales. Los tamaños son los
/// que rodean los límites de lo que se lee en cada etapa.
#[test]
fn un_byte_de_diferencia_en_cualquier_lugar() {
    let env = Entorno::nuevo();
    const K: usize = 1024;
    for tamano in [
        1,
        2,
        64 * K - 1,
        64 * K,
        64 * K + 1,
        128 * K - 1,
        128 * K,
        128 * K + 1,
        128 * K + 2,
        384 * K,
        384 * K + 1,
        900 * K,
    ] {
        let c = env.tmp.path().join(format!("t{tamano}"));
        let base: Vec<u8> = (0..tamano).map(|i| (i % 251) as u8).collect();
        bytes(&c.join("a.bin"), &base);
        bytes(&c.join("b.bin"), &base);
        let mut lugares = vec![0, tamano / 2, tamano - 1, 64 * K - 1, 64 * K];
        lugares.push(tamano.saturating_sub(64 * K));
        lugares.push(tamano.saturating_sub(64 * K + 1));
        lugares.retain(|&i| i < tamano);
        lugares.sort();
        lugares.dedup();
        for i in lugares {
            let mut otro = base.clone();
            otro[i] ^= 1;
            bytes(&c.join(format!("d{i}.bin")), &otro);
        }
        let h = hallar(&[&c]);
        assert_eq!(grupos(&h, &c), [["a.bin", "b.bin"]], "de {tamano} bytes");
    }
}

#[test]
fn lo_que_no_cuenta() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in [
        "vacio1.txt",
        "vacio2.txt",
        "a/vacio3.txt", // vacíos
    ] {
        crear(&c.join(n), "", None);
    }
    for n in [
        ".oculto1",
        ".oculto2",
        ".carpeta/x.txt",
        "desktop.ini",
        "a/desktop.ini",
        "peli.mkv.crdownload",
        "peli (1).mkv.crdownload",
        "bajando.zip",
        "bajando.zip.part",
        "Chrome.lnk",
        "Chrome - copia.lnk",
        "~$informe.docx",
        "motor.dll",
        "a/motor.dll",
        "Copias para revisar/x.pdf",
        "a/Copias para revisar/y.pdf",
        "web/node_modules/m.js",
        "web/m.js",
        "My Games/partida.sav",
        "Boleto.html",
        "Boleto_archivos/logo.png",
    ] {
        mk(&c.join(n));
    }
    mk(&c.join("unico.txt"));
    let h = hallar(&[&c]);
    assert!(h.grupos.is_empty(), "{:?}", grupos(&h, &c));
    assert_eq!(h.revisados, 1);
}

#[cfg(unix)]
#[test]
fn los_enlaces_simbolicos_no_se_siguen() {
    use std::os::unix::fs::symlink;
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let afuera = env.tmp.path().join("afuera");
    mk(&afuera.join("x.txt"));
    let a = mk(&c.join("a.txt"));
    symlink(&a, c.join("enlace.txt")).unwrap();
    symlink(&afuera, c.join("carpeta")).unwrap();
    symlink(&c, c.join("bucle")).unwrap();
    let h = hallar(&[&c]);
    assert_eq!((h.revisados, h.grupos.len()), (1, 0));
}

#[test]
fn dos_nombres_del_mismo_archivo_no_son_dos_copias() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let a = crear(&c.join("a.txt"), "hola", None);
    fs::hard_link(&a, c.join("enlace.txt")).unwrap();
    assert!(hallar(&[&c]).grupos.is_empty());
    // Con una copia de verdad, cada archivo aparece una sola vez.
    crear(&c.join("copia.txt"), "hola", Some(ts(2030, 1, 1)));
    let h = hallar(&[&c]);
    assert_eq!(grupos(&h, &c), [["a.txt", "copia.txt"]]);
}

#[test]
fn programas_y_proyectos_se_dejan_enteros() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in [
        // La carpeta de arriba no tiene nada que la delate: el programa está más adentro.
        "Juego/leeme.txt",
        "Juego/bin/juego.exe",
        "Juego/bin/motor.dll",
        "Juego/datos/a.png",
        "Juego/datos/b.png",
        "web/package.json",
        "web/index.js",
        "web/logo.png",
        "Fotos/logo.png",
        // Sueltos en la carpeta elegida, un instalador y una pieza no son un programa.
        "instalador.exe",
        "pieza.dll",
    ] {
        crear(&c.join(n), "igual", None);
    }
    let h = hallar(&[&c]);
    assert_eq!(grupos(&h, &c), [["Fotos/logo.png", "instalador.exe"]]);
    let omitidas: Vec<(String, Motivo)> = h
        .omitidas
        .iter()
        .map(|o| (nombre(&o.ruta), o.motivo))
        .collect();
    assert_eq!(
        omitidas,
        [
            ("Juego".to_string(), Motivo::Programa),
            ("web".to_string(), Motivo::Proyecto)
        ]
    );
    assert_eq!(h.revisados, 2);
}

/// Al ordenar por tipo, en `Código` puede quedar un `package.json`: eso no la convierte en un
/// proyecto. Pero si la persona puso ahí un programa entero, se respeta.
#[test]
fn las_carpetas_que_arma_el_programa_se_revisan() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in [
        "Código/package.json",
        "Código/2024/tema.sln",
        "2024/03-Marzo/tema.flp",
        "Programas e instaladores/OBS/obs.exe",
        "Programas e instaladores/OBS/obs.dll",
        "Programas e instaladores/OBS/foto.png",
    ] {
        crear(&c.join(n), "igual", Some(ts(2024, 1, 1)));
    }
    let h = hallar(&[&c]);
    let mut g = grupos(&h, &c).remove(0);
    g.sort();
    assert_eq!(
        g,
        [
            "2024/03-Marzo/tema.flp",
            "Código/2024/tema.sln",
            "Código/package.json"
        ]
    );
    assert_eq!(h.omitidas.len(), 1);
    assert_eq!(nombre(&h.omitidas[0].ruta), "OBS");
}

#[test]
fn dos_raices_superpuestas_miran_cada_archivo_una_vez() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let fotos = c.join("Fotos");
    crear(&fotos.join("a.jpg"), "foto", None);
    crear(&c.join("a.jpg"), "foto", Some(ts(2001, 1, 1)));
    mk(&c.join("otra.txt"));
    let con_barra = PathBuf::from(format!("{}/", c.display()));
    for raices in [
        vec![c.as_path(), &fotos],
        vec![&fotos, &c],
        vec![&c, &c, &con_barra, &fotos],
    ] {
        let h = hallar(&raices);
        assert_eq!(h.revisados, 3, "{raices:?}");
        // La que está en Fotos está guardada, aunque Fotos también sea una de las elegidas.
        assert_eq!(grupos(&h, &c), [["Fotos/a.jpg", "a.jpg"]], "{raices:?}");
    }
}

#[test]
fn una_carpeta_elegida_aparte_se_mira_aunque_este_dentro_de_un_programa() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["Juego/j.exe", "Juego/j.dll", "Juego/capturas/1.png"] {
        crear(&c.join(n), "igual", None);
    }
    crear(&c.join("captura.png"), "igual", None);
    assert!(hallar(&[&c]).grupos.is_empty());
    let h = hallar(&[&c, &c.join("Juego/capturas")]);
    assert_eq!(grupos(&h, &c), [["Juego/capturas/1.png", "captura.png"]]);
}

#[test]
fn un_proyecto_elegido_como_raiz() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let p = env.tmp.path().join("proyecto");
    mk(&p.join(".git/HEAD"));
    mk(&p.join("a.txt"));
    mk(&p.join("b.txt"));
    mk(&c.join("c.txt"));
    let e = buscar(std::slice::from_ref(&p), &mut |_| {}, &|| false).unwrap_err();
    assert!(e.to_string().contains("parece un proyecto"), "{e}");
    // Junto con otras no impide buscar en el resto.
    let h = hallar(&[&p, &c]);
    assert_eq!((h.revisados, h.grupos.len()), (1, 0));
    assert_eq!(h.omitidas[0].motivo, Motivo::Proyecto);
}

#[test]
fn una_carpeta_que_no_se_puede_ordenar_tampoco_se_revisa() {
    let env = Entorno::nuevo();
    env.con_home(env.tmp.path());
    let r = [env.tmp.path().to_path_buf()];
    let e = buscar(&r, &mut |_| {}, &|| false).unwrap_err();
    assert!(matches!(e, Error::CarpetaInvalida(_)), "{e}");
}

#[test]
fn cual_conviene_conservar() {
    let env = Entorno::nuevo();
    let caso = |archivos: &[(&str, i32)], esperado: &[&str]| {
        let c = env.tmp.path().join(nombre_unico());
        for (n, anio) in archivos {
            crear(&c.join(n), "igual", Some(ts(*anio, 1, 1)));
        }
        assert_eq!(grupos(&hallar(&[&c]), &c), [esperado], "{archivos:?}");
    };
    // Primero el que la persona guardó en una carpeta suya, se llame como se llame.
    caso(
        &[("factura.pdf", 2020), ("Casa/factura (3).pdf", 2024)],
        &["Casa/factura (3).pdf", "factura.pdf"],
    );
    // Lo que ordenó el programa no vale lo mismo que lo que ordenó la persona.
    caso(
        &[
            ("asado.jpg", 2019),
            ("Imágenes/IMG_2.jpg", 2020),
            ("Imágenes/2024/IMG_3.jpg", 2021),
            ("2024/03-Marzo/IMG_4.jpg", 2022),
            ("Imágenes/Cumple/asado (1).jpg", 2024),
        ],
        &[
            "Imágenes/Cumple/asado (1).jpg",
            "Imágenes/IMG_2.jpg",
            "Imágenes/2024/IMG_3.jpg",
            "2024/03-Marzo/IMG_4.jpg",
            "asado.jpg",
        ],
    );
    // Entre dos iguales de bien guardados, el de nombre original.
    caso(
        &[("Fotos - copia/a.jpg", 2020), ("Fotos/a.jpg", 2024)],
        &["Fotos/a.jpg", "Fotos - copia/a.jpg"],
    );
    caso(
        &[
            ("informe - copia.docx", 2020),
            ("Copia de informe.docx", 2019),
            ("informe - Copy.docx", 2018),
            ("informe.docx", 2024),
        ],
        &[
            "informe.docx",
            "informe - Copy.docx",
            "Copia de informe.docx",
            "informe - copia.docx",
        ],
    );
    // Después el que ya está guardado en una carpeta.
    caso(
        &[("a.pdf", 2020), ("Casa/b.pdf", 2024)],
        &["Casa/b.pdf", "a.pdf"],
    );
    // Después el más viejo, y si no el de nombre más corto.
    caso(
        &[("b.jpg", 2024), ("c.jpg", 2020), ("a.jpg", 2022)],
        &["c.jpg", "a.jpg", "b.jpg"],
    );
    caso(
        &[("foto editada.jpg", 2024), ("foto.jpg", 2024)],
        &["foto.jpg", "foto editada.jpg"],
    );
}

fn de_paso(carpeta: &Path) -> Criterio {
    Criterio {
        de_paso: vec![carpeta.to_path_buf()],
        ..Criterio::default()
    }
}

/// Lo que la persona pidió no mover nunca tampoco se aparta, esté donde esté y por más que haya
/// otra copia mejor guardada.
#[test]
fn lo_que_no_se_mueve_nunca_no_se_aparta() {
    let env = Entorno::nuevo();
    let base = env.tmp.path();
    for (n, contenido) in [
        ("Descargas/Presupuesto.xlsx", "a"),
        ("Fotos/Casa/Presupuesto.xlsx", "a"),
        ("Descargas/Fijo/b.pdf", "b"),
        ("Descargas/b.pdf", "b"),
        ("Fotos/Casa/b.pdf", "b"),
        ("Descargas/c.psd", "c"),
        ("Fotos/c.psd", "c"),
        ("Descargas/d.zip", "d"),
        ("Fotos/d.zip", "d"),
    ] {
        crear(&base.join(n), contenido, None);
    }
    let raices = ["Descargas", "Fotos"].map(|n| base.join(n));
    let no_mover = |n: &str, p: &[&str]| (base.join(n), p.iter().map(|p| p.to_string()).collect());
    let criterio = Criterio {
        no_mover: vec![
            no_mover("Descargas", &["presupuesto", "fijo"]),
            no_mover("Fotos/Casa", &["d.zip"]), // no es la carpeta donde está
        ],
        reglas: vec![Regla {
            extension: Some(".psd".into()),
            contiene: None,
            accion: Accion::NoMover,
        }],
        ..de_paso(&raices[0])
    };
    let h = buscar_con(&raices, &criterio, &mut |_| {}, &|| false).unwrap();
    // De los .psd no se aparta ninguno: no aparecen.
    assert_eq!(
        grupos(&h, base),
        [
            &[
                "Descargas/Fijo/b.pdf",
                "Fotos/Casa/b.pdf",
                "Descargas/b.pdf"
            ][..],
            &["Descargas/Presupuesto.xlsx", "Fotos/Casa/Presupuesto.xlsx"],
            &["Fotos/d.zip", "Descargas/d.zip"],
        ]
    );
    let porque: Vec<_> = h.grupos.iter().map(|g| g.ventaja).collect();
    let esperado = [Ventaja::NoSeMueve, Ventaja::NoSeMueve, Ventaja::FueraDePaso];
    assert_eq!(porque, esperado);
}

/// Descargas y el Escritorio son de paso: lo que está en otro lado está mejor guardado, salvo
/// que ahí la persona le haya hecho una carpeta.
#[test]
fn lo_que_esta_en_descargas_se_aparta_primero() {
    let env = Entorno::nuevo();
    let base = env.tmp.path();
    for (n, anio) in [
        ("Downloads/DSC_1.jpg", 2018),
        ("Downloads/Imágenes/DSC_1.jpg", 2019),
        ("Pictures/DSC_1 (1).jpg", 2022),
        ("Downloads/Viaje/DSC_1.jpg", 2023),
        ("Pictures/Viaje al sur/DSC_1.jpg", 2024),
    ] {
        crear(&base.join(n), "igual", Some(ts(anio, 1, 1)));
    }
    let raices = ["Downloads", "Pictures"].map(|n| validar_carpeta(&base.join(n)).unwrap());
    let h = buscar_con(&raices, &de_paso(&raices[0]), &mut |_| {}, &|| false).unwrap();
    assert_eq!(
        grupos(&h, base),
        [[
            "Pictures/Viaje al sur/DSC_1.jpg",
            "Downloads/Viaje/DSC_1.jpg",
            "Pictures/DSC_1 (1).jpg",
            "Downloads/Imágenes/DSC_1.jpg",
            "Downloads/DSC_1.jpg",
        ]]
    );
}

/// Lo que se dice de la que se queda tiene que ser cierto, no solo la regla que desempató.
#[test]
fn por_que_conviene_conservar_una() {
    let env = Entorno::nuevo();
    let base = env.tmp.path();
    let caso = |archivos: &[(&str, i32)]| {
        let c = base.join(nombre_unico());
        let raices = ["Descargas", "Fotos"].map(|n| c.join(n));
        raices.iter().for_each(|r| fs::create_dir_all(r).unwrap());
        for (n, anio) in archivos {
            crear(&c.join(n), "igual", Some(ts(*anio, 1, 1)));
        }
        let raices = raices.map(|r| validar_carpeta(&r).unwrap());
        let h = buscar_con(&raices, &de_paso(&raices[0]), &mut |_| {}, &|| false).unwrap();
        assert_eq!(h.grupos.len(), 1, "{archivos:?}");
        h.grupos[0].ventaja
    };
    for (archivos, esperado) in [
        (
            &[("Fotos/Viaje/a.jpg", 2024), ("Fotos/a.jpg", 2020)][..],
            Ventaja::CarpetaPropia,
        ),
        // Las dos primeras son de la persona: gana la más vieja, pero la más vieja de todas es
        // la tercera.
        (
            &[
                ("Fotos/Viaje/a.jpg", 2022),
                ("Fotos/Playa/a.jpg", 2024),
                ("Descargas/a.jpg", 2020),
            ],
            Ventaja::CarpetaPropia,
        ),
        (
            &[("Fotos/a.jpg", 2024), ("Descargas/a.jpg", 2020)],
            Ventaja::FueraDePaso,
        ),
        (
            &[("Fotos/Imágenes/a.jpg", 2024), ("Fotos/a.jpg", 2020)],
            Ventaja::Guardado,
        ),
        (
            &[("Fotos/a.jpg", 2024), ("Fotos/a (1).jpg", 2020)],
            Ventaja::Original,
        ),
        (
            &[("Fotos/a.jpg", 2024), ("Fotos/b.jpg", 2020)],
            Ventaja::MasViejo,
        ),
        (
            &[
                ("Fotos/a.jpg", 2020),
                ("Fotos/bb.jpg", 2020),
                ("Fotos/c.jpg", 2024),
            ],
            Ventaja::Ninguna,
        ),
    ] {
        assert_eq!(caso(archivos), esperado, "{archivos:?}");
    }
}

fn nombre_unico() -> String {
    thread_local!(static N: Cell<u32> = const { Cell::new(0) });
    N.set(N.get() + 1);
    format!("caso{}", N.get())
}

// ------------------------------------------- mientras tanto pasan cosas

#[test]
fn uno_que_crece_mientras_se_lo_lee_no_se_da_por_igual() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let contenido = vec![7u8; 3 << 20];
    for (n, anio) in [("a.bin", 2020), ("b.bin", 2021), ("c.bin", 2022)] {
        let p = bytes(&c.join(n), &contenido);
        File::options()
            .write(true)
            .open(p)
            .unwrap()
            .set_modified(
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(ts(anio, 1, 1) as u64),
            )
            .unwrap();
    }
    // El más viejo se lee primero; crece cuando ya va por la mitad.
    let mut listo = false;
    let h = buscar(
        std::slice::from_ref(&c),
        &mut |a| {
            if !listo && a.leidos > 3 * (128 << 10) + (1 << 20) {
                listo = true;
                agregar(&c.join("a.bin"), "sigue llegando");
            }
        },
        &|| false,
    )
    .unwrap();
    assert!(listo);
    assert_eq!(grupos(&h, &c), [["b.bin", "c.bin"]]);
    assert_eq!(h.sin_leer.len(), 1);
    assert_eq!(nombre(&h.sin_leer[0].0), "a.bin");
    assert_eq!(h.sin_leer[0].1, ClaseFallo::Cambio);
}

#[test]
fn uno_que_cambio_despues_de_verlo() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["a.txt", "b.txt", "c.txt"] {
        crear(&c.join(n), "igual", Some(ts(2020, 1, 1)));
    }
    let mut listo = false;
    let h = buscar(
        std::slice::from_ref(&c),
        &mut |a| {
            if a.total > 0 && !std::mem::replace(&mut listo, true) {
                agregar(&c.join("b.txt"), "!");
            }
        },
        &|| false,
    )
    .unwrap();
    assert_eq!(grupos(&h, &c), [["a.txt", "c.txt"]]);
    assert_eq!(h.sin_leer.len(), 1);
}

#[test]
fn uno_que_desaparece_no_molesta() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    // `al_final`: cuando ya se había leído todo.
    for al_final in [false, true] {
        for n in ["a.txt", "b.txt", "c.txt"] {
            crear(&c.join(n), "igual", Some(ts(2020, 1, 1)));
        }
        let mut listo = false;
        let h = buscar(
            std::slice::from_ref(&c),
            &mut |a| {
                let ahora = a.total > 0 && (!al_final || a.leidos == a.total);
                if ahora && !std::mem::replace(&mut listo, true) {
                    fs::remove_file(c.join("b.txt")).unwrap();
                }
            },
            &|| false,
        )
        .unwrap();
        assert_eq!(grupos(&h, &c), [["a.txt", "c.txt"]]);
        assert!(h.sin_leer.is_empty(), "{:?}", h.sin_leer);
    }
}

#[test]
fn si_se_desconecta_un_disco_sigue_con_el_otro() {
    let env = Entorno::nuevo();
    let [a, b] = ["a", "b"].map(|n| env.tmp.path().join(n));
    for d in [&a, &b] {
        for n in ["1.txt", "2.txt", "3.txt"] {
            crear(&d.join(n), "igual", None);
        }
    }
    let lejos = env.tmp.path().join("lejos");
    let cortar = |raices: &[PathBuf]| {
        let mut listo = false;
        let r = buscar(
            raices,
            &mut |x: Avance| {
                if x.total > 0 && !std::mem::replace(&mut listo, true) {
                    fs::rename(&b, &lejos).unwrap();
                }
            },
            &|| false,
        );
        fs::rename(&lejos, &b).unwrap();
        r
    };
    let h = cortar(&[a.clone(), b.clone()]).unwrap();
    assert_eq!(h.grupos.len(), 1);
    assert_eq!(h.grupos[0].copias.len(), 3);
    // Un aviso por el disco, no uno por archivo.
    assert_eq!(h.sin_leer.len(), 1);
    assert_eq!(h.sin_leer[0].1, ClaseFallo::Desconectado);
    assert!(matches!(
        cortar(std::slice::from_ref(&b)),
        Err(Error::NoDisponible(_))
    ));
}

#[test]
fn una_carpeta_que_no_esta_no_impide_mirar_las_otras() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.txt"));
    mk(&c.join("b.txt"));
    let no_esta = env.tmp.path().join("pendrive");
    let h = hallar(&[&no_esta, &c]);
    assert_eq!(h.grupos.len(), 1);
    assert_eq!(h.sin_leer, [(no_esta.clone(), ClaseFallo::Desconectado)]);
    let r = buscar(&[no_esta], &mut |_| {}, &|| false);
    assert!(matches!(r, Err(Error::NoDisponible(_))));
}

/// En Unix, con permisos. Como administrador no se puede probar: lo lee todo.
#[cfg(unix)]
#[test]
fn sin_permiso_para_leer() {
    use std::os::unix::fs::PermissionsExt;
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["a.txt", "b.txt", "c.txt", "cerrada/d.txt"] {
        crear(&c.join(n), "igual", Some(ts(2020, 1, 1)));
    }
    let modo = |n: &str, m| fs::set_permissions(c.join(n), fs::Permissions::from_mode(m)).unwrap();
    modo("b.txt", 0o000);
    modo("cerrada", 0o000);
    if File::open(c.join("b.txt")).is_ok() {
        modo("cerrada", 0o755);
        return;
    }
    let h = hallar(&[&c]);
    modo("cerrada", 0o755);
    assert_eq!(grupos(&h, &c), [["a.txt", "c.txt"]]);
    let sin_leer: Vec<_> = h.sin_leer.iter().map(|(p, c)| (nombre(p), *c)).collect();
    assert_eq!(
        sin_leer,
        [
            ("b.txt".to_string(), ClaseFallo::Permiso),
            ("cerrada".to_string(), ClaseFallo::Permiso)
        ]
    );
}

#[cfg(windows)]
#[test]
fn uno_que_otro_programa_no_deja_leer() {
    use std::os::windows::fs::OpenOptionsExt;
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["a.txt", "b.txt", "c.txt"] {
        crear(&c.join(n), "igual", Some(ts(2020, 1, 1)));
    }
    let abierto = OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(c.join("b.txt"))
        .unwrap();
    let h = hallar(&[&c]);
    drop(abierto);
    assert_eq!(grupos(&h, &c), [["a.txt", "c.txt"]]);
    assert_eq!(h.sin_leer[0].1, ClaseFallo::Abierto);
}

/// Archivos ocultos, del sistema y solo en la nube, que en Windows son atributos.
#[cfg(windows)]
#[test]
fn atributos_de_windows() {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    let env = Entorno::nuevo();
    let c = env.carpeta();
    const OCULTO: u32 = 0x2;
    const SISTEMA: u32 = 0x4;
    const SIN_CONEXION: u32 = 0x1000;
    // Devuelve si el sistema de archivos lo pudo guardar (Wine no los guarda todos).
    let con = |n: &str, atributo: u32| {
        let p = c.join(n);
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .attributes(atributo)
            .open(&p)
            .unwrap();
        f.write_all(b"igual").unwrap();
        drop(f);
        fs::metadata(&p).unwrap().file_attributes() & atributo != 0
    };
    crear(&c.join("normal.txt"), "igual", None);
    let mut esperados = 1;
    for (n, a) in [("oculto.txt", OCULTO), ("sistema.txt", SISTEMA)] {
        esperados += usize::from(!con(n, a));
    }
    let nube = con("nube.txt", SIN_CONEXION);
    esperados += usize::from(!nube);
    let h = hallar(&[&c]);
    assert_eq!(h.revisados, esperados);
    assert_eq!(h.en_la_nube, usize::from(nube));
}

// ------------------------------------------------------ avance y cortar

#[test]
fn se_puede_cortar_en_medio_de_un_archivo_grande() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let tamano = 300 << 20;
    hueco(&c.join("a.iso"), tamano);
    hueco(&c.join("b.iso"), tamano);
    let leidos = Cell::new(0);
    let r = buscar(
        std::slice::from_ref(&c),
        &mut |a| leidos.set(a.leidos),
        &|| leidos.get() > 5 << 20,
    );
    assert!(matches!(r, Err(Error::Cancelado)), "{r:?}");
    assert!(leidos.get() < 6 << 20, "siguió hasta {}", leidos.get());
}

#[test]
fn se_puede_cortar_mientras_recorre() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for i in 0..600 {
        mk(&c.join(format!("{i}.txt")));
    }
    let vistos = Cell::new(0);
    let r = buscar(
        std::slice::from_ref(&c),
        &mut |a| vistos.set(a.vistos),
        &|| vistos.get() > 0,
    );
    assert!(matches!(r, Err(Error::Cancelado)));
    assert!(vistos.get() < 600, "{}", vistos.get());
}

#[test]
fn el_avance_nunca_retrocede_y_llega_al_final() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let grande: Vec<u8> = (0..700_000u32).map(|i| (i % 253) as u8).collect();
    let mut otra = grande.clone();
    otra[350_000] = 0;
    let mut punta = grande.clone();
    punta[10] = 255;
    for (n, b) in [
        ("a.bin", &grande),
        ("b.bin", &grande),
        ("medio.bin", &otra),
        ("punta.bin", &punta),
    ] {
        bytes(&c.join(n), b);
    }
    for i in 0..300 {
        crear(
            &c.join(format!("sub/{i}.txt")),
            &format!("{:04}", i / 2),
            None,
        );
    }
    crear(&c.join("solo.txt"), "no hay otro de este tamaño", None);
    let mut avances: Vec<Avance> = Vec::new();
    let h = buscar(std::slice::from_ref(&c), &mut |a| avances.push(a), &|| {
        false
    })
    .unwrap();
    assert_eq!(h.grupos.len(), 151);
    assert_eq!(h.grupos[0].copias.len(), 2);
    for v in avances.windows(2) {
        assert!(v[0].vistos <= v[1].vistos && v[0].leidos <= v[1].leidos);
        assert!(v[1].leidos <= v[1].total);
        assert!(v[0].total == 0 || v[0].total == v[1].total);
    }
    let fin = avances.last().unwrap();
    assert_eq!(fin.vistos, 305);
    assert_eq!(fin.total, 4 * 700_000 + 300 * 4);
    assert_eq!(fin.leidos, fin.total);
}

// ------------------------------------------------------------- apartar

#[test]
fn aparta_las_que_sobran_y_se_deshace() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["a.jpg", "a (1).jpg", "viaje/a.jpg", "viaje/a (2).jpg"] {
        crear(&c.join(n), "foto", Some(ts(2020, 1, 1)));
    }
    let antes = archivos(&c);
    let h = hallar(&[&c]);
    let p = armar(&[&c], &h, &sobran(&h));
    assert_eq!((p.len(), p[0].len()), (1, 3));
    assert_eq!(p[0].tamano(), h.grupos[0].sobrante());
    let r = apartar(&p);
    assert_eq!((r.movidos(), r.fallos().count()), (3, 0));
    // Todas juntas y sin pisarse, aunque se llamaran igual.
    assert_eq!(
        archivos(&c),
        [
            "Copias para revisar/a (1).jpg",
            "Copias para revisar/a (2).jpg",
            "Copias para revisar/a.jpg",
            "viaje/a.jpg"
        ]
    );
    let fila = &historial::resumenes().unwrap().filas[0];
    assert_eq!(fila.tipo, TipoOperacion::Copias);
    assert_eq!(fila.categorias, [("Imágenes", 3)]);
    // Lo apartado no vuelve a aparecer como repetido ni lo mueve el planificador.
    assert!(hallar(&[&c]).grupos.is_empty());
    let o = Opciones {
        recursivo: true,
        ..Opciones::default()
    };
    assert_eq!(planificar(&c, Modo::Tipo, &o).unwrap().len(), 1);

    let d = deshacer(&r.ids());
    assert!(d.completa(), "{d:?}");
    assert_eq!(d.restaurados, 3);
    assert_eq!(archivos(&c), antes);
    assert!(!c.join(COPIAS).exists());
}

#[test]
fn nombres_que_ya_estan_en_copias_para_revisar() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("Copias para revisar/A.jpg"), "de antes", None);
    crear(&c.join("Copias para revisar/a (1).jpg"), "de antes", None);
    crear(&c.join("a.jpg"), "foto", Some(ts(2021, 1, 1)));
    crear(&c.join("x/a.jpg"), "foto", None);
    let h = hallar(&[&c]);
    let r = apartar(&armar(&[&c], &h, &sobran(&h)));
    assert_eq!(r.movidos(), 1);
    assert_eq!(leer(&c.join("Copias para revisar/a (2).jpg")), "foto");
    assert_eq!(leer(&c.join("Copias para revisar/A.jpg")), "de antes");
}

#[test]
fn una_operacion_por_carpeta_y_todas_en_un_lote() {
    let env = Entorno::nuevo();
    let [a, b] = ["a", "b"].map(|n| env.tmp.path().join(n));
    crear(&a.join("1.txt"), "igual", Some(ts(2020, 1, 1)));
    crear(&a.join("2.txt"), "igual", Some(ts(2021, 1, 1)));
    crear(&b.join("3.txt"), "igual", Some(ts(2022, 1, 1)));
    let h = hallar(&[&a, &b]);
    // La persona cambia de idea y conserva la última.
    let c = &h.grupos[0].copias;
    let r = apartar(&armar(&[&a, &b], &h, &[&c[0], &c[1]]));
    assert_eq!((r.movidos(), r.ids().len()), (2, 1));
    assert_eq!(archivos(&b), ["3.txt"]);
    assert!(deshacer(&r.ids()).completa());

    let r = apartar(&armar(&[&a, &b], &h, &sobran(&h)));
    assert_eq!((r.movidos(), r.ids().len()), (2, 2));
    assert_eq!(archivos(&a), ["1.txt", "Copias para revisar/2.txt"]);
    assert_eq!(archivos(&b), ["Copias para revisar/3.txt"]);
    let filas = historial::resumenes().unwrap().filas;
    assert!(filas[0].lote.is_some() && filas[0].lote == filas[1].lote);
    assert!(deshacer(&r.ids()).completa());
    assert_eq!(archivos(env.tmp.path()), ["a/1.txt", "a/2.txt", "b/3.txt"]);
}

#[test]
fn con_raices_superpuestas_todo_va_a_la_de_afuera() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let sub = c.join("sub");
    mk(&sub.join("a.txt"));
    mk(&sub.join("a (1).txt"));
    let h = hallar(&[&sub, &c]);
    let r = apartar(&armar(&[&sub, &c], &h, &sobran(&h)));
    assert_eq!((r.movidos(), r.ids().len()), (1, 1));
    assert_eq!(archivos(&c), ["Copias para revisar/a (1).txt", "sub/a.txt"]);
}

/// Lo más importante de este módulo.
#[test]
fn nunca_se_aparta_la_ultima() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let preparar = || {
        for n in ["a.txt", "a (1).txt", "b.txt"] {
            crear(&c.join(n), "igual", Some(ts(2020, 1, 1)));
        }
        hallar(&[&c])
    };
    let quieto = |h: &Hallazgos, s: &[&Copia]| {
        let p = armar(&[&c], h, s);
        assert_eq!(p.iter().map(|p| p.len()).sum::<usize>(), 0, "{p:?}");
        assert!(p.iter().any(|p| !p.avisos.is_empty()));
    };
    let h = preparar();
    assert_eq!(h.grupos[0].copias.len(), 3);
    let todas: Vec<&Copia> = h.grupos[0].copias.iter().collect();

    // Si se piden todas, no se toca ninguna.
    quieto(&h, &todas);
    // La que se conservaba ya no está.
    fs::remove_file(c.join("a.txt")).unwrap();
    quieto(&h, &sobran(&h));
    // La que se conservaba cambió, aunque tenga el mismo tamaño.
    preparar();
    crear(&c.join("a.txt"), "otras", Some(ts(2020, 1, 2)));
    quieto(&h, &sobran(&h));
    // En su lugar hay una carpeta.
    fs::remove_file(c.join("a.txt")).unwrap();
    fs::create_dir(c.join("a.txt")).unwrap();
    quieto(&h, &sobran(&h));
    fs::remove_dir(c.join("a.txt")).unwrap();
    // Una que no está en ningún grupo no se puede comprobar: se ignora.
    let suelta = Copia {
        ruta: h.grupos[0].copias[1].ruta.clone(),
        huella: h.grupos[0].copias[1].huella,
    };
    assert!(planes(std::slice::from_ref(&c), &[], &[&suelta])
        .unwrap()
        .is_empty());
    assert_eq!(archivos(&c).len(), 2);
}

#[test]
fn si_quedan_varias_alcanza_con_que_una_siga_ahi() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["a.txt", "b.txt", "c.txt"] {
        crear(&c.join(n), "igual", Some(ts(2020, 1, 1)));
    }
    let h = hallar(&[&c]);
    fs::remove_file(c.join("a.txt")).unwrap();
    // Se conservan «a» y «b»; «a» ya no está, pero «b» sí.
    let r = apartar(&armar(&[&c], &h, &[&h.grupos[0].copias[2]]));
    assert_eq!(r.movidos(), 1);
    assert_eq!(archivos(&c), ["Copias para revisar/c.txt", "b.txt"]);
}

/// Dos ventanas con la misma lista eligen al revés: gana la primera y la segunda no hace nada.
#[test]
fn se_comprueba_otra_vez_justo_antes_de_mover() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("a.txt"), "igual", Some(ts(2020, 1, 1)));
    crear(&c.join("b.txt"), "igual", Some(ts(2021, 1, 1)));
    let h = hallar(&[&c]);
    let [a, b] = [0, 1].map(|i| &h.grupos[0].copias[i]);
    let una = armar(&[&c], &h, &[b]);
    let otra = armar(&[&c], &h, &[a]);
    assert_eq!((una[0].len(), otra[0].len()), (1, 1));
    assert_eq!(apartar(&una).movidos(), 1);
    let r = apartar(&otra);
    assert_eq!(r.movidos(), 0);
    assert_eq!(r.fallos().next().unwrap().clase, Some(ClaseFallo::Cambio));
    assert_eq!(archivos(&c), ["Copias para revisar/b.txt", "a.txt"]);
    assert_eq!(historial::listar().unwrap().len(), 1);
}

#[test]
fn las_que_cambiaron_despues_de_buscar_se_quedan() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["a.txt", "b.txt", "c.txt", "d.txt"] {
        crear(&c.join(n), "igual", Some(ts(2020, 1, 1)));
    }
    let h = hallar(&[&c]);
    agregar(&c.join("b.txt"), " no tanto");
    fs::remove_file(c.join("c.txt")).unwrap();
    let p = armar(&[&c], &h, &sobran(&h));
    assert_eq!((p[0].len(), p[0].avisos.len()), (1, 2));
    assert_eq!(apartar(&p).movidos(), 1);
    assert_eq!(leer(&c.join("b.txt")), "igual no tanto");
}

/// Entre buscar y apartar, alguien reemplazó la copia por otro nombre del mismo archivo.
#[test]
fn si_ahora_son_el_mismo_archivo_no_se_aparta() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("a.txt"), "igual", Some(ts(2020, 1, 1)));
    crear(&c.join("b.txt"), "igual", Some(ts(2020, 1, 1)));
    let h = hallar(&[&c]);
    fs::remove_file(c.join("b.txt")).unwrap();
    fs::hard_link(c.join("a.txt"), c.join("b.txt")).unwrap();
    let p = armar(&[&c], &h, &sobran(&h));
    assert!(p[0].is_empty(), "{p:?}");
    assert!(p[0].avisos[0].contains("con otro nombre"), "{p:?}");
}

#[test]
fn planes_con_la_carpeta_desconectada() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.txt"));
    mk(&c.join("b.txt"));
    let h = hallar(&[&c]);
    let lejos = env.tmp.path().join("lejos");
    fs::rename(&c, &lejos).unwrap();
    let r = planes(std::slice::from_ref(&c), &h.grupos, &sobran(&h));
    assert!(matches!(r, Err(Error::NoDisponible(_))), "{r:?}");
}

/// Muchos grupos y muchas copias: que no se cruce nada.
#[test]
fn apartar_y_devolver_muchas() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for i in 0..200 {
        for (n, anio) in [("orig", 2020), ("copia", 2021), ("otra", 2022)] {
            let p = c.join(format!("{n}/doc{i}.txt"));
            crear(&p, &format!("contenido {i:03}"), Some(ts(anio, 1, 1)));
        }
    }
    let antes = archivos(&c);
    let h = hallar(&[&c]);
    assert_eq!(h.grupos.len(), 200);
    let r = apartar(&armar(&[&c], &h, &sobran(&h)));
    assert_eq!((r.movidos(), r.fallos().count()), (400, 0));
    // De cada contenido queda el original en su lugar.
    for i in 0..200 {
        assert_eq!(
            leer(&c.join(format!("orig/doc{i}.txt"))),
            format!("contenido {i:03}")
        );
    }
    assert_eq!(nombres(&c.join(COPIAS)).len(), 400);
    // Las carpetas que quedaron vacías no se tocan: nadie pidió ordenar.
    assert!(c.join("copia").is_dir());
    assert!(deshacer(&r.ids()).completa());
    assert_eq!(archivos(&c), antes);
}

#[test]
fn se_puede_usar_desde_un_hilo_de_trabajo() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.txt"));
    mk(&c.join("b.txt"));
    let g: Vec<Repetido> =
        std::thread::spawn(move || buscar(&[c], &mut |_| {}, &|| false).unwrap().grupos)
            .join()
            .unwrap();
    assert_eq!(g.len(), 1);
}
