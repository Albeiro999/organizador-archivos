//! A qué carpeta va cada archivo, y por qué.

use crate::categorias;
use crate::nucleo::{Entrada, Opciones, Razon};
use crate::reglas::{self, Accion};

/// Lo que se decidió para un archivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    /// Categoría real del archivo.
    pub categoria: &'static str,
    /// Carpeta fijada por la persona (con una regla o a mano), si la hay. Manda sobre el
    /// criterio de ordenamiento.
    pub fijada: Option<String>,
    /// Una regla dice que no se mueve.
    pub quieto: bool,
    /// Por qué.
    pub razon: Razon,
}

/// Decide la categoría de `e` y si la persona fijó una carpeta para él.
pub fn clasificar(e: &Entrada, opciones: &Opciones) -> Decision {
    let (categoria, razon) = categoria(e, opciones);
    let mut d = Decision {
        categoria,
        fijada: None,
        quieto: false,
        razon,
    };
    if let Some(c) = opciones.elegidas.get(&e.ruta) {
        d.fijada = Some(c.clone());
        d.razon = Razon::Elegida;
        return d;
    }
    match reglas::elegir(&opciones.reglas, &e.nombre).map(|r| &r.accion) {
        Some(Accion::NoMover) => d.quieto = true,
        Some(Accion::Carpeta(c)) => {
            d.fijada = Some(c.clone());
            d.razon = Razon::Regla;
        }
        None => {}
    }
    d
}

fn categoria(e: &Entrada, _opciones: &Opciones) -> (&'static str, Razon) {
    let c = categorias::categoria_de(&e.nombre);
    if c == categorias::OTROS {
        (c, Razon::Desconocido)
    } else {
        (c, Razon::Extension)
    }
}
