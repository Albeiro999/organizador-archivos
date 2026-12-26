//! Pruebas del núcleo: ordenar, no pisar nada, no tocar lo que no hay que tocar y volver
//! atrás.

mod common;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use common::*;
use organizador_core::historial;
use organizador_core::historial::Registro;
use organizador_core::nucleo::{
    self, aplicar, aplicar_con, ejecutar, motivo_rechazo, planificar, Ejecucion, Lugares, Modo,
    Opciones, Plan, Reversion, Seguimiento,
};
use organizador_core::protegidos::Motivo;
use organizador_core::rutas::EstiloRuta;
use organizador_core::textos::ClaseFallo;
use organizador_core::Error;

fn plan(c: &Path, modo: Modo, o: &Opciones) -> Plan {
    planificar(c, modo, o).expect("planificar")
}

fn tipo(c: &Path) -> Plan {
    plan(c, Modo::Tipo, &Opciones::default())
}

fn rec() -> Opciones {
    Opciones {
        recursivo: true,
        ..Opciones::default()
    }
}

fn deshacer(r: &Registro) -> Reversion {
    nucleo::deshacer(r).expect("deshacer")
}

fn guardando<'a>() -> Ejecucion<'a> {
    Ejecucion {
        guardar: true,
        ..Ejecucion::default()
    }
}

/// Nombre y motivo de lo que no se toca, sin lo que está en todas las carpetas.
fn omitidos(p: &Plan) -> Vec<(String, Motivo)> {
    p.omitidos
        .iter()
        .filter(|o| !o.motivo.discreto())
        .map(|o| (nombre(&o.ruta), o.motivo))
        .collect()
}

fn origenes(p: &Plan) -> Vec<String> {
    p.iter().map(|m| nombre(&m.origen)).collect()
}

// ------------------------------------------------------------------ básico

#[test]
fn vista_previa_no_toca_nada() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("b.pdf"));
    let antes = archivos(&c);
    let p = tipo(&c);
    assert_eq!(p.len(), 2);
    assert_eq!(archivos(&c), antes);
    assert!(historial::listar().unwrap().is_empty());
}

#[test]
fn modo_tipo() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("b.pdf"));
    mk(&c.join("c.zzz"));
    aplicar(&tipo(&c), true).unwrap();
    assert_eq!(archivos(&c), ["Imágenes/a.jpg", "Otros/c.zzz", "PDF/b.pdf"]);
}

#[test]
fn modo_fecha() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("a.txt"), "x", Some(ts(2023, 3, 15)));
    crear(&c.join("b.txt"), "x", Some(ts(2024, 12, 15)));
    aplicar(&plan(&c, Modo::Fecha, &Opciones::default()), true).unwrap();
    assert_eq!(
        archivos(&c),
        ["2023/03-Marzo/a.txt", "2024/12-Diciembre/b.txt"]
    );
}

#[test]
fn modo_tipo_fecha() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("a.pdf"), "x", Some(ts(2022, 1, 15)));
    crear(&c.join("b.jpg"), "x", Some(ts(2021, 6, 15)));
    aplicar(&plan(&c, Modo::TipoFecha, &Opciones::default()), true).unwrap();
    assert_eq!(archivos(&c), ["Imágenes/2021/b.jpg", "PDF/2022/a.pdf"]);
}

#[test]
fn modo_invalido() {
    let e = "inexistente".parse::<Modo>().unwrap_err();
    assert!(matches!(e, Error::ModoDesconocido(_)));
    assert_eq!(
        e.to_string(),
        "Modo desconocido: 'inexistente' (opciones: tipo, fecha, tipo-fecha)"
    );
    for (s, m) in [
        ("tipo", Modo::Tipo),
        ("fecha", Modo::Fecha),
        ("tipo-fecha", Modo::TipoFecha),
    ] {
        assert_eq!(s.parse::<Modo>().unwrap(), m);
        assert_eq!(m.as_str(), s);
    }
}

#[test]
fn no_recursivo_ignora_subcarpetas() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("sub/b.jpg"));
    aplicar(&tipo(&c), true).unwrap();
    assert_eq!(archivos(&c), ["Imágenes/a.jpg", "sub/b.jpg"]);
}

#[test]
fn recursivo_y_borra_vacias() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("sub/hondo/b.jpg"));
    mk(&c.join("sub/c.pdf"));
    let reg = aplicar(&plan(&c, Modo::Tipo, &rec()), true).unwrap();
    assert_eq!(
        archivos(&c),
        ["Imágenes/a.jpg", "Imágenes/b.jpg", "PDF/c.pdf"]
    );
    assert!(!c.join("sub").exists());
    assert_eq!(reg.carpetas_borradas.len(), 2);
}

#[test]
fn recursivo_no_borra_subcarpeta_con_contenido_no_movido() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("sub/b.jpg"));
    mk(&c.join("sub/.oculto"));
    aplicar(&plan(&c, Modo::Tipo, &rec()), true).unwrap();
    assert!(c.join("sub/.oculto").exists());
}

#[test]
fn ocultos_ignorados_por_defecto() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join(".secreto.jpg"));
    mk(&c.join(".carpeta/x.jpg"));
    mk(&c.join("a.jpg"));
    let p = plan(&c, Modo::Tipo, &rec());
    assert_eq!(origenes(&p), ["a.jpg"]);
}

#[test]
fn incluir_ocultos() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join(".secreto.jpg"));
    let o = Opciones {
        incluir_ocultos: true,
        ..Opciones::default()
    };
    assert_eq!(origenes(&plan(&c, Modo::Tipo, &o)), [".secreto.jpg"]);
}

#[test]
fn excluir_patrones() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("b.tmp"));
    mk(&c.join("C.TMP"));
    mk(&c.join("borrador_1.txt"));
    let o = Opciones {
        excluir: vec!["*.tmp".into(), "Borrador*".into()],
        ..Opciones::default()
    };
    assert_eq!(origenes(&plan(&c, Modo::Tipo, &o)), ["a.jpg"]);
}

/// Windows esconde las terminaciones, así que se escribe el nombre como se lo ve.
#[test]
fn excluir_por_el_nombre_que_se_ve() {
    for (patron, si, no) in [
        ("presupuesto", "Presupuesto.xlsx", "Presupuesto 2024.xlsx"),
        ("iso", "DISCO.iso", "isometrico.dwg"),
        ("gz", "copia.tar.gz", "copia.tgz"),
        ("copia", "copia.tar.gz", "copia.vieja.gz"),
        ("informe.v2", "Informe.V2.pdf", "informe.v2.1.pdf"),
        ("foto [1]", "foto [1].jpg", "foto 1.jpg"),
        ("foto [1].jpg", "foto [1].jpg", "foto [1].png"),
    ] {
        assert!(nucleo::excluye(patron, si), "{patron} y {si}");
        assert!(!nucleo::excluye(patron, no), "{patron} y {no}");
    }
}

#[test]
fn excluir_carpeta_en_recursivo() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("dejar/a.jpg"));
    mk(&c.join("otra/b.jpg"));
    let o = Opciones {
        recursivo: true,
        excluir: vec!["dejar".into()],
        ..Opciones::default()
    };
    assert_eq!(origenes(&plan(&c, Modo::Tipo, &o)), ["b.jpg"]);
}

// ------------------------------------------- regla 1: nunca sobrescribir

#[test]
fn no_sobrescribe_destino_existente() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("Imágenes/a.jpg"), "viejo", None);
    crear(&c.join("a.jpg"), "nuevo", None);
    aplicar(&tipo(&c), true).unwrap();
    assert_eq!(leer(&c.join("Imágenes/a.jpg")), "viejo");
    assert_eq!(leer(&c.join("Imágenes/a (1).jpg")), "nuevo");
}

#[test]
fn colisiones_dentro_del_mismo_plan() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("a.jpg"), "0", None);
    crear(&c.join("s1/a.jpg"), "1", None);
    crear(&c.join("s2/a.jpg"), "2", None);
    let p = plan(&c, Modo::Tipo, &rec());
    let mut destinos: Vec<&PathBuf> = p.iter().map(|m| &m.destino).collect();
    destinos.sort();
    destinos.dedup();
    assert_eq!(destinos.len(), 3);
    aplicar(&p, true).unwrap();
    let mut contenidos: Vec<String> = nombres(&c.join("Imágenes"))
        .iter()
        .map(|n| leer(&c.join("Imágenes").join(n)))
        .collect();
    contenidos.sort();
    assert_eq!(contenidos, ["0", "1", "2"]);
    assert_eq!(
        nombres(&c.join("Imágenes")),
        ["a (1).jpg", "a (2).jpg", "a.jpg"]
    );
}

#[test]
fn colision_extension_doble() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("Comprimidos/b.tar.gz"));
    mk(&c.join("b.tar.gz"));
    let p = tipo(&c);
    assert_eq!(nombre(&p[0].destino), "b (1).tar.gz");
}

#[test]
fn colision_salta_numeros_ocupados() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("PDF/x.pdf"));
    mk(&c.join("PDF/x (1).pdf"));
    mk(&c.join("x.pdf"));
    assert_eq!(nombre(&tipo(&c)[0].destino), "x (2).pdf");
}

#[test]
fn colision_ignora_mayusculas_dentro_del_plan() {
    // `_norm` usa casefold: a.pdf y A.PDF no pueden compartir destino (aunque estén
    // en carpetas distintas, así la prueba vale también en sistemas sin mayúsculas).
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.pdf"));
    mk(&c.join("sub/A.PDF"));
    let p = plan(&c, Modo::Tipo, &rec());
    assert_eq!(nombre(&p[0].destino), "a.pdf");
    assert_eq!(nombre(&p[1].destino), "A (1).PDF");
}

#[test]
fn aplicar_no_pisa_archivo_que_aparecio_tras_planificar() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("a.jpg"), "nuevo", None);
    let p = tipo(&c);
    crear(&c.join("Imágenes/a.jpg"), "intruso", None);
    let reg = aplicar(&p, true).unwrap();
    assert_eq!(leer(&c.join("Imágenes/a.jpg")), "intruso");
    assert_eq!(leer(&c.join("Imágenes/a (1).jpg")), "nuevo");
    assert!(reg.movimientos[0].destino.ends_with("a (1).jpg"));
}

// ------------------------------------------------- regla 2: symlinks

#[cfg(unix)]
#[test]
fn ignora_symlinks() {
    use std::os::unix::fs::symlink;
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let real = mk(&env.tmp.path().join("fuera/real.jpg"));
    mk(&c.join("a.jpg"));
    symlink(&real, c.join("enlace.jpg")).unwrap();
    symlink(env.tmp.path().join("fuera"), c.join("enlace_dir")).unwrap();
    let p = plan(&c, Modo::Tipo, &rec());
    assert_eq!(origenes(&p), ["a.jpg"]);
    aplicar(&p, true).unwrap();
    assert!(fs::symlink_metadata(c.join("enlace.jpg"))
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(real.exists() && env.tmp.path().join("fuera/real.jpg").exists());
}

#[cfg(unix)]
#[test]
fn aplicar_no_mueve_symlink_aparecido_tras_planificar() {
    use std::os::unix::fs::symlink;
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let a = mk(&c.join("a.jpg"));
    let real = mk(&env.tmp.path().join("otro.jpg"));
    let p = tipo(&c);
    fs::remove_file(&a).unwrap();
    symlink(&real, &a).unwrap();
    let reg = aplicar(&p, true).unwrap();
    assert!(reg.movimientos.is_empty());
    assert_eq!(reg.fallos.len(), 1);
    assert!(fs::symlink_metadata(&a).unwrap().file_type().is_symlink());
}

// ----------------------------------------------- regla 3: idempotencia

#[test]
fn idempotente_en_todos_los_modos() {
    for modo in Modo::todos() {
        for recursivo in [false, true] {
            let env = Entorno::nuevo();
            let c = env.carpeta();
            crear(&c.join("a.jpg"), "x", Some(ts(2020, 5, 15)));
            crear(&c.join("b.pdf"), "x", Some(ts(2021, 7, 15)));
            crear(&c.join("c.zzz"), "x", Some(ts(2021, 7, 15)));
            crear(&c.join("sub/d.txt"), "x", Some(ts(2019, 1, 15)));
            let o = Opciones {
                recursivo,
                ..Opciones::default()
            };
            aplicar(&plan(&c, modo, &o), true).unwrap();
            let despues = archivos(&c);
            assert!(
                plan(&c, modo, &o).is_empty(),
                "{modo} recursivo={recursivo}"
            );
            let reg = aplicar(&plan(&c, modo, &o), true).unwrap();
            assert!(reg.movimientos.is_empty());
            assert_eq!(archivos(&c), despues);
        }
    }
}

#[test]
fn archivo_ya_en_destino_no_se_mueve() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("Imágenes/a.jpg"));
    assert!(tipo(&c).is_empty());
}

#[test]
fn recursivo_no_reprocesa_carpetas_de_categoria() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("PDF/mal_ubicado.jpg")); // dentro de una carpeta de categoría: se respeta
    mk(&c.join("x.jpg"));
    let p = plan(&c, Modo::Tipo, &rec());
    assert_eq!(origenes(&p), ["x.jpg"]);
}

#[test]
fn modo_fecha_recursivo_no_reprocesa_carpetas_de_anio() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("2020/a.jpg"));
    mk(&c.join("٢٠٢٠/b.jpg")); // dígitos arábigo-índicos: `\d{4}` de Python también coincide
    mk(&c.join("20x0/c.jpg"));
    let p = plan(&c, Modo::Fecha, &rec());
    assert_eq!(origenes(&p), ["c.jpg"]);
}

// ---------------------------------------- regla 4: carpetas rechazadas

#[test]
fn rechaza_inexistente() {
    let env = Entorno::nuevo();
    let e = planificar(
        env.tmp.path().join("nada"),
        Modo::Tipo,
        &Opciones::default(),
    )
    .unwrap_err();
    assert!(matches!(e, Error::CarpetaInvalida(_)));
    assert!(e.to_string().contains("no existe"));
}

#[test]
fn rechaza_archivo() {
    let env = Entorno::nuevo();
    let f = mk(&env.carpeta().join("a.txt"));
    let e = planificar(&f, Modo::Tipo, &Opciones::default()).unwrap_err();
    assert!(e.to_string().contains("no es una carpeta"));
    assert_eq!(
        e.to_string(),
        format!("'{}' no es una carpeta.", f.display())
    );
}

fn motivo(ruta: &str) -> Option<String> {
    let estilo = if ruta.contains('\\') || ruta.contains(':') {
        EstiloRuta::Windows
    } else {
        EstiloRuta::Posix
    };
    motivo_rechazo(ruta, estilo, &Lugares::default())
}

fn con_personal(personal: &str) -> Lugares {
    Lugares {
        personal: Some(personal.to_string()),
        ..Lugares::default()
    }
}

#[test]
fn rechaza_raiz_posix() {
    let m = motivo("/").expect("rechazada");
    assert!(m.contains("raíz"));
    assert_eq!(
        m,
        "'/' es la raíz del sistema: elegí una carpeta de adentro."
    );
}

#[test]
fn rechaza_raiz_windows() {
    for ruta in ["C:\\", "c:/"] {
        let m = motivo(ruta).expect("rechazada");
        assert!(m.contains("raíz"), "{ruta}");
    }
    assert_eq!(
        motivo("c:/").unwrap(),
        "'c:\\' es la raíz del sistema: elegí una carpeta de adentro."
    );
}

#[test]
fn rechaza_sistema_posix() {
    for ruta in [
        "/etc",
        "/etc/ssl",
        "/usr",
        "/usr/local/bin",
        "/bin",
        "/System/Library",
        "/sbin",
        "/var/log/x",
        "/ETC",
        "/private/etc",
    ] {
        let m = motivo(ruta).unwrap_or_default();
        assert!(m.contains("sistema"), "{ruta}: {m}");
    }
}

#[test]
fn rechaza_sistema_windows() {
    for ruta in [
        "C:\\Windows",
        "c:\\windows\\System32",
        "C:\\Program Files",
        "C:\\Program Files (x86)\\App",
        "D:\\$Recycle.Bin",
        "\\\\srv\\share\\Windows",
    ] {
        let m = motivo(ruta).unwrap_or_default();
        assert!(m.contains("sistema"), "{ruta}: {m}");
    }
}

#[test]
fn acepta_rutas_normales() {
    for ruta in [
        "/home/ana/Descargas",
        "/tmp/x",
        "/usrdata",
        "C:\\Users\\ana\\Descargas",
        "D:\\Fotos",
    ] {
        assert_eq!(motivo(ruta), None, "{ruta}");
    }
}

#[test]
fn rechaza_home_en_ambos_estilos() {
    let posix = |r| motivo_rechazo(r, EstiloRuta::Posix, &con_personal("/home/ana/"));
    assert!(posix("/home/ana").unwrap().contains("personal"));
    assert_eq!(posix("/home/ana/Descargas"), None);
    let win = |r| motivo_rechazo(r, EstiloRuta::Windows, &con_personal("C:/Users/ana"));
    assert!(win("c:\\users\\ANA").unwrap().contains("personal"));
    assert_eq!(win("C:\\Users\\ana\\Downloads"), None);
}

#[test]
fn rechaza_lo_que_contiene_a_la_carpeta_personal_y_la_de_otros() {
    let win = |r| motivo_rechazo(r, EstiloRuta::Windows, &con_personal("C:\\Users\\Ana"));
    assert!(win("C:\\Users").unwrap().contains("personales"));
    assert!(win("c:\\users\\Beto").unwrap().contains("otra persona"));
    // `Ana2` no es `Ana`, pero también es de alguien; `Public` es de todos.
    assert!(win("C:\\Users\\Ana2").unwrap().contains("otra persona"));
    assert_eq!(win("C:\\Users\\Public"), None);
    assert_eq!(win("C:\\Users\\Public\\Documents"), None);
    let posix = |r| motivo_rechazo(r, EstiloRuta::Posix, &con_personal("/home/ana"));
    assert!(posix("/home").unwrap().contains("personales"));
    assert!(posix("/home/beto").unwrap().contains("otra persona"));
}

#[test]
fn rechaza_donde_los_programas_guardan_lo_suyo() {
    let mut l = con_personal("C:\\Users\\Ana");
    l.temporales = Some("C:\\Users\\Ana\\AppData\\Local\\Temp".to_string());
    l.datos = Some("C:\\Users\\Ana\\.organizador".to_string());
    let win = |r| motivo_rechazo(r, EstiloRuta::Windows, &l);
    for r in [
        "C:\\Users\\Ana\\AppData",
        "C:\\users\\ana\\appdata\\Roaming\\Zoom",
        "C:\\Users\\Ana\\.ssh",
        "C:\\Users\\Ana\\.organizador",
        "C:\\Users\\Ana\\.organizador\\historial",
        "D:\\SteamLibrary\\steamapps\\common\\Juego",
        "D:\\XboxGames",
        "C:\\Windows.old\\Users",
        "C:\\ProgramData\\App",
    ] {
        assert!(win(r).is_some(), "{r}");
    }
    for r in [
        // Adentro de los temporales sí: ahí se descomprimen cosas.
        "C:\\Users\\Ana\\AppData\\Local\\Temp\\cosas",
        "C:\\Users\\Ana\\Desktop",
        "D:\\",
        "E:\\Fotos",
        "\\\\nas\\fotos\\",
    ] {
        assert_eq!(win(r), None, "{r}");
    }
    let posix = |r| motivo_rechazo(r, EstiloRuta::Posix, &con_personal("/home/ana"));
    assert!(posix("/home/ana/.config/x").is_some());
    assert_eq!(posix("/home/ana/Proyectos/.x"), None);
}

#[test]
fn rechaza_raiz_real() {
    let env = Entorno::nuevo();
    let _ = &env;
    let raiz = if cfg!(windows) {
        PathBuf::from(format!("{}\\", std::env::var("SystemDrive").unwrap()))
    } else {
        PathBuf::from("/")
    };
    let e = planificar(&raiz, Modo::Tipo, &Opciones::default()).unwrap_err();
    assert!(e.to_string().contains("raíz"), "{e}");
}

#[cfg(unix)]
#[test]
fn rechaza_etc_real() {
    if !Path::new("/etc").is_dir() {
        return;
    }
    let e = planificar("/etc", Modo::Tipo, &Opciones::default()).unwrap_err();
    assert!(e.to_string().contains("sistema"));
}

#[test]
fn rechaza_home_directo_pero_no_subcarpetas() {
    let env = Entorno::nuevo();
    let home = env.tmp.path().join("casa");
    fs::create_dir_all(home.join("Descargas")).unwrap();
    env.con_home(&home);
    let e = planificar(&home, Modo::Tipo, &Opciones::default()).unwrap_err();
    assert!(e.to_string().contains("personal"));
    mk(&home.join("Descargas/a.jpg"));
    assert_eq!(tipo(&home.join("Descargas")).len(), 1);
}

#[cfg(unix)]
#[test]
fn rechaza_symlink_a_carpeta_prohibida() {
    let env = Entorno::nuevo();
    let home = env.tmp.path().join("casa");
    fs::create_dir_all(&home).unwrap();
    env.con_home(&home);
    std::os::unix::fs::symlink(&home, env.tmp.path().join("atajo")).unwrap();
    let e = planificar(
        env.tmp.path().join("atajo"),
        Modo::Tipo,
        &Opciones::default(),
    );
    assert!(matches!(e, Err(Error::CarpetaInvalida(_))));
}

#[test]
fn tilde_se_expande_a_la_carpeta_personal() {
    let env = Entorno::nuevo();
    let home = env.tmp.path().join("casa");
    mk(&home.join("Descargas/a.jpg"));
    env.con_home(&home);
    let p = planificar("~/Descargas", Modo::Tipo, &Opciones::default()).unwrap();
    assert_eq!(p.len(), 1);
    let e = planificar("~/Nada", Modo::Tipo, &Opciones::default()).unwrap_err();
    assert_eq!(e.to_string(), "La carpeta '~/Nada' no existe.");
}

#[test]
fn recursivo_saltea_proyectos_y_avisa() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("proyecto/.git/config"));
    mk(&c.join("proyecto/foto.jpg"));
    mk(&c.join("web/node_modules/x.js"));
    mk(&c.join("web/logo.png"));
    mk(&c.join("vendor/node_modules/y.js"));
    let o = Opciones {
        recursivo: true,
        incluir_ocultos: true,
        ..Opciones::default()
    };
    let p = plan(&c, Modo::Tipo, &o);
    assert_eq!(origenes(&p), ["a.jpg"]);
    let esperado = |n: &str| (n.to_string(), Motivo::Proyecto);
    assert_eq!(
        omitidos(&p),
        [esperado("proyecto"), esperado("vendor"), esperado("web")]
    );
    assert!(p.omitidos.iter().all(|o| o.es_carpeta));
}

#[test]
fn no_recursivo_no_mira_proyectos() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("proyecto/.git/config"));
    mk(&c.join("a.jpg"));
    let p = tipo(&c);
    assert_eq!(p.len(), 1);
    assert!(p.avisos.is_empty() && omitidos(&p).is_empty());
}

#[test]
fn recursivo_rechaza_raiz_que_es_proyecto() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join(".git/config"));
    mk(&c.join("a.jpg"));
    let e = planificar(&c, Modo::Tipo, &rec()).unwrap_err();
    assert!(e.to_string().contains("proyecto"));
    // Los sueltos de esa carpeta sí se pueden ordenar.
    assert_eq!(origenes(&tipo(&c)), ["a.jpg"]);
}

// ---------------------------------------- regla 5: fallos a mitad

fn falla_con_b(src: &Path, dst: &Path) -> io::Result<()> {
    if src.file_name().is_some_and(|n| n == "b.jpg") {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Permiso denegado",
        ));
    }
    nucleo::mover_archivo(src, dst)
}

#[test]
fn fallo_a_mitad_sigue_y_registra_solo_lo_movido() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("b.jpg"));
    mk(&c.join("c.jpg"));
    let p = tipo(&c);
    let reg = aplicar_con(&p, guardando(), &mut falla_con_b).unwrap();
    let movidos: Vec<String> = reg
        .movimientos
        .iter()
        .map(|m| nombre(Path::new(&m.origen)))
        .collect();
    assert_eq!(movidos, ["a.jpg", "c.jpg"]);
    assert_eq!(reg.fallos.len(), 1);
    assert!(reg.fallos[0].origen.ends_with("b.jpg"));
    assert_eq!(reg.fallos[0].error, "Permiso denegado");
    assert!(c.join("b.jpg").exists());
    let guardado = historial::cargar(reg.id.as_deref().unwrap()).unwrap();
    assert_eq!(guardado.movimientos.len(), 2);
    assert!(guardado
        .movimientos
        .iter()
        .all(|m| !m.origen.contains("b.jpg")));
}

/// Si uno del grupo no se puede mover y el que ya se había movido no puede volver, ese figura
/// solo entre los que se movieron.
#[test]
fn lo_que_no_pudo_volver_con_su_grupo_se_cuenta_una_vez() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("peli.mkv"));
    mk(&c.join("peli.srt"));
    let p = tipo(&c);
    assert_eq!(p.len(), 2);
    let mut vueltas = 0;
    let mut mover = |o: &Path, d: &Path| -> io::Result<()> {
        vueltas += 1;
        match vueltas {
            1 => nucleo::mover_archivo(o, d),
            _ => Err(io::Error::from(io::ErrorKind::PermissionDenied)),
        }
    };
    let reg = aplicar_con(&p, guardando(), &mut mover).unwrap();
    assert_eq!((reg.movimientos.len(), reg.fallos.len()), (1, 1));
    assert_ne!(reg.movimientos[0].origen, reg.fallos[0].origen);
}

#[test]
fn si_todo_falla_no_se_guarda_historial_ni_quedan_carpetas() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let p = tipo(&c);
    let mut siempre_falla =
        |_: &Path, _: &Path| -> io::Result<()> { Err(io::Error::other("archivo en uso")) };
    let reg = aplicar_con(&p, guardando(), &mut siempre_falla).unwrap();
    assert!(reg.movimientos.is_empty());
    assert_eq!(reg.fallos.len(), 1);
    assert_eq!(reg.fallos[0].error, "archivo en uso");
    assert!(historial::listar().unwrap().is_empty());
    assert!(!c.join("Imágenes").exists());
}

#[test]
fn un_archivo_con_el_nombre_de_la_carpeta_no_la_bloquea() {
    // "Imágenes" es un archivo que se queda: los demás van a otra carpeta parecida.
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("Imágenes"));
    let o = Opciones {
        excluir: vec!["Imágenes".into()],
        ..Opciones::default()
    };
    let reg = aplicar(&plan(&c, Modo::Tipo, &o), true).unwrap();
    assert!(reg.fallos.is_empty());
    assert_eq!(archivos(&c), ["Imágenes", "Imágenes (archivos)/a.jpg"]);
    assert!(plan(&c, Modo::Tipo, &o).is_empty());
    assert!(deshacer(&reg).fallos.is_empty());
    assert_eq!(archivos(&c), ["Imágenes", "a.jpg"]);

    // Si él también se va, sale primero y la carpeta se llama como siempre.
    for (n, contenido) in [("PDF", "%PDF-1.4 x"), ("2024", "x"), ("x.pdf", "x")] {
        crear(&c.join(n), contenido, Some(ts(2024, 5, 1)));
    }
    let antes = archivos(&c);
    let reg = aplicar(&tipo(&c), true).unwrap();
    assert!(reg.fallos.is_empty(), "{:?}", reg.fallos);
    assert!(c.join("PDF").is_dir() && c.join("PDF/x.pdf").is_file());
    // Es un PDF, pero no puede ir adentro de una carpeta con su mismo nombre.
    assert!(c.join("PDF (archivos)/PDF").is_file());
    assert!(c.join("Imágenes").is_dir());
    let e = nucleo::ensayar_deshacer(&reg);
    assert_eq!((e.vuelven, e.ocupados), (antes.len(), 0));
    let r = deshacer(&reg);
    assert!(r.fallos.is_empty() && r.saltados.is_empty(), "{r:?}");
    assert_eq!(archivos(&c), antes);
    assert_eq!(nombres(&c).len(), antes.len(), "sin carpetas de más");
    // Lo mismo por fecha, con un archivo que se llama como un año.
    let reg = aplicar(&plan(&c, Modo::Fecha, &Opciones::default()), true).unwrap();
    assert!(reg.fallos.is_empty(), "{:?}", reg.fallos);
    assert_eq!(archivos(&c).len(), antes.len());
    assert!(deshacer(&reg).fallos.is_empty());
    assert_eq!(archivos(&c), antes);
    // «PDF (archivos)» es del programa: al ordenar de nuevo no se desarma.
    for modo in [Modo::Tipo, Modo::Fecha] {
        let reg = aplicar(&plan(&c, modo, &rec()), true).unwrap();
        assert!(plan(&c, modo, &rec()).is_empty(), "{modo}");
        deshacer(&reg);
    }
}

#[test]
fn una_carpeta_con_nombre_de_anio_se_recorre_una_sola_vez() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("2024/05-Mayo/a.pdf"));
    let o = Opciones {
        reacomodar: organizador_core::nucleo::Reacomodar::Todo,
        ..rec()
    };
    for modo in Modo::todos() {
        assert!(plan(&c, modo, &o).iter().count() <= 1, "{modo}");
    }
    assert_eq!(origenes(&plan(&c, Modo::Tipo, &o)), ["a.pdf"]);
}

/// La persona movió o borró uno entre la vista previa y ordenar: se anota, pero no es una falla.
#[test]
fn origen_desaparecido_se_anota_aparte() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let a = mk(&c.join("a.jpg"));
    mk(&c.join("b.jpg"));
    let p = tipo(&c);
    fs::remove_file(a).unwrap();
    let reg = aplicar(&p, true).unwrap();
    assert_eq!(reg.movimientos.len(), 1);
    assert_eq!(reg.fallos.len(), 1);
    assert_eq!(reg.fallos[0].error, "ya no está en su lugar");
    assert!(reg.fallos[0].ya_no_estaba() && reg.corte.is_none());
    let filas = historial::resumenes().unwrap().filas;
    assert_eq!((filas[0].total, filas[0].fallos), (1, 0));
}

/// Los que iban con él y siguen ahí no se fueron: esos sí quedaron sin mover.
#[test]
fn el_que_iba_con_uno_que_ya_no_esta() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let video = mk(&c.join("peli.mkv"));
    mk(&c.join("peli.srt"));
    mk(&c.join("otra.jpg"));
    let p = tipo(&c);
    assert!(p.iter().filter(|m| m.grupo.is_some()).count() == 2);
    fs::remove_file(video).unwrap();
    let reg = aplicar(&p, true).unwrap();
    assert_eq!(archivos(&c), ["Imágenes/otra.jpg", "peli.srt"]);
    let (idos, fallas): (Vec<_>, Vec<_>) = reg.fallos.iter().partition(|f| f.ya_no_estaba());
    assert_eq!((idos.len(), fallas.len()), (1, 1));
    assert!(idos[0].origen.ends_with("peli.mkv"));
    assert_eq!(fallas[0].clase, Some(ClaseFallo::Cambio));
    assert_eq!(fallas[0].error, "va junto con otro que ya no está");
    assert_eq!(historial::resumenes().unwrap().filas[0].fallos, 1);
}

/// Con el disco desconectado tampoco están los archivos, pero eso sí hay que decirlo.
#[test]
fn si_falta_la_carpeta_entera_se_desconecto_el_disco() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["a.jpg", "b.jpg", "c.jpg", "d.jpg"] {
        mk(&c.join(n));
    }
    let otro = c.with_file_name("desconectado");
    let mut n = 0;
    let mut mover = |o: &Path, d: &Path| -> io::Result<()> {
        nucleo::mover_archivo(o, d)?;
        n += 1;
        if n == 2 {
            fs::rename(&c, &otro).unwrap();
        }
        Ok(())
    };
    let reg = aplicar_con(&tipo(&c), guardando(), &mut mover).unwrap();
    assert_eq!((reg.movimientos.len(), reg.fallos.len()), (2, 1));
    assert_eq!(reg.corte, Some(historial::Corte::Interrumpida));
    assert!(!reg.fallos[0].ya_no_estaba());
    assert_eq!(reg.fallos[0].clase, Some(ClaseFallo::Desconectado));
    assert_eq!(reg.fallos[0].error, "se desconectó el disco o la red");
    fs::rename(&otro, &c).unwrap();
}

/// Si el archivo está y lo que no aparece es otra cosa, no se puede decir que ya no estaba.
#[test]
fn no_encontrar_adonde_moverlo_es_una_falla() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let mut mover = |_: &Path, _: &Path| -> io::Result<()> { Err(io::ErrorKind::NotFound.into()) };
    let reg = aplicar_con(&tipo(&c), guardando(), &mut mover).unwrap();
    assert_eq!(reg.fallos[0].clase, Some(ClaseFallo::Otro));
    assert_eq!(reg.fallos[0].error, "no se encontró adónde moverlo");
}

// ------------------------------------------------ regla 6: deshacer

#[test]
fn deshacer_restaura_y_limpia() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("a.jpg"), "A", None);
    crear(&c.join("sub/b.pdf"), "B", None);
    crear(&c.join("sub/hondo/c.txt"), "C", None);
    let antes = archivos(&c);
    let reg = aplicar(&plan(&c, Modo::TipoFecha, &rec()), true).unwrap();
    assert_ne!(archivos(&c), antes);
    assert!(!c.join("sub").exists());
    let res = deshacer(&historial::cargar(reg.id.as_deref().unwrap()).unwrap());
    assert_eq!(archivos(&c), antes);
    assert!(c.join("sub/hondo").is_dir()); // subcarpetas recreadas
    assert!(!c.join("Imágenes").exists() && !c.join("PDF").exists());
    assert!(!c.join("Documentos").exists());
    assert_eq!(res.restaurados.len(), 3);
    assert!(res.saltados.is_empty() && res.fallos.is_empty());
    assert_eq!(leer(&c.join("sub/b.pdf")), "B");
}

#[test]
fn deshacer_recrea_carpeta_vacia_original() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("sub/a.jpg"));
    let reg = aplicar(&plan(&c, Modo::Tipo, &rec()), true).unwrap();
    assert!(!c.join("sub").exists());
    deshacer(&reg);
    assert!(c.join("sub/a.jpg").exists());
}

#[test]
fn deshacer_no_pisa_ruta_original_ocupada() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("a.jpg"), "original", None);
    let reg = aplicar(&tipo(&c), true).unwrap();
    crear(&c.join("a.jpg"), "ocupante", None);
    let res = deshacer(&reg);
    assert_eq!(leer(&c.join("a.jpg")), "ocupante");
    assert_eq!(leer(&c.join("Imágenes/a.jpg")), "original");
    assert_eq!(res.saltados.len(), 1);
    assert!(res.saltados[0].motivo.contains("ocupada"));
    assert_eq!(res.pendientes.len(), 1);
    assert!(c.join("Imágenes").is_dir()); // no vacía: no se borra
}

#[test]
fn deshacer_archivo_ya_no_esta() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("b.jpg"));
    let reg = aplicar(&tipo(&c), true).unwrap();
    fs::remove_file(c.join("Imágenes/a.jpg")).unwrap();
    let res = deshacer(&reg);
    assert_eq!(res.restaurados.len(), 1);
    assert_eq!(res.saltados.len(), 1);
    assert_eq!(
        res.saltados[0].motivo,
        "el archivo ya no está en la carpeta de destino"
    );
    assert!(res.pendientes.is_empty());
}

#[test]
fn deshacer_con_nombres_renombrados_por_colision() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("Imágenes/a.jpg"), "previo", None);
    crear(&c.join("a.jpg"), "nuevo", None);
    let reg = aplicar(&tipo(&c), true).unwrap();
    deshacer(&reg);
    assert_eq!(leer(&c.join("a.jpg")), "nuevo");
    assert_eq!(leer(&c.join("Imágenes/a.jpg")), "previo");
    assert!(c.join("Imágenes").is_dir()); // preexistente y no vacía
}

#[test]
fn deshacer_no_borra_carpeta_preexistente_vacia() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    fs::create_dir(c.join("Imágenes")).unwrap();
    mk(&c.join("a.jpg"));
    let reg = aplicar(&tipo(&c), true).unwrap();
    deshacer(&reg);
    assert!(c.join("Imágenes").is_dir());
}

#[test]
fn deshacer_destino_reemplazado_por_carpeta() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let reg = aplicar(&tipo(&c), true).unwrap();
    fs::remove_file(c.join("Imágenes/a.jpg")).unwrap();
    fs::create_dir(c.join("Imágenes/a.jpg")).unwrap();
    let res = deshacer(&reg);
    assert_eq!(res.saltados[0].motivo, "en su lugar hay otra cosa");
    assert!(res.restaurados.is_empty());
}

// ------------------------------------------------ regla 7: no borrar

fn contenidos(c: &Path) -> Vec<String> {
    let mut v: Vec<String> = archivos(c).iter().map(|a| leer(&c.join(a))).collect();
    v.sort();
    v
}

#[test]
fn nunca_borra_archivos() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("a.jpg"), "1", None);
    crear(&c.join("s/a.jpg"), "2", None);
    crear(&c.join("s/.oculto"), "3", None);
    crear(&c.join("b.pdf"), "4", None);
    let antes = contenidos(&c);
    let reg = aplicar(&plan(&c, Modo::Tipo, &rec()), true).unwrap();
    assert_eq!(contenidos(&c), antes);
    deshacer(&reg);
    assert_eq!(contenidos(&c), antes);
}

#[test]
fn usa_el_mover_una_vez_por_archivo() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let p = tipo(&c);
    let mut llamadas: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut mover = |s: &Path, d: &Path| -> io::Result<()> {
        llamadas.push((s.to_path_buf(), d.to_path_buf()));
        nucleo::mover_archivo(s, d)
    };
    aplicar_con(&p, guardando(), &mut mover).unwrap();
    assert_eq!(llamadas.len(), 1);
    assert!(llamadas[0].0.ends_with("a.jpg"));
}

// ------------------------------------------------ extras del port

#[test]
fn progreso_se_informa_por_cada_movimiento() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("b.pdf"));
    mk(&c.join("c.zzz"));
    let p = tipo(&c);
    let mut avances = Vec::new();
    let reg = ejecutar(
        &p,
        Ejecucion {
            seguimiento: Some(Seguimiento {
                avance: &mut |h, t| avances.push((h, t)),
                detener: &|| false,
            }),
            ..guardando()
        },
    )
    .unwrap();
    assert_eq!(avances, [(1, 3), (2, 3), (3, 3)]);
    assert_eq!(reg.movimientos.len(), 3);
}

#[test]
fn aplicar_sin_guardar_no_toca_el_historial() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let reg = aplicar(&tipo(&c), false).unwrap();
    assert_eq!(reg.movimientos.len(), 1);
    assert!(reg.id.is_none());
    assert!(historial::listar().unwrap().is_empty());
}

#[test]
fn orden_determinista_por_nombre_y_subcarpetas_en_su_lugar() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("b.jpg"));
    mk(&c.join("a.jpg"));
    mk(&c.join("emoji 😀.png"));
    mk(&c.join("sub/otra.png"));
    mk(&c.join("z.png"));
    let p = plan(&c, Modo::Tipo, &rec());
    assert_eq!(
        origenes(&p),
        ["a.jpg", "b.jpg", "emoji 😀.png", "otra.png", "z.png"]
    );
}

#[test]
fn registro_trae_los_campos_del_original() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("sub/a.jpg"));
    let reg = aplicar(&plan(&c, Modo::Fecha, &rec()), true).unwrap();
    assert_eq!(reg.modo.as_deref(), Some("fecha"));
    assert!(reg.recursivo);
    assert!(!reg.deshecha);
    assert_eq!(
        reg.raiz.as_deref(),
        // En Windows `canonicalize` antepone `\\?\`; el registro guarda la ruta sin ese prefijo.
        Some(
            c.canonicalize()
                .unwrap()
                .to_str()
                .unwrap()
                .trim_start_matches(r"\\?\")
        )
    );
    assert_eq!(reg.fecha.len(), 19);
    assert_eq!(&reg.fecha[10..11], "T");
}

/// Con `ORGANIZADOR_HOME` los datos pueden quedar dentro de lo que se ordena: llevarse el
/// historial a otro lado sería perder el deshacer.
#[test]
fn el_historial_no_se_ordena() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    std::env::set_var("ORGANIZADOR_HOME", c.join("cosas/datos"));
    mk(&c.join("a.jpg"));
    aplicar(
        &planificar(&c, Modo::Tipo, &Opciones::default()).unwrap(),
        true,
    )
    .unwrap();
    mk(&c.join("cosas/b.pdf"));
    for (recursivo, juntar_carpetas) in [(true, false), (false, true)] {
        let o = Opciones {
            recursivo,
            juntar_carpetas,
            ..Opciones::default()
        };
        let p = planificar(&c, Modo::Tipo, &o).unwrap();
        let movidos: Vec<String> = p.iter().map(|m| nombre(&m.origen)).collect();
        assert_eq!(movidos, if recursivo { vec!["b.pdf"] } else { vec![] });
    }
}
