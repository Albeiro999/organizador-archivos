//! Pruebas del historial, de la lectura de operaciones de versiones anteriores y del
//! buscador.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::*;
use organizador_core::historial::{self, a_json, Corte, Estado, Indice, Registro, TipoOperacion};
use organizador_core::nucleo::{self, aplicar, Modo, Movido, Opciones, Reversion};
use organizador_core::Error;

/// Escribe un registro a mano, como si fuera de otra época.
fn guardar(env: &Entorno, id: &str, fecha: &str) {
    let r = Registro {
        id: Some(id.to_string()),
        fecha: fecha.to_string(),
        ..Registro::default()
    };
    escribir(env, &format!("{id}.json"), &a_json(&r).unwrap());
}

fn escribir(env: &Entorno, nombre: &str, contenido: &[u8]) -> PathBuf {
    let dir = env.home_org.path().join("historial");
    fs::create_dir_all(&dir).unwrap();
    let p = dir.join(nombre);
    fs::write(&p, contenido).unwrap();
    p
}

fn deshacer(r: &Registro) -> Reversion {
    nucleo::deshacer(r).unwrap()
}

fn ordenar(c: &Path) -> Registro {
    aplicar(
        &nucleo::planificar(c, Modo::Tipo, &Opciones::default()).unwrap(),
        true,
    )
    .unwrap()
}

#[test]
fn directorio_por_variable() {
    let env = Entorno::nuevo();
    assert_eq!(
        historial::directorio_historial().unwrap(),
        env.home_org.path().join("historial")
    );
}

#[test]
fn directorio_por_defecto() {
    let env = Entorno::nuevo();
    env.sin_organizador_home();
    env.con_home(env.tmp.path());
    assert_eq!(
        historial::directorio_historial().unwrap(),
        env.tmp.path().join(".organizador").join("historial")
    );
}

#[test]
fn variable_vacia_cuenta_como_ausente() {
    let env = Entorno::nuevo();
    std::env::set_var("ORGANIZADOR_HOME", "");
    env.con_home(env.tmp.path());
    assert_eq!(
        historial::directorio_historial().unwrap(),
        env.tmp.path().join(".organizador").join("historial")
    );
}

/// A la segunda operación del mismo milisegundo se le agrega un número.
#[test]
fn dos_en_el_mismo_instante_quedan_en_orden() {
    let env = Entorno::nuevo();
    let ids = ["20260101-100000-001", "20260101-100000-001-2"];
    for id in ids {
        guardar(&env, id, "2026-01-01T10:00:00");
    }
    let id = |r: Registro| r.id.unwrap();
    assert_eq!(id(historial::ultimo().unwrap().unwrap()), ids[1]);
    let v: Vec<String> = historial::listar().unwrap().into_iter().map(id).collect();
    assert_eq!(v, ids);
    let filas = historial::resumenes().unwrap().filas;
    assert_eq!(filas[0].id, ids[1]);
}

#[test]
fn cargar_ultimo_y_prefijo() {
    let env = Entorno::nuevo();
    guardar(&env, "20260101-100000-001", "2026-01-01T10:00:00");
    guardar(&env, "20260101-110000-002", "2026-01-01T11:00:00");
    let id = |r: Registro| r.id.unwrap();
    assert_eq!(
        id(historial::ultimo().unwrap().unwrap()),
        "20260101-110000-002"
    );
    assert_eq!(
        id(historial::cargar("20260101-10").unwrap()),
        "20260101-100000-001"
    );
    assert_eq!(
        id(historial::cargar_exacto("20260101-100000-001").unwrap()),
        "20260101-100000-001"
    );
    // La ventana usa siempre el ID completo: una abreviatura no alcanza.
    assert!(historial::cargar_exacto("20260101-10").is_err());
    let e = historial::cargar("20260101").unwrap_err();
    assert_eq!(
        e.to_string(),
        "El ID '20260101' es ambiguo (2 coincidencias)."
    );
    let e = historial::cargar("inexistente").unwrap_err();
    assert!(matches!(e, Error::Historial(_)));
    assert_eq!(
        e.to_string(),
        "No existe ninguna operación con ID 'inexistente'."
    );
}

#[test]
fn un_id_no_puede_salir_de_la_carpeta() {
    let env = Entorno::nuevo();
    fs::write(env.home_org.path().join("fuera.json"), "{\"id\":\"fuera\"}").unwrap();
    escribir(&env, "a.json", b"{\"id\":\"a\"}");
    for id in ["../fuera", "..\\fuera", "", "a/b", "a.json"] {
        assert!(historial::cargar(id).is_err(), "{id:?}");
        assert!(historial::cargar_exacto(id).is_err(), "{id:?}");
    }
    // Un registro con un ID así se ignora: actualizarlo escribiría en otro lado.
    escribir(&env, "malo.json", b"{\"id\":\"../fuera\"}");
    assert_eq!(historial::listar().unwrap().len(), 1);
}

#[test]
fn formato_de_id_y_sin_repetidos() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    let mut ids = Vec::new();
    for i in 0..40 {
        mk(&c.join(format!("{i}.jpg")));
        ids.push(ordenar(&c).id.unwrap());
    }
    for id in &ids {
        // AAAAMMDD-HHMMSS-mmm, con -2, -3... si caen en el mismo milisegundo.
        let p: Vec<&str> = id.split('-').collect();
        assert!(p.len() == 3 || p.len() == 4, "{id}");
        assert_eq!((p[0].len(), p[1].len(), p[2].len()), (8, 6, 3), "{id}");
        assert!(p.iter().all(|x| x.bytes().all(|b| b.is_ascii_digit())));
    }
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 40);
    assert_eq!(historial::listar().unwrap().len(), 40);
}

#[test]
fn lo_que_no_se_entiende_se_muestra_y_no_se_borra() {
    let env = Entorno::nuevo();
    guardar(&env, "bueno", "2026-01-01T10:00:00");
    let malos = [
        ("idvacio.json", "{\"id\": \"\"}"),
        ("lista.json", "[1, 2]"),
        ("roto.json", "{no es json"),
        ("sinid.json", "{\"fecha\": \"x\"}"),
    ]
    .map(|(n, t)| escribir(&env, n, t.as_bytes()));
    escribir(&env, "otro.txt", b"{\"id\": \"zzz\"}");
    assert_eq!(historial::listar().unwrap().len(), 1);
    let r = historial::resumenes().unwrap();
    assert_eq!(r.filas.len(), 1);
    assert_eq!(r.ilegibles, malos);
    assert!(malos.iter().all(|p| p.exists()));
}

#[test]
fn listar_vacio_si_no_hay_directorio() {
    let _env = Entorno::nuevo();
    assert!(historial::listar().unwrap().is_empty());
    assert!(historial::ultimo().unwrap().is_none());
}

#[test]
fn listar_ordena_por_fecha_y_luego_id() {
    let env = Entorno::nuevo();
    let dir = env.home_org.path().join("historial");
    fs::create_dir_all(&dir).unwrap();
    for (id, fecha) in [
        ("b", "2026-01-01"),
        ("a", "2026-01-01"),
        ("c", "2025-01-01"),
    ] {
        fs::write(
            dir.join(format!("{id}.json")),
            format!("{{\"id\": \"{id}\", \"fecha\": \"{fecha}\"}}"),
        )
        .unwrap();
    }
    let ids: Vec<String> = historial::listar()
        .unwrap()
        .into_iter()
        .map(|r| r.id.unwrap())
        .collect();
    assert_eq!(ids, ["c", "a", "b"]);
}

#[test]
fn historial_es_json_valido() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    let p = nucleo::planificar(&c, Modo::Tipo, &Opciones::default()).unwrap();
    aplicar(&p, true).unwrap();
    let dir = env.home_org.path().join("historial");
    let jsons: Vec<_> = nombres(&dir);
    assert_eq!(jsons.len(), 1);
    let dato: serde_json::Value = serde_json::from_str(&leer(&dir.join(&jsons[0]))).unwrap();
    assert!(dato["movimientos"][0]["origen"]
        .as_str()
        .unwrap()
        .ends_with("a.jpg"));
    assert_eq!(dato["deshecha"], false);
    assert!(dato["id"].is_string());
}

#[test]
fn no_quedan_temporales() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    mk(&c.join("a.jpg"));
    ordenar(&c);
    let dir = env.home_org.path().join("historial");
    let n = nombres(&dir);
    assert!(n.len() == 1 && n[0].ends_with(".json"), "{n:?}");
}

#[test]
fn actualizar_exige_id() {
    let _env = Entorno::nuevo();
    let e = historial::actualizar(&Registro::default()).unwrap_err();
    assert_eq!(e.to_string(), "El registro no tiene ID.");
}

#[test]
fn marcar_deshecho_parcial_y_total() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    crear(&c.join("a.jpg"), "orig", None);
    let p = nucleo::planificar(&c, Modo::Tipo, &Opciones::default()).unwrap();
    let mut r = aplicar(&p, true).unwrap();
    crear(&c.join("a.jpg"), "ocupante", None);
    let res = deshacer(&r);
    historial::marcar_deshecho(&mut r, &res).unwrap();
    let guardado = historial::cargar(r.id.as_deref().unwrap()).unwrap();
    assert!(!guardado.deshecha);
    assert_eq!(guardado.movimientos.len(), 1); // lo pendiente queda para reintentar
    assert!(guardado.fecha_deshecha.is_none());
    fs::rename(c.join("a.jpg"), c.join("movido.txt")).unwrap();
    let mut r2 = guardado;
    let res = deshacer(&r2);
    historial::marcar_deshecho(&mut r2, &res).unwrap();
    let fin = historial::cargar(r2.id.as_deref().unwrap()).unwrap();
    assert!(fin.deshecha);
    // Quedan los datos, para poder mostrar qué fue.
    assert_eq!((fin.movimientos.len(), fin.total()), (1, 1));
    assert!(fin.carpetas_borradas.is_empty());
    assert_eq!(fin.fecha_deshecha.as_deref().map(str::len), Some(19));
    assert!(historial::ultimo().unwrap().is_none());
    assert_eq!(leer(&c.join("a.jpg")), "orig");
}

#[test]
fn claves_desconocidas_se_conservan() {
    let env = Entorno::nuevo();
    let dir = env.home_org.path().join("historial");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("z.json"),
        "{\"id\": \"z\", \"fecha\": \"2026\", \"futuro\": {\"a\": [1, 2]}}",
    )
    .unwrap();
    let r = historial::cargar("z").unwrap();
    historial::actualizar(&r).unwrap();
    assert!(leer(&dir.join("z.json")).contains("\"futuro\""));
}

// ------------------------------------------ operaciones de versiones anteriores

const APLICADA: &str = include_str!("fixtures/historial_python_aplicada.json");
const DESHECHA: &str = include_str!("fixtures/historial_python_deshecha.json");
const RAIZ_FIXTURE: &str = "/tmp/fixture/trabajo";

/// Los campos que agregó la 2.0 no aparecen si no hacen falta, y al reescribir un registro
/// viejo no se pierde ninguno: la 1.0 lo puede seguir leyendo.
#[test]
fn reescribir_un_registro_viejo_conserva_todo() {
    for texto in [APLICADA, DESHECHA] {
        let r: Registro = serde_json::from_str(texto).unwrap();
        assert!(r.extra.is_empty());
        let viejo: serde_json::Value = serde_json::from_str(texto).unwrap();
        let nuevo: serde_json::Value = serde_json::from_slice(&a_json(&r).unwrap()).unwrap();
        assert_eq!(viejo, nuevo);
    }
}

#[test]
fn los_datos_nuevos_van_y_vuelven() {
    let r = Registro {
        id: Some("x".into()),
        raiz: Some("/tmp/ñ \u{1F600} \"q\" \\ \n".into()),
        tipo: TipoOperacion::Automatico,
        corte: Some(Corte::Detenida),
        planificados: 9,
        devueltos: 2,
        lote: Some("l".into()),
        no_encontrados: vec![Movido {
            origen: "a".into(),
            destino: "b".into(),
            tamano: Some(3),
            mtime_ms: Some(-5),
            categoria: Some("PDF".into()),
            ..Movido::default()
        }],
        ..Registro::default()
    };
    let j = a_json(&r).unwrap();
    assert_eq!(serde_json::from_slice::<Registro>(&j).unwrap(), r);
    // Un tipo que agregue una versión futura no impide leer el resto.
    let r: Registro =
        serde_json::from_str("{\"id\":\"x\",\"tipo\":\"telepatia\",\"corte\":\"meteorito\"}")
            .unwrap();
    assert_eq!(r.tipo, TipoOperacion::Otra);
    assert_eq!(r.corte, Some(Corte::Interrumpida));
}

#[test]
fn campos_del_json_de_python() {
    let r: Registro = serde_json::from_str(APLICADA).unwrap();
    assert_eq!(r.id.as_deref(), Some("20261202-053319-919"));
    assert_eq!(r.modo.as_deref(), Some("tipo-fecha"));
    assert!(r.recursivo && !r.deshecha);
    assert_eq!(r.movimientos.len(), 6);
    assert_eq!(
        r.movimientos[3].destino,
        "/tmp/fixture/trabajo/PDF/2023/b.pdf"
    );
    assert_eq!(
        r.movimientos[0].destino,
        "/tmp/fixture/trabajo/Imágenes/2021/a.jpg"
    );
    assert_eq!(r.carpetas_creadas.len(), 8);
    assert_eq!(r.carpetas_borradas.len(), 2);
    assert_eq!(r.avisos.len(), 1);
    let d: Registro = serde_json::from_str(DESHECHA).unwrap();
    assert!(d.deshecha);
    assert_eq!(d.fecha_deshecha.as_deref(), Some("2026-12-02T05:33:21"));
}

/// Reemplaza el prefijo de la ruta del fixture por `raiz` (con separadores nativos).
fn adaptar(s: &str, raiz: &Path) -> String {
    match s.strip_prefix(RAIZ_FIXTURE) {
        Some(resto) => {
            let mut p = raiz.to_path_buf();
            for parte in resto.split('/').filter(|x| !x.is_empty()) {
                p.push(parte);
            }
            p.to_string_lossy().into_owned()
        }
        None => s.to_string(),
    }
}

fn adaptar_registro(r: &mut Registro, raiz: &Path) {
    r.raiz = r.raiz.as_deref().map(|s| adaptar(s, raiz));
    for m in &mut r.movimientos {
        m.origen = adaptar(&m.origen, raiz);
        m.destino = adaptar(&m.destino, raiz);
    }
    for l in [&mut r.carpetas_creadas, &mut r.carpetas_borradas] {
        for c in l.iter_mut() {
            *c = adaptar(c, raiz);
        }
    }
    r.avisos.clear();
}

#[test]
fn un_historial_de_python_se_lista_y_se_deshace_con_rust() {
    let env = Entorno::nuevo();
    let raiz = env.tmp.path().join("trabajo");
    let mut r: Registro = serde_json::from_str(APLICADA).unwrap();
    adaptar_registro(&mut r, &raiz);
    // Estado posterior a la operación, como lo dejó Python.
    for (i, m) in r.movimientos.iter().enumerate() {
        crear(Path::new(&m.destino), &format!("c{i}"), None);
    }
    for c in &r.carpetas_creadas {
        fs::create_dir_all(c).unwrap();
    }
    mk(&raiz.join("proy/.git/HEAD"));
    // El JSON va a la carpeta del historial con el mismo nombre que le pone Python.
    let dir = env.home_org.path().join("historial");
    fs::create_dir_all(&dir).unwrap();
    let id = r.id.clone().unwrap();
    fs::write(dir.join(format!("{id}.json")), a_json(&r).unwrap()).unwrap();

    let lista = historial::listar().unwrap();
    assert_eq!(lista.len(), 1);
    assert_eq!(
        historial::cargar("20261202-0533").unwrap().id.as_deref(),
        Some(id.as_str())
    );
    let ultimo = historial::ultimo().unwrap().unwrap();
    assert_eq!(ultimo.movimientos.len(), 6);

    let mut a_deshacer = ultimo.clone();
    let res = deshacer(&a_deshacer);
    assert_eq!(res.restaurados.len(), 6);
    assert!(res.saltados.is_empty() && res.fallos.is_empty());
    assert_eq!(res.carpetas_recreadas.len(), 2);
    assert_eq!(res.carpetas_borradas.len(), 8);
    assert!(raiz.join("sub/hondo/c.tar.gz").is_file());
    assert!(raiz.join("sub/a.jpg").is_file());
    assert!(raiz.join("ñandú café.TXT").is_file());
    assert!(raiz.join("emoji 😀.png").is_file());
    assert!(!raiz.join("Imágenes").exists() && !raiz.join("PDF").exists());
    historial::marcar_deshecho(&mut a_deshacer, &res).unwrap();
    let fin = historial::cargar(&id).unwrap();
    assert!(fin.deshecha && fin.fecha_deshecha.is_some());
    assert!(historial::ultimo().unwrap().is_none());
}

#[test]
fn un_historial_deshecho_de_python_figura_como_deshecho() {
    let env = Entorno::nuevo();
    let dir = env.home_org.path().join("historial");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("20261202-053319-919.json"), DESHECHA).unwrap();
    let todos = historial::listar().unwrap();
    assert_eq!(todos.len(), 1);
    assert!(todos[0].deshecha);
    assert!(historial::ultimo().unwrap().is_none());
    assert_eq!(
        historial::resumenes().unwrap().filas[0].estado,
        Estado::Deshecha
    );
}

// ------------------------------------------------------- filas y buscador

#[test]
fn resumenes_sin_leer_todo() {
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for n in ["a.jpg", "b.jpg", "c.pdf"] {
        mk(&c.join(n));
    }
    let r = ordenar(&c);
    mk(&c.join("z.mp3"));
    ordenar(&c);
    let filas = historial::resumenes().unwrap().filas;
    assert_eq!(filas.len(), 2);
    assert!(filas[0].id > filas[1].id, "la más nueva primero");
    let f = &filas[1];
    assert_eq!(Some(&f.id), r.id.as_ref());
    assert_eq!(Some(&f.raiz), r.raiz.as_ref());
    assert_eq!((f.total, f.quedan, f.fallos), (3, 3, 0));
    assert_eq!(f.estado, Estado::Aplicada);
    assert_eq!(f.tipo, TipoOperacion::Orden);
    assert_eq!(f.categorias, [("Imágenes", 2), ("PDF", 1)]);
}

#[test]
fn buscar_adonde_fue_un_archivo() {
    let env = Entorno::nuevo();
    let c = organizador_core::nucleo::validar_carpeta(&env.carpeta()).unwrap();
    for n in ["Informe Año.pdf", "foto playa.jpg", "foto.jpg", "nota.txt"] {
        mk(&c.join(n));
    }
    crear(&c.join("Imágenes/foto.jpg"), "otra", None);
    let r = ordenar(&c);
    let i = Indice::leer().unwrap();
    assert_eq!(i.len(), 4);
    // Sin importar tildes, mayúsculas ni el orden de las palabras.
    let (v, total) = i.buscar("ANO informe", 10);
    assert_eq!((v.len(), total), (1, 1));
    assert_eq!(v[0].nombre, "Informe Año.pdf");
    assert_eq!(v[0].categoria, "PDF");
    assert!(v[0].sigue_ahi());
    assert_eq!(Some(&v[0].id), r.id.as_ref());
    let (v, total) = i.buscar("foto", 1);
    assert_eq!((v.len(), total), (1, 2));
    // El que cambió de nombre se encuentra con el que tenía antes y con el nuevo.
    assert_eq!(i.buscar("foto (1)", 9).0[0].nombre, "foto (1).jpg");
    assert_eq!(i.buscar("  ", 9).1, 0);
    // Todos los de una operación, y nada de las demás.
    let id = r.id.as_deref().unwrap();
    assert_eq!(i.de(id).count(), 4);
    assert!(i.de(id).all(|e| e.origen.parent() == Some(c.as_path())));
    assert_eq!(i.de("otra").count(), 0);
    // Lo que se deshizo ya no está ahí.
    let mut r = historial::cargar(r.id.as_deref().unwrap()).unwrap();
    let d = deshacer(&r);
    historial::marcar_deshecho(&mut r, &d).unwrap();
    assert!(Indice::leer().unwrap().is_empty());
}
