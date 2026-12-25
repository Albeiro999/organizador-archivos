//! A qué carpeta va cada archivo, y por qué.

use std::path::Path;

use crate::categorias;
use crate::nucleo::{Entrada, Opciones, Razon};
use crate::olfato;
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

fn categoria(e: &Entrada, opciones: &Opciones) -> (&'static str, Razon) {
    categoria_con(e, opciones, olfato::mirar)
}

/// `mirar` abre el archivo: se llama solo cuando el nombre no alcanza.
fn categoria_con(
    e: &Entrada,
    opciones: &Opciones,
    mirar: impl FnOnce(&Path, &str) -> Option<&'static str>,
) -> (&'static str, Razon) {
    let c = categorias::categoria_de(&e.nombre);
    let alcanza = c != categorias::OTROS && !olfato::es_ambigua(&e.nombre);
    // Leer uno que está solo en la nube lo descargaría entero.
    let se_puede = opciones.mirar_contenido && !e.atributos.en_la_nube && e.huella.tamano > 0;
    if !alcanza && se_puede {
        if let Some(c) = mirar(&e.ruta, &e.nombre) {
            return (c, Razon::Contenido);
        }
    }
    if c == categorias::OTROS {
        (c, Razon::Desconocido)
    } else {
        (c, Razon::Extension)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nucleo::Huella;
    use organizador_sistema::archivos::Atributos;
    use std::cell::Cell;
    use std::time::UNIX_EPOCH;

    fn entrada(nombre: &str) -> Entrada {
        Entrada {
            ruta: nombre.into(),
            nombre: nombre.to_string(),
            huella: Huella {
                tamano: 10,
                mtime_ms: 0,
            },
            mtime: UNIX_EPOCH,
            atributos: Atributos::default(),
        }
    }

    /// Clasifica contando cuántas veces se quiso abrir el archivo.
    fn contando(e: &Entrada, o: &Opciones, adentro: Option<&'static str>) -> (Razon, usize) {
        let veces = Cell::new(0);
        let (_, razon) = categoria_con(e, o, |_, _| {
            veces.set(veces.get() + 1);
            adentro
        });
        (razon, veces.get())
    }

    #[test]
    fn si_el_nombre_alcanza_no_se_abre() {
        let o = Opciones::default();
        let mut conocidas = 0;
        for c in categorias::CATEGORIAS {
            for ext in c.extensiones {
                let ambigua = olfato::es_ambigua(ext);
                for nombre in [format!("archivo{ext}"), format!("A{}", ext.to_uppercase())] {
                    let (razon, veces) = contando(&entrada(&nombre), &o, None);
                    assert_eq!(razon, Razon::Extension, "{nombre}");
                    assert_eq!(veces, usize::from(ambigua), "{nombre}");
                }
                conocidas += usize::from(!ambigua);
            }
        }
        assert!(conocidas > 700, "{conocidas}");
        for nombre in ["foto.jpg(1)", "libro.pdf.1", "peli.r00", "copia.7z.001"] {
            assert_eq!(contando(&entrada(nombre), &o, None), (Razon::Extension, 0));
        }
    }

    #[test]
    fn si_no_alcanza_se_mira_una_vez() {
        let o = Opciones::default();
        for nombre in ["factura", "raro.xyz", "video.ts", "firma.key", "termina."] {
            let e = entrada(nombre);
            assert_eq!(contando(&e, &o, Some("PDF")), (Razon::Contenido, 1));
            let razon = contando(&e, &o, None).0;
            assert_ne!(
                razon,
                Razon::Contenido,
                "si no se reconoce, manda el nombre"
            );
        }
    }

    #[test]
    fn no_se_abre_lo_que_no_se_debe() {
        let o = Opciones::default();
        let mut nube = entrada("factura");
        nube.atributos.en_la_nube = true;
        assert_eq!(contando(&nube, &o, Some("PDF")).1, 0);
        let mut vacio = entrada("factura");
        vacio.huella.tamano = 0;
        assert_eq!(contando(&vacio, &o, Some("PDF")).1, 0);
        let sin_mirar = Opciones {
            mirar_contenido: false,
            ..Opciones::default()
        };
        assert_eq!(contando(&entrada("factura"), &sin_mirar, Some("PDF")).1, 0);
    }
}
