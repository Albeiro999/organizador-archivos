//! Todo lo que se ordenó y el buscador de «¿dónde quedó?».

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use chrono::{Duration as Dias, NaiveDateTime};
use organizador_core::historial::{Encontrado, Indice, Resumen, Resumenes, TipoOperacion};

use crate::formato::leer_momento;

/// Cuántos resultados se muestran como mucho.
pub const LIMITE: usize = 100;

/// Un archivo encontrado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hallado {
    /// Qué es y dónde quedó.
    pub archivo: Encontrado,
    /// Si sigue ahí.
    pub esta: bool,
}

impl Hallado {
    pub(super) fn de(e: &Encontrado) -> Hallado {
        Hallado {
            esta: e.sigue_ahi(),
            archivo: e.clone(),
        }
    }
}

/// Los archivos de una operación, que se están mirando.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Viendo {
    /// Cuál.
    pub id: String,
    /// Los que movió y no volvieron, por carpeta. `None`: se están buscando.
    pub archivos: Option<Vec<Hallado>>,
}

/// La pantalla de historial.
#[derive(Debug, Default)]
pub struct Historial {
    /// Operaciones, de la más nueva a la más vieja. `None`: todavía no se leyeron.
    pub filas: Option<Arc<Vec<Resumen>>>,
    /// Archivos del historial que no se entienden.
    pub ilegibles: Vec<PathBuf>,
    /// No se pudo leer.
    pub error: Option<String>,
    /// Lo encontrado para [`Historial::busqueda`]. `None`: se está buscando.
    pub hallados: Option<Vec<Hallado>>,
    /// Cuántos coinciden en total (puede haber más que los que se muestran).
    pub coinciden: usize,
    /// Si se abrió una operación para ver qué archivos movió.
    pub viendo: Option<Viendo>,
    busqueda: String,
    pub(super) indice: Option<Arc<Indice>>,
    /// Cuándo buscar: se espera a que la persona termine de escribir.
    pub(super) buscar_a: Option<Instant>,
    pub(super) version_busqueda: u64,
    pub(super) leyendo: bool,
    /// Cambió algo mientras se leía: hay que leer otra vez.
    pub(super) otra_vez: bool,
}

impl Historial {
    /// Lo que escribió la persona.
    pub fn busqueda(&self) -> &str {
        &self.busqueda
    }

    pub(super) fn poner_busqueda(&mut self, texto: &str) {
        self.busqueda = texto.to_string();
        self.version_busqueda += 1;
        self.hallados = None;
        self.coinciden = 0;
    }

    pub(super) fn poner(&mut self, r: Resumenes) {
        self.filas = Some(Arc::new(r.filas));
        self.ilegibles = r.ilegibles;
        self.error = None;
        // El índice viejo ya no dice la verdad.
        self.indice = None;
        // Si volvieron todos los que se estaban mirando, no queda nada que mostrar.
        let queda = |v: &Viendo| {
            let mut filas = self.filas.iter().flat_map(|f| f.iter());
            filas.any(|r| r.id == v.id && r.quedan > 0)
        };
        self.viendo = self.viendo.take().filter(queda);
    }

    /// Lo que hizo solo el modo automático en los últimos `dias`.
    pub fn automaticas(&self, ahora: NaiveDateTime, dias: i64) -> Vec<&Resumen> {
        let desde = ahora - Dias::days(dias);
        self.filas
            .iter()
            .flat_map(|f| f.iter())
            .filter(|r| r.tipo == TipoOperacion::Automatico)
            .filter(|r| leer_momento(&r.fecha).is_some_and(|f| f >= desde))
            .collect()
    }

    /// Las operaciones que se hicieron junto con `id`, contándola.
    pub fn lote(&self, id: &str) -> Vec<String> {
        let filas: &[Resumen] = self.filas.as_deref().map_or(&[], |f| f);
        let Some(lote) = filas
            .iter()
            .find(|r| r.id == id)
            .and_then(|r| r.lote.as_ref())
        else {
            return vec![id.to_string()];
        };
        filas
            .iter()
            .filter(|r| r.lote.as_ref() == Some(lote))
            .map(|r| r.id.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use organizador_core::historial::Estado;

    fn fila(id: &str, fecha: &str, tipo: TipoOperacion, lote: Option<&str>) -> Resumen {
        Resumen {
            id: id.into(),
            fecha: fecha.into(),
            raiz: "/d".into(),
            tipo,
            estado: Estado::Aplicada,
            total: 1,
            carpetas: 0,
            quedan: 1,
            no_encontrados: 0,
            fallos: 0,
            corte: None,
            lote: lote.map(Into::into),
            categorias: Vec::new(),
        }
    }

    #[test]
    fn lo_que_hizo_solo_y_lo_que_se_hizo_junto() {
        let mut h = Historial::default();
        let ahora = leer_momento("2026-12-25T10:00:00").unwrap();
        assert!(h.automaticas(ahora, 7).is_empty());
        assert_eq!(h.lote("a"), ["a"]);
        h.poner(Resumenes {
            filas: vec![
                fila("d", "2026-12-25T09:00:00", TipoOperacion::Automatico, None),
                fila("c", "2026-12-24T09:00:00", TipoOperacion::Orden, Some("l")),
                fila("b", "2026-12-24T09:00:00", TipoOperacion::Orden, Some("l")),
                fila("a", "2026-12-01T09:00:00", TipoOperacion::Automatico, None),
            ],
            ilegibles: Vec::new(),
        });
        let solas: Vec<_> = h.automaticas(ahora, 7).iter().map(|r| &r.id).collect();
        assert_eq!(solas, ["d"]);
        assert_eq!(h.lote("b"), ["c", "b"]);
        assert_eq!(h.lote("d"), ["d"]);
    }
}
