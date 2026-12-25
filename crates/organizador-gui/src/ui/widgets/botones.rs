//! Botones y enlaces.

use std::borrow::Cow;

use eframe::egui;
use egui::{
    pos2, vec2, Color32, CornerRadius, CursorIcon, Galley, Mesh, Rect, Response, Role, Sense,
    Stroke, StrokeKind, Ui, Vec2, Widget, WidgetInfo,
};
use std::sync::Arc;

use super::base::{apretable, pintar_renglon, renglon, reservar, toque, una_vez, BLANCO};
use super::texto::cortar_al_final;
use crate::ui::dibujo::{cuadradito, Cuadradito};
use crate::ui::fuentes::Letra;
use crate::ui::iconos::{self, Icono};
use crate::ui::tema::{mezclar, Tema};
use crate::ui::{animado, foco};

/// El botón amarillo. Hay uno solo por pantalla, y dice lo que va a pasar.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct BotonPrincipal<'a> {
    texto: Cow<'a, str>,
    icono: Option<Icono>,
    mediano: bool,
    ocupado: bool,
    peligro: bool,
}

impl<'a> BotonPrincipal<'a> {
    pub fn nuevo(texto: impl Into<Cow<'a, str>>) -> Self {
        BotonPrincipal {
            texto: texto.into(),
            icono: None,
            mediano: false,
            ocupado: false,
            peligro: false,
        }
    }

    pub fn icono(mut self, icono: Icono) -> Self {
        self.icono = Some(icono);
        self
    }

    /// Más chico, para cuando va adentro de un recuadro.
    pub fn mediano(mut self) -> Self {
        self.mediano = true;
        self
    }

    /// Lo que hace no se puede volver atrás: va en rojo.
    pub fn peligro(mut self, peligro: bool) -> Self {
        self.peligro = peligro;
        self
    }

    /// Está haciendo lo que dice: no se puede apretar y se mueven unos cuadraditos.
    pub fn ocupado(mut self, ocupado: bool) -> Self {
        self.ocupado = ocupado;
        self
    }
}

impl Widget for BotonPrincipal<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = Tema::de(ui);
        let (alto, margen, radio, letra) = if self.mediano {
            (44.0_f32, 20.0, 12, Letra::BotonMediano)
        } else {
            (52.0, 26.0, 14, Letra::BotonPrincipal)
        };
        let galley = renglon(ui, &self.texto, letra);
        let lado = if self.mediano { 18.0 } else { 20.0 };
        let adorno = if self.ocupado {
            Some(OCUPADO.x)
        } else {
            self.icono.map(|_| lado)
        };
        let ancho = adorno.map_or(0.0, |a| a + 10.0) + galley.size().x;
        let sentido = if self.ocupado {
            Sense::hover()
        } else {
            Sense::click()
        };
        let (rect, r) = ui.allocate_exact_size(
            vec2(ancho + 2.0 * margen, alto.max(galley.size().y + 16.0)),
            sentido,
        );
        let r = una_vez(r);
        foco::traer(ui, &r, rect);
        r.widget_info(|| {
            WidgetInfo::labeled(Role::Button, ui.is_enabled() && !self.ocupado, &*self.texto)
        });
        if !ui.is_rect_visible(rect) {
            return r;
        }

        let q = toque(ui, &r);
        let radio = CornerRadius::same(radio);
        let (color, encima) = if self.peligro {
            // El rojo del tema oscuro es claro: el texto va oscuro.
            (t.mal, if t.oscuro { t.mesa } else { t.hoja })
        } else {
            (t.amarillo, t.sobre_amarillo)
        };
        let fondo = if self.ocupado {
            mezclar(color, t.hoja, 0.45)
        } else {
            mezclar(color, Color32::WHITE, 0.22 * q.encima * (1.0 - q.apretado))
        };
        // El canto de abajo es lo que se hunde al apretar.
        let canto = if self.ocupado {
            0.0
        } else {
            2.0 * (1.0 - q.apretado)
        };
        let p = ui.painter();
        p.rect_filled(rect, radio, mezclar(fondo, Color32::BLACK, 0.1));
        let mut cara = rect;
        cara.max.y -= canto;
        p.rect_filled(cara, radio, fondo);

        let centro = rect.center().y + if self.ocupado { 0.0 } else { q.apretado };
        let mut x = rect.left() + margen;
        if self.ocupado {
            let zona = Rect::from_center_size(pos2(x + OCUPADO.x / 2.0, centro), OCUPADO);
            cuadraditos_en_marcha(ui, zona, encima);
        } else if let Some(icono) = self.icono {
            iconos::pintar_en(p, pos2(x + lado / 2.0, centro), lado, icono, encima);
        }
        x += adorno.map_or(0.0, |a| a + 10.0);
        pintar_renglon(p, &galley, x, centro, letra, encima);
        foco::anillo(ui, &r, rect, radio);
        r
    }
}

const OCUPADO: Vec2 = vec2(31.0, 16.0);

/// Tres cuadraditos que se acomodan uno atrás de otro. Quietos si no se anima.
fn cuadraditos_en_marcha(ui: &Ui, zona: Rect, color: Color32) {
    let ahora = if animado(ui) {
        ui.request_repaint();
        ui.input(|i| i.time) as f32
    } else {
        0.0
    };
    let mut mesh = Mesh::default();
    for i in 0..3 {
        // Un salto cada 1,2 s, con las tres corridas.
        let fase = (ahora / 1.2 - i as f32 * 0.14).rem_euclid(1.0);
        let salto = if fase < 0.45 {
            (fase / 0.45 * std::f32::consts::PI).sin()
        } else {
            0.0
        };
        cuadradito(
            &mut mesh,
            &Cuadradito {
                centro: pos2(
                    zona.left() + 4.5 + i as f32 * 11.0,
                    zona.center().y + 1.5 - 5.0 * salto,
                ),
                lado: 9.0,
                radio: 2.5,
                giro: salto * 0.6,
                color,
            },
            1.0 / ui.pixels_per_point(),
        );
    }
    ui.painter().add(mesh);
}

/// Un botón común.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct Boton<'a> {
    pub(super) texto: Cow<'a, str>,
    nombre: Option<Cow<'a, str>>,
    icono: Option<(Icono, f32)>,
    chico: bool,
    con_tab: bool,
    /// Los que abren un menú llevan una flecha, y quedan marcados mientras está abierto.
    pub(super) abierto: Option<bool>,
}

impl<'a> Boton<'a> {
    pub fn nuevo(texto: impl Into<Cow<'a, str>>) -> Self {
        Boton {
            texto: texto.into(),
            nombre: None,
            icono: None,
            chico: false,
            con_tab: true,
            abierto: None,
        }
    }

    /// Lo que dice el lector de pantalla cuando hay varios que dicen lo mismo: «Deshacer» de qué.
    pub fn nombre(mut self, nombre: impl Into<Cow<'a, str>>) -> Self {
        self.nombre = Some(nombre.into());
        self
    }

    pub fn icono(mut self, icono: Icono) -> Self {
        // El de agregar es solo dos líneas: del mismo tamaño se vería más grande que el resto.
        let lado = if icono == Icono::Mas { 16.0 } else { 18.0 };
        self.icono = Some((icono, lado));
        self
    }

    /// Un poco más bajo, para ir al final de una fila.
    pub fn chico(mut self) -> Self {
        self.chico = true;
        self
    }

    /// Si se llega con Tab.
    pub(crate) fn con_tab(mut self, con_tab: bool) -> Self {
        self.con_tab = con_tab;
        self
    }
}

impl Widget for Boton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = Tema::de(ui);
        const MARGEN: f32 = 17.4;
        const AIRE: f32 = 8.0;
        const FLECHA: f32 = 14.0;
        let galley = renglon(ui, &self.texto, Letra::Fuerte);
        let antes = self.icono.map_or(0.0, |(_, lado)| lado + AIRE);
        let despues = if self.abierto.is_some() {
            FLECHA + AIRE
        } else {
            0.0
        };
        let alto = if self.chico { 36.0_f32 } else { 40.0 };
        let (rect, r) = ui.allocate_exact_size(
            vec2(
                antes + galley.size().x + despues + 2.0 * MARGEN,
                alto.max(galley.size().y + 12.0),
            ),
            apretable(self.con_tab),
        );
        let r = una_vez(r);
        foco::traer(ui, &r, rect);
        let dicho = self.nombre.as_ref().unwrap_or(&self.texto);
        r.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &**dicho));
        if !ui.is_rect_visible(rect) {
            return r;
        }

        let q = toque(ui, &r);
        let abierto = self.abierto == Some(true);
        let fuerza = if abierto { 1.0 } else { q.encima };
        let fondo = mezclar(t.hoja, t.campo, 0.9 * fuerza.max(q.apretado));
        let borde = mezclar(t.linea, t.control, 0.55 * fuerza + 0.45 * q.apretado);
        let radio = CornerRadius::same(11);
        let p = ui.painter();
        p.rect(
            rect,
            radio,
            fondo,
            Stroke::new(1.4, borde),
            StrokeKind::Inside,
        );
        let centro = rect.center().y + q.apretado;
        let mut x = rect.left() + MARGEN;
        if let Some((icono, lado)) = self.icono {
            iconos::pintar_en(p, pos2(x + lado / 2.0, centro), lado, icono, t.tinta);
        }
        x += antes;
        pintar_renglon(p, &galley, x, centro, Letra::Fuerte, t.tinta);
        if self.abierto.is_some() {
            x += galley.size().x + AIRE;
            let c = pos2(x + FLECHA / 2.0, centro);
            iconos::pintar_en(p, c, FLECHA, Icono::Abajo, t.tinta);
        }
        foco::anillo(ui, &r, rect, radio);
        r
    }
}

/// Un botón que es solo un ícono. Lleva nombre igual: lo dice el lector de pantalla y aparece al
/// pasar por encima.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct BotonIcono<'a> {
    icono: Icono,
    nombre: Cow<'a, str>,
    lado: f32,
    suave: bool,
    con_tab: bool,
}

impl<'a> BotonIcono<'a> {
    pub fn nuevo(icono: Icono, nombre: impl Into<Cow<'a, str>>) -> Self {
        BotonIcono {
            icono,
            nombre: nombre.into(),
            lado: 36.0,
            suave: false,
            con_tab: true,
        }
    }

    /// El mínimo cómodo, para ir adentro de otra cosa.
    pub fn chico(mut self) -> Self {
        self.lado = BLANCO;
        self
    }

    pub(crate) fn lado(mut self, lado: f32) -> Self {
        self.lado = lado;
        self
    }

    /// En el color secundario hasta que se pasa por encima.
    pub fn suave(mut self) -> Self {
        self.suave = true;
        self
    }

    /// Si se llega con Tab.
    pub(crate) fn con_tab(mut self, con_tab: bool) -> Self {
        self.con_tab = con_tab;
        self
    }
}

impl Widget for BotonIcono<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, r) = ui.allocate_exact_size(Vec2::splat(self.lado), apretable(self.con_tab));
        foco::traer(ui, &r, rect);
        r.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &*self.nombre));
        if ui.is_rect_visible(rect) {
            let t = Tema::de(ui);
            let q = toque(ui, &r);
            let radio = CornerRadius::same(if self.lado > 30.0 { 10 } else { 8 });
            let fondo = t
                .encima(t.hoja, 0.08)
                .gamma_multiply(q.encima.max(q.apretado));
            ui.painter().rect_filled(rect, radio, fondo);
            let color = if self.suave {
                mezclar(t.suave, t.tinta, q.encima)
            } else {
                t.tinta
            };
            let lado = if self.lado > 30.0 { 18.0 } else { 16.0 };
            let centro = rect.center() + vec2(0.0, q.apretado);
            iconos::pintar_en(ui.painter(), centro, lado, self.icono, color);
            foco::anillo(ui, &r, rect, radio);
        }
        r.on_hover_text(self.nombre)
    }
}

/// Algo que se puede apretar dentro de un texto, subrayado.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct Enlace<'a> {
    texto: Cow<'a, str>,
    nombre: Option<Cow<'a, str>>,
    letra: Letra,
    suave: bool,
    una_linea: bool,
}

impl<'a> Enlace<'a> {
    pub fn nuevo(texto: impl Into<Cow<'a, str>>) -> Self {
        Enlace {
            texto: texto.into(),
            nombre: None,
            letra: Letra::Fuerte,
            suave: false,
            una_linea: false,
        }
    }

    /// Si no entra en lo que queda del renglón, se corta con puntos suspensivos.
    pub fn una_linea(mut self) -> Self {
        self.una_linea = true;
        self
    }

    /// Como [`Boton::nombre`].
    pub fn nombre(mut self, nombre: impl Into<Cow<'a, str>>) -> Self {
        self.nombre = Some(nombre.into());
        self
    }

    /// Menos importante: en letra común y color secundario.
    pub fn suave(mut self) -> Self {
        self.letra = Letra::Cuerpo;
        self.suave = true;
        self
    }

    pub fn letra(mut self, letra: Letra) -> Self {
        self.letra = letra;
        self
    }
}

impl Widget for Enlace<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let galley = if self.una_linea {
            cortar_al_final(ui, &self.texto, self.letra, ui.available_width())
        } else {
            renglon(ui, &self.texto, self.letra)
        };
        // Ocupa un renglón, pero se puede apretar en una zona más alta.
        let (rect, r) = reservar(ui, galley.size(), Sense::click());
        let dicho = self.nombre.as_ref().unwrap_or(&self.texto);
        r.widget_info(|| WidgetInfo::labeled(Role::Link, ui.is_enabled(), &**dicho));
        if ui.is_rect_visible(rect) {
            let t = Tema::de(ui);
            let q = toque(ui, &r);
            let color = if self.suave {
                mezclar(t.suave, t.tinta, q.encima)
            } else {
                t.tinta
            };
            subrayado(ui, &galley, rect, self.letra, color, q.encima);
            foco::anillo(ui, &r, rect.expand2(vec2(2.0, 0.0)), 4);
        }
        r.on_hover_cursor(CursorIcon::PointingHand)
    }
}

/// El texto de un enlace con su línea, separada de las letras para que no toque las que bajan.
fn subrayado(ui: &Ui, galley: &Arc<Galley>, rect: Rect, letra: Letra, color: Color32, encima: f32) {
    let p = ui.painter();
    let centro = rect.center().y;
    pintar_renglon(p, galley, rect.left(), centro, letra, color);
    let pixel = 1.0 / p.pixels_per_point();
    let base = ((centro + letra.mayuscula() / 2.0) / pixel).round() * pixel;
    let fino = p.pixels_per_point().round().max(1.0) * pixel;
    let grosor = if encima > 0.5 { 2.0 * fino } else { fino };
    let desde = pos2(rect.left(), base + 3.0);
    p.rect_filled(
        Rect::from_min_size(desde, vec2(rect.width(), grosor)),
        0,
        color,
    );
}
