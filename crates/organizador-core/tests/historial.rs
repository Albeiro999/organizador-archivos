//! Pruebas del historial (port de `tests/test_historial_cli.py`, parte de historial)
//! y de compatibilidad de formato con la versión Python.

mod common;

use std::fs;
use std::path::Path;

use common::*;
use organizador_core::historial::{self, a_json, Registro};
use organizador_core::nucleo::{self, aplicar, deshacer, Modo, Movido, Opciones};
use organizador_core::Error;

fn reg(fecha: &str) -> Registro {
    Registro {
        fecha: fecha.to_string(),
        ..Registro::default()
    }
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

#[test]
fn guardar_cargar_ultimo_prefijo() {
    let _env = Entorno::nuevo();
    let mut a = reg("2026-01-01T10:00:00");
    let mut b = reg("2026-01-01T11:00:00");
    let ia = historial::guardar(&mut a).unwrap();
    let ib = historial::guardar(&mut b).unwrap();
    assert_ne!(ia, ib);
    assert_eq!(
        historial::ultimo().unwrap().unwrap().id.as_deref(),
        Some(ib.as_str())
    );
    assert_eq!(
        historial::cargar(&ia).unwrap().id.as_deref(),
        Some(ia.as_str())
    );
    // Prefijo más corto de ib que ia no comparte (los IDs pueden nacer en el mismo instante).
    let prefijo = (1..=ib.len())
        .map(|n| &ib[..n])
        .find(|p| !ia.starts_with(p))
        .unwrap();
    assert_eq!(
        historial::cargar(prefijo).unwrap().id.as_deref(),
        Some(ib.as_str())
    );
    assert_eq!(historial::cargar(&ia).unwrap().fecha, a.fecha);
    let e = historial::cargar("inexistente").unwrap_err();
    assert!(matches!(e, Error::Historial(_)));
    assert_eq!(
        e.to_string(),
        "No existe ninguna operación con ID 'inexistente'."
    );
}

#[test]
fn id_ambiguo() {
    let _env = Entorno::nuevo();
    let mut a = reg("2026-01-01T10:00:00");
    let mut b = reg("2026-01-01T11:00:00");
    historial::guardar(&mut a).unwrap();
    historial::guardar(&mut b).unwrap();
    let e = historial::cargar("2").unwrap_err();
    assert_eq!(e.to_string(), "El ID '2' es ambiguo (2 coincidencias).");
}

#[test]
fn formato_de_id_y_sufijo_por_colision() {
    let _env = Entorno::nuevo();
    let mut ids: Vec<String> = Vec::new();
    // Guardar muchos seguidos hasta que dos caigan en el mismo milisegundo.
    while ids.len() < 40 || (!ids.iter().any(|i| i.len() > 19) && ids.len() < 5000) {
        ids.push(historial::guardar(&mut reg("2026-01-01T10:00:00")).unwrap());
    }
    let mut unicos = ids.clone();
    unicos.sort();
    unicos.dedup();
    assert_eq!(unicos.len(), ids.len(), "IDs repetidos: {ids:?}");
    for id in &ids {
        let (base, sufijo) = match id.len() {
            19 => (id.as_str(), None),
            _ => {
                let (b, s) = id.split_at(19);
                (b, Some(s))
            }
        };
        let b = base.as_bytes();
        assert_eq!(b.len(), 19, "{id}");
        assert!(b[..8].iter().all(u8::is_ascii_digit));
        assert_eq!(b[8], b'-');
        assert!(b[9..15].iter().all(u8::is_ascii_digit));
        assert_eq!(b[15], b'-');
        assert!(b[16..19].iter().all(u8::is_ascii_digit));
        if let Some(s) = sufijo {
            assert!(
                s.starts_with('-') && s[1..].parse::<u32>().unwrap() >= 2,
                "{id}"
            );
        }
    }
    // Si hubo colisión, el primer sufijo es -2.
    if let Some(i) = ids.iter().find(|i| i.len() > 19) {
        assert!(ids.contains(&i[..19].to_string()), "{ids:?}");
    }
}

#[test]
fn ignora_json_corrupto() {
    let env = Entorno::nuevo();
    historial::guardar(&mut reg("x")).unwrap();
    let dir = env.home_org.path().join("historial");
    fs::write(dir.join("roto.json"), "{no es json").unwrap();
    fs::write(dir.join("lista.json"), "[1, 2]").unwrap();
    fs::write(dir.join("sinid.json"), "{\"fecha\": \"x\"}").unwrap();
    fs::write(dir.join("idvacio.json"), "{\"id\": \"\"}").unwrap();
    fs::write(dir.join("otro.txt"), "{\"id\": \"zzz\"}").unwrap();
    assert_eq!(historial::listar().unwrap().len(), 1);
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
    historial::guardar(&mut reg("x")).unwrap();
    let dir = env.home_org.path().join("historial");
    assert!(nombres(&dir).iter().all(|n| n.ends_with(".json")));
}

#[test]
fn actualizar_exige_id() {
    let _env = Entorno::nuevo();
    let e = historial::actualizar(&reg("x")).unwrap_err();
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
    assert!(fin.movimientos.is_empty() && fin.carpetas_borradas.is_empty());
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

// ----------------------------------------------- formato idéntico a Python

#[test]
fn json_escapa_como_ensure_ascii() {
    let r = Registro {
        id: Some("i".into()),
        fecha: "f".into(),
        raiz: Some("/tmp/ñ \u{1F600} \"q\" \\ \n \t \u{7f} \u{1}".into()),
        ..Registro::default()
    };
    let j = a_json(&r);
    assert!(
        j.contains(
            "\"raiz\": \"/tmp/\\u00f1 \\ud83d\\ude00 \\\"q\\\" \\\\ \\n \\t \\u007f \\u0001\""
        ),
        "{j}"
    );
    assert!(j.starts_with("{\n  \"id\": \"i\",\n  \"fecha\": \"f\",\n"));
    assert!(!j.ends_with('\n'));
    assert!(j.contains("\"movimientos\": [],"));
    assert!(j.contains("\"fallos\": [],"));
    assert!(j.ends_with("\"deshecha\": false\n}"));
    assert!(j.is_ascii());
    // Lo escrito se lee igual.
    let vuelta: Registro = serde_json::from_str(&j).unwrap();
    assert_eq!(vuelta, r);
}

const APLICADA: &str = include_str!("fixtures/historial_python_aplicada.json");
const DESHECHA: &str = include_str!("fixtures/historial_python_deshecha.json");
const RAIZ_FIXTURE: &str = "/tmp/fixture/trabajo";

#[test]
fn reserializar_un_json_de_python_da_los_mismos_bytes() {
    for texto in [APLICADA, DESHECHA] {
        let r: Registro = serde_json::from_str(texto).unwrap();
        assert_eq!(a_json(&r), texto);
        assert!(r.extra.is_empty());
    }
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
        *m = Movido {
            origen: adaptar(&m.origen, raiz),
            destino: adaptar(&m.destino, raiz),
        };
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
    fs::write(dir.join(format!("{id}.json")), a_json(&r)).unwrap();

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
    assert!(fin.deshecha && fin.movimientos.is_empty());
    assert!(fin.fecha_deshecha.is_some());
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
}
