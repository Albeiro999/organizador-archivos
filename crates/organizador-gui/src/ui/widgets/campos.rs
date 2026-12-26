//! Donde se escribe: el buscador y los campos de texto.

use std::borrow::Cow;

use eframe::egui;
use egui::{
    pos2, vec2, CornerRadius, Frame, Id, Key, Margin, Rect, Response, Role, Sense, Stroke,
    StrokeKind, TextEdit, TextWrapMode, Ui, UiBuilder, Widget,
};

use super::base::{pintar_renglon, renglon, transicion, RAPIDO};
use super::botones::BotonIcono;
use super::texto::Texto;
use crate::ui::foco;
use crate::ui::fuentes::Letra;
use crate::ui::iconos::{self, Icono};
use crate::ui::tema::{mezclar, Tema};

/// Un buscador: ícono, texto y un botón para borrar cuando hay algo escrito. Escape también
/// borra. La respuesta es la del campo: `changed()` dice si cambió lo que se busca.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct Buscador<'a> {
    texto: &'a mut String,
    ayuda: Cow<'a, str>,
    grande: bool,
    ancho: Option<f32>,
}

impl<'a> Buscador<'a> {
    /// `ayuda`: qué se puede buscar. Se ve mientras está vacío.
    pub fn nuevo(texto: &'a mut String, ayuda: impl Into<Cow<'a, str>>) -> Self {
        Buscador {
            texto,
            ayuda: ayuda.into(),
            grande: false,
            ancho: None,
        }
    }

    /// Para cuando es lo principal de la pantalla.
    pub fn grande(mut self) -> Self {
        self.grande = true;
        self
    }

    /// Si no se dice, todo el disponible.
    pub fn ancho(mut self, ancho: f32) -> Self {
        self.ancho = Some(ancho);
        self
    }
}

impl Widget for Buscador<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (alto, letra, lado) = if self.grande {
            (52.0, Letra::BuscadorGrande, 20.0)
        } else {
            (42.0, Letra::Cuerpo, 16.0)
        };
        let caja = Caja {
            alto,
            letra,
            margen: 14.0,
            icono: Some((Icono::Buscar, lado)),
            ayuda: &self.ayuda,
            nombre: &self.ayuda,
            ancho: self.ancho,
            mal: false,
            borrable: true,
            rol: Role::SearchInput,
        };
        caja.mostrar(ui, self.texto)
    }
}

/// Un campo de texto con su etiqueta arriba y, si hace falta, el error abajo.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct Campo<'a> {
    texto: &'a mut String,
    etiqueta: Cow<'a, str>,
    ayuda: Cow<'a, str>,
    nota: Cow<'a, str>,
    error: Option<Cow<'a, str>>,
    ancho: Option<f32>,
}

impl<'a> Campo<'a> {
    pub fn nuevo(texto: &'a mut String, etiqueta: impl Into<Cow<'a, str>>) -> Self {
        Campo {
            texto,
            etiqueta: etiqueta.into(),
            ayuda: "".into(),
            nota: "".into(),
            error: None,
            ancho: None,
        }
    }

    /// Un ejemplo de lo que va, que se ve mientras está vacío.
    pub fn ayuda(mut self, ayuda: impl Into<Cow<'a, str>>) -> Self {
        self.ayuda = ayuda.into();
        self
    }

    /// La aclaración que va cerca del campo. No la muestra: es para que el lector de pantalla la
    /// diga al llegar.
    pub fn nota(mut self, nota: impl Into<Cow<'a, str>>) -> Self {
        self.nota = nota.into();
        self
    }

    /// Qué está mal y cómo se arregla.
    pub fn error(mut self, error: Option<impl Into<Cow<'a, str>>>) -> Self {
        self.error = error.map(Into::into);
        self
    }

    /// Si no se dice, todo el disponible.
    pub fn ancho(mut self, ancho: f32) -> Self {
        self.ancho = Some(ancho);
        self
    }
}

impl Widget for Campo<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add(Texto::nuevo(&*self.etiqueta).letra(Letra::ChicaMedia));
            let caja = Caja {
                alto: 42.0,
                letra: Letra::Cuerpo,
                margen: 14.0,
                icono: None,
                ayuda: &self.ayuda,
                nombre: &self.etiqueta,
                ancho: self.ancho,
                mal: self.error.is_some(),
                borrable: false,
                rol: Role::TextInput,
            };
            let r = caja.mostrar(ui, self.texto);
            if let Some(error) = &self.error {
                let mal = Tema::de(ui).mal;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    // Si no, un error largo corre lo que está al lado del campo.
                    ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                    let renglon = vec2(16.0, Letra::Chica.renglon().unwrap_or(19.0));
                    let (rect, _) = ui.allocate_exact_size(renglon, Sense::hover());
                    iconos::pintar(ui.painter(), rect, Icono::Alerta, mal);
                    ui.add(Texto::nuevo(&**error).letra(Letra::Chica).color(mal));
                });
                ui.accesskit_node_builder(r.id, |nodo| {
                    nodo.set_invalid(egui::accesskit::Invalid::True);
                    nodo.set_description(&**error);
                });
            } else if !self.nota.is_empty() {
                ui.accesskit_node_builder(r.id, |nodo| nodo.set_description(&*self.nota));
            }
            r
        })
        .inner
    }
}

/// La caja que comparten el buscador y los campos.
struct Caja<'a> {
    alto: f32,
    letra: Letra,
    margen: f32,
    icono: Option<(Icono, f32)>,
    ayuda: &'a str,
    nombre: &'a str,
    ancho: Option<f32>,
    mal: bool,
    borrable: bool,
    rol: Role,
}

impl Caja<'_> {
    fn mostrar(self, ui: &mut Ui, texto: &mut String) -> Response {
        const AIRE: f32 = 10.0;
        let t = Tema::de(ui);
        let ancho = self
            .ancho
            .unwrap_or(f32::INFINITY)
            .min(ui.available_width());
        let (rect, fondo) = ui.allocate_exact_size(vec2(ancho, self.alto), Sense::CLICK);
        let id: Id = fondo.id.with("texto");

        // Escape borra lo escrito y se puede seguir escribiendo. Para cuando esto se dibuja, egui
        // ya sacó el foco.
        let mut borrado = false;
        let escribiendo = ui.memory(|m| m.had_focus_last_frame(id));
        if escribiendo && self.borrable && !texto.is_empty() {
            borrado = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
            if borrado {
                ui.memory_mut(|m| m.request_focus(id));
            }
        }
        let con_foco = ui.memory(|m| m.has_focus(id));

        let radio = CornerRadius::same(11);
        let marcado = transicion(ui, id.with("foco"), con_foco, RAPIDO);
        let p = ui.painter();
        p.rect_filled(rect, radio, t.campo);
        let encima = transicion(ui, id.with("encima"), fondo.contains_pointer(), RAPIDO);
        if self.mal || marcado > 0.0 || encima > 0.0 {
            // Escribiendo, el borde se ve siempre: dice adónde va lo que se teclea.
            let reposo = if self.mal {
                t.mal
            } else {
                t.control.gamma_multiply(0.7 * encima)
            };
            p.rect_stroke(
                rect,
                radio,
                Stroke::new(1.4 + 0.6 * marcado, mezclar(reposo, t.tinta, marcado)),
                StrokeKind::Inside,
            );
        }

        let mut x = rect.left() + self.margen;
        if let Some((icono, lado)) = self.icono {
            let centro = pos2(x + lado / 2.0, rect.center().y);
            iconos::pintar_en(ui.painter(), centro, lado, icono, t.suave);
            x += lado + AIRE;
        }
        let hay_boton = self.borrable && !texto.is_empty() && !borrado;
        let fin = if hay_boton {
            rect.right() - 7.0 - 28.0 - 4.0
        } else {
            rect.right() - self.margen
        };

        if borrado {
            texto.clear();
        }
        if texto.is_empty() && !self.ayuda.is_empty() {
            let galley = renglon(ui, self.ayuda, self.letra);
            let p = ui.painter().with_clip_rect(
                Rect::from_x_y_ranges(x..=fin, rect.y_range()).intersect(ui.clip_rect()),
            );
            pintar_renglon(&p, &galley, x, rect.center().y, self.letra, t.suave);
        }

        let fuente = self.letra.fuente();
        let fila = ui.fonts_mut(|f| f.row_height(&fuente));
        let zona = Rect::from_center_size(
            pos2((x + fin) / 2.0, rect.center().y),
            vec2((fin - x).max(24.0), fila),
        );
        let mut r = ui.new_child(UiBuilder::new().max_rect(zona)).add(
            TextEdit::singleline(texto)
                .id(id)
                .frame(Frame::NONE)
                .margin(Margin::ZERO)
                .desired_width(zona.width())
                .font(fuente)
                .text_color(t.tinta),
        );
        foco::traer(ui, &r, rect);
        // En cualquier parte de la caja se empieza a escribir.
        if fondo.clicked() {
            r.request_focus();
        }
        if hay_boton {
            let zona = Rect::from_center_size(
                pos2(rect.right() - 7.0 - 14.0, rect.center().y),
                vec2(28.0, 28.0),
            );
            let boton = BotonIcono::nuevo(Icono::Cerrar, "Borrar lo escrito")
                .chico()
                .suave();
            if ui.place(zona, boton).clicked() {
                texto.clear();
                borrado = true;
                r.request_focus();
            }
        }
        if borrado {
            r.mark_changed();
        }
        ui.accesskit_node_builder(r.id, |nodo| {
            nodo.set_role(self.rol);
            nodo.set_label(self.nombre);
            if !self.ayuda.is_empty() {
                nodo.set_placeholder(self.ayuda);
            }
        });
        r
    }
}
