//! Menús: los que cuelgan de un botón y los del botón derecho.

use std::borrow::Cow;

use eframe::egui;
use egui::{
    pos2, vec2, Id, Popup, PopupCloseBehavior, RectAlign, Response, Role, Sense, Ui, Widget,
    WidgetInfo,
};

use super::base::{pintar_renglon, renglon, transicion, RAPIDO};
use super::botones::Boton;
use crate::ui::foco;
use crate::ui::fuentes::Letra;
use crate::ui::iconos::{self, Icono};
use crate::ui::tema::Tema;

/// Un botón que abre un menú.
///
/// ```ignore
/// Desplegable::nuevo("Por tipo").mostrar(ui, |ui| {
///     if ui.add(ItemMenu::nuevo("Por fecha")).clicked() { … }
/// });
/// ```
#[must_use = "hay que llamar a mostrar(…) o a elegir(…)"]
pub struct Desplegable<'a> {
    boton: Boton<'a>,
    nombre: Option<Cow<'a, str>>,
}

impl<'a> Desplegable<'a> {
    pub fn nuevo(texto: impl Into<Cow<'a, str>>) -> Self {
        Desplegable {
            boton: Boton::nuevo(texto),
            nombre: None,
        }
    }

    pub fn icono(mut self, icono: Icono) -> Self {
        self.boton = self.boton.icono(icono);
        self
    }

    pub fn chico(mut self) -> Self {
        self.boton = self.boton.chico();
        self
    }

    /// Qué se elige, para el lector de pantalla: «Cómo ordenar», y el botón dice «Por tipo».
    pub fn nombre(mut self, nombre: impl Into<Cow<'a, str>>) -> Self {
        self.nombre = Some(nombre.into());
        self
    }

    /// Muestra el botón y, si está abierto, el menú con lo que agregue `contenido`.
    pub fn mostrar(mut self, ui: &mut Ui, contenido: impl FnOnce(&mut Ui)) -> Response {
        let abierto = esta_abierto(ui, ui.next_auto_id());
        self.boton.abierto = Some(abierto);
        let texto = self.boton.texto.clone();
        let r = ui.add(self.boton);
        if let Some(nombre) = &self.nombre {
            let dicho = format!("{nombre}: {texto}");
            r.widget_info(|| WidgetInfo::labeled(Role::Button, r.enabled(), &dicho));
        }
        menu(&r, contenido);
        r
    }

    /// Para elegir uno entre varios valores. Devuelve si cambió.
    pub fn elegir<T: PartialEq + Copy>(
        self,
        ui: &mut Ui,
        valor: &mut T,
        opciones: &[(T, &str)],
    ) -> bool {
        let antes = *valor;
        self.mostrar(ui, |ui| {
            for (v, texto) in opciones {
                if ui
                    .add(ItemMenu::nuevo(*texto).elegido(antes == *v))
                    .clicked()
                {
                    *valor = *v;
                }
            }
        });
        *valor != antes
    }
}

/// Le cuelga un menú a un botón: se abre al apretarlo y se cierra al elegir, con Escape o al
/// apretar afuera. Para [`super::BotonIcono`]; el que lleva texto es [`Desplegable`].
pub fn menu(r: &Response, contenido: impl FnOnce(&mut Ui)) {
    let popup = Popup::menu(r);
    // Cuelga del borde que le deja más lugar.
    let popup = if r.rect.center().x > r.ctx.content_rect().center().x {
        popup.align(RectAlign::BOTTOM_END)
    } else {
        popup
    };
    let abierto = esta_abierto(&r.ctx, r.id);
    r.ctx.accesskit_node_builder(r.id, |nodo| {
        nodo.set_has_popup(egui::accesskit::HasPopup::Menu);
        nodo.set_expanded(abierto);
    });
    mostrar(popup.gap(6.0), r, r.rect.width() - 12.0, contenido);
}

/// El menú del botón derecho sobre `r`, al lado del puntero. Siempre tiene que haber otra forma
/// de llegar a lo mismo: no todos saben que está.
pub fn menu_derecho(r: &Response, contenido: impl FnOnce(&mut Ui)) {
    mostrar(Popup::context_menu(r), r, 0.0, contenido);
}

/// Si está abierto el menú del botón `id`.
pub(super) fn esta_abierto(ctx: &egui::Context, id: Id) -> bool {
    Popup::is_id_open(ctx, id.with("popup"))
}

fn mostrar(popup: Popup<'_>, r: &Response, ancho: f32, contenido: impl FnOnce(&mut Ui)) {
    let ctx = &r.ctx;
    let id = popup.get_id();
    let antes = ctx.read_response(id).is_some();
    let con_teclado = foco::con_teclado(ctx);
    if !antes && popup.is_open() && con_teclado {
        ctx.data_mut(|d| d.insert_temp(al_primero(), true));
    }
    popup
        .close_behavior(PopupCloseBehavior::CloseOnClick)
        .show(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
            ui.set_min_width(ancho);
            contenido(ui);
        });
    // Al cerrarse se sigue desde donde se estaba.
    if antes && con_teclado && !Popup::is_id_open(ctx, id) {
        r.request_focus();
    }
}

/// Donde se anota que el menú se abrió con el teclado y le toca el foco al primer renglón.
fn al_primero() -> Id {
    Id::unique("organizador::foco_al_primero_del_menu")
}

/// Un renglón de un menú.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct ItemMenu<'a> {
    texto: Cow<'a, str>,
    detalle: Option<Cow<'a, str>>,
    icono: Option<Icono>,
    elegido: Option<bool>,
    peligro: bool,
}

impl<'a> ItemMenu<'a> {
    pub fn nuevo(texto: impl Into<Cow<'a, str>>) -> Self {
        ItemMenu {
            texto: texto.into(),
            detalle: None,
            icono: None,
            elegido: None,
            peligro: false,
        }
    }

    pub fn icono(mut self, icono: Icono) -> Self {
        self.icono = Some(icono);
        self
    }

    /// Una aclaración debajo del texto.
    pub fn detalle(mut self, detalle: impl Into<Cow<'a, str>>) -> Self {
        self.detalle = Some(detalle.into());
        self
    }

    /// Para menús donde se elige uno: el elegido lleva una tilde.
    pub fn elegido(mut self, elegido: bool) -> Self {
        self.elegido = Some(elegido);
        self
    }

    /// En rojo: saca o borra algo.
    pub fn peligro(mut self) -> Self {
        self.peligro = true;
        self
    }

    /// Una línea que separa grupos de renglones.
    pub fn separador(ui: &mut Ui) {
        // Al medir no pide lugar: el ancho del menú lo ponen los renglones.
        let ancho = if ui.is_sizing_pass() {
            0.0
        } else {
            ui.available_width()
        };
        let (rect, _) = ui.allocate_exact_size(vec2(ancho, 11.0), Sense::hover());
        let linea = Tema::de(ui).linea;
        ui.painter().hline(
            rect.x_range(),
            rect.center().y,
            egui::Stroke::new(1.0, linea),
        );
    }
}

impl Widget for ItemMenu<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        const MARGEN: f32 = 10.0;
        const ICONO: f32 = 18.0;
        const ALTO: f32 = 38.0;
        let t = Tema::de(ui);
        let galley = renglon(ui, &self.texto, Letra::Cuerpo);
        let detalle = self
            .detalle
            .as_ref()
            .map(|d| renglon(ui, d, Letra::Detalle));
        let columna = if self.icono.is_some() || self.elegido.is_some() {
            ICONO + 10.0
        } else {
            0.0
        };
        let texto = galley
            .size()
            .x
            .max(detalle.as_ref().map_or(0.0, |d| d.size().x));
        let alto = ALTO + detalle.as_ref().map_or(0.0, |d| d.size().y);
        // El ancho lo pone el renglón más largo; los demás lo acompañan.
        let mut ancho = 2.0 * MARGEN + columna + texto + 6.0;
        if !ui.is_sizing_pass() {
            ancho = ancho.max(ui.available_width());
        }
        let (rect, r) = ui.allocate_exact_size(vec2(ancho, alto), Sense::click());
        r.widget_info(|| match self.elegido {
            Some(e) => WidgetInfo::selected(Role::MenuItemRadio, ui.is_enabled(), e, &*self.texto),
            None => WidgetInfo::labeled(Role::MenuItem, ui.is_enabled(), &*self.texto),
        });
        if let Some(d) = &self.detalle {
            ui.accesskit_node_builder(r.id, |nodo| nodo.set_description(&**d));
        }
        if r.enabled()
            && !ui.is_sizing_pass()
            && ui
                .data_mut(|d| d.remove_temp::<bool>(al_primero()))
                .is_some()
        {
            r.request_focus();
        }
        if ui.is_rect_visible(rect) {
            let encima = transicion(
                ui,
                r.id.with("encima"),
                r.enabled() && (r.hovered() || r.has_focus()),
                RAPIDO,
            );
            let color = if self.peligro { t.mal } else { t.tinta };
            let fondo = if self.peligro {
                t.mal_suave
            } else {
                t.encima(t.campo, 0.03)
            };
            let p = ui.painter();
            p.rect_filled(rect, 8, fondo.gamma_multiply(encima));
            let centro = rect.top() + ALTO / 2.0;
            let c = pos2(rect.left() + MARGEN + ICONO / 2.0, centro);
            match (self.icono, self.elegido) {
                (_, Some(true)) => iconos::pintar_en(p, c, 16.0, Icono::Tilde, color),
                (Some(i), _) => iconos::pintar_en(p, c, ICONO, i, color),
                _ => {}
            }
            let x = rect.left() + MARGEN + columna;
            pintar_renglon(p, &galley, x, centro, Letra::Cuerpo, color);
            if let Some(d) = detalle {
                pintar_renglon(p, &d, x, centro + 19.0, Letra::Detalle, t.suave);
            }
            foco::anillo_adentro(ui, &r, rect, 8);
        }
        // Con el mouse lo cierra egui; con el teclado o un lector de pantalla, esto.
        if r.clicked() {
            ui.close();
        }
        r
    }
}
