//! Lo que comparten los componentes: tiempos, cómo responden al mouse y el texto de un renglón.

use std::sync::Arc;

use eframe::egui;
use egui::emath::easing;
use egui::epaint::TextShape;
use egui::text::LayoutJob;
use egui::{pos2, Color32, Galley, Id, Key, Painter, Rect, Response, Ui, Vec2};

use crate::ui::fuentes::Letra;

/// Pasar por encima y apretar.
pub(crate) const RAPIDO: f32 = 0.12;
/// Interruptores y segmentos.
pub(crate) const MEDIO: f32 = 0.16;

/// Lo menos que puede medir algo en lo que se hace clic.
pub(crate) const BLANCO: f32 = 28.0;

/// De 0 a 1 mientras `valor` pasa a ser verdadero, y al revés. Sin animaciones, salta.
pub(crate) fn transicion(ui: &Ui, id: Id, valor: bool, segundos: f32) -> f32 {
    let segundos = if crate::ui::animado(ui) {
        segundos
    } else {
        0.0
    };
    ui.animate_bool_with_time_and_easing(id, valor, segundos, easing::cubic_out)
}

/// Cómo se está usando algo que se puede apretar, de 0 a 1.
pub(crate) struct Toque {
    pub encima: f32,
    pub apretado: f32,
}

pub(crate) fn toque(ui: &Ui, r: &Response) -> Toque {
    let apretado = r.is_pointer_button_down_on()
        || (r.has_focus() && ui.input(|i| i.key_down(Key::Space) || i.key_down(Key::Enter)));
    Toque {
        encima: transicion(ui, r.id.with("encima"), r.hovered() && r.enabled(), RAPIDO),
        apretado: transicion(ui, r.id.with("apretado"), apretado && r.enabled(), RAPIDO),
    }
}

/// Un renglón de texto, sin color todavía.
pub(crate) fn renglon(ui: &Ui, texto: &str, letra: Letra) -> Arc<Galley> {
    let job = LayoutJob {
        break_on_newline: false,
        ..LayoutJob::single_section(texto.to_owned(), letra.formato(Color32::PLACEHOLDER))
    };
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Texto que ocupa los renglones que haga falta en `ancho`.
pub(crate) fn parrafo(ui: &Ui, texto: &str, letra: Letra, ancho: f32, alto: f32) -> Arc<Galley> {
    let mut formato = letra.formato(Color32::PLACEHOLDER);
    formato.line_height = Some(alto * letra.tamano());
    let mut job = LayoutJob::single_section(texto.to_owned(), formato);
    job.wrap.max_width = ancho;
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Dibuja un renglón desde `x`, con las mayúsculas centradas en la altura `centro`.
///
/// Se redondea la línea de base y no la caja: es lo que hace que el texto quede de verdad en el
/// medio de un botón, y siempre a la misma altura que el de al lado.
pub(crate) fn pintar_renglon(
    p: &Painter,
    galley: &Arc<Galley>,
    x: f32,
    centro: f32,
    letra: Letra,
    color: Color32,
) {
    let Some(fila) = galley.rows.first() else {
        return;
    };
    let base = fila.pos.y + fila.glyphs.first().map_or(0.0, |g| g.pos.y);
    let pixel = 1.0 / p.pixels_per_point();
    let y = ((centro + letra.mayuscula() / 2.0) / pixel).round() * pixel - base;
    p.add(TextShape::new(pos2(x, y), galley.clone(), color));
}

/// El rectángulo donde se hace clic: el que se ve, estirado hasta [`BLANCO`] si es más chico.
pub(crate) fn blanco(rect: Rect) -> Rect {
    let falta = (Vec2::splat(BLANCO) - rect.size()).max(Vec2::ZERO) / 2.0;
    rect.expand2(falta)
}
