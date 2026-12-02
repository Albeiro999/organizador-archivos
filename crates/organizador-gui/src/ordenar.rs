//! Pantalla "Ordenar": carpetas y opciones a la izquierda, vista previa a la derecha.

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Pos2, Rect, Sense, Stroke,
    StrokeKind, UiBuilder, Vec2,
};
use organizador_core::controlador::plural;
use organizador_core::nucleo::Modo;

use crate::app::{App, Dialogo};
use crate::iconos::{self, Icono};
use crate::modelo::{Fase, TipoAviso};
use crate::resumen::{formatear_bytes, Fila, Vista};
use crate::tema;
use crate::widgets::{self, paleta};

const ALTO_BARRA_ACCION: f32 = 76.0;
const ALTO_FILA: f32 = 32.0;

fn titulo_seccion(ui: &mut egui::Ui, titulo: &str, sub: &str) {
    let p = paleta(ui);
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(
        egui::RichText::new(titulo)
            .text_style(tema::titulo())
            .size(21.0)
            .color(p.texto),
    );
    if !sub.is_empty() {
        ui.add(
            egui::Label::new(egui::RichText::new(sub).size(14.0).color(p.texto_suave)).truncate(),
        );
    }
    ui.spacing_mut().item_spacing.y = 10.0;
    ui.add_space(4.0);
}

/// `origen  ->  destino` con una flecha dibujada (la fuente no tiene "→").
fn ejemplo(ui: &mut egui::Ui, origen: &str, destino: &str) {
    let p = paleta(ui);
    let f = FontId::proportional(13.5);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
    let cy = rect.center().y;
    let w1 = widgets::texto_en_fila(
        ui.painter(),
        rect.left(),
        cy,
        origen,
        f.clone(),
        p.texto_suave,
        rect.width(),
    );
    let x = rect.left() + w1 + 10.0;
    iconos::dibujar(
        ui.painter(),
        Icono::FlechaDer,
        Pos2::new(x + 6.0, cy),
        13.0,
        p.texto_suave,
    );
    widgets::texto_en_fila(
        ui.painter(),
        x + 22.0,
        cy,
        destino,
        f,
        p.acento_texto,
        (rect.right() - x - 22.0).max(10.0),
    );
}

impl App {
    /// Pantalla completa de ordenar.
    pub(crate) fn pantalla_ordenar(&mut self, ui: &mut egui::Ui) {
        let area = ui.available_rect_before_wrap();
        let separacion = 24.0;
        let izq = (area.width() * 0.40).clamp(300.0, 380.0);
        let rect_izq = Rect::from_min_size(area.min, Vec2::new(izq, area.height()));
        let rect_der = Rect::from_min_max(
            Pos2::new(area.min.x + izq + separacion, area.min.y),
            area.max,
        );
        ui.scope_builder(UiBuilder::new().max_rect(rect_izq), |ui| {
            self.columna_izquierda(ui)
        });
        ui.scope_builder(UiBuilder::new().max_rect(rect_der), |ui| {
            self.columna_derecha(ui)
        });
    }

    // -------------------------------------------------------- columna izquierda

    fn columna_izquierda(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("col-izq")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 10.0);
                titulo_seccion(ui, "Carpetas", "Las que querés ordenar");
                self.zona_soltar(ui);
                self.accesos_rapidos(ui);
                let mut quitar = None;
                for i in 0..self.m.carpetas.len() {
                    if self.tarjeta_carpeta(ui, i) {
                        quitar = Some(i);
                    }
                }
                if let Some(i) = quitar {
                    self.m.quitar_carpeta(i);
                }
                ui.add_space(6.0);
                self.tarjeta_opciones(ui);
                ui.add_space(8.0);
            });
    }

    fn zona_soltar(&mut self, ui: &mut egui::Ui) {
        let p = paleta(ui);
        let vacia = self.m.carpetas.is_empty();
        let ancho = ui.available_width();
        let alto = if vacia { 168.0 } else { 70.0 };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ancho, alto), Sense::hover());
        let activa = self.arrastrando;
        let radio = CornerRadius::same(tema::RADIO_TARJETA);
        let (fondo, borde) = if activa {
            (p.acento_suave, p.acento)
        } else {
            (p.tarjeta, p.texto_deshabilitado)
        };
        ui.painter().rect_filled(rect, radio, fondo);
        widgets::borde_punteado(
            ui.painter(),
            rect.shrink(0.75),
            tema::RADIO_TARJETA as f32,
            Stroke::new(if activa { 2.0 } else { 1.4 }, borde),
        );
        let boton_activo = !self.m.dialogo_abierto;
        if vacia {
            let c = Pos2::new(rect.center().x, rect.top() + 38.0);
            ui.painter().circle_filled(c, 24.0, p.acento_suave);
            iconos::dibujar(ui.painter(), Icono::CarpetaLlena, c, 26.0, p.acento_texto);
            let texto = if activa {
                "Soltá para agregar"
            } else {
                "Arrastrá una carpeta acá"
            };
            ui.painter().text(
                Pos2::new(rect.center().x, rect.top() + 82.0),
                Align2::CENTER_CENTER,
                texto,
                FontId::proportional(16.5),
                p.texto,
            );
            let r = Rect::from_center_size(
                Pos2::new(rect.center().x, rect.bottom() - 34.0),
                Vec2::new(170.0, tema::ALTO_BOTON),
            );
            let clic = widgets::en_rect(ui, r, |ui| {
                widgets::boton(ui, Some(Icono::Mas), "Elegir carpeta…", boton_activo).clicked()
            });
            if clic {
                self.m.elegir_carpeta();
            }
        } else {
            let texto = if activa {
                "Soltá para agregar"
            } else {
                "Arrastrá más carpetas acá"
            };
            widgets::texto_en_fila(
                ui.painter(),
                rect.left() + 18.0,
                rect.center().y,
                texto,
                FontId::proportional(15.0),
                p.texto_suave,
                rect.width() - 18.0 - 104.0 - 18.0 - 8.0,
            );
            let r = Rect::from_center_size(
                Pos2::new(rect.right() - 18.0 - 52.0, rect.center().y),
                Vec2::new(104.0, tema::ALTO_BOTON),
            );
            let clic = widgets::en_rect(ui, r, |ui| {
                widgets::boton(ui, Some(Icono::Mas), "Elegir", boton_activo).clicked()
            });
            if clic {
                self.m.elegir_carpeta();
            }
        }
    }

    fn accesos_rapidos(&mut self, ui: &mut egui::Ui) {
        if self.accesos.is_empty() {
            return;
        }
        let p = paleta(ui);
        ui.label(
            egui::RichText::new("Accesos rápidos")
                .size(13.5)
                .color(p.texto_suave),
        );
        let mut elegido = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            for (nombre, ruta) in &self.accesos {
                let ya = self.m.carpetas.iter().any(|c| {
                    organizador_core::nucleo::norm(&c.ruta) == organizador_core::nucleo::norm(ruta)
                });
                let texto = (*nombre).to_string();
                if widgets::chip(ui, None, &texto, false, !ya)
                    .on_hover_text(ruta.display().to_string())
                    .clicked()
                {
                    elegido = Some(ruta.clone());
                }
            }
        });
        if let Some(r) = elegido {
            if let Err(e) = self.m.agregar_carpeta(r) {
                self.m.aviso = Some(crate::modelo::Aviso {
                    tipo: TipoAviso::Error,
                    titulo: "No se pudo agregar la carpeta.".into(),
                    detalles: vec![e],
                    deshacer: Vec::new(),
                });
            }
        }
    }

    /// Dibuja la tarjeta de la carpeta `i`; devuelve `true` si se pidió quitarla.
    fn tarjeta_carpeta(&self, ui: &mut egui::Ui, i: usize) -> bool {
        let p = paleta(ui);
        let c = &self.m.carpetas[i];
        let ancho = ui.available_width();
        let pintor = ui.painter().clone();
        let x_texto = 16.0 + 36.0 + 12.0;
        let (badge, color_badge): (Option<String>, (Color32, Color32)) =
            match (&c.error, c.archivos) {
                (Some(_), _) => (None, (p.error, p.error_suave)),
                (None, Some(n)) => (
                    Some(if n == 0 {
                        "En orden".to_string()
                    } else {
                        plural(n, "archivo", "archivos")
                    }),
                    if n == 0 {
                        (p.ok, p.ok_suave)
                    } else {
                        (p.acento_texto, p.acento_suave)
                    },
                ),
                (None, None) => (
                    Some("Analizando…".to_string()),
                    (p.texto_suave, p.tarjeta_suave),
                ),
            };
        let ancho_badge = badge
            .as_deref()
            .map_or(0.0, |b| widgets::ancho_insignia(&pintor, b) + 8.0);
        let ancho_nombre = (ancho - x_texto - 40.0 - ancho_badge - 8.0).max(40.0);
        let nombre = widgets::texto_truncado(
            &pintor,
            &c.nombre(),
            FontId::proportional(16.0),
            p.texto,
            ancho_nombre,
        );
        let ruta = widgets::texto_truncado(
            &pintor,
            &c.ruta.display().to_string(),
            FontId::proportional(13.0),
            p.texto_suave,
            ancho - x_texto - 16.0,
        );
        let error = c.error.as_ref().map(|e| {
            let e = e.replace(&c.ruta.display().to_string(), &c.nombre());
            widgets::texto_envuelto(
                &pintor,
                &e,
                FontId::proportional(13.5),
                p.error,
                ancho - 32.0 - 22.0,
                3,
            )
        });
        let mut alto = 14.0 + nombre.size().y + 3.0 + ruta.size().y + 14.0;
        if let Some(e) = &error {
            alto += 8.0 + e.size().y.max(18.0);
        }
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ancho, alto), Sense::hover());
        let borde = if c.error.is_some() { p.error } else { p.borde };
        let fondo = if resp.hovered() {
            p.tarjeta_suave
        } else {
            p.tarjeta
        };
        pintor.rect(
            rect,
            CornerRadius::same(tema::RADIO_TARJETA),
            fondo,
            Stroke::new(1.0, borde),
            StrokeKind::Inside,
        );
        let centro_icono = Pos2::new(rect.left() + 16.0 + 18.0, rect.top() + 14.0 + 18.0);
        pintor.circle_filled(
            centro_icono,
            18.0,
            if c.error.is_some() {
                p.error_suave
            } else {
                p.acento_suave
            },
        );
        iconos::dibujar(
            &pintor,
            if c.error.is_some() {
                Icono::Alerta
            } else {
                Icono::CarpetaLlena
            },
            centro_icono,
            20.0,
            if c.error.is_some() {
                p.error
            } else {
                p.acento_texto
            },
        );
        let x = rect.left() + x_texto;
        pintor.galley(Pos2::new(x, rect.top() + 14.0), nombre.clone(), p.texto);
        pintor.galley(
            Pos2::new(x, rect.top() + 14.0 + nombre.size().y + 3.0),
            ruta,
            p.texto_suave,
        );
        if let Some(b) = &badge {
            let w = widgets::ancho_insignia(&pintor, b);
            widgets::insignia(
                &pintor,
                rect.right() - 40.0 - w,
                rect.top() + 14.0 + nombre.size().y / 2.0,
                b,
                color_badge.0,
                color_badge.1,
            );
        }
        if let Some(e) = error {
            let y = rect.top() + 14.0 + nombre.size().y + 3.0 + 17.0 + 8.0;
            pintor.galley(Pos2::new(rect.left() + 32.0 + 22.0 - 6.0, y), e, p.error);
            iconos::dibujar(
                &pintor,
                Icono::Alerta,
                Pos2::new(rect.left() + 32.0 - 2.0 + 4.0, y + 9.0),
                15.0,
                p.error,
            );
        }
        // Botón quitar
        let rx = Rect::from_center_size(
            Pos2::new(
                rect.right() - 22.0,
                rect.top() + 14.0 + nombre.size().y / 2.0,
            ),
            Vec2::splat(30.0),
        );
        let r = ui.interact(rx, ui.scope_id().with(("quitar", i)), Sense::click());
        let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
        if r.hovered() {
            pintor.rect_filled(rx, CornerRadius::same(8), p.error_suave);
        }
        iconos::dibujar(
            &pintor,
            Icono::Equis,
            rx.center(),
            15.0,
            if r.hovered() { p.error } else { p.texto_suave },
        );
        ui.add_space(0.0);
        r.on_hover_text("Quitar de la lista").clicked()
    }

    fn tarjeta_opciones(&mut self, ui: &mut egui::Ui) {
        let p = paleta(ui);
        widgets::tarjeta(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.label(
                egui::RichText::new("Cómo ordenar")
                    .text_style(tema::titulo())
                    .color(p.texto),
            );
            let modos = [Modo::Tipo, Modo::Fecha, Modo::TipoFecha];
            let mut idx = modos.iter().position(|m| *m == self.m.modo).unwrap_or(0);
            if widgets::segmentado(ui, &["Por tipo", "Por fecha", "Por tipo y año"], &mut idx) {
                self.m.modo = modos[idx];
                self.m.cambio();
            }
            let (de, a) = match self.m.modo {
                Modo::Tipo => ("foto.jpg", "Imágenes/foto.jpg"),
                Modo::Fecha => ("foto.jpg", "2024/03-Marzo/foto.jpg"),
                Modo::TipoFecha => ("foto.jpg", "Imágenes/2024/foto.jpg"),
            };
            ejemplo(ui, de, a);
            separador(ui);
            if fila_interruptor(
                ui,
                "Incluir subcarpetas",
                "También ordena lo que hay adentro",
                &mut self.m.recursivo,
            ) {
                self.m.cambio();
            }
            if fila_interruptor(
                ui,
                "Incluir archivos ocultos",
                "Los que empiezan con punto",
                &mut self.m.ocultos,
            ) {
                self.m.cambio();
            }
            separador(ui);
            ui.label(
                egui::RichText::new("No mover estos archivos")
                    .size(14.0)
                    .color(p.texto),
            );
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.m.excluir)
                    .hint_text("Por ejemplo: *.tmp, *.log")
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(12, 9))
                    .font(FontId::proportional(15.0)),
            );
            if r.changed() {
                self.m.cambio();
            }
            ui.label(
                egui::RichText::new("Separá los patrones con comas. * reemplaza cualquier texto.")
                    .size(13.0)
                    .color(p.texto_suave),
            );
        });
    }

    // ---------------------------------------------------------- columna derecha

    fn columna_derecha(&mut self, ui: &mut egui::Ui) {
        let p = paleta(ui);
        let ancho = ui.available_width();
        let aplicando = self.m.fase != Fase::Libre;
        // Cabecera
        ui.horizontal(|ui| {
            let ancho_titulo = (ancho - 190.0).max(120.0);
            ui.vertical(|ui| {
                ui.set_max_width(ancho_titulo);
                titulo_seccion(ui, "Vista previa", "Así quedaría todo, antes de mover nada")
            });
            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                let ultimo = self.m.ultima_deshacible().cloned();
                let activo = ultimo.is_some() && !aplicando;
                let r = widgets::boton(ui, Some(Icono::Deshacer), "Deshacer último", activo);
                let r = match &ultimo {
                    Some(f) => r.on_hover_text(format!("{} · {}", f.fecha, f.carpeta)),
                    None => r.on_hover_text("Todavía no hay nada para deshacer"),
                };
                if r.clicked() {
                    if let Some(f) = ultimo {
                        self.dialogo = Some(Dialogo::Deshacer {
                            id: String::new(),
                            carpeta: std::path::Path::new(&f.carpeta)
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or(f.carpeta.clone()),
                            cantidad: f.cantidad,
                            fecha: f.fecha.clone(),
                        });
                    }
                }
            });
        });
        self.banner_aviso(ui);

        let alto_lista_max = ui.available_height() - ALTO_BARRA_ACCION - 10.0;
        let (rect_cuerpo, _) =
            ui.allocate_exact_size(Vec2::new(ancho, alto_lista_max.max(60.0)), Sense::hover());
        widgets::en_rect(ui, rect_cuerpo, |ui| {
            ui.set_clip_rect(
                rect_cuerpo
                    .expand2(Vec2::new(4.0, 0.0))
                    .intersect(ui.clip_rect()),
            );
            self.cuerpo_vista_previa(ui);
        });
        self.barra_accion(ui, ancho);
        let _ = p;
    }

    fn banner_aviso(&mut self, ui: &mut egui::Ui) {
        let p = paleta(ui);
        let Some(aviso) = self.m.aviso.clone() else {
            return;
        };
        let (fondo, fg, icono) = match aviso.tipo {
            TipoAviso::Exito => (p.ok_suave, p.ok, Icono::Tilde),
            TipoAviso::Atencion => (p.atencion_suave, p.atencion, Icono::Alerta),
            TipoAviso::Error => (p.error_suave, p.error, Icono::Alerta),
        };
        let mut cerrar = false;
        let mut deshacer = false;
        egui::Frame::new()
            .fill(fondo)
            .corner_radius(CornerRadius::same(tema::RADIO_TARJETA))
            .inner_margin(Margin::symmetric(14, 11))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                    iconos::dibujar(ui.painter(), icono, r.center(), 20.0, fg);
                    ui.add_space(2.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::boton_icono(ui, Icono::Equis, 28.0, "Cerrar").clicked() {
                            cerrar = true;
                        }
                        if !aviso.deshacer.is_empty()
                            && widgets::boton(
                                ui,
                                Some(Icono::Deshacer),
                                "Deshacer",
                                self.m.fase == Fase::Libre,
                            )
                            .clicked()
                        {
                            deshacer = true;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&aviso.titulo).size(15.5).color(p.texto),
                                )
                                .wrap(),
                            );
                        });
                    });
                });
                if !aviso.detalles.is_empty() {
                    egui::CollapsingHeader::new(
                        egui::RichText::new(format!("Ver detalles ({})", aviso.detalles.len()))
                            .size(14.0)
                            .color(fg),
                    )
                    .id_salt("detalles-aviso")
                    .default_open(aviso.tipo != TipoAviso::Exito && aviso.detalles.len() <= 3)
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(110.0)
                            .show(ui, |ui| {
                                for d in &aviso.detalles {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(d).size(13.5).color(p.texto),
                                        )
                                        .wrap(),
                                    );
                                }
                            });
                    });
                }
            });
        if deshacer {
            self.m.deshacer_ids(aviso.deshacer.clone());
        }
        if cerrar {
            self.m.aviso = None;
        }
        ui.add_space(2.0);
    }

    fn cuerpo_vista_previa(&mut self, ui: &mut egui::Ui) {
        if self.m.carpetas.is_empty() {
            estado_vacio(ui, Icono::CarpetaLlena, "Agregá una carpeta para empezar", "Elegí una carpeta o arrastrala a la ventana. Te mostramos cómo quedaría todo antes de mover nada.", None);
            return;
        }
        let Some(vista) = self.m.vista.clone() else {
            let hay_validas = self.m.carpetas.iter().any(|c| c.error.is_none());
            if self.m.calculando || hay_validas {
                estado_cargando(ui, "Analizando carpetas…");
            } else {
                estado_vacio(
                    ui,
                    Icono::Alerta,
                    "No hay carpetas para ordenar",
                    "Mirá el motivo en cada carpeta de la izquierda, o quitala y elegí otra.",
                    Some(paleta(ui).atencion),
                );
            }
            return;
        };
        if vista.archivos == 0 {
            estado_vacio(
                ui,
                Icono::Tilde,
                "Todo está en orden",
                "No hay archivos para mover con estas opciones.",
                Some(paleta(ui).ok),
            );
            return;
        }
        let compacto = ui.available_height() < 470.0;
        self.tarjetas_resumen(ui, &vista);
        self.distribucion(ui, &vista, compacto);
        self.buscador(ui);
        self.lista(ui, &vista);
    }

    fn tarjetas_resumen(&self, ui: &mut egui::Ui, v: &Vista) {
        let p = paleta(ui);
        let separacion = 10.0;
        let ancho = (ui.available_width() - 2.0 * separacion) / 3.0;
        let datos = [
            (
                "Archivos a mover",
                v.archivos.to_string(),
                Icono::Cuadricula,
            ),
            ("Categorías", v.categorias.len().to_string(), Icono::Carpeta),
            ("Tamaño total", formatear_bytes(v.bytes), Icono::ChevAbajo),
        ];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = separacion;
            for (etiqueta, valor, _) in datos {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ancho, 78.0), Sense::hover());
                ui.painter().rect(
                    rect,
                    CornerRadius::same(tema::RADIO_TARJETA),
                    p.tarjeta,
                    Stroke::new(1.0, p.borde),
                    StrokeKind::Inside,
                );
                widgets::texto_en_fila(
                    ui.painter(),
                    rect.left() + 14.0,
                    rect.top() + 22.0,
                    etiqueta,
                    FontId::proportional(13.0),
                    p.texto_suave,
                    ancho - 20.0,
                );
                widgets::texto_en_fila(
                    ui.painter(),
                    rect.left() + 14.0,
                    rect.top() + 52.0,
                    &valor,
                    FontId::proportional(28.0),
                    p.texto,
                    ancho - 24.0,
                );
            }
        });
    }

    fn distribucion(&mut self, ui: &mut egui::Ui, v: &Vista, compacto: bool) {
        widgets::tarjeta(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            // Barra apilada
            let ancho = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ancho, 14.0), Sense::hover());
            let total = v.archivos.max(1) as f32;
            let n = v.categorias.len();
            let hueco = 2.0;
            let util = ancho - hueco * (n.saturating_sub(1)) as f32;
            let mut x = rect.left();
            let mut tip = None;
            let pos = resp.hover_pos();
            for (i, c) in v.categorias.iter().enumerate() {
                let w = (util * c.cantidad as f32 / total).max(3.0);
                let r = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(w, rect.height()));
                let radio = CornerRadius {
                    nw: if i == 0 { 7 } else { 2 },
                    sw: if i == 0 { 7 } else { 2 },
                    ne: if i + 1 == n { 7 } else { 2 },
                    se: if i + 1 == n { 7 } else { 2 },
                };
                let atenuado = self.filtro_cat.as_deref().is_some_and(|f| f != c.nombre);
                let color = tema::color_categoria(&c.nombre);
                ui.painter().rect_filled(
                    r,
                    radio,
                    if atenuado {
                        color.gamma_multiply(0.3)
                    } else {
                        color
                    },
                );
                if pos.is_some_and(|q| q.x >= r.left() && q.x <= r.right() + hueco) {
                    tip = Some(format!(
                        "{}: {} · {}",
                        c.nombre,
                        plural(c.cantidad, "archivo", "archivos"),
                        formatear_bytes(c.bytes)
                    ));
                }
                x += w + hueco;
            }
            if let Some(t) = tip {
                resp.on_hover_text_at_pointer(t);
            }
            // Chips (filtro por categoría)
            let ancho_chip = |c: &crate::resumen::ResumenCategoria| {
                widgets::ancho_texto(
                    ui,
                    &format!("{} {}", c.nombre, c.cantidad),
                    &FontId::proportional(13.5),
                ) + 24.0
                    + 16.0
                    + 8.0
            };
            let filas_max = if self.chips_abiertos {
                8.0
            } else if compacto {
                1.0
            } else {
                2.0
            };
            let mut usados = 0.0;
            let mut visibles = 0;
            for c in &v.categorias {
                let w = ancho_chip(c);
                // reserva lugar para el "+N" en la última fila
                if usados + w > ancho * filas_max - 70.0 && visibles < n {
                    if visibles + 1 == n && usados + w <= ancho * filas_max {
                        visibles += 1;
                    }
                    break;
                }
                usados += w;
                visibles += 1;
            }
            let mut nuevo = self.filtro_cat.clone();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                for c in v.categorias.iter().take(visibles) {
                    let elegido = self.filtro_cat.as_deref() == Some(c.nombre.as_str());
                    let r = widgets::chip(
                        ui,
                        Some(tema::color_categoria(&c.nombre)),
                        &format!("{} {}", c.nombre, c.cantidad),
                        elegido,
                        true,
                    );
                    if r.on_hover_text(format!(
                        "{} · {}",
                        formatear_bytes(c.bytes),
                        if elegido {
                            "Tocá para quitar el filtro"
                        } else {
                            "Tocá para ver solo esta categoría"
                        }
                    ))
                    .clicked()
                    {
                        nuevo = if elegido {
                            None
                        } else {
                            Some(c.nombre.clone())
                        };
                    }
                }
                if visibles < n || self.chips_abiertos {
                    let texto = if self.chips_abiertos {
                        "Ver menos".to_string()
                    } else {
                        format!("+{} más", n - visibles)
                    };
                    if widgets::chip(ui, None, &texto, false, true).clicked() {
                        self.chips_abiertos = !self.chips_abiertos;
                    }
                }
            });
            if nuevo != self.filtro_cat {
                self.filtro_cat = nuevo;
            }
        });
    }

    fn buscador(&mut self, ui: &mut egui::Ui) {
        let p = paleta(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let ancho_botones = 2.0 * 36.0 + 8.0;
            let ancho = (ui.available_width() - ancho_botones - 8.0).max(80.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ancho, 38.0), Sense::hover());
            ui.painter().rect(
                rect,
                CornerRadius::same(tema::RADIO_BOTON),
                p.campo,
                Stroke::new(1.0, p.borde),
                StrokeKind::Inside,
            );
            iconos::dibujar(
                ui.painter(),
                Icono::Buscar,
                Pos2::new(rect.left() + 20.0, rect.center().y),
                17.0,
                p.texto_suave,
            );
            let campo = Rect::from_min_max(
                Pos2::new(rect.left() + 36.0, rect.top() + 3.0),
                Pos2::new(rect.right() - 36.0, rect.bottom() - 3.0),
            );
            widgets::en_rect(ui, campo, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.busqueda)
                        .hint_text("Buscar por nombre…")
                        .frame(egui::Frame::NONE)
                        .desired_width(campo.width())
                        .align(Align2::LEFT_CENTER)
                        .font(FontId::proportional(15.0)),
                );
            });
            if !self.busqueda.is_empty() {
                let rx = Rect::from_center_size(
                    Pos2::new(rect.right() - 18.0, rect.center().y),
                    Vec2::splat(26.0),
                );
                let r = ui
                    .interact(rx, ui.scope_id().with("limpiar"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                iconos::dibujar(
                    ui.painter(),
                    Icono::Equis,
                    rx.center(),
                    13.0,
                    if r.hovered() { p.texto } else { p.texto_suave },
                );
                if r.clicked() {
                    self.busqueda.clear();
                }
            }
            if widgets::boton_icono(ui, Icono::ChevAbajo, 36.0, "Abrir todas las carpetas")
                .clicked()
            {
                self.colapsados.clear();
                self.version_colapsados += 1;
            }
            if widgets::boton_icono(ui, Icono::ChevDer, 36.0, "Cerrar todas las carpetas").clicked()
            {
                if let Some(v) = &self.m.vista {
                    self.colapsados = v
                        .grupos
                        .iter()
                        .map(|g| (g.raiz, g.destino.clone()))
                        .collect();
                    self.version_colapsados += 1;
                }
            }
        });
    }

    fn lista(&mut self, ui: &mut egui::Ui, vista: &std::sync::Arc<Vista>) {
        let p = paleta(ui);
        let alto = ui.available_height().max(60.0);
        let ancho = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ancho, alto), Sense::hover());
        ui.painter().rect(
            rect,
            CornerRadius::same(tema::RADIO_TARJETA),
            p.tarjeta,
            Stroke::new(1.0, p.borde),
            StrokeKind::Inside,
        );
        let interior = rect.shrink2(Vec2::new(6.0, 6.0));
        let consulta = self.busqueda.clone();
        let Some((_, listado)) = self.listado() else {
            return;
        };
        let filas = std::sync::Arc::clone(&listado.filas);
        let mut alternar = None;
        let calculando = self.m.calculando;
        widgets::en_rect(ui, interior, |ui| {
            if filas.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        egui::RichText::new(if consulta.trim().is_empty() {
                            "Nada para mostrar".to_string()
                        } else {
                            format!("Sin resultados para «{}»", consulta.trim())
                        })
                        .size(15.0)
                        .color(p.texto_suave),
                    );
                });
                return;
            }
            ui.spacing_mut().item_spacing.y = 2.0;
            egui::ScrollArea::vertical()
                .id_salt("lista-previa")
                .auto_shrink([false, false])
                .show_rows(ui, ALTO_FILA, filas.len(), |ui, rango| {
                    ui.add_enabled_ui(!calculando, |ui| {
                        for i in rango {
                            if let Some(clave) = pintar_fila(ui, vista, filas[i], &self.colapsados)
                            {
                                alternar = Some(clave);
                            }
                        }
                    });
                });
        });
        if let Some(clave) = alternar {
            if !self.colapsados.remove(&clave) {
                self.colapsados.insert(clave);
            }
            self.version_colapsados += 1;
        }
    }

    fn barra_accion(&mut self, ui: &mut egui::Ui, ancho: f32) {
        let p = paleta(ui);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ancho, ALTO_BARRA_ACCION), Sense::hover());
        ui.painter().rect(
            rect,
            CornerRadius::same(tema::RADIO_TARJETA + 2),
            p.tarjeta,
            Stroke::new(1.0, p.borde),
            StrokeKind::Inside,
        );
        let n = self.m.archivos_a_mover();
        match self.m.fase {
            Fase::Aplicando { hechos, total } => {
                let frac = if total == 0 {
                    0.0
                } else {
                    (hechos as f32 / total as f32).clamp(0.0, 1.0)
                };
                widgets::texto_en_fila(
                    ui.painter(),
                    rect.left() + 20.0,
                    rect.top() + 26.0,
                    &format!("Moviendo archivos…  {hechos} de {total}"),
                    FontId::proportional(16.0),
                    p.texto,
                    ancho - 40.0,
                );
                barra_progreso(
                    ui,
                    Rect::from_min_size(
                        Pos2::new(rect.left() + 20.0, rect.top() + 46.0),
                        Vec2::new(ancho - 40.0, 10.0),
                    ),
                    frac,
                );
            }
            Fase::Deshaciendo => {
                widgets::texto_en_fila(
                    ui.painter(),
                    rect.left() + 20.0,
                    rect.top() + 26.0,
                    "Devolviendo archivos a su lugar…",
                    FontId::proportional(16.0),
                    p.texto,
                    ancho - 40.0,
                );
                barra_progreso(
                    ui,
                    Rect::from_min_size(
                        Pos2::new(rect.left() + 20.0, rect.top() + 46.0),
                        Vec2::new(ancho - 40.0, 10.0),
                    ),
                    ui.input(|i| (i.time as f32 * 0.8) % 1.0),
                );
            }
            Fase::Libre => {
                let texto_boton = if n > 0 {
                    format!("Ordenar {}", plural(n, "archivo", "archivos"))
                } else {
                    "Ordenar".to_string()
                };
                let ancho_boton =
                    (widgets::ancho_texto(ui, &texto_boton, &FontId::proportional(16.5)) + 48.0)
                        .min(ancho - 40.0);
                let rb = Rect::from_min_size(
                    Pos2::new(
                        rect.right() - 16.0 - ancho_boton,
                        rect.center().y - (tema::ALTO_BOTON + 8.0) / 2.0,
                    ),
                    Vec2::new(ancho_boton, tema::ALTO_BOTON + 8.0),
                );
                let clic = widgets::en_rect(ui, rb, |ui| {
                    widgets::boton_primario(ui, &texto_boton, n > 0, Some(ancho_boton)).clicked()
                });
                if clic {
                    self.dialogo = Some(Dialogo::Ordenar);
                }
                let (linea1, linea2) = match (&self.m.vista, n) {
                    (Some(v), n) if n > 0 => (
                        "Todo listo".to_string(),
                        format!(
                            "{} · {}",
                            plural(v.carpetas_destino(), "carpeta nueva", "carpetas nuevas"),
                            formatear_bytes(v.bytes)
                        ),
                    ),
                    (Some(_), _) => (
                        "Nada para ordenar".to_string(),
                        "Todo está en su lugar".to_string(),
                    ),
                    _ => (
                        "Ordenar".to_string(),
                        "Agregá una carpeta primero".to_string(),
                    ),
                };
                let max = (rb.left() - rect.left() - 36.0).max(0.0);
                if max > 60.0 {
                    widgets::texto_en_fila(
                        ui.painter(),
                        rect.left() + 20.0,
                        rect.center().y - 11.0,
                        &linea1,
                        FontId::proportional(16.0),
                        p.texto,
                        max,
                    );
                    widgets::texto_en_fila(
                        ui.painter(),
                        rect.left() + 20.0,
                        rect.center().y + 11.0,
                        &linea2,
                        FontId::proportional(13.5),
                        p.texto_suave,
                        max,
                    );
                }
            }
        }
    }
}

fn separador(ui: &mut egui::Ui) {
    let p = paleta(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, p.borde);
}

/// Fila con título, descripción y un interruptor a la derecha. `true` si cambió.
fn fila_interruptor(ui: &mut egui::Ui, titulo: &str, sub: &str, valor: &mut bool) -> bool {
    let p = paleta(ui);
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
    let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
    let max = rect.width() - 42.0 - 16.0;
    widgets::texto_en_fila(
        ui.painter(),
        rect.left(),
        rect.top() + 12.0,
        titulo,
        FontId::proportional(15.0),
        p.texto,
        max,
    );
    widgets::texto_en_fila(
        ui.painter(),
        rect.left(),
        rect.top() + 32.0,
        sub,
        FontId::proportional(13.0),
        p.texto_suave,
        max,
    );
    let sw = Rect::from_center_size(
        Pos2::new(rect.right() - 21.0, rect.center().y),
        Vec2::new(42.0, 24.0),
    );
    let mut cambio = false;
    if r.clicked() {
        *valor = !*valor;
        cambio = true;
    }
    widgets::pintar_interruptor(ui, sw, r.id, *valor);
    cambio
}

fn barra_progreso(ui: &egui::Ui, rect: Rect, frac: f32) {
    let p = paleta(ui);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(5), p.deshabilitado);
    let w = (rect.width() * frac).max(10.0).min(rect.width());
    ui.painter().rect_filled(
        Rect::from_min_size(rect.min, Vec2::new(w, rect.height())),
        CornerRadius::same(5),
        p.acento,
    );
}

fn estado_vacio(ui: &mut egui::Ui, icono: Icono, titulo: &str, sub: &str, color: Option<Color32>) {
    let p = paleta(ui);
    let color = color.unwrap_or(p.acento_texto);
    let area = ui.available_rect_before_wrap();
    let c = Pos2::new(
        area.center().x,
        area.top() + (area.height() * 0.38).max(70.0),
    );
    let fondo = if color == p.ok {
        p.ok_suave
    } else if color == p.atencion {
        p.atencion_suave
    } else {
        p.acento_suave
    };
    ui.painter().circle_filled(c, 44.0, fondo);
    iconos::dibujar(ui.painter(), icono, c, 40.0, color);
    ui.painter().text(
        c + Vec2::new(0.0, 78.0),
        Align2::CENTER_CENTER,
        titulo,
        FontId::proportional(22.0),
        p.texto,
    );
    let g = widgets::texto_centrado(
        ui.painter(),
        sub,
        FontId::proportional(15.0),
        p.texto_suave,
        (area.width() - 40.0).min(420.0),
        4,
    );
    let pos = Pos2::new(c.x, c.y + 104.0);
    ui.painter().galley(pos, g, p.texto_suave);
    ui.allocate_rect(area, Sense::hover());
}

fn estado_cargando(ui: &mut egui::Ui, texto: &str) {
    let p = paleta(ui);
    let area = ui.available_rect_before_wrap();
    let c = Pos2::new(
        area.center().x,
        area.top() + (area.height() * 0.38).max(70.0),
    );
    ui.put(
        Rect::from_center_size(c, Vec2::splat(44.0)),
        egui::Spinner::new().size(40.0).color(p.acento),
    );
    ui.painter().text(
        c + Vec2::new(0.0, 56.0),
        Align2::CENTER_CENTER,
        texto,
        FontId::proportional(18.0),
        p.texto_suave,
    );
    ui.allocate_rect(area, Sense::hover());
}

/// Dibuja una fila de la lista. Devuelve el grupo que hay que abrir o cerrar.
fn pintar_fila(
    ui: &mut egui::Ui,
    vista: &Vista,
    fila: Fila,
    colapsados: &std::collections::HashSet<(usize, String)>,
) -> Option<(usize, String)> {
    let p = paleta(ui);
    let ancho = ui.available_width();
    let sentido = if matches!(fila, Fila::Archivo(..)) {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ancho, ALTO_FILA), sentido);
    let cy = rect.center().y;
    let pintor = ui.painter();
    match fila {
        Fila::Raiz(i) => {
            let raiz = &vista.raices[i];
            pintor.rect_filled(rect, CornerRadius::same(8), p.acento_suave);
            iconos::dibujar(
                pintor,
                Icono::CarpetaLlena,
                Pos2::new(rect.left() + 18.0, cy),
                18.0,
                p.acento_texto,
            );
            let cant = plural(raiz.archivos, "archivo", "archivos");
            let wc = widgets::ancho_texto(ui, &cant, &FontId::proportional(13.5));
            pintor.text(
                Pos2::new(rect.right() - 12.0, cy),
                Align2::RIGHT_CENTER,
                &cant,
                FontId::proportional(13.5),
                p.acento_texto,
            );
            let nombre = raiz
                .ruta
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| raiz.ruta.display().to_string());
            let max = rect.width() - wc - 60.0;
            let w1 = widgets::texto_en_fila(
                pintor,
                rect.left() + 36.0,
                cy,
                &nombre,
                FontId::proportional(15.5),
                p.acento_texto,
                max,
            );
            if max - w1 > 80.0 {
                let padre = raiz
                    .ruta
                    .parent()
                    .map(|d| d.display().to_string())
                    .unwrap_or_default();
                widgets::texto_en_fila(
                    pintor,
                    rect.left() + 36.0 + w1 + 10.0,
                    cy,
                    &padre,
                    FontId::proportional(13.0),
                    p.acento_texto.gamma_multiply(0.7),
                    max - w1 - 10.0,
                );
            }
            r.on_hover_text(raiz.ruta.display().to_string());
            None
        }
        Fila::Grupo(g, n) => {
            let grupo = &vista.grupos[g];
            let cerrado = colapsados.contains(&(grupo.raiz, grupo.destino.clone()));
            if r.hovered() {
                pintor.rect_filled(rect, CornerRadius::same(8), p.tarjeta_suave);
            }
            iconos::dibujar(
                pintor,
                if cerrado {
                    Icono::ChevDer
                } else {
                    Icono::ChevAbajo
                },
                Pos2::new(rect.left() + 16.0, cy),
                15.0,
                p.texto_suave,
            );
            let color = grupo
                .archivos
                .first()
                .map_or(p.texto_suave, |a| tema::color_categoria(&a.categoria));
            pintor.circle_filled(Pos2::new(rect.left() + 38.0, cy), 5.0, color);
            let cant = n.to_string();
            let wc = widgets::ancho_texto(ui, &cant, &FontId::proportional(14.0));
            pintor.text(
                Pos2::new(rect.right() - 12.0, cy),
                Align2::RIGHT_CENTER,
                &cant,
                FontId::proportional(14.0),
                p.texto_suave,
            );
            widgets::texto_en_fila(
                pintor,
                rect.left() + 54.0,
                cy,
                &grupo.destino,
                FontId::proportional(15.5),
                p.texto,
                rect.width() - wc - 80.0,
            );
            let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
            r.clicked().then(|| (grupo.raiz, grupo.destino.clone()))
        }
        Fila::Archivo(g, a) => {
            let archivo = &vista.grupos[g].archivos[a];
            let ancho_total = rect.width();
            let sin_tamano = ancho_total < 430.0;
            let reservado = if sin_tamano { 12.0 } else { 84.0 };
            let util = ancho_total - 44.0 - reservado - 26.0;
            let w_nombre = (util * 0.46).max(40.0);
            let x_nombre = rect.left() + 44.0;
            pintor.circle_filled(
                Pos2::new(rect.left() + 28.0, cy),
                3.0,
                tema::color_categoria(&archivo.categoria),
            );
            let g_nombre = widgets::texto_truncado(
                pintor,
                &archivo.origen,
                FontId::proportional(14.5),
                p.texto,
                w_nombre,
            );
            let usado = g_nombre.size().x;
            pintor.galley(
                Pos2::new(x_nombre, cy - g_nombre.size().y / 2.0),
                g_nombre,
                p.texto,
            );
            let x_flecha = x_nombre + usado + 10.0;
            iconos::dibujar(
                pintor,
                Icono::FlechaDer,
                Pos2::new(x_flecha + 6.0, cy),
                13.0,
                p.texto_suave,
            );
            let x_dest = x_flecha + 22.0;
            let w_dest = (rect.right() - reservado - x_dest).max(30.0);
            widgets::texto_en_fila(
                pintor,
                x_dest,
                cy,
                &archivo.destino,
                FontId::proportional(14.5),
                p.acento_texto,
                w_dest,
            );
            if !sin_tamano {
                pintor.text(
                    Pos2::new(rect.right() - 12.0, cy),
                    Align2::RIGHT_CENTER,
                    formatear_bytes(archivo.bytes),
                    FontId::proportional(13.0),
                    p.texto_suave,
                );
            }
            r.on_hover_text(format!("{}\nVa a: {}", archivo.origen, archivo.destino));
            None
        }
    }
}
