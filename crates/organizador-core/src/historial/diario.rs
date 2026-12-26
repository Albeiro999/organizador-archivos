//! El diario: lo que permite deshacer aunque el programa se corte a la mitad.
//!
//! Antes de mover el primer archivo se escribe `<id>.encurso` con **todo** lo que se va a
//! mover y se espera a que esté en el disco. Si eso falla, no se mueve nada. Al terminar se
//! escribe el registro definitivo y el diario se borra.
//!
//! No hace falta anotar cada movimiento: mirando el disco se sabe cuáles se hicieron (el
//! original no está y el destino sí). Solo se anota lo que se aparta del plan, y siempre
//! antes de hacerlo. Es un archivo de texto con un JSON por línea:
//!
//! 1. la cabecera, con el registro (los movimientos planificados) y las carpetas de destino
//!    que todavía no existían, y cuáles de los archivos ya no estaban;
//! 2. `{"i": 12, "destino": "…"}` si el archivo 12 tuvo que ir con otro nombre;
//! 3. `{"vaciar": ["…"]}` con las carpetas que se van a borrar si quedaron vacías.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::{Local, NaiveDateTime, TimeDelta};
use serde::{Deserialize, Serialize};

use super::{
    a_fecha, a_id, directorio_base, directorio_historial, escribir, leer, ruta_de, Corte, Registro,
    FORMATO_ID,
};
use crate::disco::{con_paciencia, sincronizar_carpeta, Bloqueo};
use crate::error::{Error, Resultado};
use crate::nucleo::{quitar_provisorios, quitar_vacias, raiz_disponible, Huella, Movido};
use crate::textos::strerror;

const EXTENSION: &str = "encurso";

/// Lo que ocupa un ID, sin el número que se le agrega si está repetido.
const LARGO_ID: usize = "20240131-235959-123".len();

#[derive(Serialize)]
struct CabeceraRef<'a> {
    diario: u32,
    registro: &'a Registro,
    carpetas: &'a [String],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ausentes: Vec<usize>,
}

#[derive(Deserialize)]
struct Cabecera {
    registro: Registro,
    #[serde(default)]
    carpetas: Vec<String>,
    /// Los que ya no estaban al empezar: si están en el destino, los llevó otro.
    #[serde(default)]
    ausentes: HashSet<usize>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Linea {
    #[serde(skip_serializing_if = "Option::is_none")]
    i: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    destino: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    vaciar: Vec<String>,
}

/// Diario abierto de una operación en curso.
pub(crate) struct Diario {
    archivo: File,
    ruta: PathBuf,
    directorio: PathBuf,
}

impl Diario {
    /// Escribe el diario y le asigna un ID y la fecha a `registro`. `registro.movimientos` tiene que
    /// traer todo lo planificado; `carpetas`, las de destino que todavía no existen.
    pub fn abrir(registro: &mut Registro, carpetas: &[String]) -> Resultado<Diario> {
        Self::abrir_en(&directorio_historial()?, registro, carpetas)
            .map_err(|e| Error::SinHistorial(strerror(&e)))
    }

    fn abrir_en(dir: &Path, registro: &mut Registro, carpetas: &[String]) -> io::Result<Diario> {
        fs::create_dir_all(dir)?;
        let ahora = momento(dir, Local::now().naive_local());
        registro.fecha = a_fecha(ahora);
        let base = a_id(ahora);
        let mut n = 1;
        let (mut archivo, ruta) = loop {
            let id = if n == 1 {
                base.clone()
            } else {
                format!("{base}-{n}")
            };
            n += 1;
            if ruta_de(dir, &id).exists() {
                continue;
            }
            let ruta = dir.join(format!("{id}.{EXTENSION}"));
            // `create_new` reserva el ID: dos procesos no pueden quedarse con el mismo.
            match OpenOptions::new().write(true).create_new(true).open(&ruta) {
                Ok(f) => {
                    registro.id = Some(id);
                    break (f, ruta);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        };
        let movimientos = registro.movimientos.iter().enumerate();
        let ausentes = movimientos
            .filter(|(_, m)| fs::symlink_metadata(&m.origen).is_err())
            .map(|(i, _)| i)
            .collect();
        let escrito = (|| {
            let mut texto = serde_json::to_vec(&CabeceraRef {
                diario: 1,
                registro,
                carpetas,
                ausentes,
            })
            .map_err(io::Error::other)?;
            texto.push(b'\n');
            archivo.write_all(&texto)?;
            archivo.sync_all()
        })();
        if let Err(e) = escrito {
            drop(archivo);
            let _ = fs::remove_file(&ruta);
            registro.id = None;
            return Err(e);
        }
        sincronizar_carpeta(dir);
        Ok(Diario {
            archivo,
            ruta,
            directorio: dir.to_path_buf(),
        })
    }

    fn anotar(&mut self, linea: &Linea) -> io::Result<()> {
        // Empieza en otro renglón: si el disco se llenó, la anterior pudo quedar por la mitad.
        let mut t = vec![b'\n'];
        serde_json::to_writer(&mut t, linea).map_err(io::Error::other)?;
        t.push(b'\n');
        self.archivo.write_all(&t)?;
        self.archivo.sync_data()
    }

    /// El archivo `i` del plan va a ir a `destino` y no a donde decía el plan.
    pub fn desvio(&mut self, i: usize, destino: &str) -> io::Result<()> {
        self.anotar(&Linea {
            i: Some(i),
            destino: Some(destino.to_string()),
            ..Linea::default()
        })
    }

    /// Se van a quitar estas carpetas, si están vacías.
    pub fn vaciar(&mut self, carpetas: &[String]) -> io::Result<()> {
        self.anotar(&Linea {
            vaciar: carpetas.to_vec(),
            ..Linea::default()
        })
    }

    /// Escribe el registro definitivo y borra el diario. Si no se puede escribir, el
    /// diario queda y sirve igual.
    pub fn cerrar(self, registro: &Registro) -> Resultado<()> {
        let id = registro.id.clone().unwrap_or_default();
        escribir(&self.directorio, &id, registro)?;
        self.descartar();
        Ok(())
    }

    /// No se movió nada: no queda rastro de la operación.
    pub fn descartar(self) {
        let Diario { archivo, ruta, .. } = self;
        drop(archivo);
        let _ = con_paciencia(|| fs::remove_file(&ruta));
    }
}

/// La hora de una operación nueva: la del reloj, pero nunca antes que la última. Si el reloj se
/// atrasó (el cambio de hora, un viaje), figuraría como anterior, y al deshacer no se sabría cuál
/// va primero. Más de un día es que antes estaba mal: ahí vale el reloj.
fn momento(dir: &Path, reloj: NaiveDateTime) -> NaiveDateTime {
    let ultima = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let nombre = e.file_name();
            let id = nombre.to_str()?.get(..LARGO_ID)?;
            NaiveDateTime::parse_from_str(id, FORMATO_ID).ok()
        })
        .filter(|t| *t - reloj < TimeDelta::days(1))
        .max();
    match ultima {
        Some(u) if u >= reloj => u + TimeDelta::milliseconds(1),
        _ => reloj,
    }
}

/// Una operación que se cortó y que ya se puede deshacer como cualquier otra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interrumpida {
    /// ID en el historial.
    pub id: String,
    /// Carpeta que se estaba ordenando.
    pub raiz: String,
    /// Archivos que llegaron a moverse.
    pub movidos: usize,
    /// Archivos que había para mover.
    pub planificados: usize,
}

/// Resultado de [`recuperar`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recuperacion {
    /// Operaciones cortadas que se completaron en el historial.
    pub interrumpidas: Vec<Interrumpida>,
    /// Carpetas de operaciones cortadas que ahora no se pueden abrir (un pendrive
    /// desconectado): se vuelve a intentar la próxima vez.
    pub sin_revisar: Vec<String>,
}

/// Busca operaciones que se cortaron a la mitad y las deja en el historial como cualquier
/// otra, con lo que de verdad se movió. No mueve ningún archivo.
///
/// Conviene llamarla al abrir el programa. Si otra ventana está moviendo archivos en este
/// momento, no hace nada.
pub fn recuperar() -> Resultado<Recuperacion> {
    let directorio = directorio_historial()?;
    if con_final(&directorio, EXTENSION).is_empty() && con_final(&directorio, "tmp").is_empty() {
        return Ok(Recuperacion::default());
    }
    match Bloqueo::intentar(&directorio_base()?)? {
        Some(b) => recuperar_con(&b),
        None => Ok(Recuperacion::default()), // hay una operación en curso de verdad
    }
}

/// Archivos del historial con esa extensión, en orden.
fn con_final(directorio: &Path, extension: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(directorio)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == extension))
        .collect();
    v.sort();
    v
}

/// Igual que [`recuperar`], para quien ya tomó el bloqueo de las operaciones.
pub(crate) fn recuperar_con(_bloqueo: &Bloqueo) -> Resultado<Recuperacion> {
    let mut res = Recuperacion::default();
    let directorio = directorio_historial()?;
    // Los registros a medio escribir: el historial solo se escribe con el bloqueo tomado, así
    // que no son de nadie.
    for ruta in con_final(&directorio, "tmp") {
        let _ = fs::remove_file(ruta);
    }
    for ruta in con_final(&directorio, EXTENSION) {
        let Ok(texto) = con_paciencia(|| fs::read(&ruta)) else {
            continue;
        };
        let Some((cabecera, lineas)) = interpretar(&texto) else {
            // La cabecera no llegó a escribirse entera, así que no se movió nada.
            let _ = fs::remove_file(&ruta);
            continue;
        };
        let id = cabecera.registro.id.clone().unwrap_or_default();
        if leer(&ruta_de(&directorio, &id)).is_some() {
            // Llegó a escribir el registro definitivo: solo faltó borrar el diario.
            let _ = fs::remove_file(&ruta);
            continue;
        }
        let raiz = cabecera.registro.raiz.clone().unwrap_or_default();
        if !raiz_disponible(Path::new(&raiz)) {
            res.sin_revisar.push(raiz);
            continue;
        }
        let destinos = cabecera.registro.movimientos.iter().map(|m| &m.destino);
        quitar_provisorios(destinos);
        let registro = reconstruir(cabecera, &lineas);
        if registro.movimientos.is_empty() {
            quitar_vacias(&registro.carpetas_creadas);
            let _ = fs::remove_file(&ruta);
            continue;
        }
        escribir(&directorio, &id, &registro)?;
        let _ = fs::remove_file(&ruta);
        res.interrumpidas.push(Interrumpida {
            id,
            raiz,
            movidos: registro.movimientos.len(),
            planificados: registro.planificados,
        });
    }
    Ok(res)
}

/// Separa la cabecera de las anotaciones. La última línea puede estar cortada: se ignora.
fn interpretar(texto: &[u8]) -> Option<(Cabecera, Vec<Linea>)> {
    let fin = texto.iter().position(|b| *b == b'\n')?;
    let cabecera: Cabecera = serde_json::from_slice(&texto[..fin]).ok()?;
    cabecera.registro.id.as_ref()?;
    let lineas = texto[fin + 1..]
        .split_inclusive(|b| *b == b'\n')
        .filter(|l| l.ends_with(b"\n"))
        .filter_map(|l| serde_json::from_slice(l).ok())
        .collect();
    Some((cabecera, lineas))
}

/// Tamaño y fecha de lo que hay en `ruta`, si es de lo que se busca. De las carpetas no importa.
fn que_hay(ruta: &str, carpeta: bool) -> Option<Huella> {
    let m = fs::symlink_metadata(ruta).ok()?;
    if carpeta {
        m.is_dir().then(Huella::default)
    } else {
        m.is_file().then(|| Huella::de(&m))
    }
}

/// Mira el disco para saber qué se llegó a hacer.
fn reconstruir(cabecera: Cabecera, lineas: &[Linea]) -> Registro {
    let mut registro = cabecera.registro;
    let mut desvios: HashMap<usize, &str> = HashMap::new();
    let mut vaciar: Vec<&String> = Vec::new();
    for l in lineas {
        if let (Some(i), Some(d)) = (l.i, l.destino.as_deref()) {
            desvios.insert(i, d);
        }
        vaciar.extend(&l.vaciar);
    }
    let existe = |p: &str| fs::symlink_metadata(p).is_ok();
    registro.planificados = registro.movimientos.len();
    registro.corte = Some(Corte::Interrumpida);
    registro.movimientos = std::mem::take(&mut registro.movimientos)
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !cabecera.ausentes.contains(i))
        .filter_map(|(i, m)| {
            let destino = desvios.get(&i).map_or(m.destino.as_str(), |d| *d);
            // Al empezar, el destino estaba libre: si ahora hay algo ahí y el original no
            // está, es él, aunque la persona ya lo haya editado. En el lugar del original puede
            // haber otra cosa: la carpeta que hacía falta crear o algo que llegó después.
            let llego = match (que_hay(&m.origen, m.carpeta), que_hay(destino, m.carpeta)) {
                (None, hay) => hay.is_some(),
                (Some(a), Some(b)) => m
                    .huella()
                    .is_some_and(|x| x.coincide(&b) && !x.coincide(&a)),
                _ => false,
            };
            llego.then(|| Movido {
                destino: destino.to_string(),
                ..m.clone()
            })
        })
        .collect();
    registro.carpetas_creadas = cabecera
        .carpetas
        .into_iter()
        .filter(|c| Path::new(c).is_dir())
        .collect();
    registro.carpetas_borradas = vaciar.into_iter().filter(|c| !existe(c)).cloned().collect();
    registro
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_hora_no_va_para_atras() {
        let t = tempfile::tempdir().unwrap();
        let hora = |s: &str| NaiveDateTime::parse_from_str(s, FORMATO_ID).unwrap();
        let da = |reloj: &str| a_id(momento(t.path(), hora(reloj)));
        assert_eq!(da("20240131-101500-007"), "20240131-101500-007");
        for n in [
            "20240131-151500-999.json",
            "20350101-000000-000.json",
            "ñ.json",
        ] {
            fs::write(t.path().join(n), "").unwrap();
        }
        assert_eq!(da("20240131-151501-000"), "20240131-151501-000");
        assert_eq!(da("20240131-151500-999"), "20240131-151501-000");
        assert_eq!(da("20240131-121500-000"), "20240131-151501-000");
        // El que estaba mal era el de antes.
        assert_eq!(da("20240130-101500-000"), "20240130-101500-000");
    }

    #[test]
    fn una_anotacion_a_medias_no_arruina_la_que_sigue() {
        let t = tempfile::tempdir().unwrap();
        let mut registro = Registro::default();
        let mut d = Diario::abrir_en(t.path(), &mut registro, &[]).unwrap();
        d.archivo.write_all(b"{\"i\":0,\"desti").unwrap(); // hasta ahí entró en el disco
        d.desvio(1, "a (1).txt").unwrap();
        let (_, lineas) = interpretar(&fs::read(&d.ruta).unwrap()).unwrap();
        let desvios: Vec<_> = lineas.iter().map(|l| (l.i, l.destino.as_deref())).collect();
        assert_eq!(desvios, [(Some(1), Some("a (1).txt"))]);
    }
}
