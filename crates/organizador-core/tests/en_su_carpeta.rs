//! Ordenar una carpeta que ya es la de un tipo de archivos: Imágenes, Documentos, el `PDF` que
//! armó el programa. No tiene que aparecer otra igual adentro.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use common::*;
use organizador_core::categorias;
use organizador_core::fechas::Fuente;
use organizador_core::nucleo::{
    aplicar, deshacer, mejorables, planificar, subcarpetas, EstadoSubcarpeta, Modo, Opciones, Plan,
    Razon, Reacomodar,
};
use organizador_core::protegidos::Motivo;
use organizador_core::reglas::{Accion, Regla};

fn plan(c: &Path, modo: Modo, o: &Opciones) -> Plan {
    planificar(c, modo, o).expect("planificar")
}

/// Desde dónde → a dónde, contado desde la carpeta y con `/`.
fn van(p: &Plan) -> BTreeMap<String, String> {
    let corta = |r: &Path| {
        let r = r.strip_prefix(&p.raiz).expect("adentro");
        let r: Vec<_> = r.iter().map(|x| x.to_string_lossy()).collect();
        r.join("/")
    };
    p.iter()
        .map(|m| (corta(&m.origen), corta(&m.destino)))
        .collect()
}

fn se_quedan(p: &Plan) -> Vec<(String, Motivo)> {
    let mut v: Vec<_> = p
        .omitidos
        .iter()
        .map(|o| (nombre(&o.ruta), o.motivo))
        .collect();
    v.sort();
    v
}

fn regla(extension: &str, carpeta: &str) -> Regla {
    Regla {
        extension: Some(extension.into()),
        contiene: None,
        accion: Accion::Carpeta(carpeta.into()),
    }
}

const EN_IMAGENES: Motivo = Motivo::YaEsta("Imágenes");

#[test]
fn las_fotos_ya_estan_en_imagenes() {
    let env = Entorno::nuevo();
    // Como esté escrita: en Windows se ve «Imágenes» y en el disco dice `Pictures`.
    for carpeta in ["Imágenes", "IMÁGENES", "imagenes", "Pictures"] {
        let c = env.carpeta().join(carpeta);
        for n in ["a.jpg", "b.PNG", "c.pdf", "d.mp4"] {
            mk(&c.join(n));
        }
        let p = plan(&c, Modo::Tipo, &Opciones::default());
        assert_eq!(p.de_tipo, Some("Imágenes"), "{carpeta}");
        assert_eq!(
            van(&p),
            BTreeMap::from([
                ("c.pdf".into(), "PDF/c.pdf".into()),
                ("d.mp4".into(), "Videos/d.mp4".into()),
            ]),
            "{carpeta}"
        );
        assert_eq!(
            se_quedan(&p),
            [("a.jpg".into(), EN_IMAGENES), ("b.PNG".into(), EN_IMAGENES)]
        );
        // Ordenar, volver a mirar y volver atrás.
        let r = aplicar(&p, true).unwrap();
        assert!(plan(&c, Modo::Tipo, &Opciones::default()).is_empty());
        assert!(deshacer(&r).unwrap().fallos.is_empty());
        assert_eq!(archivos(&c), ["a.jpg", "b.PNG", "c.pdf", "d.mp4"]);
        fs::remove_dir_all(&c).unwrap();
    }
    // Una parecida es otra carpeta.
    let c = env.carpeta().join("Imágenes viejas");
    mk(&c.join("a.jpg"));
    let p = plan(&c, Modo::Tipo, &Opciones::default());
    assert_eq!((p.de_tipo, p.len(), p.omitidos.len()), (None, 1, 0));
}

/// La carpeta de fotos de la persona se puede llamar de cualquier manera.
#[cfg(target_os = "linux")]
#[test]
fn la_conocida_vale_aunque_se_llame_distinto() {
    let env = Entorno::nuevo();
    let casa = env.tmp.path().join("casa");
    env.con_home(&casa);
    std::env::remove_var("XDG_CONFIG_HOME");
    crear(
        &casa.join(".config/user-dirs.dirs"),
        "XDG_PICTURES_DIR=\"$HOME/Bilder\"\n",
        None,
    );
    let c = casa.join("Bilder");
    mk(&c.join("a.jpg"));
    let p = plan(&c, Modo::Tipo, &Opciones::default());
    assert_eq!(se_quedan(&p), [("a.jpg".into(), EN_IMAGENES)]);
    assert!(p.is_empty());
}

#[test]
fn con_menos_carpetas_documentos_incluye_los_pdf() {
    let env = Entorno::nuevo();
    let simples = Opciones {
        simples: true,
        ..Opciones::default()
    };
    let con = |carpeta: &str, o: &Opciones| {
        let c = env.carpeta().join(carpeta);
        for n in ["a.docx", "b.pdf", "c.xlsx", "d.exe", "e.jpg"] {
            mk(&c.join(n));
        }
        let p = plan(&c, Modo::Tipo, o);
        van(&p).into_values().collect::<Vec<_>>()
    };
    let todas = Opciones::default();
    assert_eq!(
        con("Documentos", &todas),
        [
            "PDF/b.pdf",
            "Hojas de cálculo/c.xlsx",
            "Programas e instaladores/d.exe",
            "Imágenes/e.jpg"
        ]
    );
    assert_eq!(
        con("Documentos", &simples),
        ["Programas/d.exe", "Imágenes/e.jpg"]
    );
    // Las que quedaron de antes de cambiar de idea, para un lado y para el otro.
    assert!(!con("PDF", &simples).iter().any(|d| d.ends_with("b.pdf")));
    assert!(!con("Programas", &todas)
        .iter()
        .any(|d| d.ends_with("d.exe")));
}

/// Ninguna de las que arma el programa crea otra igual adentro, en ningún modo.
#[test]
fn ninguna_se_repite_adentro() {
    let env = Entorno::nuevo();
    let base = env.carpeta();
    for simples in [false, true] {
        let o = Opciones {
            simples,
            recursivo: true,
            ..Opciones::default()
        };
        for c in categorias::CATEGORIAS {
            let Some(ext) = c.extensiones.first() else {
                continue;
            };
            let nombre = if simples { c.simple } else { c.nombre };
            let d = base.join(nombre);
            let f = crear(&d.join(format!("x{ext}")), "x", Some(ts(2024, 3, 15)));
            assert!(plan(&d, Modo::Tipo, &o).is_empty(), "{nombre}");
            let p = plan(&d, Modo::TipoFecha, &o);
            assert_eq!(p[0].destino.parent(), Some(&*p.raiz.join("2024")));
            let p = plan(&d, Modo::Fecha, &o);
            assert_eq!(p[0].destino.parent(), Some(&*p.raiz.join("2024/03-Marzo")));
            fs::remove_file(f).unwrap();
        }
    }
    // Lo que no se reconoce ya está en Otros.
    mk(&base.join("Otros/x.raro"));
    assert!(plan(&base.join("Otros"), Modo::Tipo, &Opciones::default()).is_empty());
}

#[test]
fn por_tipo_y_anio_van_directo_al_anio() {
    let env = Entorno::nuevo();
    let c = env.carpeta().join("Imágenes");
    crear(&c.join("a.jpg"), "a", Some(ts(2024, 3, 15)));
    crear(&c.join("b.jpg"), "b", Some(ts(2023, 1, 2)));
    crear(&c.join("c.pdf"), "c", Some(ts(2024, 5, 1)));
    crear(&c.join("Viaje/d.jpg"), "d", Some(ts(2022, 5, 1)));
    let rec = Opciones {
        recursivo: true,
        ..Opciones::default()
    };
    let p = plan(&c, Modo::TipoFecha, &Opciones::default());
    let d = van(&p);
    assert_eq!(d["a.jpg"], "2024/a.jpg");
    assert_eq!(d["b.jpg"], "2023/b.jpg");
    assert_eq!(d["c.pdf"], "PDF/2024/c.pdf");
    assert!(p.omitidos.is_empty());
    let r = aplicar(&p, true).unwrap();
    // Esos años ya son del programa: no se entra a repartirlos ni cuentan como de la persona.
    let p = plan(&c, Modo::TipoFecha, &rec);
    assert_eq!(
        van(&p),
        BTreeMap::from([("Viaje/d.jpg".into(), "2022/d.jpg".into())])
    );
    assert_eq!(p.se_vacian, [p.raiz.join("Viaje")]);
    let p = plan(&c, Modo::TipoFecha, &Opciones::default());
    assert_eq!((p.len(), p.carpetas_sueltas), (0, 1));
    // Al pasar a «por fecha», con «Volver a acomodar», cada una va a su mes.
    let todo = Opciones {
        reacomodar: Reacomodar::Todo,
        ..Opciones::default()
    };
    let d = van(&plan(&c, Modo::Fecha, &todo));
    assert_eq!(d["2024/a.jpg"], "2024/03-Marzo/a.jpg");
    assert_eq!(d["PDF/2024/c.pdf"], "2024/05-Mayo/c.pdf");
    assert!(deshacer(&r).unwrap().fallos.is_empty());
    assert_eq!(archivos(&c), ["Viaje/d.jpg", "a.jpg", "b.jpg", "c.pdf"]);
}

#[test]
fn por_fecha_es_igual_que_siempre() {
    let env = Entorno::nuevo();
    let c = env.carpeta().join("Imágenes");
    crear(&c.join("a.jpg"), "a", Some(ts(2024, 3, 15)));
    crear(&c.join("c.pdf"), "c", Some(ts(2024, 5, 1)));
    let p = plan(&c, Modo::Fecha, &Opciones::default());
    let d = van(&p);
    assert_eq!(d["a.jpg"], "2024/03-Marzo/a.jpg");
    assert_eq!(d["c.pdf"], "2024/05-Mayo/c.pdf");
    assert!(p.omitidos.is_empty());
}

#[test]
fn lo_que_decide_la_persona_gana() {
    let env = Entorno::nuevo();
    let c = env.carpeta().join("Imágenes");
    for n in ["a.jpg", "b.jpg", "c.png", "d.gif", "Trabajo/e.webp"] {
        mk(&c.join(n));
    }
    let raiz = plan(&c, Modo::Tipo, &Opciones::default()).raiz;
    let mut o = Opciones {
        reglas: vec![
            regla(".png", "Capturas"),
            // «Los .gif van a Imágenes»: ya están. «A Imágenes › Webs»: a Webs.
            regla(".gif", "Imágenes"),
            regla(".webp", "imagenes/Webs"),
        ],
        recursivo: true,
        ..Opciones::default()
    };
    o.elegidas.insert(raiz.join("b.jpg"), "Imágenes".into());
    for modo in Modo::todos() {
        let p = plan(&c, modo, &o);
        let d = van(&p);
        assert_eq!(d["c.png"], "Capturas/c.png", "{modo}");
        assert_eq!(d["Trabajo/e.webp"], "Webs/e.webp", "{modo}");
        // Lo que se elige a mano para un archivo va tal cual, aunque parezca raro.
        assert_eq!(d["b.jpg"], "Imágenes/b.jpg", "{modo}");
        assert!(!d.contains_key("d.gif"), "{modo}");
        assert_eq!(d.contains_key("a.jpg"), modo != Modo::Tipo);
        assert!(se_quedan(&p).contains(&("d.gif".into(), Motivo::Regla)));
    }
    // La carpeta de una regla no se vuelve a repartir, tampoco cuando queda acá.
    o.elegidas.clear();
    aplicar(&plan(&c, Modo::Tipo, &o), true).unwrap();
    mk(&c.join("Webs/nota.txt"));
    assert!(plan(&c, Modo::Tipo, &o).is_empty());
    // Y una carpeta que salió de una regla tampoco se repite.
    let f = env.carpeta().join("Facturas");
    mk(&f.join("a.xml"));
    o.reglas = vec![regla(".xml", "Facturas")];
    let p = plan(&f, Modo::Tipo, &o);
    assert!(p.is_empty() && p.de_tipo.is_none());
    assert_eq!(se_quedan(&p), [("a.xml".into(), Motivo::Regla)]);
}

#[test]
fn los_que_van_juntos_se_quedan_juntos() {
    let env = Entorno::nuevo();
    let c = env.carpeta().join("Videos");
    for (n, t) in [
        ("Peli.mkv", ts(2020, 6, 1)),
        ("Peli.es.srt", ts(2024, 6, 1)),
        ("Peli-poster.jpg", ts(2024, 6, 1)),
        ("otra.jpg", ts(2024, 6, 1)),
    ] {
        crear(&c.join(n), n, Some(t));
    }
    let p = plan(&c, Modo::Tipo, &Opciones::default());
    assert_eq!(
        van(&p),
        BTreeMap::from([("otra.jpg".into(), "Imágenes/otra.jpg".into())])
    );
    assert_eq!(p.omitidos.len(), 3);
    assert!(p
        .omitidos
        .iter()
        .all(|o| o.motivo == Motivo::YaEsta("Videos")));
    // Por año van todos con la película, y se sabe que la fecha es la de ella.
    let p = plan(&c, Modo::TipoFecha, &Opciones::default());
    let d = van(&p);
    for n in ["Peli.mkv", "Peli.es.srt", "Peli-poster.jpg"] {
        assert_eq!(d[n], format!("2020/{n}"));
    }
    let fechas: Vec<_> = p
        .iter()
        .filter(|m| m.grupo.is_some())
        .map(|m| (m.fecha.unwrap().dia.to_string(), m.razon))
        .collect();
    assert_eq!(fechas.len(), 3);
    assert!(fechas.iter().all(|(f, _)| f == "2020-06-01"));
    let solos = fechas.iter().filter(|(_, r)| *r != Razon::Acompana);
    assert_eq!(solos.count(), 1);
    // El póster de una película que se guarda en Imágenes va con ella a Videos.
    let c = env.carpeta().join("Imágenes");
    mk(&c.join("Peli.mkv"));
    mk(&c.join("Peli-poster.jpg"));
    let d = van(&plan(&c, Modo::Tipo, &Opciones::default()));
    assert_eq!(d["Peli-poster.jpg"], "Videos/Peli-poster.jpg");
}

/// Los álbumes de la persona no se desarman: esas fotos ya están en Imágenes.
#[test]
fn con_subcarpetas_las_fotos_no_salen_de_su_album() {
    let env = Entorno::nuevo();
    let c = env.carpeta().join("Imágenes");
    for n in ["Vacaciones/a.jpg", "Vacaciones/boleto.pdf", "Papeles/b.pdf"] {
        mk(&c.join(n));
    }
    let o = Opciones {
        recursivo: true,
        ..Opciones::default()
    };
    let p = plan(&c, Modo::Tipo, &o);
    let d = van(&p);
    assert_eq!(d["Vacaciones/boleto.pdf"], "PDF/boleto.pdf");
    assert_eq!(d.len(), 2);
    assert_eq!(se_quedan(&p), [("a.jpg".into(), EN_IMAGENES)]);
    assert_eq!(p.se_vacian, [p.raiz.join("Papeles")]);
    aplicar(&p, true).unwrap();
    assert_eq!(
        archivos(&c),
        ["PDF/b.pdf", "PDF/boleto.pdf", "Vacaciones/a.jpg"]
    );
}

/// Lo que quedó en `Imágenes/Imágenes` con una versión anterior, y lo que se ordenó por fecha.
#[test]
fn lo_que_ya_estaba_guardado_no_se_mueve() {
    let env = Entorno::nuevo();
    let c = env.carpeta().join("Imágenes");
    for n in [
        "Imágenes/a.jpg",
        "Imágenes/2023/b.jpg",
        "2024/03-Marzo/c.jpg",
        "Otros/d.jpg",
    ] {
        crear(&c.join(n), n, Some(ts(2024, 3, 15)));
    }
    for (recursivo, reacomodar) in [
        (false, Reacomodar::Nada),
        (true, Reacomodar::Nada),
        (false, Reacomodar::Otros),
        (false, Reacomodar::Todo),
        (true, Reacomodar::Todo),
    ] {
        let o = Opciones {
            recursivo,
            reacomodar,
            ..Opciones::default()
        };
        let p = plan(&c, Modo::Tipo, &o);
        assert!(p.is_empty(), "{recursivo} {reacomodar:?}: {:?}", van(&p));
        // Con subcarpetas se cuenta lo de `2024`, que por tipo es una carpeta cualquiera; lo que
        // está en las del programa, no.
        assert_eq!(p.omitidos.len(), usize::from(recursivo));
    }
    assert_eq!(mejorables(&c, Modo::Tipo, &Opciones::default()).unwrap(), 0);
    // Si la persona pide acomodar todo por tipo y año, lo de antes se junta con lo demás.
    let todo = Opciones {
        reacomodar: Reacomodar::Todo,
        ..Opciones::default()
    };
    let d = van(&plan(&c, Modo::TipoFecha, &todo));
    assert_eq!(d["Imágenes/a.jpg"], "2024/a.jpg");
    assert_eq!(d["2024/03-Marzo/c.jpg"], "2024/c.jpg");
}

/// Al elegir en qué subcarpetas entrar no se ofrecen las que arma el programa: tampoco los años,
/// que por fecha son suyos.
#[test]
fn en_cuales_se_puede_entrar() {
    let env = Entorno::nuevo();
    let base = env.carpeta();
    for d in ["Imágenes", "Descargas"] {
        for s in ["2024/03-Marzo/a.jpg", "PDF/b.pdf", "Vacaciones/c.jpg"] {
            mk(&base.join(d).join(s));
        }
    }
    let libres = |d: &str, modo| -> Vec<String> {
        let v = subcarpetas(base.join(d), modo, &Opciones::default(), &|| true).unwrap();
        v.into_iter()
            .filter(|s| s.estado == EstadoSubcarpeta::Disponible)
            .map(|s| s.nombre)
            .collect()
    };
    for d in ["Imágenes", "Descargas"] {
        assert_eq!(libres(d, Modo::Fecha), ["Vacaciones"], "{d}");
        assert_eq!(libres(d, Modo::Tipo), ["2024", "Vacaciones"], "{d}");
    }
    assert_eq!(libres("Imágenes", Modo::TipoFecha), ["Vacaciones"]);
    assert_eq!(libres("Descargas", Modo::TipoFecha), ["2024", "Vacaciones"]);
}

#[test]
fn las_carpetas_ya_estan_en_carpetas() {
    let env = Entorno::nuevo();
    let c = env.carpeta().join("Carpetas");
    mk(&c.join("Viaje/a.txt"));
    mk(&c.join("suelto.txt"));
    let o = Opciones {
        juntar_carpetas: true,
        ..Opciones::default()
    };
    let p = plan(&c, Modo::Tipo, &o);
    assert_eq!((p.len(), p.carpetas(), p.carpetas_sueltas), (1, 0, 1));
}

/// Un archivo que se llama igual que la carpeta de destino no molesta si se queda.
#[test]
fn uno_que_se_llama_como_una_carpeta() {
    let env = Entorno::nuevo();
    let c = env.carpeta().join("PDF");
    crear(&c.join("Imágenes"), "%PDF-1.4 esto es un PDF", None);
    mk(&c.join("a.jpg"));
    let p = plan(&c, Modo::Tipo, &Opciones::default());
    assert_eq!(
        van(&p),
        BTreeMap::from([("a.jpg".into(), "Imágenes (archivos)/a.jpg".into())])
    );
    assert_eq!(se_quedan(&p), [("Imágenes".into(), Motivo::YaEsta("PDF"))]);
    assert_eq!(aplicar(&p, false).unwrap().fallos, []);
}

/// Se sabe con qué fecha se eligió la carpeta, y de dónde salió.
#[test]
fn se_dice_que_fecha_se_uso() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let copiado = Some(ts(2025, 2, 10));
    crear(&c.join("IMG-20240416-WA0001.jpg"), "x", copiado);
    crear(&c.join("a.pdf"), "x", copiado);
    crear(&c.join("b.xml"), "x", copiado);
    let o = Opciones {
        reglas: vec![regla(".xml", "Facturas")],
        ..Opciones::default()
    };
    let de = |modo| {
        let p = plan(&c, modo, &o);
        let una = |n: &str| {
            let m = p.iter().find(|m| nombre(&m.origen) == n).unwrap();
            m.fecha.map(|f| (f.dia.to_string(), f.fuente))
        };
        [una("IMG-20240416-WA0001.jpg"), una("a.pdf"), una("b.xml")]
    };
    for modo in [Modo::Fecha, Modo::TipoFecha] {
        assert_eq!(
            de(modo),
            [
                Some(("2024-04-16".into(), Fuente::Nombre)),
                Some(("2025-02-10".into(), Fuente::Modificacion)),
                None,
            ]
        );
    }
    assert_eq!(de(Modo::Tipo), [None, None, None]);
}
