//! Pantalla "Historial": operaciones anteriores, con deshacer por fila.

use std::path::Path;

use eframe::egui::{
    self, Align2, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use organizador_core::controlador::plural;

use crate::app::{App, Dialogo};
use crate::iconos::{self, Icono};
use crate::modelo::Fase;
use crate::tema;
use crate::widgets::{self, paleta};

const ALTO_FILA: f32 = 58.0;

impl App {
    /// Pantalla completa del historial.
    pub(crate) fn pantalla_historial(&mut self, ui: &mut egui::Ui) {
        let p = paleta(ui);
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(
            egui::RichText::new("Historial")
                .text_style(tema::titulo())
                .size(21.0)
                .color(p.texto),
        );
        ui.label(
            egui::RichText::new("Todo lo que ordenaste. Podés deshacer cualquier operación.")
                .size(14.0)
                .color(p.texto_suave),
        );
        ui.add_space(14.0);
        self.banner_historial(ui);

        let ancho = ui.available_width();
        let alto = ui.available_height().max(100.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ancho, alto), Sense::hover());
        ui.painter().rect(
            rect,
            CornerRadius::same(tema::RADIO_TARJETA),
            p.tarjeta,
            Stroke::new(1.0, p.borde),
            StrokeKind::Inside,
        );

        let filas = self.m.historial.clone();
        let Some(filas) = filas else {
            ui.put(
                Rect::from_center_size(rect.center(), Vec2::splat(40.0)),
                egui::Spinner::new().size(34.0).color(p.acento),
            );
            return;
        };
        if filas.is_empty() {
            let c = Pos2::new(rect.center().x, rect.center().y - 30.0);
            ui.painter().circle_filled(c, 38.0, p.acento_suave);
            iconos::dibujar(ui.painter(), Icono::Reloj, c, 36.0, p.acento_texto);
            ui.painter().text(
                c + Vec2::new(0.0, 66.0),
                Align2::CENTER_CENTER,
                "Todavía no ordenaste nada",
                FontId::proportional(20.0),
                p.texto,
            );
            ui.painter().text(
                c + Vec2::new(0.0, 94.0),
                Align2::CENTER_CENTER,
                "Cuando ordenes una carpeta, la vas a ver acá.",
                FontId::proportional(15.0),
                p.texto_suave,
            );
            return;
        }

        // Columnas: fecha | carpeta (resto) | archivos | estado | acción
        let interior = rect.shrink2(Vec2::new(8.0, 8.0));
        let (c_fecha, c_cant, c_estado, c_accion) = (150.0, 100.0, 104.0, 124.0);
        let x_fecha = interior.left() + 12.0;
        let x_carpeta = x_fecha + c_fecha;
        let x_accion = interior.right() - c_accion;
        let x_estado = x_accion - c_estado;
        let x_cant = x_estado - c_cant;
        let w_carpeta = (x_cant - x_carpeta - 12.0).max(40.0);
        let f_cab = FontId::proportional(12.5);
        let y_cab = interior.top() + 14.0;
        for (x, t) in [
            (x_fecha, "FECHA"),
            (x_carpeta, "CARPETA"),
            (x_cant, "ARCHIVOS"),
            (x_estado, "ESTADO"),
        ] {
            ui.painter().text(
                Pos2::new(x, y_cab),
                Align2::LEFT_CENTER,
                t,
                f_cab.clone(),
                p.texto_suave,
            );
        }
        let cuerpo = Rect::from_min_max(
            Pos2::new(interior.left(), interior.top() + 30.0),
            interior.max,
        );
        let mut elegida = None;
        let libre = self.m.fase == Fase::Libre;
        widgets::en_rect(ui, cuerpo, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical()
                .id_salt("tabla-historial")
                .auto_shrink([false, false])
                .show_rows(ui, ALTO_FILA, filas.len(), |ui, rango| {
                    for i in rango {
                        let f = &filas[i];
                        let (fila, r) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), ALTO_FILA),
                            Sense::hover(),
                        );
                        let pintor = ui.painter();
                        pintor.line_segment(
                            [
                                Pos2::new(fila.left() + 4.0, fila.top()),
                                Pos2::new(fila.right() - 4.0, fila.top()),
                            ],
                            Stroke::new(1.0, p.borde),
                        );
                        if r.hovered() {
                            pintor.rect_filled(
                                fila.shrink2(Vec2::new(0.0, 1.0)),
                                CornerRadius::same(8),
                                p.tarjeta_suave,
                            );
                        }
                        let cy = fila.center().y;
                        let desplaz = fila.left() - interior.left();
                        let _ = desplaz;
                        widgets::texto_en_fila(
                            pintor,
                            x_fecha,
                            cy,
                            &f.fecha,
                            FontId::proportional(15.0),
                            p.texto,
                            c_fecha - 8.0,
                        );
                        let ruta = Path::new(&f.carpeta);
                        let nombre = ruta
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| f.carpeta.clone());
                        let padre = ruta
                            .parent()
                            .map(|d| d.display().to_string())
                            .unwrap_or_default();
                        widgets::texto_en_fila(
                            pintor,
                            x_carpeta,
                            cy - 10.0,
                            &nombre,
                            FontId::proportional(15.5),
                            p.texto,
                            w_carpeta,
                        );
                        widgets::texto_en_fila(
                            pintor,
                            x_carpeta,
                            cy + 11.0,
                            &padre,
                            FontId::proportional(12.5),
                            p.texto_suave,
                            w_carpeta,
                        );
                        let cantidad = if f.cantidad == 0 {
                            "—".to_string()
                        } else {
                            plural(f.cantidad, "archivo", "archivos")
                        };
                        widgets::texto_en_fila(
                            pintor,
                            x_cant,
                            cy,
                            &cantidad,
                            FontId::proportional(15.0),
                            p.texto,
                            c_cant - 8.0,
                        );
                        let aplicada = f.estado == "Aplicada";
                        let (fg, bg) = if aplicada {
                            (p.ok, p.ok_suave)
                        } else {
                            (p.texto_suave, p.tarjeta_suave)
                        };
                        widgets::insignia(pintor, x_estado, cy, &f.estado, fg, bg);
                        let rb = Rect::from_min_size(
                            Pos2::new(x_accion + 4.0, cy - tema::ALTO_BOTON / 2.0),
                            Vec2::new(c_accion - 12.0, tema::ALTO_BOTON),
                        );
                        let clic = widgets::en_rect(ui, rb, |ui| {
                            widgets::boton(
                                ui,
                                Some(Icono::Deshacer),
                                "Deshacer",
                                aplicada && libre && f.cantidad > 0,
                            )
                            .clicked()
                        });
                        if clic {
                            elegida = Some(i);
                        }
                    }
                });
        });
        if let Some(i) = elegida {
            let f = &filas[i];
            let carpeta = Path::new(&f.carpeta)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| f.carpeta.clone());
            self.dialogo = Some(Dialogo::Deshacer {
                id: f.id.clone(),
                carpeta,
                cantidad: f.cantidad,
                fecha: f.fecha.clone(),
            });
        }
    }

    fn banner_historial(&mut self, ui: &mut egui::Ui) {
        let p = paleta(ui);
        let (texto, tipo) = match (&self.m.error_historial, &self.m.aviso) {
            (Some(e), _) => (format!("No se pudo leer el historial: {e}"), 2),
            (None, Some(a)) => (
                a.titulo.clone(),
                if a.tipo == crate::modelo::TipoAviso::Error {
                    2
                } else {
                    0
                },
            ),
            _ => return,
        };
        let (fondo, fg, icono) = match tipo {
            2 => (p.error_suave, p.error, Icono::Alerta),
            _ => (p.ok_suave, p.ok, Icono::Tilde),
        };
        let mut cerrar = false;
        egui::Frame::new()
            .fill(fondo)
            .corner_radius(CornerRadius::same(tema::RADIO_TARJETA))
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                    iconos::dibujar(ui.painter(), icono, r.center(), 20.0, fg);
                    ui.label(egui::RichText::new(texto).size(15.0).color(p.texto));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::boton_icono(ui, Icono::Equis, 28.0, "Cerrar").clicked() {
                            cerrar = true;
                        }
                    });
                });
            });
        ui.add_space(10.0);
        if cerrar {
            self.m.aviso = None;
            self.m.error_historial = None;
        }
    }
}
