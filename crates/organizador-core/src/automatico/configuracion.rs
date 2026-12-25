//! Qué carpetas se cuidan y cómo (`automatico.json`).

use std::path::PathBuf;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::{segundos, DIA, QUIETO};
use crate::disco::{apartar_roto, con_paciencia, escribir_seguro, leer};
use crate::error::Resultado;
use crate::historial::directorio_base;
use crate::nucleo::norm;

const ARCHIVO: &str = "automatico.json";

/// Qué hacer cuando una carpeta se desordena.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cuidado {
    /// Guardarlos sin preguntar. Queda en el historial y se puede deshacer.
    #[default]
    Ordenar,
    /// Solo avisar que hay archivos sueltos. También si una versión más nueva guardó acá
    /// algo que esta no conoce: es lo único que no mueve nada.
    #[serde(other)]
    Avisar,
}

/// Cuánto tiempo tiene que estar suelto un archivo antes de guardarlo solo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Espera {
    /// Apenas termina de llegar.
    AlMomento,
    /// Un día, para encontrar fácil lo que se acaba de bajar.
    #[default]
    UnDia,
    /// Tres días.
    TresDias,
    /// Una semana.
    #[serde(other)]
    UnaSemana,
}

impl Espera {
    pub(super) fn segundos(self) -> i64 {
        match self {
            Espera::AlMomento => QUIETO,
            Espera::UnDia => DIA,
            Espera::TresDias => 3 * DIA,
            Espera::UnaSemana => 7 * DIA,
        }
    }
}

/// Cada cuánto avisar, como mucho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cada {
    /// Una vez por día.
    Dia,
    /// Una vez por semana.
    #[default]
    #[serde(other)]
    Semana,
}

impl Cada {
    pub(super) fn segundos(self) -> i64 {
        match self {
            Cada::Dia => DIA,
            Cada::Semana => 7 * DIA,
        }
    }
}

/// Una carpeta que el programa cuida solo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vigilada {
    /// Carpeta.
    pub ruta: PathBuf,
    /// Si está encendida. Al apagarla se conserva lo elegido.
    pub activa: bool,
    /// Avisar u ordenar.
    #[serde(default)]
    pub cuidado: Cuidado,
    /// Con [`Cuidado::Ordenar`], cuánto esperar.
    #[serde(default)]
    pub espera: Espera,
    /// Con [`Cuidado::Avisar`], cada cuánto.
    #[serde(default)]
    pub cada: Cada,
    /// Cuándo se encendió (segundos desde 1970). Lo pone [`Configuracion::guardar`]; si
    /// cambia, los archivos que hay empiezan a contar de nuevo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desde: Option<i64>,
}

impl Vigilada {
    /// Una carpeta encendida, con lo que viene de fábrica.
    pub fn nueva(ruta: impl Into<PathBuf>) -> Vigilada {
        Vigilada {
            ruta: ruta.into(),
            activa: true,
            cuidado: Cuidado::default(),
            espera: Espera::default(),
            cada: Cada::default(),
            desde: None,
        }
    }
}

/// Lo que eligió la persona (`automatico.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Configuracion {
    /// Carpetas, en el orden en que se agregaron.
    pub carpetas: Vec<Vigilada>,
    /// Si está en pausa, hasta cuándo (segundos desde 1970).
    pub pausado_hasta: Option<i64>,
}

impl Configuracion {
    /// Lee la configuración guardada. Si no hay, o no se entiende, vacía. Un archivo dañado
    /// no se borra: queda al lado, con otro nombre.
    pub fn cargar() -> Configuracion {
        let Ok(ruta) = directorio_base().map(|b| b.join(ARCHIVO)) else {
            return Configuracion::default();
        };
        let Ok(Some(texto)) = leer(&ruta) else {
            return Configuracion::default();
        };
        serde_json::from_slice(&texto).unwrap_or_else(|_| {
            apartar_roto(&ruta);
            Configuracion::default()
        })
    }

    /// Lo mismo, sin tocar nada. `None`: hay algo guardado, pero ahora no se puede leer. No es
    /// lo mismo que no cuidar ninguna carpeta.
    pub fn consultar() -> Option<Configuracion> {
        match leer(&directorio_base().ok()?.join(ARCHIVO)) {
            Ok(Some(texto)) => serde_json::from_slice(&texto).ok(),
            Ok(None) => Some(Configuracion::default()),
            Err(_) => None,
        }
    }

    /// Guarda la configuración.
    pub fn guardar(&self) -> Resultado<()> {
        let ruta = directorio_base()?.join(ARCHIVO);
        let antes = Configuracion::cargar();
        let mut c = self.clone();
        for v in &mut c.carpetas {
            let clave = norm(&v.ruta);
            let anterior = antes.carpetas.iter().find(|a| norm(&a.ruta) == clave);
            v.desde = match anterior {
                Some(a) if a.activa || !v.activa => a.desde,
                _ => v.activa.then(|| segundos(SystemTime::now())),
            };
        }
        let texto = serde_json::to_vec_pretty(&c).map_err(std::io::Error::other)?;
        con_paciencia(|| escribir_seguro(&ruta, &texto))?;
        Ok(())
    }

    /// Si hay al menos una carpeta encendida.
    pub fn hay_algo_que_hacer(&self) -> bool {
        self.carpetas.iter().any(|c| c.activa)
    }

    /// Si a esa hora está en pausa. Una pausa de más de un mes no la pidió nadie: es que
    /// cambió la hora de la computadora.
    pub fn en_pausa(&self, ahora: SystemTime) -> bool {
        self.pausado_hasta
            .is_some_and(|p| (1..=31 * DIA).contains(&p.saturating_sub(segundos(ahora))))
    }
}
