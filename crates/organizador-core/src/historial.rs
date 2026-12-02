//! Historial de operaciones aplicadas, guardado como archivos JSON.
//!
//! Por defecto se guarda en `~/.organizador/historial/`. Si existe la variable
//! de entorno `ORGANIZADOR_HOME`, el historial va en `$ORGANIZADOR_HOME/historial/`.
//!
//! El formato es el mismo que escribe la versión en Python (`json.dump(..., indent=2)`
//! con `ensure_ascii`), así que ambas versiones pueden leerse y deshacerse entre sí.

use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::ser::{CharEscape, Formatter, PrettyFormatter};

use crate::error::{Error, Resultado};
use crate::nucleo::{Fallo, Movido, Reversion};

/// Una operación del historial (el JSON que se guarda por operación).
///
/// Las claves y su orden son las del original. Las claves desconocidas se
/// conservan en [`Registro::extra`] al reescribir.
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
    /// Archivos movidos (o, tras deshacer parcialmente, los que quedan por revertir).
    pub movimientos: Vec<Movido>,
    /// Carpetas de destino que creó la operación.
    pub carpetas_creadas: Vec<String>,
    /// Subcarpetas de origen que se borraron por quedar vacías.
    pub carpetas_borradas: Vec<String>,
    /// Movimientos que fallaron al aplicar.
    pub fallos: Vec<Fallo>,
    /// Avisos de la planificación.
    pub avisos: Vec<String>,
    /// Si la operación ya se deshizo por completo.
    pub deshecha: bool,
    /// Cuándo se deshizo (solo si `deshecha`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha_deshecha: Option<String>,
    /// Claves que este programa no conoce (se conservan al reescribir).
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// `datetime.now().isoformat(timespec="seconds")`.
pub fn ahora_iso() -> String {
    Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Directorio donde se guardan las operaciones.
///
/// Falla con `Error::Io` si no se conoce la carpeta personal y no hay `ORGANIZADOR_HOME`.
pub fn directorio_historial() -> Resultado<PathBuf> {
    let raiz = match std::env::var_os("ORGANIZADOR_HOME") {
        Some(b) if !b.is_empty() => PathBuf::from(b),
        _ => std::env::home_dir()
            .ok_or_else(|| {
                Error::Io(io::Error::other(
                    "no se pudo determinar la carpeta personal",
                ))
            })?
            .join(".organizador"),
    };
    Ok(raiz.join("historial"))
}

fn nuevo_id() -> String {
    // %3f = milisegundos truncados, como `strftime("%f")[:-3]`.
    Local::now().format("%Y%m%d-%H%M%S-%3f").to_string()
}

/// Escribe JSON como `json.dumps(indent=2)` de Python: `ensure_ascii` (todo lo
/// que no sea ASCII imprimible sale como `\uXXXX`) y sin salto de línea final.
struct FormatoPython {
    inner: PrettyFormatter<'static>,
}

impl FormatoPython {
    fn nuevo() -> Self {
        FormatoPython {
            inner: PrettyFormatter::with_indent(b"  "),
        }
    }
}

impl Formatter for FormatoPython {
    fn begin_array<W: ?Sized + Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.inner.begin_array(w)
    }
    fn end_array<W: ?Sized + Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.inner.end_array(w)
    }
    fn begin_array_value<W: ?Sized + Write>(&mut self, w: &mut W, first: bool) -> io::Result<()> {
        self.inner.begin_array_value(w, first)
    }
    fn end_array_value<W: ?Sized + Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.inner.end_array_value(w)
    }
    fn begin_object<W: ?Sized + Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.inner.begin_object(w)
    }
    fn end_object<W: ?Sized + Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.inner.end_object(w)
    }
    fn begin_object_key<W: ?Sized + Write>(&mut self, w: &mut W, first: bool) -> io::Result<()> {
        self.inner.begin_object_key(w, first)
    }
    fn end_object_key<W: ?Sized + Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.inner.end_object_key(w)
    }
    fn begin_object_value<W: ?Sized + Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.inner.begin_object_value(w)
    }
    fn end_object_value<W: ?Sized + Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.inner.end_object_value(w)
    }
    fn write_string_fragment<W: ?Sized + Write>(
        &mut self,
        w: &mut W,
        fragmento: &str,
    ) -> io::Result<()> {
        let mut tramo_ascii = 0;
        for (i, c) in fragmento.char_indices() {
            if c.is_ascii() && c != '\u{7f}' {
                continue;
            }
            w.write_all(&fragmento.as_bytes()[tramo_ascii..i])?;
            let mut unidades = [0u16; 2];
            for u in c.encode_utf16(&mut unidades) {
                write!(w, "\\u{u:04x}")?;
            }
            tramo_ascii = i + c.len_utf8();
        }
        w.write_all(&fragmento.as_bytes()[tramo_ascii..])
    }
    fn write_char_escape<W: ?Sized + Write>(
        &mut self,
        w: &mut W,
        escape: CharEscape,
    ) -> io::Result<()> {
        self.inner.write_char_escape(w, escape)
    }
}

/// Serializa un registro igual que `json.dump(registro, f, indent=2)` de Python.
pub fn a_json(registro: &Registro) -> String {
    let mut buf = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, FormatoPython::nuevo());
    // Serializar este tipo a memoria no puede fallar.
    if registro.serialize(&mut ser).is_err() {
        return String::new();
    }
    String::from_utf8(buf).unwrap_or_default()
}

fn sufijo_aleatorio() -> String {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    h.write_u32(std::process::id());
    format!("{:06x}", h.finish() & 0xff_ffff)
}

fn escribir(directorio: &Path, id: &str, registro: &Registro) -> io::Result<()> {
    fs::create_dir_all(directorio)?;
    let destino = directorio.join(format!("{id}.json"));
    let temporal = directorio.join(format!(".{id}.{}.tmp", sufijo_aleatorio()));
    let escrito =
        fs::write(&temporal, a_json(registro)).and_then(|()| fs::rename(&temporal, &destino));
    if escrito.is_err() {
        let _ = fs::remove_file(&temporal);
    }
    escrito
}

/// Guarda una operación nueva y devuelve su ID (también lo escribe en el registro).
pub fn guardar(registro: &mut Registro) -> Resultado<String> {
    let directorio = directorio_historial()?;
    fs::create_dir_all(&directorio)?;
    let nuevo = nuevo_id();
    let mut n = 1;
    let mut ident = nuevo.clone();
    while directorio.join(format!("{ident}.json")).exists() {
        n += 1;
        ident = format!("{nuevo}-{n}");
    }
    registro.id = Some(ident.clone());
    escribir(&directorio, &ident, registro)?;
    Ok(ident)
}

/// Reescribe una operación ya guardada.
pub fn actualizar(registro: &Registro) -> Resultado<()> {
    let id = match registro.id.as_deref() {
        Some(i) if !i.is_empty() => i,
        _ => return Err(Error::Historial("El registro no tiene ID.".to_string())),
    };
    escribir(&directorio_historial()?, id, registro)?;
    Ok(())
}

/// Todas las operaciones, de la más vieja a la más nueva. Ignora archivos corruptos.
pub fn listar() -> Resultado<Vec<Registro>> {
    let directorio = directorio_historial()?;
    if !directorio.is_dir() {
        return Ok(Vec::new());
    }
    let mut registros: Vec<Registro> = Vec::new();
    let Ok(entradas) = fs::read_dir(&directorio) else {
        return Ok(registros);
    };
    for e in entradas.flatten() {
        let ruta = e.path();
        if ruta.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let Ok(bytes) = fs::read(&ruta) else { continue };
        let Ok(reg) = serde_json::from_slice::<Registro>(&bytes) else {
            continue;
        };
        if reg.id.as_deref().is_some_and(|i| !i.is_empty()) {
            registros.push(reg);
        }
    }
    registros.sort_by(|a, b| (&a.fecha, &a.id).cmp(&(&b.fecha, &b.id)));
    Ok(registros)
}

/// Busca una operación por ID exacto o por prefijo único.
pub fn cargar(ident: &str) -> Resultado<Registro> {
    let todos = listar()?;
    if let Some(r) = todos.iter().find(|r| r.id.as_deref() == Some(ident)) {
        return Ok(r.clone());
    }
    let mut candidatos: Vec<&Registro> = todos
        .iter()
        .filter(|r| r.id.as_deref().is_some_and(|i| i.starts_with(ident)))
        .collect();
    match candidatos.len() {
        1 => Ok(candidatos.remove(0).clone()),
        0 => Err(Error::Historial(format!(
            "No existe ninguna operación con ID '{ident}'."
        ))),
        n => Err(Error::Historial(format!(
            "El ID '{ident}' es ambiguo ({n} coincidencias)."
        ))),
    }
}

/// La última operación que todavía no se deshizo (o `None`).
pub fn ultimo() -> Resultado<Option<Registro>> {
    Ok(listar()?.into_iter().rev().find(|r| !r.deshecha))
}

/// Actualiza el historial según el resultado de [`crate::nucleo::deshacer`].
///
/// Deja en el registro solo lo que quedó sin revertir (ruta original ocupada o
/// errores), para poder reintentar. Si no queda nada, la operación se marca como
/// deshecha.
pub fn marcar_deshecho(registro: &mut Registro, resultado: &Reversion) -> Resultado<()> {
    registro.movimientos = resultado.pendientes.clone();
    registro.carpetas_creadas = resultado.carpetas_creadas_pendientes.clone();
    if resultado.pendientes.is_empty() {
        registro.deshecha = true;
        registro.carpetas_borradas = Vec::new();
        registro.fecha_deshecha = Some(ahora_iso());
    }
    actualizar(registro)
}
