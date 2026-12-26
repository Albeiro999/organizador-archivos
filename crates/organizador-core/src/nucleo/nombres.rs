//! Nombres libres: nunca se pisa un archivo, se agrega ` (1)`, ` (2)`...

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::categorias::separar_extension;
use crate::grupos::Grupo;
use crate::nucleo::{lexists, norm};
use crate::unicode::casefold;

/// Nombres ocupados en las carpetas de destino, entre lo que ya hay en el disco y lo que
/// el plan va a poner. Se lee cada carpeta una sola vez.
#[derive(Default)]
pub struct Ocupados {
    carpetas: HashMap<String, HashSet<String>>,
    /// Por dónde seguir numerando cada nombre repetido.
    siguiente: HashMap<String, u64>,
}

impl Ocupados {
    fn carpeta(&mut self, d: &Path) -> &mut HashSet<String> {
        self.carpetas.entry(norm(d)).or_insert_with(|| {
            fs::read_dir(d)
                .map(|it| {
                    it.flatten()
                        .map(|e| casefold(&e.file_name().to_string_lossy()))
                        .collect()
                })
                .unwrap_or_default()
        })
    }

    /// El nombre de `ruta` no se puede usar, aunque ahí no haya nada.
    pub fn ocupar(&mut self, ruta: &Path) {
        if let (Some(d), Some(n)) = (ruta.parent(), ruta.file_name()) {
            let n = casefold(&n.to_string_lossy());
            self.carpeta(d).insert(n);
        }
    }

    /// Reserva en `directorio` un nombre para cada miembro del grupo. Si alguno está
    /// ocupado, todos llevan el mismo número, así se siguen encontrando entre ellos; si el
    /// grupo no admite cambios de nombre, devuelve `None`.
    pub fn reservar(&mut self, directorio: &Path, grupo: &Grupo) -> Option<Vec<PathBuf>> {
        let miembros = &grupo.miembros;
        let clave = miembros.first().map_or(String::new(), |m| {
            format!(
                "{}\n{}{}",
                norm(directorio),
                casefold(&m.base),
                casefold(&m.resto)
            )
        });
        let mut n = self.siguiente.get(&clave).copied().unwrap_or(0);
        let ocupados = self.carpeta(directorio);
        let nombres = loop {
            let nombres: Vec<String> = miembros
                .iter()
                .map(|m| con_numero(&m.base, &m.resto, n))
                .collect();
            if !nombres.iter().any(|x| ocupados.contains(&casefold(x))) {
                break nombres;
            }
            if grupo.rigido {
                return None;
            }
            n += 1;
        };
        for x in &nombres {
            ocupados.insert(casefold(x));
        }
        self.siguiente.insert(clave, n + 1);
        Some(nombres.iter().map(|x| directorio.join(x)).collect())
    }
}

fn con_numero(base: &str, resto: &str, n: u64) -> String {
    if n == 0 {
        format!("{base}{resto}")
    } else {
        format!("{base} ({n}){resto}")
    }
}

/// Primer nombre libre para `ruta` en su misma carpeta, mirando el disco en el momento.
pub fn siguiente_libre(ruta: &Path) -> PathBuf {
    let directorio = ruta.parent().unwrap_or(Path::new(""));
    let nombre = ruta
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (base, ext) = separar_extension(&nombre);
    let mut n = 0u64;
    loop {
        let candidato = directorio.join(con_numero(base, ext, n));
        if !lexists(&candidato) {
            return candidato;
        }
        n += 1;
    }
}
