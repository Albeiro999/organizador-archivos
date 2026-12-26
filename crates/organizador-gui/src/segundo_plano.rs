//! El proceso que cuida las carpetas aunque la ventana esté cerrada: un ícono junto al reloj
//! y algún aviso.
//!
//! [`Cuidador`] decide qué hacer con cada cosa que pasa y devuelve lo que hay que mostrar;
//! así se puede probar sin ícono ni avisos de verdad.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{Days, Local, NaiveTime, TimeZone};
use organizador_core::automatico::{Configuracion, Espera, Leida, Novedad, Vigilante};
use organizador_core::controlador;
use organizador_core::historial;
use organizador_core::lugares::{self, Lugar};
use organizador_core::nucleo::{Opciones, OpcionesDeshacer, Seguimiento};
use organizador_core::textos::{enumerar, plural, segun};
use organizador_core::{Error, Resultado};
use organizador_sistema::escritorio::instancia::{self, Papel};
use organizador_sistema::escritorio::residente::{self, Aviso, Evento, Renglon, Siguiente};

use crate::ajustes::Ajustes;
use crate::fallos;
use crate::modelo::hecho::Vuelta;
use crate::pedidos::Pedido;
use crate::sistema::{Escritorio, Sistema, IDENTIDAD};
use crate::textos;
use crate::vista::nombre_de;

/// Mientras otro hilo trabaja, cada cuánto se mira si terminó.
const MIRAR: Duration = Duration::from_millis(250);
/// Como mucho, cada cuánto se avisa que se guardó algo. Si no, un archivo por vez, sería un
/// aviso atrás del otro.
const ENTRE_AVISOS: Duration = Duration::from_secs(3 * 60 * 60);
/// Lo máximo que se espera hasta la próxima revisión.
const LO_MAS_LEJOS: Duration = Duration::from_secs(60 * 60);
/// Si no se puede leer qué hay que cuidar, o cómo, cuándo se vuelve a probar.
const SIN_LEER: Duration = Duration::from_secs(5 * 60);
/// El mismo problema no se repite antes de esto.
const ENTRE_PROBLEMAS: Duration = Duration::from_secs(24 * 60 * 60);

/// Algo para mostrar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Muestra {
    /// Un aviso.
    Aviso(Aviso),
    /// El menú del ícono.
    Menu(Vec<Renglon>),
    /// El texto del ícono.
    Estado(String),
}

enum Terminado {
    Revision(Option<Vigilante>, Vec<Novedad>),
    Vuelta(Vuelta),
    NoVolvio(String),
}

/// Decide qué hacer con cada cosa que pasa.
pub struct Cuidador {
    datos: PathBuf,
    sistema: Arc<dyn Sistema>,
    lugares: Vec<Lugar>,
    config: Configuracion,
    /// Hay algo para cuidar, pero no se pudo leer qué: se vuelve a probar en un rato.
    sin_config: bool,
    /// `None`: hay ajustes, pero no se pueden leer. No se mueve nada: podría haber una regla
    /// que diga que no.
    ajustes: Option<Ajustes>,
    /// Lo tiene el otro hilo mientras revisa.
    vigilante: Option<Vigilante>,
    tx: Sender<Terminado>,
    rx: Receiver<Terminado>,
    trabajando: bool,
    /// Próxima revisión.
    proxima: SystemTime,
    /// Mientras revisaba pidieron otra: puede que lo nuevo no lo haya visto.
    de_nuevo: bool,
    permitidas: Vec<PathBuf>,
    por_deshacer: Vec<String>,
    /// Lo que se guardó y todavía no se contó: operaciones, y cuántos archivos en cada una.
    por_contar: HashMap<PathBuf, Vec<(String, usize)>>,
    ultimo_aviso: Option<SystemTime>,
    problemas: HashMap<(PathBuf, String), SystemTime>,
    saliendo: bool,
    /// Lo último que se mostró, para no repetirlo.
    menu: Vec<Renglon>,
    estado: String,
}

impl Cuidador {
    /// `datos`: la carpeta de datos del programa.
    pub fn nuevo(datos: PathBuf, sistema: Arc<dyn Sistema>) -> Cuidador {
        let (tx, rx) = channel();
        let leida = Configuracion::leer();
        Cuidador {
            lugares: sistema.conocidos(),
            sin_config: matches!(leida, Leida::SinLeer(_)),
            config: match leida {
                Leida::Bien(c) => c,
                _ => Configuracion::default(),
            },
            ajustes: Ajustes::consultar(&datos),
            vigilante: None,
            tx,
            rx,
            trabajando: false,
            proxima: UNIX_EPOCH,
            de_nuevo: false,
            permitidas: Vec::new(),
            por_deshacer: Vec::new(),
            por_contar: HashMap::new(),
            ultimo_aviso: None,
            problemas: HashMap::new(),
            saliendo: false,
            menu: Vec::new(),
            estado: String::new(),
            datos,
            sistema,
        }
    }

    /// Pasó algo. Devuelve lo que hay que mostrar y cuánto dormir.
    pub fn al(&mut self, e: Evento, ahora: SystemTime) -> (Vec<Muestra>, Siguiente) {
        let mut m = Vec::new();
        match e {
            Evento::Tiempo => {}
            Evento::Icono => self.ventana(Pedido::Abrir { carpetas: vec![] }),
            Evento::Menu(id) => match id.as_str() {
                "abrir" => self.ventana(Pedido::Abrir { carpetas: vec![] }),
                "historial" => self.ventana(Pedido::Historial),
                "revisar" => self.cuanto_antes(),
                "pausar" => self.pausar(Some(manana())),
                "seguir" => self.pausar(None),
                "salir" => self.saliendo = true,
                _ => {}
            },
            Evento::Aviso(a) => self.accion(&a),
            Evento::Mensaje(t) => self.pedido(Pedido::leer(&t)),
            Evento::Terminar => return (m, Siguiente::Salir),
        }
        while let Ok(t) = self.rx.try_recv() {
            self.termino(t, ahora, &mut m);
        }
        if !falta_poco(self.proxima, ahora) {
            self.proxima = UNIX_EPOCH; // atrasaron el reloj
        }
        if self.sin_config && self.proxima <= ahora {
            self.leer_config();
            if self.sin_config {
                self.proxima = ahora + SIN_LEER;
            }
        }
        if !self.trabajando {
            if !self.por_deshacer.is_empty() {
                self.deshacer();
            } else if self.saliendo || !(self.sin_config || self.config.hay_algo_que_hacer()) {
                return (m, Siguiente::Salir);
            } else if self.proxima <= ahora && !self.en_pausa(ahora) {
                self.revisar(ahora);
            }
        }
        self.contar_lo_guardado(ahora, &mut m);
        self.pintar(ahora, &mut m);
        (m, Siguiente::Esperar(self.cuanto_dormir(ahora)))
    }

    fn cuanto_dormir(&self, ahora: SystemTime) -> Duration {
        if self.trabajando {
            return MIRAR;
        }
        let hasta = |t: SystemTime| t.duration_since(ahora).unwrap_or(MIRAR);
        let pausa = self.config.pausado_hasta.filter(|_| self.en_pausa(ahora));
        let d = match pausa {
            Some(p) => hasta(UNIX_EPOCH + Duration::from_secs(p.max(0) as u64)),
            None => hasta(self.proxima),
        };
        // Un techo: si cambia la hora del sistema, no quedarse dormido para siempre.
        d.clamp(MIRAR, Duration::from_secs(30 * 60))
    }

    fn en_pausa(&self, ahora: SystemTime) -> bool {
        self.config.en_pausa(ahora)
    }

    /// Si justo no se puede leer, vale lo que ya se sabía. Si se dañó, se vuelve a guardar.
    fn leer_config(&mut self) {
        match Configuracion::leer() {
            Leida::Bien(c) => (self.config, self.sin_config) = (c, false),
            Leida::Danada(_) if self.config.carpetas.is_empty() => self.sin_config = false,
            Leida::Danada(_) => match self.config.guardar() {
                Ok(()) => self.avisar_ventana(),
                Err(e) => fallos::anotar(&format!("no se pudo rehacer automatico.json: {e}")),
            },
            Leida::SinLeer(e) => fallos::anotar(&format!("no se pudo leer automatico.json: {e}")),
        }
    }

    /// Revisa apenas pueda.
    fn cuanto_antes(&mut self) {
        self.proxima = UNIX_EPOCH;
        self.de_nuevo = self.trabajando;
    }

    // ------------------------------------------------------------- pedidos

    fn pedido(&mut self, p: Pedido) {
        match p {
            Pedido::Configuracion => {
                self.leer_config();
                self.ajustes = Ajustes::consultar(&self.datos);
                self.cuanto_antes();
            }
            Pedido::Revisar => self.cuanto_antes(),
            Pedido::Permitir { carpeta } => {
                self.permitidas.push(carpeta);
                self.cuanto_antes();
            }
            Pedido::Cerrar => self.saliendo = true,
            p @ (Pedido::Abrir { .. } | Pedido::Historial | Pedido::Automatico) => self.ventana(p),
            Pedido::Novedades | Pedido::Desconocido => {}
        }
    }

    /// Se tocó un aviso o uno de sus botones.
    fn accion(&mut self, a: &str) {
        let (que, dato) = a.split_once(':').unwrap_or((a, ""));
        let ruta = || PathBuf::from(dato);
        match que {
            // El motor no deja mover dos cosas a la vez: si está ocupado, espera su turno.
            "deshacer" => self
                .por_deshacer
                .extend(dato.split(',').map(str::to_string)),
            "ver" => self.ventana(Pedido::Abrir {
                carpetas: vec![ruta()],
            }),
            "abrir" => {
                let (s, r) = (self.sistema.clone(), ruta());
                std::thread::spawn(move || s.abrir(&r));
            }
            "permitir" => self.pedido(Pedido::Permitir { carpeta: ruta() }),
            "historial" => self.ventana(Pedido::Historial),
            "automatico" => self.ventana(Pedido::Automatico),
            _ => {}
        }
    }

    fn ventana(&self, p: Pedido) {
        if let Err(e) = self.sistema.mostrar_ventana(&p) {
            fallos::anotar(&format!("no se pudo mostrar la ventana: {e}"));
        }
    }

    fn pausar(&mut self, hasta: Option<i64>) {
        // La ventana también escribe este archivo: se parte de lo que haya ahora. Si no se
        // puede leer, la pausa vale igual pero no se pisa lo que haya elegido la persona.
        self.config.pausado_hasta = hasta;
        let guardada = match Configuracion::consultar() {
            Some(_) => Configuracion::editar(|c| c.pausado_hasta = hasta),
            None => Err(Error::OperacionInvalida("no se pudo leer".into())),
        };
        match guardada {
            Ok(c) => self.config = c,
            Err(e) => fallos::anotar(&format!("no se pudo guardar la pausa: {e}")),
        }
        self.cuanto_antes();
        self.avisar_ventana();
    }

    /// Si la ventana está abierta, que vuelva a mirar.
    fn avisar_ventana(&self) {
        if let Err(e) = self.sistema.avisar_ventana(&Pedido::Novedades) {
            fallos::anotar(&format!("no se pudo avisar a la ventana: {e}"));
        }
    }

    // ------------------------------------------------------------- trabajo

    fn en_otro_hilo(&mut self, f: impl FnOnce() -> Terminado + Send + 'static) {
        self.trabajando = true;
        let (tx, otro) = (self.tx.clone(), self.tx.clone());
        let hilo = std::thread::Builder::new()
            .name("cuidar".into())
            .spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
                let _ = tx.send(r.unwrap_or_else(|_| Terminado::Revision(None, Vec::new())));
            });
        if hilo.is_err() {
            let _ = otro.send(Terminado::Revision(None, Vec::new()));
        }
    }

    fn revisar(&mut self, ahora: SystemTime) {
        // Con los ajustes ilegibles no se toca nada; se vuelve a probar en un rato.
        if self.ajustes.is_none() {
            self.ajustes = Ajustes::consultar(&self.datos);
        }
        let Some(ajustes) = self.ajustes.clone() else {
            self.proxima = ahora + SIN_LEER;
            return;
        };
        let config = self.config.clone();
        let vigilante = self.vigilante.take();
        let permitidas = std::mem::take(&mut self.permitidas);
        let encendida = self.sistema.encendida_hace();
        self.en_otro_hilo(move || {
            let mut v = match vigilante.map_or_else(Vigilante::abrir, Ok) {
                Ok(v) => v,
                Err(e) => {
                    fallos::anotar(&format!("no se pudo empezar a cuidar: {e}"));
                    return Terminado::Revision(None, Vec::new());
                }
            };
            v.encendida_hace(encendida);
            for p in permitidas {
                v.permitir(&p);
            }
            let como = |r: &Path| {
                let (modo, o) = ajustes.para_automatico(r);
                let no_tocar = std::env::current_exe().into_iter().collect();
                (modo, Opciones { no_tocar, ..o })
            };
            let n = v.revisar(&config, ahora, &como);
            Terminado::Revision(Some(v), n)
        });
    }

    fn deshacer(&mut self) {
        let ids = std::mem::take(&mut self.por_deshacer);
        for c in self.por_contar.values_mut() {
            c.retain(|(i, _)| !ids.contains(i));
        }
        self.en_otro_hilo(move || match volver_atras(&ids) {
            Ok(v) => Terminado::Vuelta(v),
            Err(e) => Terminado::NoVolvio(e.to_string()),
        });
    }

    fn termino(&mut self, t: Terminado, ahora: SystemTime, m: &mut Vec<Muestra>) {
        match t {
            Terminado::Revision(v, novedades) => {
                self.trabajando = false;
                let espera = v
                    .as_ref()
                    .map_or(Duration::from_secs(60), |v| v.proxima(&self.config, ahora));
                self.vigilante = v;
                self.proxima = match std::mem::take(&mut self.de_nuevo) {
                    true => UNIX_EPOCH,
                    false => ahora + espera.clamp(Duration::from_secs(1), LO_MAS_LEJOS),
                };
                let hubo = novedades
                    .iter()
                    .any(|n| matches!(n, Novedad::Guardados { .. }));
                for n in novedades {
                    self.novedad(n, ahora, m);
                }
                if hubo {
                    self.avisar_ventana();
                }
            }
            Terminado::Vuelta(v) => {
                self.trabajando = false;
                m.push(Muestra::Aviso(Aviso {
                    titulo: v.titulo,
                    texto: v.detalles.join(" "),
                    accion: "historial".into(),
                    botones: Vec::new(),
                }));
                self.avisar_ventana();
            }
            Terminado::NoVolvio(e) => {
                self.trabajando = false;
                m.push(Muestra::Aviso(Aviso {
                    titulo: "No se pudo deshacer".into(),
                    texto: e,
                    accion: "historial".into(),
                    botones: Vec::new(),
                }));
            }
        }
    }

    // ------------------------------------------------------------- avisos

    fn nombre(&self, r: &Path) -> String {
        lugares::nombre_de(r, &self.lugares)
    }

    fn novedad(&mut self, n: Novedad, ahora: SystemTime, m: &mut Vec<Muestra>) {
        match n {
            Novedad::Guardados {
                carpeta,
                id,
                movidos,
            } => {
                let c = self.por_contar.entry(carpeta).or_default();
                c.push((id, movidos));
            }
            Novedad::Sueltos { carpeta, cantidad } => m.push(Muestra::Aviso(Aviso {
                titulo: format!(
                    "{} tiene {} {}",
                    self.nombre(&carpeta),
                    plural(cantidad, "archivo", "archivos"),
                    segun(cantidad, "suelto", "sueltos")
                ),
                texto: "¿Los ordenamos?".into(),
                accion: con_ruta("ver", &carpeta),
                botones: vec![("Ver cómo quedaría".into(), con_ruta("ver", &carpeta))],
            })),
            Novedad::Demasiados { carpeta, cantidad } => {
                let t = textos::en_espera(cantidad, &self.nombre(&carpeta));
                m.push(Muestra::Aviso(Aviso {
                    titulo: t.titulo,
                    texto: t.bajada,
                    accion: con_ruta("ver", &carpeta),
                    botones: vec![
                        ("Ordenarlos".into(), con_ruta("permitir", &carpeta)),
                        ("Ver cómo quedaría".into(), con_ruta("ver", &carpeta)),
                    ],
                }));
            }
            Novedad::Problema { carpeta, error } => {
                let clave = (carpeta, error);
                let ultimo = self.problemas.get(&clave);
                if ultimo.is_some_and(|t| hace_menos(ENTRE_PROBLEMAS, *t, ahora)) {
                    return;
                }
                let (carpeta, error) = clave.clone();
                self.problemas.insert(clave, ahora);
                m.push(Muestra::Aviso(Aviso {
                    titulo: format!("No se pudo ordenar {}", self.nombre(&carpeta)),
                    texto: error,
                    accion: con_ruta("automatico", &carpeta),
                    botones: Vec::new(),
                }));
            }
        }
    }

    /// Cuenta lo que se guardó, sin avisar a cada rato.
    fn contar_lo_guardado(&mut self, ahora: SystemTime, m: &mut Vec<Muestra>) {
        let hace_poco = self
            .ultimo_aviso
            .is_some_and(|t| hace_menos(ENTRE_AVISOS, t, ahora));
        let config = &self.config;
        let listas: Vec<PathBuf> = self
            .por_contar
            .keys()
            // Lo que se guarda al momento se cuenta al momento: la persona lo está buscando.
            .filter(|r| {
                !hace_poco
                    || config
                        .carpetas
                        .iter()
                        .any(|c| c.ruta == **r && c.espera == Espera::AlMomento)
            })
            .cloned()
            .collect();
        for r in listas {
            let mut c = self.por_contar.remove(&r).unwrap_or_default();
            // Lo que ya se deshizo desde la ventana no hace falta contarlo.
            c.retain(|(id, _)| !historial::cargar_exacto(id).is_ok_and(|r| r.deshecha));
            if c.is_empty() {
                continue;
            }
            let cuantos = c.iter().map(|(_, n)| n).sum();
            let ids: Vec<String> = c.into_iter().map(|(id, _)| id).collect();
            m.push(Muestra::Aviso(Aviso {
                titulo: format!(
                    "Se {} {} de {}",
                    segun(cuantos, "ordenó", "ordenaron"),
                    plural(cuantos, "archivo", "archivos"),
                    self.nombre(&r)
                ),
                texto: que_se_guardo(&ids),
                accion: con_ruta("historial", &r),
                botones: vec![
                    ("Deshacer".into(), format!("deshacer:{}", ids.join(","))),
                    ("Abrir carpeta".into(), con_ruta("abrir", &r)),
                ],
            }));
            self.ultimo_aviso = Some(ahora);
        }
    }

    // ------------------------------------------------------------- el ícono

    fn pintar(&mut self, ahora: SystemTime, m: &mut Vec<Muestra>) {
        let pausa = self.en_pausa(ahora);
        let opcion = |id: &str, texto: &str| Renglon::Opcion {
            id: id.into(),
            texto: texto.into(),
            activa: true,
        };
        let mut menu = vec![opcion("abrir", "Abrir Organizador")];
        menu.push(opcion("historial", "Ver lo que se ordenó"));
        menu.push(Renglon::Linea);
        if pausa {
            menu.push(opcion("seguir", "Seguir ahora"));
        } else {
            menu.push(opcion("revisar", "Revisar ahora"));
            menu.push(opcion("pausar", "Pausar hasta mañana"));
        }
        menu.push(Renglon::Linea);
        menu.push(opcion("salir", "Salir"));
        if menu != self.menu {
            self.menu = menu.clone();
            m.push(Muestra::Menu(menu));
        }
        let estado = if pausa {
            "Organizador está en pausa".to_string()
        } else {
            let v: Vec<String> = self
                .config
                .carpetas
                .iter()
                .filter(|c| c.activa)
                .map(|c| self.nombre(&c.ruta))
                .collect();
            // Windows corta el texto del ícono en 127 letras.
            match v.len() {
                0..=3 => format!("Organizador cuida {}", enumerar(&v)),
                n => format!("Organizador cuida {n} carpetas"),
            }
        };
        if estado != self.estado {
            self.estado = estado.clone();
            m.push(Muestra::Estado(estado));
        }
    }
}

/// Lleva la carpeta aunque no se use: un aviso reemplaza a otro que tenga la misma acción, y
/// el de una carpeta taparía al de otra con su «Deshacer».
fn con_ruta(que: &str, r: &Path) -> String {
    format!("{que}:{}", r.display())
}

/// Si `t` pasó hace menos de `d`. Si está en el futuro es que cambió la hora: no cuenta.
fn hace_menos(d: Duration, t: SystemTime, ahora: SystemTime) -> bool {
    ahora.duration_since(t).is_ok_and(|p| p < d)
}

/// `false` si `t` está más lejos de lo que se puede esperar.
fn falta_poco(t: SystemTime, ahora: SystemTime) -> bool {
    t.duration_since(ahora).unwrap_or_default() <= LO_MAS_LEJOS
}

/// Mañana a las 6, hora local.
fn manana() -> i64 {
    let dia = Local::now().date_naive() + Days::new(1);
    let hora = NaiveTime::from_hms_opt(6, 0, 0).unwrap_or_default();
    Local
        .from_local_datetime(&dia.and_time(hora))
        .earliest()
        .map_or_else(|| Local::now().timestamp() + 12 * 3600, |t| t.timestamp())
}

/// `factura.pdf quedó en PDF, foto.jpg en Imágenes y 3 más.`
fn que_se_guardo(ids: &[String]) -> String {
    let mut partes = Vec::new();
    let mut total = 0;
    for r in ids
        .iter()
        .filter_map(|id| historial::cargar_exacto(id).ok())
    {
        total += r.movimientos.len();
        for m in r.movimientos.iter().take(2 - partes.len().min(2)) {
            let destino = Path::new(&m.destino);
            let carpeta = destino.parent().map(nombre_de).unwrap_or_default();
            partes.push(format!("{} está en {carpeta}", nombre_de(destino)));
        }
    }
    let resto = total.saturating_sub(partes.len());
    if partes.is_empty() {
        return "Cada uno quedó en su carpeta.".into();
    }
    if resto > 0 {
        partes.push(format!(
            "{resto} más {} en su lugar",
            segun(resto, "está", "están")
        ));
    }
    format!("{}.", enumerar(&partes))
}

fn volver_atras(ids: &[String]) -> Resultado<Vuelta> {
    let mut todas: Vec<String> = Vec::new();
    for id in ids {
        for x in controlador::dependientes(id)?
            .into_iter()
            .chain([id.clone()])
        {
            if !todas.contains(&x) {
                todas.push(x);
            }
        }
    }
    let d = controlador::deshacer_ids(
        &todas,
        OpcionesDeshacer::default(),
        &mut Seguimiento {
            avance: &mut |_, _| {},
            detener: &|| false,
        },
    )?;
    Ok(Vuelta::nueva(&d, &todas))
}

/// Corre hasta que la persona o el sistema lo cierren. Devuelve el código de salida.
pub fn correr(datos: PathBuf) -> i32 {
    let instancia = match instancia::tomar(&datos, Papel::SegundoPlano) {
        Ok(Some(i)) => i,
        // Ya hay otro: no hace falta uno más.
        Ok(None) => return 0,
        Err(e) => {
            fallos::anotar(&format!("no se pudo empezar en segundo plano: {e}"));
            return 1;
        }
    };
    if let Err(e) = historial::recuperar() {
        fallos::anotar(&format!("no se pudo revisar el historial: {e}"));
    }
    let sistema = Arc::new(Escritorio::nuevo(datos.clone()));
    let mut cuidador = Cuidador::nuevo(datos.clone(), sistema);
    let r = residente::correr(&IDENTIDAD, &datos, &instancia, &mut |r, e| {
        let (muestras, siguiente) = cuidador.al(e, SystemTime::now());
        for m in muestras {
            match m {
                Muestra::Menu(v) => r.menu(&v),
                Muestra::Estado(t) => r.estado(&t),
                Muestra::Aviso(a) => {
                    if let Err(e) = r.avisar(&a) {
                        fallos::anotar(&format!("no se pudo mostrar un aviso: {e}"));
                    }
                }
            }
        }
        siguiente
    });
    // Se libera al terminar el proceso: recién ahí el instalador puede reemplazar el programa.
    std::mem::forget(instancia);
    match r {
        Ok(()) => 0,
        Err(e) => {
            fallos::anotar(&format!("el segundo plano terminó: {e}"));
            1
        }
    }
}

#[cfg(test)]
impl Cuidador {
    /// Le cuenta algo y espera a que termine lo que tenga que hacer. Devuelve los avisos.
    #[track_caller]
    pub(crate) fn hasta_terminar(&mut self, e: Evento, ahora: SystemTime) -> Vec<Aviso> {
        let limite = std::time::Instant::now() + Duration::from_secs(60);
        let (mut m, _) = self.al(e, ahora);
        while self.trabajando {
            assert!(std::time::Instant::now() < limite, "nunca terminó");
            std::thread::sleep(Duration::from_millis(2));
            m.extend(self.al(Evento::Tiempo, ahora).0);
        }
        let avisos = m.into_iter().filter_map(|m| match m {
            Muestra::Aviso(a) => Some(a),
            _ => None,
        });
        avisos.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modelo::pruebas::Banco;
    use crate::sistema::prueba::DeMentira;
    use std::fs;

    const HORA: u64 = 3600;

    fn datos() -> PathBuf {
        historial::directorio_base().unwrap()
    }

    fn dentro_de(horas: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_800_000_000 + horas * HORA)
    }

    fn cuidador() -> (Cuidador, Arc<DeMentira>, Banco) {
        let t = Banco::nuevo();
        let s = Arc::new(DeMentira::default());
        let mut c = Cuidador::nuevo(datos(), s.clone());
        c.ajustes = Some(Ajustes::default());
        crate::modelo::automatico::cambiar(&mut c.config, Path::new("/casa/Descargas"), |_| {});
        (c, s, t)
    }

    fn avisos(m: &[Muestra]) -> Vec<&Aviso> {
        m.iter()
            .filter_map(|m| match m {
                Muestra::Aviso(a) => Some(a),
                _ => None,
            })
            .collect()
    }

    /// Sin revisar de verdad: solo lo que hace con lo que le cuentan.
    fn contarle(c: &mut Cuidador, n: Vec<Novedad>, ahora: SystemTime) -> Vec<Muestra> {
        c.trabajando = true;
        c.tx.send(Terminado::Revision(None, n)).unwrap();
        let (m, s) = c.al(Evento::Tiempo, ahora);
        assert!(matches!(s, Siguiente::Esperar(_)));
        m
    }

    fn guardados(id: &str, n: usize) -> Novedad {
        Novedad::Guardados {
            carpeta: "/casa/Descargas".into(),
            id: id.into(),
            movidos: n,
        }
    }

    #[test]
    fn no_avisa_a_cada_rato() {
        let (mut c, s, _t) = cuidador();
        let t0 = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let m = contarle(&mut c, vec![guardados("a", 1)], t0);
        let a = avisos(&m)[0].clone();
        assert_eq!(a.titulo, "Se ordenó 1 archivo de Descargas");
        assert_eq!(a.botones[0].1, "deshacer:a");
        assert_eq!(a.botones[1].1, "abrir:/casa/Descargas");
        assert!(s.tomar().iter().any(|p| p.starts_with("ventana Novedades")));
        // Poco después no molesta: lo junta.
        let min = |n: u64| t0 + Duration::from_secs(60 * n);
        assert!(avisos(&contarle(&mut c, vec![guardados("b", 2)], min(20))).is_empty());
        assert!(avisos(&contarle(&mut c, vec![guardados("c", 3)], min(90))).is_empty());
        let m = contarle(&mut c, vec![], min(200));
        assert_eq!(avisos(&m)[0].titulo, "Se ordenaron 5 archivos de Descargas");
        assert_eq!(avisos(&m)[0].botones[0].1, "deshacer:b,c");
        // Lo que se guarda al momento, se cuenta al momento.
        c.config.carpetas[0].espera = Espera::AlMomento;
        assert_eq!(
            avisos(&contarle(&mut c, vec![guardados("d", 1)], min(201))).len(),
            1
        );
    }

    #[test]
    fn lo_que_pide_una_decision() {
        let (mut c, s, _t) = cuidador();
        let t0 = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let carpeta = || PathBuf::from("/casa/Descargas");
        let problema = || Novedad::Problema {
            carpeta: carpeta(),
            error: "No responde.".into(),
        };
        let m = contarle(
            &mut c,
            vec![
                Novedad::Sueltos {
                    carpeta: carpeta(),
                    cantidad: 38,
                },
                Novedad::Demasiados {
                    carpeta: carpeta(),
                    cantidad: 320,
                },
                problema(),
                problema(),
            ],
            t0,
        );
        // Lo mismo que dice la ventana.
        let t = textos::en_espera(320, "Descargas");
        assert_eq!(
            (&avisos(&m)[1].titulo, &avisos(&m)[1].texto),
            (&t.titulo, &t.bajada)
        );
        let titulos: Vec<_> = avisos(&m).iter().map(|a| a.titulo.clone()).collect();
        assert_eq!(
            titulos,
            [
                "Descargas tiene 38 archivos sueltos",
                "Hay 320 archivos para ordenar en Descargas",
                "No se pudo ordenar Descargas"
            ],
            "el mismo problema se cuenta una vez"
        );
        let dia = Duration::from_secs(25 * 3600);
        assert_eq!(
            avisos(&contarle(&mut c, vec![problema()], t0 + dia)).len(),
            1
        );
        c.trabajando = true;
        s.tomar();
        c.al(Evento::Aviso("ver:/casa/Descargas".into()), t0);
        assert!(s.tomar()[0].contains("/casa/Descargas"));
        c.al(Evento::Aviso("deshacer:a,b".into()), t0);
        assert_eq!(
            c.por_deshacer,
            ["a", "b"],
            "espera a que termine lo que está haciendo"
        );
        c.por_deshacer.clear();
        c.al(Evento::Aviso("permitir:/casa/Con: dos puntos".into()), t0);
        assert_eq!(c.permitidas, [PathBuf::from("/casa/Con: dos puntos")]);
        assert_eq!(c.proxima, UNIX_EPOCH, "revisa apenas puede");
    }

    /// Windows pone un aviso en el lugar de otro que tenga la misma acción.
    #[test]
    fn el_aviso_de_una_carpeta_no_tapa_al_de_otra() {
        let (mut c, s, _t) = cuidador();
        let otra = |n: Novedad| match n {
            Novedad::Guardados { id, movidos, .. } => Novedad::Guardados {
                carpeta: "/casa/Escritorio".into(),
                id,
                movidos,
            },
            n => n,
        };
        let n = vec![guardados("a", 1), otra(guardados("b", 2))];
        let m = contarle(&mut c, n, dentro_de(0));
        let a = avisos(&m);
        assert_eq!(a.len(), 2);
        assert_ne!(a[0].accion, a[1].accion);
        c.trabajando = true;
        s.tomar();
        c.al(Evento::Aviso(a[0].accion.clone()), dentro_de(0));
        assert!(s.tomar()[0].contains("Historial"));
    }

    /// Que no se pueda leer un momento no es que la persona haya sacado todas las carpetas.
    #[test]
    fn sin_poder_leer_que_cuidar_sigue_con_lo_que_sabia() {
        let (mut c, _s, _t, _d) = con(&["a.pdf"], Espera::UnDia);
        c.trabajando = true;
        let ruta = datos().join("automatico.json");
        let guardado = fs::read(&ruta).unwrap();
        fs::remove_file(&ruta).unwrap();
        fs::create_dir(&ruta).unwrap(); // una carpeta no se puede leer
        let t0 = dentro_de(0);
        c.al(Evento::Mensaje(Pedido::Configuracion.a_texto()), t0);
        assert!(c.config.hay_algo_que_hacer());
        c.al(Evento::Menu("pausar".into()), t0);
        assert!(c.config.hay_algo_que_hacer() && c.config.pausado_hasta.is_some());
        fs::remove_dir(&ruta).unwrap();
        fs::write(&ruta, guardado).unwrap();
        c.al(Evento::Menu("seguir".into()), t0);
        assert_eq!(c.config, Configuracion::cargar());
        assert!(c.config.hay_algo_que_hacer());
    }

    /// Al prender la computadora, un antivirus la está mirando: no se va creyendo que no hay nada
    /// para cuidar.
    #[test]
    fn si_al_arrancar_no_puede_leer_que_cuidar_vuelve_a_probar() {
        let (c, s, _t, d) = con(&["a.pdf"], Espera::AlMomento);
        drop(c);
        let ruta = datos().join("automatico.json");
        let guardado = fs::read(&ruta).unwrap();
        fs::remove_file(&ruta).unwrap();
        fs::create_dir(&ruta).unwrap(); // una carpeta no se puede leer
        let mut c = Cuidador::nuevo(datos(), s);
        let (_, d1) = c.al(Evento::Tiempo, dentro_de(0));
        assert_eq!(d1, Siguiente::Esperar(SIN_LEER));
        fs::remove_dir(&ruta).unwrap();
        fs::write(&ruta, guardado).unwrap();
        for h in 1..3 {
            c.hasta_terminar(Evento::Tiempo, dentro_de(h));
        }
        assert!(d.join("PDF/a.pdf").exists());
        // Si de verdad no hay nada, termina.
        fs::remove_file(&ruta).unwrap();
        let mut c = Cuidador::nuevo(datos(), c.sistema.clone());
        assert_eq!(c.al(Evento::Tiempo, dentro_de(3)).1, Siguiente::Salir);
    }

    /// La ventana la encontró dañada: acá todavía se sabe qué decía.
    #[test]
    fn una_lista_danada_se_rehace_si_se_sabe_que_decia() {
        let (mut c, s, _t, d) = con(&["a.pdf"], Espera::UnDia);
        c.config.carpetas[0].desde = Some(1_000);
        let danar = || {
            fs::write(datos().join("automatico.json"), "{ roto").unwrap();
            assert!(matches!(Configuracion::leer(), Leida::Danada(_)));
        };
        danar();
        c.al(Evento::Menu("pausar".into()), dentro_de(0));
        assert!(
            matches!(Configuracion::leer(), Leida::Danada(_)),
            "no la da por vacía"
        );
        s.tomar();
        c.al(
            Evento::Mensaje(Pedido::Configuracion.a_texto()),
            dentro_de(0),
        );
        assert_eq!(Configuracion::cargar().carpetas[0].ruta, d);
        assert!(Configuracion::cargar().pausado_hasta.is_some());
        // Si no, la ventana diría que los archivos cuentan de nuevo y acá se irían antes.
        assert_eq!(Configuracion::cargar(), c.config);
        assert!(s.tomar().contains(&"ventana Novedades".to_string()));
        // Al arrancar no hay de dónde sacarla: no se cuida ninguna hasta que se elija otra vez.
        danar();
        let mut c = Cuidador::nuevo(datos(), s);
        assert_eq!(c.al(Evento::Tiempo, dentro_de(1)).1, Siguiente::Salir);
        assert!(matches!(Configuracion::leer(), Leida::Danada(_)));
    }

    #[test]
    fn el_icono_y_salir() {
        let (mut c, s, _t) = cuidador();
        let t0 = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        c.trabajando = true;
        let (m, d) = c.al(Evento::Tiempo, t0);
        assert!(m.contains(&Muestra::Estado("Organizador cuida Descargas".into())));
        assert!(m.iter().any(|m| matches!(m, Muestra::Menu(_))));
        assert_eq!(d, Siguiente::Esperar(MIRAR));
        let (m, _) = c.al(Evento::Tiempo, t0);
        assert!(m.is_empty(), "no repite lo que ya está");
        c.al(Evento::Icono, t0);
        c.al(Evento::Menu("historial".into()), t0);
        assert_eq!(s.tomar().len(), 2);
        // En pausa duerme, y el menú ofrece seguir.
        c.config.pausado_hasta = Some(1_800_000_000 + 600);
        c.trabajando = false;
        let (m, d) = c.al(Evento::Tiempo, t0);
        assert!(m.contains(&Muestra::Estado("Organizador está en pausa".into())));
        assert_eq!(d, Siguiente::Esperar(Duration::from_secs(600)));
        // No corta un trabajo por la mitad.
        c.trabajando = true;
        let (_, d) = c.al(Evento::Menu("salir".into()), t0);
        assert_eq!(d, Siguiente::Esperar(MIRAR));
        c.tx.send(Terminado::Revision(None, vec![])).unwrap();
        assert_eq!(c.al(Evento::Tiempo, t0).1, Siguiente::Salir);
    }

    #[test]
    fn cuando_termina_solo() {
        let (mut c, _s, _t) = cuidador();
        c.trabajando = true;
        assert_eq!(c.al(Evento::Terminar, dentro_de(0)).1, Siguiente::Salir);
        // Sin nada para cuidar, tampoco sigue.
        c.trabajando = false;
        c.config.carpetas[0].activa = false;
        assert_eq!(c.al(Evento::Tiempo, dentro_de(0)).1, Siguiente::Salir);
    }

    #[test]
    fn sin_poder_leer_los_ajustes_no_toca_nada() {
        let (mut c, _s, _t) = cuidador();
        fs::create_dir_all(datos()).unwrap();
        fs::write(Ajustes::ruta(&datos()), "{ roto").unwrap();
        c.ajustes = None;
        let t0 = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let (_, d) = c.al(Evento::Tiempo, t0);
        assert!(!c.trabajando);
        assert_eq!(d, Siguiente::Esperar(Duration::from_secs(300)));
        assert!(Ajustes::ruta(&datos()).exists(), "ni siquiera lo renombra");
    }

    /// Un cuidador con una carpeta de verdad.
    fn con(archivos: &[&str], espera: Espera) -> (Cuidador, Arc<DeMentira>, Banco, PathBuf) {
        let t = Banco::nuevo();
        let d = t.carpeta("Descargas", archivos);
        let mut config = Configuracion::default();
        crate::modelo::automatico::cambiar(&mut config, &d, |v| v.espera = espera);
        config.guardar().unwrap();
        let s = Arc::new(DeMentira::default());
        (Cuidador::nuevo(datos(), s.clone()), s, t, d)
    }

    #[test]
    fn guarda_avisa_y_se_puede_deshacer() {
        let (mut c, s, _t, d) = con(&["a.pdf", "b.jpg"], Espera::UnDia);
        for h in [0, 6, 12, 23] {
            assert!(c.hasta_terminar(Evento::Tiempo, dentro_de(h)).is_empty());
        }
        assert!(d.join("a.pdf").exists());
        let a = c.hasta_terminar(Evento::Tiempo, dentro_de(24)).remove(0);
        assert_eq!(a.titulo, "Se ordenaron 2 archivos de Descargas");
        assert!(
            a.texto.contains("a.pdf está en PDF") && a.texto.contains("b.jpg está en Imágenes"),
            "{}",
            a.texto
        );
        assert!(d.join("PDF/a.pdf").exists() && d.join("Imágenes/b.jpg").exists());
        assert!(s.tomar().contains(&"ventana Novedades".to_string()));

        // «Deshacer», desde el aviso.
        assert_eq!(a.botones[0].0, "Deshacer");
        let boton = Evento::Aviso(a.botones[0].1.clone());
        let v = c.hasta_terminar(boton, dentro_de(25)).remove(0);
        assert_eq!(v.titulo, "2 archivos volvieron a donde estaban");
        assert!(d.join("a.pdf").exists() && d.join("b.jpg").exists());

        // Los devueltos no se tocan más; lo nuevo sí.
        fs::write(d.join("nuevo.mp3"), "x").unwrap();
        let mut avisos = Vec::new();
        for h in 26..200 {
            avisos.extend(c.hasta_terminar(Evento::Tiempo, dentro_de(h)));
        }
        let titulos: Vec<_> = avisos.iter().map(|a| a.titulo.as_str()).collect();
        assert_eq!(titulos, ["Se ordenó 1 archivo de Descargas"]);
        assert!(d.join("a.pdf").exists() && d.join("b.jpg").exists());
        assert!(d.join("Música/nuevo.mp3").exists());
    }

    #[test]
    fn lo_que_ya_se_deshizo_no_se_cuenta() {
        let (mut c, _s, _t, d) = con(&["a.pdf"], Espera::UnDia);
        c.hasta_terminar(Evento::Tiempo, dentro_de(0));
        fs::write(d.join("b.jpg"), "x").unwrap();
        c.hasta_terminar(Evento::Tiempo, dentro_de(1));
        assert_eq!(c.hasta_terminar(Evento::Tiempo, dentro_de(24)).len(), 1);
        // El segundo sale enseguida: se junta para no molestar.
        assert!(c.hasta_terminar(Evento::Tiempo, dentro_de(25)).is_empty());
        assert!(d.join("Imágenes/b.jpg").exists());
        // Mientras tanto la persona lo ve en la ventana y lo devuelve.
        let ultima = historial::ultimo().unwrap().unwrap().id.unwrap();
        volver_atras(&[ultima]).unwrap();
        assert!(d.join("b.jpg").exists());
        for h in 26..60 {
            assert!(c.hasta_terminar(Evento::Tiempo, dentro_de(h)).is_empty());
        }
    }

    #[test]
    fn si_son_muchos_espera_que_le_digan() {
        let nombres: Vec<String> = (0..205).map(|i| format!("f{i}.jpg")).collect();
        let nombres: Vec<&str> = nombres.iter().map(String::as_str).collect();
        let (mut c, _s, _t, d) = con(&nombres, Espera::AlMomento);
        c.hasta_terminar(Evento::Tiempo, dentro_de(0));
        let a = c.hasta_terminar(Evento::Tiempo, dentro_de(1)).remove(0);
        assert_eq!(a.titulo, "Hay 205 archivos para ordenar en Descargas");
        assert!(c.hasta_terminar(Evento::Tiempo, dentro_de(2)).is_empty());
        assert_eq!(a.botones[0].0, "Ordenarlos");
        // Aunque lo diga justo cuando está revisando, le hace caso enseguida.
        c.al(Evento::Tiempo, dentro_de(3));
        assert!(c.trabajando);
        let boton = Evento::Aviso(a.botones[0].1.clone());
        let a = c.hasta_terminar(boton, dentro_de(3));
        assert_eq!(a[0].titulo, "Se ordenaron 205 archivos de Descargas");
        assert_eq!(fs::read_dir(d.join("Imágenes")).unwrap().count(), 205);
    }

    #[test]
    fn un_programa_no_se_toca_y_se_cuenta_una_vez() {
        let (mut c, _s, _t, d) = con(&["juego.exe", "motor.dll", "leeme.txt"], Espera::AlMomento);
        let a = c.hasta_terminar(Evento::Tiempo, dentro_de(0)).remove(0);
        assert_eq!(a.titulo, "No se pudo ordenar Descargas");
        assert!(a.texto.starts_with("Parece un programa"), "{}", a.texto);
        for h in 1..50 {
            assert!(c.hasta_terminar(Evento::Tiempo, dentro_de(h)).is_empty());
        }
        assert_eq!(fs::read_dir(&d).unwrap().count(), 3);
    }

    #[test]
    fn si_atrasan_el_reloj_sigue_revisando() {
        let (mut c, _s, _t, d) = con(&["a.pdf"], Espera::UnDia);
        c.hasta_terminar(Evento::Tiempo, dentro_de(10_000));
        assert!(c.proxima > dentro_de(10_000));
        // Meses para atrás: no puede quedarse esperando a que llegue aquella hora.
        for h in 0..26 {
            c.hasta_terminar(Evento::Tiempo, dentro_de(h));
        }
        assert!(d.join("PDF/a.pdf").exists());
    }

    #[test]
    fn manana_es_manana() {
        let m = manana() - Local::now().timestamp();
        assert!((6 * 3600 - 3700..=30 * 3600 + 3700).contains(&m), "{m}");
    }
}
