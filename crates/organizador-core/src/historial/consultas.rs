//! Consultas rápidas del historial para mostrarlo en pantalla.

use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::PathBuf;

use serde::de::{Deserializer, IgnoredAny, SeqAccess, Visitor};
use serde::Deserialize;

use super::{archivos, directorio_historial, id_valido, listar, Corte, TipoOperacion};
use crate::categorias::{categoria_de, CARPETAS};
use crate::disco::con_paciencia;
use crate::error::Resultado;
use crate::reglas::sin_tildes;
use crate::textos::ClaseFallo;

/// En qué quedó una operación.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Estado {
    /// Los archivos están donde los puso.
    Aplicada,
    /// Volvió una parte; quedan algunos por devolver.
    DeshechaEnParte,
    /// Ya se deshizo.
    Deshecha,
}

/// Una fila del historial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resumen {
    /// ID.
    pub id: String,
    /// `AAAA-MM-DDTHH:MM:SS`.
    pub fecha: String,
    /// Carpeta que se ordenó.
    pub raiz: String,
    /// Qué fue.
    pub tipo: TipoOperacion,
    /// En qué quedó.
    pub estado: Estado,
    /// Cuántos movió en total, contando las carpetas enteras.
    pub total: usize,
    /// De los que quedan, cuántos son carpetas enteras.
    pub carpetas: usize,
    /// Cuántos quedan por devolver.
    pub quedan: usize,
    /// Cuántos ya no estaban al deshacer.
    pub no_encontrados: usize,
    /// Cuántos no se pudieron mover, sin contar los que ya no estaban.
    pub fallos: usize,
    /// Si no llegó al final, por qué.
    pub corte: Option<Corte>,
    /// Operaciones hechas juntas.
    pub lote: Option<String>,
    /// Cuántos de cada categoría, de más a menos.
    pub categorias: Vec<(&'static str, usize)>,
}

/// Todas las filas, más lo que no se pudo leer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resumenes {
    /// De la más nueva a la más vieja.
    pub filas: Vec<Resumen>,
    /// Archivos del historial dañados. No se borran nunca.
    pub ilegibles: Vec<PathBuf>,
}

/// Cuenta los elementos de una lista sin guardarla.
#[derive(Default)]
struct Cantidad(usize);

impl<'de> Deserialize<'de> for Cantidad {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Cantidad;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("una lista")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut s: A) -> Result<Cantidad, A::Error> {
                let mut n = 0;
                while s.next_element::<IgnoredAny>()?.is_some() {
                    n += 1;
                }
                Ok(Cantidad(n))
            }
        }
        d.deserialize_seq(V)
    }
}

/// Cuenta lo que no se pudo mover. Lo que ya no estaba no es una falla.
#[derive(Default)]
struct Fallas(usize);

#[derive(Deserialize)]
struct FallaLigera {
    #[serde(default)]
    clase: Option<ClaseFallo>,
}

impl<'de> Deserialize<'de> for Fallas {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Fallas;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("una lista")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut s: A) -> Result<Fallas, A::Error> {
                let mut n = 0;
                while let Some(f) = s.next_element::<FallaLigera>()? {
                    n += usize::from(f.clase != Some(ClaseFallo::NoEsta));
                }
                Ok(Fallas(n))
            }
        }
        d.deserialize_seq(V)
    }
}

/// Cuenta los movimientos por categoría sin guardarlos.
#[derive(Default)]
struct PorCategoria {
    total: usize,
    carpetas: usize,
    cuentas: Vec<(&'static str, usize)>,
}

#[derive(Deserialize)]
struct MovidoLigero<'a> {
    #[serde(borrow)]
    destino: Cow<'a, str>,
    #[serde(borrow, default)]
    categoria: Option<Cow<'a, str>>,
    #[serde(default)]
    carpeta: bool,
}

impl<'de> Deserialize<'de> for PorCategoria {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = PorCategoria;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("una lista de movimientos")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut s: A) -> Result<PorCategoria, A::Error> {
                let mut r = PorCategoria::default();
                while let Some(m) = s.next_element::<MovidoLigero>()? {
                    r.total += 1;
                    if m.carpeta {
                        r.carpetas += 1;
                        continue;
                    }
                    let c = m
                        .categoria
                        .as_deref()
                        .and_then(crate::categorias::por_nombre)
                        .map_or_else(|| categoria_de(nombre_en(&m.destino)), |c| c.nombre);
                    match r.cuentas.iter_mut().find(|(x, _)| *x == c) {
                        Some((_, n)) => *n += 1,
                        None => r.cuentas.push((c, 1)),
                    }
                }
                r.cuentas.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
                Ok(r)
            }
        }
        d.deserialize_seq(V)
    }
}

/// Lo que hace falta de un registro para una fila.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Ligero<'a> {
    #[serde(borrow)]
    id: Cow<'a, str>,
    #[serde(borrow)]
    fecha: Cow<'a, str>,
    #[serde(borrow)]
    raiz: Option<Cow<'a, str>>,
    movimientos: PorCategoria,
    fallos: Fallas,
    deshecha: bool,
    tipo: TipoOperacion,
    lote: Option<String>,
    corte: Option<Corte>,
    devueltos: usize,
    no_encontrados: Cantidad,
}

/// Última parte de una ruta escrita en cualquier sistema.
pub(crate) fn nombre_en(ruta: &str) -> &str {
    ruta.rsplit(['/', '\\']).next().unwrap_or(ruta)
}

/// Filas del historial, de la más nueva a la más vieja.
pub fn resumenes() -> Resultado<Resumenes> {
    let mut res = Resumenes::default();
    for ruta in archivos(&directorio_historial()?) {
        let leido = con_paciencia(|| fs::read(&ruta)).ok();
        let fila = leido
            .as_deref()
            .and_then(|b| serde_json::from_slice::<Ligero>(b).ok())
            .filter(|l| id_valido(&l.id));
        let Some(l) = fila else {
            res.ilegibles.push(ruta);
            continue;
        };
        let quedan = if l.deshecha { 0 } else { l.movimientos.total };
        res.filas.push(Resumen {
            id: l.id.into_owned(),
            fecha: l.fecha.into_owned(),
            raiz: l.raiz.map(Cow::into_owned).unwrap_or_default(),
            tipo: l.tipo,
            estado: if l.deshecha {
                Estado::Deshecha
            } else if l.devueltos > 0 || l.no_encontrados.0 > 0 {
                Estado::DeshechaEnParte
            } else {
                Estado::Aplicada
            },
            total: l.movimientos.total + l.devueltos + l.no_encontrados.0,
            carpetas: l.movimientos.carpetas,
            quedan,
            no_encontrados: l.no_encontrados.0,
            fallos: l.fallos.0,
            corte: l.corte,
            lote: l.lote,
            categorias: l.movimientos.cuentas,
        });
    }
    res.filas
        .sort_by(|a, b| (&b.fecha, &b.id).cmp(&(&a.fecha, &a.id)));
    Ok(res)
}

/// Un archivo que el programa movió, encontrado por su nombre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encontrado {
    /// Nombre actual.
    pub nombre: String,
    /// Dónde lo dejó el programa la última vez.
    pub ruta: PathBuf,
    /// De dónde salió esa vez.
    pub origen: PathBuf,
    /// Cuándo (`AAAA-MM-DDTHH:MM:SS`).
    pub fecha: String,
    /// Operación que lo movió.
    pub id: String,
    /// Categoría.
    pub categoria: &'static str,
    /// Es una carpeta entera.
    pub es_carpeta: bool,
}

impl Encontrado {
    /// Si sigue donde el programa lo dejó.
    pub fn sigue_ahi(&self) -> bool {
        fs::symlink_metadata(&self.ruta).is_ok()
    }
}

/// Todos los archivos que el programa movió y no devolvió, listos para buscar.
#[derive(Debug, Clone, Default)]
pub struct Indice {
    archivos: Vec<(String, Encontrado)>,
}

impl Indice {
    /// Lee el historial completo. Puede tardar: conviene hacerlo en otro hilo.
    pub fn leer() -> Resultado<Indice> {
        let mut archivos = Vec::new();
        // Rutas de las que después se llevó el archivo otra operación más nueva.
        let mut dejadas: HashSet<String> = HashSet::new();
        for r in listar()?.into_iter().rev() {
            if r.deshecha {
                continue;
            }
            let id = r.id.unwrap_or_default();
            for m in r.movimientos {
                if !dejadas.contains(&m.destino) {
                    let nombre = nombre_en(&m.destino).to_string();
                    let original = nombre_en(&m.origen);
                    // Se busca por el nombre actual y por el que tenía antes.
                    let mut clave = sin_tildes(&nombre);
                    if original != nombre {
                        clave.push('\n');
                        clave.push_str(&sin_tildes(original));
                    }
                    let categoria = if m.carpeta {
                        CARPETAS
                    } else {
                        m.categoria
                            .as_deref()
                            .and_then(crate::categorias::por_nombre)
                            .map_or_else(|| categoria_de(&nombre), |c| c.nombre)
                    };
                    archivos.push((
                        clave,
                        Encontrado {
                            nombre,
                            ruta: PathBuf::from(&m.destino),
                            origen: PathBuf::from(&m.origen),
                            fecha: r.fecha.clone(),
                            id: id.clone(),
                            categoria,
                            es_carpeta: m.carpeta,
                        },
                    ));
                }
                dejadas.insert(m.origen);
            }
        }
        Ok(Indice { archivos })
    }

    /// Cuántos archivos se pueden buscar.
    pub fn len(&self) -> usize {
        self.archivos.len()
    }

    /// Si no hay ninguno.
    pub fn is_empty(&self) -> bool {
        self.archivos.is_empty()
    }

    /// Los que movió una operación y siguen donde ella los dejó, si nadie los tocó.
    pub fn de<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Encontrado> {
        self.archivos
            .iter()
            .map(|(_, e)| e)
            .filter(move |e| e.id == id)
    }

    /// Archivos cuyo nombre contiene todas las palabras de `texto`, los más nuevos
    /// primero, hasta `limite`. También devuelve cuántos coinciden en total.
    pub fn buscar(&self, texto: &str, limite: usize) -> (Vec<&Encontrado>, usize) {
        let t = sin_tildes(texto);
        let palabras: Vec<&str> = t.split_whitespace().collect();
        if palabras.is_empty() {
            return (Vec::new(), 0);
        }
        let mut total = 0;
        let mut v = Vec::new();
        for (clave, e) in &self.archivos {
            if palabras.iter().all(|p| clave.contains(p)) {
                total += 1;
                if v.len() < limite {
                    v.push(e);
                }
            }
        }
        (v, total)
    }
}
