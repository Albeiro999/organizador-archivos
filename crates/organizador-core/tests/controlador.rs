//! Varias carpetas a la vez.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use organizador_core::controlador::{self as ctl, Aplicacion};
use organizador_core::historial::{self, TipoOperacion};
use organizador_core::nucleo::{planificar, Modo, Opciones, OpcionesDeshacer, Plan, Seguimiento};
use organizador_core::Error;

fn planes(carpetas: &[&PathBuf]) -> Vec<Plan> {
    carpetas
        .iter()
        .map(|c| planificar(c, Modo::Tipo, &Opciones::default()).unwrap())
        .collect()
}

fn aplicar(planes: &[Plan]) -> Aplicacion {
    ctl::aplicar_planes(planes, TipoOperacion::Orden, None)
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

#[test]
fn varias_carpetas_quedan_en_un_lote_y_se_deshacen_juntas() {
    let env = Entorno::nuevo();
    let [a, b, vacia] = ["a", "b", "vacia"].map(|n| env.tmp.path().join(n));
    mk(&a.join("1.jpg"));
    mk(&a.join("2.jpg"));
    mk(&b.join("3.pdf"));
    std::fs::create_dir_all(&vacia).unwrap();
    let p = planes(&[&a, &vacia, &b]);
    let mut avances = Vec::new();
    let r = ctl::aplicar_planes(
        &p,
        TipoOperacion::Orden,
        Some(Seguimiento {
            avance: &mut |h, t| avances.push((h, t)),
            detener: &|| false,
        }),
    );
    assert_eq!(avances, [(1, 3), (2, 3), (3, 3)]);
    assert_eq!((r.movidos(), r.ids().len()), (3, 2));
    assert!(r.errores.is_empty() && r.corte().is_none() && r.error_historial().is_none());
    let filas = historial::resumenes().unwrap().filas;
    assert!(filas[0].lote.is_some() && filas[0].lote == filas[1].lote);
    let d = deshacer(&r.ids());
    assert!(d.completa());
    assert_eq!((d.restaurados, d.ids.len()), (3, 2));
    assert_eq!(archivos(env.tmp.path()), ["a/1.jpg", "a/2.jpg", "b/3.pdf"]);
}

#[test]
fn una_sola_carpeta_no_es_un_lote() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let r = aplicar(&planes(&[&c]));
    assert!(r.registros[0].lote.is_none());
}

#[test]
fn si_no_hay_nada_para_mover_no_queda_registro() {
    let env = Entorno::nuevo();
    let r = aplicar(&planes(&[&env.carpeta()]));
    assert_eq!(r.movidos(), 0);
    assert!(r.registros.is_empty());
    assert!(historial::listar().unwrap().is_empty());
}

#[test]
fn una_carpeta_dentro_de_otra_no_se_cuenta_dos_veces() {
    let env = Entorno::nuevo();
    let madre = env.carpeta();
    let hija = madre.join("viaje");
    mk(&madre.join("a.jpg"));
    mk(&hija.join("b.jpg"));
    let recursivo = Opciones {
        recursivo: true,
        ..Opciones::default()
    };
    let mut p = vec![
        planificar(&madre, Modo::Tipo, &recursivo).unwrap(),
        planificar(&hija, Modo::Tipo, &recursivo).unwrap(),
    ];
    assert_eq!((p[0].len(), p[1].len()), (2, 1));
    assert_eq!(ctl::quitar_repetidos(&mut p), 1);
    assert_eq!((p[0].len(), p[1].len()), (2, 0));
    let r = aplicar(&p);
    assert_eq!(r.movidos(), 2);
    assert_eq!(r.fallos().count(), 0);
}

#[test]
fn ids_repetidos_inexistentes_y_ya_deshechos() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let id = aplicar(&planes(&[&c])).ids().remove(0);
    let d = deshacer(&[id.clone(), id.clone(), "nada".to_string()]);
    assert_eq!((d.restaurados, d.ids.len(), d.errores.len()), (1, 1, 1));
    assert_eq!(
        d.errores[0].1.to_string(),
        "No existe ninguna operación con ID 'nada'."
    );
    let d = deshacer(std::slice::from_ref(&id));
    assert!(matches!(d.errores[0].1, Error::OperacionInvalida(_)));
    assert_eq!(
        d.errores[0].1.to_string(),
        format!("La operación {id} ya fue deshecha.")
    );
}

#[test]
fn si_una_carpeta_falla_las_otras_siguen() {
    let env = Entorno::nuevo();
    let [a, b] = ["a", "b"].map(|n| env.tmp.path().join(n));
    mk(&a.join("1.jpg"));
    mk(&b.join("2.jpg"));
    let p = planes(&[&a, &b]);
    std::fs::remove_file(a.join("1.jpg")).unwrap();
    let r = aplicar(&p);
    assert_eq!((r.movidos(), r.fallos().count()), (1, 1));
    assert_eq!(r.ids().len(), 1);
    assert!(b.join("Imágenes/2.jpg").exists());
}

#[test]
fn se_puede_usar_desde_un_hilo_de_trabajo() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let p = planes(&[&c]);
    let n = std::thread::spawn(move || aplicar(&p).movidos())
        .join()
        .unwrap();
    assert_eq!(n, 1);
    assert!(Path::new(&c.join("Imágenes/a.jpg")).exists());
}
