//! Una carpeta entre varias para elegir una sola.

use std::borrow::Cow;

use eframe::egui;
use egui::{pos2, vec2, Rect, Response, Role, Stroke, StrokeKind, Ui, Vec2, Widget, WidgetInfo};

use super::base::{apretable, pintar_renglon, toque, transicion, RAPIDO};
use super::bloques::cuadro_en;
use super::texto::cortar_al_final;
use crate::ui::foco;
use crate::ui::fuentes::Letra;
use crate::ui::tema::Tema;

/// Una carpeta de destino que se puede elegir: su cuadro y su nombre.
#[must_use = "hay que agregarla con ui.add(…)"]
pub struct OpcionCarpeta<'a> {
    nombre: Cow<'a, str>,
    elegida: bool,
    ancho: f32,
    con_tab: bool,
}

impl<'a> OpcionCarpeta<'a> {
    pub const ALTO: f32 = 42.0;

    pub fn nueva(nombre: impl Into<Cow<'a, str>>, elegida: bool, ancho: f32) -> Self {
        OpcionCarpeta {
            nombre: nombre.into(),
            elegida,
            ancho,
            con_tab: true,
        }
    }

    /// Si se llega con Tab. De todas, solo a la elegida; a las demás se va con las flechas.
    pub fn con_tab(mut self, con_tab: bool) -> Self {
        self.con_tab = con_tab;
        self
    }
}

impl Widget for OpcionCarpeta<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        const CUADRO: f32 = 26.0;
        const MARGEN: f32 = 8.0;
        let tamano = vec2(self.ancho, Self::ALTO);
        let (rect, r) = ui.allocate_exact_size(tamano, apretable(self.con_tab));
        foco::traer(ui, &r, rect);
        r.widget_info(|| {
            WidgetInfo::selected(
                Role::RadioButton,
                ui.is_enabled(),
                self.elegida,
                &*self.nombre,
            )
        });
        if !ui.is_rect_visible(rect) {
            return r;
        }
        let t = Tema::de(ui);
        let q = toque(ui, &r);
        let v = transicion(ui, r.id, self.elegida, RAPIDO);
        let p = ui.painter();
        p.rect_filled(rect, 10, t.campo.gamma_multiply(v.max(0.7 * q.encima)));
        if v > 0.0 {
            let borde = Stroke::new(2.0, t.tinta.gamma_multiply(v));
            p.rect_stroke(rect, 10, borde, StrokeKind::Inside);
        }
        let cuadro = Rect::from_center_size(
            pos2(rect.left() + MARGEN + CUADRO / 2.0, rect.center().y),
            Vec2::splat(CUADRO),
        );
        cuadro_en(p, t, cuadro, &self.nombre);
        let x = cuadro.right() + 10.0;
        let nombre = cortar_al_final(ui, &self.nombre, Letra::Cuerpo, rect.right() - x - MARGEN);
        let cortado = nombre.elided;
        pintar_renglon(p, &nombre, x, rect.center().y, Letra::Cuerpo, t.tinta);
        foco::anillo(ui, &r, rect, 10);
        if cortado {
            r.on_hover_text(self.nombre)
        } else {
            r
        }
    }
}
