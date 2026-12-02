//! Capa de alto nivel pensada para una interfaz gráfica (sin dependencias de ventanas).
//!
//! Reutiliza [`crate::nucleo`] e [`crate::historial`]: acá solo se arman
//! estructuras de datos y textos listos para mostrar. Todo es `Send`, así que
//! se puede llamar desde un hilo de trabajo.
//!
//! Flujo típico:
//! 1. [`planificar_carpetas`] -> [`ResultadoPlanes`] (planes, errores y avisos).
//! 2. [`construir_arbol`] -> árbol de vista previa ([`Nodo`]).
//! 3. [`aplicar_planes`] (o [`aplicar_planes_con_progreso`]) -> [`ResumenAplicacion`].
//! 4. [`deshacer_ultimo`] / [`deshacer_por_id`] -> [`ResultadoDeshacer`].
//! 5. [`filas_historial`] -> [`FilaHistorial`] para la tabla del historial.

use std::collections::HashSet;
use std::path::Path;

use crate::error::{Error, Resultado};
use crate::historial::{self, Registro};
use crate::nucleo::{self, Fallo, Modo, Opciones, Plan, Saltado};
use crate::unicode::casefold;

/// Etiquetas para mostrar cada modo en una lista desplegable: (texto, modo).
pub const ETIQUETAS_MODO: [(&str, Modo); 3] = [
    ("Tipo", Modo::Tipo),
    ("Fecha", Modo::Fecha),
    ("Tipo y año", Modo::TipoFecha),
];

/// `"1 archivo"` / `"2 archivos"`.
pub fn plural(n: usize, singular: &str, plural_: &str) -> String {
    format!("{} {}", n, if n == 1 { singular } else { plural_ })
}

// ------------------------------------------------------------- planificación

/// Planes calculados para varias carpetas, más lo que salió mal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResultadoPlanes {
    /// Un plan por carpeta válida (sin repetidas), en el orden pedido.
    pub planes: Vec<Plan>,
    /// Mensajes de las carpetas inválidas (no existen, son del sistema, etc.).
    pub errores: Vec<String>,
}

impl ResultadoPlanes {
    /// Total de archivos a mover entre todos los planes.
    pub fn total(&self) -> usize {
        self.planes.iter().map(|p| p.len()).sum()
    }

    /// Avisos de todos los planes juntos.
    pub fn avisos(&self) -> Vec<String> {
        self.planes
            .iter()
            .flat_map(|p| p.avisos.iter().cloned())
            .collect()
    }
}

/// Planifica cada carpeta. Las inválidas van a `errores`; las repetidas se ignoran.
pub fn planificar_carpetas<P: AsRef<Path>>(
    carpetas: &[P],
    modo: Modo,
    opciones: &Opciones,
) -> ResultadoPlanes {
    let mut res = ResultadoPlanes::default();
    let mut vistas: HashSet<String> = HashSet::new();
    for carpeta in carpetas {
        match nucleo::planificar(carpeta, modo, opciones) {
            Ok(plan) => {
                let clave = casefold(&plan.raiz.to_string_lossy());
                if vistas.insert(clave) {
                    res.planes.push(plan);
                }
            }
            Err(e) => res.errores.push(e.to_string()),
        }
    }
    res
}

// --------------------------------------------------------- árbol de vista previa

/// Tipo de [`Nodo`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoNodo {
    /// Carpeta que se organiza.
    Raiz,
    /// Carpeta de destino (con el conteo de archivos).
    Grupo,
    /// Un archivo: `texto` es el origen y `destino` la ruta final (relativa a la raíz).
    Archivo,
}

impl TipoNodo {
    /// Nombre usado en la versión Python (`raiz`, `grupo`, `archivo`).
    pub fn as_str(self) -> &'static str {
        match self {
            TipoNodo::Raiz => "raiz",
            TipoNodo::Grupo => "grupo",
            TipoNodo::Archivo => "archivo",
        }
    }
}

/// Nodo del árbol de vista previa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nodo {
    /// Tipo de nodo.
    pub tipo: TipoNodo,
    /// Texto listo para mostrar.
    pub texto: String,
    /// Solo en archivos: destino relativo a la raíz (con `/`).
    pub destino: String,
    /// Hijos (grupos bajo la raíz, archivos bajo cada grupo).
    pub hijos: Vec<Nodo>,
}

fn posix(p: &Path) -> String {
    let s = p.to_string_lossy();
    if cfg!(windows) {
        s.replace('\\', "/")
    } else {
        s.into_owned()
    }
}

fn rel(ruta: &Path, base: &Path) -> String {
    match ruta.strip_prefix(base) {
        Ok(r) => {
            let s = posix(r);
            if s.is_empty() {
                ".".to_string()
            } else {
                s
            }
        }
        Err(_) => posix(ruta),
    }
}

/// Carpeta raíz -> carpeta de destino (con conteo) -> archivo (origen -> destino).
///
/// Los grupos se ordenan sin distinguir mayúsculas (`str.casefold`).
pub fn construir_arbol(planes: &[Plan]) -> Vec<Nodo> {
    let mut arbol = Vec::new();
    for plan in planes {
        let mut raiz = Nodo {
            tipo: TipoNodo::Raiz,
            texto: format!(
                "{}  ({})",
                plan.raiz.display(),
                plural(plan.len(), "archivo", "archivos")
            ),
            destino: String::new(),
            hijos: Vec::new(),
        };
        // Grupos en orden de inserción (como el dict de Python).
        let mut grupos: Vec<(String, Nodo)> = Vec::new();
        for m in plan {
            let destino_rel = rel(&m.destino, &plan.raiz);
            let padre = m.destino.parent().unwrap_or(Path::new(""));
            let clave = rel(padre, &plan.raiz);
            let idx = match grupos.iter().position(|(k, _)| *k == clave) {
                Some(i) => i,
                None => {
                    grupos.push((
                        clave.clone(),
                        Nodo {
                            tipo: TipoNodo::Grupo,
                            texto: clave,
                            destino: String::new(),
                            hijos: Vec::new(),
                        },
                    ));
                    grupos.len() - 1
                }
            };
            grupos[idx].1.hijos.push(Nodo {
                tipo: TipoNodo::Archivo,
                texto: rel(&m.origen, &plan.raiz),
                destino: destino_rel,
                hijos: Vec::new(),
            });
        }
        grupos.sort_by_cached_key(|(k, _)| casefold(k)); // estable
        for (_, mut g) in grupos {
            g.texto = format!(
                "{}  ({})",
                g.texto,
                plural(g.hijos.len(), "archivo", "archivos")
            );
            raiz.hijos.push(g);
        }
        arbol.push(raiz);
    }
    arbol
}

// ----------------------------------------------------------------- aplicación

/// Resultado de aplicar varios planes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResumenAplicacion {
    /// Un registro por plan aplicado (ya guardado en el historial si movió algo).
    pub registros: Vec<Registro>,
    /// Planes que no se pudieron aplicar (por ejemplo, no se pudo escribir el historial).
    pub errores: Vec<String>,
}

impl ResumenAplicacion {
    /// Total de archivos movidos.
    pub fn movidos(&self) -> usize {
        self.registros.iter().map(|r| r.movimientos.len()).sum()
    }

    /// Todos los movimientos que fallaron.
    pub fn fallos(&self) -> Vec<&Fallo> {
        self.registros
            .iter()
            .flat_map(|r| r.fallos.iter())
            .collect()
    }

    /// Resumen de una línea, por ejemplo `Se movieron 3 archivos.`
    pub fn mensaje(&self) -> String {
        let mut texto = format!(
            "Se movieron {}.",
            plural(self.movidos(), "archivo", "archivos")
        );
        let n = self.fallos().len();
        if n > 0 {
            texto.push_str(&format!(
                " No se pudieron mover {}.",
                plural(n, "archivo", "archivos")
            ));
        }
        texto
    }

    /// Una línea por cada fallo y por cada error.
    pub fn detalles(&self) -> Vec<String> {
        let mut lineas: Vec<String> = self
            .fallos()
            .iter()
            .map(|f| format!("No se pudo mover '{}': {}", f.origen, f.error))
            .collect();
        lineas.extend(self.errores.iter().cloned());
        lineas
    }
}

/// Aplica cada plan no vacío (quedan guardados en el historial).
pub fn aplicar_planes(planes: &[Plan]) -> ResumenAplicacion {
    aplicar_planes_con_progreso(planes, &mut |_, _| {})
}

/// Igual que [`aplicar_planes`], avisando el avance: `progreso(hechos, total)`
/// cuenta los archivos procesados (movidos o fallidos) sobre el total de todos
/// los planes. No cambia el resultado.
pub fn aplicar_planes_con_progreso(
    planes: &[Plan],
    progreso: &mut dyn FnMut(usize, usize),
) -> ResumenAplicacion {
    let mut res = ResumenAplicacion::default();
    let total: usize = planes.iter().map(|p| p.len()).sum();
    let mut previos = 0usize;
    for plan in planes {
        if plan.is_empty() {
            continue;
        }
        let base = previos;
        let r = nucleo::aplicar_con_progreso(plan, true, &mut |h, _| progreso(base + h, total));
        previos += plan.len();
        match r {
            Ok(reg) => res.registros.push(reg),
            Err(Error::Io(e)) => res.errores.push(format!(
                "No se pudo ordenar '{}': {}",
                plan.raiz.display(),
                nucleo::strerror(&e)
            )),
            Err(e) => res.errores.push(e.to_string()),
        }
    }
    res
}

/// Re-planifica en el momento y aplica: nunca se ejecuta un plan viejo.
pub fn planificar_y_aplicar<P: AsRef<Path>>(
    carpetas: &[P],
    modo: Modo,
    opciones: &Opciones,
) -> (ResultadoPlanes, ResumenAplicacion) {
    let planes = planificar_carpetas(carpetas, modo, opciones);
    let resumen = aplicar_planes(&planes.planes);
    (planes, resumen)
}

// -------------------------------------------------------------------- deshacer

/// Resultado de deshacer una operación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoDeshacer {
    /// ID de la operación revertida.
    pub id: String,
    /// Archivos devueltos a su lugar.
    pub restaurados: usize,
    /// Movimientos que se saltearon (con su motivo).
    pub saltados: Vec<Saltado>,
    /// Errores al restaurar.
    pub fallos: Vec<Fallo>,
}

impl ResultadoDeshacer {
    /// Resumen de una línea, por ejemplo `Se restauraron 2 archivos; se saltearon 1.`
    pub fn mensaje(&self) -> String {
        let mut texto = format!(
            "Se restauraron {}",
            plural(self.restaurados, "archivo", "archivos")
        );
        if !self.saltados.is_empty() {
            texto.push_str(&format!("; se saltearon {}", self.saltados.len()));
        }
        if !self.fallos.is_empty() {
            texto.push_str(&format!("; fallaron {}", self.fallos.len()));
        }
        texto.push('.');
        texto
    }

    /// Una línea por cada salto y por cada fallo.
    pub fn detalles(&self) -> Vec<String> {
        let mut lineas: Vec<String> = self
            .saltados
            .iter()
            .map(|s| format!("Se salteó '{}' ({}).", s.origen, s.motivo))
            .collect();
        lineas.extend(
            self.fallos
                .iter()
                .map(|f| format!("Error en '{}': {}", f.origen, f.error)),
        );
        lineas
    }
}

/// Deshace `registro` y actualiza el historial.
///
/// `Error::OperacionInvalida` si ya estaba deshecha.
pub fn deshacer_registro(registro: &mut Registro) -> Resultado<ResultadoDeshacer> {
    let id = registro.id.clone().unwrap_or_default();
    if registro.deshecha {
        return Err(Error::OperacionInvalida(format!(
            "La operación {id} ya fue deshecha."
        )));
    }
    let resultado = nucleo::deshacer(registro);
    historial::marcar_deshecho(registro, &resultado)?;
    Ok(ResultadoDeshacer {
        id,
        restaurados: resultado.restaurados.len(),
        saltados: resultado.saltados,
        fallos: resultado.fallos,
    })
}

/// Revierte la última operación no deshecha; `None` si no hay ninguna.
pub fn deshacer_ultimo() -> Resultado<Option<ResultadoDeshacer>> {
    match historial::ultimo()? {
        Some(mut r) => deshacer_registro(&mut r).map(Some),
        None => Ok(None),
    }
}

/// Revierte la operación con ese ID (o prefijo único).
///
/// `Error::OperacionInvalida` si no existe, es ambiguo o ya estaba deshecha.
pub fn deshacer_por_id(ident: &str) -> Resultado<ResultadoDeshacer> {
    let mut registro = match historial::cargar(ident) {
        Ok(r) => r,
        Err(Error::Historial(m)) => return Err(Error::OperacionInvalida(m)),
        Err(e) => return Err(e),
    };
    deshacer_registro(&mut registro)
}

// ------------------------------------------------------------------ historial

/// Una fila de la tabla del historial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilaHistorial {
    /// ID de la operación.
    pub id: String,
    /// Fecha legible (`dd/mm/aaaa HH:MM`).
    pub fecha: String,
    /// Carpeta organizada (vacío si no se conoce).
    pub carpeta: String,
    /// Archivos que figuran en la operación.
    pub cantidad: usize,
    /// `"Aplicada"` o `"Deshecha"`.
    pub estado: String,
}

/// `datetime.fromisoformat(iso).strftime("%d/%m/%Y %H:%M")`, o `iso` si no se entiende.
fn fecha_legible(iso: &str) -> String {
    match analizar_iso(iso) {
        Some((a, m, d, h, mi)) => format!("{d:02}/{m:02}/{a} {h:02}:{mi:02}"),
        None => iso.to_string(),
    }
}

/// Subconjunto de `datetime.fromisoformat`: fecha `AAAA-MM-DD` o `AAAAMMDD`,
/// separador de un carácter, hora `HH[:MM[:SS[.f]]]` (o compacta) y zona opcional.
fn analizar_iso(s: &str) -> Option<(u32, u32, u32, u32, u32)> {
    let c: Vec<char> = s.chars().collect();
    let num = |t: &[char]| -> Option<u32> {
        if t.is_empty() || !t.iter().all(char::is_ascii_digit) {
            return None;
        }
        t.iter().collect::<String>().parse().ok()
    };
    let (anio, mes, dia, resto): (u32, u32, u32, &[char]) =
        if c.len() >= 10 && c[4] == '-' && c[7] == '-' {
            (num(&c[0..4])?, num(&c[5..7])?, num(&c[8..10])?, &c[10..])
        } else if c.len() >= 8 {
            (num(&c[0..4])?, num(&c[4..6])?, num(&c[6..8])?, &c[8..])
        } else {
            return None;
        };
    chrono::NaiveDate::from_ymd_opt(i32::try_from(anio).ok()?, mes, dia)?;
    if anio == 0 {
        return None;
    }
    if resto.is_empty() {
        return Some((anio, mes, dia, 0, 0));
    }
    let hora = &resto[1..]; // un carácter separador cualquiera
                            // Separa la zona horaria (Z, +HH, -HH:MM...).
    let corte = hora
        .iter()
        .position(|&ch| matches!(ch, 'Z' | 'z' | '+' | '-'))
        .unwrap_or(hora.len());
    let (tiempo, zona) = hora.split_at(corte);
    if !zona.is_empty() && !(zona.len() == 1 && matches!(zona[0], 'Z' | 'z')) {
        let z = &zona[1..];
        let ok = matches!(z.len(), 2 | 4 | 5 | 6 | 8 | 9 | 15 | 16)
            && z.iter()
                .all(|ch| ch.is_ascii_digit() || matches!(ch, ':' | '.'));
        if !ok {
            return None;
        }
    }
    let (hh, mm, ss_resto): (u32, u32, &[char]) = if tiempo.len() >= 5 && tiempo[2] == ':' {
        (num(&tiempo[0..2])?, num(&tiempo[3..5])?, &tiempo[5..])
    } else if tiempo.len() == 2 {
        (num(tiempo)?, 0, &[])
    } else if tiempo.len() >= 4 && tiempo[2] != ':' {
        (num(&tiempo[0..2])?, num(&tiempo[2..4])?, &tiempo[4..])
    } else {
        return None;
    };
    if !ss_resto.is_empty() {
        let seg = if ss_resto[0] == ':' {
            &ss_resto[1..]
        } else {
            ss_resto
        };
        let (entero, frac) = match seg.iter().position(|&ch| ch == '.' || ch == ',') {
            Some(p) => (&seg[..p], Some(&seg[p + 1..])),
            None => (seg, None),
        };
        let s = num(entero)?;
        if entero.len() != 2 || s > 59 {
            return None;
        }
        if let Some(f) = frac {
            num(f)?;
        }
    }
    if hh > 23 || mm > 59 {
        return None;
    }
    Some((anio, mes, dia, hh, mm))
}

/// Operaciones del historial, la más nueva primero.
pub fn filas_historial() -> Resultado<Vec<FilaHistorial>> {
    Ok(historial::listar()?
        .into_iter()
        .rev()
        .map(|r| FilaHistorial {
            id: r.id.clone().unwrap_or_default(),
            fecha: fecha_legible(&r.fecha),
            carpeta: r.raiz.clone().unwrap_or_default(),
            cantidad: r.movimientos.len(),
            estado: if r.deshecha { "Deshecha" } else { "Aplicada" }.to_string(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fechas_legibles() {
        assert_eq!(fecha_legible("2026-01-02T10:05:59"), "02/01/2026 10:05");
        assert_eq!(fecha_legible("2026-01-02 10:05"), "02/01/2026 10:05");
        assert_eq!(fecha_legible("2026-01-02"), "02/01/2026 00:00");
        assert_eq!(
            fecha_legible("2026-01-02T10:05:59.123456"),
            "02/01/2026 10:05"
        );
        assert_eq!(
            fecha_legible("2026-01-02T10:05:59+02:00"),
            "02/01/2026 10:05"
        );
        assert_eq!(fecha_legible("20260102T1005"), "02/01/2026 10:05");
        assert_eq!(fecha_legible("basura"), "basura");
        assert_eq!(fecha_legible(""), "");
        assert_eq!(fecha_legible("2026-13-02T10:05:59"), "2026-13-02T10:05:59");
        assert_eq!(fecha_legible("2026-01-02T25:00"), "2026-01-02T25:00");
    }

    #[test]
    fn tipos_son_send() {
        fn es_send<T: Send>() {}
        es_send::<Plan>();
        es_send::<ResultadoPlanes>();
        es_send::<Nodo>();
        es_send::<ResumenAplicacion>();
        es_send::<ResultadoDeshacer>();
        es_send::<FilaHistorial>();
        es_send::<Registro>();
        es_send::<Error>();
    }
}
