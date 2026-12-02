//! Interfaz de línea de comandos (comando `ordenar`).
//!
//! Port fiel de `organizador/cli.py`: mismos flags, subcomandos, mensajes y
//! códigos de salida (0 ok, 1 error de uso/carpeta inválida, 2 fallos al mover).
//! La entrada y las salidas se inyectan ([`Es`]) para poder probar todo en proceso.

pub mod argparse;

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use argparse::{Accion, Id, Nargs, Opcion, Parseado, Parser, Posicional};
use organizador_core::categorias;
use organizador_core::historial::{self, Registro};
use organizador_core::nucleo::{self, Modo, Opciones, Plan};
use organizador_core::Error;

/// Entrada y salidas del programa.
pub struct Es<'a> {
    /// Entrada estándar (para el modo interactivo).
    pub stdin: &'a mut dyn BufRead,
    /// Salida estándar.
    pub stdout: &'a mut dyn Write,
    /// Salida de errores.
    pub stderr: &'a mut dyn Write,
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

const AYUDA_ORDENAR: &str = include_str!("textos/ayuda_ordenar.txt");
const AYUDA_DESHACER: &str = include_str!("textos/ayuda_deshacer.txt");
const AYUDA_HISTORIAL: &str = include_str!("textos/ayuda_historial.txt");
const USO_ORDENAR: &str = include_str!("textos/uso_ordenar.txt");
const USO_DESHACER: &str = include_str!("textos/uso_deshacer.txt");
const USO_HISTORIAL: &str = include_str!("textos/uso_historial.txt");

fn opcion_ayuda() -> Opcion {
    Opcion {
        nombres: &["-h", "--help"],
        accion: Accion::Ayuda,
        dest: "help",
        validas: &[],
    }
}

fn parser_ordenar() -> Parser {
    Parser {
        prog: "ordenar",
        uso: USO_ORDENAR,
        ayuda: AYUDA_ORDENAR,
        version: format!("ordenar {VERSION}"),
        opciones: vec![
            opcion_ayuda(),
            Opcion {
                nombres: &["--aplicar"],
                accion: Accion::Bandera,
                dest: "aplicar",
                validas: &[],
            },
            Opcion {
                nombres: &["--por"],
                accion: Accion::Guardar,
                dest: "por",
                validas: &nucleo::MODOS,
            },
            Opcion {
                nombres: &["--recursivo"],
                accion: Accion::Bandera,
                dest: "recursivo",
                validas: &[],
            },
            Opcion {
                nombres: &["--incluir-ocultos"],
                accion: Accion::Bandera,
                dest: "incluir_ocultos",
                validas: &[],
            },
            Opcion {
                nombres: &["--excluir"],
                accion: Accion::Anexar,
                dest: "excluir",
                validas: &[],
            },
            Opcion {
                nombres: &["--version"],
                accion: Accion::Version,
                dest: "version",
                validas: &[],
            },
        ],
        posicional: Some(Posicional {
            dest: "carpetas",
            metavar: "CARPETA",
            nargs: Nargs::Cualquiera,
        }),
        excluyentes: Vec::new(),
    }
}

fn parser_deshacer() -> Parser {
    Parser {
        prog: "ordenar deshacer",
        uso: USO_DESHACER,
        ayuda: AYUDA_DESHACER,
        version: String::new(),
        opciones: vec![
            opcion_ayuda(),
            Opcion {
                nombres: &["--ultimo"],
                accion: Accion::Bandera,
                dest: "ultimo",
                validas: &[],
            },
        ],
        posicional: Some(Posicional {
            dest: "id",
            metavar: "ID",
            nargs: Nargs::Opcional,
        }),
        excluyentes: vec![vec![Id::Opt(1), Id::Pos]],
    }
}

fn parser_historial() -> Parser {
    Parser {
        prog: "ordenar historial",
        uso: USO_HISTORIAL,
        ayuda: AYUDA_HISTORIAL,
        version: String::new(),
        opciones: vec![opcion_ayuda()],
        posicional: None,
        excluyentes: Vec::new(),
    }
}

/// Analiza con `parser`; ante ayuda/error escribe la salida y devuelve el código.
fn analizar(parser: &Parser, args: &[String], es: &mut Es) -> Result<Parseado, i32> {
    parser.analizar(args).map_err(|s| {
        let _ = es.stdout.write_all(s.stdout.as_bytes());
        let _ = es.stderr.write_all(s.stderr.as_bytes());
        s.codigo
    })
}

fn err(es: &mut Es, texto: &str) {
    let _ = writeln!(es.stderr, "{texto}");
}

fn plural(n: usize, singular: &str, plural: &str) -> String {
    format!("{} {}", n, if n == 1 { singular } else { plural })
}

fn relativo(ruta: &Path, base: &Path) -> String {
    match ruta.strip_prefix(base) {
        Ok(r) => r.display().to_string(),
        Err(_) => ruta.display().to_string(),
    }
}

fn mostrar_vista_previa(es: &mut Es, plan: &Plan) {
    let _ = writeln!(es.stdout, "Carpeta: {}", plan.raiz.display());
    if plan.is_empty() {
        let _ = writeln!(es.stdout, "  No hay archivos para mover.");
    }
    let mut grupos: Vec<(String, Vec<&nucleo::Movimiento>)> = categorias::nombres_de_categorias()
        .into_iter()
        .map(|c| (c.to_string(), Vec::new()))
        .collect();
    for m in plan {
        match grupos.iter_mut().find(|(c, _)| *c == m.categoria) {
            Some((_, v)) => v.push(m),
            None => grupos.push((m.categoria.clone(), vec![m])),
        }
    }
    for (cat, movs) in &grupos {
        if movs.is_empty() {
            continue;
        }
        let _ = writeln!(
            es.stdout,
            "  {} ({})",
            cat,
            plural(movs.len(), "archivo", "archivos")
        );
        for m in movs {
            let _ = writeln!(
                es.stdout,
                "    {}  ->  {}",
                relativo(&m.origen, &plan.raiz),
                relativo(&m.destino, &plan.raiz)
            );
        }
    }
    if !plan.is_empty() {
        let _ = writeln!(
            es.stdout,
            "  Total: {} para mover.",
            plural(plan.len(), "archivo", "archivos")
        );
    }
}

fn mostrar_avisos(es: &mut Es, avisos: &[String]) {
    for a in avisos {
        let _ = writeln!(es.stdout, "  Aviso: {a}");
    }
}

fn mostrar_registro(es: &mut Es, registro: &Registro, raiz: &Path) {
    let _ = writeln!(es.stdout, "Carpeta: {}", raiz.display());
    let _ = writeln!(
        es.stdout,
        "  Se movieron {}.",
        plural(registro.movimientos.len(), "archivo", "archivos")
    );
    if !registro.carpetas_borradas.is_empty() {
        let _ = writeln!(
            es.stdout,
            "  Se borraron {}.",
            plural(
                registro.carpetas_borradas.len(),
                "carpeta vacía",
                "carpetas vacías"
            )
        );
    }
    if !registro.fallos.is_empty() {
        let _ = writeln!(
            es.stdout,
            "  No se pudieron mover {}:",
            plural(registro.fallos.len(), "archivo", "archivos")
        );
        for f in &registro.fallos {
            let _ = writeln!(es.stdout, "    {}: {}", f.origen, f.error);
        }
    }
    if let Some(id) = registro.id.as_deref().filter(|i| !i.is_empty()) {
        let _ = writeln!(
            es.stdout,
            "  ID de la operación: {id}  (para revertir: ordenar deshacer {id})"
        );
    }
}

/// Errores que en Python terminarían con un traceback (código 1).
fn error_inesperado(es: &mut Es, e: &Error) -> i32 {
    err(es, &format!("Error: {e}"));
    1
}

fn cmd_ordenar(args: &[String], es: &mut Es) -> i32 {
    let p = match analizar(&parser_ordenar(), args, es) {
        Ok(p) => p,
        Err(c) => return c,
    };
    if p.posicionales.is_empty() {
        err(
            es,
            "ordenar: error: indicá al menos una CARPETA (usá --help para ver la ayuda).",
        );
        return 1;
    }
    let modo = match p.valores.get("por").and_then(|v| v.last()) {
        Some(v) => v.parse::<Modo>().unwrap_or_default(),
        None => Modo::Tipo,
    };
    let aplicar = p.banderas.contains("aplicar");
    let opciones = Opciones {
        recursivo: p.banderas.contains("recursivo"),
        incluir_ocultos: p.banderas.contains("incluir_ocultos"),
        excluir: p.valores.get("excluir").cloned().unwrap_or_default(),
    };
    let mut codigo = 0;
    let mut hubo_fallos = false;
    let mut vistas: Vec<String> = Vec::new();
    for carpeta in &p.posicionales {
        let plan = match nucleo::planificar(PathBuf::from(carpeta), modo, &opciones) {
            Ok(plan) => plan,
            Err(Error::CarpetaInvalida(m)) => {
                err(es, &format!("Error: {m}"));
                codigo = 1;
                continue;
            }
            Err(e) => return error_inesperado(es, &e),
        };
        let clave = organizador_core::unicode::casefold(&plan.raiz.to_string_lossy());
        if vistas.contains(&clave) {
            continue;
        }
        vistas.push(clave);
        if aplicar {
            let registro = match nucleo::aplicar(&plan, true) {
                Ok(r) => r,
                Err(e) => return error_inesperado(es, &e),
            };
            mostrar_registro(es, &registro, &plan.raiz);
            mostrar_avisos(es, &plan.avisos);
            hubo_fallos = hubo_fallos || !registro.fallos.is_empty();
        } else {
            mostrar_vista_previa(es, &plan);
            mostrar_avisos(es, &plan.avisos);
        }
    }
    if !aplicar && codigo == 0 {
        let _ = writeln!(
            es.stdout,
            "\nEsto fue solo una vista previa: no se movió ningún archivo."
        );
        let _ = writeln!(es.stdout, "Usá --aplicar para ejecutar los movimientos.");
    }
    if codigo != 0 {
        return codigo;
    }
    if hubo_fallos {
        2
    } else {
        0
    }
}

fn cmd_deshacer(args: &[String], es: &mut Es) -> i32 {
    let p = match analizar(&parser_deshacer(), args, es) {
        Ok(p) => p,
        Err(c) => return c,
    };
    let id = p.posicionales.first().filter(|i| !i.is_empty());
    let cargado = match id {
        Some(id) => historial::cargar(id).map(Some),
        None => historial::ultimo(),
    };
    let mut registro = match cargado {
        Ok(Some(r)) => r,
        Ok(None) => {
            let _ = writeln!(es.stdout, "No hay operaciones para deshacer.");
            return 0;
        }
        Err(e) => return error_inesperado(es, &e),
    };
    if id.is_some() && registro.deshecha {
        err(
            es,
            &format!(
                "Error: la operación {} ya fue deshecha.",
                registro.id.as_deref().unwrap_or_default()
            ),
        );
        return 1;
    }
    let resultado = nucleo::deshacer(&registro);
    if let Err(e) = historial::marcar_deshecho(&mut registro, &resultado) {
        return error_inesperado(es, &e);
    }
    let _ = writeln!(
        es.stdout,
        "Operación {}: se restauraron {}.",
        registro.id.as_deref().unwrap_or_default(),
        plural(resultado.restaurados.len(), "archivo", "archivos")
    );
    if !resultado.carpetas_recreadas.is_empty() {
        let _ = writeln!(
            es.stdout,
            "  Se recrearon {}.",
            plural(resultado.carpetas_recreadas.len(), "carpeta", "carpetas")
        );
    }
    if !resultado.carpetas_borradas.is_empty() {
        let _ = writeln!(
            es.stdout,
            "  Se borraron {}.",
            plural(
                resultado.carpetas_borradas.len(),
                "carpeta vacía",
                "carpetas vacías"
            )
        );
    }
    for s in &resultado.saltados {
        let _ = writeln!(
            es.stdout,
            "  Aviso: se saltó '{}' ({}).",
            s.origen, s.motivo
        );
    }
    for f in &resultado.fallos {
        let _ = writeln!(es.stdout, "  Error: {}: {}", f.origen, f.error);
    }
    if resultado.fallos.is_empty() {
        0
    } else {
        2
    }
}

fn cmd_historial(args: &[String], es: &mut Es) -> i32 {
    if let Err(c) = analizar(&parser_historial(), args, es) {
        return c;
    }
    let registros = match historial::listar() {
        Ok(r) => r,
        Err(e) => return error_inesperado(es, &e),
    };
    if registros.is_empty() {
        let _ = writeln!(es.stdout, "El historial está vacío.");
        return 0;
    }
    for r in &registros {
        let estado = if r.deshecha { "deshecha" } else { "aplicada" };
        let n = plural(r.movimientos.len(), "archivo", "archivos");
        let _ = writeln!(
            es.stdout,
            "{}  {}  {:<8}  {:<12}  {}",
            r.id.as_deref().unwrap_or_default(),
            r.fecha,
            estado,
            n,
            r.raiz.as_deref().unwrap_or_default()
        );
    }
    0
}

fn cmd_gui(es: &mut Es) -> i32 {
    let nombre = if cfg!(windows) {
        "organizador.exe"
    } else {
        "organizador"
    };
    let ruta = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join(nombre)))
        .filter(|r| r.is_file());
    let Some(ruta) = ruta else {
        err(
            es,
            "Error: no se encontró la interfaz con ventanas (el ejecutable 'organizador' \
             junto a este programa). Usá la versión de terminal (ordenar --help).",
        );
        return 1;
    };
    match std::process::Command::new(&ruta).status() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            err(
                es,
                &format!("Error: no se pudo abrir la interfaz con ventanas: {e}"),
            );
            1
        }
    }
}

/// `input(prompt)`: `None` si se acabó la entrada (`EOFError`).
fn input(es: &mut Es, prompt: &str) -> Option<String> {
    let _ = write!(es.stdout, "{prompt}");
    let _ = es.stdout.flush();
    let mut linea = String::new();
    match es.stdin.read_line(&mut linea) {
        Ok(0) | Err(_) => None,
        Ok(_) => {
            if linea.ends_with('\n') {
                linea.pop();
                if linea.ends_with('\r') {
                    linea.pop();
                }
            }
            Some(linea)
        }
    }
}

/// Asistente paso a paso: se usa al abrir el programa sin argumentos (doble clic).
fn modo_interactivo(es: &mut Es) -> i32 {
    let _ = writeln!(es.stdout, "Organizador de archivos");
    let _ = writeln!(
        es.stdout,
        "Ordena una carpeta moviendo cada archivo a una subcarpeta según su tipo."
    );
    let _ = writeln!(
        es.stdout,
        "Primero vas a ver una vista previa; no se mueve nada sin tu confirmación.\n"
    );
    let mut codigo = 0;
    loop {
        let Some(texto) = input(
            es,
            "Carpeta a ordenar (podés arrastrarla acá; Enter para salir): ",
        ) else {
            let _ = writeln!(es.stdout);
            break;
        };
        let texto = texto
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string();
        if texto.is_empty() {
            break;
        }
        if texto.to_lowercase() == "deshacer" {
            codigo = main_con(&["deshacer".to_string()], false, es);
            let _ = writeln!(es.stdout);
            continue;
        }
        let carpeta = expandir(&texto);
        codigo = main_con(std::slice::from_ref(&carpeta), false, es);
        if codigo == 0 {
            let plan =
                match nucleo::planificar(PathBuf::from(&carpeta), Modo::Tipo, &Opciones::default())
                {
                    Ok(p) => p,
                    Err(e) => return error_inesperado(es, &e),
                };
            if !plan.is_empty() {
                let Some(resp) = input(es, "\n¿Mover estos archivos? (s/n): ") else {
                    let _ = writeln!(es.stdout);
                    break;
                };
                if matches!(resp.trim().to_lowercase().as_str(), "s" | "si" | "sí") {
                    codigo = main_con(&[carpeta.clone(), "--aplicar".to_string()], false, es);
                    let _ = writeln!(
                        es.stdout,
                        "Si te arrepentís, escribí 'deshacer' como carpeta."
                    );
                }
            }
        }
        let _ = writeln!(es.stdout);
    }
    codigo
}

/// `os.path.expanduser` para el modo interactivo.
fn expandir(texto: &str) -> String {
    if texto == "~" || texto.starts_with("~/") || (cfg!(windows) && texto.starts_with("~\\")) {
        if let Some(h) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(PathBuf::from)
            .or_else(std::env::home_dir)
        {
            return format!("{}{}", h.display(), &texto[1..]);
        }
    }
    texto.to_string()
}

/// Punto de entrada. Códigos: 0 ok, 1 error de uso/carpeta inválida, 2 fallos al mover.
///
/// `args` no incluye el nombre del programa. `interactivo` es `true` cuando se
/// ejecutó sin argumentos y la entrada es una terminal.
pub fn main_con(args: &[String], interactivo: bool, es: &mut Es) -> i32 {
    if interactivo {
        return modo_interactivo(es);
    }
    match args.first().map(String::as_str) {
        Some("deshacer") => cmd_deshacer(&args[1..], es),
        Some("gui") if args.len() == 1 => cmd_gui(es),
        Some("historial") => cmd_historial(&args[1..], es),
        _ => cmd_ordenar(args, es),
    }
}
