//! El que cuida las carpetas con la ventana cerrada. En Windows es otro proceso, con su ícono
//! junto al reloj; acá corre al lado de la ventana y la página muestra el ícono y los avisos.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use organizador_gui::segundo_plano::{Cuidador, Muestra};
use organizador_sistema::escritorio::residente::{Evento, Renglon, Siguiente};
use serde_json::{json, Value};

use crate::pantalla::decir_dato;
use crate::sistema::Pagina;

/// Lo que tarda en volver a mirar cuando está haciendo algo.
const OCUPADO: Duration = Duration::from_millis(250);

pub struct Cuidado {
    datos: PathBuf,
    sistema: Arc<Pagina>,
    cuidador: Option<Cuidador>,
    proxima: SystemTime,
}

impl Cuidado {
    pub fn nuevo(datos: &Path, sistema: Arc<Pagina>) -> Self {
        Cuidado {
            datos: datos.into(),
            sistema,
            cuidador: None,
            proxima: UNIX_EPOCH,
        }
    }

    /// Hace lo que toque. `tocados`: lo que la persona tocó en el ícono o en un aviso.
    /// Devuelve en cuánto hay que volver a llamarlo, si está andando.
    pub fn al_dia(&mut self, tocados: Vec<Evento>) -> Option<Duration> {
        if !self.sistema.cuidando.load(Relaxed) {
            return None;
        }
        let ahora = SystemTime::now();
        let mensajes = self.sistema.cuidador.recibir();
        let mensajes = mensajes.iter().map(|p| Evento::Mensaje(p.a_texto()));
        let eventos: Vec<Evento> = mensajes.chain(tocados).collect();
        if eventos.is_empty() && self.cuidador.is_some() && ahora < self.proxima {
            return self.proxima.duration_since(ahora).ok();
        }
        for e in eventos {
            self.contarle(e, ahora)?;
        }
        // Lo que manda a hacer «en otro hilo» acá ya está hecho: que se entere enseguida.
        let mut falta = self.contarle(Evento::Tiempo, ahora)?;
        for _ in 0..4 {
            if falta > OCUPADO {
                break;
            }
            falta = self.contarle(Evento::Tiempo, ahora)?;
        }
        self.proxima = ahora + falta;
        Some(falta)
    }

    fn contarle(&mut self, e: Evento, ahora: SystemTime) -> Option<Duration> {
        let (datos, sistema) = (&self.datos, &self.sistema);
        let cuidador = self
            .cuidador
            .get_or_insert_with(|| Cuidador::nuevo(datos.clone(), sistema.clone()));
        let (muestras, siguiente) = cuidador.al(e, ahora);
        for m in &muestras {
            mostrar(m);
        }
        match siguiente {
            Siguiente::Esperar(d) => Some(d),
            Siguiente::Salir => {
                self.cuidador = None;
                self.sistema.cuidando.store(false, Relaxed);
                decir_dato("cuidado", &Value::Null);
                None
            }
        }
    }
}

fn mostrar(m: &Muestra) {
    match m {
        Muestra::Aviso(a) => decir_dato(
            "aviso",
            &json!({ "titulo": a.titulo, "texto": a.texto, "accion": a.accion, "botones": a.botones }),
        ),
        Muestra::Estado(t) => decir_dato("cuidado", &json!(t)),
        Muestra::Menu(v) => {
            let uno = |r: &Renglon| match r {
                Renglon::Opcion { id, texto, activa } => json!([id, texto, activa]),
                Renglon::Linea => Value::Null,
            };
            decir_dato("menu", &v.iter().map(uno).collect());
        }
    }
}
