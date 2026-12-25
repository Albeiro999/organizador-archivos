//! Calcular qué se movería, sin tocar nada.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use organizador_sistema::archivos::{atributos, Atributos};

use super::nombres::Ocupados;
use super::{
    a_texto, norm, strerror, validar_carpeta, Entrada, Huella, Modo, Movimiento, Omitido, Opciones,
    Plan, Razon, Reacomodar, MESES,
};
use crate::categorias::{self, COPIAS, OTROS};
use crate::clasificar::{clasificar, Decision};
use crate::error::{Error, Resultado};
use crate::fechas::fecha_para_ordenar;
use crate::fnmatch::fnmatch;
use crate::grupos::{agrupar, Grupo, Miembro};
use crate::protegidos::{self, Motivo, Vecinos};
use crate::reglas::{self, Accion};
use crate::rutas::{EstiloRuta, RutaPura};
use crate::unicode::{casefold, es_digito_decimal};

/// Cada cuántos archivos se pregunta si hay que seguir.
const CADA_CUANTO: usize = 256;

/// Largo máximo de una ruta para que la abran los programas comunes de Windows.
pub(crate) const LARGO_MAXIMO: usize = 259;

/// Archivos de una misma carpeta.
struct Hallazgo {
    entradas: Vec<Entrada>,
    /// Lo que ya estaba en `Otros`: se mueve solo si ahora tiene una carpeta mejor.
    de_otros: bool,
}

struct Recolector<'a> {
    modo: Modo,
    opciones: &'a Opciones,
    seguir: &'a dyn Fn(usize) -> bool,
    vistos: usize,
    cancelado: bool,
    /// Nombres (en minúsculas) de las carpetas que arma el programa.
    destinos: HashSet<String>,
    no_tocar: HashSet<String>,
    /// Los ejecutables de este programa.
    propios: HashSet<String>,
    hallazgos: Vec<Hallazgo>,
    /// Orden en que se encontraron: (hallazgo, posición).
    orden: Vec<(usize, usize)>,
    ya_ordenadas: Vec<(String, PathBuf)>,
    omitidos: Vec<Omitido>,
    avisos: Vec<String>,
}

impl Recolector<'_> {
    fn excluido(&self, nombre: &str) -> bool {
        // Primero tal cual: en `foto [1].jpg` los corchetes son parte del nombre.
        self.opciones
            .excluir
            .iter()
            .any(|p| casefold(p) == casefold(nombre) || fnmatch(nombre, p))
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

    /// Recorre una carpeta. `nivel` 0 es la raíz.
    fn visitar(&mut self, directorio: &Path, nivel: usize, entrar: bool, de_otros: bool) {
        let Some(entradas) = self.leer(directorio) else {
            return;
        };
        let vecinos = Vecinos::nuevo(
            entradas
                .iter()
                .map(|e| e.file_name().to_string_lossy().into_owned()),
        );
        let mio = self.hallazgos.len();
        self.hallazgos.push(Hallazgo {
            entradas: Vec::new(),
            de_otros,
        });
        for e in entradas {
            if !self.seguir() {
                return;
            }
            let ruta = e.path();
            let Ok(tipo) = e.file_type() else { continue };
            if tipo.is_symlink() {
                continue;
            }
            // En Windows ya vienen con el listado: no hace falta otra consulta.
            let meta = e.metadata();
            let atr = meta.as_ref().map(atributos).unwrap_or_default();
            let Some(nombre) = e.file_name().to_str().map(str::to_string) else {
                self.omitir(ruta, Motivo::NombreRaro, tipo.is_dir());
                continue;
            };
            if atr.sistema {
                self.omitir(ruta, Motivo::DelSistema, tipo.is_dir());
                continue;
            }
            if (nombre.starts_with('.') || atr.oculto) && !self.opciones.incluir_ocultos {
                self.omitir(ruta, Motivo::Oculto, tipo.is_dir());
                continue;
            }
            if self.excluido(&nombre) {
                self.omitir(ruta, Motivo::Excluido, tipo.is_dir());
                continue;
            }
            if tipo.is_dir() {
                self.carpeta(ruta, &nombre, nivel, entrar, &vecinos);
                continue;
            }
            if !tipo.is_file() || self.no_tocar.contains(&norm(&ruta)) {
                continue;
            }
            if self.propios.contains(&norm(&ruta)) {
                self.omitir(ruta, Motivo::EstePrograma, false);
                continue;
            }
            let meta = match meta {
                Ok(m) => m,
                Err(e) => {
                    self.avisos.push(format!(
                        "No se pudo leer '{}': {}",
                        ruta.display(),
                        strerror(&e)
                    ));
                    continue;
                }
            };
            if let Some(m) = self.motivo(&nombre, meta.len(), atr, &vecinos) {
                self.omitir(ruta, m, false);
                continue;
            }
            self.orden.push((mio, self.hallazgos[mio].entradas.len()));
            self.hallazgos[mio].entradas.push(Entrada {
                huella: Huella::de(&meta),
                mtime: meta.modified().unwrap_or(UNIX_EPOCH),
                ruta,
                nombre,
                atributos: atr,
            });
        }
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

    fn carpeta(&mut self, ruta: PathBuf, nombre: &str, nivel: usize, entrar: bool, v: &Vecinos) {
        if nivel == 0 {
            let es_destino = self.destinos.contains(&casefold(nombre))
                || (self.modo == Modo::Fecha && es_anio(nombre));
            if es_destino || es_anio(nombre) {
                self.ya_ordenadas.push((nombre.to_string(), ruta.clone()));
            }
            if es_destino {
                return;
            }
        }
        if !entrar {
            return;
        }
        if nivel == 0 {
            let elegida = self
                .opciones
                .subcarpetas
                .as_ref()
                .is_none_or(|s| s.iter().any(|x| casefold(x) == casefold(nombre)));
            if !elegida {
                return;
            }
            if let Some(m) = protegidos::motivo_rama(&ruta, nombre, v) {
                self.omitir(ruta, m, true);
                return;
            }
        }
        self.visitar(&ruta, nivel + 1, true, false);
    }

    /// Agrega lo que ya está dentro de las carpetas que arma el programa, mirando solo
    /// los niveles que él mismo crea: `Categoría/`, `Categoría/AAAA/` y `AAAA/MM-Mes/`.
    fn reacomodar(&mut self) {
        let todo = match self.opciones.reacomodar {
            Reacomodar::Nada => return,
            Reacomodar::Otros => false,
            Reacomodar::Todo => true,
        };
        for (nombre, ruta) in std::mem::take(&mut self.ya_ordenadas) {
            let de_otros = casefold(&nombre) == casefold(OTROS);
            if casefold(&nombre) == casefold(COPIAS) || !(todo || de_otros) {
                continue;
            }
            let es_fecha = es_anio(&nombre);
            if !es_fecha {
                self.visitar(&ruta, 1, false, de_otros && !todo);
            }
            let Ok(sub) = fs::read_dir(&ruta) else {
                continue;
            };
            let mut sub: Vec<_> = sub.flatten().collect();
            sub.sort_by_key(|e| e.file_name());
            for s in sub {
                let n = s.file_name().to_string_lossy().into_owned();
                let propia = if es_fecha { es_mes(&n) } else { es_anio(&n) };
                if propia && s.file_type().is_ok_and(|t| t.is_dir()) {
                    self.visitar(&s.path(), 2, false, de_otros && !todo);
                }
            }
        }
    }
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
        .chain([COPIAS])
        .chain(propias)
        .map(casefold)
        .collect()
}

/// Los ejecutables de este programa, si está en una carpeta cualquiera (versión portátil).
pub(crate) fn propios() -> HashSet<String> {
    let Ok(yo) = std::env::current_exe() else {
        return HashSet::new();
    };
    let carpeta = yo.parent().unwrap_or(Path::new("")).to_path_buf();
    ["organizador", "ordenar"]
        .iter()
        .map(|n| carpeta.join(format!("{n}{}", std::env::consts::EXE_SUFFIX)))
        .chain([yo])
        .map(|p| norm(&super::validar::sin_prefijo_verbatim(p)))
        .collect()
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
    let mut r = Recolector {
        modo,
        opciones,
        seguir,
        vistos: 0,
        cancelado: false,
        destinos: nombres_de_destino(opciones),
        no_tocar: opciones.no_tocar.iter().map(|p| norm(p)).collect(),
        propios: propios(),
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
    plan.limpiar = opciones.recursivo || opciones.reacomodar != Reacomodar::Nada;
    plan.omitidos = std::mem::take(&mut r.omitidos);
    plan.avisos = std::mem::take(&mut r.avisos);
    Armador {
        opciones,
        ocupados: Ocupados::default(),
        grupos: 0,
        plan: &mut plan,
    }
    .armar(&r.hallazgos, &r.orden, &|n| seguir(r.vistos + n))?;
    Ok(plan)
}

/// Convierte lo encontrado en movimientos.
struct Armador<'a> {
    opciones: &'a Opciones,
    ocupados: Ocupados,
    grupos: u32,
    plan: &'a mut Plan,
}

impl Armador<'_> {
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

    /// Los acompañantes para los que la persona decidió algo aparte no siguen al resto.
    fn separar_decididos(&self, h: &Hallazgo, grupos: Vec<Grupo>) -> Vec<Grupo> {
        if self.opciones.reglas.is_empty() && self.opciones.elegidas.is_empty() {
            return grupos;
        }
        let mut salida = Vec::with_capacity(grupos.len());
        for g in grupos {
            let mut miembros = g.miembros.into_iter();
            let Some(primero) = miembros.next() else {
                continue;
            };
            let (aparte, juntos): (Vec<Miembro>, Vec<Miembro>) = miembros.partition(|m| {
                let e = &h.entradas[m.indice];
                self.opciones.elegidas.contains_key(&e.ruta)
                    || reglas::elegir(&self.opciones.reglas, &e.nombre).is_some()
            });
            salida.push(Grupo {
                miembros: std::iter::once(primero).chain(juntos).collect(),
                rigido: g.rigido,
            });
            salida.extend(aparte.into_iter().map(Grupo::suelto));
        }
        salida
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
        let Some(sub) = self.subruta(principal, &d) else {
            for m in &g.miembros {
                let ruta = h.entradas[m.indice].ruta.display();
                self.plan.avisos.push(format!(
                    "Se dejó '{ruta}' en su lugar: tiene una fecha imposible."
                ));
            }
            return;
        };
        let carpeta = self.plan.raiz.join(sub);
        let padre = principal.ruta.parent().unwrap_or(Path::new(""));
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
                grupo,
            });
        }
    }

    fn omitir(&mut self, e: &Entrada, motivo: Motivo) {
        self.plan.omitidos.push(Omitido {
            ruta: e.ruta.clone(),
            motivo,
            es_carpeta: false,
        });
    }

    /// Carpeta de destino, relativa a la raíz.
    fn subruta(&self, e: &Entrada, d: &Decision) -> Option<PathBuf> {
        if let Some(c) = &d.fijada {
            return Some(c.split(['/', '\\']).filter(|p| !p.is_empty()).collect());
        }
        let nombre = if self.opciones.simples {
            categorias::simple(d.categoria)
        } else {
            d.categoria
        };
        if self.plan.modo == Modo::Tipo {
            return Some(PathBuf::from(nombre));
        }
        let (anio, mes, _) = fecha_para_ordenar(
            &e.ruta,
            &e.nombre,
            d.categoria,
            e.mtime,
            self.opciones.fecha_real,
            !e.atributos.en_la_nube,
        )?;
        Some(if self.plan.modo == Modo::Fecha {
            Path::new(&format!("{anio:04}"))
                .join(format!("{mes:02}-{}", MESES.get(mes as usize - 1)?))
        } else {
            Path::new(nombre).join(format!("{anio:04}"))
        })
    }
}

fn nombres(h: &Hallazgo) -> Vec<&str> {
    h.entradas.iter().map(|e| e.nombre.as_str()).collect()
}

/// Largo de una ruta como lo cuenta Windows.
pub(crate) fn largo(p: &Path) -> usize {
    p.to_string_lossy().encode_utf16().count()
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
    opciones: &Opciones,
    seguir: &dyn Fn() -> bool,
) -> Resultado<Vec<Subcarpeta>> {
    let raiz = validar_carpeta(carpeta.as_ref())?;
    let destinos = nombres_de_destino(opciones);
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
        let estado = if destinos.contains(&casefold(&nombre)) {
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
