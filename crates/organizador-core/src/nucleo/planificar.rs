//! Calcular qué se movería, sin tocar nada.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use chrono::Datelike;
use organizador_sistema::archivos::{atributos, Atributos};

use super::nombres::Ocupados;
use super::{
    a_texto, norm, strerror, validar_carpeta, Entrada, Huella, Modo, Movimiento, Omitido, Opciones,
    Plan, Razon, Reacomodar, MESES,
};
use crate::categorias::{self, separar_extension, CARPETAS, COPIAS, OTROS, SIN_FECHA};
use crate::clasificar::{clasificar, Decision};
use crate::error::{Error, Resultado};
use crate::fechas::{fecha_para_ordenar, Fecha, Fuente};
use crate::fnmatch::fnmatch;
use crate::grupos::{agrupar, Grupo, Miembro};
use crate::lugares::{self, Lugar, Nombres};
use crate::protegidos::{self, Motivo, Vecinos};
use crate::reglas::{self, Accion};
use crate::rutas::{EstiloRuta, RutaPura};
use crate::unicode::{casefold, es_digito_decimal};

/// Cada cuántos archivos se pregunta si hay que seguir.
const CADA_CUANTO: usize = 256;

/// Largo máximo de una ruta para que la abran los programas comunes de Windows.
pub(crate) const LARGO_MAXIMO: usize = 259;

/// Una carpeta recorrida.
struct Hallazgo {
    ruta: PathBuf,
    /// Archivos que se podrían mover.
    entradas: Vec<Entrada>,
    /// Archivos que se quedan porque la persona lo pidió, porque son este programa o porque se
    /// están bajando. Los que los acompañan tampoco se mueven.
    quietos: Vec<(String, Motivo)>,
    /// Lo que ya estaba en `Otros`: se mueve solo si ahora tiene una carpeta mejor.
    de_otros: bool,
    /// Es una de las que arma el programa.
    propia: bool,
    /// Cuántas cosas se quedan pase lo que pase.
    restan: usize,
    /// Subcarpetas recorridas.
    hijas: Vec<usize>,
}

/// Qué se hace con cada cosa que hay en una carpeta.
enum Visto {
    Archivo(Entrada),
    Carpeta(usize),
    /// Un archivo que se queda con los que lo acompañan.
    Quieto(String, Motivo),
    Queda,
}

/// Nombres del primer nivel, para no crear una carpeta «Imágenes» al lado de otra que se
/// lee igual ni chocar con un archivo que se llama así.
#[derive(Default)]
struct PrimerNivel {
    /// Nombre en minúsculas → nombres reales.
    carpetas: HashMap<String, Vec<String>>,
    archivos: HashSet<String>,
    /// De esos archivos, los que se van a otra carpeta antes que nada.
    se_corren: HashSet<String>,
}

impl PrimerNivel {
    /// Nombre real de la carpeta de destino `nombre`.
    fn destino(&self, nombre: &str) -> String {
        let clave = casefold(nombre);
        match self.carpetas.get(&clave) {
            Some(reales) if !reales.iter().any(|r| r == nombre) => reales[0].clone(),
            Some(_) => nombre.to_string(),
            None if self.archivos.contains(&clave) && !self.se_corren.contains(&clave) => {
                con_otro_nombre(nombre)
            }
            None => nombre.to_string(),
        }
    }
}

/// Cómo se llama una carpeta de destino si su nombre lo tiene un archivo.
fn con_otro_nombre(nombre: &str) -> String {
    format!("{nombre}{AGREGADO}")
}

const AGREGADO: &str = " (archivos)";

struct Recolector<'a> {
    opciones: &'a Opciones,
    seguir: &'a dyn Fn(usize) -> bool,
    vistos: usize,
    cancelado: bool,
    destinos: Destinos,
    no_tocar: HashSet<String>,
    /// Los ejecutables de este programa y su carpeta de datos.
    propios: HashSet<String>,
    conocidos: &'a [Lugar],
    de_que: &'a DeQueEs,
    primer_nivel: PrimerNivel,
    /// Carpetas de la persona en el primer nivel.
    sueltas: usize,
    /// De esas, las que se van a guardar enteras.
    enteras: Vec<(PathBuf, String)>,
    hallazgos: Vec<Hallazgo>,
    /// Orden en que se encontraron: (hallazgo, posición).
    orden: Vec<(usize, usize)>,
    ya_ordenadas: Vec<(String, PathBuf)>,
    omitidos: Vec<Omitido>,
    avisos: Vec<String>,
}

/// Si `patron`, uno de los de [`Opciones::excluir`], alcanza a un archivo con ese nombre.
pub fn excluye(patron: &str, nombre: &str) -> bool {
    let (p, n) = (casefold(patron), casefold(nombre));
    // Windows esconde las terminaciones: quien escribe `presupuesto` habla de
    // `presupuesto.xlsx`, y con `iso`, de `disco.iso`. Ante la duda, mejor que se quede.
    let sin_terminacion = separar_extension(&n).0 == p;
    let es_la_terminacion = n.strip_suffix(p.as_str()).is_some_and(|r| r.ends_with('.'));
    // Primero tal cual: en `foto [1].jpg` los corchetes son parte del nombre. Y en ningún
    // sistema importan las mayúsculas: quien escribe `.iso` también habla de `DISCO.ISO`.
    p == n || sin_terminacion || es_la_terminacion || fnmatch(nombre, patron) || fnmatch(&n, &p)
}

impl Recolector<'_> {
    fn excluido(&self, nombre: &str) -> bool {
        self.opciones.excluir.iter().any(|p| excluye(p, nombre))
    }

    /// Cuenta lo que se va viendo y, cada tanto, pregunta si hay que seguir.
    fn seguir(&mut self) -> bool {
        self.vistos += 1;
        if self.vistos.is_multiple_of(CADA_CUANTO) && !(self.seguir)(self.vistos) {
            self.cancelado = true;
        }
        !self.cancelado
    }

    fn omitir(&mut self, ruta: PathBuf, motivo: Motivo, es_carpeta: bool) {
        self.omitidos.push(Omitido {
            ruta,
            motivo,
            es_carpeta,
        });
    }

    fn leer(&mut self, directorio: &Path) -> Option<Vec<fs::DirEntry>> {
        match fs::read_dir(directorio).and_then(|it| it.collect::<io::Result<Vec<_>>>()) {
            Ok(mut v) => {
                v.sort_by_key(|e| e.file_name());
                Some(v)
            }
            Err(e) => {
                self.avisos.push(format!(
                    "No se pudo leer '{}': {}",
                    directorio.display(),
                    strerror(&e)
                ));
                None
            }
        }
    }

    /// Recorre una carpeta. `nivel` 0 es la raíz. Devuelve su posición en `hallazgos`.
    fn visitar(
        &mut self,
        directorio: &Path,
        nivel: usize,
        entrar: bool,
        de_otros: bool,
    ) -> Option<usize> {
        let entradas = self.leer(directorio)?;
        let vecinos = Vecinos::nuevo(
            entradas
                .iter()
                .map(|e| e.file_name().to_string_lossy().into_owned()),
        );
        let mio = self.hallazgos.len();
        self.hallazgos.push(Hallazgo {
            ruta: directorio.to_path_buf(),
            entradas: Vec::new(),
            quietos: Vec::new(),
            de_otros,
            propia: false,
            restan: 0,
            hijas: Vec::new(),
        });
        for e in entradas {
            if !self.seguir() {
                break;
            }
            match self.mirar(&e, nivel, entrar, &vecinos) {
                Visto::Archivo(x) => {
                    let h = &mut self.hallazgos[mio];
                    h.entradas.push(x);
                    self.orden.push((mio, h.entradas.len() - 1));
                }
                Visto::Carpeta(hija) => self.hallazgos[mio].hijas.push(hija),
                Visto::Quieto(nombre, motivo) => {
                    let h = &mut self.hallazgos[mio];
                    h.quietos.push((nombre, motivo));
                    h.restan += 1;
                }
                Visto::Queda => self.hallazgos[mio].restan += 1,
            }
        }
        Some(mio)
    }

    fn mirar(&mut self, e: &fs::DirEntry, nivel: usize, entrar: bool, v: &Vecinos) -> Visto {
        let ruta = e.path();
        let Ok(tipo) = e.file_type() else {
            return Visto::Queda;
        };
        if nivel == 0 {
            let nombre = e.file_name().to_string_lossy().into_owned();
            let p = &mut self.primer_nivel;
            if tipo.is_dir() {
                p.carpetas
                    .entry(casefold(&nombre))
                    .or_default()
                    .push(nombre);
            } else {
                p.archivos.insert(casefold(&nombre));
            }
        }
        if tipo.is_symlink() {
            return Visto::Queda;
        }
        // En Windows ya vienen con el listado: no hace falta otra consulta.
        let meta = e.metadata();
        let atr = meta.as_ref().map(atributos).unwrap_or_default();
        let nombre = e.file_name().to_str().map(str::to_string);
        let motivo = match &nombre {
            None => Some(Motivo::NombreRaro),
            Some(n) if cfg!(windows) && protegidos::confunde_a_windows(n) => {
                Some(Motivo::NombreRaro)
            }
            Some(_) if atr.sistema => Some(Motivo::DelSistema),
            Some(n) if (n.starts_with('.') || atr.oculto) && !self.opciones.incluir_ocultos => {
                Some(Motivo::Oculto)
            }
            Some(n) if self.excluido(n) => Some(Motivo::Excluido),
            Some(_) => None,
        };
        if let Some(m) = motivo {
            self.omitir(ruta, m, tipo.is_dir());
            return match nombre {
                Some(n) if m == Motivo::Excluido && tipo.is_file() => Visto::Quieto(n, m),
                _ => Visto::Queda,
            };
        }
        let nombre = nombre.unwrap_or_default();
        if tipo.is_dir() {
            return self
                .carpeta(ruta, &nombre, nivel, entrar, v)
                .map_or(Visto::Queda, Visto::Carpeta);
        }
        if !tipo.is_file() {
            return Visto::Queda;
        }
        if self.no_tocar.contains(&norm(&ruta)) {
            return Visto::Quieto(nombre, Motivo::Excluido);
        }
        if self.propios.contains(&norm(&ruta)) {
            self.omitir(ruta, Motivo::EstePrograma, false);
            return Visto::Quieto(nombre, Motivo::EstePrograma);
        }
        let meta = match meta {
            Ok(m) => m,
            Err(e) => {
                self.avisos.push(format!(
                    "No se pudo leer '{}': {}",
                    ruta.display(),
                    strerror(&e)
                ));
                return Visto::Queda;
            }
        };
        if let Some(m) = self.motivo(&nombre, meta.len(), atr, v) {
            self.omitir(ruta, m, false);
            return match m {
                // Lo que la acompaña la espera.
                Motivo::DescargaSinTerminar => {
                    Visto::Quieto(protegidos::al_terminar(&nombre).to_string(), m)
                }
                _ => Visto::Queda,
            };
        }
        Visto::Archivo(Entrada {
            huella: Huella::de(&meta),
            mtime: meta.modified().unwrap_or(UNIX_EPOCH),
            ruta,
            nombre,
            atributos: atr,
        })
    }

    fn motivo(&self, nombre: &str, tamano: u64, a: Atributos, v: &Vecinos) -> Option<Motivo> {
        match protegidos::motivo_archivo(nombre, tamano, a, v) {
            Some(Motivo::AccesoDirecto) if self.opciones.accesos_directos => None,
            Some(Motivo::Temporal | Motivo::InternoDePrograma) if self.opciones.internos => None,
            Some(m) => Some(m),
            None if protegidos::es_pagina_con_carpeta(nombre, v) => Some(Motivo::PaginaGuardada),
            None => None,
        }
    }

    /// Decide si hay que entrar en una subcarpeta y, si entra, dice dónde quedó.
    fn carpeta(
        &mut self,
        ruta: PathBuf,
        nombre: &str,
        nivel: usize,
        entrar: bool,
        v: &Vecinos,
    ) -> Option<usize> {
        if self.propios.contains(&norm(&ruta)) {
            self.omitir(ruta, Motivo::EstePrograma, true);
            return None;
        }
        if nivel == 0 {
            if self.destinos.es(nombre) {
                self.ya_ordenadas.push((nombre.to_string(), ruta));
                return None;
            }
            self.sueltas += 1;
            let entrar = entrar
                && self
                    .opciones
                    .subcarpetas
                    .as_ref()
                    .is_none_or(|s| s.iter().any(|x| casefold(x) == casefold(nombre)));
            // Si se entra, se recorre como cualquier otra: dos veces, no.
            if !entrar && es_anio(nombre) {
                self.ya_ordenadas.push((nombre.to_string(), ruta.clone()));
            }
            let juntar = !entrar
                && self.opciones.juntar_carpetas
                && !es_anio(nombre)
                && !self.de_que.es_la_de_las_carpetas();
            if !entrar && !juntar {
                return None;
            }
            if let Some(m) = self.motivo_de_carpeta(&ruta, nombre, juntar, v) {
                self.omitir(ruta, m, true);
                return None;
            }
            if juntar {
                self.enteras.push((ruta, nombre.to_string()));
                return None;
            }
        } else if !entrar {
            return None;
        } else if let Some(m) = protegidos::motivo_por_nombre(nombre, v) {
            // Una página guardada o un DVD, más adentro.
            self.omitir(ruta, m, true);
            return None;
        }
        self.visitar(&ruta, nivel + 1, true, false)
    }

    /// Por qué conviene dejar como está una carpeta del primer nivel. `entera`: si se movería
    /// tal cual y no solo lo que tiene adentro.
    fn motivo_de_carpeta(
        &self,
        ruta: &Path,
        nombre: &str,
        entera: bool,
        v: &Vecinos,
    ) -> Option<Motivo> {
        if lugares::contiene(ruta, self.conocidos.iter().map(|l| l.ruta.as_path())) {
            return Some(Motivo::Personal);
        }
        if let Some(m) = protegidos::motivo_rama(ruta, nombre, v) {
            return Some(m);
        }
        if !entera {
            return None;
        }
        if lugares::contiene(ruta, self.propios.iter().map(Path::new)) {
            return Some(Motivo::EstePrograma);
        }
        if lugares::contiene(ruta, self.no_tocar.iter().map(Path::new)) {
            return Some(Motivo::Excluido);
        }
        // Adentro de «Carpetas» todas las rutas quedan un poco más largas.
        let agregado = CARPETAS.len() + 1;
        (cfg!(windows) && largo_adentro(ruta) + agregado > LARGO_MAXIMO)
            .then_some(Motivo::NombreLargo)
    }

    /// Agrega lo que ya está dentro de las carpetas que arma el programa, mirando solo
    /// los niveles que él mismo crea: `Categoría/`, `Categoría/AAAA/` y `AAAA/MM-Mes/`. En una
    /// que ya es de un tipo, también `AAAA/`.
    fn reacomodar(&mut self) {
        let todo = match self.opciones.reacomodar {
            Reacomodar::Nada => return,
            Reacomodar::Otros => false,
            Reacomodar::Todo => true,
        };
        for (nombre, ruta) in std::mem::take(&mut self.ya_ordenadas) {
            let de_otros = casefold(&nombre) == casefold(OTROS);
            let aparte = [COPIAS, CARPETAS]
                .map(casefold)
                .contains(&casefold(&nombre));
            if aparte || !(todo || de_otros) {
                continue;
            }
            let es_fecha = es_anio(&nombre);
            if !es_fecha || self.de_que.nombre().is_some() {
                self.visitar_propia(&ruta, 1, de_otros && !todo);
            }
            let Ok(sub) = fs::read_dir(&ruta) else {
                continue;
            };
            let mut sub: Vec<_> = sub.flatten().collect();
            sub.sort_by_key(|e| e.file_name());
            for s in sub {
                let n = s.file_name().to_string_lossy().into_owned();
                let propia = if es_fecha {
                    es_mes(&n)
                } else {
                    es_anio(&n) || casefold(&n) == casefold(SIN_FECHA)
                };
                if propia && s.file_type().is_ok_and(|t| t.is_dir()) {
                    self.visitar_propia(&s.path(), 2, de_otros && !todo);
                }
            }
        }
    }

    fn visitar_propia(&mut self, ruta: &Path, nivel: usize, de_otros: bool) {
        if let Some(i) = self.visitar(ruta, nivel, false, de_otros) {
            self.hallazgos[i].propia = true;
        }
    }
}

/// De las carpetas recorridas, las que se quedan sin nada (solo la de más arriba).
fn se_vacian(hallazgos: &[Hallazgo], plan: &Plan) -> Vec<PathBuf> {
    let mut salen: HashMap<&Path, usize> = HashMap::new();
    for m in &plan.movimientos {
        if let Some(p) = m.origen.parent() {
            *salen.entry(p).or_default() += 1;
        }
    }
    let mut vacias = vec![false; hallazgos.len()];
    let mut adentro = vec![false; hallazgos.len()];
    // Las de adentro se recorrieron después que la que las contiene.
    for (i, h) in hallazgos.iter().enumerate().skip(1).rev() {
        let n = h.entradas.len();
        vacias[i] = !h.propia
            && h.restan == 0
            && (n > 0 || !h.hijas.is_empty())
            && salen.get(h.ruta.as_path()).copied().unwrap_or(0) == n
            && h.hijas.iter().all(|x| vacias[*x]);
        if vacias[i] {
            for x in &h.hijas {
                adentro[*x] = true;
            }
        }
    }
    hallazgos
        .iter()
        .zip(vacias.into_iter().zip(adentro))
        .filter(|(_, (vacia, adentro))| *vacia && !adentro)
        .map(|(h, _)| h.ruta.clone())
        .collect()
}

/// `re.fullmatch(r"\d{4}", nombre)`: cuatro dígitos decimales Unicode.
pub(crate) fn es_anio(nombre: &str) -> bool {
    nombre.chars().count() == 4 && nombre.chars().all(es_digito_decimal)
}

/// `03-Marzo`.
pub(crate) fn es_mes(nombre: &str) -> bool {
    MESES
        .iter()
        .enumerate()
        .any(|(i, m)| nombre == format!("{:02}-{m}", i + 1))
}

/// Si una carpeta es la de un año, y si es la de un mes.
fn anio_o_mes(carpeta: &Path) -> (bool, bool) {
    let nombre = carpeta.file_name().and_then(|n| n.to_str());
    let nombre = nombre.unwrap_or_default();
    (es_anio(nombre), es_mes(nombre))
}

/// Nombres de las carpetas de primer nivel que puede crear el programa.
pub(crate) fn nombres_de_destino(opciones: &Opciones) -> HashSet<String> {
    let propias = opciones
        .reglas
        .iter()
        .filter_map(|r| match &r.accion {
            Accion::Carpeta(c) => Some(c.as_str()),
            Accion::NoMover => None,
        })
        .chain(opciones.elegidas.values().map(String::as_str))
        .chain(opciones.carpetas_propias.iter().map(String::as_str))
        .filter_map(|c| c.split(['/', '\\']).next());
    categorias::nombres_de_categorias()
        .into_iter()
        .chain(categorias::nombres_simples())
        .chain([COPIAS, CARPETAS, SIN_FECHA])
        .chain(propias)
        .flat_map(|c| [casefold(c), casefold(&con_otro_nombre(c))])
        .collect()
}

/// De qué es la carpeta que se ordena, según cómo se llama. La de un tipo de archivos ya es su
/// lugar: no hace falta otra igual adentro.
struct DeQueEs {
    nombres: Nombres,
    /// Las categorías que ya están en su lugar, y con qué nombre se la reconoció.
    categorias: HashMap<&'static str, &'static str>,
}

impl DeQueEs {
    fn nueva(raiz: &Path, conocidos: &[Lugar], simples: bool) -> Self {
        let nombres = Nombres::de(raiz, conocidos);
        DeQueEs {
            categorias: categorias::que_van_en(|n| nombres.es(n), simples),
            nombres,
        }
    }

    /// Cómo se llama, si es la de un tipo de archivos.
    fn nombre(&self) -> Option<&'static str> {
        self.categorias.values().min().copied()
    }

    fn es_la_de_las_carpetas(&self) -> bool {
        self.nombres.es(CARPETAS)
    }

    /// Adónde manda una regla, sin repetir la carpeta en la que ya se está: «Los .xml van a
    /// Documentos» se cumple solo en Documentos.
    fn sin_repetir<'a>(&self, partes: &'a [&'a str]) -> &'a [&'a str] {
        match partes.split_first() {
            Some((primera, resto)) if self.nombres.es(primera) => resto,
            _ => partes,
        }
    }

    /// Las carpetas de las reglas que, por eso, quedan en el primer nivel.
    fn de_las_reglas(&self, opciones: &Opciones) -> Vec<String> {
        let de = |r: &reglas::Regla| match &r.accion {
            Accion::Carpeta(c) => self.sin_repetir(&partes(c)).first().map(|p| casefold(p)),
            Accion::NoMover => None,
        };
        opciones.reglas.iter().filter_map(de).collect()
    }
}

/// Las carpetas de primer nivel que arma el programa: no se entra a repartir lo que tienen.
struct Destinos {
    /// En minúsculas.
    nombres: HashSet<String>,
    /// Si también son suyas las que se llaman como un año.
    anios: bool,
}

impl Destinos {
    fn nuevos(modo: Modo, opciones: &Opciones, de_que: &DeQueEs) -> Self {
        let mut nombres = nombres_de_destino(opciones);
        nombres.extend(de_que.de_las_reglas(opciones));
        let anios = match modo {
            Modo::Tipo => false,
            Modo::Fecha => true,
            // En Imágenes las fotos van directo a `2024`.
            Modo::TipoFecha => de_que.nombre().is_some(),
        };
        Destinos { nombres, anios }
    }

    fn es(&self, nombre: &str) -> bool {
        self.nombres.contains(&casefold(nombre))
            || (self.anios && es_anio(nombre.strip_suffix(AGREGADO).unwrap_or(nombre)))
    }
}

/// `Casa/Recibos`, por partes.
fn partes(carpeta: &str) -> Vec<&str> {
    let v = carpeta.split(['/', '\\']);
    v.filter(|p| !p.is_empty()).collect()
}

/// Lo de este programa que puede estar en una carpeta cualquiera: los ejecutables (versión
/// portátil) y la carpeta de los datos, con el historial.
pub(crate) fn propios() -> HashSet<String> {
    let datos = super::Lugares::de_este_equipo().datos;
    let mut v: HashSet<String> = datos.iter().map(|d| norm(Path::new(d))).collect();
    if let Ok(yo) = std::env::current_exe() {
        let carpeta = yo.parent().unwrap_or(Path::new("")).to_path_buf();
        v.extend(
            ["organizador", "ordenar"]
                .iter()
                .map(|n| carpeta.join(format!("{n}{}", std::env::consts::EXE_SUFFIX)))
                .chain([yo])
                .map(|p| norm(&super::validar::sin_prefijo_verbatim(p))),
        );
    }
    v
}

/// Calcula (sin tocar nada) los movimientos necesarios para ordenar `carpeta`.
///
/// Devuelve `Error::CarpetaInvalida` si la carpeta no es válida o no es segura.
pub fn planificar(carpeta: impl AsRef<Path>, modo: Modo, opciones: &Opciones) -> Resultado<Plan> {
    planificar_con(carpeta, modo, opciones, &|_| true)
}

/// Igual que [`planificar`], pero cada tanto llama a `seguir` con la cantidad de archivos
/// vistos. Si devuelve `false`, corta con [`Error::Cancelado`].
pub fn planificar_con(
    carpeta: impl AsRef<Path>,
    modo: Modo,
    opciones: &Opciones,
    seguir: &dyn Fn(usize) -> bool,
) -> Resultado<Plan> {
    let raiz = validar_carpeta(carpeta.as_ref())?;
    if opciones.recursivo {
        if RutaPura::nueva(&a_texto(&raiz), EstiloRuta::host()).es_raiz() {
            return Err(Error::CarpetaInvalida(format!(
                "'{}' es un disco entero: se pueden ordenar los archivos sueltos, pero no lo \
                 que hay dentro de sus carpetas.",
                raiz.display()
            )));
        }
        if protegidos::motivo_raiz(&raiz).is_some() {
            return Err(Error::CarpetaInvalida(format!(
                "'{}' parece un proyecto: se pueden ordenar los archivos sueltos, pero no lo \
                 que hay dentro de sus carpetas.",
                raiz.display()
            )));
        }
    }
    let conocidos = lugares::como_sea_que_se_llegue();
    let de_que = DeQueEs::nueva(&raiz, &conocidos, opciones.simples);
    let mut r = Recolector {
        opciones,
        seguir,
        vistos: 0,
        cancelado: false,
        destinos: Destinos::nuevos(modo, opciones, &de_que),
        no_tocar: opciones.no_tocar.iter().map(|p| norm(p)).collect(),
        propios: propios(),
        conocidos: &conocidos,
        de_que: &de_que,
        primer_nivel: PrimerNivel::default(),
        sueltas: 0,
        enteras: Vec::new(),
        hallazgos: Vec::new(),
        orden: Vec::new(),
        ya_ordenadas: Vec::new(),
        omitidos: Vec::new(),
        avisos: Vec::new(),
    };
    r.visitar(&raiz, 0, opciones.recursivo, false);
    r.reacomodar();
    if r.cancelado {
        return Err(Error::Cancelado);
    }

    let mut plan = Plan::nuevo(raiz, modo, opciones.recursivo);
    plan.de_tipo = de_que.nombre();
    plan.limpiar = opciones.recursivo || opciones.reacomodar != Reacomodar::Nada;
    plan.omitidos = std::mem::take(&mut r.omitidos);
    plan.avisos = std::mem::take(&mut r.avisos);
    if !lugares::es_conocida(&plan.raiz, &conocidos) {
        let nivel = &r.primer_nivel;
        let nombre = plan.raiz.file_name().unwrap_or_default();
        plan.parece = protegidos::parece(
            &nombre.to_string_lossy(),
            nivel.carpetas.keys().map(String::as_str),
            nivel.archivos.iter().map(String::as_str),
        );
    }
    let mut armador = Armador {
        opciones,
        de_que: &de_que,
        ocupados: Ocupados::default(),
        grupos: 0,
        primer_nivel: std::mem::take(&mut r.primer_nivel),
        plan: &mut plan,
    };
    armador.correr_estorbos(&r.hallazgos, &mut r.orden, &r.destinos);
    armador.armar(&r.hallazgos, &r.orden, &|n| seguir(r.vistos + n))?;
    armador.juntar(&r.enteras);
    if plan.limpiar {
        plan.se_vacian = se_vacian(&r.hallazgos, &plan);
    }
    let raiz = plan.raiz.as_path();
    let quitadas = plan.se_vacian.iter().filter(|c| c.parent() == Some(raiz));
    plan.carpetas_sueltas = r.sueltas - quitadas.count() - plan.carpetas();
    Ok(plan)
}

/// Adónde va un archivo.
enum Adonde {
    /// A ningún lado: ya está donde corresponde.
    Aca(Motivo),
    /// A esta carpeta, relativa a la raíz. Si se eligió por la fecha, cuál fue.
    A(PathBuf, Option<Fecha>),
}

/// Convierte lo encontrado en movimientos.
struct Armador<'a> {
    opciones: &'a Opciones,
    de_que: &'a DeQueEs,
    ocupados: Ocupados,
    grupos: u32,
    primer_nivel: PrimerNivel,
    plan: &'a mut Plan,
}

impl Armador<'_> {
    /// Un archivo suelto que se llama igual que una carpeta de destino (`PDF`, sin extensión)
    /// no deja crearla. Si él también se va, tiene que salir primero.
    fn correr_estorbos(
        &mut self,
        hallazgos: &[Hallazgo],
        orden: &mut Vec<(usize, usize)>,
        destinos: &Destinos,
    ) {
        let Some(raiz) = hallazgos.first() else {
            return;
        };
        let estorba = |n: &str| destinos.es(n) || es_anio(n);
        let mut primero = Vec::new();
        for (i, e) in raiz.entradas.iter().enumerate() {
            if !estorba(&e.nombre) {
                continue;
            }
            let d = clasificar(e, self.opciones);
            let va = match self.adonde(e, &d) {
                Adonde::A(sub, _) => primera(&sub),
                Adonde::Aca(_) => None,
            };
            let libre = va.is_some_and(|v| {
                let v = casefold(&v);
                v == casefold(&e.nombre) || !self.primer_nivel.archivos.contains(&v)
            });
            if libre && !d.quieto {
                self.primer_nivel.se_corren.insert(casefold(&e.nombre));
                primero.push((0, i));
            }
        }
        if !primero.is_empty() {
            orden.retain(|x| !primero.contains(x));
            orden.splice(0..0, primero);
        }
    }

    fn armar(
        &mut self,
        hallazgos: &[Hallazgo],
        orden: &[(usize, usize)],
        seguir: &dyn Fn(usize) -> bool,
    ) -> Resultado<()> {
        // De cada archivo, a qué grupo pertenece dentro de su carpeta.
        let mut de_quien: Vec<HashMap<usize, usize>> = Vec::with_capacity(hallazgos.len());
        let mut grupos: Vec<Vec<Grupo>> = Vec::with_capacity(hallazgos.len());
        for h in hallazgos {
            let g = self.separar_decididos(h, agrupar(&nombres(h)));
            de_quien.push(
                g.iter()
                    .enumerate()
                    .flat_map(|(i, g)| g.miembros.iter().map(move |m| (m.indice, i)))
                    .collect(),
            );
            grupos.push(g);
        }
        let mut hechos: HashSet<(usize, usize)> = HashSet::new();
        for (n, (h, i)) in orden.iter().enumerate() {
            // Mirar por dentro los archivos sin extensión puede llevar su tiempo.
            if n % CADA_CUANTO == CADA_CUANTO - 1 && !seguir(n) {
                return Err(Error::Cancelado);
            }
            let Some(g) = de_quien[*h].get(i) else {
                continue;
            };
            if hechos.insert((*h, *g)) {
                self.grupo(&hallazgos[*h], &grupos[*h][*g]);
            }
        }
        Ok(())
    }

    /// Los acompañantes para los que la persona decidió algo aparte no siguen al resto, y los
    /// de un archivo que se queda se quedan con él.
    fn separar_decididos(&mut self, h: &Hallazgo, grupos: Vec<Grupo>) -> Vec<Grupo> {
        let reglas = &self.opciones.reglas;
        let elegidas = &self.opciones.elegidas;
        if reglas.is_empty() && elegidas.is_empty() && h.quietos.is_empty() {
            return grupos;
        }
        let mut salida = Vec::with_capacity(grupos.len());
        for g in grupos {
            // Si no se pueden separar y una regla deja quieto a uno, se quedan todos.
            if g.rigido && self.hay_uno_quieto(h, &g) {
                for e in g.miembros.iter().filter_map(|m| h.entradas.get(m.indice)) {
                    self.omitir(e, Motivo::Regla);
                }
                continue;
            }
            let mut primero = true;
            let (aparte, mut juntos): (Vec<Miembro>, Vec<Miembro>) =
                g.miembros.into_iter().partition(|m| {
                    let acompana = !std::mem::take(&mut primero);
                    acompana
                        && h.entradas.get(m.indice).is_some_and(|e| {
                            elegidas.contains_key(&e.ruta)
                                || reglas::elegir(reglas, &e.nombre).is_some()
                        })
                });
            salida.extend(aparte.into_iter().map(Grupo::suelto));
            // Después de los archivos van los que se quedan (ver `nombres`).
            let quieto =
                |m: &Miembro| Some(h.quietos.get(m.indice.checked_sub(h.entradas.len())?)?.1);
            let manda = juntos.first().and_then(quieto);
            let motivo = manda.or_else(|| juntos.iter().find_map(quieto).filter(|_| g.rigido));
            if let Some(motivo) = motivo {
                for e in juntos.iter().filter_map(|m| h.entradas.get(m.indice)) {
                    self.omitir(e, motivo);
                }
                continue;
            }
            juntos.retain(|m| quieto(m).is_none());
            if !juntos.is_empty() {
                salida.push(Grupo {
                    miembros: juntos,
                    rigido: g.rigido,
                });
            }
        }
        salida
    }

    /// Si una regla dice que no se mueva alguno, y la persona no eligió otra cosa para el grupo.
    fn hay_uno_quieto(&self, h: &Hallazgo, g: &Grupo) -> bool {
        let mut suyos = g.miembros.iter().map(|m| h.entradas.get(m.indice));
        let Some(Some(principal)) = suyos.clone().next() else {
            return false;
        };
        !self.opciones.elegidas.contains_key(&principal.ruta)
            && suyos.any(|e| {
                e.and_then(|e| reglas::elegir(&self.opciones.reglas, &e.nombre))
                    .is_some_and(|r| r.accion == Accion::NoMover)
            })
    }

    fn grupo(&mut self, h: &Hallazgo, g: &Grupo) {
        let Some(principal) = g.miembros.first().map(|m| &h.entradas[m.indice]) else {
            return;
        };
        let d = clasificar(principal, self.opciones);
        if d.quieto {
            for m in &g.miembros {
                self.omitir(&h.entradas[m.indice], Motivo::Regla);
            }
            return;
        }
        if h.de_otros && d.fijada.is_none() && d.categoria == OTROS {
            return;
        }
        let (sub, fecha) = match self.adonde(principal, &d) {
            Adonde::A(sub, fecha) => (sub, fecha),
            Adonde::Aca(motivo) => {
                // Lo que guardó antes el programa en sus carpetas no hace falta contarlo.
                if !h.propia {
                    for m in &g.miembros {
                        self.omitir(&h.entradas[m.indice], motivo);
                    }
                }
                return;
            }
        };
        let padre = principal.ruta.parent().unwrap_or(Path::new(""));
        // Moverlo también cambió esa fecha: lo que ya se guardó por ella se queda en su mes.
        let por_el_cambio = fecha.is_some_and(|f| f.fuente == Fuente::Cambio);
        if h.propia && por_el_cambio && anio_o_mes(padre) == anio_o_mes(&sub) {
            return;
        }
        let mut real = self.con_nombre_real(&sub);
        // Un PDF que se llama «PDF» no puede ir adentro de una carpeta con su propio nombre
        // mientras él lo ocupa: va a otra, y así los demás van a la de siempre.
        if let Some(p) = primera(&real)
            .filter(|p| padre == self.plan.raiz && casefold(p) == casefold(&principal.nombre))
        {
            real = Path::new(&con_otro_nombre(&p))
                .join(real.components().skip(1).collect::<PathBuf>());
        }
        let carpeta = self.plan.raiz.join(real);
        if norm(padre) == norm(&carpeta) {
            return; // ya está donde corresponde
        }
        let Some(destinos) = self.ocupados.reservar(&carpeta, g) else {
            for m in &g.miembros {
                self.omitir(&h.entradas[m.indice], Motivo::NombreOcupado);
            }
            return;
        };
        if cfg!(windows) && destinos.iter().any(|d| largo(d) > LARGO_MAXIMO) {
            for m in &g.miembros {
                self.omitir(&h.entradas[m.indice], Motivo::NombreLargo);
            }
            return;
        }
        let grupo = (g.miembros.len() > 1).then(|| {
            self.grupos += 1;
            self.grupos
        });
        for (i, (m, destino)) in g.miembros.iter().zip(destinos).enumerate() {
            let e = &h.entradas[m.indice];
            self.plan.movimientos.push(Movimiento {
                origen: e.ruta.clone(),
                destino,
                categoria: d.categoria.to_string(),
                huella: e.huella,
                razon: if i == 0 { d.razon } else { Razon::Acompana },
                fecha,
                grupo,
                es_carpeta: false,
            });
        }
    }

    /// Las carpetas sueltas van al final, enteras.
    fn juntar(&mut self, enteras: &[(PathBuf, String)]) {
        let carpeta = self
            .plan
            .raiz
            .join(self.con_nombre_real(Path::new(CARPETAS)));
        for (ruta, nombre) in enteras {
            let g = Grupo::suelto(Miembro {
                indice: 0,
                base: nombre.clone(),
                resto: String::new(),
            });
            let destino = self.ocupados.reservar(&carpeta, &g);
            let Some(destino) = destino.and_then(|v| v.into_iter().next()) else {
                continue;
            };
            self.plan.movimientos.push(Movimiento {
                origen: ruta.clone(),
                destino,
                categoria: CARPETAS.to_string(),
                huella: Huella::default(),
                razon: Razon::Carpeta,
                fecha: None,
                grupo: None,
                es_carpeta: true,
            });
        }
    }

    /// La misma subruta, con el nombre que ya tiene en el disco su primera carpeta.
    fn con_nombre_real(&self, sub: &Path) -> PathBuf {
        let Some(p) = primera(sub) else {
            return sub.to_path_buf();
        };
        let resto: PathBuf = sub.components().skip(1).collect();
        let real = PathBuf::from(self.primer_nivel.destino(&p));
        if resto.as_os_str().is_empty() {
            real
        } else {
            real.join(resto)
        }
    }

    fn omitir(&mut self, e: &Entrada, motivo: Motivo) {
        self.plan.omitidos.push(Omitido {
            ruta: e.ruta.clone(),
            motivo,
            es_carpeta: false,
        });
    }

    fn adonde(&self, e: &Entrada, d: &Decision) -> Adonde {
        if let Some(c) = &d.fijada {
            let todas = partes(c);
            // Lo que se elige a mano para un archivo va tal cual.
            let van = match d.razon {
                Razon::Regla => self.de_que.sin_repetir(&todas),
                _ => &todas,
            };
            return match van {
                [] => Adonde::Aca(Motivo::Regla),
                _ => Adonde::A(van.iter().collect(), None),
            };
        }
        let ya_esta = self.de_que.categorias.get(d.categoria);
        let nombre = if self.opciones.simples {
            categorias::simple(d.categoria)
        } else {
            d.categoria
        };
        if self.plan.modo == Modo::Tipo {
            return match ya_esta {
                Some(en) => Adonde::Aca(Motivo::YaEsta(en)),
                None => Adonde::A(PathBuf::from(nombre), None),
            };
        }
        let fecha = fecha_para_ordenar(
            &e.ruta,
            &e.nombre,
            d.categoria,
            e.mtime,
            self.opciones.fecha_real,
            !e.atributos.en_la_nube,
        );
        let sub = match (self.plan.modo, ya_esta) {
            (Modo::Fecha, _) => por_fecha(fecha, true),
            (_, Some(_)) => por_fecha(fecha, false),
            (_, None) => Path::new(nombre).join(por_fecha(fecha, false)),
        };
        Adonde::A(sub, fecha)
    }
}

/// `2024` o `2024/03-Marzo`.
fn por_fecha(fecha: Option<Fecha>, con_mes: bool) -> PathBuf {
    let Some(Fecha { dia, .. }) = fecha else {
        return PathBuf::from(SIN_FECHA);
    };
    let anio = PathBuf::from(format!("{:04}", dia.year()));
    if con_mes {
        anio.join(format!(
            "{:02}-{}",
            dia.month(),
            MESES[dia.month0() as usize]
        ))
    } else {
        anio
    }
}

/// Primera parte de una ruta relativa.
fn primera(p: &Path) -> Option<String> {
    p.components()
        .next()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
}

/// Los de los archivos que se podrían mover y, al final, los de los que se quedan.
fn nombres(h: &Hallazgo) -> Vec<&str> {
    let quietos = h.quietos.iter().map(|(n, _)| n.as_str());
    let entradas = h.entradas.iter().map(|e| e.nombre.as_str());
    entradas.chain(quietos).collect()
}

/// Largo de una ruta como lo cuenta Windows.
pub(crate) fn largo(p: &Path) -> usize {
    p.to_string_lossy().encode_utf16().count()
}

/// La ruta más larga que hay dentro de una carpeta (o la suya, si está vacía).
fn largo_adentro(d: &Path) -> usize {
    let mut pendientes = vec![d.to_path_buf()];
    let mut mayor = largo(d);
    while let Some(d) = pendientes.pop() {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            mayor = mayor.max(largo(&p));
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                pendientes.push(p);
            }
        }
        if mayor > LARGO_MAXIMO {
            break;
        }
    }
    mayor
}

/// Cuántos archivos de `Otros` tendrían hoy una carpeta mejor (por ejemplo, porque la
/// versión anterior no conocía su extensión).
pub fn mejorables(carpeta: impl AsRef<Path>, modo: Modo, opciones: &Opciones) -> Resultado<usize> {
    let raiz = validar_carpeta(carpeta.as_ref())?;
    let con = |reacomodar| Opciones {
        reacomodar,
        recursivo: false,
        ..opciones.clone()
    };
    let otros = norm(&raiz.join(OTROS));
    Ok(planificar(&raiz, modo, &con(Reacomodar::Otros))?
        .iter()
        .filter(|m| {
            m.origen
                .ancestors()
                .skip(1)
                .take_while(|a| *a != raiz)
                .any(|a| norm(a) == otros)
        })
        .count())
}

/// Qué se puede hacer con una subcarpeta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoSubcarpeta {
    /// Se puede elegir para ordenar lo que tiene adentro.
    Disponible,
    /// Es una de las que arma el programa.
    Destino,
    /// Conviene dejarla entera.
    Protegida(Motivo),
}

/// Una subcarpeta de la que se ordena, para elegir cuáles incluir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subcarpeta {
    /// Nombre.
    pub nombre: String,
    /// Qué se puede hacer con ella.
    pub estado: EstadoSubcarpeta,
    /// Archivos que tiene, contando los de más adentro (hasta un límite).
    pub archivos: usize,
}

/// Subcarpetas de primer nivel, en orden alfabético y sin las ocultas. Puede tardar en
/// carpetas grandes: conviene llamarla desde otro hilo. Si `seguir` devuelve `false`, corta
/// con [`Error::Cancelado`].
pub fn subcarpetas(
    carpeta: impl AsRef<Path>,
    modo: Modo,
    opciones: &Opciones,
    seguir: &dyn Fn() -> bool,
) -> Resultado<Vec<Subcarpeta>> {
    let raiz = validar_carpeta(carpeta.as_ref())?;
    let conocidos = lugares::como_sea_que_se_llegue();
    let de_que = DeQueEs::nueva(&raiz, &conocidos, opciones.simples);
    let destinos = Destinos::nuevos(modo, opciones, &de_que);
    let mut entradas: Vec<fs::DirEntry> = fs::read_dir(&raiz)?.flatten().collect();
    entradas.sort_by_cached_key(|e| casefold(&e.file_name().to_string_lossy()));
    let vecinos = Vecinos::nuevo(
        entradas
            .iter()
            .map(|e| e.file_name().to_string_lossy().into_owned()),
    );
    let mut salida = Vec::new();
    for e in &entradas {
        if !seguir() {
            return Err(Error::Cancelado);
        }
        let Some(nombre) = e.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if !e.file_type().is_ok_and(|t| t.is_dir()) || nombre.starts_with('.') {
            continue;
        }
        let atr = e.metadata().as_ref().map(atributos).unwrap_or_default();
        if atr.sistema || atr.oculto {
            continue;
        }
        let estado = if destinos.es(&nombre) {
            EstadoSubcarpeta::Destino
        } else {
            protegidos::motivo_rama(&e.path(), &nombre, &vecinos)
                .map_or(EstadoSubcarpeta::Disponible, EstadoSubcarpeta::Protegida)
        };
        salida.push(Subcarpeta {
            archivos: contar(&e.path(), seguir),
            nombre,
            estado,
        });
    }
    Ok(salida)
}

/// Archivos dentro de una carpeta, con un tope para no tardar.
fn contar(d: &Path, seguir: &dyn Fn() -> bool) -> usize {
    const TOPE: usize = 50_000;
    let mut pendientes = vec![d.to_path_buf()];
    let mut n = 0;
    while let Some(d) = pendientes.pop() {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => pendientes.push(e.path()),
                Ok(t) if t.is_file() => n += 1,
                _ => {}
            }
        }
        if n >= TOPE || !seguir() {
            break;
        }
    }
    n
}
