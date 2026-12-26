//! Mover de verdad lo que dice un plan.

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;

use organizador_sistema::archivos::en_uso;

use super::nombres::siguiente_libre;
use super::{
    a_texto, deshacer::raiz_disponible, es_symlink, lexists, mover_archivo, sigue_igual, strerror,
    Fallo, Huella, Movido, Movimiento, Plan, Seguimiento, ESPERA_BLOQUEO,
};
use crate::disco::Bloqueo;
use crate::error::{Error, Resultado};
use crate::historial::{self, Corte, Diario, Registro, TipoOperacion};
use crate::textos::{clase_de, ClaseFallo, Problema};

/// Cuánto esperar antes de volver a probar con los archivos que estaban en uso. Suele ser
/// el antivirus o el indexador, que los sueltan enseguida.
const PAUSA_EN_USO: Duration = Duration::from_millis(400);

/// Cuántas veces buscar otro nombre si justo aparece alguien que lo ocupa.
const MAX_INTENTOS: usize = 100;

type Mover<'m> = dyn FnMut(&Path, &Path) -> io::Result<()> + 'm;

/// Cómo aplicar un plan.
#[derive(Default)]
pub struct Ejecucion<'a> {
    /// Guardar la operación en el historial, para poder deshacerla.
    pub guardar: bool,
    /// Qué tipo de operación es.
    pub tipo: TipoOperacion,
    /// Identifica las que se hacen juntas.
    pub lote: Option<String>,
    /// Avance y pedido de detenerse.
    pub seguimiento: Option<Seguimiento<'a>>,
    /// El bloqueo de las operaciones, si quien llama ya lo tiene tomado.
    pub bloqueo: Option<&'a Bloqueo>,
}

/// Ejecuta el plan y devuelve el registro de la operación.
///
/// - Nunca sobrescribe: si el destino apareció mientras tanto, usa `nombre (n).ext`.
/// - Si un movimiento falla, sigue con el resto y lo anota en `fallos`.
/// - Solo lo realmente movido queda en `movimientos` (y en el historial).
///
/// Con `guardar`, el historial se escribe **antes** de mover: si no se puede, no se mueve
/// nada y devuelve [`Error::SinHistorial`].
pub fn aplicar(plan: &Plan, guardar: bool) -> Resultado<Registro> {
    ejecutar(
        plan,
        Ejecucion {
            guardar,
            ..Ejecucion::default()
        },
    )
}

/// Igual que [`aplicar`], con todas las opciones.
pub fn ejecutar(plan: &Plan, e: Ejecucion) -> Resultado<Registro> {
    aplicar_con(plan, e, &mut mover_archivo)
}

/// Igual que [`ejecutar`], con la función que mueve cada archivo reemplazable (sirve para
/// simular fallos en pruebas).
#[doc(hidden)]
pub fn aplicar_con(plan: &Plan, e: Ejecucion, mover: &mut Mover<'_>) -> Resultado<Registro> {
    let mut registro = Registro {
        fecha: historial::ahora_iso(),
        raiz: Some(a_texto(&plan.raiz)),
        modo: Some(plan.modo.as_str().to_string()),
        recursivo: plan.recursivo,
        avisos: plan.avisos.clone(),
        version: Some(env!("CARGO_PKG_VERSION").to_string()),
        tipo: e.tipo,
        lote: e.lote,
        ..Registro::default()
    };
    if plan.movimientos.is_empty() {
        return Ok(registro);
    }
    let (_bloqueo, diario) = if e.guardar {
        let (b, d) = preparar(plan, &mut registro, e.bloqueo)?;
        (b, Some(d))
    } else {
        (None, None)
    };
    let mut obra = Obra {
        plan,
        registro,
        diario,
        mover,
        seguimiento: e.seguimiento,
        listas: HashSet::new(),
        en_uso: Vec::new(),
    };
    obra.mover_todo();
    obra.ordenar_carpetas();
    Ok(obra.terminar())
}

/// Toma el bloqueo, si no viene `tomado`, y escribe el diario. Después de esto ya se puede
/// mover.
fn preparar(
    plan: &Plan,
    registro: &mut Registro,
    tomado: Option<&Bloqueo>,
) -> Resultado<(Option<Bloqueo>, Diario)> {
    let sin_historial = |e| match e {
        Error::Io(e) => Error::SinHistorial(strerror(&e)),
        e => e,
    };
    let propio = match tomado {
        Some(_) => None,
        None => {
            let base = historial::directorio_base()?;
            Some(Bloqueo::tomar(&base, ESPERA_BLOQUEO).map_err(sin_historial)?)
        }
    };
    // Si otra operación se cortó, hay que anotar qué llegó a mover antes de volver a mover
    // esos archivos: después ya no se sabría.
    if let Some(b) = tomado.or(propio.as_ref()) {
        historial::recuperar_con(b).map_err(sin_historial)?;
    }
    // Mientras se esperaba pudo terminar otra, que tiene que figurar como anterior.
    registro.fecha = historial::ahora_iso();
    let mut previsto = Registro {
        movimientos: plan.iter().map(|m| movido(plan, m, &m.destino)).collect(),
        ..registro.clone()
    };
    let diario = Diario::abrir(&mut previsto, &carpetas_por_crear(plan))?;
    registro.id = previsto.id;
    Ok((propio, diario))
}

fn movido(plan: &Plan, m: &Movimiento, destino: &Path) -> Movido {
    Movido {
        origen: a_texto(&m.origen),
        destino: a_texto(destino),
        tamano: (!m.es_carpeta).then_some(m.huella.tamano),
        mtime_ms: (!m.es_carpeta).then_some(m.huella.mtime_ms),
        categoria: Some(m.categoria.clone()),
        carpeta: m.es_carpeta,
        igual_a: plan.testigos.get(&m.origen).map(|(r, _)| a_texto(r)),
    }
}

/// Si lo que se va a mover está en su lugar, aunque haya cambiado por dentro.
fn sigue_ahi(m: &Movimiento) -> bool {
    fs::symlink_metadata(&m.origen).is_ok_and(|x| es_lo_mismo(m, &x))
}

/// Si es un archivo o una carpeta, como cuando se hizo el plan.
fn es_lo_mismo(m: &Movimiento, ahora: &fs::Metadata) -> bool {
    if m.es_carpeta {
        ahora.is_dir()
    } else {
        ahora.is_file()
    }
}

/// Carpetas de destino que todavía no existen (con sus carpetas de arriba).
fn carpetas_por_crear(plan: &Plan) -> Vec<String> {
    let mut vistas: HashSet<&Path> = HashSet::new();
    let mut faltan: BTreeSet<String> = BTreeSet::new();
    for m in plan {
        let mut d = m.destino.parent();
        while let Some(p) = d {
            if p == plan.raiz || !vistas.insert(p) {
                break;
            }
            // Si es un archivo, se va a ir antes: el plan los pone primero.
            if !p.is_dir() {
                faltan.insert(a_texto(p));
            }
            d = p.parent();
        }
    }
    faltan.into_iter().collect()
}

/// Una operación mientras se está haciendo.
struct Obra<'a, 's, 'm> {
    plan: &'a Plan,
    registro: Registro,
    diario: Option<Diario>,
    mover: &'a mut Mover<'m>,
    seguimiento: Option<Seguimiento<'s>>,
    /// Carpetas de destino que ya se comprobó que existen.
    listas: HashSet<&'a Path>,
    /// Movimientos que fallaron porque otro programa tenía abierto el archivo.
    en_uso: Vec<Range<usize>>,
}

impl<'a> Obra<'a, '_, '_> {
    fn mover_todo(&mut self) {
        let total = self.plan.len();
        let mut i = 0;
        while i < total {
            if self.seguimiento.as_ref().is_some_and(|s| (s.detener)()) {
                self.cortar(Corte::Detenida);
                break;
            }
            let tramo = self.tramo(i);
            i = tramo.end;
            match self.mover_tramo(tramo.clone()) {
                Ok(()) => {}
                Err((_, e)) if en_uso(&e) => self.en_uso.push(tramo.clone()),
                Err((cual, e)) => {
                    let clase = self.anotar_fallo(tramo.clone(), cual, &e);
                    let se_fue =
                        clase == ClaseFallo::Desconectado && !raiz_disponible(&self.plan.raiz);
                    if se_fue {
                        self.cortar(Corte::Interrumpida);
                        return;
                    }
                }
            }
            if let Some(s) = &mut self.seguimiento {
                (s.avance)(i, total);
            }
        }
        if self.en_uso.is_empty() {
            return;
        }
        std::thread::sleep(PAUSA_EN_USO);
        for tramo in std::mem::take(&mut self.en_uso) {
            if let Err((cual, e)) = self.mover_tramo(tramo.clone()) {
                self.anotar_fallo(tramo, cual, &e);
            }
        }
    }

    fn cortar(&mut self, corte: Corte) {
        self.registro.corte = Some(corte);
        self.registro.planificados = self.plan.len();
    }

    /// Los movimientos que tienen que hacerse juntos a partir de `i`.
    fn tramo(&self, i: usize) -> Range<usize> {
        let movs = &self.plan.movimientos;
        let Some(g) = movs[i].grupo else {
            return i..i + 1;
        };
        let largo = movs[i..].iter().take_while(|m| m.grupo == Some(g)).count();
        i..i + largo
    }

    /// Mueve un archivo, o todos los de un grupo. Si uno del grupo no se puede mover, los
    /// demás vuelven: separados no sirven. El error dice cuál falló.
    fn mover_tramo(&mut self, tramo: Range<usize>) -> Result<(), (usize, io::Error)> {
        let mut hechos: Vec<Movido> = Vec::with_capacity(tramo.len());
        for i in tramo {
            match self.mover_uno(i) {
                Ok(m) => hechos.push(m),
                Err(e) => {
                    for m in hechos.into_iter().rev() {
                        let (o, d) = (Path::new(&m.origen), Path::new(&m.destino));
                        if (self.mover)(d, o).is_err() {
                            self.registro.movimientos.push(m); // quedó movido: que se sepa
                        }
                    }
                    return Err((i, e));
                }
            }
        }
        self.registro.movimientos.append(&mut hechos);
        Ok(())
    }

    /// Crea la carpeta de destino si hace falta.
    fn asegurar(&mut self, carpeta: &'a Path) -> io::Result<()> {
        if !self.listas.contains(carpeta) {
            crear_dirs(carpeta, &mut self.registro.carpetas_creadas)?;
            self.listas.insert(carpeta);
        }
        Ok(())
    }

    fn mover_uno(&mut self, i: usize) -> io::Result<Movido> {
        let m = &self.plan.movimientos[i];
        let meta = fs::symlink_metadata(&m.origen)?;
        if !es_lo_mismo(m, &meta) {
            return Err(Problema(ClaseFallo::NoEsta).into());
        }
        let testigo = self.plan.testigos.get(&m.origen);
        if (!m.es_carpeta && !Huella::de(&meta).coincide(&m.huella))
            || testigo.is_some_and(|(ruta, huella)| !sigue_igual(ruta, huella))
        {
            return Err(Problema(ClaseFallo::Cambio).into());
        }
        let padre = m.destino.parent().unwrap_or(Path::new(""));
        self.asegurar(padre)?;
        let mut destino = m.destino.clone();
        let mut intentos = 0;
        loop {
            let e = match (self.mover)(&m.origen, &destino) {
                Ok(()) => return Ok(movido(self.plan, m, &destino)),
                Err(e) => e,
            };
            intentos += 1;
            if intentos > MAX_INTENTOS {
                return Err(e);
            }
            if e.kind() == io::ErrorKind::AlreadyExists {
                if m.grupo.is_some() {
                    return Err(Problema(ClaseFallo::Cambio).into());
                }
                // Apareció otro con ese nombre después de planificar.
                destino = siguiente_libre(&m.destino);
                if let Some(d) = &mut self.diario {
                    d.desvio(i, &a_texto(&destino))?;
                }
            } else if m.es_carpeta && cfg!(windows) && e.kind() == io::ErrorKind::PermissionDenied {
                // Windows no deja mover una carpeta si algo de adentro está abierto.
                return Err(Problema(ClaseFallo::Abierto).into());
            } else if e.kind() == io::ErrorKind::NotFound && !padre.is_dir() {
                // Borraron la carpeta de destino mientras se ordenaba.
                self.listas.remove(padre);
                self.asegurar(padre)?;
            } else {
                return Err(e);
            }
        }
    }

    fn anotar_fallo(&mut self, tramo: Range<usize>, cual: usize, e: &io::Error) -> ClaseFallo {
        let esta = |i: usize| sigue_ahi(&self.plan.movimientos[i]);
        let (clase, porque) = match clase_de(e) {
            // Si falta la carpeta entera, nadie borró este archivo: se desconectó el disco.
            ClaseFallo::NoEsta if !raiz_disponible(&self.plan.raiz) => {
                let c = ClaseFallo::Desconectado;
                (c, c.explicacion().to_string())
            }
            // El archivo está: lo que no apareció es el lugar adonde iba.
            ClaseFallo::NoEsta if esta(cual) => {
                (ClaseFallo::Otro, "no se encontró adónde moverlo".into())
            }
            c => (c, strerror(e)),
        };
        // Uno del grupo que no pudo volver ya se contó entre los que se movieron.
        let varios = tramo.len() > 1;
        let se_movio =
            |r: &Registro, origen: &str| varios && r.movimientos.iter().any(|m| m.origen == origen);
        for i in tramo {
            let origen = a_texto(&self.plan.movimientos[i].origen);
            if se_movio(&self.registro, &origen) {
                continue;
            }
            let (error, clase) = match clase {
                _ if i == cual => (porque.clone(), clase),
                // De los que iban con él, los que siguen ahí no se fueron: se los puede ordenar.
                ClaseFallo::NoEsta if esta(i) => (
                    "va junto con otro que ya no está".to_string(),
                    ClaseFallo::Cambio,
                ),
                _ => ("va junto con otro que no se pudo mover".to_string(), clase),
            };
            self.registro.fallos.push(Fallo {
                origen,
                destino: None,
                error,
                clase: Some(clase),
            });
        }
        clase
    }

    /// Quita las carpetas que quedaron vacías: las de destino que no se usaron y, si
    /// corresponde, las de origen.
    fn ordenar_carpetas(&mut self) {
        let quitadas: HashSet<String> = quitar_vacias(&self.registro.carpetas_creadas)
            .into_iter()
            .collect();
        self.registro
            .carpetas_creadas
            .retain(|c| !quitadas.contains(c));
        if !self.plan.limpiar {
            return;
        }
        let candidatas = self.carpetas_de_origen();
        if candidatas.is_empty() {
            return;
        }
        if let Some(d) = &mut self.diario {
            // Sin anotarlo no se podrían volver a crear al deshacer: mejor dejarlas.
            if d.vaciar(&candidatas).is_err() {
                return;
            }
        }
        self.registro.carpetas_borradas = quitar_vacias(&candidatas);
    }

    fn carpetas_de_origen(&self) -> Vec<String> {
        let raiz = &self.plan.raiz;
        let mut candidatas: BTreeSet<String> = BTreeSet::new();
        for m in self.registro.movimientos.iter().filter(|m| !m.carpeta) {
            let mut padre = Path::new(&m.origen).parent();
            while let Some(p) = padre {
                if p == raiz || !p.starts_with(raiz) || !candidatas.insert(a_texto(p)) {
                    break;
                }
                padre = p.parent();
            }
        }
        candidatas.into_iter().collect()
    }

    fn terminar(self) -> Registro {
        let mut registro = self.registro;
        if let Some(d) = self.diario {
            if registro.movimientos.is_empty() {
                d.descartar();
                registro.id = None;
            } else if let Err(e) = d.cerrar(&registro) {
                registro.error_historial = Some(e.to_string());
            }
        }
        registro
    }
}

/// Crea `directorio` y anota en `creadas` cada carpeta realmente creada.
pub(super) fn crear_dirs(directorio: &Path, creadas: &mut Vec<String>) -> io::Result<()> {
    let mut faltantes: Vec<PathBuf> = Vec::new();
    let mut actual = directorio.to_path_buf();
    while !lexists(&actual) {
        faltantes.push(actual.clone());
        match actual.parent() {
            Some(p) if !p.as_os_str().is_empty() => actual = p.to_path_buf(),
            _ => break,
        }
    }
    if !actual.as_os_str().is_empty() && lexists(&actual) && !actual.is_dir() {
        return Err(io::Error::other(
            "hay un archivo que se llama igual que la carpeta adonde tiene que ir",
        ));
    }
    for d in faltantes.iter().rev() {
        match fs::create_dir(d) {
            Ok(()) => creadas.push(a_texto(d)),
            // Otro programa la creó en este instante.
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && d.is_dir() => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Intenta `rmdir` (solo funciona si está vacía), de la más profunda a la más alta.
///
/// Devuelve las que se eliminaron. Nunca borra archivos.
pub(crate) fn quitar_vacias<S: AsRef<str>>(rutas: &[S]) -> Vec<String> {
    let unicas: BTreeSet<&str> = rutas.iter().map(AsRef::as_ref).collect();
    let mut orden: Vec<&str> = unicas.into_iter().collect();
    orden.sort_by_key(|r| std::cmp::Reverse(Path::new(r).components().count()));
    let mut quitadas = Vec::new();
    for r in orden {
        let p = Path::new(r);
        if es_symlink(p) || !p.is_dir() {
            continue;
        }
        if fs::remove_dir(p).is_ok() {
            quitadas.push(r.to_string());
        }
    }
    quitadas
}
