//! Cuadros de categoría, avisos e invitaciones.

use std::borrow::Cow;

use eframe::egui;
use egui::{
    pos2, vec2, Align, Color32, CornerRadius, Frame, Layout, Margin, Painter, Rect, Response, Role,
    Sense, Ui, UiBuilder, Vec2, WidgetInfo,
};

use super::base::parrafo;
use super::botones::{BotonIcono, BotonPrincipal};
use super::texto::Texto;
use crate::ui::fuentes::Letra;
use crate::ui::iconos::{self, Icono};
use crate::ui::tema::{icono_de, Tema};

/// El cuadro de color con el ícono de una carpeta de destino.
///
/// No tiene nombre propio para el lector de pantalla: siempre va al lado del nombre escrito.
pub fn cuadro(ui: &mut Ui, categoria: &str, lado: f32) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(lado), Sense::hover());
    if ui.is_rect_visible(rect) {
        cuadro_en(ui.painter(), Tema::de(ui), rect, categoria);
    }
    r
}

/// Lo mismo, en un lugar ya reservado.
pub fn cuadro_en(p: &Painter, t: &Tema, rect: Rect, categoria: &str) {
    let color = t.color_de(categoria);
    pintar_cuadro(p, rect, color, icono_de(categoria), t.sobre(color));
}

pub(crate) fn pintar_cuadro(p: &Painter, rect: Rect, fondo: Color32, icono: Icono, tinta: Color32) {
    let lado = rect.width();
    let radio = match lado {
        l if l <= 31.0 => 8,
        l if l <= 37.0 => 9,
        _ => 11,
    };
    p.rect_filled(rect, CornerRadius::same(radio), fondo);
    iconos::pintar_en(p, rect.center(), lado * 0.58, icono, tinta);
}

/// Cómo salió algo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tono {
    /// Salió bien.
    Bien,
    /// Un dato o una pregunta.
    Nota,
    /// Hay algo para mirar, pero no falló nada.
    Atencion,
    /// Falló algo. Si algo falló, el aviso es este aunque el resto haya salido bien.
    Mal,
}

/// Un aviso dentro de la pantalla: qué pasó, qué se puede hacer y los botones para hacerlo.
#[must_use = "hay que llamar a mostrar(…)"]
pub struct Aviso<'a> {
    tono: Tono,
    titulo: Cow<'a, str>,
    detalle: Option<Cow<'a, str>>,
    cerrable: bool,
}

impl<'a> Aviso<'a> {
    pub fn nuevo(tono: Tono, titulo: impl Into<Cow<'a, str>>) -> Self {
        Aviso {
            tono,
            titulo: titulo.into(),
            detalle: None,
            cerrable: false,
        }
    }

    pub fn detalle(mut self, detalle: impl Into<Cow<'a, str>>) -> Self {
        self.detalle = Some(detalle.into());
        self
    }

    /// Con un botón para sacarlo.
    pub fn cerrable(mut self) -> Self {
        self.cerrable = true;
        self
    }

    /// `acciones` agrega los botones, a la derecha o abajo si no entran. Devuelve si se cerró.
    pub fn mostrar(self, ui: &mut Ui, acciones: impl FnOnce(&mut Ui)) -> bool {
        const MARGEN: Vec2 = vec2(16.0, 13.0);
        const COLUMNA: f32 = 32.0;
        let t = Tema::de(ui);
        let (fondo, color, icono) = match self.tono {
            Tono::Bien => (t.ok_suave, t.ok, Icono::Bien),
            Tono::Nota => (t.campo, t.suave, Icono::Info),
            Tono::Atencion => (t.amarillo_suave, t.atencion, Icono::Alerta),
            Tono::Mal => (t.mal_suave, t.mal, Icono::Mal),
        };

        // Las acciones se miden primero, sin mostrarlas todavía: de eso depende dónde van.
        let id = ui.next_auto_id().with("acciones");
        let previo: Option<Vec2> = ui.data(|d| d.get_temp(id));
        let ancho = ui.available_width();
        let cerrar = if self.cerrable { 36.0 } else { 0.0 };
        let interior = ancho - 2.0 * MARGEN.x - COLUMNA - cerrar;
        let botones = previo.unwrap_or(Vec2::ZERO);
        let mitad = if botones.x > 0.0 {
            botones.x + 16.0
        } else {
            0.0
        };
        // Un detalle largo en una columna fina queda como una tira; un título solo, no.
        let minimo = if self.detalle.is_some() { 280.0 } else { 240.0 };
        let al_lado = interior - mitad >= minimo;
        let ancho_texto = if al_lado { interior - mitad } else { interior };

        let titulo = parrafo(ui, &self.titulo, Letra::Fuerte, ancho_texto, 1.3);
        let detalle = self
            .detalle
            .as_ref()
            .map(|d| parrafo(ui, d, Letra::Chica, ancho_texto, 1.4));
        let alto_texto = titulo.size().y + detalle.as_ref().map_or(0.0, |d| 3.0 + d.size().y);
        let alto = if botones.y == 0.0 {
            alto_texto
        } else if al_lado {
            alto_texto.max(botones.y)
        } else {
            alto_texto + 12.0 + botones.y
        };
        let (rect, r) = ui.allocate_exact_size(vec2(ancho, alto + 2.0 * MARGEN.y), Sense::hover());
        r.widget_info(|| {
            let dicho = match &self.detalle {
                Some(d) => format!("{}. {d}", self.titulo),
                None => self.titulo.to_string(),
            };
            WidgetInfo::labeled(Role::Status, true, dicho)
        });
        let p = ui.painter();
        p.rect_filled(rect, 14, fondo);
        let dentro = rect.shrink2(MARGEN);
        let arriba = if al_lado || botones.y == 0.0 {
            dentro.center().y - alto_texto / 2.0
        } else {
            dentro.top()
        };
        let texto_x = dentro.left() + COLUMNA;
        let primer_renglon = arriba + titulo.rows.first().map_or(0.0, |f| f.size.y) / 2.0;
        iconos::pintar_en(
            p,
            pos2(dentro.left() + 10.0, primer_renglon),
            20.0,
            icono,
            color,
        );
        let abajo = arriba + titulo.size().y;
        p.galley(pos2(texto_x, arriba), titulo, t.tinta);
        if let Some(d) = detalle {
            p.galley(pos2(texto_x, abajo + 3.0), d, t.tinta);
        }

        let zona = if al_lado {
            Rect::from_min_max(
                pos2(dentro.right() - cerrar - botones.x, dentro.top()),
                pos2(dentro.right() - cerrar, dentro.bottom()),
            )
        } else {
            Rect::from_min_max(
                pos2(texto_x, dentro.bottom() - botones.y),
                dentro.right_bottom(),
            )
        };
        let mut lugar = UiBuilder::new()
            .id_salt("acciones")
            .max_rect(zona)
            .layout(Layout::left_to_right(Align::Center));
        if previo.is_none() {
            lugar = lugar.invisible();
        }
        let mut hijo = ui.new_child(lugar);
        hijo.spacing_mut().item_spacing.x = 16.0;
        acciones(&mut hijo);
        let medida = hijo.min_size();
        let hay = medida.x > 0.0;
        let medida = if hay { medida } else { Vec2::ZERO };
        if previo != Some(medida) {
            ui.data_mut(|d| d.insert_temp(id, medida));
            ui.request_discard("se midieron las acciones de un aviso");
        }

        let mut cerrado = false;
        if self.cerrable {
            let zona = Rect::from_center_size(
                pos2(dentro.right() - 10.0, primer_renglon.max(rect.top() + 21.0)),
                Vec2::splat(28.0),
            );
            cerrado = ui
                .place(
                    zona,
                    BotonIcono::nuevo(Icono::Cerrar, "Cerrar el aviso").chico(),
                )
                .clicked();
        }
        cerrado
    }
}

/// El recuadro amarillo suave que propone algo: un título, dos renglones y un botón.
#[must_use = "hay que llamar a mostrar(…)"]
pub struct Invitacion<'a> {
    titulo: Cow<'a, str>,
    texto: Cow<'a, str>,
    boton: Cow<'a, str>,
    descartar: Option<Cow<'a, str>>,
}

/// Qué se hizo con una [`Invitacion`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aceptada {
    Si,
    /// Se apretó el enlace de descartar.
    No,
}

impl<'a> Invitacion<'a> {
    pub fn nueva(
        titulo: impl Into<Cow<'a, str>>,
        texto: impl Into<Cow<'a, str>>,
        boton: impl Into<Cow<'a, str>>,
    ) -> Self {
        Invitacion {
            titulo: titulo.into(),
            texto: texto.into(),
            boton: boton.into(),
            descartar: None,
        }
    }

    /// Agrega un enlace para decir que no: «Ahora no».
    pub fn descartar(mut self, texto: impl Into<Cow<'a, str>>) -> Self {
        self.descartar = Some(texto.into());
        self
    }

    pub fn mostrar(self, ui: &mut Ui) -> Option<Aceptada> {
        let mut que = None;
        Frame::new()
            .fill(Tema::de(ui).amarillo_suave)
            .corner_radius(16)
            .inner_margin(Margin::symmetric(24, 22))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add(Texto::subtitulo(&*self.titulo));
                ui.add_space(8.0);
                ui.add(Texto::parrafo(&*self.texto));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    if ui
                        .add(BotonPrincipal::nuevo(&*self.boton).mediano())
                        .clicked()
                    {
                        que = Some(Aceptada::Si);
                    }
                    if let Some(texto) = &self.descartar {
                        if ui
                            .add(super::botones::Enlace::nuevo(&**texto).suave())
                            .clicked()
                        {
                            que = Some(Aceptada::No);
                        }
                    }
                });
            });
        que
    }
}
