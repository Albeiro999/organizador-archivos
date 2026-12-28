//! Los archivos que movió una operación, para encontrar uno o devolverlo sin deshacer el resto.

use eframe::egui::{Key, Modifiers, Rect, ScrollArea, Ui, Vec2};

use super::historial::{un_archivo, ANGOSTO};
use super::lugar::{abajo, cabecera, en, linea, margen};
use super::{Luego, Pantallas};
use crate::modelo::historial::Viendo;
use crate::modelo::Modelo;
use crate::textos;
use crate::ui::{Boton, BotonIcono, Icono, Texto};

/// Alto de un archivo, con su línea.
const FILA: f32 = 63.0;
/// Lo que crece si los botones van abajo.
const BOTONES_ABAJO: f32 = 38.0;

pub(super) fn mostrar(
    ui: &mut Ui,
    v: &Pantallas,
    m: &Modelo,
    d: &Viendo,
    hoja: Rect,
    luego: &Luego,
) {
    let filas = m.historial().filas.as_deref();
    let Some(r) = filas.and_then(|f| f.iter().find(|r| r.id == d.id)) else {
        return;
    };
    let nombre = m.nombre(std::path::Path::new(&r.raiz));
    let titulo = textos::detalle(r, &nombre, v.ahora);
    let zona = margen(hoja).with_min_y(hoja.top() + 22.0);
    let encima = v.hay_algo_encima(m);
    let volver = en(ui, zona, abajo(), |ui| {
        ui.shrink_clip_rect(hoja);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let b = ui.add(BotonIcono::nuevo(Icono::Izquierda, "Volver al historial"));
            let t = ui.add(Texto::nuevo("Volver al historial").suave());
            let escape = !encima && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            if b.clicked() || t.interact(eframe::egui::Sense::CLICK).clicked() || escape {
                luego.hacer(|m| m.dejar_de_ver());
            }
        });
        ui.min_rect().bottom()
    });
    let fin = cabecera(ui, zona.with_min_y(volver + 14.0), &titulo, |ui| {
        let b = Boton::nuevo("Deshacer").icono(Icono::Deshacer);
        if ui.add_enabled(m.operacion().is_none(), b).clicked() {
            let ids = vec![r.id.clone()];
            luego.hacer(move |m| m.pedir_deshacer(ids));
        }
    });
    let Some(archivos) = &d.archivos else {
        return;
    };
    // Hasta el borde de la hoja, y con la barra en el margen.
    let lista = zona
        .with_min_y(fin + 14.0)
        .with_max_x(hoja.right() - 6.0)
        .with_max_y(hoja.bottom());
    let sobra = lista.right() - zona.right();
    // La lista dibuja solo lo que se ve: necesita que todas las filas midan lo mismo.
    let angosta = zona.width() < ANGOSTO;
    let fila = FILA + if angosta { BOTONES_ABAJO } else { 0.0 };
    en(ui, lista, abajo(), |ui| {
        ScrollArea::vertical()
            .id_salt(("archivos de", &d.id))
            .auto_shrink(false)
            .show_rows(ui, fila, archivos.len(), |ui, rango| {
                ui.set_max_width(ui.available_width() - sobra);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                for x in &archivos[rango] {
                    ui.push_id(&x.archivo.ruta, |ui| {
                        let fin = ui.cursor().top() + fila - 1.0;
                        ui.add_space(12.0);
                        un_archivo(ui, m, x, None, angosta, luego);
                        ui.add_space(fin - ui.cursor().top());
                        linea(ui);
                    });
                }
            });
    });
}
