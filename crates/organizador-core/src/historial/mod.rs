//! Historial de operaciones aplicadas, guardado como archivos JSON.
//!
//! Por defecto se guarda en `~/.organizador/historial/`. Si existe la variable
//! de entorno `ORGANIZADOR_HOME`, el historial va en `$ORGANIZADOR_HOME/historial/`.
//!
//! Cada operación es un archivo `<id>.json`. Mientras se están moviendo archivos existe
//! además un diario (`<id>.encurso`, ver [`diario`]) que se escribió **antes** del primer
//! movimiento: si se corta la luz, con él se sabe qué quedó en cada lugar.
//!
//! La 2.0 lee las operaciones de la 1.0. Lo que agregó son campos opcionales, así que la
//! 1.0 también puede leer las de la 2.0.

mod consultas;
mod diario;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::{Local, NaiveDateTime};
use serde::{Deserialize, Serialize};

pub use consultas::{resumenes, Encontrado, Estado, Indice, Resumen, Resumenes};
pub use diario::{recuperar, Interrumpida, Recuperacion};
pub(crate) use diario::{recuperar_con, Diario};

use crate::disco::{con_paciencia, escribir_seguro, Bloqueo};
use crate::error::{Error, Resultado};
use crate::nucleo::{Fallo, Movido, Reversion, ESPERA_BLOQUEO};

/// Qué hizo la operación.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TipoOperacion {
    /// La persona ordenó una carpeta.
    #[default]
    Orden,
    /// La ordenó el modo automático.
    Automatico,
    /// Se apartaron copias repetidas.
    Copias,
    /// Algo que agregó una versión más nueva.
    #[serde(other)]
    Otra,
}

impl TipoOperacion {
    fn es_orden(&self) -> bool {
        *self == TipoOperacion::Orden
    }
}

/// Por qué una operación no llegó al final.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Corte {
    /// La persona tocó «Detener».
    Detenida,
    /// El programa se cerró de golpe (corte de luz, tarea finalizada).
    #[serde(other)]
    Interrumpida,
}

/// Una operación del historial (el JSON que se guarda por operación).
///
/// Las claves desconocidas se conservan en [`Registro::extra`] al reescribir.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Registro {
    /// Identificador `AAAAMMDD-HHMMSS-mmm` (con sufijo `-2`, `-3`... si colisiona).
    /// `None` hasta que se guarda.
    pub id: Option<String>,
    /// Fecha de la operación, `AAAA-MM-DDTHH:MM:SS` (hora local).
    pub fecha: String,
    /// Carpeta organizada.
    pub raiz: Option<String>,
    /// Modo (`tipo`, `fecha` o `tipo-fecha`).
    pub modo: Option<String>,
    /// Si se aplicó con subcarpetas.
    pub recursivo: bool,
    /// Archivos movidos. Tras deshacer una parte, los que quedan por devolver; si se
    /// deshizo todo, los que habían sido.
    pub movimientos: Vec<Movido>,
    /// Carpetas de destino que creó la operación.
    pub carpetas_creadas: Vec<String>,
    /// Subcarpetas de origen que se borraron por quedar vacías.
    pub carpetas_borradas: Vec<String>,
    /// Movimientos que fallaron al aplicar, y los que ya no estaban (ver
    /// [`Fallo::ya_no_estaba`]).
    pub fallos: Vec<Fallo>,
    /// Avisos de la planificación.
    pub avisos: Vec<String>,
    /// Si la operación ya se deshizo.
    pub deshecha: bool,
    /// Cuándo se deshizo (solo si `deshecha`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha_deshecha: Option<String>,

    // ----- Desde la 2.0 -----
    /// Versión del programa que la escribió.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Qué tipo de operación fue.
    #[serde(skip_serializing_if = "TipoOperacion::es_orden")]
    pub tipo: TipoOperacion,
    /// Identifica las operaciones que se hicieron juntas (varias carpetas a la vez).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lote: Option<String>,
    /// Si no llegó al final, por qué.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corte: Option<Corte>,
    /// Si no llegó al final, cuántos archivos había para mover.
    #[serde(skip_serializing_if = "es_cero")]
    pub planificados: usize,
    /// Cuántos ya volvieron a su lugar, si se deshizo solo una parte.
    #[serde(skip_serializing_if = "es_cero")]
    pub devueltos: usize,
    /// Los que al deshacer ya no estaban donde se habían guardado.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub no_encontrados: Vec<Movido>,

    /// Claves que este programa no conoce (se conservan al reescribir).
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,

    /// Los archivos se movieron pero no se pudo cerrar el registro. No se pierde nada: el
    /// diario sigue en el disco y [`recuperar`] lo completa la próxima vez.
    #[serde(skip)]
    pub error_historial: Option<String>,
}

fn es_cero(n: &usize) -> bool {
    *n == 0
}

impl Registro {
    /// Cuántos archivos movió la operación en total, se hayan devuelto o no.
    pub fn total(&self) -> usize {
        self.movimientos.len() + self.devueltos + self.no_encontrados.len()
    }
}

/// Fecha y hora local actuales, `AAAA-MM-DDTHH:MM:SS`.
pub fn ahora_iso() -> String {
    a_fecha(Local::now().naive_local())
}

fn a_fecha(t: NaiveDateTime) -> String {
    t.format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Carpeta donde el programa guarda todo lo suyo.
///
/// Falla con `Error::Io` si no se conoce la carpeta personal y no hay `ORGANIZADOR_HOME`.
pub fn directorio_base() -> Resultado<PathBuf> {
    match std::env::var_os("ORGANIZADOR_HOME") {
        Some(b) if !b.is_empty() => Ok(PathBuf::from(b)),
        _ => Ok(std::env::home_dir()
            .ok_or_else(|| {
                Error::Io(io::Error::other(
                    "no se pudo determinar la carpeta personal",
                ))
            })?
            .join(".organizador")),
    }
}

/// Directorio donde se guardan las operaciones.
pub fn directorio_historial() -> Resultado<PathBuf> {
    Ok(directorio_base()?.join("historial"))
}

pub(crate) fn nuevo_id() -> String {
    a_id(Local::now().naive_local())
}

const FORMATO_ID: &str = "%Y%m%d-%H%M%S-%3f";

fn a_id(t: NaiveDateTime) -> String {
    t.format(FORMATO_ID).to_string()
}

fn ruta_de(directorio: &Path, id: &str) -> PathBuf {
    directorio.join(format!("{id}.json"))
}

/// Si `id` tiene la forma de los que genera el programa. Evita armar rutas con cualquier texto.
fn id_valido(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// Serializa un registro.
pub fn a_json(registro: &Registro) -> Resultado<Vec<u8>> {
    serde_json::to_vec(registro).map_err(|e| Error::Io(io::Error::other(e)))
}

pub(crate) fn escribir(directorio: &Path, id: &str, registro: &Registro) -> Resultado<()> {
    let texto = a_json(registro)?;
    con_paciencia(|| escribir_seguro(&ruta_de(directorio, id), &texto))?;
    Ok(())
}

/// Reescribe una operación ya guardada.
pub fn actualizar(registro: &Registro) -> Resultado<()> {
    let id = match registro.id.as_deref() {
        Some(i) if id_valido(i) => i,
        _ => return Err(Error::Historial("El registro no tiene ID.".to_string())),
    };
    escribir(&directorio_historial()?, id, registro)
}

fn leer(ruta: &Path) -> Option<Registro> {
    // Si se salteara porque alguien lo tiene tomado un instante, no se sabría que otra
    // operación depende de esa.
    let texto = con_paciencia(|| fs::read(ruta)).ok()?;
    let reg: Registro = serde_json::from_slice(&texto).ok()?;
    reg.id.as_deref().is_some_and(id_valido).then_some(reg)
}

/// Archivos `.json` del historial, en orden de nombre (que es el orden en el tiempo).
fn archivos(directorio: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(directorio)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|x| x == "json")
                && !p
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        })
        .collect();
    // Sin la extensión: si no, `…-123-2.json` queda antes que `…-123.json`, que es de antes.
    v.sort_by(|a, b| a.file_stem().cmp(&b.file_stem()));
    v
}

/// Todas las operaciones, de la más vieja a la más nueva. Saltea las que no se entienden
/// (para mostrarlas aparte, ver [`resumenes`]).
pub fn listar() -> Resultado<Vec<Registro>> {
    let mut registros: Vec<Registro> = archivos(&directorio_historial()?)
        .iter()
        .filter_map(|p| leer(p))
        .collect();
    registros.sort_by(|a, b| (&a.fecha, &a.id).cmp(&(&b.fecha, &b.id)));
    Ok(registros)
}

fn no_existe(ident: &str) -> Error {
    Error::Historial(format!("No existe ninguna operación con ID '{ident}'."))
}

/// Lee la operación con ese ID, sin aceptar abreviaturas.
pub fn cargar_exacto(id: &str) -> Resultado<Registro> {
    if !id_valido(id) {
        return Err(no_existe(id));
    }
    leer(&ruta_de(&directorio_historial()?, id)).ok_or_else(|| no_existe(id))
}

/// Busca una operación por ID exacto o por prefijo único.
pub fn cargar(ident: &str) -> Resultado<Registro> {
    if !id_valido(ident) {
        return Err(no_existe(ident));
    }
    if let Ok(r) = cargar_exacto(ident) {
        return Ok(r);
    }
    let directorio = directorio_historial()?;
    let candidatos: Vec<PathBuf> = archivos(&directorio)
        .into_iter()
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(ident))
        })
        .collect();
    match candidatos.as_slice() {
        [] => Err(no_existe(ident)),
        [uno] => leer(uno).ok_or_else(|| {
            Error::Historial(format!(
                "La operación '{ident}' está dañada y no se puede leer."
            ))
        }),
        varios => Err(Error::Historial(format!(
            "El ID '{ident}' es ambiguo ({} coincidencias).",
            varios.len()
        ))),
    }
}

/// La última operación que todavía no se deshizo (o `None`).
pub fn ultimo() -> Resultado<Option<Registro>> {
    // Los nombres están en orden de fecha: alcanza con leer desde el final.
    Ok(archivos(&directorio_historial()?)
        .iter()
        .rev()
        .filter_map(|p| leer(p))
        .find(|r| !r.deshecha))
}

/// Actualiza el historial según el resultado de [`crate::nucleo::deshacer`].
///
/// Si queda algo por devolver, el registro conserva solo eso, para reintentar. Si no, se
/// marca como deshecho y guarda aparte los que ya no estaban.
pub fn marcar_deshecho(registro: &mut Registro, resultado: &Reversion) -> Resultado<()> {
    let volvieron = resultado.restaurados.len() + resultado.ya_estaban;
    registro.carpetas_creadas = resultado.carpetas_creadas_pendientes.clone();
    if resultado.pendientes.is_empty() {
        if registro.devueltos > 0 || !resultado.no_encontrados.is_empty() {
            registro.devueltos += volvieron;
            registro.movimientos = Vec::new();
        }
        registro.deshecha = true;
        registro.carpetas_borradas = Vec::new();
        registro.fecha_deshecha = Some(ahora_iso());
    } else {
        registro.devueltos += volvieron;
        registro.movimientos = resultado.pendientes.clone();
    }
    registro
        .no_encontrados
        .extend(resultado.no_encontrados.iter().cloned());
    actualizar(registro)
}

/// Borra una operación del historial. Ya no se va a poder deshacer; los archivos no se tocan.
pub fn olvidar(id: &str) -> Resultado<()> {
    let _bloqueo = Bloqueo::tomar(&directorio_base()?, ESPERA_BLOQUEO)?;
    if !id_valido(id) {
        return Err(no_existe(id));
    }
    fs::remove_file(ruta_de(&directorio_historial()?, id)).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => no_existe(id),
        _ => e.into(),
    })
}

/// Borra todo el historial, también lo que está dañado. Devuelve cuántas operaciones eran.
pub fn olvidar_todo() -> Resultado<usize> {
    let _bloqueo = Bloqueo::tomar(&directorio_base()?, ESPERA_BLOQUEO)?;
    let mut n = 0;
    for ruta in archivos(&directorio_historial()?) {
        fs::remove_file(ruta)?;
        n += 1;
    }
    Ok(n)
}
