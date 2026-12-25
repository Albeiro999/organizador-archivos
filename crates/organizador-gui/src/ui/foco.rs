//! El foco se marca solo cuando se está usando el teclado: con el mouse sería ruido.

use eframe::egui;
use egui::{Context, CornerRadius, Event, Id, Key, Rect, Response, Stroke, StrokeKind, Ui};

use super::tema::Tema;

fn id() -> Id {
    Id::unique("organizador::se_usa_el_teclado")
}

/// Recuerda si lo último que se usó fue el teclado o el mouse.
pub(super) struct Teclado;

impl egui::Plugin for Teclado {
    fn debug_name(&self) -> &'static str {
        "foco del teclado"
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        let ultimo = ui.input_mut(|i| {
            // Dejar apretado Enter no puede volver a apretar un botón, y menos el del diálogo
            // que se acaba de abrir. Lo que se escribe en un campo va por otro evento.
            i.events.retain(|e| {
                !matches!(
                    e,
                    Event::Key {
                        key: Key::Enter | Key::Space,
                        pressed: true,
                        repeat: true,
                        ..
                    }
                )
            });
            i.events.iter().rev().find_map(|e| match e {
                Event::Key {
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.command && !modifiers.alt => Some(true),
                Event::AccessKitActionRequest(_) => Some(true),
                Event::PointerButton { pressed: true, .. } | Event::Touch { .. } => Some(false),
                _ => None,
            })
        });
        if let Some(teclado) = ultimo {
            ui.data_mut(|d| d.insert_temp(id(), teclado));
        }
    }
}

/// Si lo último que se usó fue el teclado (o un lector de pantalla).
pub(crate) fn con_teclado(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp(id())).unwrap_or(false)
}

/// Si hay que marcar que `r` tiene el foco.
pub(crate) fn visible(r: &Response) -> bool {
    r.has_focus() && con_teclado(&r.ctx)
}

/// Marca del foco: 2 px de tinta, separados 2 px de `rect`. No hace nada si no corresponde.
pub(crate) fn anillo(ui: &Ui, r: &Response, rect: Rect, radio: impl Into<CornerRadius>) {
    if visible(r) {
        // Lo que está contra el borde de una zona con desplazamiento no la pierde.
        let p = ui.painter().with_clip_rect(ui.clip_rect().expand(4.0));
        p.rect_stroke(
            rect.expand(2.0),
            radio.into() + CornerRadius::same(2),
            Stroke::new(2.0, Tema::de(ui).tinta),
            StrokeKind::Outside,
        );
    }
}

/// Lo mismo, por dentro: para filas que ocupan todo el ancho.
pub(crate) fn anillo_adentro(ui: &Ui, r: &Response, rect: Rect, radio: impl Into<CornerRadius>) {
    if visible(r) {
        ui.painter().rect_stroke(
            rect,
            radio,
            Stroke::new(2.0, Tema::de(ui).tinta),
            StrokeKind::Inside,
        );
    }
}
