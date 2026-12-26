//! Lo que está moviendo archivos en este momento. Hay una sola cosa a la vez.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use organizador_core::nucleo::Plan;

/// Qué se está haciendo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Que {
    /// Ordenar una o varias carpetas.
    Ordenar,
    /// Volver atrás.
    Deshacer,
    /// Apartar copias.
    Apartar,
    /// Mandar a la Papelera las que ya estaban apartadas.
    Papelera,
}

/// Una operación en curso.
#[derive(Debug)]
pub struct Operacion {
    /// Qué se está haciendo.
    pub que: Que,
    /// Cuándo empezó.
    pub desde: Instant,
    total: usize,
    pub(super) hechos: Arc<AtomicUsize>,
    pub(super) detener: Arc<AtomicBool>,
    /// Por pestaña: cuántos archivos van antes que los suyos y cuántos son.
    tramos: HashMap<u64, (usize, usize)>,
}

impl Operacion {
    pub(super) fn nueva(que: Que, total: usize, ahora: Instant) -> Operacion {
        Operacion {
            que,
            desde: ahora,
            total,
            hechos: Arc::default(),
            detener: Arc::default(),
            tramos: HashMap::new(),
        }
    }

    /// Anota qué parte es de cada pestaña. Los planes van en el orden en que se aplican.
    pub(super) fn por_pestana<'a>(
        mut self,
        planes: impl IntoIterator<Item = (u64, &'a Plan)>,
    ) -> Operacion {
        let mut antes = 0;
        for (id, plan) in planes {
            self.tramos.insert(id, (antes, plan.len()));
            antes += plan.len();
        }
        self
    }

    /// Cuántos archivos hay que mover.
    pub fn total(&self) -> usize {
        self.total
    }

    /// Archivos que ya pasaron.
    pub fn hechos(&self) -> usize {
        self.hechos.load(Ordering::Relaxed).min(self.total)
    }

    /// De 0 a 1.
    pub fn fraccion(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            self.hechos() as f32 / self.total as f32
        }
    }

    /// Lo mismo que [`Operacion::fraccion`], contando solo los archivos de esa pestaña.
    pub fn fraccion_de(&self, pestana: u64) -> f32 {
        match self.tramos.get(&pestana) {
            Some(&(antes, n)) if n > 0 => {
                self.hechos().saturating_sub(antes).min(n) as f32 / n as f32
            }
            _ => 0.0,
        }
    }

    /// Si se están ordenando los archivos de esa pestaña.
    pub fn es_de(&self, pestana: u64) -> bool {
        self.tramos.contains_key(&pestana)
    }

    /// Pide que pare. Lo hecho queda hecho y se puede deshacer.
    pub fn detener(&self) {
        self.detener.store(true, Ordering::Relaxed);
    }

    /// Si ya se le pidió que pare.
    pub fn deteniendo(&self) -> bool {
        self.detener.load(Ordering::Relaxed)
    }

    /// Cuánto falta, más o menos. `None` si es poco o todavía no se puede saber.
    pub fn falta(&self, ahora: Instant) -> Option<Duration> {
        let va = ahora.saturating_duration_since(self.desde);
        let hechos = self.hechos();
        if va < Duration::from_secs(3) || hechos == 0 {
            return None;
        }
        let resta = va.mul_f64((self.total - hechos) as f64 / hechos as f64);
        (resta > Duration::from_secs(5)).then_some(resta)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use organizador_core::nucleo::{Huella, Modo, Movimiento, Razon};

    fn plan(n: usize) -> Plan {
        let mut p = Plan::nuevo("/d".into(), Modo::Tipo, false);
        for i in 0..n {
            p.movimientos.push(Movimiento {
                origen: format!("/d/{i}.jpg").into(),
                destino: format!("/d/Imágenes/{i}.jpg").into(),
                categoria: "Imágenes".into(),
                huella: Huella::default(),
                razon: Razon::Extension,
                fecha: None,
                grupo: None,
                es_carpeta: false,
            });
        }
        p
    }

    #[test]
    fn cada_pestana_avanza_con_lo_suyo() {
        let (a, b) = (plan(3), plan(2));
        let o = Operacion::nueva(Que::Ordenar, 5, Instant::now()).por_pestana([(7, &a), (9, &b)]);
        for (hechos, primera, segunda) in [
            (0, 0.0, 0.0),
            (1, 1.0 / 3.0, 0.0),
            (3, 1.0, 0.0),
            (4, 1.0, 0.5),
            (5, 1.0, 1.0),
            // Si se cuentan de más, no se pasa.
            (99, 1.0, 1.0),
        ] {
            o.hechos.store(hechos, Ordering::Relaxed);
            assert_eq!(
                (o.fraccion_de(7), o.fraccion_de(9)),
                (primera, segunda),
                "{hechos}"
            );
        }
        assert_eq!((o.hechos(), o.fraccion()), (5, 1.0));
        assert!(o.es_de(9) && !o.es_de(8) && o.fraccion_de(8) == 0.0);
    }

    #[test]
    fn cuanto_falta() {
        let t = Instant::now();
        let o = Operacion::nueva(Que::Ordenar, 100, t);
        assert_eq!(o.falta(t + Duration::from_secs(60)), None, "sin datos");
        o.hechos.store(25, Ordering::Relaxed);
        assert_eq!(o.falta(t + Duration::from_secs(1)), None, "muy pronto");
        assert_eq!(
            o.falta(t + Duration::from_secs(10)),
            Some(Duration::from_secs(30))
        );
        o.hechos.store(99, Ordering::Relaxed);
        assert_eq!(o.falta(t + Duration::from_secs(10)), None, "ya termina");
        assert!(!o.deteniendo());
        o.detener();
        assert!(o.deteniendo());
        assert_eq!(Operacion::nueva(Que::Deshacer, 0, t).fraccion(), 0.0);
    }
}
