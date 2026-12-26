//! Las carpetas de la persona: las que se guardan enteras, las que se quedan sin nada, las
//! que no hay que tocar y las que en realidad son un programa.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::*;
use organizador_core::categorias::CARPETAS;
use organizador_core::controlador as ctl;
use organizador_core::historial::{self, Registro};
use organizador_core::nucleo::{
    self, aplicar, planificar, Modo, Opciones, OpcionesDeshacer, Plan, Reacomodar, Seguimiento,
};
use organizador_core::protegidos::Motivo;

fn plan(c: &Path, o: &Opciones) -> Plan {
    planificar(c, Modo::Tipo, o).expect("planificar")
}

fn juntando() -> Opciones {
    Opciones {
        juntar_carpetas: true,
        ..Opciones::default()
    }
}

fn rec() -> Opciones {
    Opciones {
        recursivo: true,
        ..Opciones::default()
    }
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

fn id(r: &Registro) -> String {
    r.id.clone().unwrap()
}

// ------------------------------------------------------------------ enteras

#[test]
fn junta_las_carpetas_sueltas_sin_desarmarlas() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("nota.txt"));
    mk(&c.join("Viaje/foto.jpg"));
    mk(&c.join("Viaje/dia 2/otra.jpg"));
    mk(&c.join("Facu/apunte.pdf"));
    fs::create_dir(c.join("Vacía")).unwrap();
    mk(&c.join("Juego/juego.exe"));
    mk(&c.join("Juego/motor.dll"));
    mk(&c.join("Web/.git/config"));
    mk(&c.join("2023/01-Enero/x.jpg"));
    mk(&c.join(".oculta/x.txt"));
    let antes = archivos(&c);

    // Sin pedirlo, quedan como están.
    let p = plan(&c, &Opciones::default());
    assert_eq!((p.len(), p.carpetas(), p.carpetas_sueltas), (1, 0, 6));

    let p = plan(&c, &juntando());
    assert_eq!((p.len(), p.carpetas(), p.carpetas_sueltas), (4, 3, 3));
    let motivos: Vec<(String, Motivo)> = p
        .omitidos
        .iter()
        .filter(|o| !o.motivo.discreto())
        .map(|o| (nombre(&o.ruta), o.motivo))
        .collect();
    assert_eq!(
        motivos,
        [
            ("Juego".to_string(), Motivo::Programa),
            ("Web".to_string(), Motivo::Proyecto)
        ]
    );
    let r = aplicar(&p, true).unwrap();
    assert!(r.fallos.is_empty(), "{:?}", r.fallos);
    for x in ["Facu/apunte.pdf", "Viaje/foto.jpg", "Viaje/dia 2/otra.jpg"] {
        assert!(c.join(CARPETAS).join(x).is_file(), "{x}");
    }
    assert!(c.join(CARPETAS).join("Vacía").is_dir());
    assert!(c.join("Juego/juego.exe").is_file() && c.join("Web/.git/config").is_file());
    // Otra vez no cambia nada, ni entrando en las subcarpetas.
    assert!(plan(&c, &juntando()).is_empty());
    let todo = plan(&c, &rec());
    assert!(todo.iter().all(|m| !m.origen.starts_with(c.join(CARPETAS))));

    let filas = historial::resumenes().unwrap().filas;
    assert_eq!((filas[0].total, filas[0].carpetas), (4, 3));
    let indice = historial::Indice::leer().unwrap();
    let (v, n) = indice.buscar("viaje", 9);
    assert_eq!(n, 1);
    assert!(v[0].es_carpeta && v[0].categoria == CARPETAS && v[0].sigue_ahi());

    let e = nucleo::ensayar_deshacer(&r);
    assert_eq!(
        (e.vuelven, e.no_estan, e.ocupados, e.cambiados),
        (4, 0, 0, 0)
    );
    let d = deshacer(&[id(&r)]);
    assert!(d.completa() && d.restaurados == 4, "{d:?}");
    assert_eq!(archivos(&c), antes);
    assert!(c.join("Vacía").is_dir() && !c.join(CARPETAS).exists());
}

#[test]
fn una_carpeta_entera_no_pisa_a_otra_ni_se_pierde() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("Carpetas/Viaje/vieja.jpg"));
    mk(&c.join("viaje/nueva.jpg"));
    let r = aplicar(&plan(&c, &juntando()), true).unwrap();
    assert_eq!(
        archivos(&c),
        ["Carpetas/Viaje/vieja.jpg", "Carpetas/viaje (1)/nueva.jpg"]
    );
    // El lugar original ahora lo ocupa otra: no se mezcla con ella.
    mk(&c.join("viaje/tercera.jpg"));
    let e = nucleo::ensayar_deshacer(&r);
    assert_eq!((e.vuelven, e.ocupados), (0, 1));
    let d = deshacer(&[id(&r)]);
    assert_eq!((d.restaurados, d.pendientes), (0, 1));
    assert_eq!(archivos(&c).len(), 3);
    let d = ctl::deshacer_ids(
        &[id(&r)],
        OpcionesDeshacer {
            con_otro_nombre: true,
        },
        &mut Seguimiento {
            avance: &mut |_, _| {},
            detener: &|| false,
        },
    )
    .unwrap();
    assert!(d.completa(), "{d:?}");
    assert_eq!(
        archivos(&c),
        [
            "Carpetas/Viaje/vieja.jpg",
            "viaje (1)/nueva.jpg",
            "viaje/tercera.jpg"
        ]
    );
}

#[test]
fn si_la_carpeta_desaparece_o_es_otra_cosa_se_avisa() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("A/x.txt"));
    mk(&c.join("B/x.txt"));
    let p = plan(&c, &juntando());
    fs::remove_dir_all(c.join("A")).unwrap();
    mk(&c.join("A"));
    let r = aplicar(&p, true).unwrap();
    assert_eq!((r.movimientos.len(), r.fallos.len()), (1, 1));
    assert!(c.join("A").is_file());
    assert_eq!(archivos(&c), ["A", "Carpetas/B/x.txt"]);
    // Al volver, si en su lugar hay un archivo con ese nombre, no se lo lleva por delante.
    fs::remove_dir_all(c.join("Carpetas/B")).unwrap();
    mk(&c.join("Carpetas/B"));
    let d = deshacer(&[id(&r)]);
    assert_eq!((d.restaurados, d.no_encontrados.len()), (0, 1));
    assert!(c.join("Carpetas/B").is_file());
}

#[test]
fn con_subcarpetas_elegidas_se_entra_en_unas_y_se_guardan_las_otras() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("Suelto/a.jpg"));
    mk(&c.join("Entera/b.jpg"));
    let o = Opciones {
        recursivo: true,
        subcarpetas: Some(["Suelto".to_string()].into()),
        ..juntando()
    };
    let p = plan(&c, &o);
    assert_eq!(p.se_vacian, [p.raiz.join("Suelto")]);
    let r = aplicar(&p, true).unwrap();
    assert_eq!(archivos(&c), ["Carpetas/Entera/b.jpg", "Imágenes/a.jpg"]);
    assert_eq!(r.carpetas_borradas.len(), 1);
    assert!(deshacer(&[id(&r)]).completa());
    assert_eq!(archivos(&c), ["Entera/b.jpg", "Suelto/a.jpg"]);
}

#[test]
fn no_se_lleva_una_carpeta_que_contiene_algo_que_no_hay_que_tocar() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("Trabajo/Vigilada/x.txt"));
    mk(&c.join("Otra/x.txt"));
    let o = Opciones {
        no_tocar: vec![plan(&c, &Opciones::default()).raiz.join("Trabajo/Vigilada")],
        ..juntando()
    };
    let p = plan(&c, &o);
    assert_eq!((p.len(), nombre(&p[0].origen).as_str()), (1, "Otra"));
}

/// Deshacer fuera de orden perdería el rastro de lo que se movió después.
#[test]
fn lo_que_se_ordeno_dentro_de_una_carpeta_guardada_se_deshace_antes() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("Viaje/foto.jpg"));
    // Primero se ordena la carpeta por dentro; después se guarda; después otra vez adentro.
    let uno = aplicar(&plan(&c.join("Viaje"), &Opciones::default()), true).unwrap();
    let dos = aplicar(&plan(&c, &juntando()), true).unwrap();
    mk(&c.join("Carpetas/Viaje/nota.txt"));
    let tres = aplicar(&plan(&c.join("Carpetas/Viaje"), &Opciones::default()), true).unwrap();
    assert_eq!(
        archivos(&c),
        [
            "Carpetas/Viaje/Documentos/nota.txt",
            "Carpetas/Viaje/Imágenes/foto.jpg"
        ]
    );
    assert_eq!(ctl::dependientes(&id(&tres)).unwrap(), Vec::<String>::new());
    assert_eq!(ctl::dependientes(&id(&dos)).unwrap(), [id(&tres)]);
    assert_eq!(ctl::dependientes(&id(&uno)).unwrap(), [id(&tres), id(&dos)]);
    assert!(!deshacer(&[id(&uno)]).completa());
    let d = deshacer(&[id(&uno), id(&dos), id(&tres)]);
    assert!(d.completa(), "{d:?}");
    assert_eq!(archivos(&c), ["Viaje/foto.jpg", "Viaje/nota.txt"]);
}

/// Si se deshiciera primero la otra, la carpeta se volvería a crear y la guardada ya no podría
/// volver a su lugar.
#[test]
fn una_carpeta_guardada_vuelve_antes_que_lo_que_habia_salido_de_ella() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("Viaje/foto.jpg"));
    mk(&c.join("Viaje/.nota"));
    let o = Opciones {
        recursivo: true,
        ..Opciones::default()
    };
    let uno = aplicar(&plan(&c, &o), true).unwrap();
    let dos = aplicar(&plan(&c, &juntando()), true).unwrap();
    assert_eq!(archivos(&c), ["Carpetas/Viaje/.nota", "Imágenes/foto.jpg"]);
    assert_eq!(ctl::dependientes(&id(&uno)).unwrap(), [id(&dos)]);
    assert!(!deshacer(&[id(&uno)]).completa());
    assert!(deshacer(&[id(&dos)]).completa());
    assert!(deshacer(&[id(&uno)]).completa());
    assert_eq!(archivos(&c), ["Viaje/.nota", "Viaje/foto.jpg"]);
}

#[test]
fn un_corte_a_la_mitad_tambien_recuerda_las_carpetas() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["A", "B", "C"] {
        mk(&c.join(n).join("x.txt"));
    }
    let p = plan(&c, &juntando());
    let mut hechos = 0;
    // Se corta la luz después de la segunda: no se llega a cerrar nada.
    let corte = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        nucleo::aplicar_con(
            &p,
            nucleo::Ejecucion {
                guardar: true,
                ..Default::default()
            },
            &mut |a, b| {
                hechos += 1;
                assert!(hechos < 3, "corte");
                nucleo::mover_archivo(a, b)
            },
        )
    }));
    assert!(corte.is_err());
    let r = historial::recuperar().unwrap();
    assert_eq!(r.interrumpidas.len(), 1);
    assert_eq!(
        (r.interrumpidas[0].movidos, r.interrumpidas[0].planificados),
        (2, 3)
    );
    assert!(deshacer(&[r.interrumpidas[0].id.clone()]).completa());
    assert_eq!(archivos(&c), ["A/x.txt", "B/x.txt", "C/x.txt"]);
}

// ------------------------------------------------------------------ se vacían

#[test]
fn dice_que_carpetas_se_van_a_quitar() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("Álbum/2023/a.jpg"));
    mk(&c.join("Álbum/2024/b.jpg"));
    mk(&c.join("Mixta/a.txt"));
    mk(&c.join("Mixta/Chrome.lnk"));
    mk(&c.join("Mixta/adentro/z.pdf"));
    mk(&c.join("Imágenes/ya.jpg"));
    fs::create_dir_all(c.join("Vacía desde antes")).unwrap();
    let p = plan(&c, &rec());
    let relativas = |p: &Plan| -> Vec<PathBuf> {
        p.se_vacian
            .iter()
            .map(|x| x.strip_prefix(&p.raiz).unwrap().to_path_buf())
            .collect()
    };
    assert_eq!(
        relativas(&p),
        [Path::new("Mixta").join("adentro"), PathBuf::from("Álbum")]
    );
    // «Mixta» y la que ya estaba vacía se quedan.
    assert_eq!(p.carpetas_sueltas, 2);
    // Si se saca una foto del plan, su álbum ya no queda vacío.
    let sin = p.solo(|m| nombre(&m.origen) != "a.jpg");
    assert_eq!(relativas(&sin), [Path::new("Mixta").join("adentro")]);
    let r = aplicar(&p, true).unwrap();
    assert_eq!(r.carpetas_borradas.len(), 4);
    assert!(!c.join("Álbum").exists() && c.join("Vacía desde antes").is_dir());
    assert!(deshacer(&[id(&r)]).completa());
    assert!(c.join("Álbum/2023/a.jpg").is_file());
}

/// Dos operaciones usan la misma carpeta y se deshacen en el orden que no es.
#[test]
fn no_quedan_carpetas_vacias_al_deshacer_en_otro_orden() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let uno = aplicar(&plan(&c, &Opciones::default()), true).unwrap();
    mk(&c.join("b.jpg"));
    let dos = aplicar(&plan(&c, &Opciones::default()), true).unwrap();
    assert!(deshacer(&[id(&uno)]).completa());
    assert_eq!(archivos(&c), ["Imágenes/b.jpg", "a.jpg"]);
    let d = deshacer(&[id(&dos)]);
    assert!(d.completa());
    assert_eq!(archivos(&c), ["a.jpg", "b.jpg"]);
    assert!(!c.join("Imágenes").exists());
    // Una carpeta que la persona ya tenía vacía no se toca.
    fs::create_dir(c.join("PDF")).unwrap();
    mk(&c.join("x.pdf"));
    let tres = aplicar(&plan(&c, &Opciones::default()), true).unwrap();
    assert!(deshacer(&[id(&tres)]).completa());
    assert!(c.join("PDF").is_dir());
}

// ------------------------------------------------------------------ no son para ordenar

#[test]
fn avisa_si_la_carpeta_es_un_programa_o_un_proyecto() {
    let env = Entorno::nuevo();
    for (n, dentro, motivo) in [
        (
            "juego",
            &["Juego.exe", "motor.dll", "leeme.txt"][..],
            Some(Motivo::Programa),
        ),
        ("app", &["unins000.exe", "datos.db"], Some(Motivo::Programa)),
        (
            "web",
            &["package.json", "index.html"],
            Some(Motivo::Proyecto),
        ),
        (
            "edición",
            &["Boda.prproj", "clip.mp4"],
            Some(Motivo::Proyecto),
        ),
        ("instaladores", &["Zoom.exe", "Chrome.exe"], None),
        ("pendrive", &["autorun.inf", "informe.docx"], None),
        ("fotos", &["a.jpg", "b.jpg"], None),
    ] {
        let c = env.tmp.path().join(n);
        for d in dentro {
            mk(&c.join(d));
        }
        let p = plan(&c, &Opciones::default());
        assert_eq!(p.parece, motivo, "{n}");
        assert_eq!(p.solo(|_| true).parece, motivo);
    }
}

/// En Descargas o en el Escritorio es normal tener de todo.
#[cfg(target_os = "linux")]
#[test]
fn las_carpetas_personales_no_se_confunden_ni_se_mueven() {
    let env = Entorno::nuevo();
    let casa = env.tmp.path().join("casa");
    env.con_home(&casa);
    las_personales_quedan(&casa);
}

/// Hay quien muda sus carpetas a otro disco y deja un enlace: siguen siendo las suyas aunque
/// se llegue por el otro lado.
#[cfg(target_os = "linux")]
#[test]
fn las_carpetas_personales_detras_de_un_enlace() {
    let env = Entorno::nuevo();
    let casa = env.tmp.path().join("otro disco");
    fs::create_dir_all(&casa).unwrap();
    let enlace = env.tmp.path().join("casa");
    std::os::unix::fs::symlink(&casa, &enlace).unwrap();
    env.con_home(&enlace);
    las_personales_quedan(&casa);
}

#[cfg(target_os = "linux")]
fn las_personales_quedan(casa: &Path) {
    std::env::remove_var("XDG_CONFIG_HOME");
    crear(
        &casa.join(".config/user-dirs.dirs"),
        "XDG_DOWNLOAD_DIR=\"$HOME/Nube/Bajadas\"\nXDG_DOCUMENTS_DIR=\"$HOME/Nube/Papeles\"\n",
        None,
    );
    let bajadas = casa.join("Nube/Bajadas");
    for n in ["Juego.exe", "motor.dll", "package.json"] {
        mk(&bajadas.join(n));
    }
    mk(&casa.join("Nube/Papeles/carta.docx"));
    mk(&casa.join("Nube/Fotos/a.jpg"));
    mk(&casa.join("Nube/suelto.pdf"));
    assert_eq!(plan(&bajadas, &Opciones::default()).parece, None);

    for o in [rec(), juntando()] {
        let p = plan(&casa.join("Nube"), &o);
        let quietas: Vec<_> = p
            .omitidos
            .iter()
            .filter(|x| x.motivo == Motivo::Personal)
            .map(|x| nombre(&x.ruta))
            .collect();
        assert_eq!(quietas, ["Bajadas", "Papeles"]);
        aplicar(&p, true).unwrap();
        assert!(casa.join("Nube/Papeles/carta.docx").is_file());
        assert!(bajadas.join("Juego.exe").is_file());
    }
}

// ------------------------------------------------------------------ nombres

/// Las carpetas que vienen de una Mac guardan las tildes de otra forma: se ven iguales, y
/// sería un lío tener dos «Imágenes».
#[test]
fn usa_la_carpeta_que_ya_esta_aunque_este_escrita_distinto() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let mac = "Ima\u{301}genes";
    mk(&c.join(mac).join("vieja.jpg"));
    mk(&c.join("nueva.jpg"));
    let p = plan(&c, &Opciones::default());
    assert_eq!(p.carpetas_sueltas, 0);
    let r = aplicar(&p, true).unwrap();
    assert!(r.carpetas_creadas.is_empty() || cfg!(target_os = "macos"));
    assert_eq!(fs::read_dir(&c).unwrap().count(), 1);
    assert!(c.join(mac).join("nueva.jpg").is_file());
    assert!(plan(&c, &rec()).is_empty());
    let todo = Opciones {
        reacomodar: Reacomodar::Todo,
        ..Opciones::default()
    };
    assert!(plan(&c, &todo).is_empty());
}

#[test]
fn respeta_las_mayusculas_de_la_carpeta_que_ya_esta() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    fs::create_dir(c.join("MÚSICA")).unwrap();
    mk(&c.join("tema.mp3"));
    aplicar(&plan(&c, &Opciones::default()), true).unwrap();
    assert_eq!(archivos(&c), ["MÚSICA/tema.mp3"]);
}

// ------------------------------------------------------------------ olvidar

#[test]
fn olvidar_borra_del_historial_y_no_toca_los_archivos() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let mut ids = Vec::new();
    for n in ["a.jpg", "b.jpg", "c.jpg"] {
        mk(&c.join(n));
        ids.push(id(&aplicar(&plan(&c, &Opciones::default()), true).unwrap()));
    }
    let antes = archivos(&c);
    historial::olvidar(&ids[1]).unwrap();
    assert!(historial::olvidar(&ids[1]).is_err());
    assert!(historial::olvidar("../../x").is_err());
    let quedan: Vec<String> = historial::listar().unwrap().iter().map(id).collect();
    assert_eq!(quedan, [ids[0].clone(), ids[2].clone()]);
    // También se va lo que no se puede leer.
    fs::write(
        historial::directorio_historial().unwrap().join("roto.json"),
        "{",
    )
    .unwrap();
    assert_eq!(historial::olvidar_todo().unwrap(), 3);
    assert!(historial::resumenes().unwrap().filas.is_empty());
    assert!(historial::resumenes().unwrap().ilegibles.is_empty());
    assert_eq!(archivos(&c), antes);
}
