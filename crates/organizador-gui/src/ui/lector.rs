//! Lo que un lector de pantalla necesita saber y egui no le dice solo.

use eframe::egui;
use egui::accesskit::{self, Orientation, Role};
use egui::{Context, FullOutput, Id, Rect, Response, Ui, WidgetInfo};

/// `r` es una entre varias cosas de las que se mira una: una pestaña, una carpeta de una lista.
/// Con `WidgetInfo::selected` se anunciaría como un botón que se prende y se apaga.
pub(crate) fn una_de_varias(r: &Response, rol: Role, elegida: bool, nombre: impl Fn() -> String) {
    r.widget_info(|| WidgetInfo::labeled(rol, r.enabled(), nombre()));
    r.ctx
        .accesskit_node_builder(r.id, |nodo| nodo.set_selected(elegida));
}

/// Dice qué es todo lo que se agrega en `ui`: la lista de pestañas, la de carpetas.
pub(crate) fn conjunto(ui: &Ui, rect: Rect, rol: Role, nombre: &str) {
    ui.accesskit_node_builder(ui.unique_id(), |nodo| {
        nodo.set_role(rol);
        nodo.set_label(nombre);
    });
    lugar(ui, ui.unique_id(), rect);
}

/// Dónde está lo que contiene a otros. egui lo dice solo de lo que se aprieta, y sin eso para el
/// sistema no está en ningún lado.
pub(crate) fn lugar(ctx: &Context, id: Id, rect: Rect) {
    ctx.accesskit_node_builder(id, |nodo| {
        nodo.set_bounds(accesskit::Rect {
            x0: rect.left().into(),
            y0: rect.top().into(),
            x1: rect.right().into(),
            y1: rect.bottom().into(),
        });
    });
}

/// Le pone nombre a las barras de desplazamiento, que las dibuja egui.
pub(super) struct Barras;

impl egui::Plugin for Barras {
    fn debug_name(&self) -> &'static str {
        "nombre de las barras de desplazamiento"
    }

    fn output_hook(&mut self, _ctx: &Context, salida: &mut FullOutput) {
        let Some(arbol) = &mut salida.platform_output.accesskit_update else {
            return;
        };
        for (_, nodo) in &mut arbol.nodes {
            if nodo.role() != Role::ScrollBar || nodo.label().is_some() {
                continue;
            }
            nodo.set_label("Barra de desplazamiento");
            let de_costado = nodo.bounds().is_some_and(|b| b.x1 - b.x0 > b.y1 - b.y0);
            nodo.set_orientation(if de_costado {
                Orientation::Horizontal
            } else {
                Orientation::Vertical
            });
        }
    }
}
