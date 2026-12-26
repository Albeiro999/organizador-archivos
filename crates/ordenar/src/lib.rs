//! Interfaz de línea de comandos (comando `ordenar`).
//!
//! Códigos de salida: 0 ok, 1 error de uso o carpeta inválida, 2 hubo archivos que no se
//! pudieron mover. La entrada y las salidas se inyectan ([`Es`]) para poder probar todo en
//! proceso.

#![forbid(unsafe_code)]

pub mod argparse;

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use argparse::{Accion, Id, Nargs, Opcion, Parseado, Parser, Posicional};
use organizador_core::categorias;
use organizador_core::controlador;
use organizador_core::historial::{self, Estado, Registro, TipoOperacion};
use organizador_core::nucleo::{self, Modo, Opciones, OpcionesDeshacer, Plan, Seguimiento};
use organizador_core::protegidos::Motivo;
use organizador_core::textos::{archivos_y_carpetas, enumerar, plural, segun};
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
                nombres: &["--juntar-carpetas"],
                accion: Accion::Bandera,
                dest: "juntar_carpetas",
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
                nombres: &["--igual"],
                accion: Accion::Bandera,
                dest: "igual",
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
    // La salida normal va con memoria intermedia: sin esto, el error aparecería antes.
    let _ = es.stdout.flush();
    let _ = writeln!(es.stderr, "{texto}");
}

/// Para mostrar. Un nombre puede traer códigos que la terminal obedecería.
fn relativo(ruta: &Path, base: &Path) -> String {
    let r = ruta.strip_prefix(base).unwrap_or(ruta);
    r.to_string_lossy()
        .replace(|c: char| c.is_control(), "\u{fffd}")
}

fn mostrar_vista_previa(es: &mut Es, plan: &Plan) {
    let _ = writeln!(es.stdout, "Carpeta: {}", plan.raiz.display());
    if plan.is_empty() {
        let _ = writeln!(es.stdout, "  No hay archivos para mover.");
    }
    let mut grupos: Vec<(String, Vec<&nucleo::Movimiento>)> = categorias::nombres_de_categorias()
        .into_iter()
        .chain([categorias::CARPETAS])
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
        let _ = writeln!(es.stdout, "  {} ({})", cat, contar(movs.iter().copied()));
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
        let _ = writeln!(es.stdout, "  Total: {} para mover.", contar(plan.iter()));
    }
    if !plan.se_vacian.is_empty() {
        let nombres: Vec<String> = plan
            .se_vacian
            .iter()
            .map(|c| relativo(c, &plan.raiz))
            .collect();
        let _ = writeln!(
            es.stdout,
            "  {}: {}.",
            segun(
                nombres.len(),
                "Queda vacía y se quita",
                "Quedan vacías y se quitan"
            ),
            enumerar(&nombres)
        );
    }
    if let Some(m) = plan.parece {
        let _ = writeln!(es.stdout, "  Atención: {}", advertencia(m));
    }
}

/// `12 archivos y 3 carpetas`.
fn contar<'a>(movimientos: impl Iterator<Item = &'a nucleo::Movimiento>) -> String {
    let (mut archivos, mut carpetas) = (0, 0);
    for m in movimientos {
        *(if m.es_carpeta {
            &mut carpetas
        } else {
            &mut archivos
        }) += 1;
    }
    archivos_y_carpetas(archivos, carpetas)
}

fn advertencia(m: Motivo) -> String {
    let que = if m == Motivo::Proyecto {
        "un proyecto"
    } else {
        "un programa"
    };
    format!("esta carpeta parece {que}. Si se separan sus archivos, puede dejar de funcionar.")
}

fn mostrar_avisos(es: &mut Es, plan: &Plan) {
    let mut motivos: Vec<(Motivo, usize)> = Vec::new();
    for o in plan.omitidos.iter().filter(|o| !o.motivo.discreto()) {
        match motivos.iter_mut().find(|(m, _)| *m == o.motivo) {
            Some((_, n)) => *n += 1,
            None => motivos.push((o.motivo, 1)),
        }
    }
    if !motivos.is_empty() {
        let partes: Vec<String> = motivos.iter().map(|(m, n)| m.contar(*n)).collect();
        let _ = writeln!(es.stdout, "  Se quedan en su lugar: {}.", enumerar(&partes));
    }
    for a in &plan.avisos {
        let _ = writeln!(es.stdout, "  Aviso: {a}");
    }
}

fn mostrar_registro(es: &mut Es, registro: &Registro, raiz: &Path) {
    let _ = writeln!(es.stdout, "Carpeta: {}", raiz.display());
    let movidos = registro.movimientos.len();
    let carpetas = registro.movimientos.iter().filter(|m| m.carpeta).count();
    let _ = writeln!(
        es.stdout,
        "  {} {}.",
        segun(movidos, "Se movió", "Se movieron"),
        archivos_y_carpetas(movidos - carpetas, carpetas)
    );
    mostrar_quitadas(es, registro.carpetas_borradas.len());
    if !registro.fallos.is_empty() {
        let _ = writeln!(
            es.stdout,
            "  No se {} mover {}:",
            segun(registro.fallos.len(), "pudo", "pudieron"),
            registro.fallos.len()
        );
        for f in &registro.fallos {
            let _ = writeln!(es.stdout, "    {}: {}", f.origen, f.error);
        }
    }
    if registro.corte.is_some() {
        let hechos = movidos + registro.fallos.len();
        let faltan = registro.planificados.saturating_sub(hechos);
        let _ = writeln!(
            es.stdout,
            "  Se cortó antes de terminar: no se {} a mover {}.",
            segun(faltan, "llegó", "llegaron"),
            archivos_y_carpetas(faltan, 0)
        );
    }
    if let Some(id) = registro.id.as_deref().filter(|i| !i.is_empty()) {
        let _ = writeln!(
            es.stdout,
            "  ID de la operación: {id}  (para revertir: ordenar deshacer {id})"
        );
    }
}

fn mostrar_quitadas(es: &mut Es, n: usize) {
    if n > 0 {
        let _ = writeln!(
            es.stdout,
            "  {} {}.",
            segun(n, "Se quitó", "Se quitaron"),
            plural(n, "carpeta vacía", "carpetas vacías")
        );
    }
}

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
    // Una variable sin valor en un guion: ordenar la carpeta actual sería una sorpresa.
    if p.posicionales.iter().any(|c| c.trim().is_empty()) {
        err(es, "ordenar: error: el nombre de una CARPETA está vacío.");
        return 1;
    }
    let modo = match p.valores.get("por").and_then(|v| v.last()) {
        Some(v) => v.parse::<Modo>().unwrap_or_default(),
        None => Modo::Tipo,
    };
    let aplicar = p.banderas.contains("aplicar");
    let opciones = Opciones {
        recursivo: p.banderas.contains("recursivo"),
        juntar_carpetas: p.banderas.contains("juntar_carpetas"),
        incluir_ocultos: p.banderas.contains("incluir_ocultos"),
        excluir: p.valores.get("excluir").cloned().unwrap_or_default(),
        ..Opciones::default()
    };
    if aplicar {
        recuperar(es);
    }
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
        if let Some(m) = plan
            .parece
            .filter(|_| aplicar && !plan.is_empty() && !p.banderas.contains("igual"))
        {
            err(
                es,
                &format!(
                    "Error: no se ordenó '{}': {} Si es lo que querés, agregá --igual.",
                    plan.raiz.display(),
                    advertencia(m)
                ),
            );
            codigo = 1;
            continue;
        }
        if aplicar {
            let mut a = controlador::aplicar_planes(
                std::slice::from_ref(&plan),
                TipoOperacion::Orden,
                None,
            );
            if let Some((_, e)) = a.errores.first() {
                return error_inesperado(es, e);
            }
            let registro = a.registros.pop().unwrap_or_default();
            mostrar_registro(es, &registro, &plan.raiz);
            mostrar_avisos(es, &plan);
            let _ = es.stdout.flush();
            hubo_fallos = hubo_fallos || !registro.fallos.is_empty();
        } else {
            mostrar_vista_previa(es, &plan);
            mostrar_avisos(es, &plan);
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
    recuperar(es);
    let cargado = match id {
        Some(id) => historial::cargar(id).map(Some),
        None => historial::ultimo(),
    };
    let registro = match cargado {
        Ok(Some(r)) => r,
        Ok(None) => {
            let _ = writeln!(es.stdout, "No hay operaciones para deshacer.");
            return 0;
        }
        Err(e) => return error_inesperado(es, &e),
    };
    let carpetas = registro.movimientos.iter().any(|m| m.carpeta);
    let id = registro.id.unwrap_or_default();
    if registro.deshecha {
        err(es, &format!("Error: la operación {id} ya fue deshecha."));
        return 1;
    }
    let r = match controlador::deshacer_ids(
        std::slice::from_ref(&id),
        OpcionesDeshacer::default(),
        &mut Seguimiento {
            avance: &mut |_, _| {},
            detener: &|| false,
        },
    ) {
        Ok(r) => r,
        Err(e) => return error_inesperado(es, &e),
    };
    if let Some((_, e)) = r.errores.first() {
        return error_inesperado(es, e);
    }
    let volvieron = r.restaurados + r.ya_estaban;
    let _ = writeln!(
        es.stdout,
        "Operación {id}: {} {}.",
        segun(volvieron, "volvió", "volvieron"),
        if carpetas {
            plural(volvieron, "elemento", "elementos")
        } else {
            plural(volvieron, "archivo", "archivos")
        }
    );
    if !r.carpetas_recreadas.is_empty() {
        let _ = writeln!(
            es.stdout,
            "  {} {}.",
            segun(
                r.carpetas_recreadas.len(),
                "Se volvió a crear",
                "Se volvieron a crear"
            ),
            plural(r.carpetas_recreadas.len(), "carpeta", "carpetas")
        );
    }
    mostrar_quitadas(es, r.carpetas_borradas.len());
    for s in &r.saltados {
        let _ = writeln!(
            es.stdout,
            "  Aviso: se salteó '{}' ({}).",
            s.origen, s.motivo
        );
    }
    for f in &r.fallos {
        let _ = writeln!(es.stdout, "  Error: {}: {}", f.origen, f.error);
    }
    if r.pendientes > 0 {
        let _ = writeln!(
            es.stdout,
            "  Queda por devolver: {}. Podés repetir el mismo comando para reintentar.",
            archivos_y_carpetas(r.pendientes, 0)
        );
    }
    if let Some(e) = &r.error_historial {
        err(
            es,
            &format!("Aviso: los archivos volvieron, pero no se pudo actualizar el historial: {e}"),
        );
    }
    if r.completa() && r.no_encontrados.is_empty() {
        0
    } else {
        2
    }
}

/// Completa en el historial las operaciones que se cortaron a la mitad.
fn recuperar(es: &mut Es) {
    let Ok(r) = historial::recuperar() else {
        return;
    };
    for i in &r.interrumpidas {
        let _ = writeln!(
            es.stdout,
            "Aviso: la operación {} de '{}' se había cortado con {} de {} movidos. Ya se puede \
             deshacer.",
            i.id,
            i.raiz,
            i.movidos,
            plural(i.planificados, "archivo", "archivos")
        );
    }
}

fn cmd_historial(args: &[String], es: &mut Es) -> i32 {
    if let Err(c) = analizar(&parser_historial(), args, es) {
        return c;
    }
    recuperar(es);
    let r = match historial::resumenes() {
        Ok(r) => r,
        Err(e) => return error_inesperado(es, &e),
    };
    if r.filas.is_empty() && r.ilegibles.is_empty() {
        let _ = writeln!(es.stdout, "El historial está vacío.");
        return 0;
    }
    for f in r.filas.iter().rev() {
        let estado = match f.estado {
            Estado::Aplicada => "aplicada",
            Estado::DeshechaEnParte => "en parte",
            Estado::Deshecha => "deshecha",
        };
        let _ = writeln!(
            es.stdout,
            "{}  {}  {:<8}  {:<12}  {}{}",
            f.id,
            f.fecha,
            estado,
            archivos_y_carpetas(f.total - f.carpetas, f.carpetas),
            f.raiz,
            match f.tipo {
                TipoOperacion::Orden => "",
                TipoOperacion::Automatico => "  (automático)",
                TipoOperacion::Copias => "  (copias)",
                TipoOperacion::Otra => "  (de otra versión)",
            }
        );
    }
    for p in &r.ilegibles {
        let _ = writeln!(es.stdout, "Aviso: no se entiende '{}'.", p.display());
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
                let pregunta = if plan.parece.is_some() {
                    "\n¿Ordenarla igual? (s/n): "
                } else {
                    "\n¿Mover estos archivos? (s/n): "
                };
                let Some(resp) = input(es, pregunta) else {
                    let _ = writeln!(es.stdout);
                    break;
                };
                if matches!(resp.trim().to_lowercase().as_str(), "s" | "si" | "sí") {
                    let args = [carpeta.clone(), "--aplicar".into(), "--igual".into()];
                    codigo = main_con(&args, false, es);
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
