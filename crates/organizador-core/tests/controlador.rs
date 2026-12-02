//! Pruebas del controlador (port de `tests/test_controlador.py`).

mod common;

use common::*;
use organizador_core::controlador::{self as ctl, TipoNodo};
use organizador_core::historial;
use organizador_core::nucleo::{Modo, Opciones};
use organizador_core::Error;

fn tipo() -> Opciones {
    Opciones::default()
}

#[test]
fn planificar_varias_con_errores_y_repetidas() {
    let env = Entorno::nuevo();
    let a = env.tmp.path().join("a");
    let b = env.tmp.path().join("b");
    mk(&a.join("foto.jpg"));
    mk(&b.join("doc.pdf"));
    let nada = env.tmp.path().join("noexiste");
    let res = ctl::planificar_carpetas(&[&a, &b, &a, &nada], Modo::Tipo, &tipo());
    let raices: Vec<String> = res.planes.iter().map(|p| nombre(&p.raiz)).collect();
    assert_eq!(raices, ["a", "b"]);
    assert_eq!(res.total(), 2);
    assert_eq!(res.errores.len(), 1);
    assert!(res.errores[0].contains("no existe"));
}

#[test]
fn avisos_se_juntan() {
    let env = Entorno::nuevo();
    let c = env.tmp.path().join("c");
    mk(&c.join("proy/.git/x"));
    mk(&c.join("foto.jpg"));
    let o = Opciones {
        recursivo: true,
        ..Opciones::default()
    };
    let res = ctl::planificar_carpetas(&[&c], Modo::Tipo, &o);
    assert!(res.avisos().iter().any(|a| a.contains("proyecto")));
}

#[test]
fn arbol_agrupa_por_destino_con_conteo() {
    let env = Entorno::nuevo();
    let c = env.tmp.path().join("c");
    mk(&c.join("a.jpg"));
    mk(&c.join("b.png"));
    mk(&c.join("i.pdf"));
    let arbol = ctl::construir_arbol(&ctl::planificar_carpetas(&[&c], Modo::Tipo, &tipo()).planes);
    assert_eq!(arbol.len(), 1);
    assert_eq!(arbol[0].tipo, TipoNodo::Raiz);
    assert_eq!(arbol[0].tipo.as_str(), "raiz");
    assert!(arbol[0].texto.ends_with("  (3 archivos)"));
    let grupo = |t: &str| arbol[0].hijos.iter().find(|g| g.texto == t);
    assert!(grupo("Imágenes  (2 archivos)").is_some());
    assert!(grupo("PDF  (1 archivo)").is_some());
    let arch = &grupo("Imágenes  (2 archivos)").unwrap().hijos;
    let pares: Vec<(&str, &str)> = arch
        .iter()
        .map(|n| (n.texto.as_str(), n.destino.as_str()))
        .collect();
    assert_eq!(
        pares,
        [("a.jpg", "Imágenes/a.jpg"), ("b.png", "Imágenes/b.png")]
    );
    assert!(arch.iter().all(|n| n.tipo == TipoNodo::Archivo));
    assert_eq!(arbol[0].hijos[0].tipo, TipoNodo::Grupo);
}

#[test]
fn arbol_ordena_grupos_sin_distinguir_mayusculas() {
    let env = Entorno::nuevo();
    let c = env.tmp.path().join("c");
    mk(&c.join("a.jpg")); // Imágenes
    mk(&c.join("b.zzz")); // Otros
    mk(&c.join("c.pdf")); // PDF
    mk(&c.join("d.txt")); // Documentos
    let arbol = ctl::construir_arbol(&ctl::planificar_carpetas(&[&c], Modo::Tipo, &tipo()).planes);
    let textos: Vec<&str> = arbol[0].hijos.iter().map(|g| g.texto.as_str()).collect();
    assert_eq!(
        textos,
        [
            "Documentos  (1 archivo)",
            "Imágenes  (1 archivo)",
            "Otros  (1 archivo)",
            "PDF  (1 archivo)"
        ]
    );
}

#[test]
fn arbol_modo_fecha() {
    let env = Entorno::nuevo();
    let c = env.tmp.path().join("c");
    crear(&c.join("a.jpg"), "x", Some(ts(2024, 3, 15)));
    let arbol = ctl::construir_arbol(&ctl::planificar_carpetas(&[&c], Modo::Fecha, &tipo()).planes);
    assert!(arbol[0].hijos[0].texto.starts_with("2024/03-Marzo"));
    assert_eq!(arbol[0].hijos[0].hijos[0].destino, "2024/03-Marzo/a.jpg");
}

#[test]
fn aplicar_y_deshacer_ultimo() {
    let env = Entorno::nuevo();
    let c = env.tmp.path().join("c");
    mk(&c.join("a.jpg"));
    let (_planes, resumen) = ctl::planificar_y_aplicar(&[&c], Modo::Tipo, &tipo());
    assert_eq!(resumen.movidos(), 1);
    assert!(resumen.mensaje().contains("1 archivo."));
    assert_eq!(resumen.mensaje(), "Se movieron 1 archivo.");
    assert!(c.join("Imágenes/a.jpg").exists());
    let res = ctl::deshacer_ultimo().unwrap().unwrap();
    assert_eq!(res.restaurados, 1);
    assert!(c.join("a.jpg").exists());
    assert!(ctl::deshacer_ultimo().unwrap().is_none());
}

#[test]
fn aplicar_plan_vacio_no_registra() {
    let env = Entorno::nuevo();
    let c = env.tmp.path().join("c");
    std::fs::create_dir_all(&c).unwrap();
    let (_p, resumen) = ctl::planificar_y_aplicar(&[&c], Modo::Tipo, &tipo());
    assert_eq!(resumen.movidos(), 0);
    assert!(resumen.registros.is_empty());
    assert!(historial::listar().unwrap().is_empty());
}

#[test]
fn deshacer_saltea_si_ruta_ocupada() {
    let env = Entorno::nuevo();
    let c = env.tmp.path().join("c");
    crear(&c.join("a.jpg"), "uno", None);
    ctl::planificar_y_aplicar(&[&c], Modo::Tipo, &tipo());
    crear(&c.join("a.jpg"), "nuevo", None);
    let res = ctl::deshacer_ultimo().unwrap().unwrap();
    assert_eq!(res.restaurados, 0);
    assert_eq!(res.saltados.len(), 1);
    assert!(res.mensaje().contains("salte"));
    assert_eq!(res.mensaje(), "Se restauraron 0 archivos; se saltearon 1.");
    assert_eq!(res.detalles().len(), 1);
    assert!(res.detalles()[0].starts_with("Se salteó '"));
    assert!(res.detalles()[0].ends_with("(la ruta original está ocupada)."));
}

#[test]
fn deshacer_por_id_y_ya_deshecha() {
    let env = Entorno::nuevo();
    let c = env.tmp.path().join("c");
    mk(&c.join("a.jpg"));
    let (_p, resumen) = ctl::planificar_y_aplicar(&[&c], Modo::Tipo, &tipo());
    let ident = resumen.registros[0].id.clone().unwrap();
    assert_eq!(ctl::deshacer_por_id(&ident).unwrap().restaurados, 1);
    let e = ctl::deshacer_por_id(&ident).unwrap_err();
    assert!(matches!(e, Error::OperacionInvalida(_)));
    assert_eq!(
        e.to_string(),
        format!("La operación {ident} ya fue deshecha.")
    );
    let e = ctl::deshacer_por_id("nada").unwrap_err();
    assert!(matches!(e, Error::OperacionInvalida(_)));
    assert_eq!(e.to_string(), "No existe ninguna operación con ID 'nada'.");
}

#[test]
fn filas_historial_nueva_primero() {
    let env = Entorno::nuevo();
    let c = env.tmp.path().join("c");
    mk(&c.join("a.jpg"));
    ctl::planificar_y_aplicar(&[&c], Modo::Tipo, &tipo());
    mk(&c.join("b.pdf"));
    ctl::planificar_y_aplicar(&[&c], Modo::Tipo, &tipo());
    ctl::deshacer_ultimo().unwrap();
    let filas = ctl::filas_historial().unwrap();
    let estados: Vec<&str> = filas.iter().map(|f| f.estado.as_str()).collect();
    assert_eq!(estados, ["Deshecha", "Aplicada"]);
    assert_eq!(filas[1].cantidad, 1);
    assert_eq!(
        filas[1].carpeta,
        // En Windows `canonicalize` antepone `\\?\`; el historial guarda la ruta sin ese prefijo.
        c.canonicalize()
            .unwrap()
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
    );
    // dd/mm/aaaa HH:MM
    assert_eq!(filas[1].fecha.len(), 16);
    assert_eq!(&filas[1].fecha[2..3], "/");
}

#[test]
fn progreso_acumula_entre_planes() {
    let env = Entorno::nuevo();
    let a = env.tmp.path().join("a");
    let b = env.tmp.path().join("b");
    mk(&a.join("1.jpg"));
    mk(&a.join("2.jpg"));
    mk(&b.join("3.pdf"));
    std::fs::create_dir_all(env.tmp.path().join("vacia")).unwrap();
    let v = env.tmp.path().join("vacia");
    let res = ctl::planificar_carpetas(&[&a, &v, &b], Modo::Tipo, &tipo());
    let mut avances = Vec::new();
    let resumen = ctl::aplicar_planes_con_progreso(&res.planes, &mut |h, t| avances.push((h, t)));
    assert_eq!(avances, [(1, 3), (2, 3), (3, 3)]);
    assert_eq!(resumen.movidos(), 3);
    assert_eq!(resumen.registros.len(), 2);
}

#[test]
fn resumen_con_fallos_y_detalles() {
    let env = Entorno::nuevo();
    let c = env.tmp.path().join("c");
    mk(&c.join("a.jpg"));
    mk(&c.join("Imágenes")); // archivo que bloquea la carpeta de destino
    let o = Opciones {
        excluir: vec!["Imágenes".into()],
        ..Opciones::default()
    };
    let (_p, resumen) = ctl::planificar_y_aplicar(&[&c], Modo::Tipo, &o);
    assert_eq!(resumen.movidos(), 0);
    assert_eq!(resumen.fallos().len(), 1);
    assert_eq!(
        resumen.mensaje(),
        "Se movieron 0 archivos. No se pudieron mover 1 archivo."
    );
    let d = resumen.detalles();
    assert_eq!(d.len(), 1);
    assert!(d[0].starts_with("No se pudo mover '"));
}

#[test]
fn plural_y_etiquetas() {
    assert_eq!(ctl::plural(1, "archivo", "archivos"), "1 archivo");
    assert_eq!(ctl::plural(0, "archivo", "archivos"), "0 archivos");
    assert_eq!(ctl::ETIQUETAS_MODO[2], ("Tipo y año", Modo::TipoFecha));
}

#[test]
fn se_puede_usar_desde_un_hilo_de_trabajo() {
    let env = Entorno::nuevo();
    let c = env.tmp.path().join("c");
    mk(&c.join("a.jpg"));
    let c2 = c.clone();
    let r = std::thread::spawn(move || {
        let (planes, resumen) = ctl::planificar_y_aplicar(&[c2], Modo::Tipo, &Opciones::default());
        (planes.total(), resumen.movidos())
    })
    .join()
    .unwrap();
    assert_eq!(r, (1, 1));
}
