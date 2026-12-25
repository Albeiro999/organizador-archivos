//! El riel de la izquierda y las pestañas de las carpetas.

use std::borrow::Cow;

use eframe::egui;
use egui::{
    pos2, vec2, CornerRadius, Key, Rect, Response, Role, Sense, Ui, Vec2, Widget, WidgetInfo,
};

use super::base::{pintar_renglon, renglon, toque, transicion, RAPIDO};
use super::botones::BotonIcono;
use super::texto::cortar_en_el_medio;
use crate::ui::foco;
use crate::ui::fuentes::Letra;
use crate::ui::iconos::{self, Icono};
use crate::ui::tema::{mezclar, Tema};

/// Una parte del programa en el riel.
#[derive(Debug, Clone, Copy)]
pub struct ItemRiel<'a, T> {
    pub parte: T,
    pub icono: Icono,
    pub nombre: &'a str,
}

/// El riel de la izquierda: el logo, las partes del programa y, abajo, los ajustes.
///
/// Ocupa todo el alto disponible y [`Riel::ANCHO`] puntos.
#[must_use = "hay que llamar a mostrar(…)"]
pub struct Riel<'a, T> {
    arriba: &'a [ItemRiel<'a, T>],
    abajo: &'a [ItemRiel<'a, T>],
}

impl<'a, T: PartialEq + Copy> Riel<'a, T> {
    pub const ANCHO: f32 = 92.0;

    pub fn nuevo(arriba: &'a [ItemRiel<'a, T>], abajo: &'a [ItemRiel<'a, T>]) -> Self {
        Riel { arriba, abajo }
    }

    /// Devuelve la parte que se apretó, si se apretó alguna.
    pub fn mostrar(self, ui: &mut Ui, abierta: T) -> Option<T> {
        const LOGO: Vec2 = vec2(46.0, 40.0);
        const AIRE: f32 = 6.0;
        /// Hasta dónde llega el logo, con su aire, y dónde empieza todo si no va.
        const CON_LOGO: f32 = 76.0;
        const SIN_LOGO: f32 = 8.0;
        const ABAJO: f32 = 14.0;
        let zona = Rect::from_min_size(
            ui.available_rect_before_wrap().min,
            vec2(Self::ANCHO, ui.available_height()),
        );
        ui.advance_cursor_after_rect(zona);
        // En una ventana baja primero cede el aire y después el logo: las partes del programa
        // tienen que entrar todas, que entre ellas está cómo volver a achicar la letra.
        let alto = alto_riel(ui);
        let cuantas = (self.arriba.len() + self.abajo.len()) as f32;
        let queda = zona.height() - cuantas * alto;
        let con_logo = queda >= CON_LOGO;
        let desde = if con_logo { CON_LOGO } else { SIN_LOGO };
        let aire = ((queda - desde) / (cuantas + 1.0)).clamp(0.0, AIRE);
        let al_borde = (queda - desde - cuantas * aire).clamp(0.0, ABAJO);
        if con_logo {
            let logo = Rect::from_min_size(
                pos2(zona.center().x - LOGO.x / 2.0, zona.top() + 18.0),
                LOGO,
            );
            iconos::logo(ui.painter(), logo);
        }

        let mut elegida = None;
        let mut item = |ui: &mut Ui, i: &ItemRiel<'_, T>, y: f32| {
            if boton_riel(ui, i.icono, i.nombre, i.parte == abierta, zona, y).clicked() {
                elegida = Some(i.parte);
            }
        };
        let mut y = zona.top() + desde + aire;
        for i in self.arriba {
            item(ui, i, y);
            y += alto + aire;
        }
        // Abajo de todo, salvo que la ventana sea tan baja que se encimaría.
        let n = self.abajo.len() as f32;
        let mut y = y.max(zona.bottom() - al_borde - n * alto - (n - 1.0) * aire);
        for i in self.abajo {
            item(ui, i, y);
            y += alto + aire;
        }
        elegida
    }
}

const PASTILLA: Vec2 = vec2(52.0, 28.0);

fn alto_riel(ui: &Ui) -> f32 {
    7.0 + PASTILLA.y + 4.0 + super::texto::alto_de(ui, Letra::Riel) + 6.0
}

fn boton_riel(
    ui: &mut Ui,
    icono: Icono,
    nombre: &str,
    abierta: bool,
    zona: Rect,
    y: f32,
) -> Response {
    let rect = Rect::from_min_size(pos2(zona.center().x - 40.0, y), vec2(80.0, alto_riel(ui)));
    let r = ui.interact(rect, ui.scope_id().with(("riel", nombre)), Sense::click());
    foco::traer(ui, &r, rect);
    r.widget_info(|| WidgetInfo::selected(Role::Tab, ui.is_enabled(), abierta, nombre));
    if !ui.is_rect_visible(rect) {
        return r;
    }
    let t = Tema::de(ui);
    let q = toque(ui, &r);
    let v = transicion(ui, r.id, abierta, RAPIDO);
    let pastilla = Rect::from_min_size(pos2(zona.center().x - PASTILLA.x / 2.0, y + 7.0), PASTILLA);
    let p = ui.painter();
    if v < 1.0 && q.encima > 0.0 {
        let fondo = t.encima(t.mesa, 0.09).gamma_multiply(q.encima);
        p.rect_filled(pastilla, CornerRadius::same(14), fondo);
    }
    if v > 0.0 {
        // La pastilla crece desde el medio.
        let ancho = PASTILLA.x * (0.6 + 0.4 * v);
        p.rect_filled(
            Rect::from_center_size(pastilla.center(), vec2(ancho, PASTILLA.y)),
            CornerRadius::same(14),
            t.amarillo.gamma_multiply(v),
        );
    }
    let reposo = mezclar(t.suave, t.tinta, q.encima);
    iconos::pintar_en(
        p,
        pastilla.center(),
        20.0,
        icono,
        mezclar(reposo, t.sobre_amarillo, v),
    );
    let letra = if abierta {
        Letra::RielElegido
    } else {
        Letra::Riel
    };
    let galley = renglon(ui, nombre, letra);
    let alto = galley.size().y;
    pintar_renglon(
        p,
        &galley,
        zona.center().x - galley.size().x / 2.0,
        pastilla.bottom() + 4.0 + alto / 2.0,
        letra,
        mezclar(reposo, t.tinta, v),
    );
    foco::anillo(ui, &r, pastilla, 14);
    r
}

/// La pestaña de una carpeta, con cuántos archivos sueltos tiene.
///
/// Van en una fila de 44 de alto pegada a la hoja: `ui.horizontal` con alineación abajo.
#[must_use = "hay que llamar a mostrar(…)"]
pub struct Pestana<'a> {
    nombre: Cow<'a, str>,
    cantidad: Option<Cow<'a, str>>,
    icono: Option<(Icono, egui::Color32)>,
    elegida: bool,
    cerrable: bool,
}

/// Lo que se hizo con una pestaña.
pub struct RespuestaPestana {
    pub respuesta: Response,
    /// Se pidió sacarla: con su botón, con el del medio del mouse o con Suprimir.
    pub cerrar: bool,
}

impl RespuestaPestana {
    pub fn clicked(&self) -> bool {
        self.respuesta.clicked()
    }
}

impl<'a> Pestana<'a> {
    /// Alto de la fila de pestañas.
    pub const ALTO: f32 = 44.0;
    /// Hasta dónde se estira por un nombre largo.
    const NOMBRE: f32 = 190.0;

    pub fn nueva(nombre: impl Into<Cow<'a, str>>, elegida: bool) -> Self {
        Pestana {
            nombre: nombre.into(),
            cantidad: None,
            icono: None,
            elegida,
            cerrable: false,
        }
    }

    pub fn cantidad(mut self, cantidad: impl Into<Cow<'a, str>>) -> Self {
        self.cantidad = Some(cantidad.into());
        self
    }

    /// En lugar de la cantidad: una tilde cuando ya quedó ordenada, por ejemplo.
    pub fn icono(mut self, icono: Icono, color: egui::Color32) -> Self {
        self.icono = Some((icono, color));
        self
    }

    pub fn cerrable(mut self) -> Self {
        self.cerrable = true;
        self
    }

    pub fn mostrar(self, ui: &mut Ui) -> RespuestaPestana {
        const MARGEN: f32 = 18.0;
        const AIRE: f32 = 9.0;
        const ICONO: f32 = 16.0;
        const CERRAR: f32 = 28.0;
        let t = Tema::de(ui);
        let (nombre, cortado) = cortar_en_el_medio(ui, &self.nombre, Letra::Fuerte, Self::NOMBRE);
        let cantidad = self
            .cantidad
            .as_ref()
            .map(|c| renglon(ui, c, Letra::Cantidad));
        let mut ancho = MARGEN + nombre.size().x;
        if let Some(c) = &cantidad {
            ancho += AIRE + c.size().x;
        }
        if self.icono.is_some() {
            ancho += AIRE + ICONO;
        }
        ancho += if self.cerrable {
            5.0 + CERRAR + 5.0
        } else {
            MARGEN
        };

        let alto = if self.elegida { Self::ALTO } else { 38.0 };
        let (lugar, mut r) = ui.allocate_exact_size(vec2(ancho, Self::ALTO), Sense::click());
        foco::traer(ui, &r, lugar);
        let rect = Rect::from_min_max(pos2(lugar.left(), lugar.bottom() - alto), lugar.max);
        r.widget_info(|| {
            let dicho = match &self.cantidad {
                Some(c) => format!("{}, {c}", self.nombre),
                None => self.nombre.to_string(),
            };
            WidgetInfo::selected(Role::Tab, ui.is_enabled(), self.elegida, dicho)
        });

        // El botón va antes que lo demás en el orden de dibujo, pero se apoya sobre la pestaña.
        let mut cerrar = r.middle_clicked()
            || (r.has_focus() && self.cerrable && ui.input(|i| i.key_pressed(Key::Delete)));
        let q = toque(ui, &r);
        let radio = CornerRadius {
            nw: 12,
            ne: 12,
            sw: 0,
            se: 0,
        };
        let fondo = if self.elegida {
            t.hoja
        } else {
            mezclar(t.tab, t.hoja, 0.45 * q.encima)
        };
        let suave = if self.elegida {
            t.suave
        } else {
            t.suave_sobre_tab()
        };
        let color = if self.elegida {
            t.tinta
        } else {
            mezclar(suave, t.tinta, q.encima)
        };
        let centro = rect.center().y;
        let p = ui.painter();
        p.rect_filled(rect, radio, fondo);
        let mut x = rect.left() + MARGEN;
        pintar_renglon(p, &nombre, x, centro, Letra::Fuerte, color);
        x += nombre.size().x + AIRE;
        if let Some((icono, color)) = self.icono {
            iconos::pintar_en(p, pos2(x + ICONO / 2.0, centro), ICONO, icono, color);
            x += ICONO + AIRE;
        }
        if let Some(c) = &cantidad {
            pintar_renglon(p, c, x, centro, Letra::Cantidad, suave);
        }
        if self.cerrable {
            let zona = Rect::from_center_size(
                pos2(rect.right() - 5.0 - CERRAR / 2.0, centro),
                Vec2::splat(CERRAR),
            );
            let boton = ui.scope(|ui| {
                // En las que no están elegidas aparece al acercarse, para no llenar de cruces.
                let a_la_vista = self.elegida || r.contains_pointer();
                let id = r.id.with("cerrar");
                let con_foco = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                if !(a_la_vista || con_foco) {
                    ui.set_opacity(0.0);
                }
                let nombre = format!("Quitar {} de la lista", self.nombre);
                let b = ui.place(
                    zona,
                    BotonIcono::nuevo(Icono::Cerrar, nombre).chico().suave(),
                );
                let con_foco = b.has_focus();
                ui.data_mut(|d| d.insert_temp(id, con_foco));
                b
            });
            cerrar |= boton.inner.clicked();
        }
        foco::anillo_adentro(ui, &r, rect.shrink(3.0), 9);
        if cortado {
            r = r.on_hover_text(&*self.nombre);
        }
        RespuestaPestana {
            respuesta: r,
            cerrar,
        }
    }
}

impl Pestana<'_> {
    /// La última de la fila: agregar una carpeta.
    pub fn agregar(ui: &mut Ui, texto: &str) -> Response {
        ui.add(Agregar { texto })
    }
}

struct Agregar<'a> {
    texto: &'a str,
}

impl Widget for Agregar<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        const MARGEN: f32 = 18.0;
        const ICONO: f32 = 16.0;
        const AIRE: f32 = 9.0;
        let galley = renglon(ui, self.texto, Letra::CuerpoMedio);
        let ancho = 2.0 * MARGEN + ICONO + AIRE + galley.size().x;
        let (lugar, r) = ui.allocate_exact_size(vec2(ancho, Pestana::ALTO), Sense::click());
        foco::traer(ui, &r, lugar);
        r.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), self.texto));
        let rect = Rect::from_min_max(pos2(lugar.left(), lugar.bottom() - 38.0), lugar.max);
        if ui.is_rect_visible(rect) {
            let t = Tema::de(ui);
            let q = toque(ui, &r);
            let color = mezclar(t.suave, t.tinta, q.encima);
            let p = ui.painter();
            let radio = CornerRadius {
                nw: 12,
                ne: 12,
                sw: 0,
                se: 0,
            };
            p.rect_filled(rect, radio, t.tab.gamma_multiply(0.6 * q.encima));
            let centro = rect.center().y;
            let x = rect.left() + MARGEN;
            iconos::pintar_en(p, pos2(x + ICONO / 2.0, centro), ICONO, Icono::Mas, color);
            pintar_renglon(
                p,
                &galley,
                x + ICONO + AIRE,
                centro,
                Letra::CuerpoMedio,
                color,
            );
            foco::anillo_adentro(ui, &r, rect.shrink(3.0), 9);
        }
        r
    }
}
