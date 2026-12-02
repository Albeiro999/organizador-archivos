//! Lógica pura del organizador: planificar, aplicar y deshacer.
//!
//! Este módulo no imprime nada: devuelve estructuras de datos para que la
//! interfaz (CLI o GUI) decida cómo mostrarlas.

use std::collections::{BTreeSet, HashSet};
use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::SystemTime;

use chrono::{DateTime, Datelike, Local};

use crate::categorias;
use crate::error::{Error, Resultado};
use crate::fnmatch::fnmatch;
use crate::historial::{self, Registro};
use crate::rutas::{EstiloRuta, RutaPura};
use crate::unicode::{casefold, es_digito_decimal};

/// Nombres de los modos de ordenamiento, tal como se escriben en la línea de comandos.
pub const MODOS: [&str; 3] = ["tipo", "fecha", "tipo-fecha"];

/// Nombres de los meses (para el modo `fecha`).
pub const MESES: [&str; 12] = [
    "Enero",
    "Febrero",
    "Marzo",
    "Abril",
    "Mayo",
    "Junio",
    "Julio",
    "Agosto",
    "Septiembre",
    "Octubre",
    "Noviembre",
    "Diciembre",
];

/// Carpetas cuya presencia indica "esto es un proyecto".
pub const MARCAS_DE_PROYECTO: [&str; 2] = [".git", "node_modules"];

const DIRS_SISTEMA_POSIX: &[&str] = &[
    "/etc",
    "/usr",
    "/bin",
    "/sbin",
    "/lib",
    "/lib32",
    "/lib64",
    "/libx32",
    "/boot",
    "/dev",
    "/proc",
    "/sys",
    "/run",
    "/System",
    "/Library",
    "/Applications",
    "/private/etc",
    "/var/lib",
    "/var/log",
    "/var/run",
];

const DIRS_SISTEMA_WINDOWS: [&str; 6] = [
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "$recycle.bin",
    "system volume information",
];

/// Criterio de ordenamiento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Modo {
    /// Subcarpeta por categoría (`Imágenes/`).
    #[default]
    Tipo,
    /// Subcarpeta por fecha de modificación (`2024/03-Marzo/`).
    Fecha,
    /// Categoría y año (`Imágenes/2024/`).
    TipoFecha,
}

impl Modo {
    /// Nombre usado en la línea de comandos y en el historial.
    pub fn as_str(self) -> &'static str {
        match self {
            Modo::Tipo => "tipo",
            Modo::Fecha => "fecha",
            Modo::TipoFecha => "tipo-fecha",
        }
    }

    /// Todos los modos, en el orden de [`MODOS`].
    pub fn todos() -> [Modo; 3] {
        [Modo::Tipo, Modo::Fecha, Modo::TipoFecha]
    }
}

impl fmt::Display for Modo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Modo {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        Modo::todos()
            .into_iter()
            .find(|m| m.as_str() == s)
            .ok_or_else(|| Error::ModoDesconocido(s.to_string()))
    }
}

/// Un movimiento planificado de `origen` a `destino`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movimiento {
    /// Ruta actual del archivo.
    pub origen: PathBuf,
    /// Ruta a la que se moverá.
    pub destino: PathBuf,
    /// Categoría del archivo (`Otros` si no se reconoce).
    pub categoria: String,
}

/// Opciones de planificación.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Opciones {
    /// Incluir archivos de las subcarpetas (y borrar las que queden vacías).
    pub recursivo: bool,
    /// Incluir archivos y carpetas que empiezan con `.`.
    pub incluir_ocultos: bool,
    /// Patrones `fnmatch` de nombres a ignorar.
    pub excluir: Vec<String>,
}

/// Lista de [`Movimiento`] con información adicional (raíz, modo, avisos).
///
/// Se comporta como un `&[Movimiento]` (`len()`, `iter()`, índices...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// Movimientos, en el orden en que se aplicarán.
    pub movimientos: Vec<Movimiento>,
    /// Carpeta que se organiza (ya resuelta y validada).
    pub raiz: PathBuf,
    /// Criterio de ordenamiento.
    pub modo: Modo,
    /// Si se planificó con subcarpetas.
    pub recursivo: bool,
    /// Avisos de la planificación (proyectos salteados, carpetas ilegibles...).
    pub avisos: Vec<String>,
}

impl Plan {
    /// Plan vacío para `raiz`.
    pub fn nuevo(raiz: PathBuf, modo: Modo, recursivo: bool) -> Self {
        Plan {
            movimientos: Vec::new(),
            raiz,
            modo,
            recursivo,
            avisos: Vec::new(),
        }
    }
}

impl Deref for Plan {
    type Target = [Movimiento];

    fn deref(&self) -> &[Movimiento] {
        &self.movimientos
    }
}

impl<'a> IntoIterator for &'a Plan {
    type Item = &'a Movimiento;
    type IntoIter = std::slice::Iter<'a, Movimiento>;

    fn into_iter(self) -> Self::IntoIter {
        self.movimientos.iter()
    }
}

/// Un archivo movido, tal como se guarda en el historial.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Movido {
    /// Ruta original.
    pub origen: String,
    /// Ruta final.
    pub destino: String,
}

/// Un movimiento (o recreación de carpeta) que falló.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fallo {
    /// Ruta de origen (o carpeta que no se pudo recrear).
    pub origen: String,
    /// Destino, si el fallo ocurrió al deshacer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destino: Option<String>,
    /// Mensaje del error.
    #[serde(default)]
    pub error: String,
}

/// Un movimiento que se saltó al deshacer, con el motivo.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Saltado {
    /// Ruta original.
    pub origen: String,
    /// Ruta en la que debía estar el archivo.
    pub destino: String,
    /// Por qué no se pudo restaurar.
    pub motivo: String,
}

/// Resultado de [`deshacer`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reversion {
    /// Archivos devueltos a su ruta original.
    pub restaurados: Vec<Movido>,
    /// Movimientos que no se revirtieron (ruta ocupada, archivo ausente...).
    pub saltados: Vec<Saltado>,
    /// Errores al restaurar o al recrear carpetas.
    pub fallos: Vec<Fallo>,
    /// Carpetas recreadas (las que se habían borrado al ordenar).
    pub carpetas_recreadas: Vec<String>,
    /// Carpetas de destino que quedaron vacías y se borraron.
    pub carpetas_borradas: Vec<String>,
    /// Movimientos que se pueden reintentar.
    pub pendientes: Vec<Movido>,
    /// Carpetas creadas por la operación que todavía no se pudieron borrar.
    pub carpetas_creadas_pendientes: Vec<String>,
}

// ------------------------------------------------------------ utilidades

/// `str(error.strerror or error)` de Python: el mensaje del sistema sin el
/// sufijo ` (os error N)` que agrega Rust.
pub fn strerror(e: &io::Error) -> String {
    let s = e.to_string();
    if e.raw_os_error().is_some() {
        if let Some(pos) = s.rfind(" (os error ") {
            return s[..pos].to_string();
        }
    }
    s
}

/// `repr()` de Python para un `str` (con sus reglas de comillas y escapes).
pub fn repr_str(s: &str) -> String {
    let comilla = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(comilla);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == comilla => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || (0x7f..=0xa0).contains(&(c as u32)) || c == '\u{ad}' => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c if matches!(c as u32, 0x2028 | 0x2029 | 0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x206f | 0xfeff) =>
            {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push(comilla);
    out
}

/// `os.path.normcase` del sistema anfitrión.
fn normcase(s: &str) -> String {
    if cfg!(windows) {
        s.replace('/', "\\").to_lowercase()
    } else {
        s.to_string()
    }
}

/// `_norm` del original: `normcase` + `casefold`, para comparar rutas sin
/// distinguir mayúsculas.
pub fn norm(ruta: &Path) -> String {
    casefold(&normcase(&ruta.to_string_lossy()))
}

fn lexists(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

fn es_symlink(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

/// `os.path.isfile` sin seguir enlaces (el original ya descarta los symlinks).
fn es_archivo_regular(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}

fn nombre_de(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn partes(p: &Path) -> usize {
    p.components().count()
}

// ---------------------------------------------------------------- validación

/// Devuelve el motivo por el que `ruta` no se debe organizar, o `None`.
///
/// Función pura (no toca el disco): sirve tanto para rutas POSIX como Windows,
/// desde cualquier sistema operativo. `home` es la carpeta personal, si se conoce.
pub fn motivo_rechazo(ruta: &str, estilo: EstiloRuta, home: Option<&str>) -> Option<String> {
    let r = RutaPura::nueva(ruta, estilo);
    let texto = r.a_cadena();
    if r.es_raiz() {
        return Some(format!(
            "'{texto}' es la raíz del sistema; no se puede organizar."
        ));
    }
    if let Some(h) = home {
        let h = RutaPura::nueva(h, estilo).a_cadena();
        if casefold(&normcase(&texto)) == casefold(&normcase(&h)) {
            return Some(format!(
                "'{texto}' es tu carpeta personal; indicá una subcarpeta \
                 (por ejemplo Descargas o Documentos)."
            ));
        }
    }
    match estilo {
        EstiloRuta::Windows => {
            let p = r.partes();
            if p.len() >= 2 && DIRS_SISTEMA_WINDOWS.contains(&casefold(&p[1]).as_str()) {
                return Some(format!(
                    "'{texto}' es una carpeta del sistema; no se puede organizar."
                ));
            }
        }
        EstiloRuta::Posix => {
            let cf = casefold(&texto);
            for d in DIRS_SISTEMA_POSIX {
                let dcf = casefold(d);
                if cf == dcf || cf.starts_with(&format!("{dcf}/")) {
                    return Some(format!(
                        "'{texto}' es una carpeta del sistema; no se puede organizar."
                    ));
                }
            }
        }
    }
    None
}

/// `os.path.expanduser` (solo `~` y `~/...`; `~usuario` en Unix lee `/etc/passwd`).
fn expandir_usuario(s: &str) -> String {
    if !s.starts_with('~') {
        return s.to_string();
    }
    let es_sep = |c: char| c == '/' || (cfg!(windows) && c == '\\');
    let i = s[1..].find(es_sep).map_or(s.len(), |p| p + 1);
    let (usuario, resto) = (&s[1..i], &s[i..]);
    let casa: Option<String> = if usuario.is_empty() {
        if cfg!(windows) {
            std::env::var("USERPROFILE").ok().or_else(|| {
                let d = std::env::var("HOMEDRIVE").ok()?;
                let p = std::env::var("HOMEPATH").ok()?;
                Some(format!("{d}{p}"))
            })
        } else {
            std::env::var("HOME")
                .ok()
                .or_else(|| std::env::home_dir().map(|p| p.to_string_lossy().into_owned()))
        }
    } else if cfg!(unix) {
        fs::read_to_string("/etc/passwd").ok().and_then(|t| {
            t.lines().find_map(|l| {
                let c: Vec<&str> = l.split(':').collect();
                (c.len() > 5 && c[0] == usuario).then(|| c[5].to_string())
            })
        })
    } else {
        None
    };
    match casa {
        None => s.to_string(),
        Some(c) => {
            let c = if cfg!(windows) {
                c
            } else {
                c.trim_end_matches('/').to_string()
            };
            let r = format!("{c}{resto}");
            if r.is_empty() {
                "/".to_string()
            } else {
                r
            }
        }
    }
}

/// Quita el prefijo `\\?\` que agrega `canonicalize` en Windows.
fn sin_prefijo_verbatim(p: PathBuf) -> PathBuf {
    if cfg!(windows) {
        let s = p.to_string_lossy();
        if let Some(r) = s.strip_prefix("\\\\?\\UNC\\") {
            return PathBuf::from(format!("\\\\{r}"));
        }
        if let Some(r) = s.strip_prefix("\\\\?\\") {
            return PathBuf::from(r);
        }
    }
    p
}

/// Valida y devuelve la ruta absoluta (resuelta) de la carpeta a organizar.
pub fn validar_carpeta(carpeta: &Path) -> Resultado<PathBuf> {
    let texto = carpeta.to_string_lossy().into_owned();
    let ruta = if texto.is_empty() {
        PathBuf::from(".")
    } else if texto.starts_with('~') {
        PathBuf::from(expandir_usuario(&texto))
    } else {
        carpeta.to_path_buf()
    };
    if !lexists(&ruta) {
        return Err(Error::CarpetaInvalida(format!(
            "La carpeta '{texto}' no existe."
        )));
    }
    let no_es_carpeta = || Error::CarpetaInvalida(format!("'{texto}' no es una carpeta."));
    let resuelta = match fs::canonicalize(&ruta) {
        Ok(p) => sin_prefijo_verbatim(p),
        Err(_) => return Err(no_es_carpeta()),
    };
    if !resuelta.is_dir() {
        return Err(no_es_carpeta());
    }
    let home = std::env::home_dir()
        .and_then(|h| fs::canonicalize(h).ok())
        .map(sin_prefijo_verbatim);
    let home_txt = home.as_ref().map(|h| h.to_string_lossy().into_owned());
    if let Some(motivo) = motivo_rechazo(
        &resuelta.to_string_lossy(),
        EstiloRuta::host(),
        home_txt.as_deref(),
    ) {
        return Err(Error::CarpetaInvalida(motivo));
    }
    Ok(resuelta)
}

// ------------------------------------------------------------- planificación

fn es_proyecto(directorio: &Path) -> bool {
    MARCAS_DE_PROYECTO
        .iter()
        .any(|m| lexists(&directorio.join(m)))
}

fn subruta(categoria: &str, mtime: SystemTime, modo: Modo) -> PathBuf {
    let f: DateTime<Local> = mtime.into();
    match modo {
        Modo::Tipo => PathBuf::from(categoria),
        Modo::Fecha => {
            let mes = f.month() as usize;
            Path::new(&format!("{:04}", f.year())).join(format!("{:02}-{}", mes, MESES[mes - 1]))
        }
        Modo::TipoFecha => Path::new(categoria).join(format!("{:04}", f.year())),
    }
}

/// Primer `nombre`, `nombre (1).ext`, ... que no exista ni esté reservado.
fn nombre_libre(directorio: &Path, nombre: &OsStr, reservados: &HashSet<String>) -> PathBuf {
    let texto = nombre.to_string_lossy();
    let (base, ext) = categorias::separar_extension(&texto);
    let mut candidato = directorio.join(nombre);
    let mut n = 0u64;
    while lexists(&candidato) || reservados.contains(&norm(&candidato)) {
        n += 1;
        candidato = directorio.join(format!("{base} ({n}){ext}"));
    }
    candidato
}

struct Recolector<'a> {
    modo: Modo,
    opciones: &'a Opciones,
    omitir_raiz: HashSet<&'static str>,
    archivos: Vec<PathBuf>,
    avisos: &'a mut Vec<String>,
}

impl Recolector<'_> {
    fn excluido(&self, nombre: &str) -> bool {
        self.opciones.excluir.iter().any(|p| fnmatch(nombre, p))
    }

    fn visitar(&mut self, directorio: &Path, es_raiz: bool) {
        let leidas =
            fs::read_dir(directorio).and_then(|it| it.collect::<io::Result<Vec<fs::DirEntry>>>());
        let mut entradas = match leidas {
            Ok(v) => v,
            Err(e) => {
                self.avisos.push(format!(
                    "No se pudo leer '{}': {}",
                    directorio.display(),
                    strerror(&e)
                ));
                return;
            }
        };
        entradas.sort_by_key(|e| e.file_name());
        for e in entradas {
            let nombre_os = e.file_name();
            let nombre = nombre_os.to_string_lossy().into_owned();
            if nombre.starts_with('.') && !self.opciones.incluir_ocultos {
                continue;
            }
            if self.excluido(&nombre) {
                continue;
            }
            let Ok(tipo) = e.file_type() else { continue };
            if tipo.is_symlink() {
                continue;
            }
            if tipo.is_file() {
                self.archivos.push(e.path());
                continue;
            }
            if !(self.opciones.recursivo && tipo.is_dir()) {
                continue;
            }
            // Subcarpeta, solo en modo recursivo.
            if es_raiz
                && (self.omitir_raiz.contains(nombre.as_str())
                    || (self.modo == Modo::Fecha && es_anio(&nombre)))
            {
                continue; // ya es una carpeta de destino de esta raíz
            }
            let ruta = e.path();
            if MARCAS_DE_PROYECTO.contains(&nombre.as_str()) || es_proyecto(&ruta) {
                self.avisos.push(format!(
                    "Se salteó '{}': parece un proyecto (contiene {}).",
                    ruta.display(),
                    MARCAS_DE_PROYECTO.join(" o ")
                ));
                continue;
            }
            self.visitar(&ruta, false);
        }
    }
}

/// `re.fullmatch(r"\d{4}", nombre)`: cuatro dígitos decimales Unicode.
fn es_anio(nombre: &str) -> bool {
    let mut n = 0;
    for c in nombre.chars() {
        if !es_digito_decimal(c) {
            return false;
        }
        n += 1;
    }
    n == 4
}

/// Archivos regulares candidatos (sin symlinks), en orden determinista.
fn recolectar(
    raiz: &Path,
    modo: Modo,
    opciones: &Opciones,
    avisos: &mut Vec<String>,
) -> Vec<PathBuf> {
    let mut r = Recolector {
        modo,
        opciones,
        omitir_raiz: categorias::nombres_de_categorias().into_iter().collect(),
        archivos: Vec::new(),
        avisos,
    };
    r.visitar(raiz, true);
    r.archivos
}

/// Calcula (sin tocar nada) los movimientos necesarios para ordenar `carpeta`.
///
/// Devuelve `Error::CarpetaInvalida` si la carpeta no es válida o no es segura.
pub fn planificar(carpeta: impl AsRef<Path>, modo: Modo, opciones: &Opciones) -> Resultado<Plan> {
    let raiz = validar_carpeta(carpeta.as_ref())?;
    if opciones.recursivo && es_proyecto(&raiz) {
        return Err(Error::CarpetaInvalida(format!(
            "'{}' parece un proyecto (contiene {}); no se organiza con --recursivo.",
            raiz.display(),
            MARCAS_DE_PROYECTO.join(" o ")
        )));
    }
    let mut plan = Plan::nuevo(raiz.clone(), modo, opciones.recursivo);
    let mut reservados: HashSet<String> = HashSet::new();
    let archivos = recolectar(&raiz, modo, opciones, &mut plan.avisos);
    for archivo in archivos {
        let mtime = match fs::symlink_metadata(&archivo).and_then(|m| m.modified()) {
            Ok(t) => t,
            Err(e) => {
                plan.avisos.push(format!(
                    "No se pudo leer '{}': {}",
                    archivo.display(),
                    strerror(&e)
                ));
                continue;
            }
        };
        let nombre = nombre_de(&archivo);
        let cat = categorias::categoria_de(&nombre);
        let carpeta_destino = raiz.join(subruta(cat, mtime, modo));
        let padre = archivo.parent().unwrap_or(Path::new(""));
        if norm(padre) == norm(&carpeta_destino) {
            continue; // ya está donde corresponde (idempotencia)
        }
        let nombre_os = archivo.file_name().unwrap_or_default();
        let destino = nombre_libre(&carpeta_destino, nombre_os, &reservados);
        reservados.insert(norm(&destino));
        plan.movimientos.push(Movimiento {
            origen: archivo,
            destino,
            categoria: cat.to_string(),
        });
    }
    Ok(plan)
}

// ----------------------------------------------------------------- aplicación

/// Crea `directorio` y anota en `creadas` cada carpeta realmente creada.
fn crear_dirs(directorio: &Path, creadas: &mut Vec<String>) -> io::Result<()> {
    let mut faltantes: Vec<PathBuf> = Vec::new();
    let mut actual = directorio.to_path_buf();
    while !lexists(&actual) {
        faltantes.push(actual.clone());
        match actual.parent() {
            Some(p) if !p.as_os_str().is_empty() => actual = p.to_path_buf(),
            _ => break,
        }
    }
    for d in faltantes.iter().rev() {
        fs::create_dir(d)?;
        creadas.push(d.to_string_lossy().into_owned());
    }
    Ok(())
}

/// Intenta `rmdir` (solo funciona si está vacía), de la más profunda a la más alta.
///
/// Devuelve las que se eliminaron. Nunca borra archivos.
fn quitar_vacias<S: AsRef<str>>(rutas: &[S]) -> Vec<String> {
    let unicas: BTreeSet<&str> = rutas.iter().map(AsRef::as_ref).collect();
    let mut orden: Vec<&str> = unicas.into_iter().collect();
    orden.sort_by_key(|r| std::cmp::Reverse(partes(Path::new(r))));
    let mut quitadas = Vec::new();
    for r in orden {
        let p = Path::new(r);
        if es_symlink(p) || !p.is_dir() {
            continue;
        }
        if fs::remove_dir(p).is_ok() {
            quitadas.push(r.to_string());
        }
    }
    quitadas
}

/// Mueve un archivo regular como `shutil.move`: renombra y, si no se puede
/// (por ejemplo entre discos), copia con sus metadatos y borra el original.
/// Nunca pisa un destino existente en la copia.
pub fn mover_archivo(origen: &Path, destino: &Path) -> io::Result<()> {
    if fs::rename(origen, destino).is_ok() {
        return Ok(());
    }
    copiar_y_borrar(origen, destino)
}

fn copiar_y_borrar(origen: &Path, destino: &Path) -> io::Result<()> {
    let mut src = fs::File::open(origen)?;
    let meta = src.metadata()?;
    let mut dst = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destino)?;
    let copiado = (|| -> io::Result<()> {
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            dst.write_all(&buf[..n])?;
        }
        dst.flush()?;
        let mut tiempos = fs::FileTimes::new();
        if let Ok(a) = meta.accessed() {
            tiempos = tiempos.set_accessed(a);
        }
        if let Ok(m) = meta.modified() {
            tiempos = tiempos.set_modified(m);
        }
        dst.set_times(tiempos)?;
        Ok(())
    })();
    drop(dst);
    drop(src);
    match copiado.and_then(|()| fs::set_permissions(destino, meta.permissions())) {
        Ok(()) => fs::remove_file(origen),
        Err(e) => {
            let _ = fs::remove_file(destino); // lo creamos nosotros (`create_new`)
            Err(e)
        }
    }
}

/// Ejecuta el plan y devuelve el registro de la operación.
///
/// - Nunca sobrescribe: si el destino apareció mientras tanto, usa `nombre (n).ext`.
/// - Si un movimiento falla, sigue con el resto y lo anota en `fallos`.
/// - Solo lo realmente movido queda en `movimientos` (y en el historial).
///
/// Con `guardar = true` y al menos un archivo movido, la operación se guarda en
/// el historial (y el registro devuelto trae su `id`). Falla (`Error::Io`) solo
/// si no se puede escribir el historial.
pub fn aplicar(plan: &Plan, guardar: bool) -> Resultado<Registro> {
    aplicar_con_progreso(plan, guardar, &mut |_, _| {})
}

/// Igual que [`aplicar`], avisando el avance: `progreso(hechos, total)` se llama
/// después de procesar cada movimiento (movido o fallido). No cambia el resultado.
pub fn aplicar_con_progreso(
    plan: &Plan,
    guardar: bool,
    progreso: &mut dyn FnMut(usize, usize),
) -> Resultado<Registro> {
    aplicar_con(plan, guardar, &mut mover_archivo, progreso)
}

/// Igual que [`aplicar_con_progreso`], con la función que mueve cada archivo
/// reemplazable (sirve para simular fallos en pruebas).
#[doc(hidden)]
pub fn aplicar_con(
    plan: &Plan,
    guardar: bool,
    mover: &mut dyn FnMut(&Path, &Path) -> io::Result<()>,
    progreso: &mut dyn FnMut(usize, usize),
) -> Resultado<Registro> {
    let raiz = &plan.raiz;
    let mut registro = Registro {
        id: None,
        fecha: historial::ahora_iso(),
        raiz: Some(raiz.to_string_lossy().into_owned()),
        modo: Some(plan.modo.as_str().to_string()),
        recursivo: plan.recursivo,
        avisos: plan.avisos.clone(),
        ..Registro::default()
    };
    let total = plan.movimientos.len();
    for (i, m) in plan.movimientos.iter().enumerate() {
        mover_uno(m, &mut registro, mover);
        progreso(i + 1, total);
    }
    // Carpetas de destino creadas que quedaron vacías (por movimientos fallidos).
    let quitadas: HashSet<String> = quitar_vacias(&registro.carpetas_creadas)
        .into_iter()
        .collect();
    registro.carpetas_creadas.retain(|c| !quitadas.contains(c));
    if registro.recursivo {
        limpiar_subcarpetas(raiz, &mut registro);
    }
    if guardar && !registro.movimientos.is_empty() {
        historial::guardar(&mut registro)?;
    }
    Ok(registro)
}

fn mover_uno(
    m: &Movimiento,
    registro: &mut Registro,
    mover: &mut dyn FnMut(&Path, &Path) -> io::Result<()>,
) {
    let origen = &m.origen;
    let resultado = (|| -> io::Result<PathBuf> {
        if es_symlink(origen) || !es_archivo_regular(origen) {
            return Err(io::Error::other(
                "el archivo ya no existe o no es un archivo regular",
            ));
        }
        let padre = m.destino.parent().unwrap_or(Path::new(""));
        crear_dirs(padre, &mut registro.carpetas_creadas)?;
        let mut destino = m.destino.clone();
        if lexists(&destino) {
            // apareció algo en el destino: no pisar
            destino = nombre_libre(
                padre,
                origen.file_name().unwrap_or_default(),
                &HashSet::new(),
            );
        }
        mover(origen, &destino)?;
        Ok(destino)
    })();
    match resultado {
        Ok(destino) => registro.movimientos.push(Movido {
            origen: origen.to_string_lossy().into_owned(),
            destino: destino.to_string_lossy().into_owned(),
        }),
        Err(e) => registro.fallos.push(Fallo {
            origen: origen.to_string_lossy().into_owned(),
            destino: None,
            error: strerror(&e),
        }),
    }
}

/// Borra (`rmdir`) las subcarpetas de origen que quedaron vacías tras mover.
fn limpiar_subcarpetas(raiz: &Path, registro: &mut Registro) {
    let mut candidatas: BTreeSet<String> = BTreeSet::new();
    for mov in &registro.movimientos {
        let mut padre = Path::new(&mov.origen).parent();
        while let Some(p) = padre {
            if p == raiz || !p.starts_with(raiz) {
                break;
            }
            candidatas.insert(p.to_string_lossy().into_owned());
            padre = p.parent();
        }
    }
    let lista: Vec<String> = candidatas.into_iter().collect();
    registro.carpetas_borradas = quitar_vacias(&lista);
}

// -------------------------------------------------------------------- deshacer

/// Revierte una operación: cada archivo vuelve a su ruta original exacta.
///
/// Si la ruta original está ocupada no se pisa nada: se salta y se informa.
/// No toca el historial (eso lo hace [`historial::marcar_deshecho`]).
pub fn deshacer(registro: &Registro) -> Reversion {
    let mut res = Reversion::default();
    // Recrear subcarpetas que se habían eliminado (la más alta primero).
    let mut borradas: Vec<&String> = registro.carpetas_borradas.iter().collect();
    borradas.sort_by_key(|d| partes(Path::new(d)));
    for d in borradas {
        if let Err(e) = crear_dirs(Path::new(d), &mut res.carpetas_recreadas) {
            res.fallos.push(Fallo {
                origen: d.clone(),
                destino: Some(d.clone()),
                error: format!("no se pudo recrear la carpeta: {}", strerror(&e)),
            });
        }
    }

    for mov in registro.movimientos.iter().rev() {
        let (origen, destino) = (Path::new(&mov.origen), Path::new(&mov.destino));
        let saltar = |motivo: &str| Saltado {
            origen: mov.origen.clone(),
            destino: mov.destino.clone(),
            motivo: motivo.to_string(),
        };
        if !lexists(destino) {
            res.saltados
                .push(saltar("el archivo ya no está en la carpeta de destino"));
            continue;
        }
        if es_symlink(destino) || !es_archivo_regular(destino) {
            res.saltados
                .push(saltar("el destino ya no es un archivo regular"));
            continue;
        }
        if lexists(origen) {
            res.saltados.push(saltar("la ruta original está ocupada"));
            res.pendientes.push(mov.clone());
            continue;
        }
        let hecho = (|| -> io::Result<()> {
            let padre = origen.parent().unwrap_or(Path::new(""));
            crear_dirs(padre, &mut res.carpetas_recreadas)?;
            mover_archivo(destino, origen)
        })();
        match hecho {
            Ok(()) => res.restaurados.push(mov.clone()),
            Err(e) => {
                res.fallos.push(Fallo {
                    origen: mov.origen.clone(),
                    destino: Some(mov.destino.clone()),
                    error: strerror(&e),
                });
                res.pendientes.push(mov.clone());
            }
        }
    }
    res.pendientes.reverse();

    let creadas = registro.carpetas_creadas.clone();
    let quitadas = quitar_vacias(&creadas);
    let quitadas_set: HashSet<&String> = quitadas.iter().collect();
    res.carpetas_creadas_pendientes = creadas
        .iter()
        .filter(|c| !quitadas_set.contains(c))
        .cloned()
        .collect();
    res.carpetas_borradas = quitadas;
    res
}
