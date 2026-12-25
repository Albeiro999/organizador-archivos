//! Lo que está moviendo archivos en este momento. Hay una sola cosa a la vez.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use organizador_core::nucleo::Plan;

use crate::vista::Vista;

/// Qué se está haciendo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Que {
    /// Ordenar una o varias carpetas.
    Ordenar,
    /// Volver atrás.
    Deshacer,
    /// Apartar copias.
    Apartar,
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
    /// Por pestaña: en qué turno se mueve cada archivo de su vista.
    turnos: HashMap<u64, Vec<u32>>,
}

/// El turno de lo que no se mueve.
const NUNCA: u32 = u32::MAX;

impl Operacion {
    pub(super) fn nueva(que: Que, total: usize, ahora: Instant) -> Operacion {
        Operacion {
            que,
            desde: ahora,
            total,
            hechos: Arc::default(),
            detener: Arc::default(),
            turnos: HashMap::new(),
        }
    }

    /// Anota en qué turno se mueve cada archivo. `planes`: los que se van a aplicar, en
    /// orden; `de`: la pestaña y la vista de cada uno.
    pub(super) fn con_turnos(mut self, de: &[(u64, Arc<Vista>)], planes: &[Plan]) -> Operacion {
        let mut turno = 0u32;
        for ((id, vista), plan) in de.iter().zip(planes) {
            let mut v = vec![NUNCA; vista.len()];
            // El plan es la vista con algunos menos, en el mismo orden.
            let mut i = 0;
            for m in plan {
                while i < vista.len() && vista.movimiento(i as u32).origen != m.origen {
                    i += 1;
                }
                if let Some(x) = v.get_mut(i) {
                    *x = turno;
                }
                i += 1;
                turno += 1;
            }
            self.turnos.insert(*id, v);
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

    /// Si el archivo número `i` de esa pestaña ya se movió.
    pub fn ya_esta(&self, pestana: u64, i: u32) -> bool {
        self.turnos
            .get(&pestana)
            .and_then(|t| t.get(i as usize))
            .is_some_and(|t| *t != NUNCA && (*t as usize) < self.hechos())
    }

    /// Lo mismo que [`Operacion::fraccion`], contando solo los archivos de esa pestaña.
    pub fn fraccion_de(&self, pestana: u64) -> f32 {
        let Some(t) = self.turnos.get(&pestana) else {
            return 0.0;
        };
        // Los de una carpeta van todos seguidos.
        let suyos = t.iter().filter(|t| **t != NUNCA);
        let (n, primero) = suyos.fold((0, NUNCA), |(n, p), t| (n + 1, p.min(*t)));
        if n == 0 {
            return 0.0;
        }
        let van = self.hechos().saturating_sub(primero as usize).min(n);
        van as f32 / n as f32
    }

    /// Si se están ordenando los archivos de esa pestaña.
    pub fn es_de(&self, pestana: u64) -> bool {
        self.turnos.contains_key(&pestana)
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

    fn vista(n: usize) -> Arc<Vista> {
        let mut p = Plan::nuevo("/d".into(), Modo::Tipo, false);
        for i in 0..n {
            p.movimientos.push(Movimiento {
                origen: format!("/d/{i}.jpg").into(),
                destino: format!("/d/Imágenes/{i}.jpg").into(),
                categoria: "Imágenes".into(),
                huella: Huella::default(),
                razon: Razon::Extension,
                grupo: None,
                es_carpeta: false,
            });
        }
        Arc::new(Vista::nueva(p))
    }

    #[test]
    fn cada_archivo_llega_en_su_turno() {
        let t = Instant::now();
        let (a, b) = (vista(3), vista(2));
        let sin_el_del_medio = a.plan.solo(|m| !m.origen.ends_with("1.jpg"));
        let planes = [sin_el_del_medio, b.plan.clone()];
        let o = Operacion::nueva(Que::Ordenar, 4, t).con_turnos(&[(7, a), (9, b)], &planes);
        let estan = |o: &Operacion| -> Vec<bool> {
            [(7, 0), (7, 1), (7, 2), (9, 0), (9, 1)]
                .map(|(p, i)| o.ya_esta(p, i))
                .to_vec()
        };
        assert_eq!(estan(&o), [false; 5]);
        o.hechos.store(1, Ordering::Relaxed);
        assert_eq!(estan(&o), [true, false, false, false, false]);
        o.hechos.store(3, Ordering::Relaxed);
        assert_eq!(estan(&o), [true, false, true, true, false]);
        assert_eq!(o.fraccion(), 0.75);
        o.hechos.store(99, Ordering::Relaxed);
        assert_eq!((o.hechos(), o.fraccion()), (4, 1.0));
        assert_eq!(estan(&o), [true, false, true, true, true]);
        assert!(o.es_de(9) && !o.es_de(8) && !o.ya_esta(8, 0));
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
