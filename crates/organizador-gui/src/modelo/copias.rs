//! Archivos repetidos: dónde buscar, qué se encontró y cuál de cada uno se queda.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use organizador_core::apartadas::Apartada;
use organizador_core::duplicados::{Avance, Copia, Hallazgos};

use super::hecho::Hecho;

/// Una carpeta donde se puede buscar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Donde {
    /// Carpeta.
    pub ruta: PathBuf,
    /// Cómo se la muestra.
    pub nombre: String,
    /// Si se busca en ella.
    pub elegida: bool,
}

/// Lo que se encontró y lo que se decidió.
#[derive(Debug, Clone)]
pub struct Resultado {
    /// Los repetidos.
    pub hallazgos: Arc<Hallazgos>,
    /// De cada grupo, cuál se queda en su lugar.
    pub se_queda: Vec<usize>,
    /// De cada grupo, si se apartan los demás.
    pub apartar: Vec<bool>,
}

impl Resultado {
    fn nuevo(h: Hallazgos) -> Resultado {
        Resultado {
            se_queda: vec![0; h.grupos.len()],
            apartar: vec![true; h.grupos.len()],
            hallazgos: Arc::new(h),
        }
    }

    /// Las copias que se apartarían.
    pub fn sobran(&self) -> Vec<&Copia> {
        self.hallazgos
            .grupos
            .iter()
            .enumerate()
            .filter(|(g, _)| self.apartar[*g])
            .flat_map(|(g, r)| {
                let queda = self.se_queda[g];
                r.copias
                    .iter()
                    .enumerate()
                    .filter(move |(i, _)| *i != queda)
                    .map(|(_, c)| c)
            })
            .collect()
    }

    /// Cuántas copias y cuántos bytes.
    pub fn cuenta(&self) -> (usize, u64) {
        self.hallazgos
            .grupos
            .iter()
            .zip(&self.apartar)
            .filter(|(_, si)| **si)
            .fold((0, 0), |(n, b), (g, _)| {
                let de_mas = g.copias.len().saturating_sub(1);
                (n + de_mas, b + g.tamano * de_mas as u64)
            })
    }
}

/// En qué está la pantalla.
#[derive(Debug, Default)]
pub enum Etapa {
    /// La persona elige dónde buscar.
    #[default]
    Elegir,
    /// Buscando.
    Buscando {
        /// Por dónde va.
        avance: Arc<Mutex<Avance>>,
        /// Para cortarla.
        cancelar: Arc<AtomicBool>,
    },
    /// Hay resultados.
    Lista(Resultado),
    /// Ya se apartaron.
    Hecho(Box<Hecho>),
    /// No se pudo buscar.
    Problema(String),
}

/// La pantalla de copias.
#[derive(Debug, Default)]
pub struct Copias {
    /// Dónde se puede buscar.
    pub donde: Vec<Donde>,
    /// En qué está.
    pub etapa: Etapa,
    /// Las que ya se apartaron y siguen en «Copias para revisar».
    pub apartadas: Arc<Vec<Apartada>>,
    pub(super) version: u64,
    /// Qué lectura de las apartadas es la última que se pidió.
    pub(super) lectura: u64,
    /// Después de buscar se movieron archivos o cambió qué no se mueve nunca: hay que buscar
    /// otra vez.
    pub(super) vencida: bool,
}

impl Copias {
    /// Carpetas elegidas, sin las que ya están dentro de otra.
    pub fn elegidas(&self) -> Vec<PathBuf> {
        let v: Vec<&PathBuf> = self
            .donde
            .iter()
            .filter(|d| d.elegida)
            .map(|d| &d.ruta)
            .collect();
        v.iter()
            .filter(|r| !v.iter().any(|x| x != *r && r.starts_with(x)))
            .map(|r| (*r).clone())
            .collect()
    }

    /// Por dónde va la búsqueda.
    pub fn avance(&self) -> Option<Avance> {
        match &self.etapa {
            Etapa::Buscando { avance, .. } => avance.lock().ok().map(|a| *a),
            _ => None,
        }
    }

    /// Resultados, si los hay.
    pub fn resultado(&self) -> Option<&Resultado> {
        match &self.etapa {
            Etapa::Lista(r) => Some(r),
            _ => None,
        }
    }

    /// Cuántas siguen apartadas y cuánto ocupan.
    pub fn ocupan(&self) -> (usize, u64) {
        let bytes = self.apartadas.iter().map(|a| a.huella.tamano).sum();
        (self.apartadas.len(), bytes)
    }

    /// Elige cuál se queda en su lugar.
    pub fn elegir(&mut self, grupo: usize, copia: usize) {
        if let Etapa::Lista(r) = &mut self.etapa {
            let hay = r.hallazgos.grupos.get(grupo).map_or(0, |g| g.copias.len());
            if copia < hay {
                r.se_queda[grupo] = copia;
            }
        }
    }

    /// Dice si se apartan las copias de un grupo o se dejan todas.
    pub fn apartar(&mut self, grupo: usize, si: bool) {
        if let Etapa::Lista(r) = &mut self.etapa {
            if let Some(a) = r.apartar.get_mut(grupo) {
                *a = si;
            }
        }
    }

    /// Vuelve a elegir dónde buscar. Si estaba buscando, corta.
    pub fn volver(&mut self) {
        if let Etapa::Buscando { cancelar, .. } = &self.etapa {
            cancelar.store(true, Ordering::Relaxed);
        }
        self.version += 1;
        self.vencida = false;
        self.etapa = Etapa::Elegir;
    }

    /// Lo que se encontró, o se está buscando, ya no vale.
    pub(super) fn vencer(&mut self) {
        self.vencida |= matches!(self.etapa, Etapa::Lista(_) | Etapa::Buscando { .. });
    }

    pub(super) fn poner(&mut self, h: Hallazgos) {
        self.etapa = Etapa::Lista(Resultado::nuevo(h));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use organizador_core::duplicados::Repetido;

    fn hallazgos() -> Hallazgos {
        let grupo = |nombres: &[&str], tamano| Repetido {
            copias: nombres
                .iter()
                .map(|n| Copia {
                    ruta: PathBuf::from(n),
                    huella: Default::default(),
                })
                .collect(),
            tamano,
            ventaja: Default::default(),
            categoria: "PDF",
        };
        Hallazgos {
            grupos: vec![grupo(&["a", "b", "c"], 100), grupo(&["x", "y"], 7)],
            revisados: 9,
            ..Hallazgos::default()
        }
    }

    #[test]
    fn se_queda_uno_y_sobran_los_demas() {
        let mut c = Copias::default();
        c.poner(hallazgos());
        let sobran = |c: &Copias| -> Vec<String> {
            c.resultado()
                .unwrap()
                .sobran()
                .iter()
                .map(|x| x.ruta.display().to_string())
                .collect()
        };
        assert_eq!(sobran(&c), ["b", "c", "y"]);
        assert_eq!(c.resultado().unwrap().cuenta(), (3, 207));
        c.elegir(0, 2);
        c.elegir(0, 9);
        c.elegir(9, 0);
        assert_eq!(sobran(&c), ["a", "b", "y"]);
        c.apartar(0, false);
        assert_eq!(sobran(&c), ["y"]);
        assert_eq!(c.resultado().unwrap().cuenta(), (1, 7));
        c.volver();
        assert!(c.resultado().is_none());
    }

    #[test]
    fn una_carpeta_dentro_de_otra_se_busca_una_vez() {
        let donde = |r: &str, elegida| Donde {
            ruta: r.into(),
            nombre: r.into(),
            elegida,
        };
        let c = Copias {
            donde: vec![
                donde("/a/b", true),
                donde("/a", true),
                donde("/ab", true),
                donde("/c", false),
            ],
            ..Copias::default()
        };
        assert_eq!(c.elegidas(), [PathBuf::from("/a"), PathBuf::from("/ab")]);
    }
}
