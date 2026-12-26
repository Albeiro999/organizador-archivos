//! El foco se marca solo cuando se está usando el teclado: con el mouse sería ruido.

use eframe::egui;
use egui::{
    Context, CornerRadius, Event, EventFilter, Id, Key, Modifiers, Rect, Response, Stroke,
    StrokeKind, Ui,
};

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

/// Trae a la vista lo que acaba de recibir el foco. `rect`: lo que hay que ver entero.
///
/// Va en cuanto se tiene la respuesta, antes de fijarse si se ve: justamente puede no verse.
pub(crate) fn traer(ui: &Ui, r: &Response, rect: Rect) {
    if r.gained_focus() && con_teclado(ui.ctx()) && !ui.clip_rect().contains_rect(rect) {
        ui.scroll_to_rect(rect.expand(6.0), None);
    }
}

/// Lleva el foco a algo que ya se dibujó en este cuadro y lo trae a la vista: para el próximo ya
/// lo tenía, y [`traer`] no se entera.
pub(crate) fn llevar(ui: &Ui, id: Id) {
    ui.memory_mut(|m| m.request_focus(id));
    if let Some(r) = ui.ctx().read_response(id) {
        ui.scroll_to_rect(r.rect.expand(6.0), None);
    }
}

/// De a cuánto se mueve cada tecla en una lista.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pasos {
    /// Las flechas de arriba y abajo.
    pub fila: usize,
    /// Las de los costados. Con 0 no son de la lista.
    pub costado: usize,
    /// Re Pág y Av Pág.
    pub pagina: usize,
}

/// Adónde se quiere ir con las flechas en una lista de `total`, si lo que tiene el foco es `id`,
/// que está en la posición `actual`. Inicio y Fin van a las puntas.
///
/// A una lista se entra con Tab una sola vez y adentro se anda con las flechas; si no, para salir
/// de una con mil archivos habría que apretar Tab mil veces.
pub(crate) fn flechas(ui: &Ui, id: Id, actual: usize, total: usize, pasos: Pasos) -> Option<usize> {
    if total == 0 || !ui.memory(|m| m.has_focus(id)) {
        return None;
    }
    let filtro = EventFilter {
        vertical_arrows: true,
        horizontal_arrows: pasos.costado > 0,
        ..Default::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(id, filtro));
    let nueva = ui.input_mut(|i| {
        let mut veces = |t| i.count_and_consume_key(Modifiers::NONE, t) as isize;
        if veces(Key::Home) > 0 {
            return 0;
        }
        if veces(Key::End) > 0 {
            return isize::MAX;
        }
        let mut cuanto = pasos.fila as isize * (veces(Key::ArrowDown) - veces(Key::ArrowUp))
            + pasos.pagina as isize * (veces(Key::PageDown) - veces(Key::PageUp));
        if pasos.costado > 0 {
            cuanto += pasos.costado as isize * (veces(Key::ArrowRight) - veces(Key::ArrowLeft));
        }
        (actual as isize).saturating_add(cuanto)
    });
    let nueva = nueva.clamp(0, total as isize - 1) as usize;
    (nueva != actual).then_some(nueva)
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
