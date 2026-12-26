//! Preguntar antes de hacer algo.

use std::borrow::Cow;

use eframe::egui;
use egui::{
    vec2, Align, AsIdSalt, Color32, Context, Frame, Id, Key, Layout, Margin, Modal, Modifiers,
    Rect, Role, ScrollArea, Shadow, Ui, UiBuilder,
};

use super::botones::{Boton, BotonPrincipal};
use super::texto::Texto;
use crate::ui::lector;
use crate::ui::tema::Tema;

/// Lo que se contestó en un [`Dialogo`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Respuesta {
    Confirmar,
    Cancelar,
}

/// Una pregunta que hay que contestar para seguir.
///
/// Es difícil confirmar sin querer: el foco empieza en cancelar, Escape y apretar afuera
/// cancelan, no se dibuja en el mismo cuadro en que se abrió (la tecla que lo abrió no llega
/// adentro) y el segundo clic de un doble clic no cuenta.
///
/// Se llama a [`Dialogo::mostrar`] en cada cuadro mientras esté abierto; al dejar de llamarlo se
/// cierra.
#[must_use = "hay que llamar a mostrar(…)"]
pub struct Dialogo<'a> {
    titulo: Cow<'a, str>,
    texto: Option<Cow<'a, str>>,
    confirmar: Cow<'a, str>,
    cancelar: Cow<'a, str>,
    se_puede: bool,
    con_campos: bool,
    peligro: bool,
    ancho: f32,
}

/// Lo que se recuerda de un diálogo abierto.
#[derive(Clone, Copy)]
struct Abierto {
    /// El último cuadro en que se mostró: si falta uno, es que se cerró.
    ultimo: u64,
    desde: f64,
    /// Lo que tenía el foco, para devolvérselo.
    foco: Option<Id>,
    enfocado: bool,
}

/// Lo que tarda en hacer caso a un clic: más que un doble clic apurado.
const ESPERA: f64 = 0.3;

/// Aire entre el borde y lo de adentro.
const MARGEN: Margin = Margin {
    left: 28,
    right: 28,
    top: 26,
    bottom: 24,
};
/// Entre lo del medio y los botones, y lo que miden estos.
const ANTES_DE_LOS_BOTONES: f32 = 24.0;
const BOTONES: f32 = 44.0;
/// Lugar para la barra, que va en el margen.
const BARRA: f32 = 20.0;

impl<'a> Dialogo<'a> {
    /// `confirmar`: el botón dice lo que va a pasar («Deshacer»), nunca «Aceptar».
    pub fn nuevo(titulo: impl Into<Cow<'a, str>>, confirmar: impl Into<Cow<'a, str>>) -> Self {
        Dialogo {
            titulo: titulo.into(),
            texto: None,
            confirmar: confirmar.into(),
            cancelar: "Cancelar".into(),
            se_puede: true,
            con_campos: false,
            peligro: false,
            ancho: 440.0,
        }
    }

    pub fn texto(mut self, texto: impl Into<Cow<'a, str>>) -> Self {
        self.texto = Some(texto.into());
        self
    }

    /// Qué dice el botón de no hacerlo.
    pub fn cancelar(mut self, texto: impl Into<Cow<'a, str>>) -> Self {
        self.cancelar = texto.into();
        self
    }

    /// `false` si todavía falta algo para poder confirmar.
    pub fn se_puede(mut self, se_puede: bool) -> Self {
        self.se_puede = se_puede;
        self
    }

    /// Para completar algo: el foco no empieza en cancelar (lo pide el campo que corresponda) y
    /// Enter confirma.
    pub fn con_campos(mut self) -> Self {
        self.con_campos = true;
        self
    }

    /// Lo que se va a hacer no se puede volver atrás.
    pub fn peligro(mut self, peligro: bool) -> Self {
        self.peligro = peligro;
        self
    }

    pub fn ancho(mut self, ancho: f32) -> Self {
        self.ancho = ancho;
        self
    }

    pub fn mostrar(self, ctx: &Context, id: impl AsIdSalt) -> Option<Respuesta> {
        self.mostrar_con(ctx, id, |_| {})
    }

    /// Como [`Dialogo::mostrar`], con algo más entre el texto y los botones.
    pub fn mostrar_con(
        self,
        ctx: &Context,
        id: impl AsIdSalt,
        contenido: impl FnOnce(&mut Ui),
    ) -> Option<Respuesta> {
        let id = Id::unique("dialogo").with(id);
        let pase = ctx.cumulative_pass_nr();
        let ahora = ctx.input(|i| i.time);
        let previo = ctx
            .data(|d| d.get_temp::<Abierto>(id))
            .filter(|a| a.ultimo + 1 >= pase);
        let Some(mut estado) = previo else {
            // Recién abierto: se anota y se dibuja a partir del cuadro que viene.
            let nuevo = Abierto {
                ultimo: pase,
                desde: ahora,
                foco: ctx.memory(|m| m.focused()),
                enfocado: false,
            };
            ctx.data_mut(|d| d.insert_temp(id, nuevo));
            ctx.request_repaint();
            return None;
        };
        estado.ultimo = pase;

        let oscuro = ctx.global_style().visuals.dark_mode;
        let t = Tema::del_modo(oscuro);
        let velo = if oscuro {
            Color32::from_black_alpha(150)
        } else {
            Color32::from_rgba_unmultiplied(0x16, 0x20, 0x2e, 110)
        };
        let ancho = self.ancho.min(ctx.content_rect().width() - 40.0 - 56.0);
        let mut boton_cancelar = None;
        let mut confirmado = false;
        let modal = Modal::new(id)
            .area(
                Modal::default_area(id)
                    .role(Role::AlertDialog)
                    .accessible_name(&*self.titulo),
            )
            .backdrop_color(velo)
            .frame(
                Frame::new()
                    .fill(t.hoja)
                    .corner_radius(18)
                    .inner_margin(MARGEN)
                    .shadow(Shadow {
                        offset: [0, 18],
                        blur: 50,
                        spread: 0,
                        color: Color32::from_black_alpha(if oscuro { 120 } else { 50 }),
                    }),
            )
            .show(ctx, |ui| {
                ui.set_width(ancho);
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add(Texto::subtitulo(&*self.titulo));
                if self.texto.is_some() {
                    ui.add_space(10.0);
                }
                desplazable(ui, ancho, !estado.enfocado, |ui| {
                    if let Some(texto) = &self.texto {
                        ui.add(Texto::parrafo(&**texto).suave());
                    }
                    contenido(ui);
                });
                ui.add_space(ANTES_DE_LOS_BOTONES);
                // El que confirma va a la derecha, pero primero se llega a cancelar.
                let botones = Layout::right_to_left(Align::Center);
                ui.allocate_ui_with_layout(vec2(ancho, BOTONES), botones, |ui| {
                    let confirmar = BotonPrincipal::nuevo(&*self.confirmar)
                        .mediano()
                        .peligro(self.peligro);
                    confirmado = ui.add_enabled(self.se_puede, confirmar).clicked();
                    boton_cancelar = Some(ui.add(Boton::nuevo(&*self.cancelar)));
                });
            });

        lector::lugar(ctx, modal.response.layer_id.id, modal.response.rect);

        let armado = ahora - estado.desde >= ESPERA;
        let mut cancelado = false;
        if let Some(cancelar) = boton_cancelar {
            cancelado = cancelar.clicked();
            if !std::mem::replace(&mut estado.enfocado, true) && !self.con_campos {
                cancelar.request_focus();
            }
        }
        cancelado |= armado && modal.backdrop_response.clicked();
        if modal.is_top_modal && !modal.any_popup_open {
            cancelado |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            // Solo desde un campo: en un botón, Enter es apretar ese botón.
            if self.con_campos && self.se_puede && escribiendo(ctx) {
                confirmado |= ctx.input(|i| i.key_pressed(Key::Enter));
            }
        }
        // Si llegan las dos cosas juntas, gana no hacer nada.
        let respuesta = if cancelado {
            Some(Respuesta::Cancelar)
        } else if confirmado && armado {
            Some(Respuesta::Confirmar)
        } else {
            None
        };
        ctx.data_mut(|d| match respuesta {
            Some(_) => d.remove::<Abierto>(id),
            None => {
                d.insert_temp(id, estado);
            }
        });
        if let (Some(_), Some(foco)) = (respuesta, estado.foco) {
            ctx.memory_mut(|m| m.request_focus(foco));
        }
        respuesta
    }
}

/// Lo que va entre el título y los botones. En una ventana baja se desplaza: los botones tienen
/// que quedar siempre a la vista.
fn desplazable(ui: &mut Ui, ancho: f32, recien_abierto: bool, f: impl FnOnce(&mut Ui)) {
    let fijo = MARGEN.sum().y + ui.min_rect().height() + ANTES_DE_LOS_BOTONES + BOTONES;
    let queda = (ui.ctx().content_rect().height() - fijo - 8.0).max(60.0);
    let zona = Rect::from_min_size(ui.cursor().min, vec2(ancho + BARRA, queda));
    let mut hijo = ui.new_child(UiBuilder::new().max_rect(zona));
    let mut medio = ScrollArea::vertical()
        .id_salt("lo del medio")
        .max_height(queda)
        .auto_shrink([false, true]);
    if recien_abierto {
        // Recuerda dónde había quedado la vez anterior.
        medio = medio.vertical_scroll_offset(0.0);
    }
    medio.show(&mut hijo, |ui| {
        ui.set_width(ancho);
        f(ui);
    });
    let usado = vec2(ancho, hijo.min_rect().height());
    ui.advance_cursor_after_rect(Rect::from_min_size(zona.min, usado));
}

/// Si el foco está, o estaba recién, en un campo de texto (Enter lo saca de ahí).
fn escribiendo(ctx: &Context) -> bool {
    let id = Id::unique("dialogo::escribiendo");
    let ahora = ctx.egui_wants_keyboard_input();
    ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(id), ahora)) || ahora
}
