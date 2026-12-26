//! Archivos repetidos: encontrar los que son idénticos por dentro y apartar los que sobran.
//!
//! Comparar todo contra todo sería lento, así que se va descartando: dos archivos de distinto
//! tamaño no pueden ser iguales; entre los del mismo tamaño se miran las puntas; y solo los
//! que también coinciden ahí se leen enteros.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::hash::Hash;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use blake3::Hasher;
use organizador_sistema::archivos::{atributos, identidad, Identidad};

use crate::categorias::{categoria_de, separar_extension, COPIAS};
use crate::error::{Error, Resultado};
use crate::grupos::{Grupo, Miembro};
use crate::historial::{listar, TipoOperacion};
use crate::lugares;
use crate::nucleo::{
    a_texto, es_anio, es_mes, excluye, largo, nombres_de_destino, norm, propios, raiz_disponible,
    resolver, sigue_igual, validar_carpeta, Huella, Modo, Movimiento, Ocupados, Omitido, Opciones,
    Plan, Razon, LARGO_MAXIMO,
};
use crate::protegidos::{self, Motivo, Vecinos};
use crate::reglas::{self, sin_tildes, Accion, Regla};
use crate::textos::{clase_de, ClaseFallo, Problema};
use crate::unicode::casefold;

/// Cuánto se lee de cada punta para descartar rápido.
const PUNTA: u64 = 64 * 1024;

/// De a cuánto se lee el resto. Entre un bloque y otro se puede cortar.
const BLOQUE: usize = 256 * 1024;

/// Cada cuántos archivos de una misma carpeta se avisa y se pregunta si hay que seguir.
const CADA_CUANTO: usize = 256;

/// Uno de los archivos iguales.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copia {
    /// Ruta completa.
    pub ruta: PathBuf,
    /// Tamaño y fecha.
    pub huella: Huella,
}

/// Dos o más archivos con el mismo contenido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repetido {
    /// Los archivos: el que conviene conservar primero.
    pub copias: Vec<Copia>,
    /// Por qué conviene ese.
    pub ventaja: Ventaja,
    /// Tamaño de cada uno.
    pub tamano: u64,
    /// Categoría, para mostrar su color y su ícono.
    pub categoria: &'static str,
}

impl Repetido {
    /// Bytes que ocupan los que sobran.
    pub fn sobrante(&self) -> u64 {
        self.tamano * (self.copias.len() as u64).saturating_sub(1)
    }
}

/// Por qué conviene conservar un archivo y no otro igual: lo primero que lo distingue de alguno.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Ventaja {
    /// La persona pidió que no se mueva nunca.
    NoSeMueve,
    /// Está en una carpeta que hizo la persona.
    CarpetaPropia,
    /// No está en Descargas ni en el Escritorio.
    FueraDePaso,
    /// Está en una de las carpetas que arma el programa.
    Guardado,
    /// No tiene nombre de copia, como `foto (1).jpg`, ni está en una carpeta que lo tenga.
    Original,
    /// Es más viejo que todos los demás.
    MasViejo,
    /// Da lo mismo cualquiera.
    #[default]
    Ninguna,
}

/// Resultado de [`buscar`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hallazgos {
    /// Los repetidos, primero los que más espacio liberan.
    pub grupos: Vec<Repetido>,
    /// Cuántos archivos se revisaron.
    pub revisados: usize,
    /// Los que no se pudieron leer. Si no se pudo abrir una carpeta, está ella y no lo que
    /// tiene adentro.
    pub sin_leer: Vec<(PathBuf, ClaseFallo)>,
    /// Los que se saltearon porque están solo en la nube: leerlos los descargaría.
    pub en_la_nube: usize,
    /// Carpetas en las que no se buscó porque son una unidad (un programa, un proyecto, una
    /// página guardada): ahí los repetidos suelen hacer falta. Se puede buscar en una
    /// eligiéndola aparte.
    pub omitidas: Vec<Omitido>,
}

/// Avance de la búsqueda.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Avance {
    /// Archivos vistos al recorrer las carpetas.
    pub vistos: usize,
    /// Bytes ya comparados. Los de un archivo descartado cuentan todos juntos, aunque no
    /// haya hecho falta leerlos.
    pub leidos: u64,
    /// Bytes que hay que comparar; 0 mientras se recorren las carpetas.
    pub total: u64,
}

/// Con qué se elige cuál de las copias se queda.
#[derive(Debug, Clone, Default)]
pub struct Criterio {
    /// Carpetas de paso: entre dos copias, la que está ahí es la que se propone apartar.
    pub de_paso: Vec<PathBuf>,
    /// Lo que no se mueve nunca en cada carpeta, como en [`Opciones::excluir`]. No se propone
    /// apartarlo.
    pub no_mover: Vec<(PathBuf, Vec<String>)>,
    /// Las reglas de la persona. Las que dicen que algo no se mueve valen también acá.
    pub reglas: Vec<Regla>,
}

impl Criterio {
    /// El de siempre: Descargas y el Escritorio son de paso.
    pub fn nuevo() -> Criterio {
        let conocidas = lugares::como_sea_que_se_llegue().into_iter();
        Criterio {
            de_paso: conocidas
                .filter(|l| matches!(l.nombre, "Descargas" | "Escritorio"))
                .map(|l| l.ruta)
                .collect(),
            ..Criterio::default()
        }
    }
}

/// Busca repetidos en `raices` y sus subcarpetas. No abre proyectos, programas, archivos
/// ocultos ni los que están solo en la nube, y no cuenta los vacíos. Si `detener` devuelve
/// `true`, corta con [`crate::Error::Cancelado`], incluso en medio de un archivo.
///
/// Una raíz que no se puede abrir no impide buscar en las demás: queda en
/// [`Hallazgos::sin_leer`]. Si no se puede abrir ninguna, devuelve el error.
pub fn buscar(
    raices: &[PathBuf],
    avance: &mut dyn FnMut(Avance),
    detener: &dyn Fn() -> bool,
) -> Resultado<Hallazgos> {
    buscar_con(raices, &Criterio::nuevo(), avance, detener)
}

/// Como [`buscar`], diciendo con qué se elige la que se queda.
pub fn buscar_con(
    raices: &[PathBuf],
    criterio: &Criterio,
    avance: &mut dyn FnMut(Avance),
    detener: &dyn Fn() -> bool,
) -> Resultado<Hallazgos> {
    let clave = |r: &Path| PathBuf::from(norm(r));
    let mut b = Busqueda {
        de_paso: criterio.de_paso.iter().map(|r| clave(r)).collect(),
        // Lo que se encuentra tiene la ruta de verdad, y a la carpeta se pudo llegar por un enlace.
        no_mover: criterio
            .no_mover
            .iter()
            .filter(|(_, p)| !p.is_empty())
            .map(|(r, p)| (clave(&resolver(r)), p.as_slice()))
            .collect(),
        reglas: &criterio.reglas,
        avisar: avance,
        detener,
        avance: Avance::default(),
        raices: Vec::new(),
        vistas: HashSet::new(),
        de_destino: nombres_de_destino(&Opciones::default()),
        propios: propios(),
        carpetas: Vec::new(),
        ramas: Vec::new(),
        archivos: Vec::new(),
        bloque: vec![0; BLOQUE],
        hallazgos: Hallazgos::default(),
    };
    b.elegir_raices(raices)?;
    for n in 0..b.raices.len() {
        b.recorrer(n)?;
    }
    b.descartar_protegidas();
    let grupos = b.comparar()?;
    b.terminar(grupos)
}

/// Una carpeta de las que eligió la persona.
struct Raiz {
    ruta: PathBuf,
    /// Está dentro de otra de las elegidas.
    interior: bool,
    /// `false` si se desconectó mientras se buscaba.
    responde: bool,
}

/// Qué es una carpeta para el programa. En las que arma él hay de todo un poco: que tengan
/// un `package.json` suelto no las convierte en un proyecto.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lugar {
    Raiz,
    /// `Imágenes/`
    Categoria,
    /// `2024/`
    Anio,
    /// `Imágenes/2024/`, `2024/03-Marzo/`
    Ultima,
    Comun,
}

/// Una carpeta recorrida.
struct Carpeta {
    ruta: PathBuf,
    raiz: usize,
    rama: Option<usize>,
    /// Qué tan guardado está lo que tiene adentro.
    guardado: Guardado,
    /// Está en Descargas o en el Escritorio.
    de_paso: bool,
    /// Ella, o la que la contiene, tiene nombre de copia: `Fotos - copia`.
    es_copia: bool,
}

/// Qué tan en su lugar está un archivo, de mejor a peor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Guardado {
    /// En una carpeta que hizo la persona: lo puso ahí a propósito.
    PorLaPersona,
    /// En una de las que arma el programa, donde se guarda todo lo de un tipo.
    PorTipo,
    /// En ninguna todavía.
    Suelto,
}

/// Una carpeta de primer nivel con todo lo que contiene. Si en cualquier parte aparece un
/// programa o un proyecto se deja entera, igual que al ordenar.
struct Rama {
    ruta: PathBuf,
    motivo: Option<Motivo>,
}

struct Archivo {
    carpeta: usize,
    nombre: String,
    huella: Huella,
    identidad: Option<Identidad>,
}

struct Pendiente {
    ruta: PathBuf,
    lugar: Lugar,
    rama: Option<usize>,
    es_copia: bool,
}

struct Busqueda<'a> {
    avisar: &'a mut dyn FnMut(Avance),
    detener: &'a dyn Fn() -> bool,
    avance: Avance,
    raices: Vec<Raiz>,
    /// Carpetas ya recorridas: si dos raíces se superponen, cada una se mira una vez.
    vistas: HashSet<PathBuf>,
    /// Nombres (en minúsculas) de las carpetas que arma el programa.
    de_destino: HashSet<String>,
    /// Los ejecutables de este programa y su carpeta de datos.
    propios: HashSet<String>,
    /// Descargas y el Escritorio, para comparar.
    de_paso: Vec<PathBuf>,
    /// Lo que no se mueve nunca en cada carpeta.
    no_mover: Vec<(PathBuf, &'a [String])>,
    reglas: &'a [Regla],
    carpetas: Vec<Carpeta>,
    ramas: Vec<Rama>,
    archivos: Vec<Archivo>,
    bloque: Vec<u8>,
    hallazgos: Hallazgos,
}

impl Busqueda<'_> {
    fn seguir(&mut self) -> Resultado<()> {
        (self.avisar)(self.avance);
        if (self.detener)() {
            return Err(Error::Cancelado);
        }
        Ok(())
    }

    // ---------------------------------------------------------- recorrer

    fn elegir_raices(&mut self, raices: &[PathBuf]) -> Resultado<()> {
        let mut primero: Option<Error> = None;
        let mut rutas: Vec<PathBuf> = Vec::new();
        for r in raices {
            if !raiz_disponible(r) {
                let sin_leer = &mut self.hallazgos.sin_leer;
                sin_leer.push((r.clone(), ClaseFallo::Desconectado));
                primero.get_or_insert(Error::NoDisponible(a_texto(r)));
                continue;
            }
            let ruta = validar_carpeta(r)?;
            if let Some(motivo) = protegidos::motivo_raiz(&ruta) {
                primero.get_or_insert(Error::CarpetaInvalida(format!(
                    "'{}' parece un proyecto: ahí los archivos repetidos suelen hacer falta.",
                    ruta.display()
                )));
                self.omitir(ruta, motivo);
            } else if !rutas.contains(&ruta) {
                rutas.push(ruta);
            }
        }
        if rutas.is_empty() {
            return primero.map_or(Ok(()), Err);
        }
        // Las de más adentro primero: si la persona eligió una puntual, cuenta aunque esté
        // dentro de algo que desde la otra se saltearía.
        rutas.sort_by_key(|r| Reverse(r.components().count()));
        self.raices = rutas
            .iter()
            .map(|r| Raiz {
                interior: rutas.iter().any(|o| o != r && r.starts_with(o)),
                ruta: r.clone(),
                responde: true,
            })
            .collect();
        Ok(())
    }

    fn omitir(&mut self, ruta: PathBuf, motivo: Motivo) {
        self.hallazgos.omitidas.push(Omitido {
            ruta,
            motivo,
            es_carpeta: true,
        });
    }

    fn recorrer(&mut self, raiz: usize) -> Resultado<()> {
        let mut pendientes = vec![Pendiente {
            ruta: self.raices[raiz].ruta.clone(),
            lugar: Lugar::Raiz,
            rama: None,
            es_copia: false,
        }];
        while let Some(p) = pendientes.pop() {
            self.seguir()?;
            let protegida = p.rama.is_some_and(|r| self.ramas[r].motivo.is_some());
            if !self.raices[raiz].responde || protegida || !self.vistas.insert(p.ruta.clone()) {
                continue;
            }
            match fs::read_dir(&p.ruta).and_then(|it| it.collect::<io::Result<Vec<_>>>()) {
                Ok(entradas) => self.visitar(raiz, p, entradas, &mut pendientes)?,
                Err(e) => self.no_se_pudo(raiz, p.ruta, &e),
            }
        }
        Ok(())
    }

    fn visitar(
        &mut self,
        raiz: usize,
        p: Pendiente,
        entradas: Vec<fs::DirEntry>,
        pendientes: &mut Vec<Pendiente>,
    ) -> Resultado<()> {
        let nombres: Vec<String> = entradas
            .iter()
            .map(|e| casefold(&e.file_name().to_string_lossy()))
            .collect();
        let es_carpeta = |e: &fs::DirEntry| e.file_type().is_ok_and(|t| t.is_dir());
        let (carpetas, archivos): (Vec<_>, Vec<_>) = nombres
            .iter()
            .map(String::as_str)
            .zip(&entradas)
            .partition(|(_, e)| es_carpeta(e));
        let nombre = p.ruta.file_name().unwrap_or_default().to_string_lossy();
        let suyo = protegidos::motivo_de_nivel(
            &nombre,
            carpetas.into_iter().map(|(n, _)| n),
            archivos.into_iter().map(|(n, _)| n),
        );
        if let Some(m) = suyo.and_then(|m| motivo_para_no_entrar(p.lugar, m)) {
            match p.rama {
                Some(r) => self.ramas[r].motivo = Some(m),
                None => self.omitir(p.ruta, m),
            }
            return Ok(());
        }
        let vecinos = Vecinos::nuevo(&nombres);
        let carpeta = self.carpetas.len();
        for (n, e) in entradas.iter().enumerate() {
            if n % CADA_CUANTO == CADA_CUANTO - 1 {
                self.seguir()?;
            }
            // Sin un nombre que se pueda anotar no se podría deshacer.
            let (Ok(tipo), Ok(nombre)) = (e.file_type(), e.file_name().into_string()) else {
                continue;
            };
            if tipo.is_symlink() || (cfg!(windows) && protegidos::confunde_a_windows(&nombre)) {
                continue;
            }
            // En Windows ya vienen con el listado: no hace falta otra consulta.
            let meta = e.metadata();
            let atr = meta.as_ref().map(atributos).unwrap_or_default();
            if nombre.starts_with('.') || atr.oculto || atr.sistema {
                continue;
            }
            if tipo.is_dir() {
                pendientes.extend(self.subcarpeta(e.path(), &nombre, &p, &vecinos));
                continue;
            }
            if !tipo.is_file() {
                continue;
            }
            self.avance.vistos += 1;
            let meta = match meta {
                Ok(m) => m,
                Err(e) => {
                    self.no_se_pudo(raiz, p.ruta.join(&nombre), &e);
                    continue;
                }
            };
            let se_queda = protegidos::motivo_archivo(&nombre, meta.len(), atr, &vecinos).is_some()
                || protegidos::es_pagina_con_carpeta(&nombre, &vecinos)
                || self.propios.contains(&norm(&p.ruta.join(&nombre)));
            if se_queda || meta.len() == 0 {
                continue;
            }
            if atr.en_la_nube {
                self.hallazgos.en_la_nube += 1;
                continue;
            }
            self.archivos.push(Archivo {
                carpeta,
                nombre,
                huella: Huella::de(&meta),
                identidad: None,
            });
        }
        let clave = PathBuf::from(norm(&p.ruta));
        self.carpetas.push(Carpeta {
            raiz,
            rama: p.rama,
            guardado: match p.lugar {
                Lugar::Raiz if !self.raices[raiz].interior => Guardado::Suelto,
                Lugar::Raiz | Lugar::Comun => Guardado::PorLaPersona,
                Lugar::Categoria | Lugar::Anio | Lugar::Ultima => Guardado::PorTipo,
            },
            de_paso: self.de_paso.iter().any(|d| clave.starts_with(d)),
            es_copia: p.es_copia,
            ruta: p.ruta,
        });
        Ok(())
    }

    /// Si corresponde entrar en una subcarpeta de `madre`, lo que hace falta para hacerlo.
    fn subcarpeta(
        &mut self,
        ruta: PathBuf,
        nombre: &str,
        madre: &Pendiente,
        vecinos: &Vecinos,
    ) -> Option<Pendiente> {
        let bajo = casefold(nombre);
        // Lo que ya se apartó está repetido a propósito.
        if bajo == casefold(COPIAS) || self.propios.contains(&norm(&ruta)) {
            return None;
        }
        if let Some(m) = protegidos::motivo_por_nombre(nombre, vecinos) {
            self.omitir(ruta, m);
            return None;
        }
        let lugar = match madre.lugar {
            Lugar::Raiz if self.de_destino.contains(&bajo) => Lugar::Categoria,
            Lugar::Raiz if es_anio(nombre) => Lugar::Anio,
            Lugar::Categoria if es_anio(nombre) => Lugar::Ultima,
            Lugar::Anio if es_mes(nombre) => Lugar::Ultima,
            _ => Lugar::Comun,
        };
        let rama = madre.rama.or_else(|| {
            (lugar == Lugar::Comun).then(|| {
                self.ramas.push(Rama {
                    ruta: ruta.clone(),
                    motivo: None,
                });
                self.ramas.len() - 1
            })
        });
        Some(Pendiente {
            ruta,
            lugar,
            rama,
            es_copia: madre.es_copia || parece_copia(nombre),
        })
    }

    /// Saca lo que se juntó de una rama antes de descubrir que tenía un programa adentro.
    fn descartar_protegidas(&mut self) {
        let (carpetas, ramas) = (&self.carpetas, &self.ramas);
        self.archivos.retain(|a| {
            carpetas[a.carpeta]
                .rama
                .is_none_or(|r| ramas[r].motivo.is_none())
        });
        for r in std::mem::take(&mut self.ramas) {
            if let Some(m) = r.motivo {
                self.omitir(r.ruta, m);
            }
        }
        self.hallazgos.revisados = self.archivos.len();
    }

    // ---------------------------------------------------------- comparar

    /// Grupos de archivos idénticos (por su posición en `archivos`).
    fn comparar(&mut self) -> Resultado<Vec<Vec<usize>>> {
        let mut cuantos: HashMap<u64, usize> = HashMap::new();
        for a in &self.archivos {
            *cuantos.entry(a.huella.tamano).or_default() += 1;
        }
        // En el orden en que se recorrieron las carpetas: en un disco mecánico se nota.
        let candidatos: Vec<usize> = (0..self.archivos.len())
            .filter(|&i| cuantos[&self.tamano(i)] > 1)
            .collect();
        self.avance.total = candidatos.iter().map(|&i| self.tamano(i)).sum();
        self.seguir()?;

        let mut claves = Vec::with_capacity(candidatos.len());
        for i in candidatos {
            let tamano = self.tamano(i);
            if let Some(h) = self.intentar(i, tamano, Self::puntas)? {
                claves.push(((tamano, h), i));
            }
        }
        let mut falta: u64 = claves.iter().map(|&(_, i)| self.medio(i)).sum();
        let dudosos: Vec<Vec<usize>> = juntar(claves)
            .into_iter()
            .map(|g| self.distintos(g))
            .filter(|g| g.len() > 1)
            .collect();
        falta -= dudosos
            .iter()
            .flatten()
            .map(|&i| self.medio(i))
            .sum::<u64>();
        self.avance.leidos += falta; // los que no hace falta leer enteros
        self.seguir()?;

        let mut iguales = Vec::new();
        for g in dudosos {
            let medio = self.medio(g[0]);
            if medio == 0 {
                iguales.push(g); // las puntas eran el archivo completo
                continue;
            }
            let mut claves = Vec::with_capacity(g.len());
            for (n, &i) in g.iter().enumerate() {
                if claves.is_empty() && n + 1 == g.len() {
                    self.avance.leidos += medio; // quedó uno solo: no hay con qué compararlo
                } else if let Some(h) = self.intentar(i, medio, Self::resto)? {
                    claves.push((h, i));
                }
            }
            iguales.extend(juntar(claves));
        }
        self.seguir()?;
        Ok(iguales)
    }

    fn tamano(&self, i: usize) -> u64 {
        self.archivos[i].huella.tamano
    }

    /// Bytes que quedan sin leer entre las dos puntas.
    fn medio(&self, i: usize) -> u64 {
        self.tamano(i).saturating_sub(2 * PUNTA)
    }

    fn ruta(&self, i: usize) -> PathBuf {
        let a = &self.archivos[i];
        self.carpetas[a.carpeta].ruta.join(&a.nombre)
    }

    /// Saca los que son el mismo archivo con otro nombre: apartar uno no liberaría nada y, si
    /// después se borra el otro, no quedaría ninguno.
    fn distintos(&self, mut grupo: Vec<usize>) -> Vec<usize> {
        grupo.sort_by_cached_key(|&i| self.preferencia(i));
        let mut vistos = HashSet::new();
        grupo.retain(|&i| self.archivos[i].identidad.is_none_or(|x| vistos.insert(x)));
        grupo
    }

    /// Lee algo de un archivo. `cuanto` son los bytes que avanza la barra, se pueda o no.
    fn intentar(
        &mut self,
        i: usize,
        cuanto: u64,
        leer: fn(&mut Self, usize) -> Resultado<blake3::Hash>,
    ) -> Resultado<Option<blake3::Hash>> {
        let despues = self.avance.leidos + cuanto;
        let raiz = self.carpetas[self.archivos[i].carpeta].raiz;
        // Con la red caída, probar uno por uno tardaría una eternidad.
        if self.raices[raiz].responde {
            match leer(self, i) {
                Ok(h) => return Ok(Some(h)),
                Err(Error::Io(e)) => self.no_se_pudo(raiz, self.ruta(i), &e),
                Err(e) => return Err(e),
            }
        }
        self.avance.leidos = despues;
        Ok(None)
    }

    /// Anota que algo no se pudo leer, salvo que ya no esté.
    fn no_se_pudo(&mut self, raiz: usize, ruta: PathBuf, e: &io::Error) {
        let r = &mut self.raices[raiz];
        if !raiz_disponible(&r.ruta) {
            if std::mem::take(&mut r.responde) {
                let raiz = r.ruta.clone();
                let sin_leer = &mut self.hallazgos.sin_leer;
                sin_leer.push((raiz, ClaseFallo::Desconectado));
            }
            return;
        }
        let clase = clase_de(e);
        if clase != ClaseFallo::NoEsta {
            self.hallazgos.sin_leer.push((ruta, clase));
        }
    }

    fn abrir(&mut self, i: usize) -> Resultado<File> {
        let f = File::open(self.ruta(i))?;
        let h = Huella::de(&f.metadata()?);
        let vista = &mut self.archivos[i].huella;
        if h.tamano != vista.tamano {
            return Err(cambio());
        }
        // En Windows el listado de la carpeta puede traer una fecha atrasada: vale esta.
        vista.mtime_ms = h.mtime_ms;
        Ok(f)
    }

    /// Huella de los primeros y los últimos 64 KB, o de todo si entra ahí.
    fn puntas(&mut self, i: usize) -> Resultado<blake3::Hash> {
        let mut f = self.abrir(i)?;
        self.archivos[i].identidad = identidad(&f).unwrap_or_default();
        let tamano = self.tamano(i);
        let mut h = Hasher::new();
        if self.medio(i) == 0 {
            self.leer(&mut f, tamano, &mut h)?;
        } else {
            self.leer(&mut f, PUNTA, &mut h)?;
            f.seek(SeekFrom::Start(tamano - PUNTA))?;
            self.leer(&mut f, PUNTA, &mut h)?;
        }
        self.sin_cambios(&f, i)?;
        Ok(h.finalize())
    }

    /// Huella de lo que hay entre las puntas.
    fn resto(&mut self, i: usize) -> Resultado<blake3::Hash> {
        let antes = self.archivos[i].huella;
        let mut f = self.abrir(i)?;
        if self.archivos[i].huella != antes {
            return Err(cambio());
        }
        f.seek(SeekFrom::Start(PUNTA))?;
        let mut h = Hasher::new();
        self.leer(&mut f, self.medio(i), &mut h)?;
        self.sin_cambios(&f, i)?;
        Ok(h.finalize())
    }

    /// Suma a `h` los próximos `cuanto` bytes, sin pasarse aunque el archivo esté creciendo.
    fn leer(&mut self, f: &mut File, cuanto: u64, h: &mut Hasher) -> Resultado<()> {
        let mut falta = cuanto;
        while falta > 0 {
            let tope = falta.min(BLOQUE as u64) as usize;
            let n = match f.read(&mut self.bloque[..tope]) {
                Ok(0) => return Err(cambio()),
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.into()),
            };
            h.update(&self.bloque[..n]);
            falta -= n as u64;
            self.avance.leidos += n as u64;
            self.seguir()?;
        }
        Ok(())
    }

    fn sin_cambios(&self, f: &File, i: usize) -> Resultado<()> {
        if Huella::de(&f.metadata()?) != self.archivos[i].huella {
            return Err(cambio());
        }
        Ok(())
    }

    // ---------------------------------------------------------- mostrar

    fn terminar(mut self, grupos: Vec<Vec<usize>>) -> Resultado<Hallazgos> {
        if let Some(r) = self.raices.first() {
            if self.raices.iter().all(|r| !r.responde) {
                return Err(Error::NoDisponible(a_texto(&r.ruta)));
            }
        }
        for mut g in grupos {
            g.sort_by_cached_key(|&i| self.preferencia(i));
            let categoria = categoria_de(&self.archivos[g[0]].nombre);
            // Con archivos grandes pasó un rato: que no aparezcan los que ya no están.
            g.retain(|&i| sigue_igual(&self.ruta(i), &self.archivos[i].huella));
            // Los que no se mueven nunca están primeros. Con el primero alcanza para conservar, y
            // apartar los demás no se propone.
            let quietos = g.iter().take_while(|&&i| self.no_se_mueve(i)).count();
            if quietos > 1 {
                g.drain(1..quietos);
            }
            if g.len() > 1 {
                let copia = |&i: &usize| Copia {
                    ruta: self.ruta(i),
                    huella: self.archivos[i].huella,
                };
                self.hallazgos.grupos.push(Repetido {
                    tamano: self.archivos[g[0]].huella.tamano,
                    copias: g.iter().map(copia).collect(),
                    ventaja: self.ventaja(&g),
                    categoria,
                });
            }
        }
        let mut h = self.hallazgos;
        h.grupos.sort_by(|a, b| {
            (b.sobrante(), &a.copias[0].ruta).cmp(&(a.sobrante(), &b.copias[0].ruta))
        });
        h.sin_leer.sort();
        h.omitidas.sort_by(|a, b| a.ruta.cmp(&b.ruta));
        Ok(h)
    }

    /// Si un archivo no se mueve nunca: lo pide una regla o una de las carpetas en las que está.
    /// Una carpeta que no se mueve se deja entera, igual que al ordenar.
    fn no_se_mueve(&self, i: usize) -> bool {
        let regla = reglas::elegir(self.reglas, &self.archivos[i].nombre);
        if regla.is_some_and(|r| r.accion == Accion::NoMover) {
            return true;
        }
        let ruta = PathBuf::from(norm(&self.ruta(i)));
        self.no_mover.iter().any(|(carpeta, patrones)| {
            let adentro = ruta.strip_prefix(carpeta).unwrap_or(Path::new(""));
            adentro
                .iter()
                .any(|n| patrones.iter().any(|p| excluye(p, &n.to_string_lossy())))
        })
    }

    /// Orden para elegir cuál se conserva: primero lo que no se mueve nunca y lo que la persona
    /// guardó en una carpeta suya; después, lo que no está en Descargas ni en el Escritorio; y a
    /// igualdad, el de nombre original y el más viejo.
    fn preferencia(&self, i: usize) -> impl Ord {
        let a = &self.archivos[i];
        let (ajena, de_paso, guardado, es_copia) = self.donde_esta(i);
        (
            !self.no_se_mueve(i),
            ajena,
            de_paso,
            guardado,
            es_copia,
            a.huella.mtime_ms,
            a.nombre.len(),
            self.ruta(i),
        )
    }

    /// Los primeros criterios de [`Self::preferencia`], en orden.
    fn donde_esta(&self, i: usize) -> (bool, bool, Guardado, bool) {
        let a = &self.archivos[i];
        let c = &self.carpetas[a.carpeta];
        (
            c.guardado != Guardado::PorLaPersona,
            c.de_paso,
            c.guardado,
            c.es_copia || parece_copia(&a.nombre),
        )
    }

    /// Qué tiene el primero de un grupo, ya en orden, que a alguno de los otros le falta.
    fn ventaja(&self, g: &[usize]) -> Ventaja {
        let primero = self.donde_esta(g[0]);
        let otros: Vec<_> = g[1..].iter().map(|&i| self.donde_esta(i)).collect();
        let fecha = |i: usize| self.archivos[i].huella.mtime_ms;
        if self.no_se_mueve(g[0]) {
            Ventaja::NoSeMueve
        } else if otros.iter().any(|o| o.0 != primero.0) {
            Ventaja::CarpetaPropia
        } else if otros.iter().any(|o| o.1 != primero.1) {
            Ventaja::FueraDePaso
        } else if otros.iter().any(|o| o.2 != primero.2) {
            Ventaja::Guardado
        } else if otros.iter().any(|o| o.3 != primero.3) {
            Ventaja::Original
        } else if g[1..].iter().all(|&i| fecha(i) > fecha(g[0])) {
            Ventaja::MasViejo
        } else {
            Ventaja::Ninguna
        }
    }
}

fn cambio() -> Error {
    Error::Io(Problema(ClaseFallo::Cambio).into())
}

/// Si por lo que tiene directamente adentro hay que dejar entera una carpeta.
fn motivo_para_no_entrar(lugar: Lugar, parece: Motivo) -> Option<Motivo> {
    match (lugar, parece) {
        // En Descargas es normal tener un `.exe` y un `.dll` sueltos.
        (Lugar::Raiz, _) => None,
        (Lugar::Comun, m) => Some(m),
        (_, Motivo::Proyecto) => None,
        (_, m) => Some(m),
    }
}

/// Junta los que tienen la misma clave, en el orden en que aparecen, y descarta los que
/// quedan solos.
fn juntar<K: Hash + Eq>(claves: Vec<(K, usize)>) -> Vec<Vec<usize>> {
    let mut lugar: HashMap<K, usize> = HashMap::new();
    let mut grupos: Vec<Vec<usize>> = Vec::new();
    for (k, i) in claves {
        let g = *lugar.entry(k).or_insert(grupos.len());
        if g == grupos.len() {
            grupos.push(Vec::new());
        }
        grupos[g].push(i);
    }
    grupos.retain(|g| g.len() > 1);
    grupos
}

/// Si el nombre es de los que ponen solos los navegadores y el Explorador al repetir un
/// archivo: `a (1).pdf`, `a - copia.pdf`, `Copia de a.pdf`, `a - Copy (2).pdf`.
fn parece_copia(nombre: &str) -> bool {
    let base = sin_tildes(separar_extension(nombre).0);
    if sin_numero(&base).is_some() || sin_numero(nombre).is_some() {
        return true;
    }
    if base.starts_with("copia de ") || base.starts_with("copy of ") {
        return true;
    }
    // La última palabra, sin contar un número suelto: `a copia 2`.
    let mut palabras = base
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .rev()
        .skip_while(|p| p.bytes().all(|b| b.is_ascii_digit()));
    matches!(palabras.next(), Some("copia" | "copy")) && palabras.next().is_some()
}

/// Lo que hay antes de un ` (1)` final. `(2024)` no cuenta: es parte del nombre.
fn sin_numero(nombre: &str) -> Option<&str> {
    let (antes, n) = nombre.trim_end().strip_suffix(')')?.rsplit_once('(')?;
    let es = (1..=3).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
    (es && !antes.trim().is_empty()).then_some(antes)
}

/// Un plan por raíz que aparta a `Copias para revisar` los archivos de `sobran`. Se aplican
/// con [`crate::controlador::aplicar_planes`] y se deshacen como cualquier operación.
///
/// `grupos` son los de [`Hallazgos::grupos`]. **Nunca se aparta la última copia**: tiene que
/// haber en el mismo grupo otra que no esté en `sobran` y que siga en su lugar sin cambios.
/// Si no, el grupo se saltea y queda dicho en [`Plan::avisos`]. Se comprueba de nuevo justo
/// antes de mover cada archivo.
pub fn planes(raices: &[PathBuf], grupos: &[Repetido], sobran: &[&Copia]) -> Resultado<Vec<Plan>> {
    let mut planes: Vec<Plan> = Vec::new();
    for r in raices.iter().filter(|r| raiz_disponible(r)) {
        let ruta = validar_carpeta(r)?;
        if planes.iter().all(|p| p.raiz != ruta) {
            planes.push(Plan::nuevo(ruta, Modo::Tipo, false));
        }
    }
    if let (true, Some(r)) = (planes.is_empty(), raices.first()) {
        return Err(Error::NoDisponible(a_texto(r)));
    }
    // Si una está dentro de otra, todo va a la de más afuera.
    planes.sort_by_key(|p| p.raiz.components().count());

    let sobran: HashSet<&Path> = sobran.iter().map(|c| c.ruta.as_path()).collect();
    let mut ocupados = Ocupados::default();
    // El nombre de una que ya se había apartado no lo usa otra, aunque esté en la Papelera: al
    // deshacer aquello volvería la que no es.
    for r in listar()?.iter().filter(|r| !r.deshecha) {
        for m in r.movimientos.iter().map(|m| Path::new(&m.destino)) {
            if r.tipo == TipoOperacion::Copias && planes.iter().any(|p| m.starts_with(&p.raiz)) {
                ocupados.ocupar(m);
            }
        }
    }
    for g in grupos {
        let (apartar, quedan): (Vec<&Copia>, Vec<&Copia>) = g
            .copias
            .iter()
            .partition(|c| sobran.contains(c.ruta.as_path()));
        let testigo = quedan.into_iter().find(|c| sigue_igual(&c.ruta, &c.huella));
        for c in apartar {
            let Some(plan) = planes.iter_mut().find(|p| c.ruta.starts_with(&p.raiz)) else {
                continue;
            };
            if let Err(porque) = apartar_una(plan, &mut ocupados, g, c, testigo) {
                plan.avisos.push(format!(
                    "Se dejó '{}' en su lugar: {porque}.",
                    c.ruta.display()
                ));
            }
        }
    }
    planes.retain(|p| !p.is_empty() || !p.avisos.is_empty());
    Ok(planes)
}

fn apartar_una(
    plan: &mut Plan,
    ocupados: &mut Ocupados,
    g: &Repetido,
    c: &Copia,
    testigo: Option<&Copia>,
) -> Result<(), &'static str> {
    let testigo = testigo.ok_or("la copia que se iba a conservar ya no está o cambió")?;
    if !sigue_igual(&c.ruta, &c.huella) {
        return Err("ya no está o cambió desde que se buscó");
    }
    if es_el_mismo(&c.ruta, &testigo.ruta) {
        return Err("es el mismo archivo que se iba a conservar, con otro nombre");
    }
    let nombre = c.ruta.file_name().and_then(|n| n.to_str());
    let (base, resto) = separar_extension(nombre.unwrap_or_default());
    let miembro = Miembro {
        indice: 0,
        base: base.to_string(),
        resto: resto.to_string(),
    };
    let destino = ocupados
        .reservar(&plan.raiz.join(COPIAS), &Grupo::suelto(miembro))
        .and_then(|v| v.into_iter().next())
        .filter(|d| !cfg!(windows) || largo(d) <= LARGO_MAXIMO)
        .ok_or("el nombre quedaría demasiado largo")?;
    plan.testigos
        .insert(c.ruta.clone(), (testigo.ruta.clone(), testigo.huella));
    plan.movimientos.push(Movimiento {
        origen: c.ruta.clone(),
        destino,
        categoria: g.categoria.to_string(),
        huella: c.huella,
        razon: Razon::Elegida,
        fecha: None,
        grupo: None,
        es_carpeta: false,
    });
    Ok(())
}

/// Si las dos rutas llevan al mismo archivo. Si no se puede saber, se supone que no: el que
/// se conserva se vuelve a comprobar al mover.
fn es_el_mismo(a: &Path, b: &Path) -> bool {
    let id = |p: &Path| File::open(p).and_then(|f| identidad(&f)).ok().flatten();
    id(a).is_some_and(|x| Some(x) == id(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres_de_copia() {
        for si in [
            "foto (1).jpg",
            "foto(2).jpg",
            "foto.jpg(1)",
            "informe - copia.docx",
            "informe - Copia (2).docx",
            "informe - Copy.docx",
            "informe - Copy (3).docx",
            "Copia de informe.docx",
            "Copy of report.docx",
            "informe copia.docx",
            "informe copia 2.docx",
            "informe (copia).docx",
            "sin extension (1)",
            "Cópia de informe.docx",
        ] {
            assert!(parece_copia(si), "{si}");
        }
        for no in [
            "foto.jpg",
            "Informe (2024).pdf",
            "copia.pdf",
            "copy.txt",
            "fotocopia.pdf",
            "contrato - copia firmada.pdf",
            "(1).pdf",
            "hoja 2.xlsx",
            "2.pdf",
            "f(x).txt",
            "Copiadora.pdf",
        ] {
            assert!(!parece_copia(no), "{no}");
        }
    }

    #[test]
    fn juntar_descarta_los_solos() {
        let v = vec![('a', 0), ('b', 1), ('a', 2), ('c', 3), ('b', 4), ('a', 5)];
        assert_eq!(juntar(v), [vec![0, 2, 5], vec![1, 4]]);
        assert!(juntar::<u8>(Vec::new()).is_empty());
    }
}
