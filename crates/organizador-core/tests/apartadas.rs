//! Las copias apartadas: saber cuáles siguen ahí y mandarlas a la Papelera sin quedarse nunca
//! sin ninguna.

mod common;

use std::cell::Cell;
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use common::*;
use organizador_core::apartadas::{mandar, pendientes, Apartada, Envio, Porque};
use organizador_core::controlador as ctl;
use organizador_core::duplicados::{buscar, planes, Copia};
use organizador_core::historial::TipoOperacion;
use organizador_core::nucleo::{planificar, Modo, Opciones, OpcionesDeshacer, Seguimiento};
use organizador_core::textos::ClaseFallo;

/// Aparta todas menos la primera de cada grupo. Devuelve los IDs.
fn apartar(c: &Path) -> Vec<String> {
    let raices = [c.to_path_buf()];
    let h = buscar(&raices, &mut |_| {}, &|| false).unwrap();
    let sobran: Vec<&Copia> = h.grupos.iter().flat_map(|g| &g.copias[1..]).collect();
    let p = planes(&raices, &h.grupos, &sobran).unwrap();
    let a = ctl::aplicar_planes(&p, TipoOperacion::Copias, None);
    a.registros.iter().filter_map(|r| r.id.clone()).collect()
}

/// Manda con una papelera de mentira: otra carpeta.
fn enviar(env: &Entorno, cuales: &[Apartada]) -> Envio {
    let papelera = env.home_org.path().join("papelera");
    fs::create_dir_all(&papelera).unwrap();
    enviar_con(cuales, &|r| {
        fs::rename(r, papelera.join(r.file_name().unwrap())).map(|()| true)
    })
}

fn enviar_con(cuales: &[Apartada], papelera: &dyn Fn(&Path) -> io::Result<bool>) -> Envio {
    let mut s = Seguimiento {
        avance: &mut |_, _| {},
        detener: &|| false,
    };
    mandar(cuales, papelera, &mut s).unwrap()
}

fn nombres(v: &[Apartada]) -> Vec<String> {
    let mut v: Vec<String> = v
        .iter()
        .map(|a| a.ruta.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn mismo(a: &Path, b: PathBuf) -> bool {
    fs::canonicalize(a).unwrap() == fs::canonicalize(b).unwrap()
}

#[test]
fn se_mandan_las_que_tienen_otra_igual() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["Casa/a.pdf", "a.pdf", "a (1).pdf", "x.jpg", "Fotos/x.jpg"] {
        let largo = "igual ".repeat(100_000);
        crear(&c.join(n), &format!("{}{largo}", &n[n.len() - 3..]), None);
    }
    assert!(pendientes().unwrap().is_empty());
    let ids = apartar(&c);
    let v = pendientes().unwrap();
    assert_eq!(nombres(&v), ["a (1).pdf", "a.pdf", "x.jpg"]);
    assert!(v.iter().any(|a| mismo(&a.igual_a, c.join("Casa/a.pdf"))));
    let e = enviar(&env, &v);
    assert_eq!((e.enviadas, e.quedaron.len()), (3, 0));
    assert_eq!(e.bytes, 3 * 600_003);
    assert!(pendientes().unwrap().is_empty());
    assert_eq!(archivos(&c), ["Casa/a.pdf", "Fotos/x.jpg"]);
    // Deshacer no falla: dice que ya no están.
    let mut s = Seguimiento {
        avance: &mut |_, _| {},
        detener: &|| false,
    };
    ctl::deshacer_ids(&ids, OpcionesDeshacer::default(), &mut s).unwrap();
    assert_eq!(archivos(&c), ["Casa/a.pdf", "Fotos/x.jpg"]);
}

/// Pase lo que pase con la otra, nunca se manda la última.
#[test]
fn la_ultima_se_queda() {
    for que in [
        "borrada",
        "distinta",
        "del mismo largo",
        "el mismo archivo",
        #[cfg(unix)]
        "un enlace",
    ] {
        let env = Entorno::nuevo();
        let c = env.carpeta();
        crear(&c.join("Casa/a.pdf"), "igual", None);
        crear(&c.join("a.pdf"), "igual", None);
        apartar(&c);
        let v = pendientes().unwrap();
        assert_eq!(v.len(), 1);
        let otra = c.join("Casa/a.pdf");
        fs::remove_file(&otra).unwrap();
        match que {
            "distinta" => fs::write(&otra, "otra cosa").unwrap(),
            "del mismo largo" => fs::write(&otra, "iguaL").unwrap(),
            "el mismo archivo" => fs::hard_link(&v[0].ruta, &otra).unwrap(),
            #[cfg(unix)]
            "un enlace" => std::os::unix::fs::symlink(&v[0].ruta, &otra).unwrap(),
            _ => {}
        }
        // Aunque se la vuelva a leer.
        for v in [v, pendientes().unwrap()] {
            let e = enviar(&env, &v);
            assert_eq!(e.enviadas, 0, "{que}");
            assert_eq!(
                e.quedaron,
                [(v[0].ruta.clone(), Porque::EsLaUnica)],
                "{que}"
            );
            assert!(v[0].ruta.exists(), "{que}");
        }
    }
}

/// Comparar un video lleva su tiempo, y mientras tanto los archivos se siguen usando.
#[test]
fn si_cambia_mientras_se_compara_no_se_manda() {
    for la_apartada in [false, true] {
        let env = Entorno::nuevo();
        let c = env.carpeta();
        let texto = "igual ".repeat(200_000);
        let otra = c.join("Casa/a.txt");
        crear(&otra, &texto, None);
        crear(&c.join("a.txt"), &texto, None);
        apartar(&c);
        let v = pendientes().unwrap();
        let cual = if la_apartada { &v[0].ruta } else { &otra };
        let veces = Cell::new(0);
        let detener = || {
            veces.set(veces.get() + 1);
            if veces.get() == 5 {
                // El principio ya se comparó. En Windows, a la otra nadie la puede tocar.
                let f = fs::File::options().write(true).open(cual);
                let _ = f.and_then(|mut f| f.write_all(b"OTRA"));
            }
            false
        };
        let mut s = Seguimiento {
            avance: &mut |_, _| {},
            detener: &detener,
        };
        let e = mandar(&v, &|r| fs::remove_file(r).map(|()| true), &mut s).unwrap();
        assert!(veces.get() > 5);
        assert!(v[0].ruta.exists() || leer(&otra) == texto, "{e:?}");
        if la_apartada {
            assert_eq!(e.quedaron, [(v[0].ruta.clone(), Porque::Cambio)]);
        }
    }
}

/// Windows puede preguntar algo, y la respuesta puede tardar: la otra no se va mientras tanto.
#[cfg(windows)]
#[test]
fn la_otra_espera_hasta_el_final() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let otra = crear(&c.join("Casa/a.txt"), "igual", None);
    crear(&c.join("a.txt"), "igual", None);
    apartar(&c);
    let papelera = |r: &Path| {
        assert!(fs::write(&otra, "otra cosa").is_err() && fs::remove_file(&otra).is_err());
        fs::remove_file(r).map(|()| true)
    };
    assert_eq!(enviar_con(&pendientes().unwrap(), &papelera).enviadas, 1);
    assert_eq!(leer(&otra), "igual");
    fs::remove_file(&otra).unwrap();
}

#[test]
fn si_la_persona_la_toco_no_se_manda() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("Casa/a.txt"), "igual", None);
    crear(&c.join("a.txt"), "igual", None);
    apartar(&c);
    let v = pendientes().unwrap();
    crear(&v[0].ruta, "le agregué algo", None);
    assert!(pendientes().unwrap().is_empty());
    let e = enviar(&env, &v);
    assert_eq!(e.quedaron, [(v[0].ruta.clone(), Porque::Cambio)]);
    assert!(v[0].ruta.exists());
}

/// La que se conservó puede haber cambiado de lugar: la ordenó el programa, o se la apartó
/// después porque había otra más.
#[test]
fn se_sigue_a_la_que_se_conservo() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("a.pdf"), "igual", Some(ts(2020, 1, 1)));
    crear(&c.join("b.pdf"), "igual", Some(ts(2024, 1, 1)));
    apartar(&c);
    let plan = planificar(&c, Modo::Tipo, &Opciones::default()).unwrap();
    ctl::aplicar_planes(&[plan], TipoOperacion::Orden, None);
    let v = pendientes().unwrap();
    assert!(mismo(&v[0].igual_a, c.join("PDF/a.pdf")));

    crear(&c.join("Casa/c.pdf"), "igual", Some(ts(2022, 1, 1)));
    apartar(&c);
    let v = pendientes().unwrap();
    assert_eq!(nombres(&v), ["a.pdf", "b.pdf"]);
    // La que queda no puede ser una que también se va.
    assert!(v.iter().all(|a| mismo(&a.igual_a, c.join("Casa/c.pdf"))));
    assert_eq!(enviar(&env, &v).enviadas, 2);
    assert_eq!(archivos(&c), ["Casa/c.pdf"]);
}

/// Al juntar las carpetas sueltas, la que se conservó se va adentro de la suya.
#[test]
fn se_sigue_a_la_que_se_fue_con_su_carpeta() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("Viaje/Playa/a.jpg"), "igual", None);
    crear(&c.join("a.jpg"), "igual", None);
    apartar(&c);
    let o = Opciones {
        juntar_carpetas: true,
        ..Opciones::default()
    };
    let plan = planificar(&c, Modo::Tipo, &o).unwrap();
    ctl::aplicar_planes(&[plan], TipoOperacion::Orden, None);
    let v = pendientes().unwrap();
    assert!(mismo(&v[0].igual_a, c.join("Carpetas/Viaje/Playa/a.jpg")));
    let e = enviar(&env, &v);
    assert_eq!((e.enviadas, e.quedaron.len()), (1, 0));
    assert_eq!(archivos(&c), ["Carpetas/Viaje/Playa/a.jpg"]);
}

/// Desde la Papelera se puede volver: el nombre de la que se mandó no lo usa otra.
#[test]
fn la_que_se_mando_no_se_confunde_con_otra() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("Casa/a.pdf"), "igual", Some(ts(2020, 1, 1)));
    let mut ids = Vec::new();
    for _ in 0..2 {
        // Bajada de nuevo, con la misma fecha.
        crear(&c.join("a.pdf"), "igual", Some(ts(2024, 1, 1)));
        ids.extend(apartar(&c));
        let v = pendientes().unwrap();
        assert_eq!(v.len(), 1);
        let e = enviar_con(&v, &|r| fs::remove_file(r).map(|()| true));
        assert_eq!((e.enviadas, e.quedaron.len()), (1, 0));
    }
    crear(&c.join("Casa/b.pdf"), "otra cosa", Some(ts(2020, 1, 1)));
    crear(&c.join("Bajadas/a.pdf"), "otra cosa", Some(ts(2023, 1, 1)));
    let otra = apartar(&c);
    let mut s = Seguimiento {
        avance: &mut |_, _| {},
        detener: &|| false,
    };
    let d = ctl::deshacer_ids(&ids, OpcionesDeshacer::default(), &mut s).unwrap();
    assert_eq!((d.restaurados, d.no_encontrados.len()), (0, 2));
    let d = ctl::deshacer_ids(&otra, OpcionesDeshacer::default(), &mut s).unwrap();
    assert_eq!((d.restaurados, d.cambiados), (1, 0));
    assert_eq!(archivos(&c), ["Bajadas/a.pdf", "Casa/a.pdf", "Casa/b.pdf"]);
}

#[test]
fn si_no_se_puede_se_dice_y_se_puede_cortar() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["Casa/a.pdf", "a.pdf", "b.pdf", "c.pdf"] {
        crear(&c.join(n), "igual", None);
    }
    let ids = apartar(&c);
    let v = pendientes().unwrap();
    let e = enviar_con(&v, &|_| Err(io::ErrorKind::PermissionDenied.into()));
    let motivo = Porque::NoSePudo(ClaseFallo::Permiso);
    assert_eq!(e.enviadas, 0);
    assert!(e.quedaron.len() == 3 && e.quedaron.iter().all(|(_, p)| *p == motivo));
    let e = enviar_con(&v[..1], &|_| Err(io::ErrorKind::Unsupported.into()));
    assert_eq!(e.quedaron[0].1, Porque::SinPapelera);

    // No entraba, y la persona dejó que Windows la borrara: no está en la Papelera.
    let e = enviar_con(&v[2..], &|r| fs::remove_file(r).map(|()| false));
    let esperado = Envio {
        borradas: 1,
        ..Envio::default()
    };
    assert_eq!(e, esperado);
    let v = pendientes().unwrap();
    assert_eq!(v.len(), 2);

    let hechas = Cell::new(0);
    let mut s = Seguimiento {
        avance: &mut |_, _| {},
        detener: &|| hechas.get() == 1,
    };
    let papelera = |r: &Path| {
        hechas.set(hechas.get() + 1);
        fs::remove_file(r).map(|()| true)
    };
    let e = mandar(&v, &papelera, &mut s).unwrap();
    assert_eq!((e.enviadas, e.quedaron.len()), (1, 0));
    assert_eq!(pendientes().unwrap().len(), 1);
    // Las que se devolvieron a su lugar ya no están apartadas.
    let mut s = Seguimiento {
        avance: &mut |_, _| {},
        detener: &|| false,
    };
    ctl::deshacer_ids(&ids, OpcionesDeshacer::default(), &mut s).unwrap();
    assert!(pendientes().unwrap().is_empty());
    assert_eq!(archivos(&c).len(), 2);
}

// ------------------------------------------------------------ al azar

/// Números al azar que son siempre los mismos.
struct Azar(u64);

impl Azar {
    fn hasta(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 16) % n as u64) as usize
    }

    fn de<T: Clone>(&mut self, v: &[T]) -> Option<T> {
        (!v.is_empty()).then(|| v[self.hasta(v.len())].clone())
    }
}

/// La persona copia, edita, mueve, enlaza, borra y restaura; el programa ordena, aparta y
/// deshace en cualquier orden. Los contenidos miden todos lo mismo y las fechas se repiten, así
/// que nada de eso alcanza para reconocerlos. Mandar a la Papelera nunca se lleva el último.
#[test]
fn nunca_se_va_el_ultimo() {
    let de_afuera = |v: &str| std::env::var(v).ok()?.parse::<u64>().ok();
    let semillas = de_afuera("SEMILLA").map_or(1..=de_afuera("VUELTAS").unwrap_or(25), |s| s..=s);
    let mandadas: usize = semillas.map(una_vuelta).sum();
    assert!(mandadas > 25, "casi no se mandó ninguna: {mandadas}");
}

fn una_vuelta(semilla: u64) -> usize {
    let mut azar = Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let env = Entorno::nuevo();
    let base = fs::canonicalize(env.carpeta()).unwrap();
    let raices = ["Uno", "Dos"].map(|n| crear(&base.join(n).join(".x"), "", None));
    let raices = raices.map(|r| r.parent().unwrap().to_path_buf());
    let papelera = env.home_org.path().join("papelera");
    fs::create_dir(&papelera).unwrap();
    // De dónde salió lo que está en la Papelera, para restaurarlo.
    let mut en_la_papelera: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut viejas = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let mut mandadas = 0;
    for paso in 0..60 {
        let todos: Vec<PathBuf> = archivos(&base).iter().map(|n| base.join(n)).collect();
        let raiz = azar.de(&raices).unwrap();
        let carpeta = ["", "Casa", "PDF", "Copias para revisar"][azar.hasta(4)];
        let nombre = ["a.pdf", "b.pdf", "a (1).pdf"][azar.hasta(3)];
        let lugar = raiz.join(carpeta).join(nombre);
        let texto = ["uno", "dos", "tre"][azar.hasta(3)];
        let fecha = Some(ts(2020 + azar.hasta(2) as i32, 1, 1));
        let cual = azar.de(&todos);
        match (azar.hasta(16), cual) {
            (0..=3, _) if !lugar.exists() => drop(crear(&lugar, texto, fecha)),
            (4, Some(r)) => fs::remove_file(r).unwrap(),
            (5, Some(r)) => drop(crear(&r, texto, fecha)),
            (6 | 7, Some(r)) if !lugar.exists() => {
                fs::create_dir_all(lugar.parent().unwrap()).unwrap();
                match azar.hasta(3) {
                    0 => fs::hard_link(r, &lugar).unwrap(),
                    _ => fs::rename(r, &lugar).unwrap(),
                }
            }
            (8, _) => {
                let opciones = Opciones {
                    recursivo: azar.hasta(2) == 0,
                    ..Opciones::default()
                };
                let plan = planificar(&raiz, Modo::Tipo, &opciones).unwrap();
                let a = ctl::aplicar_planes(&[plan], TipoOperacion::Orden, None);
                ids.extend(a.registros.into_iter().filter_map(|r| r.id));
            }
            (9..=11, _) => {
                // En todas, en una, o en lo que ya se apartó.
                let donde = match azar.hasta(4) {
                    0 => vec![raiz.clone()],
                    1 => vec![raiz.join("Copias para revisar")],
                    _ => raices.to_vec(),
                };
                let Ok(h) = buscar(&donde, &mut |_| {}, &|| false) else {
                    continue;
                };
                let mut sobran: Vec<&Copia> = Vec::new();
                for g in &h.grupos {
                    let queda = azar.hasta(g.copias.len());
                    let otras = g.copias.iter().enumerate().filter(|(i, _)| *i != queda);
                    sobran.extend(otras.map(|(_, c)| c));
                }
                let p = planes(&donde, &h.grupos, &sobran).unwrap();
                let a = ctl::aplicar_planes(&p, TipoOperacion::Copias, None);
                ids.extend(a.registros.into_iter().filter_map(|r| r.id));
            }
            (12, _) => {
                let mut s = Seguimiento {
                    avance: &mut |_, _| {},
                    detener: &|| false,
                };
                let opciones = OpcionesDeshacer {
                    con_otro_nombre: azar.hasta(2) == 0,
                };
                if let Some(id) = azar.de(&ids) {
                    let _ = ctl::deshacer_ids(&[id], opciones, &mut s);
                }
            }
            (13, _) => {
                if let Some((de, a)) = en_la_papelera.pop().filter(|(_, a)| !a.exists()) {
                    fs::create_dir_all(a.parent().unwrap()).unwrap();
                    fs::rename(de, a).unwrap();
                }
            }
            _ => {
                let v = pendientes().unwrap();
                let rutas: BTreeSet<&PathBuf> = v.iter().map(|a| &a.ruta).collect();
                assert_eq!(rutas.len(), v.len(), "semilla {semilla}: {v:?}");
                // A veces, con una lista que ya quedó vieja.
                let v = match azar.hasta(4) {
                    0 => std::mem::replace(&mut viejas, v),
                    _ => v,
                };
                let que_hay = || -> BTreeSet<String> {
                    archivos(&base)
                        .iter()
                        .map(|n| leer(&base.join(n)))
                        .collect()
                };
                let (antes, llegaron) = (que_hay(), Cell::new(0));
                let falla = azar.hasta(4) == 0;
                let nuevas = std::cell::RefCell::new(Vec::new());
                let e = enviar_con(&v, &|r| {
                    if falla {
                        return Err(io::ErrorKind::PermissionDenied.into());
                    }
                    let n = llegaron.get();
                    let ahi = papelera.join(format!("{paso} {n}"));
                    fs::rename(r, &ahi)?;
                    nuevas.borrow_mut().push((ahi, r.to_path_buf()));
                    llegaron.set(n + 1);
                    Ok(true)
                });
                assert_eq!(
                    antes,
                    que_hay(),
                    "semilla {semilla}, paso {paso}: {v:?} {e:?}"
                );
                assert_eq!(e.enviadas, llegaron.get());
                assert_eq!(e.enviadas + e.quedaron.len(), v.len());
                en_la_papelera.append(&mut nuevas.into_inner());
                mandadas += e.enviadas;
            }
        }
    }
    mandadas
}
