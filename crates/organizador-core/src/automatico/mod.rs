//! Mantener carpetas ordenadas sin que la persona abra el programa.
//!
//! Este módulo decide **qué** hacer en cada revisión; quién lo llama cada tanto y muestra
//! los avisos es el proceso en segundo plano de la aplicación.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::error::Resultado;
use crate::nucleo::{Modo, Opciones};

/// Qué hacer cuando una carpeta se desordena.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cuidado {
    /// Solo avisar que hay archivos sueltos.
    Avisar,
    /// Guardarlos sin preguntar. Queda en el historial y se puede deshacer.
    #[default]
    Ordenar,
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
    UnaSemana,
}

/// Cada cuánto avisar, como mucho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cada {
    /// Una vez por día.
    Dia,
    /// Una vez por semana.
    #[default]
    Semana,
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
    /// Lee la configuración guardada. Si no hay, o no se entiende, vacía.
    pub fn cargar() -> Configuracion {
        Configuracion::default()
    }

    /// Guarda la configuración.
    pub fn guardar(&self) -> Resultado<()> {
        Ok(())
    }

    /// Si hay al menos una carpeta encendida.
    pub fn hay_algo_que_hacer(&self) -> bool {
        self.carpetas.iter().any(|c| c.activa)
    }
}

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
    /// Aparecieron demasiados juntos: no se ordena hasta que la persona lo diga.
    Demasiados {
        /// Carpeta.
        carpeta: PathBuf,
        /// Cuántos.
        cantidad: usize,
    },
    /// No se pudo ordenar.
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
    /// Archivos sueltos que se podrían guardar.
    pub sueltos: usize,
    /// Cuántos guardó solo en los últimos siete días.
    pub guardados_en_la_semana: usize,
    /// Cuándo guardó algo por última vez (`AAAA-MM-DDTHH:MM:SS`).
    pub ultima_vez: Option<String>,
    /// Está esperando que la persona diga qué hacer con muchos archivos juntos.
    pub en_espera: Option<usize>,
}

/// Revisa las carpetas cuidadas. Guarda en el disco qué archivos vio y desde cuándo.
#[derive(Debug, Default)]
pub struct Vigilante {}

impl Vigilante {
    /// Lee lo que recordaba de la última vez.
    pub fn abrir() -> Resultado<Vigilante> {
        Ok(Vigilante::default())
    }

    /// Mira todas las carpetas encendidas y hace lo que corresponda. `como` dice con qué
    /// criterio y opciones se ordena cada una.
    pub fn revisar(
        &mut self,
        _config: &Configuracion,
        _ahora: SystemTime,
        _como: &dyn Fn(&Path) -> (Modo, Opciones),
    ) -> Vec<Novedad> {
        Vec::new()
    }

    /// La persona dijo que sí a [`Novedad::Demasiados`]: la próxima revisión los ordena.
    pub fn permitir(&mut self, _carpeta: &Path) {}

    /// Cuánto esperar hasta la próxima revisión.
    pub fn proxima(&self, _config: &Configuracion, _ahora: SystemTime) -> Duration {
        Duration::from_secs(60)
    }

    /// Cómo está cada carpeta de la configuración, en el mismo orden.
    pub fn situacion(
        &self,
        _config: &Configuracion,
        _como: &dyn Fn(&Path) -> (Modo, Opciones),
    ) -> Vec<Situacion> {
        Vec::new()
    }
}
