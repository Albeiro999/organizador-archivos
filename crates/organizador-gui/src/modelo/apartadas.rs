//! Las copias que ya se apartaron y siguen ocupando lugar, y mandarlas a la Papelera.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use organizador_core::apartadas::{self, Envio, Porque};
use organizador_core::nucleo::Seguimiento;

use super::carteles::{Accion, Tono};
use super::copias::Etapa;
use super::operacion::{Operacion, Que};
use super::Modelo;
use crate::textos;

impl Modelo {
    /// Si en esta computadora el programa puede mandar algo a la Papelera.
    pub fn hay_papelera(&self) -> bool {
        self.sistema.hay_papelera()
    }

    pub(super) fn leer_apartadas(&mut self) {
        self.copias.lectura += 1;
        let lectura = self.copias.lectura;
        self.lanzar("apartadas", apartadas::pendientes, move |m, r| {
            if m.copias.lectura == lectura {
                m.copias.apartadas = Arc::new(r.and_then(Result::ok).unwrap_or_default());
            }
        });
    }

    /// Manda a la Papelera las que siguen teniendo otra igual en su lugar.
    pub fn mandar_a_la_papelera(&mut self) {
        let cuales = self.copias.apartadas.clone();
        if self.operacion.is_some() || cuales.is_empty() {
            return;
        }
        let o = Operacion::nueva(Que::Papelera, cuales.len(), self.ahora);
        let (hechos, detener) = (o.hechos.clone(), o.detener.clone());
        self.operacion = Some(o);
        let s = self.sistema.clone();
        self.lanzar(
            "papelera",
            move || {
                let mut seguimiento = Seguimiento {
                    avance: &mut |n, _| hechos.store(n, Ordering::Relaxed),
                    detener: &|| detener.load(Ordering::Relaxed),
                };
                apartadas::mandar(&cuales, &|r| s.mandar_a_la_papelera(r), &mut seguimiento)
            },
            |m, r| {
                m.operacion = None;
                if matches!(m.copias.etapa, Etapa::Hecho(_)) {
                    m.copias.etapa = Etapa::Elegir;
                }
                match r {
                    Some(Ok(e)) => m.contar_envio(&e),
                    otro => m.avisar_error(
                        "No se pudo terminar de mandar las copias a la Papelera.",
                        &match otro {
                            Some(Err(e)) => e.to_string(),
                            _ => "Hubo un error del programa.".into(),
                        },
                    ),
                }
                m.despues_de_mover();
            },
        );
    }

    fn contar_envio(&mut self, e: &Envio) {
        let (titulo, detalles) = textos::envio(e);
        let tono = match e.quedaron.iter().any(|(_, p)| *p != Porque::Cambio) {
            _ if e.enviadas == 0 => Tono::Aviso,
            true => Tono::Aviso,
            false => Tono::Bien,
        };
        let botones = if e.enviadas > 0 {
            vec![("Abrir la Papelera".to_string(), Accion::AbrirPapelera)]
        } else {
            Vec::new()
        };
        self.avisar(tono, titulo, detalles, botones);
    }
}
