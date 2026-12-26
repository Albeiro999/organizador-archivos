//! Volver atrás una operación.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;

use super::aplicar::{crear_dirs, quitar_vacias};
use super::mover::quitar_provisorios;
use super::nombres::siguiente_libre;
use super::{
    a_texto, lexists, mover_archivo, strerror, Fallo, Huella, Movido, Reversion, Saltado,
    Seguimiento,
};
use crate::error::{Error, Resultado};
use crate::historial::Registro;
use crate::textos::{clase_de, ClaseFallo, Problema};

/// Cómo deshacer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OpcionesDeshacer {
    /// Si el lugar original de un archivo está ocupado por otro, devolverlo igual con
    /// ` (1)` en el nombre. Si no, se deja donde está y queda pendiente.
    pub con_otro_nombre: bool,
}

/// Si la carpeta se puede abrir en este momento.
pub fn raiz_disponible(raiz: &Path) -> bool {
    fs::metadata(raiz).is_ok_and(|m| m.is_dir())
}

/// Si lo que se movió está, no está, o no se puede saber.
enum Presencia {
    Esta(Huella),
    OtraCosa,
    NoEsta,
    NoSeSabe(io::Error),
}

fn presencia(p: &str, es_carpeta: bool, raiz: Option<&Path>) -> Presencia {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_file() && !es_carpeta => Presencia::Esta(Huella::de(&m)),
        Ok(m) if m.is_dir() && es_carpeta => Presencia::Esta(Huella::default()),
        Ok(_) => Presencia::OtraCosa,
        // En Windows un disco desconectado también se informa como «no existe».
        Err(_) if raiz.is_some_and(|r| !raiz_disponible(r)) => {
            Presencia::NoSeSabe(Problema(ClaseFallo::Desconectado).into())
        }
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Presencia::NoEsta
        }
        Err(e) => Presencia::NoSeSabe(e),
    }
}

/// Revierte una operación: cada archivo vuelve a su ruta original exacta.
///
/// No toca el historial (eso lo hace [`crate::historial::marcar_deshecho`]). Devuelve
/// [`Error::NoDisponible`], sin tocar nada, si la carpeta no se puede abrir.
pub fn deshacer(registro: &Registro) -> Resultado<Reversion> {
    deshacer_con(
        registro,
        OpcionesDeshacer::default(),
        &mut Seguimiento {
            avance: &mut |_, _| {},
            detener: &|| false,
        },
    )
}

/// Igual que [`deshacer`], con opciones, avance y la posibilidad de detenerse. Lo que no se
/// llegó a devolver queda en `pendientes`: se puede volver a llamar para seguir.
pub fn deshacer_con(
    registro: &Registro,
    opciones: OpcionesDeshacer,
    seguimiento: &mut Seguimiento,
) -> Resultado<Reversion> {
    let raiz = registro.raiz.as_deref().map(Path::new);
    if let Some(r) = raiz.filter(|r| !raiz_disponible(r)) {
        return Err(Error::NoDisponible(a_texto(r)));
    }
    // Por si un intento anterior se cortó en medio de una copia.
    quitar_provisorios(registro.movimientos.iter().map(|m| &m.origen));
    let mut res = Reversion::default();
    // Recrear subcarpetas que se habían eliminado (la más alta primero).
    let mut borradas: Vec<&String> = registro.carpetas_borradas.iter().collect();
    borradas.sort_by_key(|d| Path::new(d).components().count());
    for d in borradas {
        if let Err(e) = crear_dirs(Path::new(d), &mut res.carpetas_recreadas) {
            res.fallos.push(Fallo {
                origen: d.clone(),
                destino: Some(d.clone()),
                error: format!("no se pudo recrear la carpeta: {}", strerror(&e)),
                clase: Some(clase_de(&e)),
            });
        }
    }
    let total = registro.movimientos.len();
    for (n, mov) in registro.movimientos.iter().rev().enumerate() {
        if res.incompleta || (seguimiento.detener)() {
            res.incompleta = true;
            res.pendientes.push(mov.clone());
            continue;
        }
        devolver(mov, raiz, &registro.carpetas_creadas, opciones, &mut res);
        (seguimiento.avance)(n + 1, total);
    }
    res.pendientes.reverse();

    let quitadas = quitar_vacias(&registro.carpetas_creadas);
    let quitadas_set: HashSet<&String> = quitadas.iter().collect();
    res.carpetas_creadas_pendientes = registro
        .carpetas_creadas
        .iter()
        .filter(|c| !quitadas_set.contains(c) && lexists(Path::new(c)))
        .cloned()
        .collect();
    res.carpetas_borradas.extend(quitadas);
    Ok(res)
}

fn devolver(
    mov: &Movido,
    raiz: Option<&Path>,
    creadas: &[String],
    opciones: OpcionesDeshacer,
    res: &mut Reversion,
) {
    let (origen, destino) = (Path::new(&mov.origen), Path::new(&mov.destino));
    let saltar = |motivo: &str| Saltado {
        origen: mov.origen.clone(),
        destino: mov.destino.clone(),
        motivo: motivo.to_string(),
    };
    let fallo = |e: &io::Error| Fallo {
        origen: mov.origen.clone(),
        destino: Some(mov.destino.clone()),
        error: strerror(e),
        clase: Some(clase_de(e)),
    };
    let actual = match presencia(&mov.destino, mov.carpeta, raiz) {
        Presencia::Esta(h) => h,
        Presencia::NoEsta => {
            let de_vuelta = match presencia(&mov.origen, mov.carpeta, raiz) {
                Presencia::Esta(h) => mov.huella().is_none_or(|x| x.coincide(&h)),
                _ => false,
            };
            if de_vuelta {
                res.ya_estaban += 1;
            } else {
                res.saltados
                    .push(saltar("el archivo ya no está en la carpeta de destino"));
                res.no_encontrados.push(mov.clone());
            }
            return;
        }
        Presencia::OtraCosa => {
            res.saltados.push(saltar("en su lugar hay otra cosa"));
            res.no_encontrados.push(mov.clone());
            return;
        }
        Presencia::NoSeSabe(e) => {
            // Con el disco desconectado, insistir con el resto no sirve de nada.
            res.incompleta = raiz.is_some_and(|r| !raiz_disponible(r));
            res.fallos.push(fallo(&e));
            res.pendientes.push(mov.clone());
            return;
        }
    };
    let mut hacia = origen.to_path_buf();
    // Un archivo llamado como la carpeta que se creó en su lugar: si ya está vacía, se quita,
    // con las que se crearon adentro (`2024/05-Mayo`).
    if creadas.contains(&mov.origen) {
        let suyas: Vec<&String> = creadas
            .iter()
            .filter(|c| Path::new(c).starts_with(origen))
            .collect();
        res.carpetas_borradas.extend(quitar_vacias(&suyas));
    }
    if lexists(origen) {
        if !opciones.con_otro_nombre {
            res.saltados.push(saltar("la ruta original está ocupada"));
            res.pendientes.push(mov.clone());
            return;
        }
        hacia = siguiente_libre(origen);
    }
    let hecho = (|| -> io::Result<()> {
        crear_dirs(
            origen.parent().unwrap_or(Path::new("")),
            &mut res.carpetas_recreadas,
        )?;
        mover_archivo(destino, &hacia)
    })();
    match hecho {
        Ok(()) => {
            res.restaurados.push(mov.clone());
            if hacia != origen {
                res.renombrados.push(Movido {
                    origen: a_texto(&hacia),
                    ..mov.clone()
                });
            }
            if mov.huella().is_some_and(|x| !x.coincide(&actual)) {
                res.cambiados += 1;
            }
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            res.saltados.push(saltar("la ruta original está ocupada"));
            res.pendientes.push(mov.clone());
        }
        Err(e) => {
            res.fallos.push(fallo(&e));
            res.pendientes.push(mov.clone());
        }
    }
}

/// Qué pasaría al deshacer, sin tocar nada.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ensayo {
    /// Si la carpeta se puede abrir. Si no, el resto no dice nada.
    pub disponible: bool,
    /// Los que vuelven a su lugar.
    pub vuelven: usize,
    /// De esos, cuántas son carpetas enteras.
    pub carpetas: usize,
    /// Los que ya están de vuelta.
    pub ya_estaban: usize,
    /// Los que ya no están donde se guardaron.
    pub no_estan: usize,
    /// Los que tienen el lugar ocupado por otro archivo.
    pub ocupados: usize,
    /// De los que vuelven, cuántos cambiaron desde que se ordenaron.
    pub cambiados: usize,
}

/// Mira el disco para contar qué pasaría al deshacer `registro`.
pub fn ensayar_deshacer(registro: &Registro) -> Ensayo {
    let raiz = registro.raiz.as_deref().map(Path::new);
    let mut e = Ensayo {
        disponible: raiz.is_none_or(raiz_disponible),
        ..Ensayo::default()
    };
    if !e.disponible {
        return e;
    }
    for m in &registro.movimientos {
        match presencia(&m.destino, m.carpeta, raiz) {
            Presencia::Esta(h) => {
                let la_quita_deshacer = registro.carpetas_creadas.contains(&m.origen);
                if lexists(Path::new(&m.origen)) && !la_quita_deshacer {
                    e.ocupados += 1;
                } else {
                    e.vuelven += 1;
                    e.carpetas += usize::from(m.carpeta);
                    e.cambiados += usize::from(m.huella().is_some_and(|x| !x.coincide(&h)));
                }
            }
            _ => match presencia(&m.origen, m.carpeta, raiz) {
                Presencia::Esta(h) if m.huella().is_none_or(|x| x.coincide(&h)) => {
                    e.ya_estaban += 1;
                }
                _ => e.no_estan += 1,
            },
        }
    }
    e
}
