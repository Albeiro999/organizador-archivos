//! Archivos repetidos: encontrar los que son idénticos por dentro y apartar los que sobran.

use std::path::PathBuf;

use crate::error::Resultado;
use crate::nucleo::{Huella, Plan};
use crate::textos::ClaseFallo;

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
    /// Tamaño de cada uno.
    pub tamano: u64,
    /// Categoría, para mostrar su color y su ícono.
    pub categoria: &'static str,
}

/// Resultado de [`buscar`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hallazgos {
    /// Los repetidos, primero los que más espacio liberan.
    pub grupos: Vec<Repetido>,
    /// Cuántos archivos se revisaron.
    pub revisados: usize,
    /// Los que no se pudieron leer.
    pub sin_leer: Vec<(PathBuf, ClaseFallo)>,
    /// Los que se saltearon porque están solo en la nube: leerlos los descargaría.
    pub en_la_nube: usize,
}

/// Avance de la búsqueda.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Avance {
    /// Archivos vistos al recorrer las carpetas.
    pub vistos: usize,
    /// Bytes ya comparados.
    pub leidos: u64,
    /// Bytes que hay que comparar; 0 mientras se recorren las carpetas.
    pub total: u64,
}

/// Busca repetidos en `raices` y sus subcarpetas. No abre proyectos, programas, archivos
/// ocultos ni los que están solo en la nube, y no cuenta los vacíos. Si `detener` devuelve
/// `true`, corta con [`crate::Error::Cancelado`].
pub fn buscar(
    _raices: &[PathBuf],
    _avance: &mut dyn FnMut(Avance),
    _detener: &dyn Fn() -> bool,
) -> Resultado<Hallazgos> {
    Ok(Hallazgos::default())
}

/// Un plan por raíz que aparta a `Copias para revisar` los archivos de `sobran` (los que no
/// se conservan). Se aplican con [`crate::controlador::aplicar_planes`].
pub fn planes(_raices: &[PathBuf], _sobran: &[&Copia]) -> Resultado<Vec<Plan>> {
    Ok(Vec::new())
}
