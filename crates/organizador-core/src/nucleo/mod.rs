//! Lógica del organizador: planificar, aplicar y deshacer.
//!
//! Este módulo no imprime nada: devuelve estructuras de datos para que cada
//! interfaz (ventana, terminal o modo automático) decida cómo mostrarlas.
//!
//! El recorrido normal es [`planificar`] (no toca nada) → [`aplicar`] → y, si hace
//! falta, [`deshacer`]. Ninguna de las tres borra archivos ni reemplaza uno por otro.

mod aplicar;
mod deshacer;
mod mover;
mod nombres;
mod planificar;
mod validar;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use organizador_sistema::archivos::Atributos;
use serde::{Deserialize, Serialize};

pub(crate) use aplicar::quitar_vacias;
pub use aplicar::{aplicar, aplicar_con, ejecutar, Ejecucion};
pub use deshacer::{
    deshacer, deshacer_con, ensayar_deshacer, raiz_disponible, Ensayo, OpcionesDeshacer,
};
pub(crate) use mover::quitar_provisorios;
pub use mover::{mover_archivo, son_iguales};
pub(crate) use nombres::Ocupados;
pub(crate) use planificar::{es_anio, es_mes, largo, nombres_de_destino, propios, LARGO_MAXIMO};
pub use planificar::{
    excluye, mejorables, planificar, planificar_con, subcarpetas, EstadoSubcarpeta, Subcarpeta,
};
pub(crate) use validar::resolver;
pub use validar::{motivo_rechazo, validar_carpeta, Lugares};

use crate::error::Error;
use crate::fechas::Fecha;
use crate::protegidos::Motivo;
use crate::reglas::Regla;
use crate::textos::ClaseFallo;
use crate::unicode::casefold;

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

/// Criterio de ordenamiento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Modo {
    /// Subcarpeta por categoría (`Imágenes/`).
    #[default]
    Tipo,
    /// Subcarpeta por año y mes (`2024/03-Marzo/`).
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

/// Tamaño y fecha de un archivo: alcanza para saber si sigue siendo el mismo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Huella {
    /// Bytes.
    pub tamano: u64,
    /// Última modificación, en milisegundos desde 1970.
    pub mtime_ms: i64,
}

impl Huella {
    /// Diferencia de fecha que se tolera. FAT y exFAT guardan la hora de a 2 segundos.
    const TOLERANCIA_MS: i64 = 2_000;

    /// Huella a partir de lo que informa el sistema.
    pub fn de(meta: &std::fs::Metadata) -> Self {
        Huella {
            tamano: meta.len(),
            mtime_ms: meta.modified().map_or(0, a_milisegundos),
        }
    }

    /// Si las dos pueden ser del mismo archivo sin cambios.
    pub fn coincide(&self, otra: &Huella) -> bool {
        self.tamano == otra.tamano
            && self.mtime_ms.abs_diff(otra.mtime_ms) <= Self::TOLERANCIA_MS as u64
    }
}

/// Milisegundos desde 1970 (negativos si es anterior).
pub fn a_milisegundos(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_millis()).unwrap_or(i64::MAX),
        Err(e) => -i64::try_from(e.duration().as_millis()).unwrap_or(i64::MAX),
    }
}

/// Por qué un archivo va a la carpeta que va.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Razon {
    /// Por la extensión del nombre.
    #[default]
    Extension,
    /// La extensión no alcanzaba y se miraron los primeros bytes.
    Contenido,
    /// Coincide con una regla de la persona.
    Regla,
    /// Acompaña a otro archivo (los subtítulos de una película, por ejemplo).
    Acompana,
    /// La persona lo eligió a mano para este archivo.
    Elegida,
    /// No se reconoció: va a `Otros`.
    Desconocido,
    /// Es una carpeta suelta, que se guarda entera.
    Carpeta,
}

/// Un archivo encontrado al recorrer una carpeta, con lo que el sistema ya informó de él.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entrada {
    /// Ruta completa.
    pub ruta: PathBuf,
    /// Nombre.
    pub nombre: String,
    /// Tamaño y fecha.
    pub huella: Huella,
    /// Última modificación.
    pub mtime: SystemTime,
    /// Oculto, del sistema, en la nube.
    pub atributos: Atributos,
}

/// Un movimiento planificado de `origen` a `destino`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movimiento {
    /// Ruta actual del archivo.
    pub origen: PathBuf,
    /// Ruta a la que se moverá.
    pub destino: PathBuf,
    /// Categoría del archivo (`Otros` si no se reconoce). No siempre es el nombre de
    /// la carpeta de destino: con carpetas simples un PDF va a `Documentos`.
    pub categoria: String,
    /// Tamaño y fecha al momento de planificar.
    pub huella: Huella,
    /// Por qué va ahí.
    pub razon: Razon,
    /// La fecha con la que se eligió la carpeta. `None` si no se eligió por la fecha o si no
    /// hay ninguna que se pueda creer. La de los que acompañan a otro es la de ese otro.
    pub fecha: Option<Fecha>,
    /// Los archivos que tienen que quedar juntos comparten número.
    pub grupo: Option<u32>,
    /// Es una carpeta, que se mueve entera con lo que tiene adentro.
    pub es_carpeta: bool,
}

/// Algo que se deja donde está, con el motivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Omitido {
    /// Ruta del archivo o la carpeta.
    pub ruta: PathBuf,
    /// Por qué no se toca.
    pub motivo: Motivo,
    /// Si es una carpeta entera.
    pub es_carpeta: bool,
}

/// Qué hacer con lo que ya está dentro de las carpetas que arma el programa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reacomodar {
    /// Dejarlo como está.
    #[default]
    Nada,
    /// Solo lo de `Otros` que ahora tiene una carpeta mejor.
    Otros,
    /// Todo (por ejemplo, para pasar de «por tipo» a «por fecha»).
    Todo,
}

/// Opciones de planificación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opciones {
    /// Incluir archivos de las subcarpetas (y borrar las que queden vacías).
    pub recursivo: bool,
    /// Con `recursivo`, limitarse a estas subcarpetas de la raíz (`None`: todas las
    /// que no estén protegidas).
    pub subcarpetas: Option<BTreeSet<String>>,
    /// Llevar las carpetas sueltas, enteras, a [`crate::categorias::CARPETAS`]. No incluye
    /// las protegidas ni aquellas en las que se entra por `recursivo`.
    pub juntar_carpetas: bool,
    /// Incluir los archivos ocultos: los que empiezan con `.` y, en Windows, los que
    /// tienen ese atributo. Los del sistema no se incluyen nunca.
    pub incluir_ocultos: bool,
    /// Patrones `fnmatch` de nombres a ignorar.
    pub excluir: Vec<String>,
    /// Mover también accesos directos (`.lnk`, `.url`).
    pub accesos_directos: bool,
    /// Mover también temporales y archivos internos de programas (`.tmp`, `.dll`).
    pub internos: bool,
    /// Menos carpetas y más generales (PDF y planillas van a `Documentos`).
    pub simples: bool,
    /// Mirar los primeros bytes cuando el nombre no alcanza para saber qué es.
    pub mirar_contenido: bool,
    /// En los modos por fecha, usar cuándo se sacó la foto y no cuándo se copió.
    pub fecha_real: bool,
    /// Reglas de la persona, por encima de la tabla de categorías.
    pub reglas: Vec<Regla>,
    /// Carpeta elegida a mano para archivos puntuales.
    pub elegidas: BTreeMap<PathBuf, String>,
    /// Carpetas que la persona usó alguna vez en una regla. Aunque la regla ya no esté, lo
    /// que hay adentro está ordenado y no se vuelve a repartir.
    pub carpetas_propias: Vec<String>,
    /// Rutas que no se tocan (el propio programa, por ejemplo).
    pub no_tocar: Vec<PathBuf>,
    /// Qué hacer con lo que ya está ordenado.
    pub reacomodar: Reacomodar,
}

impl Default for Opciones {
    fn default() -> Self {
        Opciones {
            recursivo: false,
            subcarpetas: None,
            juntar_carpetas: false,
            incluir_ocultos: false,
            excluir: Vec::new(),
            accesos_directos: false,
            internos: false,
            simples: false,
            mirar_contenido: true,
            fecha_real: true,
            reglas: Vec::new(),
            elegidas: BTreeMap::new(),
            carpetas_propias: Vec::new(),
            no_tocar: Vec::new(),
            reacomodar: Reacomodar::Nada,
        }
    }
}

/// Lista de [`Movimiento`] con información adicional.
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
    /// La carpeta ya es la de un tipo de archivos (Imágenes, o el `PDF` que armó el programa):
    /// con qué nombre. Los de ese tipo no van a otra igual adentro.
    pub de_tipo: Option<&'static str>,
    /// Si se planificó con subcarpetas.
    pub recursivo: bool,
    /// Si después de mover hay que quitar las carpetas de origen que queden vacías.
    pub limpiar: bool,
    /// Lo que no se va a mover y conviene contar (accesos directos, programas...).
    pub omitidos: Vec<Omitido>,
    /// Problemas al leer la carpeta.
    pub avisos: Vec<String>,
    /// Para algunos movimientos (por su origen), otro archivo que tiene que seguir en su
    /// lugar y sin cambios. Si no, ese movimiento no se hace: al apartar copias repetidas es
    /// la que se conserva, y así nunca se aparta la última.
    pub testigos: HashMap<PathBuf, (PathBuf, Huella)>,
    /// Subcarpetas que se van a quitar porque se quedan sin nada adentro. Si una contiene a
    /// otras, solo figura la de más arriba.
    pub se_vacian: Vec<PathBuf>,
    /// Cuántas carpetas de la persona hay en el primer nivel y quedan como están.
    pub carpetas_sueltas: usize,
    /// La carpeta parece ser, ella misma, un programa o un proyecto. Antes de ordenarla hay
    /// que preguntar: puede dejar de funcionar.
    pub parece: Option<Motivo>,
}

impl Plan {
    /// Plan vacío para `raiz`.
    pub fn nuevo(raiz: PathBuf, modo: Modo, recursivo: bool) -> Self {
        Plan {
            movimientos: Vec::new(),
            raiz,
            modo,
            de_tipo: None,
            recursivo,
            limpiar: recursivo,
            omitidos: Vec::new(),
            avisos: Vec::new(),
            testigos: HashMap::new(),
            se_vacian: Vec::new(),
            carpetas_sueltas: 0,
            parece: None,
        }
    }

    /// El mismo plan, solo con los movimientos que cumplen `elegido`.
    pub fn solo(&self, mut elegido: impl FnMut(&Movimiento) -> bool) -> Plan {
        let (movimientos, quedan): (Vec<_>, Vec<_>) =
            self.movimientos.iter().partition(|m| elegido(m));
        Plan {
            movimientos: movimientos.into_iter().cloned().collect(),
            raiz: self.raiz.clone(),
            modo: self.modo,
            de_tipo: self.de_tipo,
            recursivo: self.recursivo,
            limpiar: self.limpiar,
            omitidos: self.omitidos.clone(),
            avisos: self.avisos.clone(),
            testigos: self.testigos.clone(),
            se_vacian: self
                .se_vacian
                .iter()
                .filter(|c| !quedan.iter().any(|m| m.origen.starts_with(c)))
                .cloned()
                .collect(),
            carpetas_sueltas: self.carpetas_sueltas,
            parece: self.parece,
        }
    }

    /// Cuántos de los movimientos son de carpetas enteras.
    pub fn carpetas(&self) -> usize {
        self.movimientos.iter().filter(|m| m.es_carpeta).count()
    }

    /// Bytes que suman los archivos a mover.
    pub fn tamano(&self) -> u64 {
        self.movimientos.iter().map(|m| m.huella.tamano).sum()
    }

    /// Primer nivel del destino de `m` dentro de la carpeta (`Imágenes`, `2024`).
    pub fn carpeta_de<'a>(&self, m: &'a Movimiento) -> &'a str {
        m.destino
            .strip_prefix(&self.raiz)
            .ok()
            .and_then(|r| r.components().next())
            .and_then(|c| c.as_os_str().to_str())
            .unwrap_or_default()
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
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Movido {
    /// Ruta original.
    pub origen: String,
    /// Ruta final.
    pub destino: String,
    /// Tamaño al moverlo (la 1.0 no lo guardaba).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tamano: Option<u64>,
    /// Fecha de modificación al moverlo, en milisegundos desde 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mtime_ms: Option<i64>,
    /// Categoría con la que se ordenó.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categoria: Option<String>,
    /// Es una carpeta entera.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub carpeta: bool,
    /// Si se apartó por estar repetido, el idéntico que quedó en su lugar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub igual_a: Option<String>,
}

impl Movido {
    /// Tamaño y fecha guardados, si están los dos.
    pub fn huella(&self) -> Option<Huella> {
        Some(Huella {
            tamano: self.tamano?,
            mtime_ms: self.mtime_ms?,
        })
    }
}

/// Un movimiento (o recreación de carpeta) que falló.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fallo {
    /// Ruta de origen (o carpeta que no se pudo recrear).
    pub origen: String,
    /// Destino, si el fallo ocurrió al deshacer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destino: Option<String>,
    /// Qué pasó, en palabras.
    #[serde(default)]
    pub error: String,
    /// Tipo de problema, para agrupar y para saber qué ofrecer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clase: Option<ClaseFallo>,
}

impl Fallo {
    /// La persona lo movió o lo borró antes de que le tocara: no hay nada que arreglar ni que
    /// volver a intentar.
    pub fn ya_no_estaba(&self) -> bool {
        self.clase == Some(ClaseFallo::NoEsta) && self.destino.is_none()
    }
}

/// Un movimiento que se saltó al deshacer, con el motivo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Los que volvieron con otro nombre porque su lugar estaba ocupado
    /// (`origen` es la ruta con la que quedaron). También están en `restaurados`.
    pub renombrados: Vec<Movido>,
    /// Los que ya estaban de vuelta (un deshacer anterior se cortó a la mitad).
    pub ya_estaban: usize,
    /// Los que ya no están donde se habían guardado: la persona los movió o los borró.
    pub no_encontrados: Vec<Movido>,
    /// Los que volvieron pero cambiaron desde que se ordenaron.
    pub cambiados: usize,
    /// Movimientos que no se revirtieron, con el motivo.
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
    /// Se cortó antes de terminar (lo pidió la persona o se desconectó el disco).
    pub incompleta: bool,
}

/// Cómo seguir una operación larga y cómo pedirle que pare.
pub struct Seguimiento<'a> {
    /// Se llama con (hechos, total) después de cada archivo.
    pub avance: &'a mut dyn FnMut(usize, usize),
    /// Se consulta antes de cada archivo: si devuelve `true`, se deja de mover y se
    /// guarda lo hecho hasta ahí.
    pub detener: &'a dyn Fn() -> bool,
}

/// Cuánto esperar a que otra operación del programa termine antes de rendirse.
pub const ESPERA_BLOQUEO: Duration = Duration::from_secs(10);

// ------------------------------------------------------------ utilidades

pub use crate::textos::strerror;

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

/// Clave para comparar rutas sin distinguir mayúsculas ni el tipo de barra.
pub fn norm(ruta: &Path) -> String {
    let s = ruta.to_string_lossy();
    if cfg!(windows) {
        casefold(&s.replace('/', "\\"))
    } else {
        casefold(&s)
    }
}

pub(crate) fn lexists(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

pub(crate) fn es_symlink(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

/// Si en `ruta` sigue estando el mismo archivo, sin ningún cambio.
pub(crate) fn sigue_igual(ruta: &Path, huella: &Huella) -> bool {
    std::fs::symlink_metadata(ruta).is_ok_and(|m| m.is_file() && Huella::de(&m) == *huella)
}

pub(crate) fn a_texto(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
