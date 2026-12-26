//! Varias carpetas a la vez y deshacer con todas las precauciones. Es lo que usan la
//! ventana, la terminal y el modo automático. Todo es `Send`: se puede llamar desde un
//! hilo de trabajo.
//!
//! 1. [`crate::nucleo::planificar_con`] por cada carpeta y [`quitar_repetidos`].
//! 2. [`aplicar_planes`] -> [`Aplicacion`].
//! 3. [`dependientes`] y [`deshacer_ids`] -> [`Devolucion`]; [`devolver_uno`] para un solo
//!    archivo.

use std::collections::HashSet;
use std::mem;
use std::path::{Path, PathBuf};

use crate::automatico;
use crate::disco::Bloqueo;
use crate::error::{Error, Resultado};
use crate::historial::{self, Corte, Registro, TipoOperacion};
use crate::nucleo::{
    self, norm, Ejecucion, Fallo, Movido, OpcionesDeshacer, Plan, Reversion, Saltado, Seguimiento,
    ESPERA_BLOQUEO,
};
use crate::unicode::casefold;

/// Si dos planes quieren mover el mismo archivo (una carpeta está dentro de otra), lo deja
/// solo en el primero. Devuelve cuántos movimientos sacó.
pub fn quitar_repetidos(planes: &mut [Plan]) -> usize {
    if planes.len() < 2 {
        return 0;
    }
    let mut vistos: HashSet<String> = HashSet::new();
    let mut quitados = 0;
    for plan in planes {
        let antes = plan.len();
        plan.movimientos
            .retain(|m| !vistos.contains(&norm(&m.origen)));
        quitados += antes - plan.len();
        vistos.extend(plan.movimientos.iter().map(|m| norm(&m.origen)));
    }
    quitados
}

/// Resultado de [`aplicar_planes`].
#[derive(Debug, Default)]
pub struct Aplicacion {
    /// Una operación por carpeta en la que se intentó mover algo.
    pub registros: Vec<Registro>,
    /// Carpetas en las que no se movió nada, y por qué.
    pub errores: Vec<(PathBuf, Error)>,
}

impl Aplicacion {
    /// Archivos movidos entre todas.
    pub fn movidos(&self) -> usize {
        self.registros.iter().map(|r| r.movimientos.len()).sum()
    }

    /// Archivos que no se pudieron mover.
    pub fn fallos(&self) -> impl Iterator<Item = &Fallo> {
        self.registros.iter().flat_map(|r| &r.fallos)
    }

    /// IDs de las operaciones que se pueden deshacer.
    pub fn ids(&self) -> Vec<String> {
        self.registros.iter().filter_map(|r| r.id.clone()).collect()
    }

    /// Si no se llegó al final, por qué.
    pub fn corte(&self) -> Option<Corte> {
        self.registros.iter().find_map(|r| r.corte)
    }

    /// Los archivos se movieron, pero no se pudo cerrar el historial.
    pub fn error_historial(&self) -> Option<&str> {
        self.registros
            .iter()
            .find_map(|r| r.error_historial.as_deref())
    }
}

/// Aplica los planes, uno por uno. Las operaciones quedan unidas en un mismo lote para
/// poder deshacerlas juntas. Si una carpeta no se puede ordenar, sigue con las demás.
pub fn aplicar_planes(
    planes: &[Plan],
    tipo: TipoOperacion,
    mut seguimiento: Option<Seguimiento>,
) -> Aplicacion {
    let mut res = Aplicacion::default();
    let con_algo: Vec<&Plan> = planes.iter().filter(|p| !p.is_empty()).collect();
    let total: usize = con_algo.iter().map(|p| p.len()).sum();
    let lote = (con_algo.len() > 1).then(historial::nuevo_id);
    let mut hechos = 0;
    for plan in con_algo {
        let r = {
            let sub = seguimiento.as_mut();
            let mut avance;
            let seguimiento = match sub {
                Some(s) => {
                    let externo = &mut *s.avance;
                    avance = move |n: usize, _: usize| externo(hechos + n, total);
                    Some(Seguimiento {
                        avance: &mut avance,
                        detener: s.detener,
                    })
                }
                None => None,
            };
            nucleo::ejecutar(
                plan,
                Ejecucion {
                    guardar: true,
                    tipo,
                    lote: lote.clone(),
                    seguimiento,
                    bloqueo: None,
                },
            )
        };
        hechos += plan.len();
        match r {
            Ok(registro) => {
                let detenido = registro.corte == Some(Corte::Detenida);
                if !registro.movimientos.is_empty() || !registro.fallos.is_empty() || detenido {
                    res.registros.push(registro);
                }
                if detenido {
                    break;
                }
            }
            Err(e) => res.errores.push((plan.raiz.clone(), e)),
        }
    }
    automatico::guardo_la_persona(&res.registros);
    res
}

/// Operaciones más nuevas que después volvieron a mover archivos de esta (por ejemplo, al
/// apartar copias). Hay que deshacerlas antes: si no, esos archivos no se encontrarían.
/// Devuelve los IDs, de la más nueva a la más vieja.
pub fn dependientes(id: &str) -> Resultado<Vec<String>> {
    Ok(dependientes_en(&historial::listar()?, id, |_| true))
}

/// Lo mismo con el historial ya leído y en orden, mirando solo algunos de los archivos que
/// movió.
fn dependientes_en(
    registros: &[Registro],
    id: &str,
    cuales: impl Fn(&Movido) -> bool,
) -> Vec<String> {
    let Some(desde) = registros.iter().position(|r| r.id.as_deref() == Some(id)) else {
        return Vec::new();
    };
    let mut lugares = Dejados::default();
    lugares.agregar(registros[desde].movimientos.iter().filter(|m| cuales(m)));
    let mut ids = Vec::new();
    for r in registros[desde + 1..].iter().filter(|r| !r.deshecha) {
        if r.movimientos.iter().any(|m| lugares.toca(m)) {
            lugares.agregar(&r.movimientos);
            ids.extend(r.id.clone());
        }
    }
    ids.reverse();
    ids
}

/// Dónde quedó lo que movieron unas operaciones.
#[derive(Default)]
struct Dejados {
    archivos: HashSet<PathBuf>,
    /// De dónde salieron.
    lugares: HashSet<PathBuf>,
    /// Carpetas que se movieron enteras.
    carpetas: Vec<PathBuf>,
}

impl Dejados {
    fn agregar<'a>(&mut self, movidos: impl IntoIterator<Item = &'a Movido>) {
        for m in movidos {
            let destino = PathBuf::from(casefold(&m.destino));
            if m.carpeta {
                self.carpetas.push(destino.clone());
            }
            self.archivos.insert(destino);
            self.lugares.insert(PathBuf::from(casefold(&m.origen)));
        }
    }

    /// Si `m` volvió a mover algo de lo que hay acá: eso mismo, algo de adentro de una de
    /// estas carpetas o una carpeta que contiene algo de esto o que lo contenía antes.
    fn toca(&self, m: &Movido) -> bool {
        let origen = PathBuf::from(casefold(&m.origen));
        self.archivos.contains(&origen)
            || self.carpetas.iter().any(|c| origen.starts_with(c))
            || (m.carpeta
                && self
                    .archivos
                    .iter()
                    .chain(&self.lugares)
                    .any(|a| a.starts_with(&origen)))
    }
}

/// Resultado de [`deshacer_ids`].
#[derive(Debug, Default)]
pub struct Devolucion {
    /// Archivos que volvieron a su lugar.
    pub restaurados: usize,
    /// Los que ya habían vuelto antes.
    pub ya_estaban: usize,
    /// De todos esos, cuántas son carpetas enteras.
    pub carpetas: usize,
    /// Los que volvieron con otro nombre porque su lugar estaba ocupado.
    pub renombrados: Vec<Movido>,
    /// Los que ya no estaban en la carpeta donde se habían guardado.
    pub no_encontrados: Vec<Movido>,
    /// De los que volvieron, cuántos habían cambiado desde que se ordenaron.
    pub cambiados: usize,
    /// Los que se saltaron, con el motivo.
    pub saltados: Vec<Saltado>,
    /// Los que no se pudieron devolver.
    pub fallos: Vec<Fallo>,
    /// Archivos que quedan por devolver.
    pub pendientes: usize,
    /// Subcarpetas que se volvieron a crear.
    pub carpetas_recreadas: Vec<String>,
    /// Carpetas que se quitaron por quedar vacías.
    pub carpetas_borradas: Vec<String>,
    /// Operaciones deshechas (del todo o en parte).
    pub ids: Vec<String>,
    /// Operaciones que no se pudieron deshacer, y por qué.
    pub errores: Vec<(String, Error)>,
    /// Los archivos volvieron, pero no se pudo actualizar el historial.
    pub error_historial: Option<String>,
    /// Si la persona pidió detenerse o se desconectó el disco.
    pub incompleta: bool,
}

impl Devolucion {
    /// Si volvió todo lo que se podía devolver.
    pub fn completa(&self) -> bool {
        self.pendientes == 0 && self.errores.is_empty() && !self.incompleta
    }

    fn sumar(&mut self, id: String, carpetas: usize, r: Reversion) {
        self.ids.push(id);
        self.carpetas += carpetas;
        self.restaurados += r.restaurados.len();
        self.ya_estaban += r.ya_estaban;
        self.cambiados += r.cambiados;
        self.pendientes += r.pendientes.len();
        self.incompleta |= r.incompleta;
        self.renombrados.extend(r.renombrados);
        self.no_encontrados.extend(r.no_encontrados);
        self.saltados.extend(r.saltados);
        self.fallos.extend(r.fallos);
        self.carpetas_recreadas.extend(r.carpetas_recreadas);
        self.carpetas_borradas.extend(r.carpetas_borradas);
    }
}

/// Deshace varias operaciones, de la más nueva a la más vieja, y actualiza el historial.
/// Los IDs tienen que ser exactos.
///
/// Si una no se puede deshacer, las demás igual se intentan, salvo las que dependan de ella.
/// Devuelve [`Error::Ocupado`] si otra ventana está moviendo archivos.
pub fn deshacer_ids(
    ids: &[String],
    opciones: OpcionesDeshacer,
    seguimiento: &mut Seguimiento,
) -> Resultado<Devolucion> {
    let bloqueo = Bloqueo::tomar(&historial::directorio_base()?, ESPERA_BLOQUEO)?;
    // Una que se cortó pudo haber vuelto a mover archivos de estas.
    historial::recuperar_con(&bloqueo)?;
    let mut res = Devolucion::default();
    let mut registros: Vec<Registro> = Vec::new();
    let mut unicos: Vec<&String> = ids.iter().collect();
    unicos.sort();
    unicos.dedup();
    for id in unicos {
        match historial::cargar_exacto(id) {
            Ok(r) if r.deshecha => res.errores.push((
                id.clone(),
                Error::OperacionInvalida(format!("La operación {id} ya fue deshecha.")),
            )),
            Ok(r) => registros.push(r),
            Err(e) => res.errores.push((id.clone(), e)),
        }
    }
    registros.sort_by(|a, b| (&b.fecha, &b.id).cmp(&(&a.fecha, &a.id)));
    let total: usize = registros.iter().map(|r| r.movimientos.len()).sum();
    let raices: HashSet<Option<String>> = registros.iter().map(|r| r.raiz.clone()).collect();
    // Leerlo de nuevo para cada una tardaría: puede haber miles.
    let mut todas = historial::listar()?;
    let mut hechos = 0;
    let mut de_vuelta: Vec<PathBuf> = Vec::new();
    for mut registro in registros {
        if res.incompleta || (seguimiento.detener)() {
            res.incompleta = true;
            res.pendientes += registro.movimientos.len();
            continue;
        }
        let id = registro.id.clone().unwrap_or_default();
        if let Some(e) = bloqueada(&todas, &id, |_| true) {
            res.pendientes += registro.movimientos.len();
            res.errores.push((id, e));
            continue;
        }
        let de_esta = registro.movimientos.len();
        let r = {
            let externo = &mut *seguimiento.avance;
            let mut avance = |n: usize, _: usize| externo(hechos + n, total);
            nucleo::deshacer_con(
                &registro,
                opciones,
                &mut Seguimiento {
                    avance: &mut avance,
                    detener: seguimiento.detener,
                },
            )
        };
        hechos += de_esta;
        let r = match r {
            Ok(r) => r,
            Err(e) => {
                res.pendientes += de_esta;
                res.errores.push((id, e));
                continue;
            }
        };
        de_vuelta.extend(los_que_volvieron(&registro, &r));
        let carpetas = carpetas_que_volvieron(&registro, &r);
        if let Err(e) = historial::marcar_deshecho(&mut registro, &r) {
            res.error_historial = Some(e.to_string());
        }
        if let Some(t) = todas.iter_mut().find(|t| t.id == registro.id) {
            *t = registro;
        }
        res.sumar(id, carpetas, r);
    }
    res.carpetas_borradas.extend(quitar_restos(&raices));
    automatico::respetar(&de_vuelta, &bloqueo);
    Ok(res)
}

/// Devuelve a su lugar un solo archivo, el que la operación `id` dejó en `destino`. El resto
/// de la operación queda como está y se puede deshacer después.
pub fn devolver_uno(id: &str, destino: &Path, opciones: OpcionesDeshacer) -> Resultado<Devolucion> {
    let bloqueo = Bloqueo::tomar(&historial::directorio_base()?, ESPERA_BLOQUEO)?;
    historial::recuperar_con(&bloqueo)?;
    let mut registro = historial::cargar_exacto(id)?;
    let es = |m: &Movido| Path::new(&m.destino) == destino;
    let Some(i) = registro
        .movimientos
        .iter()
        .position(es)
        .filter(|_| !registro.deshecha)
    else {
        return Err(Error::OperacionInvalida(
            "Ese archivo ya se había devuelto.".into(),
        ));
    };
    if let Some(e) = bloqueada(&historial::listar()?, id, es) {
        return Err(e);
    }
    // El motor deshace operaciones enteras: se le da una con este solo archivo.
    let mut resto = mem::take(&mut registro.movimientos);
    registro.movimientos = vec![resto.remove(i)];
    let borradas = mem::take(&mut registro.carpetas_borradas);
    let mut r = nucleo::deshacer_con(
        &registro,
        opciones,
        &mut Seguimiento {
            avance: &mut |_, _| {},
            detener: &|| false,
        },
    )?;
    let de_vuelta = los_que_volvieron(&registro, &r);
    let carpetas = carpetas_que_volvieron(&registro, &r);
    let este = mem::take(&mut r.pendientes);
    resto.splice(i..i, este.iter().cloned());
    r.pendientes = resto;
    registro.carpetas_borradas = borradas;
    let mut res = Devolucion::default();
    if let Err(e) = historial::marcar_deshecho(&mut registro, &r) {
        res.error_historial = Some(e.to_string());
    }
    r.pendientes = este;
    res.sumar(id.to_string(), carpetas, r);
    res.carpetas_borradas
        .extend(quitar_restos(&HashSet::from([registro.raiz])));
    automatico::respetar(&de_vuelta, &bloqueo);
    Ok(res)
}

/// Dónde quedaron los archivos que volvieron, también si volvieron en un intento anterior.
fn los_que_volvieron(registro: &Registro, r: &Reversion) -> Vec<PathBuf> {
    let otros: HashSet<&str> = r
        .pendientes
        .iter()
        .chain(&r.no_encontrados)
        .chain(&r.renombrados)
        .map(|m| m.destino.as_str())
        .collect();
    registro
        .movimientos
        .iter()
        .filter(|m| !m.carpeta && !otros.contains(m.destino.as_str()))
        .chain(&r.renombrados)
        .map(|m| PathBuf::from(&m.origen))
        .collect()
}

/// De lo que volvió, cuántas son carpetas enteras.
fn carpetas_que_volvieron(registro: &Registro, r: &Reversion) -> usize {
    let cuantas = |v: &[Movido]| v.iter().filter(|m| m.carpeta).count();
    let siguen = cuantas(&r.pendientes) + cuantas(&r.no_encontrados);
    cuantas(&registro.movimientos).saturating_sub(siguen)
}

/// Si se deshace primero la operación que creó una carpeta y después otra que también la
/// usó, al terminar la carpeta queda vacía y ya no es de nadie: se quita ahora.
fn quitar_restos(raices: &HashSet<Option<String>>) -> Vec<String> {
    let mut quitadas = Vec::new();
    for mut r in historial::listar().unwrap_or_default() {
        if !r.deshecha || r.carpetas_creadas.is_empty() || !raices.contains(&r.raiz) {
            continue;
        }
        let q = nucleo::quitar_vacias(&r.carpetas_creadas);
        if !q.is_empty() {
            r.carpetas_creadas.retain(|c| !q.contains(c));
            let _ = historial::actualizar(&r);
            quitadas.extend(q);
        }
    }
    quitadas
}

/// Error si quedan operaciones más nuevas de las que dependen esos archivos.
fn bloqueada(registros: &[Registro], id: &str, cuales: impl Fn(&Movido) -> bool) -> Option<Error> {
    let otras = dependientes_en(registros, id, cuales);
    let ultima = otras.first()?;
    Some(Error::OperacionInvalida(format!(
        "Una operación más nueva volvió a mover algunos de estos archivos. Deshacé primero la \
         {ultima}."
    )))
}
