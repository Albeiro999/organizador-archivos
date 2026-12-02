//! Modelo de la aplicación: estado y trabajo en hilos, sin dependencias de ventanas.
//!
//! Todo lo lento (planificar, aplicar, deshacer, leer el historial, el diálogo
//! de carpetas) corre en hilos de `std::thread` y avisa por un canal `mpsc`.
//! La interfaz llama a [`Modelo::tick`] en cada cuadro para recoger resultados
//! y para lanzar la vista previa cuando pasó el tiempo de espera (debounce).
//! Quien dibuja pasa un `despertar` (por ejemplo `ctx.request_repaint()`) que
//! los hilos llaman al terminar. La lógica que mueve archivos vive en
//! `organizador_core::controlador`; acá solo se coordina.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use organizador_core::controlador::{
    aplicar_planes_con_progreso, deshacer_por_id, deshacer_ultimo, filas_historial,
    planificar_carpetas, plural, FilaHistorial, ResumenAplicacion,
};
use organizador_core::nucleo::{norm, Modo, Opciones};

use crate::config::{separar_patrones, Config, PrefTema};
use crate::resumen::Vista;

/// Función que despierta a la interfaz (pide repintar).
pub type Despertar = Arc<dyn Fn() + Send + Sync>;

/// Espera por defecto antes de recalcular la vista previa tras un cambio.
pub const ESPERA_VISTA_PREVIA: Duration = Duration::from_millis(350);

/// Una carpeta agregada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carpeta {
    /// Ruta absoluta.
    pub ruta: PathBuf,
    /// `false` si ya no existe (carpeta recordada de otra sesión).
    pub existe: bool,
    /// Archivos a mover según la última vista previa.
    pub archivos: Option<usize>,
    /// Motivo por el que no se puede ordenar (seguridad, no existe, etc.).
    pub error: Option<String>,
}

impl Carpeta {
    fn nueva(ruta: PathBuf) -> Self {
        let existe = ruta.is_dir();
        Carpeta {
            error: (!existe).then(|| MSG_NO_EXISTE.to_string()),
            ruta,
            existe,
            archivos: None,
        }
    }

    /// Nombre corto para mostrar (último componente de la ruta).
    pub fn nombre(&self) -> String {
        self.ruta
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.ruta.to_string_lossy().into_owned())
    }
}

const MSG_NO_EXISTE: &str = "Esta carpeta ya no existe o no está disponible.";

/// Clase de un [`Aviso`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoAviso {
    /// Salió bien.
    Exito,
    /// Salió bien, pero con detalles a revisar.
    Atencion,
    /// No se pudo.
    Error,
}

/// Mensaje destacado para el usuario (arriba de la vista previa).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aviso {
    /// Clase.
    pub tipo: TipoAviso,
    /// Texto principal.
    pub titulo: String,
    /// Líneas de detalle (fallos, saltos, etc.).
    pub detalles: Vec<String>,
    /// IDs de las operaciones que se pueden deshacer desde este aviso.
    pub deshacer: Vec<String>,
}

/// Qué está haciendo el modelo con los archivos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fase {
    /// Nada en curso.
    Libre,
    /// Moviendo archivos: hechos / total.
    Aplicando {
        /// Archivos procesados.
        hechos: usize,
        /// Total a procesar.
        total: usize,
    },
    /// Devolviendo archivos a su lugar.
    Deshaciendo,
}

/// Resultado agregado de deshacer una o más operaciones.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResumenDeshacer {
    /// Archivos devueltos a su lugar.
    pub restaurados: usize,
    /// Movimientos salteados.
    pub saltados: usize,
    /// Errores.
    pub fallos: usize,
    /// Una línea por salto o error.
    pub detalles: Vec<String>,
}

impl ResumenDeshacer {
    /// Resumen de una línea.
    pub fn mensaje(&self) -> String {
        let mut t = format!(
            "Se restauraron {}",
            plural(self.restaurados, "archivo", "archivos")
        );
        if self.saltados > 0 {
            t.push_str(&format!("; se saltearon {}", self.saltados));
        }
        if self.fallos > 0 {
            t.push_str(&format!("; fallaron {}", self.fallos));
        }
        t.push('.');
        t
    }
}

/// Resultado de planificar cada carpeta: archivos a mover o motivo del rechazo.
type PorCarpeta = Vec<(PathBuf, Result<usize, String>)>;

enum Mensaje {
    Vista {
        version: u64,
        vista: Vista,
        por_carpeta: PorCarpeta,
    },
    Progreso(usize, usize),
    Aplicado {
        resumen: ResumenAplicacion,
        errores: Vec<String>,
    },
    Deshecho(Result<ResumenDeshacer, String>),
    Historial(Result<Vec<FilaHistorial>, String>),
    CarpetaElegida(Option<PathBuf>),
}

/// Estado completo de la aplicación (sin widgets).
pub struct Modelo {
    /// Carpetas agregadas, en orden.
    pub carpetas: Vec<Carpeta>,
    /// Criterio de ordenamiento.
    pub modo: Modo,
    /// Incluir subcarpetas.
    pub recursivo: bool,
    /// Incluir archivos ocultos.
    pub ocultos: bool,
    /// Patrones a excluir, como los escribe la persona.
    pub excluir: String,
    /// Preferencia de tema.
    pub tema: PrefTema,
    /// Última vista previa calculada.
    pub vista: Option<Arc<Vista>>,
    /// Hay un cálculo de vista previa en curso.
    pub calculando: bool,
    /// Qué está pasando con los archivos.
    pub fase: Fase,
    /// Mensaje para mostrar arriba.
    pub aviso: Option<Aviso>,
    /// Operaciones del historial (la más nueva primero); `None` hasta cargarlas.
    pub historial: Option<Vec<FilaHistorial>>,
    /// Error al leer el historial.
    pub error_historial: Option<String>,
    /// Hay un diálogo de carpeta abierto.
    pub dialogo_abierto: bool,
    /// Espera antes de recalcular la vista previa.
    pub espera: Duration,
    version: u64,
    sucio_desde: Option<Instant>,
    config_sucia: bool,
    cargando_historial: bool,
    ruta_config: Option<PathBuf>,
    tx: Sender<Mensaje>,
    rx: Receiver<Mensaje>,
    despertar: Despertar,
}

impl Modelo {
    /// Crea el modelo con la configuración dada. `ruta_config` es dónde se guarda
    /// (`None`: no se guarda nada).
    pub fn nuevo(config: Config, ruta_config: Option<PathBuf>, despertar: Despertar) -> Modelo {
        let (tx, rx) = channel();
        let mut m = Modelo {
            modo: config.modo(),
            recursivo: config.recursivo,
            ocultos: config.incluir_ocultos,
            excluir: config.excluir.clone(),
            tema: config.tema,
            carpetas: Vec::new(),
            vista: None,
            calculando: false,
            fase: Fase::Libre,
            aviso: None,
            historial: None,
            error_historial: None,
            dialogo_abierto: false,
            espera: ESPERA_VISTA_PREVIA,
            version: 0,
            sucio_desde: None,
            config_sucia: false,
            cargando_historial: false,
            ruta_config,
            tx,
            rx,
            despertar,
        };
        for ruta in config.carpetas {
            if !m.carpetas.iter().any(|c| norm(&c.ruta) == norm(&ruta)) {
                m.carpetas.push(Carpeta::nueva(ruta));
            }
        }
        if !m.carpetas.is_empty() {
            m.sucio_desde = Some(Instant::now());
        }
        m
    }

    /// Configuración actual (lo que se guarda).
    pub fn config(&self) -> Config {
        Config {
            carpetas: self.carpetas.iter().map(|c| c.ruta.clone()).collect(),
            modo: self.modo.as_str().to_string(),
            recursivo: self.recursivo,
            incluir_ocultos: self.ocultos,
            excluir: self.excluir.clone(),
            tema: self.tema,
        }
    }

    /// Opciones de planificación actuales.
    pub fn opciones(&self) -> Opciones {
        Opciones {
            recursivo: self.recursivo,
            incluir_ocultos: self.ocultos,
            excluir: separar_patrones(&self.excluir),
        }
    }

    // ------------------------------------------------------------- cambios

    /// Agrega una carpeta. Devuelve el motivo si no se pudo (no es carpeta, repetida).
    pub fn agregar_carpeta(&mut self, ruta: PathBuf) -> Result<(), String> {
        let ruta = std::path::absolute(&ruta).unwrap_or(ruta);
        if !ruta.is_dir() {
            return Err(format!(
                "'{}' no es una carpeta: arrastrá carpetas, no archivos.",
                ruta.display()
            ));
        }
        if self.carpetas.iter().any(|c| norm(&c.ruta) == norm(&ruta)) {
            return Err("Esa carpeta ya está en la lista.".to_string());
        }
        self.carpetas.push(Carpeta::nueva(ruta));
        self.cambio();
        Ok(())
    }

    /// Quita la carpeta número `i`.
    pub fn quitar_carpeta(&mut self, i: usize) {
        if i < self.carpetas.len() {
            self.carpetas.remove(i);
            self.cambio();
        }
    }

    /// Avisa que cambiaron las opciones (modo, interruptores o patrones).
    pub fn cambio(&mut self) {
        self.version += 1;
        self.sucio_desde = Some(Instant::now());
        self.config_sucia = true;
        if self.carpetas.is_empty() {
            self.vista = None;
            self.sucio_desde = None;
        }
    }

    /// Cambia el tema (se guarda, pero no recalcula nada).
    pub fn set_tema(&mut self, tema: PrefTema) {
        if self.tema != tema {
            self.tema = tema;
            self.config_sucia = true;
        }
    }

    // ------------------------------------------------------- ciclo por cuadro

    /// Recoge resultados de los hilos, guarda la configuración si cambió y lanza la
    /// vista previa si corresponde. Devuelve cuánto falta para que haya que volver
    /// a llamarla aunque no pase nada (para el debounce).
    pub fn tick(&mut self) -> Option<Duration> {
        while let Ok(msg) = self.rx.try_recv() {
            self.recibir(msg);
        }
        if self.config_sucia {
            self.config_sucia = false;
            if let Some(ruta) = &self.ruta_config {
                let _ = self.config().guardar(ruta);
            }
        }
        if let Some(desde) = self.sucio_desde {
            if self.calculando || self.fase != Fase::Libre {
                return None; // se reintenta cuando llegue el resultado
            }
            let falta = self.espera.saturating_sub(desde.elapsed());
            if falta.is_zero() {
                self.lanzar_vista_previa();
            } else {
                return Some(falta);
            }
        }
        None
    }

    /// `true` si no hay nada pendiente ni en curso (útil en pruebas).
    pub fn inactivo(&self) -> bool {
        !self.calculando
            && self.sucio_desde.is_none()
            && self.fase == Fase::Libre
            && !self.cargando_historial
            && !self.dialogo_abierto
    }

    fn recibir(&mut self, msg: Mensaje) {
        match msg {
            Mensaje::Vista {
                version,
                vista,
                por_carpeta,
            } => {
                self.calculando = false;
                if version != self.version {
                    return; // quedó vieja: ya hay otro cálculo pendiente
                }
                for c in &mut self.carpetas {
                    c.existe = c.ruta.is_dir();
                    match por_carpeta.iter().find(|(r, _)| *r == c.ruta) {
                        Some((_, Ok(n))) => {
                            c.archivos = Some(*n);
                            c.error = None;
                        }
                        Some((_, Err(e))) => {
                            c.archivos = None;
                            c.error = Some(e.clone());
                        }
                        None => {}
                    }
                }
                self.vista = Some(Arc::new(vista));
            }
            Mensaje::Progreso(hechos, total) => {
                if let Fase::Aplicando { .. } = self.fase {
                    self.fase = Fase::Aplicando { hechos, total };
                }
            }
            Mensaje::Aplicado { resumen, errores } => {
                self.fase = Fase::Libre;
                self.recibir_aplicado(resumen, errores);
                self.cambio();
                self.pedir_historial();
            }
            Mensaje::Deshecho(r) => {
                self.fase = Fase::Libre;
                self.aviso = Some(match r {
                    Ok(res) => Aviso {
                        tipo: if res.saltados + res.fallos > 0 {
                            TipoAviso::Atencion
                        } else {
                            TipoAviso::Exito
                        },
                        titulo: res.mensaje(),
                        detalles: res.detalles,
                        deshacer: Vec::new(),
                    },
                    Err(e) => Aviso {
                        tipo: TipoAviso::Error,
                        titulo: "No se pudo deshacer.".into(),
                        detalles: vec![e],
                        deshacer: Vec::new(),
                    },
                });
                self.cambio();
                self.pedir_historial();
            }
            Mensaje::Historial(r) => {
                self.cargando_historial = false;
                match r {
                    Ok(filas) => {
                        self.historial = Some(filas);
                        self.error_historial = None;
                    }
                    Err(e) => self.error_historial = Some(e),
                }
            }
            Mensaje::CarpetaElegida(ruta) => {
                self.dialogo_abierto = false;
                if let Some(ruta) = ruta {
                    if let Err(e) = self.agregar_carpeta(ruta) {
                        self.aviso_error("No se pudo agregar la carpeta.", e);
                    }
                }
            }
        }
    }

    fn recibir_aplicado(&mut self, resumen: ResumenAplicacion, errores: Vec<String>) {
        let movidos = resumen.movidos();
        let mut detalles = resumen.detalles();
        detalles.extend(errores);
        let hay_problemas = !detalles.is_empty();
        let ids: Vec<String> = resumen
            .registros
            .iter()
            .filter(|r| !r.movimientos.is_empty())
            .filter_map(|r| r.id.clone())
            .collect();
        self.aviso = Some(if movidos == 0 && hay_problemas {
            Aviso {
                tipo: TipoAviso::Error,
                titulo: "No se pudo mover ningún archivo.".into(),
                detalles,
                deshacer: Vec::new(),
            }
        } else if movidos == 0 {
            Aviso {
                tipo: TipoAviso::Exito,
                titulo: "No había nada para mover: todo estaba en orden.".into(),
                detalles,
                deshacer: Vec::new(),
            }
        } else {
            Aviso {
                tipo: if hay_problemas {
                    TipoAviso::Atencion
                } else {
                    TipoAviso::Exito
                },
                titulo: resumen.mensaje(),
                detalles,
                deshacer: ids,
            }
        });
    }

    fn aviso_error(&mut self, titulo: &str, detalle: String) {
        self.aviso = Some(Aviso {
            tipo: TipoAviso::Error,
            titulo: titulo.to_string(),
            detalles: vec![detalle],
            deshacer: Vec::new(),
        });
    }

    // --------------------------------------------------------------- hilos

    fn lanzar<F: FnOnce(&Sender<Mensaje>) + Send + 'static>(&self, trabajo: F) {
        let tx = self.tx.clone();
        let despertar = self.despertar.clone();
        std::thread::spawn(move || {
            trabajo(&tx);
            despertar();
        });
    }

    fn lanzar_vista_previa(&mut self) {
        self.sucio_desde = None;
        if self.carpetas.is_empty() {
            return;
        }
        self.calculando = true;
        let version = self.version;
        let rutas: Vec<PathBuf> = self.carpetas.iter().map(|c| c.ruta.clone()).collect();
        let (modo, opciones) = (self.modo, self.opciones());
        self.lanzar(move |tx| {
            let (vista, por_carpeta) = calcular_vista(&rutas, modo, &opciones);
            let _ = tx.send(Mensaje::Vista {
                version,
                vista,
                por_carpeta,
            });
        });
    }

    /// Abre el diálogo nativo para elegir una carpeta (no bloquea).
    pub fn elegir_carpeta(&mut self) {
        if self.dialogo_abierto {
            return;
        }
        self.dialogo_abierto = true;
        let inicio = self.carpetas.last().map(|c| c.ruta.clone());
        self.lanzar(move |tx| {
            let mut dialogo = rfd::FileDialog::new().set_title("Elegí una carpeta para ordenar");
            if let Some(d) = inicio.as_deref().and_then(Path::parent) {
                dialogo = dialogo.set_directory(d);
            }
            let _ = tx.send(Mensaje::CarpetaElegida(dialogo.pick_folder()));
        });
    }

    /// ¿Se puede ordenar ahora? (hay algo para mover y no hay otra tarea en curso).
    pub fn puede_ordenar(&self) -> bool {
        self.fase == Fase::Libre && self.archivos_a_mover() > 0
    }

    /// Archivos a mover según la vista previa actual.
    pub fn archivos_a_mover(&self) -> usize {
        self.vista.as_ref().map_or(0, |v| v.archivos)
    }

    /// Ordena de verdad: **vuelve a planificar** y aplica ese plan recién hecho
    /// (nunca el de la vista previa). Informa el avance con [`Fase::Aplicando`].
    pub fn ordenar(&mut self) {
        if self.fase != Fase::Libre {
            return;
        }
        let rutas: Vec<PathBuf> = self
            .carpetas
            .iter()
            .filter(|c| c.existe && c.error.is_none())
            .map(|c| c.ruta.clone())
            .collect();
        if rutas.is_empty() {
            return;
        }
        self.aviso = None;
        self.fase = Fase::Aplicando {
            hechos: 0,
            total: self.archivos_a_mover(),
        };
        let (modo, opciones) = (self.modo, self.opciones());
        let despertar = self.despertar.clone();
        self.lanzar(move |tx| {
            let planes = planificar_carpetas(&rutas, modo, &opciones);
            let total = planes.total();
            let _ = tx.send(Mensaje::Progreso(0, total));
            let mut ultimo = Instant::now();
            let resumen = aplicar_planes_con_progreso(&planes.planes, &mut |h, t| {
                if h == t || ultimo.elapsed() >= Duration::from_millis(40) {
                    ultimo = Instant::now();
                    let _ = tx.send(Mensaje::Progreso(h, t));
                    despertar();
                }
            });
            let _ = tx.send(Mensaje::Aplicado {
                resumen,
                errores: planes.errores,
            });
        });
    }

    /// Deshace la última operación aplicada (la más nueva que siga vigente).
    pub fn deshacer_ultimo(&mut self) {
        if self.fase != Fase::Libre {
            return;
        }
        self.aviso = None;
        self.fase = Fase::Deshaciendo;
        self.lanzar(|tx| {
            let r = match deshacer_ultimo() {
                Ok(Some(r)) => Ok(resumir_deshacer(&[r])),
                Ok(None) => Err("No hay nada para deshacer.".to_string()),
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(Mensaje::Deshecho(r));
        });
    }

    /// Deshace las operaciones con esos IDs.
    pub fn deshacer_ids(&mut self, ids: Vec<String>) {
        if self.fase != Fase::Libre || ids.is_empty() {
            return;
        }
        self.aviso = None;
        self.fase = Fase::Deshaciendo;
        self.lanzar(move |tx| {
            let mut hechos = Vec::new();
            let mut error = None;
            for id in &ids {
                match deshacer_por_id(id) {
                    Ok(r) => hechos.push(r),
                    Err(e) => {
                        error = Some(e.to_string());
                        break;
                    }
                }
            }
            let r = match (error, hechos.is_empty()) {
                (Some(e), true) => Err(e),
                (Some(e), false) => {
                    let mut res = resumir_deshacer(&hechos);
                    res.fallos += 1;
                    res.detalles.push(e);
                    Ok(res)
                }
                (None, _) => Ok(resumir_deshacer(&hechos)),
            };
            let _ = tx.send(Mensaje::Deshecho(r));
        });
    }

    /// Pide leer el historial (resultado en `historial`).
    pub fn pedir_historial(&mut self) {
        self.cargando_historial = true;
        self.lanzar(|tx| {
            let r = filas_historial().map_err(|e| e.to_string());
            let _ = tx.send(Mensaje::Historial(r));
        });
    }

    /// La operación más nueva que todavía se puede deshacer.
    pub fn ultima_deshacible(&self) -> Option<&FilaHistorial> {
        self.historial
            .as_ref()?
            .iter()
            .find(|f| f.estado == "Aplicada" && f.cantidad > 0)
    }
}

/// Planifica cada carpeta por separado (así cada tarjeta muestra su propio
/// motivo si se rechaza) y arma la vista con el tamaño de cada archivo.
fn calcular_vista(rutas: &[PathBuf], modo: Modo, opciones: &Opciones) -> (Vista, PorCarpeta) {
    let mut planes = Vec::new();
    let mut por_carpeta = Vec::new();
    let mut vistas: HashSet<String> = HashSet::new();
    for ruta in rutas {
        if !ruta.is_dir() {
            por_carpeta.push((ruta.clone(), Err(MSG_NO_EXISTE.to_string())));
            continue;
        }
        let mut r = planificar_carpetas(std::slice::from_ref(ruta), modo, opciones);
        match (r.planes.pop(), r.errores.pop()) {
            (Some(plan), _) => {
                por_carpeta.push((ruta.clone(), Ok(plan.len())));
                if vistas.insert(norm(&plan.raiz)) {
                    planes.push(plan);
                }
            }
            (None, e) => por_carpeta.push((
                ruta.clone(),
                Err(e.unwrap_or_else(|| "No se pudo analizar esta carpeta.".into())),
            )),
        }
    }
    let vista = Vista::desde_planes(&planes, &|p| {
        std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
    });
    (vista, por_carpeta)
}

fn resumir_deshacer(
    resultados: &[organizador_core::controlador::ResultadoDeshacer],
) -> ResumenDeshacer {
    let mut res = ResumenDeshacer::default();
    for r in resultados {
        res.restaurados += r.restaurados;
        res.saltados += r.saltados.len();
        res.fallos += r.fallos.len();
        res.detalles.extend(r.detalles());
    }
    res
}
