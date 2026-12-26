//! Lo que la ventana sabe y lo que puede hacer, sin dibujar nada.
//!
//! La ventana lee el [`Modelo`] y le pide cosas; el modelo no la conoce. Lo que toca el disco
//! pasa en otros hilos y vuelve como una función que se aplica en [`Modelo::tick`].

mod apartadas;
pub mod automatico;
pub mod carteles;
pub mod copias;
pub mod hecho;
pub mod historial;
pub mod novedades;
pub mod operacion;
pub mod pestana;

#[cfg(test)]
pub(crate) mod mono;
#[cfg(test)]
mod mono_ventana;
#[cfg(test)]
pub(crate) mod pruebas;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use organizador_core::automatico::{Configuracion, Leida, Vigilada, Vigilante};
use organizador_core::controlador::{self, Aplicacion};
use organizador_core::duplicados;
use organizador_core::historial::{
    self as core_historial, Corte, Encontrado, Indice, TipoOperacion,
};
use organizador_core::lugares::{self, Lugar};
use organizador_core::nucleo::{
    self, norm, Ensayo, Opciones, OpcionesDeshacer, Reacomodar, Seguimiento,
};
use organizador_core::protegidos::Motivo;
use organizador_core::reglas::{
    carpeta_escrita, problema_de_carpeta, Accion as AccionDeRegla, Regla,
};
use organizador_core::textos::{archivos_y_carpetas, enumerar, miles};
use organizador_core::{Error, Resultado};

use crate::ajustes::{self, Ajustes, Lectura, Preferencias};
use crate::pedidos::Pedido;
use crate::sistema::{Arranque, Sistema};
use crate::trabajos::{soltar, Despertar, Fila, Trabajos};
use crate::vista::{nombre_de, Vista};

use automatico::Automatico;
use carteles::{Accion, Cartel, Tono};
use copias::{Copias, Donde, Etapa};
use hecho::{Hecho, Otra, Vuelta};
use historial::{Hallado, Historial, Viendo};
use operacion::{Operacion, Que};
use pestana::{Estado, Pestana};

/// Lo que otro hilo le entrega al modelo.
pub type Entrega = Box<dyn FnOnce(&mut Modelo) + Send>;

/// Después de un clic que cambia el plan.
const PRONTO: Duration = Duration::from_millis(150);
/// Mientras la persona escribe.
const AL_ESCRIBIR: Duration = Duration::from_millis(300);
/// Cuánto se junta antes de guardar los ajustes.
const GUARDAR: Duration = Duration::from_millis(500);
/// Al volver a la ventana, lo que se miró hace menos que esto sigue valiendo.
const RECIENTE: Duration = Duration::from_secs(2);
/// Cuánto dura un cartel que solo cuenta algo.
const CARTEL: Duration = Duration::from_secs(9);
/// Cuántas carpetas se analizan a la vez.
const A_LA_VEZ: usize = 3;
/// Cada cuánto se vuelve a contar lo que hay en las carpetas que se cuidan, mientras se las
/// mira. Si contar tarda, menos seguido: que no pase más de una parte en cien trabajando.
const CONTAR_CADA: Duration = Duration::from_secs(20);
const DESCANSO: u32 = 100;

/// Las pantallas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Seccion {
    /// Elegir una carpeta, ver cómo quedaría y ordenarla.
    #[default]
    Ordenar,
    /// Carpetas que se mantienen ordenadas.
    Automatico,
    /// Archivos repetidos.
    Copias,
    /// Todo lo que se hizo.
    Historial,
    /// Ajustes.
    Ajustes,
}

/// Cuánto hay en una carpeta conocida.
#[derive(Debug, Clone)]
pub enum Cuanto {
    /// Todavía no se sabe.
    Contando,
    /// Se sabe, y hasta está listo el plan.
    Lista(Arc<Vista>),
    /// No se puede ordenar.
    NoSePuede(String),
}

/// Una de las carpetas que casi todo el mundo tiene.
#[derive(Debug, Clone)]
pub struct Conocida {
    /// Cuál.
    pub lugar: Lugar,
    /// Cuánto hay.
    pub cuanto: Cuanto,
}

/// Lo que hay que saber antes de volver atrás.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pregunta {
    /// Lo que se va a deshacer.
    pub ids: Vec<String>,
    /// Carpetas, como se las muestra.
    pub carpetas: Vec<String>,
    /// Cuántas operaciones más nuevas hay que deshacer también.
    pub otras: usize,
    /// Archivos que abarca todo.
    pub total: usize,
    /// Qué pasaría.
    pub ensayo: Ensayo,
    /// Las carpetas que ahora no se pueden abrir, como se las muestra.
    pub sin_abrir: Vec<String>,
}

impl Pregunta {
    /// Si hay algo que la persona no espera.
    fn hace_falta(&self) -> bool {
        self.otras + self.ensayo.no_estan + self.ensayo.ocupados + self.ensayo.cambiados > 0
    }
}

/// Lo que se pregunta en una ventana aparte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dialogo {
    /// Volver atrás, sabiendo esto.
    Deshacer(Pregunta),
    /// Se están moviendo archivos y la persona cerró la ventana.
    Cerrar,
    /// Sacar una operación del historial.
    Olvidar(String),
    /// Vaciar el historial.
    OlvidarTodo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Cierre {
    #[default]
    No,
    AlTerminar,
    Ya,
}

/// Todo lo que la ventana sabe.
pub struct Modelo {
    /// Pantalla que se está mirando.
    seccion: Seccion,
    ajustes: Ajustes,
    lugares: Vec<Lugar>,
    conocidas: Vec<Conocida>,
    pestanas: Vec<Pestana>,
    /// `None`: la pantalla para elegir carpeta.
    actual: Option<usize>,
    operacion: Option<Operacion>,
    dialogo: Option<Dialogo>,
    copias: Copias,
    historial: Historial,
    automatico: Automatico,
    carteles: Vec<Cartel>,
    menu: Option<bool>,

    datos: PathBuf,
    sistema: Arc<dyn Sistema>,
    trabajos: Trabajos<Entrega>,
    buzon: Receiver<Entrega>,
    fila: Fila,
    ahora: Instant,
    proximo_id: u64,
    guardar_a: Option<Instant>,
    /// Los ajustes que hay en el disco no se pudieron leer: no se escribe encima.
    sin_leer: bool,
    /// No se pudieron guardar los ajustes: se vuelve a probar al cerrar.
    sin_guardar: Arc<AtomicBool>,
    contando: bool,
    /// Cambió algo mientras se contaba: hay que contar otra vez.
    contar_otra_vez: bool,
    contadas: Option<Instant>,
    /// Cuándo volver a mirar lo que se había mirado recién y puede haber quedado viejo.
    mirar_a: Option<Instant>,
    revisar_automatico_a: Option<Instant>,
    preparando_deshacer: bool,
    cierre: Cierre,
    al_frente: bool,
}

impl Modelo {
    /// Arranca con lo que había la última vez. `datos`: la carpeta de datos del programa.
    pub fn nuevo(
        datos: PathBuf,
        lectura: Lectura,
        sistema: Arc<dyn Sistema>,
        despertar: Despertar,
    ) -> Modelo {
        let (trabajos, buzon) = Trabajos::nuevos(despertar);
        let lugares = sistema.conocidos();
        let ajustes = lectura.ajustes;
        let mut m = Modelo {
            seccion: Seccion::Ordenar,
            conocidas: lugares
                .iter()
                .map(|l| Conocida {
                    lugar: l.clone(),
                    cuanto: Cuanto::Contando,
                })
                .collect(),
            lugares,
            pestanas: Vec::new(),
            actual: None,
            operacion: None,
            dialogo: None,
            copias: Copias::default(),
            historial: Historial::default(),
            automatico: Automatico {
                disponible: sistema.puede_ser_automatico(),
                ..Automatico::default()
            },
            carteles: Vec::new(),
            menu: None,
            datos,
            sistema,
            trabajos,
            buzon,
            fila: Fila::default(),
            ahora: Instant::now(),
            proximo_id: 0,
            guardar_a: lectura.primera_vez.then(Instant::now),
            sin_leer: lectura.sin_leer.is_some(),
            sin_guardar: Arc::default(),
            contando: false,
            contar_otra_vez: false,
            contadas: None,
            mirar_a: None,
            revisar_automatico_a: None,
            preparando_deshacer: false,
            cierre: Cierre::No,
            al_frente: false,
            ajustes,
        };
        if let Some(aparte) = lectura.danado {
            m.avisar(
                Tono::Aviso,
                "No se pudieron leer tus ajustes, así que empiezan de cero.",
                vec![format!(
                    "Los anteriores quedaron guardados en {}.",
                    aparte.display()
                )],
                Vec::new(),
            );
        }
        if let Some(e) = lectura.sin_leer {
            m.avisar(
                Tono::Aviso,
                "Ahora no se pueden leer tus ajustes ni tus reglas.",
                vec![
                    format!("Los tiene otro programa o no hay permiso: {e}."),
                    "Siguen guardados. Cerrá el programa y volvé a abrirlo: mientras tanto, lo \
                     que cambies en Ajustes no se guarda."
                        .into(),
                ],
                Vec::new(),
            );
        }
        let actual = m.ajustes.actual.clone();
        for ruta in m.ajustes.abiertas.clone() {
            m.poner_pestana(&ruta);
        }
        m.actual = actual.and_then(|a| m.pestanas.iter().position(|p| p.es(&a)));
        m.copias.donde = m.donde_buscar();
        m.recuperar();
        m.contar_conocidas();
        m.leer_automatico();
        m.mirar_versiones();
        m
    }

    // ------------------------------------------------------------- para leer

    /// Pantalla que se está mirando.
    pub fn seccion(&self) -> Seccion {
        self.seccion
    }
    /// Ajustes. Se cambian con [`Modelo::cambiar_ajustes`].
    pub fn ajustes(&self) -> &Ajustes {
        &self.ajustes
    }
    /// Descargas, Escritorio, Documentos... con lo que tienen adentro.
    pub fn conocidas(&self) -> &[Conocida] {
        &self.conocidas
    }
    /// Carpetas abiertas.
    pub fn pestanas(&self) -> &[Pestana] {
        &self.pestanas
    }
    /// Cuál se está mirando. `None`: la pantalla para elegir carpeta.
    pub fn actual(&self) -> Option<usize> {
        self.actual
    }
    /// La que se está mirando.
    pub fn pestana(&self) -> Option<&Pestana> {
        self.pestanas.get(self.actual?)
    }
    /// La que se está mirando, para elegir archivos, buscar y demás.
    pub fn pestana_mut(&mut self) -> Option<&mut Pestana> {
        self.pestanas.get_mut(self.actual?)
    }
    /// Lo que está moviendo archivos, si hay algo.
    pub fn operacion(&self) -> Option<&Operacion> {
        self.operacion.as_ref()
    }
    /// Lo que hay que preguntar en una ventana aparte.
    pub fn dialogo(&self) -> Option<&Dialogo> {
        self.dialogo.as_ref()
    }
    /// La pantalla de copias.
    pub fn copias(&self) -> &Copias {
        &self.copias
    }
    /// La pantalla de copias, para elegir.
    pub fn copias_mut(&mut self) -> &mut Copias {
        &mut self.copias
    }
    /// La pantalla de historial.
    pub fn historial(&self) -> &Historial {
        &self.historial
    }
    /// La pantalla del modo automático.
    pub fn automatico(&self) -> &Automatico {
        &self.automatico
    }
    /// Lo que hay para contar, de lo más viejo a lo más nuevo.
    pub fn carteles(&self) -> &[Cartel] {
        &self.carteles
    }
    /// Si está puesta la opción del clic derecho. `None`: no se puede o no se sabe todavía.
    pub fn menu(&self) -> Option<bool> {
        self.menu
    }
    /// La hora del último [`Modelo::tick`].
    pub fn ahora(&self) -> Instant {
        self.ahora
    }
    /// Cómo llamar a una carpeta (`Descargas`).
    pub fn nombre(&self, ruta: &Path) -> String {
        lugares::nombre_de(ruta, &self.lugares)
    }
    /// Una ruta, corta y legible (`Descargas › PDF`).
    pub fn ruta_legible(&self, ruta: &Path) -> String {
        lugares::ruta_legible(ruta, &self.lugares)
    }
    /// La versión nueva, si hay una.
    pub fn version_nueva(&self) -> Option<&str> {
        self.ajustes
            .version_nueva
            .as_deref()
            .filter(|_| self.ajustes.avisar_versiones)
            .filter(|v| novedades::es_mas_nueva(v, env!("CARGO_PKG_VERSION")))
    }
    /// Para entregarle algo desde otro hilo (por ejemplo, la carpeta que se eligió).
    pub fn mensajero(&self) -> Trabajos<Entrega> {
        self.trabajos.clone()
    }

    // ------------------------------------------------------------ el tiempo

    /// Recibe lo que hicieron los otros hilos y hace lo que haya que hacer a esta hora.
    /// Devuelve en cuánto hay que volver a llamarlo, si nada pasa antes.
    pub fn tick(&mut self, ahora: Instant) -> Option<Duration> {
        self.ahora = ahora;
        while let Ok(f) = self.buzon.try_recv() {
            f(self);
        }
        self.analizar_pendientes();
        if self.guardar_a.is_some_and(|t| t <= ahora) {
            self.guardar();
        }
        if self.historial.buscar_a.is_some_and(|t| t <= ahora) {
            self.historial.buscar_a = None;
            self.buscar_ya();
        }
        if self.revisar_automatico_a.is_some_and(|t| t <= ahora) {
            self.revisar_automatico_a = None;
            self.leer_automatico();
        }
        if self.mirar_a.is_some_and(|t| t <= ahora) {
            self.mirar_a = None;
            self.mirar_otra_vez();
        }
        self.carteles.retain(|c| c.hasta.is_none_or(|h| h > ahora));
        self.sacar_carteles_viejos();

        // Lo que espera lugar para analizarse arranca cuando termina otro.
        let horas = self
            .pestanas
            .iter()
            .filter_map(|p| p.pendiente.filter(|t| *t > ahora))
            .chain(self.guardar_a)
            .chain(self.historial.buscar_a)
            .chain(self.revisar_automatico_a)
            .chain(self.mirar_a)
            .chain(self.carteles.iter().filter_map(|c| c.hasta))
            .map(|h| h.saturating_duration_since(ahora));
        // Lo que muestra un avance se redibuja seguido.
        let avance = if self.operacion.is_some() {
            Some(Duration::from_millis(33))
        } else if self.pestanas.iter().any(Pestana::analizando) || self.copias.avance().is_some() {
            Some(Duration::from_millis(100))
        } else {
            None
        };
        horas.chain(avance).min()
    }

    fn lanzar<T: Send + 'static>(
        &self,
        nombre: &str,
        trabajo: impl FnOnce() -> T + Send + 'static,
        al_terminar: impl FnOnce(&mut Modelo, Option<T>) + Send + 'static,
    ) {
        fn entrega<T: Send + 'static>(
            fin: Arc<Mutex<Option<impl FnOnce(&mut Modelo, Option<T>) + Send + 'static>>>,
            r: Option<T>,
        ) -> Entrega {
            Box::new(move |m| {
                let f = fin.lock().ok().and_then(|mut f| f.take());
                if let Some(f) = f {
                    f(m, r);
                }
            })
        }
        // Si el trabajo se rompe, `al_terminar` recibe `None`: nadie se queda esperando.
        let fin = Arc::new(Mutex::new(Some(al_terminar)));
        let si_falla = fin.clone();
        self.trabajos.lanzar(
            nombre,
            move || entrega(si_falla, None),
            move |_| {
                let r = trabajo();
                entrega(fin, Some(r))
            },
        );
    }

    // ------------------------------------------------------------- navegar

    /// Muestra una pantalla.
    pub fn ir_a(&mut self, s: Seccion) {
        self.seccion = s;
        match s {
            Seccion::Ordenar => self.contar_conocidas(),
            Seccion::Automatico => self.leer_automatico(),
            Seccion::Historial => {
                self.historial.viendo = None;
                self.leer_historial();
            }
            Seccion::Copias => {
                if self.copias.vencida {
                    self.buscar_copias();
                } else if matches!(self.copias.etapa, Etapa::Elegir) {
                    self.copias.donde = self.donde_buscar();
                }
                self.leer_apartadas();
            }
            Seccion::Ajustes => {
                self.leer_menu();
                self.leer_automatico();
            }
        }
    }

    /// Muestra una carpeta abierta o, con `None`, la pantalla para elegir otra.
    pub fn mostrar(&mut self, cual: Option<usize>) {
        self.actual = cual.filter(|i| *i < self.pestanas.len());
        self.ajustes.actual = self.pestana().map(|p| p.ruta.clone());
        self.guardar_pronto();
        if self.actual.is_none() {
            self.contar_conocidas();
        }
    }

    /// La persona volvió a la ventana: puede haber cambiado cualquier cosa.
    pub fn al_volver(&mut self) {
        if self.operacion.is_some() {
            return;
        }
        // Lo que se acaba de mirar, o se está mirando, puede no tener lo último: se vuelve a
        // mirar en un rato en vez de hacerlo dos veces seguidas.
        let ahora = self.ahora;
        let reciente = |t: Instant| ahora.saturating_duration_since(t) < RECIENTE;
        let mut falta = false;
        if self.seccion == Seccion::Ordenar && self.actual.is_none() {
            self.contar_otra_vez |= self.contando;
            falta = self.contadas.is_some_and(reciente);
        }
        for i in 0..self.pestanas.len() {
            let p = &mut self.pestanas[i];
            let recien = p.termino.is_some_and(reciente);
            if p.pendiente.is_some() {
                continue;
            } else if p.analizando() || recien {
                p.otra_vez = true;
                falta |= recien;
            } else {
                self.analizar(i);
            }
        }
        if falta {
            self.mirar_a = Some(self.ahora + RECIENTE);
        }
        match self.seccion {
            Seccion::Ordenar if self.actual.is_none() => self.contar_conocidas(),
            Seccion::Historial => self.leer_historial(),
            Seccion::Automatico => {
                self.leer_automatico();
                self.leer_historial();
            }
            Seccion::Copias => self.leer_apartadas(),
            Seccion::Ajustes => self.leer_automatico(),
            _ => {}
        }
    }

    fn mirar_otra_vez(&mut self) {
        // Si se está moviendo algo, al terminar se mira todo.
        if self.operacion.is_some() {
            return;
        }
        for i in 0..self.pestanas.len() {
            if self.pestanas[i].otra_vez && !self.pestanas[i].analizando() {
                self.analizar(i);
            }
        }
        if self.seccion == Seccion::Ordenar && self.actual.is_none() {
            self.contar_conocidas();
        }
    }

    /// F5: mirar de nuevo.
    pub fn actualizar(&mut self) {
        self.contadas = None;
        match (self.seccion, self.actual) {
            (Seccion::Ordenar, Some(i)) => {
                self.pestanas[i].hecho = None;
                self.analizar(i);
            }
            (s, _) => self.ir_a(s),
        }
    }

    /// Lo que pidió otra ventana, el proceso en segundo plano o el instalador.
    pub fn atender(&mut self, p: Pedido) {
        match p {
            Pedido::Abrir { carpetas } => {
                self.al_frente = true;
                if !carpetas.is_empty() {
                    self.abrir_varias(carpetas);
                }
            }
            Pedido::Historial => {
                self.al_frente = true;
                self.ir_a(Seccion::Historial);
            }
            Pedido::Automatico => {
                self.al_frente = true;
                self.ir_a(Seccion::Automatico);
            }
            Pedido::Novedades => {
                self.contadas = None;
                self.al_volver();
                self.leer_automatico();
                self.leer_historial();
            }
            Pedido::Cerrar => self.cerrar(true),
            Pedido::Configuracion
            | Pedido::Revisar
            | Pedido::Permitir { .. }
            | Pedido::Desconocido => {}
        }
    }

    /// Si hay que traer la ventana al frente. Lo dice una sola vez.
    pub fn al_frente(&mut self) -> bool {
        std::mem::take(&mut self.al_frente)
    }

    // ------------------------------------------------------------- carpetas

    fn poner_pestana(&mut self, ruta: &Path) -> usize {
        if let Some(i) = self.pestanas.iter().position(|p| p.es(ruta)) {
            return i;
        }
        self.proximo_id += 1;
        let mut p = Pestana::nueva(
            self.proximo_id,
            ruta.to_path_buf(),
            lugares::nombre_de(ruta, &self.lugares),
            self.ajustes.preferencias_de(ruta),
        );
        // Si es una de las conocidas, lo más probable es que ya esté todo listo.
        let lista = self
            .conocidas
            .iter()
            .find(|c| norm(&c.lugar.ruta) == norm(ruta))
            .and_then(|c| match &c.cuanto {
                Cuanto::Lista(v) => Some(v.clone()),
                _ => None,
            });
        if let Some(v) = lista {
            p.poner_vista(v, self.ahora);
        }
        // Se vuelve a mirar igual: puede haber cambiado desde que se contó.
        p.cambio(self.ahora, Duration::ZERO);
        self.pestanas.push(p);
        self.pestanas.len() - 1
    }

    /// Abre una carpeta (o muestra la que ya estaba abierta).
    pub fn abrir(&mut self, ruta: &Path) {
        let i = self.poner_pestana(ruta);
        self.seccion = Seccion::Ordenar;
        self.actual = Some(i);
        self.recordar_abiertas();
        self.analizar_pendientes();
    }

    /// Abre lo que la persona arrastró o eligió. Si es un archivo, abre la carpeta donde
    /// está.
    pub fn abrir_varias(&mut self, rutas: Vec<PathBuf>) {
        self.lanzar(
            "abrir",
            move || {
                let mut v: Vec<PathBuf> = Vec::new();
                for r in rutas {
                    let r = std::path::absolute(&r).unwrap_or(r);
                    let carpeta = match r.parent() {
                        Some(p) if r.is_file() => p.to_path_buf(),
                        _ => r,
                    };
                    if !v.iter().any(|x| norm(x) == norm(&carpeta)) {
                        v.push(carpeta);
                    }
                }
                v
            },
            |m, v| {
                let primera = v.as_ref().and_then(|v| v.first().cloned());
                for r in v.into_iter().flatten() {
                    m.poner_pestana(&r);
                }
                if let Some(r) = primera {
                    m.abrir(&r);
                }
            },
        );
    }

    /// Cierra una carpeta. No la toca: solo deja de mostrarla.
    pub fn cerrar_pestana(&mut self, i: usize) {
        let ocupada = |o: &Operacion| self.pestanas.get(i).is_some_and(|p| o.es_de(p.id));
        if i >= self.pestanas.len() || self.operacion.as_ref().is_some_and(ocupada) {
            return;
        }
        self.pestanas.remove(i);
        self.actual = match self.actual {
            Some(a) if a > i => Some(a - 1),
            Some(a) if a == i => (!self.pestanas.is_empty()).then(|| i.saturating_sub(1)),
            otra => otra,
        };
        self.recordar_abiertas();
        if self.actual.is_none() {
            self.contar_conocidas();
        }
    }

    fn recordar_abiertas(&mut self) {
        self.ajustes.abiertas = self.pestanas.iter().map(|p| p.ruta.clone()).collect();
        self.ajustes.actual = self.pestana().map(|p| p.ruta.clone());
        self.guardar_pronto();
    }

    fn opciones(&self, p: &Preferencias) -> Opciones {
        Opciones {
            no_tocar: std::env::current_exe().into_iter().collect(),
            ..self.ajustes.opciones(p)
        }
    }

    fn analizar_pendientes(&mut self) {
        // Lo que se está moviendo ahora no se analiza: cambiaría todo el tiempo.
        if self.operacion.is_some() {
            return;
        }
        let mut libres =
            A_LA_VEZ.saturating_sub(self.pestanas.iter().filter(|p| p.analizando()).count());
        // Primero la que la persona está mirando.
        let orden = self.actual.into_iter().chain(0..self.pestanas.len());
        for i in orden.collect::<Vec<_>>() {
            let toca = self.pestanas[i].pendiente.is_some_and(|t| t <= self.ahora);
            // La que se está mirando no espera a nadie: las otras pueden ser de un disco de red
            // que no contesta.
            let ya = self.actual == Some(i) || self.pestanas[i].analizando();
            if toca && (libres > 0 || ya) {
                libres = libres.saturating_sub(1);
                self.analizar(i);
            }
        }
    }

    fn analizar(&mut self, i: usize) {
        let p = &self.pestanas[i];
        let (id, ruta, modo) = (p.id, p.ruta.clone(), p.preferencias.modo);
        let opciones = Opciones {
            elegidas: p.elegidas.clone(),
            reacomodar: p.reacomodar,
            ..self.opciones(&p.preferencias)
        };
        // Si hay algo mejor para lo de «Otros» se averigua una vez, al abrirla.
        let primera = p.termino.is_none();
        let p = &mut self.pestanas[i];
        let version = p.por_analizar(self.ahora);
        let (cancelar, vistos) = (p.cancelar.clone(), p.vistos.clone());
        let anterior = p.vista().cloned();
        self.lanzar(
            "analizar",
            move || {
                let seguir = |n| {
                    vistos.store(n, Ordering::Relaxed);
                    !cancelar.load(Ordering::Relaxed)
                };
                let r = nucleo::planificar_con(&ruta, modo, &opciones, &seguir);
                let mejorables = match &r {
                    Ok(_) if primera => nucleo::mejorables(&ruta, modo, &opciones).ok(),
                    _ => None,
                };
                // Si falló porque la carpeta no está, no es culpa de la carpeta.
                let esta = r.is_ok() || nucleo::raiz_disponible(&ruta);
                (r.map(|p| Vista::renovar(p, anterior)), mejorables, esta)
            },
            move |m, r| m.llego_analisis(id, version, r),
        );
    }

    fn llego_analisis(
        &mut self,
        id: u64,
        version: u64,
        r: Option<(Resultado<Arc<Vista>>, Option<usize>, bool)>,
    ) {
        let ahora = self.ahora;
        let vigente = |p: &&mut Pestana| p.id == id && p.version == version;
        let Some(p) = self.pestanas.iter_mut().find(vigente) else {
            return;
        };
        if p.otra_vez {
            self.mirar_a = Some(ahora);
        }
        match r {
            Some((Ok(v), mejorables, _)) => {
                if let Some(n) = mejorables {
                    p.mejorables = n;
                }
                p.poner_vista(v, ahora);
            }
            Some((Err(_), _, false)) => p.poner_problema(Estado::NoDisponible, ahora),
            Some((Err(e), _, true)) => {
                p.poner_problema(Estado::Rechazada(e.to_string()), ahora);
            }
            None => p.poner_problema(
                Estado::Rechazada("Hubo un error del programa al mirar esta carpeta.".into()),
                ahora,
            ),
        }
    }

    /// Cambia cómo se ordena la carpeta que se está mirando.
    pub fn cambiar_preferencias(&mut self, f: impl FnOnce(&mut Preferencias)) {
        if let Some(i) = self.actual {
            self.cambiar_preferencias_de(i, f);
        }
    }

    fn cambiar_preferencias_de(&mut self, i: usize, f: impl FnOnce(&mut Preferencias)) {
        let Some(p) = self.pestanas.get_mut(i) else {
            return;
        };
        let antes = p.preferencias.clone();
        f(&mut p.preferencias);
        if p.preferencias == antes {
            return;
        }
        p.cambio(self.ahora, PRONTO);
        if p.preferencias.no_mover != antes.no_mover {
            self.copias.vencer();
        }
        self.ajustes.poner_preferencias(p.preferencias.clone());
        // El inicio cuenta lo que se ordenaría, y eso cambió.
        self.contadas = None;
        self.contar_otra_vez |= self.contando;
        self.guardar_pronto();
    }

    /// Elige a qué carpeta va un archivo (`None`: la que le toque). Si el nombre no sirve,
    /// devuelve por qué.
    pub fn elegir_destino(&mut self, i: u32, carpeta: Option<&str>) -> Result<(), String> {
        let escrita = carpeta.map(carpeta_escrita);
        let carpeta = escrita.as_deref();
        if let Some(problema) = carpeta.and_then(problema_de_carpeta) {
            return Err(problema);
        }
        if let Some(p) = self.actual.and_then(|a| self.pestanas.get_mut(a)) {
            p.elegir_destino(i, carpeta);
            p.cambio(self.ahora, Duration::ZERO);
        }
        if let Some(c) = carpeta {
            self.ajustes.recordar_carpeta(c);
            self.guardar_pronto();
        }
        Ok(())
    }

    /// Convierte en regla lo último que se eligió a mano.
    pub fn crear_regla(&mut self) {
        let Some(s) = self.pestana_mut().and_then(|p| p.sugerencia.take()) else {
            return;
        };
        self.cambiar_ajustes(|a| {
            a.agregar_regla(Regla {
                extension: Some(s.extension),
                contiene: None,
                accion: AccionDeRegla::Carpeta(s.carpeta),
            })
        });
    }

    /// Mueve también los archivos que se habían dejado por este motivo.
    pub fn mover_tambien(&mut self, motivo: Motivo) {
        // De «No mover nunca», solo lo que dejó quieto a alguno: lo demás puede ser para otro día.
        let nombres: Vec<String> = match self.pestana().and_then(Pestana::vista) {
            Some(v) if motivo == Motivo::Excluido => {
                let q = v.quietos.iter().filter(|q| q.motivo == motivo);
                q.flat_map(|q| &q.rutas)
                    .map(|r| nombre_de(r).to_string())
                    .collect()
            }
            _ => Vec::new(),
        };
        self.cambiar_preferencias(|p| match motivo {
            Motivo::AccesoDirecto => p.accesos_directos = true,
            Motivo::Temporal | Motivo::InternoDePrograma => p.internos = true,
            Motivo::Oculto => p.ocultos = true,
            Motivo::Excluido => p
                .no_mover
                .retain(|x| !nombres.iter().any(|n| nucleo::excluye(x, n))),
            _ => {}
        });
    }

    /// Un archivo de la carpeta que se está mirando se queda siempre donde está. Como sale de la
    /// lista, se dice cuál fue y se ofrece volver atrás.
    pub fn dejar_siempre(&mut self, nombre: &str) {
        let Some(carpeta) = self.pestana().map(|p| p.ruta.clone()) else {
            return;
        };
        let que = nombre.to_string();
        self.cambiar_preferencias(|p| p.no_mover.push(que.clone()));
        // Con uno alcanza: el anterior se encuentra buscándolo.
        self.carteles
            .retain(|c| !c.botones.iter().any(|(_, a)| es_volver_a_mover(a)));
        self.avisar(
            Tono::Nota,
            format!("{nombre} no se va a mover nunca"),
            Vec::new(),
            vec![(
                "Deshacer".to_string(),
                Accion::VolverAMover { carpeta, que },
            )],
        );
    }

    /// Saca esto de «No mover nunca» en `carpeta`, si sigue abierta.
    pub fn volver_a_mover(&mut self, carpeta: &Path, que: &[String]) {
        if let Some(i) = self.pestanas.iter().position(|p| p.ruta == carpeta) {
            self.cambiar_preferencias_de(i, |p| p.no_mover.retain(|x| !que.contains(x)));
        }
    }

    /// Qué hacer, por esta vez, con lo que ya estaba ordenado.
    pub fn reacomodar(&mut self, que: Reacomodar) {
        let ahora = self.ahora;
        if let Some(p) = self.pestana_mut().filter(|p| p.reacomodar != que) {
            p.reacomodar = que;
            p.cambio(ahora, Duration::ZERO);
        }
    }

    /// Averigua qué subcarpetas tiene la que se está mirando, para elegir en cuáles entrar.
    pub fn pedir_subcarpetas(&mut self) {
        let Some(p) = self.pestana() else { return };
        let (id, ruta, modo) = (p.id, p.ruta.clone(), p.preferencias.modo);
        let opciones = self.opciones(&p.preferencias);
        self.lanzar(
            "subcarpetas",
            move || nucleo::subcarpetas(ruta, modo, &opciones, &|| true),
            move |m, r| {
                if let Some(p) = m.pestanas.iter_mut().find(|p| p.id == id) {
                    p.subcarpetas = Some(r.and_then(Result::ok).unwrap_or_default());
                }
            },
        );
    }

    fn contar_conocidas(&mut self) {
        let reciente = |t: Instant| self.ahora.saturating_duration_since(t) < RECIENTE;
        if self.contando || self.contadas.is_some_and(reciente) || self.operacion.is_some() {
            return;
        }
        self.contando = true;
        let trabajo: Vec<_> = self
            .lugares
            .iter()
            .map(|l| {
                let p = self.ajustes.preferencias_de(&l.ruta);
                let conocida = self.conocidas.iter().find(|c| c.lugar == *l);
                let anterior = match conocida.map(|c| &c.cuanto) {
                    Some(Cuanto::Lista(v)) => Some(v.clone()),
                    _ => None,
                };
                (l.ruta.clone(), p.modo, self.opciones(&p), anterior)
            })
            .collect();
        let t = self.trabajos.clone();
        self.lanzar(
            "contar",
            move || {
                for (ruta, modo, opciones, anterior) in trabajo {
                    let r = nucleo::planificar(&ruta, modo, &opciones);
                    let cuanto = match r {
                        Ok(p) => Some(Cuanto::Lista(Vista::renovar(p, anterior))),
                        // Hay quien no tiene «Música»: no se muestra.
                        Err(_) if !nucleo::raiz_disponible(&ruta) => None,
                        Err(e) => Some(Cuanto::NoSePuede(e.to_string())),
                    };
                    t.enviar(Box::new(move |m| m.conto(&ruta, cuanto)));
                }
            },
            |m, _| m.termino_de_contar(),
        );
    }

    fn termino_de_contar(&mut self) {
        self.contando = false;
        if std::mem::take(&mut self.contar_otra_vez) {
            self.contar_conocidas();
        } else {
            self.contadas = Some(self.ahora);
        }
    }

    fn conto(&mut self, ruta: &Path, cuanto: Option<Cuanto>) {
        let i = self.conocidas.iter().position(|c| c.lugar.ruta == ruta);
        match (i, cuanto) {
            (Some(i), Some(c)) => {
                soltar(std::mem::replace(&mut self.conocidas[i].cuanto, c));
            }
            (Some(i), None) => {
                self.conocidas.remove(i);
            }
            // Volvió a estar: por ejemplo, está en un disco externo.
            (None, Some(cuanto)) => {
                let orden = |r: &Path| self.lugares.iter().position(|l| l.ruta == r);
                let Some(lugar) = orden(ruta).map(|i| self.lugares[i].clone()) else {
                    return;
                };
                let despues = |c: &Conocida| orden(&c.lugar.ruta) > orden(ruta);
                let i = self.conocidas.iter().position(despues);
                let i = i.unwrap_or(self.conocidas.len());
                self.conocidas.insert(i, Conocida { lugar, cuanto });
            }
            (None, None) => {}
        }
    }

    // ------------------------------------------------------------- ordenar

    /// Si no se puede empezar a mover nada: ya se está moviendo algo, o la ventana se va y lo
    /// que empiece quedaría a la mitad.
    fn ocupado(&self) -> bool {
        self.operacion.is_some() || self.cierre == Cierre::Ya
    }

    /// Ordena la carpeta que se está mirando o todas las abiertas.
    pub fn ordenar(&mut self, todas: bool) {
        if self.ocupado() {
            return;
        }
        let mut de = Vec::new();
        let mut planes = Vec::new();
        for (i, p) in self.pestanas.iter_mut().enumerate() {
            if (!todas && self.actual != Some(i)) || !p.se_puede_ordenar() {
                continue;
            }
            if let (Some(v), Some(plan)) = (p.vista().cloned(), p.plan()) {
                p.dejar_de_analizar();
                let sacados = v.len() - plan.len();
                de.push((p.id, v, sacados));
                planes.push(plan);
            }
        }
        // Con una carpeta dentro de otra, el mismo archivo no se mueve dos veces.
        controlador::quitar_repetidos(&mut planes);
        let total = planes.iter().map(|p| p.len()).sum();
        if total == 0 {
            return;
        }
        let o = Operacion::nueva(Que::Ordenar, total, self.ahora)
            .por_pestana(de.iter().map(|(id, ..)| *id).zip(&planes));
        let (hechos, detener) = (o.hechos.clone(), o.detener.clone());
        self.empezar(o);
        self.lanzar(
            "ordenar",
            move || {
                let a = controlador::aplicar_planes(
                    &planes,
                    TipoOperacion::Orden,
                    Some(Seguimiento {
                        avance: &mut |n, _| hechos.store(n, Ordering::Relaxed),
                        detener: &|| detener.load(Ordering::Relaxed),
                    }),
                );
                // Con muchos archivos, contarlos trabaría la ventana: se hace acá.
                de.into_iter()
                    .map(|(id, vista, sacados)| {
                        let h = que_paso(&a, &vista);
                        (id, h.map(|h| Hecho { sacados, ..h }))
                    })
                    .collect()
            },
            |m, hechos| m.termino_de_ordenar(hechos),
        );
    }

    fn termino_de_ordenar(&mut self, hechos: Option<Vec<(u64, Option<Hecho>)>>) {
        self.operacion = None;
        let Some(hechos) = hechos else {
            self.se_rompio();
            return;
        };
        // De cada una se sabe qué pasó con las demás: la persona ve una sola.
        let nombre = |id: u64| self.pestanas.iter().find(|p| p.id == id).map(|p| &p.nombre);
        let mut cortes = hechos.iter().filter_map(|(_, h)| h.as_ref()?.corte);
        let detenido = cortes.any(|(c, _)| c == Corte::Detenida);
        let todas: Vec<Otra> = hechos
            .iter()
            .filter_map(|(id, h)| Some(Otra::nueva(*id, nombre(*id)?, h.as_ref(), detenido)))
            .collect();
        let a_la_vista = self.pestana().map(|p| p.id);
        if hechos
            .iter()
            .any(|(id, h)| h.is_none() && Some(*id) == a_la_vista)
        {
            self.contar_las_otras(&todas);
        }
        for (id, hecho) in hechos {
            let Some(p) = self.pestanas.iter_mut().find(|p| p.id == id) else {
                continue;
            };
            if let Some(mut h) = hecho {
                h.otras = todas.iter().filter(|o| o.pestana != id).cloned().collect();
                p.hecho = Some(h);
            }
            p.sugerencia = None;
            p.reacomodar = Reacomodar::Nada;
            p.mejorables = 0;
        }
        self.despues_de_mover();
    }

    /// Se detuvo antes de llegar a la carpeta que se está mirando: ahí no hay nada que contar, y
    /// lo que se ordenó en las otras no se vería.
    fn contar_las_otras(&mut self, todas: &[Otra]) {
        let texto = crate::textos::otras_ordenadas(None, todas);
        let detalle = crate::textos::sin_llegar(todas);
        let ids = todas.iter().flat_map(|o| o.ids.clone()).collect();
        if let Some(texto) = texto {
            self.avisar(
                Tono::Nota,
                texto,
                detalle.into_iter().collect(),
                vec![("Deshacer".to_string(), Accion::Deshacer(ids))],
            );
        }
    }

    /// Después de mover archivos cambió todo lo que se estaba mostrando.
    fn despues_de_mover(&mut self) {
        for p in &mut self.pestanas {
            p.cambio(self.ahora, Duration::ZERO);
        }
        self.contadas = None;
        self.contar_otra_vez = self.contando;
        self.contar_conocidas();
        self.leer_historial();
        match self.seccion {
            Seccion::Copias => self.leer_apartadas(),
            Seccion::Automatico => self.leer_automatico(),
            _ => {}
        }
        self.copias.vencer();
        if self.copias.vencida && self.seccion == Seccion::Copias {
            self.buscar_copias();
        }
        if self.dialogo == Some(Dialogo::Cerrar) {
            self.dialogo = None;
        }
        if self.cierre == Cierre::AlTerminar {
            self.cierre = Cierre::Ya;
        }
    }

    /// Lo que se contó antes de esto ya es viejo, salvo lo que espere una respuesta.
    fn empezar(&mut self, o: Operacion) {
        self.carteles.retain(|c| c.hasta.is_none());
        self.operacion = Some(o);
        for p in &mut self.pestanas {
            p.dejar_de_analizar();
        }
    }

    fn se_rompio(&mut self) {
        self.avisar(
            Tono::Mal,
            "Hubo un error del programa mientras se movían archivos.",
            vec!["Lo que se llegó a mover quedó en Historial y se puede deshacer.".into()],
            vec![("Ver historial".into(), Accion::VerHistorial)],
        );
        // El motor anota cada archivo antes de moverlo: con eso se completa el historial.
        self.recuperar();
        self.despues_de_mover();
    }

    /// Pide que pare lo que se está haciendo. Lo hecho se puede deshacer.
    pub fn detener(&self) {
        if let Some(o) = &self.operacion {
            o.detener();
        }
    }

    fn recuperar(&mut self) {
        self.lanzar("recuperar", core_historial::recuperar, |m, r| {
            for i in r.and_then(Result::ok).unwrap_or_default().interrumpidas {
                let nombre = m.nombre(Path::new(&i.raiz));
                let titulo = format!("La última vez se cortó mientras se ordenaba {nombre}.");
                let detalle = match i.movidos {
                    0 => "No se llegó a mover ningún archivo.".to_string(),
                    n => format!(
                        "Se {} {} de {}. Podés deshacerlo o volver a ordenar.",
                        if n == 1 {
                            "había movido"
                        } else {
                            "habían movido"
                        },
                        miles(n),
                        archivos_y_carpetas(i.planificados, 0)
                    ),
                };
                let botones = if i.movidos == 0 {
                    Vec::new()
                } else {
                    vec![("Deshacer".to_string(), Accion::Deshacer(vec![i.id]))]
                };
                m.avisar(Tono::Aviso, titulo, vec![detalle], botones);
            }
            m.leer_historial();
        });
    }

    // ------------------------------------------------------------- deshacer

    /// Vuelve atrás estas operaciones. Si hay algo que la persona no espera, antes pregunta.
    pub fn pedir_deshacer(&mut self, ids: Vec<String>) {
        if self.ocupado() || self.preparando_deshacer || ids.is_empty() {
            return;
        }
        self.preparando_deshacer = true;
        let lugares = self.lugares.clone();
        self.lanzar(
            "deshacer",
            move || preparar_deshacer(ids, &lugares),
            |m, r| {
                m.preparando_deshacer = false;
                match r {
                    // Mientras se averiguaba, la persona se puso a ordenar otra cosa.
                    Some(Ok(_)) if m.operacion.is_some() => m.avisar_error(
                        "No se pudo deshacer.",
                        "Se están moviendo archivos: volvé a intentar cuando termine.",
                    ),
                    Some(Ok(p)) if !p.ensayo.disponible => {
                        let cual = enumerar(&p.sin_abrir);
                        m.avisar(
                            Tono::Aviso,
                            format!("Ahora no se puede abrir {cual}."),
                            vec![
                                "Si es de un pendrive, un disco externo o la red, conectalo; si le \
                                 cambiaste el nombre, volvé a ponerle el que tenía."
                                    .into(),
                            ],
                            Vec::new(),
                        );
                    }
                    Some(Ok(p)) if p.hace_falta() => m.dialogo = Some(Dialogo::Deshacer(p)),
                    Some(Ok(p)) => m.deshacer(p.ids, p.total, false),
                    Some(Err(e)) => m.avisar_error("No se pudo deshacer.", &e.to_string()),
                    None => m.avisar_error("No se pudo deshacer.", "Hubo un error del programa."),
                }
            },
        );
    }

    /// La persona aceptó volver atrás. `con_otro_nombre`: los que tienen su lugar ocupado
    /// vuelven igual, con un número en el nombre.
    pub fn confirmar_deshacer(&mut self, con_otro_nombre: bool) {
        if let Some(Dialogo::Deshacer(p)) = self.dialogo.take() {
            self.deshacer(p.ids, p.total, con_otro_nombre);
        }
    }

    fn deshacer(&mut self, ids: Vec<String>, total: usize, con_otro_nombre: bool) {
        if self.ocupado() {
            return;
        }
        let o = Operacion::nueva(Que::Deshacer, total, self.ahora);
        let (hechos, detener) = (o.hechos.clone(), o.detener.clone());
        self.empezar(o);
        self.lanzar(
            "deshacer",
            move || {
                let d = controlador::deshacer_ids(
                    &ids,
                    OpcionesDeshacer { con_otro_nombre },
                    &mut Seguimiento {
                        avance: &mut |n, _| hechos.store(n, Ordering::Relaxed),
                        detener: &|| detener.load(Ordering::Relaxed),
                    },
                )?;
                Ok((Vuelta::nueva(&d, &ids), ids))
            },
            |m, r| m.termino_de_deshacer(None, r),
        );
    }

    /// Devuelve a su lugar un archivo que se encontró buscando. El resto de lo que se ordenó
    /// con él queda como está.
    pub fn devolver(&mut self, a: Encontrado, con_otro_nombre: bool) {
        if self.operacion.is_some() || self.preparando_deshacer {
            return;
        }
        self.empezar(Operacion::nueva(Que::Deshacer, 1, self.ahora));
        let (id, ruta) = (a.id.clone(), a.ruta.clone());
        self.lanzar(
            "devolver",
            move || {
                let d =
                    controlador::devolver_uno(&id, &ruta, OpcionesDeshacer { con_otro_nombre })?;
                let ids = vec![id];
                Ok((Vuelta::nueva(&d, &ids), ids))
            },
            move |m, r| m.termino_de_deshacer(Some(a), r),
        );
    }

    /// `solo`: el archivo que se devolvió, si no fue la operación entera.
    fn termino_de_deshacer(
        &mut self,
        solo: Option<Encontrado>,
        r: Option<Resultado<(Vuelta, Vec<String>)>>,
    ) {
        self.operacion = None;
        let (mut v, ids) = match r {
            Some(Ok(v)) => v,
            Some(Err(e)) => {
                self.avisar_error("No se pudo deshacer.", &e.to_string());
                self.despues_de_mover();
                return;
            }
            None => {
                self.se_rompio();
                return;
            }
        };
        if let Some(a) = &solo {
            v.nombrar(a, &self.nombre(a.origen.parent().unwrap_or(&a.origen)));
        }
        let mut botones = Vec::new();
        if v.ocupados > 0 {
            botones.push((
                "Devolver con otro nombre".to_string(),
                match solo {
                    Some(a) => Accion::DevolverUnoConOtroNombre(a),
                    None => Accion::DevolverConOtroNombre(v.pendientes.clone()),
                },
            ));
        }
        let tono = if v.completa { Tono::Bien } else { Tono::Aviso };
        self.avisar(tono, v.titulo, v.detalles, botones);
        // Lo que se había contado de esas carpetas ya no es así.
        for p in &mut self.pestanas {
            if p.hecho
                .as_ref()
                .is_some_and(|h| h.ids.iter().any(|i| ids.contains(i)))
            {
                p.hecho = None;
            }
            // En las que siguen ordenadas, esas ya no se cuentan ni se deshacen con ellas.
            if let Some(h) = &mut p.hecho {
                h.otras.retain(|o| !o.ids.iter().any(|i| ids.contains(i)));
            }
        }
        if let Etapa::Hecho(h) = &self.copias.etapa {
            if h.ids.iter().any(|i| ids.contains(i)) {
                self.copias.etapa = Etapa::Elegir;
            }
        }
        self.despues_de_mover();
    }

    // ------------------------------------------------------------- diálogos

    /// Abre una pregunta (sacar algo del historial, vaciarlo).
    pub fn preguntar(&mut self, d: Dialogo) {
        self.dialogo = Some(d);
    }

    /// La persona no quiso.
    pub fn cancelar_dialogo(&mut self) {
        self.dialogo = None;
    }

    /// Saca del historial lo que se preguntó. Los archivos no se tocan.
    pub fn confirmar_olvidar(&mut self) {
        let cual = match self.dialogo.take() {
            Some(Dialogo::Olvidar(id)) => Some(id),
            Some(Dialogo::OlvidarTodo) => None,
            otro => {
                self.dialogo = otro;
                return;
            }
        };
        self.lanzar(
            "olvidar",
            move || match cual {
                Some(id) => core_historial::olvidar(&id),
                None => core_historial::olvidar_todo().map(|_| ()),
            },
            |m, r| {
                if let Some(Err(e)) = r {
                    m.avisar_error("No se pudo quitar del historial.", &e.to_string());
                }
                m.leer_historial();
            },
        );
    }

    // ------------------------------------------------------------- historial

    fn leer_historial(&mut self) {
        if self.historial.leyendo {
            self.historial.otra_vez = true;
            return;
        }
        self.historial.leyendo = true;
        self.lanzar("historial", core_historial::resumenes, |m, r| {
            m.historial.leyendo = false;
            match r {
                Some(Ok(r)) => m.historial.poner(r),
                Some(Err(e)) => m.historial.error = Some(e.to_string()),
                None => m.historial.error = Some("Hubo un error del programa.".into()),
            }
            if std::mem::take(&mut m.historial.otra_vez) {
                m.leer_historial();
            } else {
                if !m.historial.busqueda().trim().is_empty() {
                    m.buscar_ya();
                }
                m.mirar_operacion();
            }
        });
    }

    /// Abre una operación para ver qué archivos movió.
    pub fn ver_operacion(&mut self, id: &str) {
        self.historial.viendo = Some(Viendo {
            id: id.to_string(),
            archivos: None,
        });
        self.mirar_operacion();
    }

    /// Vuelve a la lista de operaciones.
    pub fn dejar_de_ver(&mut self) {
        self.historial.viendo = None;
    }

    fn mirar_operacion(&mut self) {
        let Some(id) = self.historial.viendo.as_ref().map(|v| v.id.clone()) else {
            return;
        };
        let indice = self.historial.indice.clone();
        let lectura = self.historial.lectura;
        self.lanzar(
            "ver",
            move || {
                let indice = indice.unwrap_or_else(|| Arc::new(Indice::leer().unwrap_or_default()));
                let mut v: Vec<Hallado> = indice.de(&id).map(Hallado::de).collect();
                v.sort_by_cached_key(|x| {
                    let carpeta = x.archivo.ruta.parent().map(Path::to_path_buf);
                    (carpeta, x.archivo.nombre.to_lowercase())
                });
                (id, v)
            },
            move |m, r| {
                let (id, v) = r.unwrap_or_default();
                // Con otra lectura en el medio, ya se está mirando de nuevo.
                let vale = m.historial.lectura == lectura;
                let viendo = m.historial.viendo.as_mut();
                if let Some(d) = viendo.filter(|d| vale && d.id == id) {
                    d.archivos = Some(v);
                }
            },
        );
    }

    /// Busca dónde quedó un archivo.
    pub fn buscar_en_historial(&mut self, texto: &str) {
        if texto == self.historial.busqueda() {
            return;
        }
        self.historial.poner_busqueda(texto);
        self.historial.buscar_a = (!texto.trim().is_empty()).then(|| self.ahora + AL_ESCRIBIR);
    }

    fn buscar_ya(&mut self) {
        let texto = self.historial.busqueda().to_string();
        let version = self.historial.version_busqueda;
        let indice = self.historial.indice.clone();
        let lectura = self.historial.lectura;
        self.lanzar(
            "buscar",
            move || {
                let i = match indice {
                    Some(i) => i,
                    None => Arc::new(Indice::leer().unwrap_or_default()),
                };
                let (v, total) = i.buscar(&texto, historial::LIMITE);
                let v: Vec<Hallado> = v.into_iter().map(Hallado::de).collect();
                (i, v, total)
            },
            move |m, r| {
                m.historial
                    .encontro(lectura, version, r.unwrap_or_default())
            },
        );
    }

    // ------------------------------------------------------------- copias

    fn donde_buscar(&self) -> Vec<Donde> {
        let mut v = self.copias.donde.clone();
        let abiertas = self.pestanas.iter().map(|p| (&p.ruta, true));
        // Buscar en videos y música puede tardar mucho: solo si la persona lo pide.
        let conocidas = self.conocidas.iter().map(|c| {
            (
                &c.lugar.ruta,
                !matches!(c.lugar.nombre, "Videos" | "Música"),
            )
        });
        for (ruta, elegida) in conocidas.chain(abiertas) {
            if !v.iter().any(|d| norm(&d.ruta) == norm(ruta)) {
                v.push(Donde {
                    ruta: ruta.clone(),
                    nombre: self.nombre(ruta),
                    elegida,
                });
            }
        }
        v
    }

    /// Agrega una carpeta donde buscar copias.
    pub fn buscar_copias_tambien_en(&mut self, ruta: &Path) {
        let nombre = self.nombre(ruta);
        match self
            .copias
            .donde
            .iter_mut()
            .find(|d| norm(&d.ruta) == norm(ruta))
        {
            Some(d) => d.elegida = true,
            None => self.copias.donde.push(Donde {
                ruta: ruta.to_path_buf(),
                nombre,
                elegida: true,
            }),
        }
    }

    /// Busca copias en las carpetas elegidas.
    pub fn buscar_copias(&mut self) {
        let raices = self.copias.elegidas();
        if raices.is_empty() {
            return;
        }
        self.copias.volver();
        let version = self.copias.version;
        let avance = Arc::new(Mutex::new(duplicados::Avance::default()));
        let cancelar = Arc::new(AtomicBool::new(false));
        self.copias.etapa = Etapa::Buscando {
            avance: avance.clone(),
            cancelar: cancelar.clone(),
        };
        let ajustes = self.ajustes.clone();
        self.lanzar(
            "copias",
            move || {
                let mut contar = |a| {
                    if let Ok(mut x) = avance.lock() {
                        *x = a;
                    }
                };
                duplicados::buscar_con(&raices, &ajustes.para_copias(), &mut contar, &|| {
                    cancelar.load(Ordering::Relaxed)
                })
            },
            move |m, r| {
                if m.copias.version != version {
                    return;
                }
                match r {
                    Some(Ok(h)) => m.copias.poner(h),
                    Some(Err(Error::Cancelado)) => m.copias.etapa = Etapa::Elegir,
                    Some(Err(e)) => m.copias.etapa = Etapa::Problema(e.to_string()),
                    None => {
                        m.copias.etapa = Etapa::Problema("Hubo un error del programa.".into());
                    }
                }
            },
        );
    }

    /// Lleva a «Copias para revisar» las que sobran. Queda en el historial.
    pub fn apartar_copias(&mut self) {
        let Some(r) = self.copias.resultado().cloned() else {
            return;
        };
        let (cuantas, _) = r.cuenta();
        if self.ocupado() || cuantas == 0 {
            return;
        }
        let raices = self.copias.elegidas();
        let o = Operacion::nueva(Que::Apartar, cuantas, self.ahora);
        let (hechos, detener) = (o.hechos.clone(), o.detener.clone());
        self.empezar(o);
        self.lanzar(
            "apartar",
            move || {
                let planes = duplicados::planes(&raices, &r.hallazgos.grupos, &r.sobran())?;
                let a = controlador::aplicar_planes(
                    &planes,
                    TipoOperacion::Copias,
                    Some(Seguimiento {
                        avance: &mut |n, _| hechos.store(n, Ordering::Relaxed),
                        detener: &|| detener.load(Ordering::Relaxed),
                    }),
                );
                Ok(Hecho::de_todo(&a))
            },
            |m, r: Option<Resultado<Hecho>>| {
                m.operacion = None;
                m.copias.etapa = match r {
                    Some(Ok(h)) => Etapa::Hecho(Box::new(h)),
                    Some(Err(e)) => Etapa::Problema(e.to_string()),
                    None => {
                        m.copias.etapa = Etapa::Elegir;
                        m.se_rompio();
                        return;
                    }
                };
                m.despues_de_mover();
            },
        );
    }

    // ------------------------------------------------------------- automático

    fn leer_automatico(&mut self) {
        if !self.automatico.disponible {
            return;
        }
        let version = self.automatico.version;
        let (s, t) = (self.sistema.clone(), self.trabajos.clone());
        // En la misma fila que los cambios: si hay uno sin guardar, se lee después de él.
        self.fila.agregar(move || {
            let leida = Configuracion::leer();
            let (arranque, en_marcha) = (s.arranque(), s.hay_segundo_plano());
            if en_marcha && matches!(leida, Leida::Danada(_)) {
                // El que las cuida todavía sabe qué decía: la vuelve a guardar y avisa.
                let _ = s.avisar_segundo_plano(&Pedido::Configuracion);
            }
            t.enviar(Box::new(move |m| {
                if m.automatico.version == version {
                    m.poner_lo_leido(leida);
                    m.automatico.arranque = Some(arranque);
                    m.automatico.en_marcha = en_marcha;
                    m.mirar_situaciones();
                    m.retomar_automatico();
                }
            }));
        });
    }

    fn poner_lo_leido(&mut self, leida: Leida) {
        let a = &mut self.automatico;
        let antes = crate::textos::lista_danada(a);
        (a.sin_leer, a.danada) = (None, None);
        match leida {
            Leida::Bien(c) => a.en_disco = c,
            Leida::Danada(aparte) => {
                a.en_disco = Configuracion::default();
                a.danada = Some(aparte);
            }
            // Vale lo que ya se sabía: que ahora no se pueda leer no es que no haya nada.
            Leida::SinLeer(e) => a.sin_leer = Some(e),
        }
        a.config = a.en_disco.clone();
        // Se dice una vez, y en su pantalla lo dice ella.
        let aca = self.seccion == Seccion::Automatico;
        match (antes, crate::textos::lista_danada(a)) {
            (None, Some(t)) if !aca => {
                self.avisar(Tono::Aviso, t.titulo, vec![t.bajada], Vec::new());
            }
            (Some(t), sigue) if aca || sigue.is_none() => {
                self.carteles.retain(|c| c.texto != t.titulo);
            }
            _ => {}
        }
    }

    /// Cuenta lo que hay en cada carpeta que se cuida. Puede tardar.
    fn mirar_situaciones(&mut self) {
        let version = self.automatico.version;
        let (config, ajustes) = (self.automatico.config.clone(), self.ajustes.clone());
        let empezo = Instant::now();
        self.lanzar(
            "automático",
            move || {
                let ahora = SystemTime::now();
                Vigilante::abrir()
                    .map(|v| v.situacion(&config, ahora, &|r| ajustes.para_automatico(r)))
                    .unwrap_or_default()
            },
            move |m, r| {
                if m.automatico.version == version {
                    m.automatico.situaciones = r.unwrap_or_default();
                }
                // Con la pantalla a la vista se cuenta de nuevo cada tanto. Recién ahora que
                // terminó: con un disco que no contesta no se junta una cuenta atrás de otra.
                let a = &m.automatico;
                let se_mira = m.seccion == Seccion::Automatico && a.config.hay_algo_que_hacer();
                if (se_mira || a.sin_leer.is_some()) && m.revisar_automatico_a.is_none() {
                    let descanso = CONTAR_CADA.max(empezo.elapsed() * DESCANSO);
                    m.revisar_automatico_a = Some(m.ahora + descanso);
                }
            },
        );
    }

    /// Si hay carpetas para cuidar y nadie las cuida (se cerró, se actualizó el programa),
    /// vuelve a poner en marcha al que lo hace. Lo intenta una vez al abrir la ventana y otra
    /// después de cada cambio.
    fn retomar_automatico(&mut self) {
        if self.automatico.sin_leer.is_some() {
            return; // cuando se sepa qué hay que cuidar
        }
        if !std::mem::replace(&mut self.automatico.retomado, true) && self.automatico.parado() {
            self.aplicar_automatico(|_| {});
        }
    }

    /// Cambia la configuración. Si el proceso que cuida justo se estaba cerrando, el aviso se
    /// pierde: por eso, si al rato no está andando, se lo vuelve a poner en marcha una vez.
    fn editar_automatico(&mut self, f: impl Fn(&mut Configuracion) + Send + 'static) {
        self.automatico.retomado = false;
        self.aplicar_automatico(f);
    }

    /// Primero lo que se ve y después lo guardado, en orden.
    fn aplicar_automatico(&mut self, f: impl Fn(&mut Configuracion) + Send + 'static) {
        f(&mut self.automatico.config);
        self.guardar_automatico(move || Configuracion::editar(f));
    }

    fn guardar_automatico(
        &mut self,
        guardar: impl FnOnce() -> Resultado<Configuracion> + Send + 'static,
    ) {
        self.automatico.version += 1;
        self.automatico.error = None;
        self.automatico.cambiando = true;
        let version = self.automatico.version;
        let arrancar = self.ajustes.arrancar_solo;
        let (s, t) = (self.sistema.clone(), self.trabajos.clone());
        self.fila.agregar(move || {
            let en_marcha = match guardar() {
                Ok(c) => poner_en_marcha(&*s, &c, arrancar),
                Err(e) => Err(e.to_string()),
            };
            // Si no se pudo, lo que se ve vuelve a ser lo que hay.
            let (leida, arranque) = (Configuracion::leer(), s.arranque());
            t.enviar(Box::new(move |m| {
                if m.automatico.version != version {
                    return;
                }
                m.automatico.cambiando = false;
                m.automatico.arranque = Some(arranque);
                match en_marcha {
                    Ok(si) => m.automatico.en_marcha = si,
                    Err(e) => m.no_cambio_lo_automatico(e),
                }
                m.poner_lo_leido(leida);
                m.mirar_situaciones();
                // Con el proceso ya andando, se vuelve a mirar cómo quedó todo.
                m.revisar_automatico_a = Some(m.ahora + Duration::from_secs(2));
            }));
        });
    }

    /// En su pantalla lo dice ella. Se puede cambiar también desde otras.
    fn no_cambio_lo_automatico(&mut self, e: String) {
        if self.seccion != Seccion::Automatico {
            self.avisar_error("No se pudo guardar el cambio.", &e);
        }
        self.automatico.error = Some(e);
    }

    /// La persona ya sabe que se dañó la lista de carpetas y no quiere elegir ninguna: se guarda
    /// una vacía.
    pub fn empezar_sin_carpetas(&mut self) {
        self.guardar_automatico(|| {
            let vacia = Configuracion::default();
            vacia.guardar().map(|()| vacia)
        });
    }

    /// Cambia cómo se cuida una carpeta. Si no estaba, la agrega encendida.
    pub fn cambiar_automatico(&mut self, ruta: &Path, f: impl Fn(&mut Vigilada) + Send + 'static) {
        let ruta = ruta.to_path_buf();
        self.editar_automatico(move |c| automatico::cambiar(c, &ruta, &f));
    }

    /// Mantiene ordenada una carpeta sin que haya que volver a pedirlo.
    pub fn mantener_ordenada(&mut self, ruta: &Path) {
        self.cambiar_automatico(ruta, |v| {
            v.activa = true;
            v.cuidado = organizador_core::automatico::Cuidado::Ordenar;
        });
    }

    /// Deja de mostrar una carpeta en el modo automático.
    pub fn quitar_automatico(&mut self, ruta: &Path) {
        let clave = norm(ruta);
        self.editar_automatico(move |c| c.carpetas.retain(|x| norm(&x.ruta) != clave));
    }

    /// Pausa todo hasta ese momento (segundos desde 1970) o, con `None`, sigue.
    pub fn pausar(&mut self, hasta: Option<i64>) {
        self.editar_automatico(move |c| c.pausado_hasta = hasta);
    }

    /// Que el modo automático arranque con la sesión, o que no.
    pub fn poner_arrancar_solo(&mut self, si: bool) {
        self.cambiar_ajustes(|a| a.arrancar_solo = si);
        self.editar_automatico(|_| {});
    }

    /// Ordena ahora los archivos que el modo automático dejó esperando por ser muchos.
    pub fn permitir_automatico(&mut self, ruta: &Path) {
        let p = Pedido::Permitir {
            carpeta: ruta.to_path_buf(),
        };
        let s = self.sistema.clone();
        self.fila.agregar(move || {
            let _ = s.avisar_segundo_plano(&p);
        });
        self.revisar_automatico_a = Some(self.ahora + Duration::from_secs(3));
    }

    // ------------------------------------------------------------- ajustes

    /// Cambia los ajustes y los guarda.
    pub fn cambiar_ajustes(&mut self, f: impl FnOnce(&mut Ajustes)) {
        let antes = self.ajustes.clone();
        f(&mut self.ajustes);
        if self.ajustes == antes {
            return;
        }
        self.guardar_pronto();
        if antes.reglas != self.ajustes.reglas {
            self.copias.vencer();
        }
        if (antes.simples, &antes.reglas) != (self.ajustes.simples, &self.ajustes.reglas) {
            for p in &mut self.pestanas {
                p.cambio(self.ahora, PRONTO);
            }
            self.contadas = None;
            self.contar_otra_vez |= self.contando;
        }
    }

    fn guardar_pronto(&mut self) {
        self.guardar_a = Some(self.ahora + GUARDAR);
    }

    fn guardar(&mut self) {
        self.guardar_a = None;
        if self.sin_leer {
            return;
        }
        let (json, datos) = (self.ajustes.a_json(), self.datos.clone());
        let (s, t) = (self.sistema.clone(), self.trabajos.clone());
        let sin_guardar = self.sin_guardar.clone();
        self.fila.agregar(move || {
            let r = ajustes::escribir(&datos, &json);
            sin_guardar.store(r.is_err(), Ordering::Relaxed);
            match r {
                // Las reglas y el criterio de cada carpeta valen también para el automático.
                Ok(()) => {
                    let _ = s.avisar_segundo_plano(&Pedido::Configuracion);
                }
                Err(e) => {
                    let e = organizador_core::textos::strerror(&e);
                    t.enviar(Box::new(move |m| {
                        m.avisar_error("No se pudieron guardar los ajustes.", &e);
                    }));
                }
            }
        });
    }

    fn leer_menu(&mut self) {
        let s = self.sistema.clone();
        if s.menu_disponible() {
            self.lanzar("menú", move || s.menu_activo(), |m, r| m.menu = r);
        }
    }

    /// Pone o saca «Ordenar con Organizador» del clic derecho en las carpetas.
    pub fn poner_menu(&mut self, si: bool) {
        self.menu = Some(si);
        let s = self.sistema.clone();
        self.lanzar(
            "menú",
            move || (s.poner_menu(si), s.menu_activo()),
            |m, r| {
                if let Some((r, activo)) = r {
                    m.menu = Some(activo);
                    if let Err(e) = r {
                        let e = organizador_core::textos::strerror(&e);
                        m.avisar_error("No se pudo cambiar el menú del clic derecho.", &e);
                    }
                }
            },
        );
    }

    fn mirar_versiones(&mut self) {
        let ahora = chrono::Utc::now().timestamp();
        if self.ajustes.ultima_consulta.is_none() {
            self.cambiar_ajustes(|a| a.ultima_consulta = Some(ahora));
        }
        if !novedades::toca(&self.ajustes, ahora) {
            return;
        }
        let s = self.sistema.clone();
        self.lanzar(
            "novedades",
            move || s.leer_de_internet(novedades::SERVIDOR, &novedades::ruta()),
            move |m, r| {
                // Sin internet no pasa nada: se vuelve a probar la próxima vez que se abra.
                if let Some(Ok(texto)) = r {
                    m.cambiar_ajustes(|a| {
                        a.ultima_consulta = Some(ahora);
                        a.version_nueva = novedades::interpretar(&texto);
                    });
                }
            },
        );
    }

    // ------------------------------------------------------------- carteles

    fn avisar(
        &mut self,
        tono: Tono,
        texto: impl Into<String>,
        detalles: Vec<String>,
        botones: Vec<(String, Accion)>,
    ) {
        self.proximo_id += 1;
        let texto = texto.into();
        // Lo que falló o pide decidir algo se queda hasta que la persona lo cierre.
        let puede_irse = |a: &Accion| {
            matches!(
                a,
                Accion::Abrir(_) | Accion::AbrirPapelera | Accion::VerHistorial
            ) || es_volver_a_mover(a) // también se puede desde el buscador
        };
        let se_va =
            matches!(tono, Tono::Bien | Tono::Nota) && botones.iter().all(|(_, a)| puede_irse(a));
        let dura = CARTEL * if botones.is_empty() { 1 } else { 2 };
        self.carteles.retain(|c| c.texto != texto);
        if self.carteles.len() >= 3 {
            self.carteles.remove(0);
        }
        self.carteles.push(Cartel {
            id: self.proximo_id,
            tono,
            texto,
            detalles,
            botones,
            hasta: se_va.then(|| self.ahora + dura),
        });
    }

    /// Los que ofrecen volver atrás algo que ya se cambió de otra manera, o en una carpeta que se
    /// cerró, no sirven más.
    fn sacar_carteles_viejos(&mut self) {
        let pestanas = &self.pestanas;
        let vale = |a: &Accion| match a {
            Accion::VolverAMover { carpeta, que } => pestanas
                .iter()
                .any(|p| p.ruta == *carpeta && p.preferencias.no_mover.contains(que)),
            _ => true,
        };
        self.carteles
            .retain(|c| c.botones.iter().all(|(_, a)| vale(a)));
    }

    /// Un dato que se va solo («Copiado»).
    pub fn nota(&mut self, texto: &str) {
        self.avisar(Tono::Nota, texto, Vec::new(), Vec::new());
    }

    fn avisar_error(&mut self, texto: &str, detalle: &str) {
        self.avisar(Tono::Mal, texto, vec![detalle.to_string()], Vec::new());
    }

    /// Cierra un cartel.
    pub fn cerrar_cartel(&mut self, id: u64) {
        self.carteles.retain(|c| c.id != id);
    }

    /// Hace lo que dice un botón. Copiar un texto lo hace la ventana.
    pub fn hacer(&mut self, a: Accion) {
        match a {
            Accion::Abrir(r) => self.abrir_afuera(&r),
            Accion::Deshacer(ids) => self.pedir_deshacer(ids),
            Accion::DevolverConOtroNombre(ids) => self.deshacer_con_otro_nombre(ids),
            Accion::DevolverUnoConOtroNombre(a) => self.devolver(a, true),
            Accion::VerHistorial => self.ir_a(Seccion::Historial),
            Accion::AbrirPapelera => self.afuera(Path::new("la Papelera"), |s| s.abrir_papelera()),
            Accion::Enlace(url) => self.abrir_enlace(&url),
            Accion::CrearRegla => self.crear_regla(),
            Accion::VolverAMover { carpeta, que } => self.volver_a_mover(&carpeta, &[que]),
            Accion::Reiniciar => self.editar_automatico(|_| {}),
            Accion::Copiar(_) => {}
        }
    }

    fn deshacer_con_otro_nombre(&mut self, ids: Vec<String>) {
        if self.ocupado() || self.preparando_deshacer {
            return;
        }
        self.preparando_deshacer = true;
        let lugares = self.lugares.clone();
        self.lanzar(
            "deshacer",
            move || preparar_deshacer(ids, &lugares),
            |m, r| {
                m.preparando_deshacer = false;
                match r {
                    // Mientras se averiguaba, la persona se puso a ordenar otra cosa.
                    Some(Ok(_)) if m.operacion.is_some() => m.avisar_error(
                        "No se pudo deshacer.",
                        "Se están moviendo archivos: volvé a intentar cuando termine.",
                    ),
                    Some(Ok(p)) => m.deshacer(p.ids, p.total, true),
                    Some(Err(e)) => m.avisar_error("No se pudo deshacer.", &e.to_string()),
                    None => m.avisar_error("No se pudo deshacer.", "Hubo un error del programa."),
                }
            },
        );
    }

    // ------------------------------------------------------------- afuera

    /// Abre una carpeta o un archivo con el programa que corresponda.
    pub fn abrir_afuera(&self, ruta: &Path) {
        let r = ruta.to_path_buf();
        self.afuera(ruta, move |s| s.abrir(&r));
    }

    /// Muestra un archivo en su carpeta, seleccionado.
    pub fn mostrar_en_carpeta(&self, ruta: &Path) {
        let r = ruta.to_path_buf();
        self.afuera(ruta, move |s| s.mostrar_en_carpeta(&r));
    }

    /// Abre una página.
    pub fn abrir_enlace(&self, url: &str) {
        let u = url.to_string();
        self.afuera(Path::new(url), move |s| s.abrir_enlace(&u));
    }

    /// Las licencias de lo que usa el programa. Vienen en su carpeta.
    pub fn ver_licencias(&self) {
        let aca = std::env::current_exe().ok();
        let al_lado = aca.map(|e| e.with_file_name("LICENCIAS-DE-TERCEROS.txt"));
        match al_lado.filter(|r| r.is_file()) {
            Some(r) => self.abrir_afuera(&r),
            None => self.abrir_enlace(&novedades::licencia()),
        }
    }

    fn afuera(
        &self,
        que: &Path,
        f: impl FnOnce(&dyn Sistema) -> std::io::Result<()> + Send + 'static,
    ) {
        let s = self.sistema.clone();
        let nombre = que
            .file_name()
            .map_or_else(|| que.display().to_string(), |n| n.display().to_string());
        self.lanzar(
            "abrir",
            move || f(&*s),
            move |m, r| {
                if let Some(Err(e)) = r {
                    let e = organizador_core::textos::strerror(&e);
                    m.avisar_error(&format!("No se pudo abrir {nombre}."), &e);
                }
            },
        );
    }

    // ------------------------------------------------------------- cerrar

    /// La persona cerró la ventana, o algo pidió cerrarla (`sin_preguntar`: por ejemplo, el
    /// instalador de otra versión). Si se están moviendo archivos, no se corta de golpe.
    pub fn cerrar(&mut self, sin_preguntar: bool) {
        if self.operacion.is_none() {
            self.cierre = Cierre::Ya;
        } else if sin_preguntar {
            self.cerrar_al_terminar(true);
        } else if self.cierre == Cierre::No {
            self.dialogo = Some(Dialogo::Cerrar);
        }
    }

    /// Cierra cuando termine lo que se está haciendo; con `detener`, lo antes posible.
    pub fn cerrar_al_terminar(&mut self, detener: bool) {
        self.dialogo = None;
        self.cierre = Cierre::AlTerminar;
        if detener {
            self.detener();
        }
        if self.operacion.is_none() {
            self.cierre = Cierre::Ya;
        }
    }

    /// Si ya se puede cerrar la ventana.
    pub fn puede_cerrar(&self) -> bool {
        self.cierre == Cierre::Ya
    }

    /// Deja todo guardado. Se llama una vez, con la ventana ya cerrada.
    pub fn terminar(mut self) {
        self.cierre = Cierre::Ya;
        self.copias.volver();
        // La ventana pudo desaparecer sin preguntar. Lo que se está moviendo termina con el
        // archivo que tiene entre manos: irse antes lo dejaría a la mitad.
        self.detener();
        while self.operacion.is_some() {
            match self.buzon.recv() {
                Ok(f) => f(&mut self),
                Err(_) => break,
            }
        }
        if self.guardar_a.is_some() || self.sin_guardar.load(Ordering::Relaxed) {
            self.guardar();
        }
        // Al soltar la fila se espera a que termine de escribir.
    }
}

fn es_volver_a_mover(a: &Accion) -> bool {
    matches!(a, Accion::VolverAMover { .. })
}

/// Lo que pasó con una de las carpetas que se ordenaron. `None` si se detuvo antes de llegar
/// a ella: no hay nada que contar.
fn que_paso(a: &Aplicacion, vista: &Vista) -> Option<Hecho> {
    let raiz = &vista.plan.raiz;
    let registro = a
        .registros
        .iter()
        .find(|r| r.raiz.as_deref().is_some_and(|r| Path::new(r) == raiz));
    let error = a
        .errores
        .iter()
        .find(|(r, _)| r == raiz)
        .map(|(_, e)| e.to_string());
    (registro.is_some() || error.is_some()).then(|| Hecho {
        error,
        ..Hecho::nuevo(registro, Some(vista))
    })
}

/// Pone a andar el proceso que cuida las carpetas, o le avisa que cambió algo. Devuelve si
/// queda andando.
fn poner_en_marcha(s: &dyn Sistema, c: &Configuracion, arrancar: bool) -> Result<bool, String> {
    let texto = |e: std::io::Error| organizador_core::textos::strerror(&e);
    let hace_falta = c.hay_algo_que_hacer();
    match (s.arranque(), hace_falta && arrancar) {
        (Arranque::Inactivo, true) => s.poner_arranque(true).map_err(texto)?,
        (Arranque::Activo | Arranque::Deshabilitado, false) => {
            s.poner_arranque(false).map_err(texto)?;
        }
        _ => {}
    }
    if s.hay_segundo_plano() {
        // Si no quedó nada para cuidar, termina solo.
        s.avisar_segundo_plano(&Pedido::Configuracion)
            .map_err(texto)?;
    } else if hace_falta {
        s.iniciar_segundo_plano().map_err(texto)?;
    }
    Ok(hace_falta)
}

/// Suma las operaciones de las que dependen y mira qué pasaría. Lee el disco.
fn preparar_deshacer(ids: Vec<String>, lugares: &[Lugar]) -> Resultado<Pregunta> {
    let mut p = Pregunta {
        ensayo: Ensayo {
            disponible: true,
            ..Ensayo::default()
        },
        ..Pregunta::default()
    };
    for id in &ids {
        for otra in controlador::dependientes(id)? {
            if !p.ids.contains(&otra) && !ids.contains(&otra) {
                p.ids.push(otra);
            }
        }
    }
    p.otras = p.ids.len();
    p.ids.extend(ids);
    for id in &p.ids {
        let r = core_historial::cargar_exacto(id)?;
        p.total += r.movimientos.len();
        if let Some(raiz) = &r.raiz {
            let nombre = lugares::nombre_de(Path::new(raiz), lugares);
            if !p.carpetas.contains(&nombre) {
                p.carpetas.push(nombre);
            }
        }
        // Lo que vuelve con una más nueva se cuenta en esa: en el disco todavía no está.
        if p.otras > 0 && !p.ids[..p.otras].contains(id) {
            continue;
        }
        let e = nucleo::ensayar_deshacer(&r);
        if let Some(raiz) = r.raiz.as_deref().filter(|_| !e.disponible) {
            let nombre = lugares::nombre_de(Path::new(raiz), lugares);
            if !p.sin_abrir.contains(&nombre) {
                p.sin_abrir.push(nombre);
            }
        }
        p.ensayo.disponible &= e.disponible;
        p.ensayo.vuelven += e.vuelven;
        p.ensayo.carpetas += e.carpetas;
        p.ensayo.ya_estaban += e.ya_estaban;
        p.ensayo.no_estan += e.no_estan;
        p.ensayo.ocupados += e.ocupados;
        p.ensayo.cambiados += e.cambiados;
    }
    Ok(p)
}
