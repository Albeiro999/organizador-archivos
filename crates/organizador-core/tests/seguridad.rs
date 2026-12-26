//! Lo peor que puede pasar mientras se mueven archivos: cortes, discos que se desconectan,
//! otra ventana trabajando, historial que no se puede escribir.

mod common;

use std::fs;
use std::io;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use common::*;
use organizador_core::controlador as ctl;
use organizador_core::disco::Bloqueo;
use organizador_core::historial::{self, Corte, Registro, TipoOperacion};
use organizador_core::nucleo::{
    self, aplicar, aplicar_con, ejecutar, ensayar_deshacer, planificar, Ejecucion, Modo, Opciones,
    OpcionesDeshacer, Plan, Seguimiento,
};
use organizador_core::textos::ClaseFallo;
use organizador_core::Error;

fn tipo(c: &Path) -> Plan {
    planificar(c, Modo::Tipo, &Opciones::default()).expect("planificar")
}

fn guardando<'a>() -> Ejecucion<'a> {
    Ejecucion {
        guardar: true,
        ..Ejecucion::default()
    }
}

/// Ordena y «se corta la luz» después de `n` movimientos: el diario queda sin cerrar.
fn cortar_despues_de(plan: &Plan, n: usize) {
    let mut hechos = 0;
    let mut mover = |o: &Path, d: &Path| -> io::Result<()> {
        assert!(hechos < n, "corte simulado");
        hechos += 1;
        nucleo::mover_archivo(o, d)
    };
    let previo = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let r = catch_unwind(AssertUnwindSafe(|| {
        aplicar_con(plan, guardando(), &mut mover)
    }));
    std::panic::set_hook(previo);
    assert!(r.is_err(), "tenía que cortarse");
}

fn diarios(env: &Entorno) -> Vec<String> {
    let d = env.home_org.path().join("historial");
    nombres(&d)
        .into_iter()
        .filter(|n| n.ends_with(".encurso"))
        .collect()
}

fn deshacer_todo(r: &Registro) -> ctl::Devolucion {
    ctl::deshacer_ids(
        &[r.id.clone().unwrap()],
        OpcionesDeshacer::default(),
        &mut Seguimiento {
            avance: &mut |_, _| {},
            detener: &|| false,
        },
    )
    .unwrap()
}

// ------------------------------------------------------------ cortes

#[test]
fn un_corte_a_la_mitad_se_puede_deshacer() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for i in 0..10 {
        crear(&c.join(format!("f{i}.jpg")), &i.to_string(), None);
    }
    let antes = archivos(&c);
    cortar_despues_de(&tipo(&c), 4);
    assert_eq!(diarios(&env).len(), 1);
    assert!(historial::listar().unwrap().is_empty());

    let r = historial::recuperar().unwrap();
    assert_eq!(r.interrumpidas.len(), 1);
    assert_eq!(r.interrumpidas[0].movidos, 4);
    assert_eq!(r.interrumpidas[0].planificados, 10);
    assert!(diarios(&env).is_empty(), "el diario ya no hace falta");

    let reg = historial::ultimo().unwrap().expect("quedó en el historial");
    assert_eq!(reg.corte, Some(Corte::Interrumpida));
    assert_eq!(reg.movimientos.len(), 4);
    let d = deshacer_todo(&reg);
    assert!(d.completa());
    assert_eq!(d.restaurados, 4);
    assert_eq!(archivos(&c), antes);
    assert!(!c.join("Imágenes").exists());
}

#[test]
fn un_corte_antes_de_empezar_no_deja_rastro() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    cortar_despues_de(&tipo(&c), 0);
    let r = historial::recuperar().unwrap();
    assert!(r.interrumpidas.is_empty() && diarios(&env).is_empty());
    assert!(historial::listar().unwrap().is_empty());
    assert_eq!(nombres(&c), ["a.jpg"], "ni una carpeta vacía");
}

#[test]
fn un_corte_despues_de_mover_todo_no_pierde_el_deshacer() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("sub/b.pdf"));
    // El último «movimiento» se corta: los dos anteriores ya están hechos.
    mk(&c.join("z.zip"));
    let o = Opciones {
        recursivo: true,
        ..Opciones::default()
    };
    cortar_despues_de(&planificar(&c, Modo::Tipo, &o).unwrap(), 2);
    // La persona sigue usando la carpeta antes de volver a abrir el programa.
    crear(&c.join("Imágenes/a.jpg"), "editada", None);
    assert_eq!(historial::recuperar().unwrap().interrumpidas.len(), 1);
    let d = deshacer_todo(&historial::ultimo().unwrap().unwrap());
    assert_eq!(d.restaurados, 2);
    assert_eq!(d.cambiados, 1);
    assert_eq!(archivos(&c), ["a.jpg", "sub/b.pdf", "z.zip"]);
}

#[test]
fn si_el_diario_quedo_a_medio_escribir_no_se_habia_movido_nada() {
    let env = Entorno::nuevo();
    let d = env.home_org.path().join("historial");
    fs::create_dir_all(&d).unwrap();
    fs::write(
        d.join("20260101-000000-000.encurso"),
        "{\"diario\":1,\"regi",
    )
    .unwrap();
    let r = historial::recuperar().unwrap();
    assert!(r.interrumpidas.is_empty());
    assert!(nombres(&d).is_empty());
}

#[test]
fn un_corte_en_un_disco_desconectado_espera_a_que_vuelva() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("b.jpg"));
    cortar_despues_de(&tipo(&c), 1);
    let guardada = env.tmp.path().join("desconectado");
    fs::rename(&c, &guardada).unwrap();
    let r = historial::recuperar().unwrap();
    assert_eq!(r.sin_revisar.len(), 1);
    assert!(r.interrumpidas.is_empty());
    assert_eq!(diarios(&env).len(), 1, "no se descarta");
    fs::rename(&guardada, &c).unwrap();
    assert_eq!(historial::recuperar().unwrap().interrumpidas.len(), 1);
}

#[test]
fn recuperar_no_toca_una_operacion_en_curso() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let p = tipo(&c);
    let mut durante = None;
    let mut mover = |o: &Path, d: &Path| -> io::Result<()> {
        // Como si otra ventana se abriera justo ahora.
        durante = Some(historial::recuperar().unwrap());
        nucleo::mover_archivo(o, d)
    };
    let reg = aplicar_con(&p, guardando(), &mut mover).unwrap();
    assert_eq!(durante, Some(historial::Recuperacion::default()));
    assert!(reg.id.is_some() && reg.error_historial.is_none());
    assert_eq!(historial::listar().unwrap().len(), 1);
    assert!(diarios(&env).is_empty());
}

/// Si después de un corte se sigue moviendo sin haber abierto el programa de nuevo, no se
/// pierde de dónde había salido cada uno.
#[test]
fn un_corte_se_anota_antes_de_volver_a_mover() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let viejo = ts(2024, 5, 3);
    for n in ["a.jpg", "b.jpg", "c.jpg"] {
        crear(&c.join(n), n, Some(viejo));
    }
    cortar_despues_de(&tipo(&c), 2);
    // Pasar a «por fecha» se lleva los dos que ya estaban en Imágenes.
    let o = Opciones {
        reacomodar: nucleo::Reacomodar::Todo,
        ..Opciones::default()
    };
    let p = planificar(&c, Modo::Fecha, &o).unwrap();
    assert_eq!(aplicar(&p, true).unwrap().movimientos.len(), 3);
    assert!(diarios(&env).is_empty());

    let ids: Vec<String> = historial::listar()
        .unwrap()
        .into_iter()
        .filter_map(|r| r.id)
        .collect();
    assert_eq!(ids.len(), 2);
    assert_eq!(ctl::dependientes(&ids[0]).unwrap(), [ids[1].clone()]);
    for id in ids.iter().rev() {
        let r = historial::cargar_exacto(id).unwrap();
        assert!(deshacer_todo(&r).completa());
    }
    assert_eq!(archivos(&c), ["a.jpg", "b.jpg", "c.jpg"]);
}

/// Lo mismo al deshacer: la que se cortó puede haber movido otra vez los de esta.
#[test]
fn un_corte_se_anota_antes_de_deshacer() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("a.jpg"), "a", Some(ts(2024, 5, 3)));
    crear(&c.join("z.jpg"), "z", Some(ts(2024, 5, 3)));
    let uno = aplicar(&tipo(&c), true).unwrap();
    crear(&c.join("b.jpg"), "b", Some(ts(2024, 5, 3)));
    let o = Opciones {
        reacomodar: nucleo::Reacomodar::Todo,
        ..Opciones::default()
    };
    let p = planificar(&c, Modo::Fecha, &o).unwrap();
    let cual = p.iter().position(|m| m.origen.ends_with("Imágenes/a.jpg"));
    cortar_despues_de(&p, cual.unwrap() + 1);
    let d = deshacer_todo(&uno);
    assert!(d.no_encontrados.is_empty(), "{d:?}");
    assert!(d.errores[0].1.to_string().contains("Deshacé primero"));
    assert_eq!(
        historial::listar().unwrap().len(),
        2,
        "{env:?}",
        env = diarios(&env)
    );
}

/// La vista previa puede ser de antes de que otro guardara algunos.
#[test]
fn despues_de_un_corte_no_cuenta_los_que_habia_llevado_otro() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["a.jpg", "b.jpg", "c.jpg"] {
        mk(&c.join(n));
    }
    let p = tipo(&c);
    let mut otro = p.clone();
    otro.movimientos.truncate(1);
    aplicar(&otro, true).unwrap();
    cortar_despues_de(&p, 1);
    let r = historial::recuperar().unwrap();
    assert_eq!(r.interrumpidas[0].movidos, 1);
    let ultima = historial::ultimo().unwrap().unwrap();
    assert_eq!(nombre(Path::new(&ultima.movimientos[0].origen)), "b.jpg");
    drop(env);
}

/// El corte justo entre escribir el registro y borrar el diario.
#[test]
fn si_solo_falto_borrar_el_diario_no_se_da_por_cortada() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let dir = env.home_org.path().join("historial");
    let mut diario = None;
    let mut mover = |o: &Path, d: &Path| -> io::Result<()> {
        let n = nombres(&dir).remove(0);
        diario = Some((dir.join(&n), fs::read(dir.join(&n)).unwrap()));
        nucleo::mover_archivo(o, d)
    };
    let reg = aplicar_con(&tipo(&c), guardando(), &mut mover).unwrap();
    let (ruta, texto) = diario.unwrap();
    fs::write(ruta, texto).unwrap();
    fs::write(dir.join(".x.json.abc123.tmp"), "a medio escribir").unwrap();
    assert!(historial::recuperar().unwrap().interrumpidas.is_empty());
    assert_eq!(nombres(&dir).len(), 1, "no queda ningún resto");
    let quedo = historial::cargar_exacto(reg.id.as_deref().unwrap()).unwrap();
    assert_eq!((quedo.corte, quedo.movimientos.len()), (None, 1));
}

/// En el lugar del original puede haber otra cosa cuando se averigua hasta dónde se llegó.
#[test]
fn despues_de_un_corte_reconoce_lo_movido_aunque_el_lugar_se_haya_ocupado() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let viejo = Some(ts(2024, 5, 3));
    crear(&c.join("Carpetas"), "un archivo que se llama así", viejo);
    crear(&c.join("a.jpg"), "a", viejo);
    crear(&c.join("z.jpg"), "z", viejo);
    mk(&c.join("Viaje/x.txt"));
    let antes = archivos(&c);
    let o = Opciones {
        juntar_carpetas: true,
        ..Opciones::default()
    };
    let p = planificar(&c, Modo::Tipo, &o).unwrap();
    cortar_despues_de(&p, 3);
    let mas_nuevo = crear(&c.join("a.jpg"), "otra foto", None);
    assert!(c.join("Carpetas").is_dir(), "ya se había creado");
    let r = historial::recuperar().unwrap();
    assert_eq!(r.interrumpidas[0].movidos, 3);
    fs::remove_file(mas_nuevo).unwrap();
    let ultima = historial::ultimo().unwrap().unwrap();
    assert_eq!(deshacer_todo(&ultima).restaurados, 3);
    assert_eq!(archivos(&c), antes);
    drop(env);
}

/// Un proceso de verdad, matado de verdad.
#[test]
fn matar_el_proceso_no_pierde_nada() {
    const HIJO: &str = "ORGANIZADOR_PRUEBA_HIJO";
    if let Some(c) = std::env::var_os(HIJO) {
        // Este es el proceso hijo: ordena despacio para que haya tiempo de matarlo.
        let mut lento = |o: &Path, d: &Path| -> io::Result<()> {
            std::thread::sleep(Duration::from_millis(2));
            nucleo::mover_archivo(o, d)
        };
        let _ = aplicar_con(&tipo(Path::new(&c)), guardando(), &mut lento);
        return;
    }
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let total = 1500;
    for i in 0..total {
        crear(&c.join(format!("f{i}.jpg")), &i.to_string(), None);
    }
    let antes = archivos(&c);
    let mut hijo = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "matar_el_proceso_no_pierde_nada"])
        .env(HIJO, &c)
        .env("ORGANIZADOR_HOME", env.home_org.path())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let inicio = Instant::now();
    let movidos = || fs::read_dir(c.join("Imágenes")).map_or(0, Iterator::count);
    while movidos() < 40 && inicio.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(2));
    }
    hijo.kill().unwrap();
    hijo.wait().unwrap();
    let n = movidos();
    assert!(n >= 40 && n < total, "se movieron {n}");

    let r = historial::recuperar().unwrap();
    assert_eq!(r.interrumpidas[0].movidos, n);
    assert_eq!(r.interrumpidas[0].planificados, total);
    let d = deshacer_todo(&historial::ultimo().unwrap().unwrap());
    assert_eq!(d.restaurados, n);
    assert_eq!(archivos(&c), antes);
}

// ------------------------------------------------- historial imposible

#[test]
fn sin_historial_no_se_mueve_nada() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    // Hay un archivo donde tendría que ir la carpeta del historial.
    fs::write(env.home_org.path().join("historial"), "x").unwrap();
    let e = aplicar(&tipo(&c), true).unwrap_err();
    assert!(matches!(e, Error::SinHistorial(_)), "{e:?}");
    assert!(e.to_string().starts_with("No se movió ningún archivo"));
    assert_eq!(archivos(&c), ["a.jpg"]);
    assert!(!c.join("Imágenes").exists());
}

#[test]
fn si_no_se_puede_cerrar_el_registro_queda_el_diario() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let dir = env.home_org.path().join("historial");
    let mut estorbo = None;
    let mut mover = |o: &Path, d: &Path| -> io::Result<()> {
        // Ocupa con una carpeta el nombre que tendría el registro definitivo.
        let diario = nombres(&dir).into_iter().next().unwrap();
        let p = dir.join(diario.replace(".encurso", ".json"));
        fs::create_dir_all(p.join("x")).unwrap();
        estorbo = Some(p);
        nucleo::mover_archivo(o, d)
    };
    let reg = aplicar_con(&tipo(&c), guardando(), &mut mover).unwrap();
    assert!(reg.error_historial.is_some());
    assert_eq!(reg.movimientos.len(), 1);
    assert_eq!(diarios(&env).len(), 1);
    // Cuando se arregla el problema, la operación aparece y se puede deshacer.
    let estorbo = estorbo.unwrap();
    fs::rename(&estorbo, estorbo.with_extension("aparte")).unwrap();
    assert_eq!(historial::recuperar().unwrap().interrumpidas.len(), 1);
    assert_eq!(deshacer_todo(&reg).restaurados, 1);
}

// ------------------------------------------------------ dos a la vez

#[test]
fn dos_a_la_vez_no_se_pisan() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let reg = aplicar(&tipo(&c), true).unwrap();
    let bloqueo = Bloqueo::intentar(env.home_org.path()).unwrap().unwrap();
    let otro = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        drop(bloqueo);
    });
    // Espera a que la otra termine y después sigue.
    let t = Instant::now();
    assert_eq!(deshacer_todo(&reg).restaurados, 1);
    assert!(t.elapsed() >= Duration::from_millis(100));
    otro.join().unwrap();
}

/// El antivirus o una copia de seguridad pueden tener tomado un registro por un instante.
#[cfg(windows)]
#[test]
fn si_alguien_tiene_tomado_el_registro_se_insiste() {
    use std::os::windows::fs::OpenOptionsExt;
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let reg = aplicar(&tipo(&c), true).unwrap();
    let id = reg.id.clone().unwrap();
    let ruta = env
        .home_org
        .path()
        .join("historial")
        .join(format!("{id}.json"));
    // Primero nadie más puede leerlo; después, se puede leer pero no reemplazar.
    for compartir in [0, 1] {
        let tomado = fs::File::options()
            .read(true)
            .share_mode(compartir)
            .open(&ruta)
            .unwrap();
        std::thread::scope(|s| {
            s.spawn(move || {
                std::thread::sleep(Duration::from_millis(50));
                drop(tomado);
            });
            if compartir == 0 {
                assert_eq!(historial::listar().unwrap().len(), 1);
            } else {
                let d = deshacer_todo(&reg);
                assert_eq!((d.restaurados, d.error_historial), (1, None));
            }
        });
    }
    assert!(historial::cargar_exacto(&id).unwrap().deshecha);
}

/// La que tuvo que esperar a otra figura como posterior: deshacer va de la última a la primera.
#[test]
fn la_que_espero_figura_despues() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let p = tipo(&c);
    let bloqueo = Bloqueo::intentar(env.home_org.path()).unwrap().unwrap();
    let antes = historial::ahora_iso();
    let (r, hasta) = std::thread::scope(|s| {
        let h = s.spawn(|| aplicar(&p, true).unwrap());
        std::thread::sleep(Duration::from_millis(1200));
        let hasta = historial::ahora_iso();
        drop(bloqueo);
        (h.join().unwrap(), hasta)
    });
    assert!(hasta > antes && r.fecha >= hasta, "{} {hasta}", r.fecha);
}

// ------------------------------------------------------------ detener

#[test]
fn detener_deja_todo_deshacible() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for i in 0..8 {
        mk(&c.join(format!("f{i}.jpg")));
    }
    let hechos = std::cell::Cell::new(0);
    let reg = ejecutar(
        &tipo(&c),
        Ejecucion {
            seguimiento: Some(Seguimiento {
                avance: &mut |n, _| hechos.set(n),
                detener: &|| hechos.get() == 3,
            }),
            ..guardando()
        },
    )
    .unwrap();
    assert_eq!(reg.movimientos.len(), 3);
    assert_eq!((reg.corte, reg.planificados), (Some(Corte::Detenida), 8));
    let guardado = historial::ultimo().unwrap().unwrap();
    assert_eq!(guardado.corte, Some(Corte::Detenida));
    assert_eq!(deshacer_todo(&guardado).restaurados, 3);
}

#[test]
fn detener_un_deshacer_permite_seguir_despues() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for i in 0..6 {
        mk(&c.join(format!("f{i}.jpg")));
    }
    let antes = archivos(&c);
    let reg = aplicar(&tipo(&c), true).unwrap();
    let id = reg.id.clone().unwrap();
    let hechos = std::cell::Cell::new(0);
    let d = ctl::deshacer_ids(
        std::slice::from_ref(&id),
        OpcionesDeshacer::default(),
        &mut Seguimiento {
            avance: &mut |n, _| hechos.set(n),
            detener: &|| hechos.get() == 2,
        },
    )
    .unwrap();
    assert!(d.incompleta && !d.completa());
    assert_eq!((d.restaurados, d.pendientes), (2, 4));
    let r = historial::cargar_exacto(&id).unwrap();
    assert!(!r.deshecha);
    assert_eq!((r.movimientos.len(), r.devueltos, r.total()), (4, 2, 6));
    let fila = &historial::resumenes().unwrap().filas[0];
    assert_eq!(fila.estado, historial::Estado::DeshechaEnParte);
    assert_eq!((fila.total, fila.quedan), (6, 4));
    assert!(deshacer_todo(&r).completa());
    assert_eq!(archivos(&c), antes);
}

// ------------------------------------------------- deshacer con cuidado

#[test]
fn deshacer_con_el_disco_desconectado_no_pierde_nada() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let reg = aplicar(&tipo(&c), true).unwrap();
    let id = reg.id.clone().unwrap();
    let lejos = env.tmp.path().join("lejos");
    fs::rename(&c, &lejos).unwrap();
    assert!(!ensayar_deshacer(&reg).disponible);
    let d = deshacer_todo(&reg);
    assert!(matches!(d.errores[0].1, Error::NoDisponible(_)));
    assert_eq!(d.pendientes, 1);
    let r = historial::cargar_exacto(&id).unwrap();
    assert!(!r.deshecha && r.movimientos.len() == 1);
    fs::rename(&lejos, &c).unwrap();
    assert!(deshacer_todo(&r).completa());
    assert_eq!(archivos(&c), ["a.jpg"]);
}

#[test]
fn el_ensayo_dice_lo_que_va_a_pasar() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["borrada", "cambiada", "igual", "ocupada", "vuelta"] {
        crear(&c.join(format!("{n}.jpg")), n, Some(ts(2024, 1, 1)));
    }
    let reg = aplicar(&tipo(&c), true).unwrap();
    let i = c.join("Imágenes");
    fs::remove_file(i.join("borrada.jpg")).unwrap();
    crear(&i.join("cambiada.jpg"), "otra cosa", None);
    crear(&c.join("ocupada.jpg"), "otro archivo", None);
    fs::rename(i.join("vuelta.jpg"), c.join("vuelta.jpg")).unwrap();
    let e = ensayar_deshacer(&reg);
    assert!(e.disponible);
    assert_eq!(
        (e.vuelven, e.cambiados, e.no_estan, e.ocupados, e.ya_estaban),
        (2, 1, 1, 1, 1)
    );
    let d = deshacer_todo(&reg);
    assert_eq!((d.restaurados, d.cambiados, d.ya_estaban), (2, 1, 1));
    assert_eq!((d.no_encontrados.len(), d.pendientes), (1, 1));

    // El que tenía el lugar ocupado queda pendiente; si la persona quiere, vuelve con otro
    // nombre.
    let r = historial::cargar_exacto(reg.id.as_deref().unwrap()).unwrap();
    assert_eq!(r.movimientos.len(), 1);
    assert_eq!(r.no_encontrados.len(), 1);
    let d = ctl::deshacer_ids(
        &[r.id.clone().unwrap()],
        OpcionesDeshacer {
            con_otro_nombre: true,
        },
        &mut Seguimiento {
            avance: &mut |_, _| {},
            detener: &|| false,
        },
    )
    .unwrap();
    assert!(d.completa());
    assert_eq!(d.renombrados.len(), 1);
    assert_eq!(leer(&c.join("ocupada.jpg")), "otro archivo");
    assert_eq!(leer(&c.join("ocupada (1).jpg")), "ocupada");
    let fin = historial::cargar_exacto(reg.id.as_deref().unwrap()).unwrap();
    assert!(fin.deshecha);
    assert_eq!((fin.total(), fin.no_encontrados.len()), (5, 1));
}

#[test]
fn no_deja_deshacer_una_operacion_de_la_que_depende_otra() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let uno = aplicar(&tipo(&c), true).unwrap();
    // Otra operación mueve el mismo archivo desde donde lo dejó la primera.
    let mut p = tipo(&c);
    let origen = PathBuf::from(&uno.movimientos[0].destino);
    let mut m = Plan::nuevo(p.raiz.clone(), Modo::Tipo, false);
    m.movimientos.push(nucleo::Movimiento {
        destino: p.raiz.join("Copias para revisar/a.jpg"),
        categoria: "Imágenes".into(),
        huella: nucleo::Huella::de(&fs::metadata(&origen).unwrap()),
        razon: nucleo::Razon::Extension,
        fecha: None,
        grupo: None,
        es_carpeta: false,
        origen,
    });
    p = m;
    let dos = ejecutar(
        &p,
        Ejecucion {
            tipo: TipoOperacion::Copias,
            ..guardando()
        },
    )
    .unwrap();
    let (id1, id2) = (uno.id.clone().unwrap(), dos.id.clone().unwrap());
    assert_eq!(ctl::dependientes(&id1).unwrap(), std::slice::from_ref(&id2));
    assert!(ctl::dependientes(&id2).unwrap().is_empty());
    let d = deshacer_todo(&uno);
    assert_eq!(d.restaurados, 0);
    assert!(d.errores[0].1.to_string().contains(&id2));
    // Las dos juntas, en cualquier orden, sí.
    let d = ctl::deshacer_ids(
        &[id1, id2],
        OpcionesDeshacer::default(),
        &mut Seguimiento {
            avance: &mut |_, _| {},
            detener: &|| false,
        },
    )
    .unwrap();
    assert!(d.completa(), "{d:?}");
    assert_eq!(archivos(&c), ["a.jpg"]);
}

// ------------------------------------------------- archivos difíciles

/// Con el prefijo `\\\\?\\` se pueden crear archivos que después Windows confunde con otros.
#[cfg(windows)]
#[test]
fn los_nombres_que_windows_confunde_se_quedan() {
    use organizador_core::duplicados;
    use organizador_core::protegidos::Motivo;
    let env = Entorno::nuevo();
    let c = fs::canonicalize(env.carpeta()).unwrap();
    for n in ["informe.pdf", "informe.pdf ", "foto.jpg.", "aux.txt", "nul"] {
        fs::write(c.join(n), "igual").unwrap();
    }
    fs::create_dir(c.join("sub.")).unwrap();
    fs::write(c.join("sub.").join("x.jpg"), "x").unwrap();
    let o = Opciones {
        juntar_carpetas: true,
        ..Opciones::default()
    };
    let p = planificar(&c, Modo::Tipo, &o).unwrap();
    assert_eq!(p.len(), 1, "{p:?}");
    let raros = p.omitidos.iter().filter(|o| o.motivo == Motivo::NombreRaro);
    assert_eq!(raros.count(), 5);
    let r = aplicar(&p, true).unwrap();
    assert!(r.fallos.is_empty());
    assert_eq!(
        fs::read(c.join("PDF").join("informe.pdf")).unwrap(),
        b"igual"
    );
    assert!(deshacer_todo(&r).completa());
    let h = duplicados::buscar(&[env.carpeta()], &mut |_| {}, &|| false).unwrap();
    assert!(h.grupos.is_empty() && h.sin_leer.is_empty(), "{h:?}");
    // Los temporales se borran por su nombre completo.
    fs::remove_dir_all(&c).unwrap();
}

#[test]
fn un_archivo_con_el_nombre_de_la_carpeta_de_destino() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("b.pdf"));
    let p = tipo(&c);
    // Aparece después de la vista previa.
    mk(&c.join("Imágenes"));
    let r = aplicar(&p, true).unwrap();
    assert_eq!((r.movimientos.len(), r.fallos.len()), (1, 1));
    assert!(r.fallos[0].error.contains("se llama igual"), "{r:?}");
    assert_eq!(archivos(&c), ["Imágenes", "PDF/b.pdf", "a.jpg"]);
}

#[test]
fn uno_que_cambio_despues_de_la_vista_previa_no_se_mueve() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let a = crear(&c.join("a.jpg"), "x", Some(ts(2024, 1, 1)));
    mk(&c.join("b.jpg"));
    let p = tipo(&c);
    crear(&a, "otro contenido", None);
    let reg = aplicar(&p, true).unwrap();
    assert_eq!(reg.movimientos.len(), 1);
    assert_eq!(reg.fallos[0].clase, Some(ClaseFallo::Cambio));
    assert_eq!(leer(&a), "otro contenido");
}

#[test]
fn si_uno_esta_en_uso_se_reintenta_al_final() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("b.jpg"));
    let mut intentos = 0;
    // Código 32 de Windows: lo tiene abierto otro programa.
    let mut mover = |o: &Path, d: &Path| -> io::Result<()> {
        if cfg!(windows) && o.ends_with("a.jpg") {
            intentos += 1;
            if intentos == 1 {
                return Err(io::Error::from_raw_os_error(32));
            }
        }
        nucleo::mover_archivo(o, d)
    };
    let reg = aplicar_con(&tipo(&c), guardando(), &mut mover).unwrap();
    assert_eq!(reg.movimientos.len(), 2);
    assert!(reg.fallos.is_empty());
}

#[cfg(windows)]
#[test]
fn uno_abierto_en_otro_programa_no_se_duplica() {
    use std::os::windows::fs::OpenOptionsExt;
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let a = mk(&c.join("planilla.xlsx"));
    mk(&c.join("b.jpg"));
    // Como lo abre Excel: otros pueden leerlo, pero no moverlo.
    let abierto = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(1)
        .open(&a)
        .unwrap();
    let reg = aplicar(&tipo(&c), true).unwrap();
    assert_eq!(archivos(&c), ["Imágenes/b.jpg", "planilla.xlsx"]);
    assert_eq!(reg.fallos.len(), 1);
    assert_eq!(reg.fallos[0].clase, Some(ClaseFallo::Abierto));
    drop(abierto);
    aplicar(&tipo(&c), true).unwrap();
    assert_eq!(
        archivos(&c),
        ["Hojas de cálculo/planilla.xlsx", "Imágenes/b.jpg"]
    );
}

#[test]
fn si_borran_la_carpeta_de_destino_en_el_medio_se_vuelve_a_crear() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("b.jpg"));
    let destino = c.join("Imágenes");
    let mut primera = true;
    let mut mover = |o: &Path, d: &Path| -> io::Result<()> {
        if std::mem::take(&mut primera) {
            fs::remove_dir(&destino).unwrap();
        }
        nucleo::mover_archivo(o, d)
    };
    let reg = aplicar_con(&tipo(&c), guardando(), &mut mover).unwrap();
    assert!(reg.fallos.is_empty(), "{:?}", reg.fallos);
    assert_eq!(archivos(&c), ["Imágenes/a.jpg", "Imágenes/b.jpg"]);
}

#[test]
fn muchos_con_el_mismo_nombre_no_tardan() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let n = 5000;
    for i in 0..n {
        mk(&c.join(format!("album{i}/Folder.jpg")));
    }
    let o = Opciones {
        recursivo: true,
        ..Opciones::default()
    };
    let t = Instant::now();
    let p = planificar(&c, Modo::Tipo, &o).unwrap();
    assert_eq!(p.len(), n);
    // La 1.0 tardaba más de diez segundos y crecía con el cuadrado de la cantidad.
    assert!(t.elapsed() < Duration::from_secs(10), "{:?}", t.elapsed());
    let mut d: Vec<&PathBuf> = p.iter().map(|m| &m.destino).collect();
    d.sort();
    d.dedup();
    assert_eq!(d.len(), n);
}

#[test]
fn se_puede_cancelar_el_analisis() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for i in 0..600 {
        mk(&c.join(format!("{i}.jpg")));
    }
    let vistos = std::cell::RefCell::new(Vec::new());
    let r = nucleo::planificar_con(&c, Modo::Tipo, &Opciones::default(), &|n| {
        vistos.borrow_mut().push(n);
        false
    });
    assert!(matches!(r, Err(Error::Cancelado)));
    assert_eq!(*vistos.borrow(), [256]);
}
