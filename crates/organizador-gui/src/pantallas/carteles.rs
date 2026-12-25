//! Lo que se cuenta en cualquier pantalla: qué se está haciendo y qué pasó.

use eframe::egui::{pos2, vec2, Align2, Area, Color32, Frame, Id, Order, Rect, Shadow, Ui};

use super::Luego;
use crate::modelo::carteles::{Cartel, Tono as DelCartel};
use crate::modelo::operacion::{Operacion, Que};
use crate::modelo::{Modelo, Seccion};
use crate::textos;
use crate::ui::{Aviso, Boton, Letra, Tema, Texto, Tono};

const ANCHO: f32 = 580.0;

/// Van abajo de la hoja, sin tapar el botón principal.
pub(super) fn mostrar(ui: &Ui, m: &Modelo, ventana: Rect, luego: &Luego) {
    let en_curso = m.operacion().filter(|o| !a_la_vista(m, o));
    if en_curso.is_none() && m.carteles().is_empty() {
        return;
    }
    let centro = pos2(
        (ventana.left() + 92.0 + ventana.right() - 18.0) / 2.0,
        ventana.bottom() - 72.0 - 28.0,
    );
    let ancho = ANCHO.min(ventana.width() - 92.0 - 18.0 - 40.0);
    Area::new(Id::unique("carteles"))
        .order(Order::Middle)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(centro)
        .constrain_to(ventana)
        .show(ui.ctx(), |ui| {
            ui.set_width(ancho);
            ui.spacing_mut().item_spacing = vec2(0.0, 10.0);
            for c in m.carteles() {
                sobre_todo(ui, |ui| un_cartel(ui, c, luego));
            }
            if let Some(o) = en_curso {
                sobre_todo(ui, |ui| avance(ui, m, o, luego));
            }
        });
}

/// Si la pantalla que se está mirando ya muestra cómo va.
fn a_la_vista(m: &Modelo, o: &Operacion) -> bool {
    match m.seccion() {
        Seccion::Ordenar => m.pestana().is_some_and(|p| o.es_de(p.id)),
        Seccion::Copias => matches!(o.que, Que::Apartar | Que::Papelera),
        _ => false,
    }
}

/// El fondo de lo que flota encima de la hoja.
fn sobre_todo(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    let t = Tema::de(ui);
    let sombra = Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(if t.oscuro { 110 } else { 46 }),
    };
    Frame::new()
        .fill(t.hoja)
        .corner_radius(14)
        .shadow(sombra)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            f(ui);
        });
}

fn un_cartel(ui: &mut Ui, c: &Cartel, luego: &Luego) {
    let tono = match c.tono {
        DelCartel::Bien => Tono::Bien,
        DelCartel::Nota => Tono::Nota,
        DelCartel::Aviso => Tono::Atencion,
        DelCartel::Mal => Tono::Mal,
    };
    let mut aviso = Aviso::nuevo(tono, c.texto.as_str()).cerrable();
    if !c.detalles.is_empty() {
        aviso = aviso.detalle(c.detalles.join("\n"));
    }
    let id = c.id;
    let cerrado = ui
        .push_id(id, |ui| {
            aviso.mostrar(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (texto, accion) in &c.botones {
                    if ui.add(Boton::nuevo(texto.as_str()).chico()).clicked() {
                        luego.accion(ui, accion);
                        luego.hacer(move |m| m.cerrar_cartel(id));
                    }
                }
            })
        })
        .inner;
    if cerrado {
        luego.hacer(move |m| m.cerrar_cartel(id));
    }
}

/// Cuánto va, con una barra: en esta pantalla no se ven los cuadraditos.
fn avance(ui: &mut Ui, m: &Modelo, o: &Operacion, luego: &Luego) {
    let t = Tema::de(ui);
    let texto = textos::operacion(o, m.ahora());
    Frame::new()
        .fill(t.campo)
        .corner_radius(14)
        .inner_margin(eframe::egui::Margin::symmetric(18, 14))
        .show(ui, |ui| {
            super::lugar::extremos(
                ui,
                40.0,
                |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        ui.add(Texto::nuevo(texto.titulo).letra(Letra::Fuerte));
                        let ancho = ui.available_width();
                        barra(ui, vec2(ancho, 6.0), o.fraccion());
                        if !texto.bajada.is_empty() {
                            ui.add(super::lugar::chica(texto.bajada));
                        }
                    });
                },
                |ui| {
                    let detener = Boton::nuevo("Detener").chico();
                    if ui.add_enabled(!o.deteniendo(), detener).clicked() {
                        luego.hacer(|m| m.detener());
                    }
                },
            );
        });
}

/// Una barra que se llena. Para quien no la ve, dice por dónde va.
pub(super) fn barra(ui: &mut Ui, tamano: eframe::egui::Vec2, cuanto: f32) {
    use eframe::egui::{Role, Sense, WidgetInfo};
    let (rect, r) = ui.allocate_exact_size(tamano, Sense::hover());
    let cuanto = cuanto.clamp(0.0, 1.0);
    r.widget_info(|| WidgetInfo {
        value: Some(f64::from(cuanto) * 100.0),
        ..WidgetInfo::new(Role::ProgressIndicator)
    });
    let t = Tema::de(ui);
    let radio = tamano.y / 2.0;
    ui.painter().rect_filled(rect, radio, t.linea);
    let lleno = (tamano.x * cuanto).max(tamano.y);
    ui.painter()
        .rect_filled(rect.with_max_x(rect.left() + lleno), radio, t.amarillo);
}
