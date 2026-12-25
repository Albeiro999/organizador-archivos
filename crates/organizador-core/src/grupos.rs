//! Archivos que dejan de servir si se separan: una película y sus subtítulos, las
//! partes de un `.rar`, un `.cue` y su `.bin`.

use crate::categorias::separar_extension;

/// Un archivo de un grupo. `base` y `resto` juntos forman su nombre: si hay que agregar
/// ` (1)`, se agrega entre los dos, igual para todo el grupo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Miembro {
    /// Posición en la lista que se pasó a [`agrupar`].
    pub indice: usize,
    /// Comienzo del nombre, común al grupo.
    pub base: String,
    /// Lo que sigue (`.mkv`, `.es.srt`, `.part1.rar`).
    pub resto: String,
}

/// Archivos que viajan juntos. El primero manda: los demás van a su misma carpeta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grupo {
    /// Al menos uno; el primero es el principal.
    pub miembros: Vec<Miembro>,
    /// Se nombran entre ellos por dentro (un `.cue` dice cómo se llama su `.bin`), así que
    /// no se les puede cambiar el nombre.
    pub rigido: bool,
}

impl Grupo {
    /// Un archivo que no acompaña a nadie.
    pub fn suelto(miembro: Miembro) -> Self {
        Grupo {
            miembros: vec![miembro],
            rigido: false,
        }
    }
}

/// Reparte los archivos de **una misma carpeta** en grupos, en el orden en que aparece el
/// primero de cada uno. Los que no acompañan a nadie quedan en un grupo propio.
pub fn agrupar(nombres: &[&str]) -> Vec<Grupo> {
    nombres
        .iter()
        .enumerate()
        .map(|(indice, n)| {
            let (base, resto) = separar_extension(n);
            Grupo::suelto(Miembro {
                indice,
                base: base.to_string(),
                resto: resto.to_string(),
            })
        })
        .collect()
}
