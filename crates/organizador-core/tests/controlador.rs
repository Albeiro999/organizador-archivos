//! Varias carpetas a la vez.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use organizador_core::controlador::{self as ctl, Aplicacion};
use organizador_core::historial::{self, TipoOperacion};
use organizador_core::nucleo::{
    planificar, validar_carpeta, Modo, Opciones, OpcionesDeshacer, Plan, Seguimiento,
};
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

fn devolver(id: &str, ruta: &Path) -> Result<ctl::Devolucion, Error> {
    ctl::devolver_uno(id, ruta, OpcionesDeshacer::default())
}

/// La carpeta de trabajo como queda escrita en el historial: la de los temporales puede estar
/// detrás de un enlace, y en Windows tener un nombre corto.
fn carpeta_real(env: &Entorno) -> PathBuf {
    validar_carpeta(&env.carpeta()).unwrap()
}

#[test]
fn devolver_un_solo_archivo_y_despues_el_resto() {
    let env = Entorno::nuevo();
    let c = carpeta_real(&env);
    for n in ["a.jpg", "b.jpg", "c.pdf"] {
        mk(&c.join(n));
    }
    let id = aplicar(&planes(&[&c])).ids().remove(0);
    let d = devolver(&id, &c.join("PDF/c.pdf")).unwrap();
    assert!(d.completa());
    assert_eq!((d.restaurados, d.ids.as_slice()), (1, &[id.clone()][..]));
    // Su carpeta quedó vacía y la había creado el programa.
    assert!(!c.join("PDF").exists());
    assert_eq!(archivos(&c), ["Imágenes/a.jpg", "Imágenes/b.jpg", "c.pdf"]);
    let fila = |i: usize| historial::resumenes().unwrap().filas[i].clone();
    assert_eq!((fila(0).quedan, fila(0).total), (2, 3));
    assert_eq!(fila(0).estado, historial::Estado::DeshechaEnParte);
    // Dos veces no.
    assert!(matches!(
        devolver(&id, &c.join("PDF/c.pdf")),
        Err(Error::OperacionInvalida(_))
    ));
    let d = deshacer(std::slice::from_ref(&id));
    assert!(d.completa());
    assert_eq!(d.restaurados, 2);
    assert_eq!(archivos(&c), ["a.jpg", "b.jpg", "c.pdf"]);
    assert_eq!(fila(0).estado, historial::Estado::Deshecha);
}

#[test]
fn devolver_uno_por_uno_termina_de_deshacer() {
    let env = Entorno::nuevo();
    let c = carpeta_real(&env);
    mk(&c.join("a.jpg"));
    mk(&c.join("b.jpg"));
    let id = aplicar(&planes(&[&c])).ids().remove(0);
    for n in ["b.jpg", "a.jpg"] {
        let d = devolver(&id, &c.join("Imágenes").join(n)).unwrap();
        assert_eq!(d.restaurados, 1);
    }
    assert_eq!(archivos(&c), ["a.jpg", "b.jpg"]);
    assert!(historial::cargar(&id).unwrap().deshecha);
}

#[test]
fn devolver_uno_cuando_algo_cambio() {
    let env = Entorno::nuevo();
    let c = carpeta_real(&env);
    for n in ["a.jpg", "b.jpg", "c.jpg"] {
        mk(&c.join(n));
    }
    let id = aplicar(&planes(&[&c])).ids().remove(0);
    let en = |n: &str| c.join("Imágenes").join(n);
    // Su lugar está ocupado: no pisa, y se puede insistir con otro nombre.
    crear(&c.join("a.jpg"), "otra", None);
    let d = devolver(&id, &en("a.jpg")).unwrap();
    assert_eq!((d.restaurados, d.pendientes, d.saltados.len()), (0, 1, 1));
    assert_eq!(historial::cargar(&id).unwrap().movimientos.len(), 3);
    let con_otro = OpcionesDeshacer {
        con_otro_nombre: true,
    };
    let d = ctl::devolver_uno(&id, &en("a.jpg"), con_otro).unwrap();
    assert_eq!((d.restaurados, d.renombrados.len()), (1, 1));
    assert_eq!(leer(&c.join("a.jpg")), "otra");
    assert!(c.join("a (1).jpg").exists());
    // Ya no está donde se guardó.
    std::fs::remove_file(en("b.jpg")).unwrap();
    let d = devolver(&id, &en("b.jpg")).unwrap();
    assert_eq!((d.restaurados, d.no_encontrados.len()), (0, 1));
    // El tercero sigue ahí, y es lo único que queda por deshacer.
    let r = historial::cargar(&id).unwrap();
    assert_eq!((r.movimientos.len(), r.devueltos, r.total()), (1, 1, 3));
    assert!(en("c.jpg").exists() && !r.deshecha);
}

/// Si una operación más nueva volvió a mover otro de los archivos, eso no traba a este.
#[test]
fn devolver_uno_solo_mira_lo_que_paso_con_ese() {
    let env = Entorno::nuevo();
    let c = carpeta_real(&env);
    mk(&c.join("a.jpg"));
    mk(&c.join("b.jpg"));
    let id = aplicar(&planes(&[&c])).ids().remove(0);
    let imagenes = c.join("Imágenes");
    let por_fecha = planificar(&imagenes, Modo::Fecha, &Opciones::default()).unwrap();
    let mut solo_a = por_fecha.clone();
    solo_a.movimientos.retain(|m| m.origen.ends_with("a.jpg"));
    assert_eq!(aplicar(&[solo_a]).movidos(), 1);
    assert!(matches!(
        devolver(&id, &imagenes.join("a.jpg")),
        Err(Error::OperacionInvalida(_))
    ));
    assert_eq!(
        devolver(&id, &imagenes.join("b.jpg")).unwrap().restaurados,
        1
    );
    assert!(c.join("b.jpg").exists());
}

/// Un viaje o el cambio de hora: lo último que se hizo tiene que seguir siendo lo último.
#[test]
fn si_se_atrasa_el_reloj_se_deshace_en_orden() {
    let env = Entorno::nuevo();
    let c = carpeta_real(&env);
    mk(&c.join("a.pdf"));
    let mut uno = aplicar(&planes(&[&c])).registros.remove(0);
    historial::olvidar(uno.id.as_deref().unwrap()).unwrap();
    let tarde = chrono::Local::now().naive_local() + chrono::TimeDelta::hours(3);
    uno.id = Some(tarde.format("%Y%m%d-%H%M%S-%3f").to_string());
    uno.fecha = tarde.format("%Y-%m-%dT%H:%M:%S").to_string();
    historial::actualizar(&uno).unwrap();

    let p = planificar(c.join("PDF"), Modo::Fecha, &Opciones::default()).unwrap();
    let dos = aplicar(&[p]).ids().remove(0);
    let ultimo = historial::ultimo().unwrap().unwrap();
    assert_eq!(ultimo.id.as_ref(), Some(&dos));
    assert_eq!(
        ctl::dependientes(&uno.id.unwrap()).unwrap(),
        std::slice::from_ref(&dos)
    );
    assert!(deshacer(&[dos]).completa());
    let uno = historial::ultimo().unwrap().unwrap();
    assert!(deshacer(&[uno.id.unwrap()]).completa());
    assert_eq!(archivos(&c), ["a.pdf"]);
}
