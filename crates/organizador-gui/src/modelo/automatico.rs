//! La pantalla del modo automático: qué carpetas se cuidan y cómo.
//!
//! La ventana solo cambia la configuración; el que mueve archivos es el proceso en segundo
//! plano, que la vuelve a leer cada vez que cambia.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use organizador_core::automatico::{Configuracion, Situacion, Vigilada};
use organizador_core::nucleo::norm;

use crate::sistema::Arranque;

/// La pantalla del modo automático.
#[derive(Debug, Default)]
pub struct Automatico {
    /// Si en este sistema se puede.
    pub disponible: bool,
    /// Lo que eligió la persona.
    pub config: Configuracion,
    /// Cómo está cada carpeta de `config`. Vacío mientras no se sabe.
    pub situaciones: Vec<Situacion>,
    /// Si arranca con la sesión.
    pub arranque: Option<Arranque>,
    /// Si el proceso que cuida las carpetas está andando.
    pub en_marcha: bool,
    /// No se pudo cambiar algo, y por qué.
    pub error: Option<String>,
    /// Ahora no se puede leer qué se cuida, y por qué. `config` es lo último que se supo: si
    /// nunca se supo, está vacía.
    pub sin_leer: Option<String>,
    /// Lo que había elegido la persona se dañó y quedó guardado acá: hay que elegir de nuevo.
    pub danada: Option<PathBuf>,
    /// Lo último que se leyó o se escribió, para volver si un cambio no se puede guardar.
    pub(super) en_disco: Configuracion,
    /// Se está guardando un cambio: todavía no se sabe si quedó andando.
    pub(super) cambiando: bool,
    pub(super) version: u64,
    /// Ya se intentó ponerlo en marcha al abrir la ventana.
    pub(super) retomado: bool,
}

impl Automatico {
    /// La carpeta cuidada que corresponde a `ruta`.
    pub fn de(&self, ruta: &Path) -> Option<&Vigilada> {
        let clave = norm(ruta);
        self.config.carpetas.iter().find(|c| norm(&c.ruta) == clave)
    }

    /// Si se está cuidando `ruta`.
    pub fn cuida(&self, ruta: &Path) -> bool {
        self.de(ruta).is_some_and(|c| c.activa)
    }

    /// Cómo está `ruta`.
    pub fn situacion(&self, ruta: &Path) -> Option<&Situacion> {
        let clave = norm(ruta);
        self.situaciones.iter().find(|s| norm(&s.ruta) == clave)
    }

    /// Si está todo configurado pero nada lo está haciendo funcionar.
    pub fn parado(&self) -> bool {
        self.disponible && self.config.hay_algo_que_hacer() && !self.en_marcha && !self.cambiando
    }

    /// Si se están cuidando las carpetas en este momento.
    pub fn marcha(&self) -> Marcha {
        if self.config.en_pausa(SystemTime::now()) {
            Marcha::EnPausa
        } else if self.en_marcha {
            Marcha::Andando
        } else {
            Marcha::Parada
        }
    }
}

/// Si las carpetas se están cuidando ahora. Si no, no se puede prometer cuándo se guarda algo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marcha {
    /// Sí.
    Andando,
    /// La persona pidió una pausa.
    EnPausa,
    /// El proceso que las cuida no está, o no se sabe.
    Parada,
}

/// Cambia la carpeta `ruta` de `config`; si no está, la agrega encendida.
pub(crate) fn cambiar(config: &mut Configuracion, ruta: &Path, f: impl FnOnce(&mut Vigilada)) {
    let clave = norm(ruta);
    let i = match config.carpetas.iter().position(|c| norm(&c.ruta) == clave) {
        Some(i) => i,
        None => {
            config.carpetas.push(Vigilada::nueva(ruta));
            config.carpetas.len() - 1
        }
    };
    f(&mut config.carpetas[i]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use organizador_core::automatico::{Cuidado, Espera};

    #[test]
    fn agregar_y_cambiar() {
        let mut a = Automatico {
            disponible: true,
            ..Automatico::default()
        };
        let r = Path::new("/casa/Descargas");
        assert!(!a.cuida(r) && !a.parado());
        cambiar(&mut a.config, r, |_| {});
        assert!(a.cuida(r) && a.parado());
        assert_eq!(a.de(r).map(|c| c.cuidado), Some(Cuidado::Ordenar));
        // La misma, escrita distinto.
        cambiar(&mut a.config, Path::new("/casa/DESCARGAS"), |c| {
            c.activa = false;
            c.espera = Espera::UnaSemana;
        });
        assert_eq!(a.config.carpetas.len(), 1);
        assert!(!a.cuida(r) && a.de(r).is_some());
        a.en_marcha = true;
        assert!(!a.parado());
        assert_eq!(a.marcha(), Marcha::Andando);
        a.config.pausado_hasta = Some(chrono::Utc::now().timestamp() + 60);
        assert_eq!(a.marcha(), Marcha::EnPausa);
        a.config.pausado_hasta = Some(7); // ya terminó
        a.en_marcha = false;
        assert_eq!(a.marcha(), Marcha::Parada);
    }
}
