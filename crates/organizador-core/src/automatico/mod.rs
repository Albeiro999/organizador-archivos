//! Mantener carpetas ordenadas sin que la persona abra el programa.
//!
//! Este módulo decide **qué** hacer en cada revisión; quién lo llama cada tanto y muestra
//! los avisos es el proceso en segundo plano de la aplicación.
//!
//! Como mueve archivos sin que nadie mire, ante la duda no los toca: solo guarda los que
//! hace rato que están sueltos y sin cambios, nunca los que la persona volvió a sacar, y si
//! de golpe son demasiados pregunta antes.

mod configuracion;
mod memoria;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{Local, TimeDelta};

use crate::disco::Bloqueo;
use crate::error::{Error, Resultado};
use crate::historial::{self, directorio_base, Registro, TipoOperacion};
use crate::nucleo::{
    self, norm, planificar, raiz_disponible, validar_carpeta, Ejecucion, Fallo, Modo, Opciones,
    Plan, Reacomodar,
};
use crate::protegidos::Motivo;
use crate::textos::{segun, strerror, ClaseFallo};

pub use configuracion::{Cada, Configuracion, Cuidado, Espera, Leida, Vigilada};
use memoria::{grupos_con, Juntos, Memoria, Recuerdo};

const MINUTO: i64 = 60;
const HORA: i64 = 60 * MINUTO;
const DIA: i64 = 24 * HORA;

/// Lo menos que tiene que estar un archivo sin cambios para darlo por terminado, aunque se
/// pidan dos revisiones seguidas.
const QUIETO: i64 = 20;
/// Con más que estos para guardar de una vez, se pregunta antes.
const MUCHOS: usize = 200;
/// Con menos archivos sueltos que estos no vale la pena avisar.
const POCOS: usize = 10;
/// Si pasó más que esto desde la última revisión, lo más probable es que haya cambiado el
/// reloj; y si no, empezar a contar de nuevo tampoco molesta.
const DEMASIADO: i64 = 45 * DIA;
/// Diferencia entre dos relojes que no llama la atención.
const TOLERANCIA: i64 = MINUTO;
/// Cuánto se espera a que termine otra operación antes de dejarlo para la próxima.
const PACIENCIA: Duration = Duration::from_secs(1);

/// Algo que pasó en una revisión y que conviene contarle a la persona.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Novedad {
    /// Se guardaron archivos.
    Guardados {
        /// Carpeta.
        carpeta: PathBuf,
        /// Operación, para poder deshacerla desde el aviso.
        id: String,
        /// Cuántos.
        movidos: usize,
    },
    /// Hay archivos sueltos y la persona pidió que solo se le avise.
    Sueltos {
        /// Carpeta.
        carpeta: PathBuf,
        /// Cuántos.
        cantidad: usize,
    },
    /// Hay demasiados para guardar de una vez, sean nuevos o estuvieran de antes: no se ordena
    /// hasta que la persona lo diga.
    Demasiados {
        /// Carpeta.
        carpeta: PathBuf,
        /// Cuántos.
        cantidad: usize,
    },
    /// No se pudo ordenar. Se cuenta una vez, hasta que se arregle.
    Problema {
        /// Carpeta.
        carpeta: PathBuf,
        /// Qué pasó, para mostrar.
        error: String,
    },
}

/// Cómo está una carpeta cuidada, para mostrarlo en pantalla.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Situacion {
    /// Carpeta.
    pub ruta: PathBuf,
    /// Si se puede abrir ahora.
    pub disponible: bool,
    /// Archivos sueltos que faltan guardar.
    pub sueltos: usize,
    /// Los que están sueltos y no se tocan: los devolvió la persona, o van con uno que devolvió.
    pub devueltos: usize,
    /// Cuándo les toca a los sueltos, si se ordena sola y no hay nada que lo impida.
    pub turno: Option<Turno>,
    /// Cuántos guardó solo en los últimos siete días, sin contar los que se devolvieron.
    pub guardados_en_la_semana: usize,
    /// Cuándo guardó algo por última vez (`AAAA-MM-DDTHH:MM:SS`).
    pub ultima_vez: Option<String>,
    /// Está esperando que la persona diga qué hacer con muchos archivos juntos.
    pub en_espera: Option<usize>,
    /// Lo que no deja ordenarla, para mostrarlo mientras dure.
    pub problema: Option<Problema>,
}

/// Algo que no deja ordenar una carpeta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problema {
    /// Qué pasa, para mostrar.
    pub texto: String,
    /// Mientras siga así no se guarda ninguno. Si no, les pasa a algunos: los demás sí.
    pub a_todos: bool,
}

impl Problema {
    fn de_la_carpeta(texto: String) -> Problema {
        Problema {
            texto,
            a_todos: true,
        }
    }
}

/// Cuándo les toca a los archivos sueltos de una carpeta, si nada cambia hasta entonces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turno {
    /// Cuándo se guarda el primero, en segundos desde 1970 según el reloj. Si ya pasó, es en la
    /// próxima revisión.
    pub primero: i64,
    /// Cuántos se guardan esa vez.
    pub cuantos: usize,
    /// Son demasiados: en vez de guardarlos, pregunta.
    pub pregunta: bool,
}

/// Con qué criterio y opciones se ordena cada carpeta.
type Como<'a> = dyn Fn(&Path) -> (Modo, Opciones) + 'a;

/// Revisa las carpetas cuidadas. Guarda en el disco qué archivos vio y desde cuándo.
#[derive(Debug, Default)]
pub struct Vigilante {
    memoria: Memoria,
    /// El texto que hay en el disco, según lo último que se leyó o escribió.
    en_disco: Vec<u8>,
    /// Carpetas para las que la persona dijo que sí.
    permitidas: HashSet<String>,
    /// Las que son otra manera de escribir una que está antes.
    repetidas: HashSet<String>,
    /// Había otra operación: lo que tocaba hacer quedó sin hacer.
    ocupado: bool,
    /// Hace cuánto está encendida la computadora.
    encendida: Option<Duration>,
    /// El reloj y lo anterior, en la última revisión.
    anterior: Option<(i64, Option<Duration>)>,
}

impl Vigilante {
    /// Lee lo que recordaba de la última vez. Si no se entiende, empieza de cero: todos los
    /// archivos cuentan desde ahora.
    pub fn abrir() -> Resultado<Vigilante> {
        let (memoria, en_disco) = Memoria::leer(&directorio_base()?)?.unwrap_or_default();
        Ok(Vigilante {
            memoria,
            en_disco,
            ..Vigilante::default()
        })
    }

    /// Hace cuánto está encendida la computadora, contando lo que estuvo suspendida. Si se
    /// dice antes de cada revisión, un cambio de la hora del sistema no confunde: se nota que
    /// no pasó de verdad ese tiempo.
    pub fn encendida_hace(&mut self, cuanto: Option<Duration>) {
        self.encendida = cuanto;
    }

    /// Mira todas las carpetas encendidas y hace lo que corresponda. `como` dice con qué
    /// criterio y opciones se ordena cada una.
    ///
    /// Solo toca los archivos sueltos: aunque las opciones lo digan, no entra en las
    /// subcarpetas ni las mueve. Si otra operación está moviendo archivos, no hace nada.
    pub fn revisar(
        &mut self,
        config: &Configuracion,
        ahora: SystemTime,
        como: &dyn Fn(&Path) -> (Modo, Opciones),
    ) -> Vec<Novedad> {
        if config.en_pausa(ahora) {
            return Vec::new();
        }
        // Mirar puede tardar (un disco de red): todavía no se le cierra el paso a nadie.
        let activas = config.carpetas.iter().filter(|v| v.activa);
        let mut miradas: Vec<_> = activas.map(|v| (v, Mirada::nueva(v, como))).collect();
        let base = directorio_base();
        let bloqueo = match base.and_then(|b| Bloqueo::tomar(&b, PACIENCIA)) {
            Err(Error::Ocupado) => {
                self.ocupado = true;
                return Vec::new();
            }
            r => r,
        };
        self.ocupado = false;
        self.sin_repetir(&mut miradas);
        self.releer();
        let hora = self.poner_en_hora(ahora);
        self.olvidar(config);
        let mut novedades = Vec::new();
        for (v, m) in miradas {
            novedades.extend(self.atender(v, m, hora, bloqueo.as_ref()));
        }
        // Si no se pudo, se vuelve a intentar la próxima; antes de mover sí es obligatorio.
        let _ = self.asentar();
        novedades
    }

    /// La persona dijo que sí a [`Novedad::Demasiados`]: la próxima revisión los ordena.
    pub fn permitir(&mut self, carpeta: &Path) {
        self.permitidas.insert(norm(carpeta));
    }

    /// Cuánto esperar hasta la próxima revisión.
    pub fn proxima(&self, config: &Configuracion, ahora: SystemTime) -> Duration {
        let hora = segundos(ahora) - self.memoria.desfase;
        let mut falta = if self.ocupado { MINUTO } else { 15 * MINUTO };
        for v in &config.carpetas {
            let repetida = self.repetidas.contains(&norm(&v.ruta));
            if !v.activa || v.cuidado != Cuidado::Ordenar || repetida {
                continue;
            }
            let Some(r) = self.memoria.de(&v.ruta) else {
                falta = MINUTO; // todavía no se pudo mirar
                continue;
            };
            if v.espera == Espera::AlMomento {
                falta = MINUTO;
            } else if r.juntos.is_none() {
                let espera = v.espera.segundos();
                let sueltos = r.vistos.values().filter(|x| !x.respetar);
                let faltan = sueltos.map(|x| (x.desde + espera).max(x.no_antes) - hora);
                // Si ya era hora y siguen ahí, hay algo que lo impide: no hay apuro.
                falta = falta.min(faltan.filter(|f| *f > 0).min().unwrap_or(falta));
            }
        }
        Duration::from_secs(falta.max(MINUTO) as u64)
    }

    /// Cómo está cada carpeta de la configuración, en el mismo orden. Lo averigua igual que una
    /// revisión, pero no mueve ni anota nada.
    pub fn situacion(
        &self,
        config: &Configuracion,
        ahora: SystemTime,
        como: &dyn Fn(&Path) -> (Modo, Opciones),
    ) -> Vec<Situacion> {
        let filas = historial::resumenes().unwrap_or_default().filas;
        let hace_una_semana = (Local::now() - TimeDelta::days(7))
            .format("%Y-%m-%dT%H:%M:%S")
            .to_string();
        let una = |v: &Vigilada| {
            let raiz = validar_carpeta(&v.ruta).unwrap_or_else(|_| v.ruta.clone());
            let clave = norm(&raiz);
            let suyas = || {
                filas.iter().filter(|f| {
                    f.tipo == TipoOperacion::Automatico && norm(Path::new(&f.raiz)) == clave
                })
            };
            let falta = match v.activa.then(|| Mirada::nueva(v, como)) {
                Some(Mirada::Hay(m)) => self.que_falta(v, &m.0, ahora),
                Some(Mirada::NoSePuede(texto)) => Situacion {
                    problema: Some(Problema::de_la_carpeta(texto)),
                    ..Situacion::default()
                },
                _ => Situacion::default(),
            };
            Situacion {
                ruta: v.ruta.clone(),
                disponible: raiz_disponible(&v.ruta),
                guardados_en_la_semana: suyas()
                    .filter(|f| f.fecha >= hace_una_semana)
                    .map(|f| f.quedan)
                    .sum(),
                ultima_vez: suyas().map(|f| f.fecha.clone()).max(),
                ..falta
            }
        };
        config.carpetas.iter().map(una).collect()
    }

    /// Lo que haría una revisión hecha ahora. Se averigua sobre una copia de lo que se recuerda:
    /// así cuentan también los archivos que llegaron después de la última.
    fn que_falta(&self, v: &Vigilada, plan: &Plan, ahora: SystemTime) -> Situacion {
        let mut memoria = self.memoria.clone();
        let desfase = memoria.desfase;
        let hora = segundos(ahora) - desfase;
        let r = memoria.recuerdo(v, &plan.raiz);
        r.poner_al_dia(plan, hora);
        let parece = plan.parece.map(por_que_no).map(Problema::de_la_carpeta);
        if v.cuidado == Cuidado::Avisar {
            let devueltos = plan.iter().filter(|m| r.respeta(m)).count();
            return Situacion {
                sueltos: plan.len() - devueltos,
                devueltos,
                problema: parece,
                ..Situacion::default()
            };
        }
        let turnos = r.turnos(plan, v.espera.segundos());
        let hasta = |t: i64| turnos.iter().filter(|x| **x <= t).count();
        let problema = parece.or_else(|| r.sigue_el_problema(plan));
        let se_puede = !problema.as_ref().is_some_and(|p| p.a_todos);
        // Si mientras tanto la persona se ocupó, ya no hay nada que preguntar.
        let en_espera = (se_puede && r.juntos.is_some())
            .then(|| hasta(hora))
            .filter(|n| *n > MUCHOS);
        let primero = turnos.iter().min().copied();
        let turno = primero.filter(|_| se_puede && en_espera.is_none());
        Situacion {
            sueltos: turnos.len(),
            devueltos: plan.len() - turnos.len(),
            turno: turno.map(|t| Turno {
                primero: t + desfase,
                cuantos: hasta(hora.max(t) + MINUTO),
                pregunta: hasta(hora.max(t)) > MUCHOS && !r.permitida,
            }),
            en_espera,
            problema,
            ..Situacion::default()
        }
    }

    /// La misma carpeta puede estar dos veces, escrita distinto (un disco de red, un acceso
    /// directo del sistema). Vale la primera: la otra movería lo que la persona sacó de esta.
    fn sin_repetir(&mut self, miradas: &mut Vec<(&Vigilada, Mirada)>) {
        let mut raices = HashSet::new();
        self.repetidas.clear();
        miradas.retain(|(v, m)| {
            let unica = match m {
                Mirada::Hay(m) => raices.insert(norm(&m.0.raiz)),
                _ => true,
            };
            if !unica {
                self.repetidas.insert(norm(&v.ruta));
            }
            unica
        });
    }

    // ------------------------------------------------------------- memoria

    /// Otro proceso puede haber anotado algo: al deshacer desde la ventana, por ejemplo.
    fn releer(&mut self) {
        let Ok(base) = directorio_base() else { return };
        // Si no está o no se entiende, vale lo que se recuerda acá, que se vuelve a escribir.
        let Ok(Some((mut nueva, texto))) = Memoria::leer(&base) else {
            self.en_disco.clear();
            return;
        };
        if texto == self.en_disco {
            return;
        }
        if self.anterior.is_some() {
            nueva.ultima = self.memoria.ultima;
            nueva.desfase = self.memoria.desfase;
        }
        self.memoria = nueva;
        self.en_disco = texto;
    }

    /// Escribe lo que se recuerda, si cambió algo.
    fn asentar(&mut self) -> Resultado<()> {
        let texto = self.memoria.a_texto()?;
        if texto != self.en_disco {
            Memoria::escribir(&directorio_base()?, &texto)?;
            self.en_disco = texto;
        }
        Ok(())
    }

    /// Cuánto se lleva cuidando, en segundos. Avanza con el reloj mientras tenga sentido: si
    /// alguien cambia la hora del sistema, para un lado o para el otro, ese salto no cuenta
    /// como tiempo que pasó.
    fn poner_en_hora(&mut self, ahora: SystemTime) -> i64 {
        let m = &mut self.memoria;
        let reloj = segundos(ahora);
        let (antes, encendida_antes) = self.anterior.unwrap_or((m.ultima, None));
        let segun_el_reloj = reloj - antes;
        let paso = match (encendida_antes, self.encendida) {
            (Some(a), Some(b)) if b >= a => (b - a).as_secs() as i64,
            _ if (0..=DEMASIADO).contains(&segun_el_reloj) => segun_el_reloj,
            _ => 0,
        };
        let salto = segun_el_reloj - paso;
        if salto.abs() > TOLERANCIA {
            m.desfase += salto;
            m.ultima = reloj;
        } else if (reloj - m.ultima).abs() >= 6 * HORA {
            // No hace falta más seguido: cada anotación es una escritura en el disco.
            m.ultima = reloj;
        }
        self.anterior = Some((reloj, self.encendida));
        reloj - m.desfase
    }

    /// Olvida las carpetas que se sacaron, y los archivos de las que se apagaron.
    fn olvidar(&mut self, config: &Configuracion) {
        let estan: Vec<(String, bool)> = config
            .carpetas
            .iter()
            .map(|v| (norm(&v.ruta), v.activa))
            .collect();
        self.memoria.carpetas.retain_mut(|r| {
            let clave = norm(&r.ruta);
            let Some((_, activa)) = estan.iter().find(|(c, _)| *c == clave) else {
                return false;
            };
            if !activa {
                r.apagar();
            }
            true
        });
    }

    // ------------------------------------------------------------- trabajo

    fn atender(
        &mut self,
        v: &Vigilada,
        mirada: Mirada,
        hora: i64,
        bloqueo: Result<&Bloqueo, &Error>,
    ) -> Option<Novedad> {
        let (plan, modo, mut opciones) = match mirada {
            Mirada::NoEsta => return None,
            Mirada::NoSePuede(texto) => {
                let conocida = self.memoria.de(&v.ruta).map(|r| r.raiz.clone());
                let r = self
                    .memoria
                    .recuerdo(v, &conocida.unwrap_or(v.ruta.clone()));
                return r.problema(CARPETA, texto);
            }
            Mirada::Hay(m) => *m,
        };
        let r = self.memoria.recuerdo(v, &plan.raiz);
        if let Ok(b) = bloqueo {
            r.terminar_lo_cortado(b);
        }
        r.poner_al_dia(&plan, hora);
        if v.cuidado == Cuidado::Avisar {
            return r.sueltos(&plan, hora, v.cada);
        }
        if let Some(m) = plan.parece {
            r.juntos = None;
            let error = format!(
                "{} No se movió nada. Si igual querés ordenarla, abrila en Organizador.",
                por_que_no(m)
            );
            return r.problema(CARPETA, error);
        }
        r.resuelto(CARPETA);
        let listos = r.listos(&plan, hora, v.espera.segundos());
        r.permitida |= self.permitidas.remove(&norm(&v.ruta)) && r.juntos.is_some();
        if listos.len() > MUCHOS && !r.permitida {
            return r.demasiados(listos.len(), hora);
        }
        r.juntos = None;
        if listos.is_empty() {
            r.permitida = false;
            return None;
        }
        let bloqueo = match bloqueo {
            Ok(b) => b,
            Err(e) => return r.problema(HISTORIAL, sin_historial(e)),
        };

        // El plan de verdad: solo con los que ya toca guardar, y mirándolos por dentro.
        let sin_listos = plan.iter().filter(|m| !listos.contains_key(&m.origen));
        opciones
            .no_tocar
            .extend(sin_listos.map(|m| m.origen.clone()));
        let mut plan = planificar(&v.ruta, modo, &opciones).ok()?;
        let sigue = |m: &nucleo::Movimiento| listos.get(&m.origen) == Some(&m.huella);
        let incompletos = grupos_con(&plan, |m| !sigue(m));
        plan.movimientos
            .retain(|m| sigue(m) && m.grupo.is_none_or(|g| !incompletos.contains(&g)));
        let van: HashSet<&PathBuf> = plan.iter().map(|m| &m.origen).collect();
        for ruta in listos.keys().filter(|x| !van.contains(x)) {
            r.postergar(ruta, hora);
        }
        if plan.is_empty() {
            return None;
        }

        r.se_van(&plan);
        if let Err(e) = self.asentar() {
            let r = self.memoria.recuerdo(v, &plan.raiz);
            r.no_se_fueron(&plan);
            return r.problema(HISTORIAL, sin_historial(&e));
        }
        let hecho = nucleo::ejecutar(
            &plan,
            Ejecucion {
                guardar: true,
                tipo: TipoOperacion::Automatico,
                bloqueo: Some(bloqueo),
                ..Ejecucion::default()
            },
        );
        let r = self.memoria.recuerdo(v, &plan.raiz);
        match hecho {
            Ok(registro) => r.terminar(&plan, &registro, hora),
            Err(e) => {
                r.no_se_fueron(&plan);
                r.problema(HISTORIAL, e.to_string())
            }
        }
    }
}

/// Lo que se ve en una carpeta.
enum Mirada {
    /// Está desconectada o no se puede leer: se saltea, sin olvidar nada.
    NoEsta,
    /// No se puede ordenar, y por qué.
    NoSePuede(String),
    /// Lo que se movería si ya fuera hora, y las opciones para planificarlo en serio.
    Hay(Box<(Plan, Modo, Opciones)>),
}

impl Mirada {
    fn nueva(v: &Vigilada, como: &Como) -> Mirada {
        if !raiz_disponible(&v.ruta) {
            return Mirada::NoEsta;
        }
        let (modo, opciones) = como(&v.ruta);
        let opciones = Opciones {
            recursivo: false,
            subcarpetas: None,
            juntar_carpetas: false,
            reacomodar: Reacomodar::Nada,
            ..opciones
        };
        // Para saber cuáles hay alcanza con los nombres. Mirar adentro de cada foto en cada
        // revisión tendría el disco trabajando todo el día.
        let rapidas = Opciones {
            mirar_contenido: false,
            fecha_real: false,
            ..opciones.clone()
        };
        match planificar(&v.ruta, modo, &rapidas) {
            // Sin nada para mover puede ser que no se haya podido leer.
            Ok(p) if p.is_empty() && std::fs::read_dir(&p.raiz).is_err() => Mirada::NoEsta,
            Ok(p) => Mirada::Hay(Box::new((p, modo, opciones))),
            Err(Error::CarpetaInvalida(e)) if raiz_disponible(&v.ruta) => Mirada::NoSePuede(e),
            Err(_) => Mirada::NoEsta,
        }
    }
}

// Los problemas se cuentan una vez: con esto se reconoce si es el mismo.
const CARPETA: &str = "carpeta";
const HISTORIAL: &str = "historial";

impl Recuerdo {
    fn problema(&mut self, clave: &str, error: String) -> Option<Novedad> {
        self.queja = Some(error.clone());
        if self.problema.as_deref() == Some(clave) {
            return None;
        }
        self.problema = Some(clave.to_string());
        Some(Novedad::Problema {
            carpeta: self.ruta.clone(),
            error,
        })
    }

    fn resuelto(&mut self, clave: &str) {
        if self.problema.as_deref() == Some(clave) {
            self.sin_problema();
        }
    }

    /// El último problema que se contó, si todavía queda algún archivo al que le pase. Los de
    /// la carpeta entera se ven con solo mirarla.
    fn sigue_el_problema(&self, plan: &Plan) -> Option<Problema> {
        let clave = self.problema.as_deref().filter(|c| *c != CARPETA)?;
        let a_todos = clave == HISTORIAL;
        let le_pasa = |m| !self.respeta(m) && (a_todos || self.fallo(m));
        let texto = self.queja.clone()?;
        let sigue = plan.iter().any(le_pasa);
        sigue.then_some(Problema { texto, a_todos })
    }

    /// Con [`Cuidado::Avisar`].
    fn sueltos(&mut self, plan: &Plan, hora: i64, cada: Cada) -> Option<Novedad> {
        let cantidad = plan.iter().filter(|m| !self.respeta(m)).count();
        // Si después elige que se ordene sola, los archivos cuentan desde ese momento.
        self.apagar();
        let hace_poco = self
            .avisada
            .is_some_and(|t| (0..cada.segundos()).contains(&(hora - t)));
        if cantidad < POCOS || hace_poco || plan.parece.is_some() {
            return None;
        }
        self.avisada = Some(hora);
        Some(Novedad::Sueltos {
            carpeta: self.ruta.clone(),
            cantidad,
        })
    }

    /// Avisa una vez, y otra si llegan a ser más del doble o si pasó una semana: hasta que la
    /// persona conteste no se guarda nada, y puede no haber visto el aviso.
    fn demasiados(&mut self, cuantos: usize, hora: i64) -> Option<Novedad> {
        let antes = self.juntos.unwrap_or_default();
        let hace_poco = (0..7 * DIA).contains(&(hora - antes.avisado));
        let avisar = cuantos > 2 * antes.avisados || !hace_poco;
        self.juntos = Some(if avisar {
            Juntos {
                cuantos,
                avisados: cuantos,
                avisado: hora,
            }
        } else {
            Juntos { cuantos, ..antes }
        });
        avisar.then(|| Novedad::Demasiados {
            carpeta: self.ruta.clone(),
            cantidad: cuantos,
        })
    }

    fn terminar(&mut self, plan: &Plan, registro: &Registro, hora: i64) -> Option<Novedad> {
        self.se_fueron(plan, registro);
        for f in &registro.fallos {
            self.postergar(Path::new(&f.origen), hora);
        }
        self.permitida = false;
        match &registro.id {
            Some(id) if !registro.movimientos.is_empty() => {
                self.sin_problema();
                Some(Novedad::Guardados {
                    carpeta: self.ruta.clone(),
                    id: id.clone(),
                    movidos: registro.movimientos.len(),
                })
            }
            _ => {
                let (clase, texto) = de_que_se_queja(&registro.fallos)?;
                self.problema(clase, texto)
            }
        }
    }
}

/// Si no se movió nada por algo que la persona puede arreglar, qué es. Que un archivo esté
/// abierto o se haya ido no es un problema: se vuelve a probar solo.
fn de_que_se_queja(fallos: &[Fallo]) -> Option<(&'static str, String)> {
    let clase = fallos.first()?.clase.unwrap_or(ClaseFallo::Otro);
    let clave = match clase {
        ClaseFallo::Permiso => "permiso",
        ClaseFallo::Espacio => "espacio",
        ClaseFallo::SoloLectura => "solo-lectura",
        ClaseFallo::RutaLarga => "ruta-larga",
        ClaseFallo::Nube => "nube",
        ClaseFallo::Otro => "otro",
        ClaseFallo::Abierto
        | ClaseFallo::NoEsta
        | ClaseFallo::Cambio
        | ClaseFallo::Desconectado => return None,
    };
    let n = fallos.iter().filter(|f| f.clase == Some(clase)).count();
    Some((clave, contar_problema(clase, n.max(1))))
}

/// `3 archivos no entran en el disco. Liberá lugar y se guardan solos.`: en un aviso hay que
/// decir de qué se habla, y nadie tiene que volver a intentar nada.
fn contar_problema(clase: ClaseFallo, n: usize) -> String {
    let que = segun(n, " archivo ", " archivos ");
    let mut texto = format!("{}.", clase.contar(n).replacen(' ', que, 1));
    if let Some(q) = clase.que_hacer() {
        let solos = segun(n, "y se guarda solo", "y se guardan solos");
        texto.push(' ');
        texto.push_str(&q.replace("y volvé a intentar", solos));
    }
    texto
}

fn sin_historial(e: &Error) -> String {
    let porque = match e {
        Error::Io(e) => strerror(e),
        e => e.to_string(),
    };
    Error::SinHistorial(porque).to_string()
}

fn por_que_no(m: Motivo) -> String {
    if m == Motivo::Proyecto {
        "Parece un proyecto: sus archivos dependen de estar juntos.".into()
    } else {
        "Parece un programa: si se separan sus archivos, deja de abrir.".into()
    }
}

/// Anota que estos archivos volvieron a su lugar porque la persona deshizo algo: si están
/// sueltos en una carpeta que se cuida, el modo automático no los vuelve a tocar.
///
/// Hay que llamarla con el bloqueo de las operaciones tomado. Si no se puede anotar no se
/// pierde nada: lo que había guardado el modo automático lo reconoce él.
pub(crate) fn respetar(rutas: &[PathBuf], _bloqueo: &Bloqueo) {
    if !rutas.is_empty() {
        recordar(|r| {
            let clave = norm(&r.raiz);
            let suya = |p: &&PathBuf| p.parent().is_some_and(|d| norm(d) == clave);
            let suyas: Vec<_> = rutas.iter().filter(suya).collect();
            suyas.into_iter().for_each(|p| r.respetar(p));
        });
    }
}

/// Anota lo que guardó la persona con el programa abierto: si después lo saca de ahí, es
/// porque lo quiere suelto, igual que si lo hubiera guardado el modo automático.
pub(crate) fn guardo_la_persona(registros: &[Registro]) {
    if registros.iter().all(|r| r.movimientos.is_empty()) {
        return;
    }
    if let Ok(_bloqueo) = directorio_base().and_then(|b| Bloqueo::tomar(&b, PACIENCIA)) {
        recordar(|r| registros.iter().for_each(|x| r.los_que_eran_suyos(x)));
    }
}

/// Cambia lo que se recuerda en el disco de cada carpeta encendida.
fn recordar(cambiar: impl Fn(&mut Recuerdo)) {
    let config = Configuracion::cargar();
    if !config.hay_algo_que_hacer() {
        return;
    }
    let Ok(base) = directorio_base() else { return };
    let Ok(leido) = Memoria::leer(&base) else {
        return;
    };
    let (mut memoria, antes) = leido.unwrap_or_default();
    for v in config.carpetas.iter().filter(|v| v.activa) {
        if let Ok(raiz) = validar_carpeta(&v.ruta) {
            cambiar(memoria.recuerdo(v, &raiz));
        }
    }
    if let Ok(texto) = memoria.a_texto() {
        if texto != antes {
            let _ = Memoria::escribir(&base, &texto);
        }
    }
}

fn segundos(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_problemas_se_entienden_en_un_aviso() {
        assert_eq!(
            contar_problema(ClaseFallo::Espacio, 1),
            "1 archivo no entra en el disco. Liberá lugar y se guarda solo."
        );
        assert_eq!(
            contar_problema(ClaseFallo::RutaLarga, 3),
            "3 archivos quedarían con un nombre demasiado largo. Acortá el nombre y se guardan \
             solos."
        );
        assert_eq!(
            contar_problema(ClaseFallo::Otro, 2),
            "2 archivos no se pudieron mover."
        );
    }
}
