//! Pruebas del CLI (port de la parte CLI de `tests/test_historial_cli.py`).
//! Se ejecuta el binario real, cada prueba con su propio historial.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::{Local, TimeZone};

struct Salida {
    codigo: i32,
    out: String,
    err: String,
}

struct Caso {
    tmp: tempfile::TempDir,
}

impl Caso {
    fn nuevo() -> Self {
        Caso {
            tmp: tempfile::tempdir().expect("tempdir"),
        }
    }

    fn carpeta(&self) -> PathBuf {
        let c = self.tmp.path().join("trabajo");
        fs::create_dir_all(&c).unwrap();
        c
    }

    fn home(&self) -> PathBuf {
        self.tmp.path().join("org_home")
    }

    fn ordenar(&self, args: &[&str]) -> Salida {
        let o = Command::new(env!("CARGO_BIN_EXE_ordenar"))
            .args(args)
            .current_dir(self.tmp.path())
            .env("ORGANIZADOR_HOME", self.home())
            .stdin(std::process::Stdio::null())
            .output()
            .expect("ejecutar ordenar");
        Salida {
            codigo: o.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&o.stdout).into_owned(),
            err: String::from_utf8_lossy(&o.stderr).into_owned(),
        }
    }

    fn ids(&self) -> Vec<String> {
        let dir = self.home().join("historial");
        let mut v: Vec<String> = match fs::read_dir(&dir) {
            Ok(it) => it
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter_map(|n| n.strip_suffix(".json").map(str::to_string))
                .collect(),
            Err(_) => Vec::new(),
        };
        v.sort();
        v
    }
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn mk(p: &Path) {
    mkc(p, "x");
}

fn mkc(p: &Path, c: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, c).unwrap();
}

fn mk_t(p: &Path, anio: i32, mes: u32) {
    mk(p);
    let t = Local
        .with_ymd_and_hms(anio, mes, 15, 12, 0, 0)
        .single()
        .unwrap()
        .timestamp();
    let momento = std::time::UNIX_EPOCH + std::time::Duration::from_secs(t as u64);
    let archivo = std::fs::File::options().write(true).open(p).unwrap();
    archivo.set_modified(momento).unwrap();
}

fn archivos(c: &Path) -> Vec<String> {
    fn rec(base: &Path, d: &Path, v: &mut Vec<String>) {
        for e in fs::read_dir(d).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_dir() {
                rec(base, &e.path(), v);
            } else {
                let rel = e.path().strip_prefix(base).unwrap().to_path_buf();
                let partes: Vec<String> = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect();
                v.push(partes.join("/"));
            }
        }
    }
    let mut v = Vec::new();
    rec(c, c, &mut v);
    v.sort();
    v
}

#[test]
fn historial_es_json_valido_desde_el_cli() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk(&c.join("a.jpg"));
    assert_eq!(t.ordenar(&[s(&c), "--aplicar"]).codigo, 0);
    let ids = t.ids();
    assert_eq!(ids.len(), 1);
    let txt =
        fs::read_to_string(t.home().join("historial").join(format!("{}.json", ids[0]))).unwrap();
    let dato: serde_json::Value = serde_json::from_str(&txt).unwrap();
    assert!(dato["movimientos"][0]["origen"]
        .as_str()
        .unwrap()
        .ends_with("a.jpg"));
}

#[test]
fn vista_previa_por_defecto() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("b.jpg"));
    mk(&c.join("c.pdf"));
    let r = t.ordenar(&[s(&c)]);
    assert_eq!(r.codigo, 0);
    assert!(r.out.contains("Imágenes (2 archivos)") && r.out.contains("PDF (1 archivo)"));
    assert!(r.out.contains("--aplicar"));
    assert_eq!(archivos(&c), ["a.jpg", "b.jpg", "c.pdf"]);
    assert!(t.ids().is_empty());
}

#[test]
fn aplicar_y_deshacer_ultimo() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk(&c.join("a.jpg"));
    assert_eq!(t.ordenar(&[s(&c), "--aplicar"]).codigo, 0);
    assert_eq!(archivos(&c), ["Imágenes/a.jpg"]);
    let r = t.ordenar(&["historial"]);
    assert_eq!(r.codigo, 0);
    assert!(r.out.contains("aplicada"));
    assert_eq!(t.ordenar(&["deshacer", "--ultimo"]).codigo, 0);
    assert_eq!(archivos(&c), ["a.jpg"]);
    assert!(!c.join("Imágenes").exists());
    // Una segunda vez no hace nada más: la operación ya está deshecha.
    let r = t.ordenar(&["deshacer"]);
    assert_eq!(r.codigo, 0);
    assert_eq!(
        r.out.lines().last(),
        Some("No hay operaciones para deshacer.")
    );
    let r = t.ordenar(&["historial"]);
    assert_eq!(r.codigo, 0);
    assert!(r.out.contains("deshecha"));
}

#[test]
fn deshacer_por_id_elige_la_operacion() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk(&c.join("a.jpg"));
    t.ordenar(&[s(&c), "--aplicar"]);
    mk(&c.join("b.pdf"));
    t.ordenar(&[s(&c), "--aplicar"]);
    let primero = t.ids()[0].clone();
    assert_eq!(t.ordenar(&["deshacer", &primero]).codigo, 0);
    assert_eq!(archivos(&c), ["PDF/b.pdf", "a.jpg"]);
    let r = t.ordenar(&["deshacer", &primero]);
    assert_eq!(r.codigo, 1); // ya deshecha
    assert_eq!(
        r.err,
        format!("Error: la operación {primero} ya fue deshecha.\n")
    );
}

#[test]
fn deshacer_id_inexistente() {
    let t = Caso::nuevo();
    let r = t.ordenar(&["deshacer", "nope"]);
    assert_eq!(r.codigo, 1);
    assert!(r.err.contains("Error"));
}

#[test]
fn deshacer_parcial_permite_reintentar() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mkc(&c.join("a.jpg"), "orig");
    t.ordenar(&[s(&c), "--aplicar"]);
    mkc(&c.join("a.jpg"), "ocupante");
    let r = t.ordenar(&["deshacer"]);
    assert!(r.out.contains("ocupada"));
    assert!(r.out.contains("Queda por devolver: 1 archivo"));
    assert_eq!(r.codigo, 2);
    fs::rename(c.join("a.jpg"), c.join("movido.txt")).unwrap();
    assert_eq!(t.ordenar(&["deshacer"]).codigo, 0);
    assert_eq!(fs::read_to_string(c.join("a.jpg")).unwrap(), "orig");
    assert!(!c.join("Imágenes").exists());
}

#[test]
fn deshacer_dice_si_alguno_ya_no_estaba() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("b.pdf"));
    t.ordenar(&[s(&c), "--aplicar"]);
    fs::rename(c.join("Imágenes"), c.join("Fotos")).unwrap();
    let r = t.ordenar(&["deshacer"]);
    assert!(r.out.contains("volvió 1 archivo"), "{}", r.out);
    assert!(r.out.contains("ya no está"), "{}", r.out);
    assert_eq!(r.codigo, 2);
    assert_eq!(archivos(&c), ["Fotos/a.jpg", "b.pdf"]);
}

/// Si no, `ordenar "$X" --aplicar` con `X` sin valor ordenaría la carpeta actual.
#[test]
fn una_carpeta_sin_nombre_no_es_la_actual() {
    let t = Caso::nuevo();
    let r = t.ordenar(&["", "--aplicar"]);
    assert_eq!(r.codigo, 1);
    assert!(r.err.contains("vacío"), "{}", r.err);
}

#[test]
fn carpeta_invalida_codigo_1() {
    let t = Caso::nuevo();
    let r = t.ordenar(&[s(&t.tmp.path().join("no_existe"))]);
    assert_eq!(r.codigo, 1);
    assert!(r.err.contains("no existe"));
}

#[test]
fn sin_argumentos_codigo_1() {
    let t = Caso::nuevo();
    let r = t.ordenar(&[]);
    assert_eq!(r.codigo, 1);
    assert_eq!(
        r.err,
        "ordenar: error: indicá al menos una CARPETA (usá --help para ver la ayuda).\n"
    );
}

#[test]
fn opcion_invalida_codigo_1() {
    let t = Caso::nuevo();
    assert_eq!(t.ordenar(&["--por", "color", "x"]).codigo, 1);
}

#[test]
fn ayuda_codigo_0() {
    let t = Caso::nuevo();
    let r = t.ordenar(&["--help"]);
    assert_eq!(r.codigo, 0);
    assert!(r.out.contains("--aplicar"));
}

#[test]
fn varias_carpetas_y_una_invalida() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk(&c.join("a.jpg"));
    let r = t.ordenar(&[s(&c), s(&t.tmp.path().join("nada")), "--aplicar"]);
    assert_eq!(r.codigo, 1);
    assert_eq!(archivos(&c), ["Imágenes/a.jpg"]);
}

#[test]
fn opciones_combinadas() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk_t(&c.join("a.txt"), 2020, 2);
    mk_t(&c.join("s/b.txt"), 2020, 2);
    mk_t(&c.join("s/c.tmp"), 2020, 2);
    mk(&c.join(".h.txt"));
    let r = t.ordenar(&[
        s(&c),
        "--recursivo",
        "--por",
        "fecha",
        "--excluir",
        "*.tmp",
        "--aplicar",
    ]);
    assert_eq!(r.codigo, 0, "{}{}", r.out, r.err);
    assert_eq!(
        archivos(&c),
        [
            ".h.txt",
            "2020/02-Febrero/a.txt",
            "2020/02-Febrero/b.txt",
            "s/c.tmp"
        ]
    );
}

#[test]
fn fallo_devuelve_2() {
    // Son archivos, y se quedan: no se puede crear la carpeta de destino.
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk(&c.join("a.jpg"));
    mk(&c.join("Imágenes"));
    mk(&c.join("Imágenes (archivos)"));
    let r = t.ordenar(&[s(&c), "--excluir", "Imágenes*", "--aplicar"]);
    assert_eq!(r.codigo, 2, "{}{}", r.out, r.err);
    assert!(r.out.contains("No se pudo mover 1:"), "{}", r.out);
    assert!(r.out.contains("a.jpg: "));
    assert!(t.ids().is_empty()); // nada movido: no se guarda historial
}

#[test]
fn avisa_proyectos_saltados() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk(&c.join("p/.git/HEAD"));
    mk(&c.join("a.jpg"));
    let r = t.ordenar(&[s(&c), "--recursivo"]);
    assert_eq!(r.codigo, 0);
    assert!(r
        .out
        .contains("Se quedan en su lugar: 1 carpeta de un proyecto."));
}

#[test]
fn ayuda_del_binario() {
    // Equivale a `python -m organizador --help`.
    let t = Caso::nuevo();
    let r = t.ordenar(&["--help"]);
    assert!(r.codigo == 0 && r.out.contains("ordenar"));
}

// ------------------------------------------------ analizador de argumentos

#[test]
fn version_y_abreviaturas() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk(&c.join("a.jpg"));
    let r = t.ordenar(&["--version"]);
    assert_eq!(
        (r.codigo, r.out.as_str()),
        (0, concat!("ordenar ", env!("CARGO_PKG_VERSION"), "\n"))
    );
    let r = t.ordenar(&["--apl", s(&c)]);
    assert_eq!(r.codigo, 0);
    assert_eq!(archivos(&c), ["Imágenes/a.jpg"]);
    let r = t.ordenar(&["--por=fecha", s(&c)]);
    assert_eq!(r.codigo, 0);
}

#[test]
fn errores_de_uso_con_texto_en_espanol() {
    let t = Caso::nuevo();
    let r = t.ordenar(&["--por"]);
    assert_eq!(r.codigo, 1);
    assert!(r
        .err
        .ends_with("ordenar: error: argumento --por: se esperaba un valor\n"));
    assert!(r.err.starts_with("uso: ordenar [-h] [--aplicar]"));
    let r = t.ordenar(&["x", "--aplicar", "y"]);
    assert!(r
        .err
        .ends_with("ordenar: error: argumentos no reconocidos: y\n"));
    let r = t.ordenar(&["--aplicar=1"]);
    assert!(r
        .err
        .ends_with("ordenar: error: argumento --aplicar: no lleva ningún valor, y dice '1'\n"));
    let r = t.ordenar(&["deshacer", "--ultimo", "x"]);
    assert!(r
        .err
        .ends_with("ordenar deshacer: error: argumento ID: no se puede usar junto con --ultimo\n"));
    let r = t.ordenar(&["deshacer", "x", "--ultimo"]);
    assert!(r
        .err
        .ends_with("ordenar deshacer: error: argumento --ultimo: no se puede usar junto con ID\n"));
    let r = t.ordenar(&["historial", "x"]);
    assert!(r
        .err
        .ends_with("ordenar historial: error: argumentos no reconocidos: x\n"));
}

#[test]
fn ayudas_de_subcomandos_y_h_pegado() {
    let t = Caso::nuevo();
    let r = t.ordenar(&["historial", "-h"]);
    assert_eq!(r.codigo, 0);
    assert!(r.out.starts_with("uso: ordenar historial [-h]\n"));
    let r = t.ordenar(&["deshacer", "-hx"]); // como argparse: muestra la ayuda
    assert_eq!(r.codigo, 0);
    assert!(r
        .out
        .starts_with("uso: ordenar deshacer [-h] [--ultimo | ID]\n"));
}

#[test]
fn separador_doble_guion_y_posicionales_intercalados() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk(&c.join("a.jpg"));
    // Después de `--` todo es una carpeta (aunque parezca opción).
    let r = t.ordenar(&[s(&c), "--", "--aplicar"]);
    assert_eq!(r.codigo, 1);
    assert_eq!(r.err, "Error: La carpeta '--aplicar' no existe.\n");
    // Carpeta, opción y otra carpeta: como en argparse, la segunda sobra.
    let r = t.ordenar(&[s(&c), "--aplicar", "otra"]);
    assert_eq!(r.codigo, 1);
    assert!(r.err.ends_with("argumentos no reconocidos: otra\n"));
    // Opción primero y carpeta después sí funciona.
    let r = t.ordenar(&["--aplicar", s(&c)]);
    assert_eq!(r.codigo, 0);
}

// ------------------------------------------------------- subcomando gui

#[test]
fn gui_sin_ejecutable_da_error_claro() {
    // Se copia el binario a una carpeta vacía: junto a él no hay interfaz que lanzar.
    let dir = tempfile::tempdir().unwrap();
    let nombre = if cfg!(windows) {
        "ordenar.exe"
    } else {
        "ordenar"
    };
    let copia = dir.path().join(nombre);
    // Enlace duro si se puede: ejecutar un archivo recién copiado puede fallar en Linux
    // con "Text file busy" mientras otro hilo de tests está lanzando un proceso.
    if std::fs::hard_link(env!("CARGO_BIN_EXE_ordenar"), &copia).is_err() {
        std::fs::copy(env!("CARGO_BIN_EXE_ordenar"), &copia).unwrap();
    }
    let mut intento = 0;
    let salida = loop {
        match std::process::Command::new(&copia).arg("gui").output() {
            Ok(salida) => break salida,
            Err(e) if intento < 20 => {
                intento += 1;
                eprintln!("reintento {intento}: {e}");
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(e) => panic!("no se pudo ejecutar la copia: {e}"),
        }
    };
    assert_eq!(salida.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&salida.stderr)
        .starts_with("Error: no se encontró la interfaz con ventanas"));
}

#[test]
fn gui_con_argumentos_extra_se_trata_como_carpeta() {
    let t = Caso::nuevo();
    let r = t.ordenar(&["gui", "x"]);
    assert_eq!(r.codigo, 1);
    assert_eq!(
        r.err,
        "Error: La carpeta 'gui' no existe.\nError: La carpeta 'x' no existe.\n"
    );
}

// -------------------------------------------------------------- historial

#[test]
fn listado_del_historial_tiene_columnas_fijas() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk(&c.join("a.jpg"));
    t.ordenar(&[s(&c), "--aplicar"]);
    let r = t.ordenar(&["historial"]);
    let id = &t.ids()[0];
    let linea = r.out.lines().next().unwrap();
    let (cabeza, resto) = linea.split_at(id.len());
    assert_eq!(cabeza, id);
    // "  fecha(19)  aplicada  1 archivo(+3 de relleno)  raiz"
    assert!(resto.starts_with("  20"), "{linea}");
    assert!(resto.contains("  aplicada  1 archivo     "), "{linea}");
    let raiz = organizador_core::nucleo::validar_carpeta(&c).unwrap();
    assert!(linea.ends_with(raiz.to_str().unwrap()));
}

#[test]
fn pregunta_antes_de_ordenar_un_programa() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    for n in ["Juego.exe", "motor.dll", "leeme.txt"] {
        mk(&c.join(n));
    }
    let r = t.ordenar(&[s(&c)]);
    assert_eq!(r.codigo, 0);
    assert!(r.out.contains("Atención: esta carpeta parece un programa."));
    let r = t.ordenar(&[s(&c), "--aplicar"]);
    assert_eq!(r.codigo, 1);
    assert!(r.err.contains("agregá --igual"), "{}", r.err);
    assert_eq!(archivos(&c), ["Juego.exe", "leeme.txt", "motor.dll"]);
    let r = t.ordenar(&[s(&c), "--aplicar", "--igual"]);
    assert_eq!(r.codigo, 0, "{}{}", r.out, r.err);
    assert!(c.join("Documentos/leeme.txt").is_file());
}

#[test]
fn junta_carpetas_y_las_devuelve() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk(&c.join("Viaje/foto.jpg"));
    mk(&c.join("nota.txt"));
    let r = t.ordenar(&[s(&c), "--juntar-carpetas"]);
    assert!(
        r.out.contains("Carpetas (1 carpeta)")
            && r.out.contains("Total: 1 archivo y 1 carpeta para mover."),
        "{}",
        r.out
    );
    let r = t.ordenar(&[s(&c), "--juntar-carpetas", "--aplicar"]);
    assert!(
        r.out.contains("Se movieron 1 archivo y 1 carpeta."),
        "{}",
        r.out
    );
    assert_eq!(
        archivos(&c),
        ["Carpetas/Viaje/foto.jpg", "Documentos/nota.txt"]
    );
    let r = t.ordenar(&["historial"]);
    assert!(r.out.contains("1 archivo y 1 carpeta"), "{}", r.out);
    let r = t.ordenar(&["deshacer"]);
    assert_eq!(r.codigo, 0);
    assert!(r.out.contains("volvieron 2 elementos."), "{}", r.out);
    assert_eq!(archivos(&c), ["Viaje/foto.jpg", "nota.txt"]);
}

#[test]
fn los_errores_de_uso_se_entienden() {
    let t = Caso::nuevo();
    let r = t.ordenar(&["d", "--i"]);
    assert_eq!(r.codigo, 1);
    let e = "opción ambigua: --i puede ser --incluir-ocultos, --igual";
    assert!(r.err.contains(e), "{}", r.err);
}

#[cfg(unix)]
#[test]
fn un_nombre_no_puede_darle_ordenes_a_la_terminal() {
    let t = Caso::nuevo();
    let c = t.carpeta();
    mk(&c.join("a\u{1b}[2Jb.txt"));
    let r = t.ordenar(&[s(&c)]);
    assert!(r.out.contains("a\u{fffd}[2Jb.txt"), "{:?}", r.out);
}
