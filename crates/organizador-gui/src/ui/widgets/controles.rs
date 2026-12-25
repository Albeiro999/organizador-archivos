//! Lo que se prende, se marca o se elige: segmentos, interruptores, casillas y opciones.

use std::borrow::Cow;

use eframe::egui;
use egui::{
    pos2, vec2, Color32, CornerRadius, EventFilter, Id, Key, Rect, Response, Role, Sense, Shadow,
    Stroke, StrokeKind, Ui, Vec2, Widget, WidgetInfo,
};

use super::base::{apretable, pintar_renglon, renglon, reservar, toque, transicion, MEDIO};
use super::texto::cortar_al_final;
use crate::ui::fuentes::Letra;
use crate::ui::iconos::{self, Icono};
use crate::ui::tema::{mezclar, Tema};
use crate::ui::{animado, foco};

/// Elegir uno entre pocos valores, todos a la vista.
///
/// Con el teclado es una sola parada: se llega con Tab y se cambia con las flechas.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct Segmentos<'a, T> {
    nombre: Cow<'a, str>,
    valor: &'a mut T,
    opciones: &'a [(T, &'a str)],
}

impl<'a, T: PartialEq + Copy> Segmentos<'a, T> {
    /// `nombre`: qué se elige, para el lector de pantalla.
    pub fn nuevo(
        nombre: impl Into<Cow<'a, str>>,
        valor: &'a mut T,
        opciones: &'a [(T, &'a str)],
    ) -> Self {
        Segmentos {
            nombre: nombre.into(),
            valor,
            opciones,
        }
    }
}

impl<T: PartialEq + Copy> Widget for Segmentos<'_, T> {
    fn ui(self, ui: &mut Ui) -> Response {
        const BORDE: f32 = 3.0;
        const MARGEN: f32 = 14.0;
        let t = Tema::de(ui);
        let galleys: Vec<_> = self
            .opciones
            .iter()
            .map(|(_, texto)| renglon(ui, texto, Letra::Fuerte))
            .collect();
        let anchos: Vec<f32> = galleys.iter().map(|g| g.size().x + 2.0 * MARGEN).collect();
        let alto = galleys
            .iter()
            .fold(40.0_f32, |a, g| a.max(g.size().y + 14.0));
        let (rect, mut r) = ui.allocate_exact_size(
            vec2(anchos.iter().sum::<f32>() + 2.0 * BORDE, alto),
            Sense::hover(),
        );
        r.widget_info(|| WidgetInfo::labeled(Role::RadioGroup, ui.is_enabled(), &*self.nombre));

        let ids: Vec<Id> = (0..self.opciones.len()).map(|i| r.id.with(i)).collect();
        let elegida = |valor: &T| self.opciones.iter().position(|(v, _)| v == valor);
        let mut actual = elegida(self.valor);

        // Las flechas cambian la elección en vez de llevar el foco a otro lado.
        if let Some(a) = actual.filter(|&a| ui.memory(|m| m.has_focus(ids[a]))) {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    ids[a],
                    EventFilter {
                        horizontal_arrows: true,
                        ..Default::default()
                    },
                );
            });
            let (atras, adelante) = ui.input(|i| {
                (
                    i.num_presses(Key::ArrowLeft),
                    i.num_presses(Key::ArrowRight),
                )
            });
            let b = (a + adelante)
                .saturating_sub(atras)
                .min(self.opciones.len() - 1);
            if b != a && ui.is_enabled() {
                *self.valor = self.opciones[b].0;
                actual = Some(b);
                ui.memory_mut(|m| m.request_focus(ids[b]));
                r.mark_changed();
            }
        }

        let mut zonas = Vec::with_capacity(anchos.len());
        let mut x = rect.left() + BORDE;
        for a in &anchos {
            zonas.push(Rect::from_min_max(
                pos2(x, rect.top() + BORDE),
                pos2(x + a, rect.bottom() - BORDE),
            ));
            x += a;
        }
        let respuestas: Vec<Response> = zonas
            .iter()
            .enumerate()
            .map(|(i, zona)| {
                let mut sentido = Sense::click();
                // Tab para solo en el elegido (o en el primero, si no hay ninguno).
                if i != actual.unwrap_or(0) {
                    sentido -= Sense::FOCUSABLE;
                }
                let q = ui.interact(zona.expand2(vec2(0.0, BORDE)), ids[i], sentido);
                if q.clicked() && actual != Some(i) {
                    *self.valor = self.opciones[i].0;
                    actual = Some(i);
                    r.mark_changed();
                }
                q
            })
            .collect();
        for (i, q) in respuestas.iter().enumerate() {
            q.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    ui.is_enabled(),
                    actual == Some(i),
                    self.opciones[i].1,
                )
            });
        }
        if !ui.is_rect_visible(rect) {
            return r;
        }

        let p = ui.painter();
        p.rect_filled(rect, 11, t.campo);
        if let Some(a) = actual {
            let segundos = if animado(ui) { MEDIO } else { 0.0 };
            let deslizar =
                |que: &str, v: f32| ui.animate_value_with_time(r.id.with(que), v, segundos);
            let izquierda = deslizar("izquierda", zonas[a].left() - rect.left());
            let derecha = deslizar("derecha", zonas[a].right() - rect.left());
            let ficha = Rect::from_x_y_ranges(
                rect.left() + izquierda..=rect.left() + derecha,
                zonas[a].y_range(),
            );
            let sombra = Shadow {
                offset: [0, 1],
                blur: 3,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0x16, 0x20, 0x2e, 38),
            };
            p.add(sombra.as_shape(ficha, 8));
            p.rect_filled(ficha, 8, t.segmento);
        }
        for (i, q) in respuestas.iter().enumerate() {
            let fuerza = if actual == Some(i) {
                1.0
            } else {
                toque(ui, q).encima
            };
            let color = mezclar(t.suave, t.tinta, fuerza);
            let zona = zonas[i];
            pintar_renglon(
                p,
                &galleys[i],
                zona.left() + MARGEN,
                zona.center().y,
                Letra::Fuerte,
                color,
            );
            foco::anillo(ui, q, zona, 8);
        }
        r
    }
}

/// Prender o apagar algo que tiene efecto en el momento.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct Interruptor<'a> {
    prendido: &'a mut bool,
    nombre: Cow<'a, str>,
}

impl<'a> Interruptor<'a> {
    /// `nombre`: qué se prende, para el lector de pantalla. El texto a la vista va aparte.
    pub fn nuevo(prendido: &'a mut bool, nombre: impl Into<Cow<'a, str>>) -> Self {
        Interruptor {
            prendido,
            nombre: nombre.into(),
        }
    }
}

impl Widget for Interruptor<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, mut r) = reservar(ui, vec2(46.0, 26.0), Sense::click());
        if r.clicked() {
            *self.prendido = !*self.prendido;
            r.mark_changed();
        }
        let prendido = *self.prendido;
        r.widget_info(|| {
            WidgetInfo::selected(Role::Switch, ui.is_enabled(), prendido, &*self.nombre)
        });
        if ui.is_rect_visible(rect) {
            let t = Tema::de(ui);
            let v = transicion(ui, r.id, prendido, MEDIO);
            let q = toque(ui, &r);
            let fondo = mezclar(t.control, t.amarillo, v);
            let fondo = t.encima(fondo, 0.10 * q.encima);
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(13), fondo);
            // La perilla se estira hacia donde va mientras se la aprieta.
            let largo = 20.0 + 3.0 * q.apretado;
            let x = egui::lerp(rect.left() + 3.0..=rect.right() - 3.0 - largo, v);
            p.rect_filled(
                Rect::from_min_size(pos2(x, rect.top() + 3.0), vec2(largo, 20.0)),
                CornerRadius::same(10),
                mezclar(Color32::WHITE, t.sobre_amarillo, v),
            );
            foco::anillo(ui, &r, rect, 13);
        }
        r
    }
}

/// Cómo está una casilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Marca {
    #[default]
    No,
    /// Algunos de los que representa están marcados y otros no.
    Parcial,
    Si,
}

impl Marca {
    /// La de un grupo: `marcados` de `total`.
    pub fn de(marcados: usize, total: usize) -> Self {
        match marcados {
            0 => Marca::No,
            m if m >= total => Marca::Si,
            _ => Marca::Parcial,
        }
    }
}

impl From<bool> for Marca {
    fn from(v: bool) -> Self {
        if v {
            Marca::Si
        } else {
            Marca::No
        }
    }
}

/// Una casilla. No cambia sola: quien la usa mira `clicked()` y decide, porque una a medias
/// puede querer decir marcar todos.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct Casilla<'a> {
    marca: Marca,
    nombre: Cow<'a, str>,
    con_texto: bool,
    chica: bool,
}

impl<'a> Casilla<'a> {
    /// `nombre`: qué se marca. No se ve; para mostrarlo al lado, [`Casilla::con_texto`].
    pub fn nueva(marca: impl Into<Marca>, nombre: impl Into<Cow<'a, str>>) -> Self {
        Casilla {
            marca: marca.into(),
            nombre: nombre.into(),
            con_texto: false,
            chica: false,
        }
    }

    /// Muestra el nombre al lado; también se puede apretar. Si no entra se corta, y se lee entero
    /// al pasar por encima.
    pub fn con_texto(mut self) -> Self {
        self.con_texto = true;
        self
    }

    /// Para las filas de archivos.
    pub fn chica(mut self) -> Self {
        self.chica = true;
        self
    }
}

impl Widget for Casilla<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        const AIRE: f32 = 10.0;
        let lado = if self.chica { 18.0 } else { 22.0 };
        let galley = self.con_texto.then(|| {
            let ancho = ui.available_width() - lado - AIRE;
            cortar_al_final(ui, &self.nombre, Letra::Cuerpo, ancho)
        });
        let cortado = galley.as_ref().is_some_and(|g| g.elided);
        let tamano = match &galley {
            Some(g) => vec2(lado + AIRE + g.size().x, lado.max(g.size().y)),
            None => Vec2::splat(lado),
        };
        let (rect, r) = reservar(ui, tamano, Sense::click());
        r.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::CheckBox, ui.is_enabled(), &*self.nombre);
            info.selected = match self.marca {
                Marca::Si => Some(true),
                Marca::No => Some(false),
                Marca::Parcial => None,
            };
            info
        });
        if ui.is_rect_visible(rect) {
            let cuadro = Rect::from_center_size(
                pos2(rect.left() + lado / 2.0, rect.center().y),
                Vec2::splat(lado),
            );
            let t = Tema::de(ui);
            pintar_casilla(ui, &r, cuadro, self.marca);
            if let Some(g) = galley {
                pintar_renglon(
                    ui.painter(),
                    &g,
                    cuadro.right() + AIRE,
                    rect.center().y,
                    Letra::Cuerpo,
                    t.tinta,
                );
            }
        }
        if cortado {
            r.on_hover_text(self.nombre)
        } else {
            r
        }
    }
}

/// Dibuja la casilla en `cuadro`; `r` es de lo que se aprieta.
pub(crate) fn pintar_casilla(ui: &Ui, r: &Response, cuadro: Rect, marca: Marca) {
    let t = Tema::de(ui);
    let chica = cuadro.width() < 20.0;
    let radio = CornerRadius::same(if chica { 5 } else { 7 });
    let q = toque(ui, r);
    let v = transicion(
        ui,
        r.id.with("marca"),
        marca != Marca::No,
        super::base::RAPIDO,
    );
    let p = ui.painter();
    let borde = mezclar(t.control, t.tinta, q.encima.max(q.apretado));
    p.rect(
        cuadro,
        radio,
        mezclar(t.hoja, t.campo, q.encima),
        Stroke::new(if chica { 1.8 } else { 2.0 }, borde),
        StrokeKind::Inside,
    );
    if v > 0.0 {
        let lleno = cuadro.shrink((1.0 - v) * cuadro.width() * 0.25);
        p.rect_filled(lleno, radio, t.tinta.gamma_multiply(v));
        let color = t.hoja.gamma_multiply(v);
        if marca == Marca::Parcial {
            let raya = Rect::from_center_size(cuadro.center(), vec2(cuadro.width() * 0.46, 2.0));
            p.rect_filled(raya, 1, color);
        } else {
            let lado = if chica { 13.0 } else { 14.0 };
            iconos::pintar_en(p, cuadro.center(), lado, Icono::Tilde, color);
        }
    }
    foco::anillo(ui, r, cuadro, radio);
}

/// Una opción entre varias de las que se elige una sola.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct Opcion<'a> {
    elegida: bool,
    nombre: Cow<'a, str>,
    con_texto: bool,
    con_tab: bool,
}

impl<'a> Opcion<'a> {
    /// `nombre`: qué se elige. No se ve; para mostrarlo al lado, [`Opcion::con_texto`].
    pub fn nueva(elegida: bool, nombre: impl Into<Cow<'a, str>>) -> Self {
        Opcion {
            elegida,
            nombre: nombre.into(),
            con_texto: false,
            con_tab: true,
        }
    }

    /// Muestra el nombre al lado; también se puede apretar.
    pub fn con_texto(mut self) -> Self {
        self.con_texto = true;
        self
    }

    /// Si se llega con Tab. De varias opciones, solo a la elegida: a las demás se va con las
    /// flechas (ver [`flechas`](crate::ui::flechas)).
    pub fn con_tab(mut self, con_tab: bool) -> Self {
        self.con_tab = con_tab;
        self
    }
}

impl Widget for Opcion<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        const LADO: f32 = 18.0;
        const AIRE: f32 = 12.0;
        let galley = self
            .con_texto
            .then(|| renglon(ui, &self.nombre, Letra::Cuerpo));
        let tamano = match &galley {
            Some(g) => vec2(LADO + AIRE + g.size().x, LADO.max(g.size().y)),
            None => Vec2::splat(LADO),
        };
        let (rect, r) = reservar(ui, tamano, apretable(self.con_tab));
        r.widget_info(|| {
            WidgetInfo::selected(
                Role::RadioButton,
                ui.is_enabled(),
                self.elegida,
                &*self.nombre,
            )
        });
        if ui.is_rect_visible(rect) {
            let t = Tema::de(ui);
            let q = toque(ui, &r);
            let v = transicion(ui, r.id, self.elegida, super::base::RAPIDO);
            let centro = pos2(rect.left() + LADO / 2.0, rect.center().y);
            let borde = mezclar(t.control, t.tinta, v.max(q.encima));
            let grosor = egui::lerp(2.0..=5.5, v);
            let p = ui.painter();
            let circulo = Rect::from_center_size(centro, Vec2::splat(LADO));
            p.rect(
                circulo,
                CornerRadius::same(9),
                t.hoja,
                Stroke::new(grosor, borde),
                StrokeKind::Inside,
            );
            if let Some(g) = galley {
                let x = circulo.right() + AIRE;
                pintar_renglon(p, &g, x, centro.y, Letra::Cuerpo, t.tinta);
            }
            foco::anillo(ui, &r, circulo, 9);
        }
        r
    }
}
