//! Las copias que se apartaron: cuáles siguen en «Copias para revisar», y sacarlas de ahí.
//!
//! El programa no borra nada. Lo más que hace, y solo si la persona lo pide, es mandar una de
//! estas copias a la Papelera, de donde se puede recuperar. Antes comprueba, byte por byte,
//! que la otra siga estando.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use organizador_sistema::archivos::{abrir_quieto, identidad};

use crate::disco::Bloqueo;
use crate::error::{Error, Resultado};
use crate::historial::{directorio_base, listar, TipoOperacion};
use crate::nucleo::{lexists, sigue_igual, Huella, Seguimiento, ESPERA_BLOQUEO};
use crate::textos::{clase_de, ClaseFallo};

/// De a cuánto se comparan. Entre un bloque y otro se puede cortar.
const BLOQUE: usize = 256 * 1024;

/// Cuántas veces se sigue un archivo que se fue moviendo.
const SALTOS: usize = 50;

/// Una copia que se apartó y sigue donde se la dejó, sin cambios.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Apartada {
    /// Dónde está.
    pub ruta: PathBuf,
    /// Tamaño y fecha.
    pub huella: Huella,
    /// La que se conservó, donde se supone que está ahora.
    pub igual_a: PathBuf,
}

/// Por qué una copia no se mandó a la Papelera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Porque {
    /// Ya no está o cambió desde que se la apartó.
    Cambio,
    /// La que se había conservado ya no está o dejó de ser igual: esta podría ser la última.
    EsLaUnica,
    /// En ese disco no hay Papelera, o no entra y la persona no quiso borrarla.
    SinPapelera,
    /// No se pudo.
    NoSePudo(ClaseFallo),
}

/// Cómo terminó [`mandar`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Envio {
    /// Cuántas están en la Papelera.
    pub enviadas: usize,
    /// Cuánto ocupan.
    pub bytes: u64,
    /// Cuántas no entraban y se borraron, porque la persona le dijo a Windows que sí.
    pub borradas: usize,
    /// Las que se quedaron en su carpeta.
    pub quedaron: Vec<(PathBuf, Porque)>,
}

/// Las que todavía están, de la primera que se apartó a la última.
pub fn pendientes() -> Resultado<Vec<Apartada>> {
    // Adónde fue a parar después lo que estaba en cada lugar.
    let mut despues: HashMap<String, String> = HashMap::new();
    let mut v: Vec<Apartada> = Vec::new();
    for r in listar()?.into_iter().rev().filter(|r| !r.deshecha) {
        for m in r.movimientos {
            if r.tipo == TipoOperacion::Copias {
                let ruta = PathBuf::from(&m.destino);
                let huella = m.huella().filter(|h| sigue_igual(&ruta, h));
                if let (Some(huella), Some(igual)) = (huella, &m.igual_a) {
                    v.push(Apartada {
                        ruta,
                        huella,
                        igual_a: seguir(igual, &despues),
                    });
                }
            }
            despues.insert(m.origen, m.destino);
        }
    }
    v.reverse();
    // La que se había conservado de una pudo apartarse después, cuando apareció otra más: la que
    // queda es esa otra.
    let quedan: HashMap<PathBuf, PathBuf> = v
        .iter()
        .map(|a| (a.ruta.clone(), a.igual_a.clone()))
        .collect();
    for a in &mut v {
        for _ in 0..SALTOS {
            match quedan.get(&a.igual_a) {
                Some(otra) if *otra != a.ruta => a.igual_a.clone_from(otra),
                _ => break,
            }
        }
    }
    Ok(v)
}

/// Dónde está ahora lo que estaba en `ruta`, si fue el programa el que lo movió: solo o con toda
/// su carpeta.
fn seguir(ruta: &str, despues: &HashMap<String, String>) -> PathBuf {
    let movida = |aca: &Path| {
        aca.ancestors().find_map(|de| {
            let ahora = Path::new(despues.get(de.to_str()?)?);
            let resto = aca.strip_prefix(de).ok()?;
            // Unir con nada agregaría una barra al final.
            Some(match resto.as_os_str().is_empty() {
                true => ahora.to_path_buf(),
                false => ahora.join(resto),
            })
        })
    };
    let mut aca = PathBuf::from(ruta);
    for _ in 0..SALTOS {
        match movida(&aca) {
            Some(d) if !lexists(&aca) => aca = d,
            _ => break,
        }
    }
    aca
}

/// Manda a la Papelera las `cuales` que siguen teniendo otra igual. `papelera` recibe de a
/// una y devuelve si la dejó ahí: `false` es que no entraba y la persona aceptó borrarla. Si no
/// puede, tiene que fallar y dejarla donde está.
pub fn mandar(
    cuales: &[Apartada],
    papelera: &dyn Fn(&Path) -> io::Result<bool>,
    s: &mut Seguimiento,
) -> Resultado<Envio> {
    // Que nadie mueva la otra copia en el medio.
    let _bloqueo = Bloqueo::tomar(&directorio_base()?, ESPERA_BLOQUEO)?;
    let mut e = Envio::default();
    for (n, a) in cuales.iter().enumerate() {
        (s.avance)(n, cuales.len());
        let no_se_pudo = |e: &io::Error| Some(Porque::NoSePudo(clase_de(e)));
        let porque = match revisar(a, s.detener) {
            Ok(Err(p)) => Some(p),
            // La otra sigue abierta hasta que esta se fue: Windows puede preguntar algo, y hasta
            // que la persona contesta pasa cualquier cosa.
            Ok(Ok(_otra)) => match papelera(&a.ruta) {
                Ok(true) => {
                    e.enviadas += 1;
                    e.bytes += a.huella.tamano;
                    None
                }
                Ok(false) => {
                    e.borradas += 1;
                    None
                }
                Err(e) if e.kind() == io::ErrorKind::Unsupported => Some(Porque::SinPapelera),
                Err(e) => no_se_pudo(&e),
            },
            Err(Error::Cancelado) => break,
            Err(Error::Io(e)) => no_se_pudo(&e),
            Err(e) => return Err(e),
        };
        e.quedaron.extend(porque.map(|p| (a.ruta.clone(), p)));
    }
    Ok(e)
}

/// La otra, abierta para que nadie la toque, o por qué hay que dejar a esta donde está.
fn revisar(a: &Apartada, detener: &dyn Fn() -> bool) -> Resultado<Result<File, Porque>> {
    if detener() {
        return Err(Error::Cancelado);
    }
    if !sigue_igual(&a.ruta, &a.huella) {
        return Ok(Err(Porque::Cambio));
    }
    let otra = abrir_quieto(&a.igual_a).map_err(Error::from);
    match otra.and_then(|mut otra| Ok((iguales(&a.ruta, &mut otra, detener)?, otra))) {
        // Comparar pudo llevar un rato.
        Ok((true, _)) if !sigue_igual(&a.ruta, &a.huella) => Ok(Err(Porque::Cambio)),
        Ok((true, otra)) => Ok(Ok(otra)),
        Ok((false, _)) => Ok(Err(Porque::EsLaUnica)),
        Err(Error::Io(e)) if clase_de(&e) == ClaseFallo::NoEsta => Ok(Err(Porque::EsLaUnica)),
        Err(e) => Err(e),
    }
}

/// Si son dos archivos distintos con lo mismo adentro.
fn iguales(a: &Path, b: &mut File, detener: &dyn Fn() -> bool) -> Resultado<bool> {
    let mut a = File::open(a)?;
    // El mismo archivo con dos nombres no son dos copias.
    let mismo = identidad(&a)?.is_some_and(|x| identidad(b).ok().flatten() == Some(x));
    let (ma, mb) = (a.metadata()?, b.metadata()?);
    if mismo || !mb.is_file() || ma.len() != mb.len() {
        return Ok(false);
    }
    let (mut x, mut y) = (vec![0; BLOQUE], vec![0; BLOQUE]);
    loop {
        if detener() {
            return Err(Error::Cancelado);
        }
        let n = llenar(&mut a, &mut x)?;
        if llenar(b, &mut y)? != n || x[..n] != y[..n] {
            return Ok(false);
        }
        if n < BLOQUE {
            // Que no la hayan cambiado mientras se la leía.
            return Ok(Huella::de(&b.metadata()?) == Huella::de(&mb));
        }
    }
}

/// Lee hasta llenar `bloque` o hasta el final.
fn llenar(f: &mut File, bloque: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < bloque.len() {
        match f.read(&mut bloque[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}
