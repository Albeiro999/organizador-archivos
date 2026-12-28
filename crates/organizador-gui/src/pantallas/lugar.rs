//! Dónde va cada cosa en la ventana, y las piezas que se repiten en todas las pantallas.

use eframe::egui::{
    self, pos2, vec2, Align, CornerRadius, Layout, Rect, Sense, TextWrapMode, Ui, UiBuilder, Vec2,
};

use crate::textos::Titulo;
use crate::ui::{Interruptor, Letra, Pestana, Riel, Tema, Texto};

/// Aire entre la hoja y el borde de la ventana.
const ARRIBA: f32 = 14.0;
const DERECHA: f32 = 18.0;
const ABAJO: f32 = 16.0;
/// Alto del renglón de abajo, donde va el botón principal.
const PIE: f32 = 56.0;

/// Con menos ancho que esto, lo que iba en dos columnas va en una.
pub const ANGOSTA: f32 = 860.0;

/// Una fila más ancha que esto cuesta seguirla con la vista de una punta a la otra.
pub const FILA_LARGA: f32 = 1120.0;

/// Las partes de una pantalla.
#[derive(Debug, Clone, Copy)]
pub struct Marco {
    /// Donde van las pestañas. Sin alto si no lleva.
    pub tira: Rect,
    /// La superficie de trabajo.
    pub hoja: Rect,
    /// El renglón de abajo, afuera de la hoja.
    pub pie: Rect,
}

/// Reparte la ventana y pinta la hoja.
pub fn marco(ui: &Ui, ventana: Rect, con_tira: bool, con_pie: bool) -> Marco {
    let todo = Rect::from_min_max(
        pos2(ventana.left() + Riel::<()>::ANCHO, ventana.top() + ARRIBA),
        pos2(ventana.right() - DERECHA, ventana.bottom() - ABAJO),
    );
    let tira = todo.with_max_y(todo.top() + if con_tira { Pestana::ALTO } else { 0.0 });
    let pie = todo.with_min_y(todo.bottom() - PIE);
    let hoja = Rect::from_min_max(
        tira.left_bottom(),
        pos2(
            todo.right(),
            if con_pie {
                pie.top() - ABAJO
            } else {
                todo.bottom()
            },
        ),
    );
    let esquinas = CornerRadius {
        // De ahí cuelga la primera pestaña.
        nw: if con_tira { 0 } else { 16 },
        ..CornerRadius::same(16)
    };
    ui.painter().rect_filled(hoja, esquinas, Tema::de(ui).hoja);
    Marco { tira, hoja, pie }
}

/// Lo que va adentro de la hoja, con su margen.
pub fn margen(hoja: Rect) -> Rect {
    let x = if hoja.width() < ANGOSTA { 24.0 } else { 34.0 };
    hoja.shrink2(vec2(x, 0.0))
}

pub fn abajo() -> Layout {
    Layout::top_down(Align::Min)
}

/// Un `Ui` en un lugar fijo, sin aire entre lo que se agrega.
pub fn en<R>(ui: &mut Ui, rect: Rect, layout: Layout, f: impl FnOnce(&mut Ui) -> R) -> R {
    let mut hijo = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    hijo.spacing_mut().item_spacing = Vec2::ZERO;
    f(&mut hijo)
}

pub fn linea(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, Tema::de(ui).linea);
}

pub fn chica(texto: impl Into<String>) -> Texto {
    Texto::nuevo(texto).letra(Letra::Chica).suave()
}

pub fn fuerte(texto: impl Into<String>) -> Texto {
    Texto::nuevo(texto).letra(Letra::Fuerte)
}

/// Algo a la izquierda y algo a la derecha, centrados. La izquierda usa lo que sobra y, si
/// necesita más alto, la fila crece.
pub fn extremos(
    ui: &mut Ui,
    alto: f32,
    izquierda: impl FnOnce(&mut Ui),
    derecha: impl FnOnce(&mut Ui),
) -> Rect {
    let id = ui.next_auto_id().with("alto");
    let previo: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(alto).max(alto);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), previo), Sense::hover());
    let mut lado = ui.new_child(
        UiBuilder::new()
            .id_salt("derecha")
            .max_rect(rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    derecha(&mut lado);
    let usado = lado.min_rect();
    let hasta = if usado.width() > 1.0 {
        usado.left() - 14.0
    } else {
        rect.right()
    };
    let queda = rect.with_max_x(hasta.max(rect.left()));
    let mut lado = ui.new_child(
        UiBuilder::new()
            .id_salt("izquierda")
            .max_rect(queda)
            .layout(Layout::left_to_right(Align::Center)),
    );
    lado.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
    izquierda(&mut lado);
    let necesita = lado.min_rect().height().max(alto).ceil();
    if (necesita - previo).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, necesita));
        ui.ctx().request_discard("cambió el alto de una fila");
    }
    rect
}

/// Un lugar de ancho fijo, para que lo de una fila quede debajo de lo de la otra.
pub fn columna(ui: &mut Ui, ancho: f32, f: impl FnOnce(&mut Ui)) {
    let alto = ui.available_height().min(40.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ancho, alto), Sense::hover());
    en(ui, rect, Layout::left_to_right(Align::Center), f);
}

/// Dos renglones, uno debajo del otro, centrados en el alto de la fila.
pub fn dos_renglones(ui: &mut Ui, primero: Texto, segundo: Texto) {
    let alto = [Letra::Fuerte, Letra::Chica]
        .map(|l| l.renglon().unwrap_or(19.0))
        .iter()
        .sum();
    let tamano = vec2(ui.available_width(), alto);
    ui.allocate_ui_with_layout(tamano, abajo(), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.add(primero.una_linea());
        ui.add(segundo.una_linea());
    });
}

/// El título de la pantalla y sus controles: a la derecha o, si le dejan poco lugar, debajo.
/// Devuelve hasta dónde llega.
pub fn cabecera(ui: &mut Ui, zona: Rect, t: &Titulo, controles: impl FnOnce(&mut Ui)) -> f32 {
    const ENTRE: f32 = 20.0;
    let id = ui.scope_id().with("ancho de los controles");
    let previo: f32 = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let queda = zona.width() - if previo > 1.0 { previo + ENTRE } else { 0.0 };
    let debajo = previo > 1.0 && queda < 340.0;

    let ancho = if debajo { zona.width() } else { queda };
    let texto = zona.with_max_x(zona.left() + ancho.max(120.0));
    let mut fin = en(ui, texto, abajo(), |ui| {
        ui.add(Texto::titulo(&t.titulo));
        if !t.bajada.is_empty() {
            ui.add_space(6.0);
            ui.add(Texto::nuevo(&t.bajada).suave());
        }
        ui.min_rect().bottom()
    });

    let (zona, layout) = if debajo {
        let zona = zona.with_min_y(fin + 12.0);
        (zona, Layout::left_to_right(Align::Min))
    } else {
        (zona, Layout::right_to_left(Align::Min))
    };
    let usado = en(ui, zona, layout, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        controles(ui);
        ui.min_rect()
    });
    if usado.width() > 1.0 {
        fin = fin.max(usado.bottom());
    }
    if (usado.width() - previo).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, usado.width()));
        ui.request_discard("se midieron los controles de la cabecera");
    }
    fin
}

/// El renglón de abajo: a la izquierda una frase, a la derecha los botones (el principal se
/// agrega primero).
pub fn pie(ui: &mut Ui, zona: Rect, frase: &str, botones: impl FnOnce(&mut Ui)) {
    let mut lado = ui.new_child(
        UiBuilder::new()
            .id_salt("pie")
            .max_rect(zona)
            .layout(Layout::right_to_left(Align::Center)),
    );
    lado.spacing_mut().item_spacing = vec2(10.0, 0.0);
    botones(&mut lado);
    let usado = lado.min_rect();
    let hasta = if usado.width() > 1.0 {
        usado.left() - 20.0
    } else {
        zona.right()
    };
    if hasta - zona.left() > 60.0 {
        let texto = zona.with_max_x(hasta);
        en(ui, texto, Layout::left_to_right(Align::Center), |ui| {
            ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
            let mut texto = Texto::nuevo(frase).suave();
            // Puede ocupar algo del aire que tiene alrededor. Si ni así entra, queda lo primero
            // que dice.
            if texto.alto(ui) > zona.height() + ABAJO / 2.0 {
                let primera = frase.split_inclusive(". ").next().unwrap_or(frase);
                texto = Texto::nuevo(primera.trim_end()).suave();
            }
            ui.add(texto);
        });
    }
}

/// Hasta dónde se estira la segunda de [`dos_columnas`].
const SEGUNDA: f32 = 600.0;

/// Dos columnas o, si no entran, una debajo de la otra.
pub fn dos_columnas(
    ui: &mut Ui,
    ancho_de_la_primera: f32,
    separacion: f32,
    primera: impl FnOnce(&mut Ui),
    segunda: impl FnOnce(&mut Ui),
) {
    let ancho = ui.available_width();
    if ancho < ancho_de_la_primera + separacion + 300.0 {
        primera(ui);
        ui.add_space(36.0);
        segunda(ui);
        return;
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.vertical(|ui| {
            ui.set_width(ancho_de_la_primera);
            primera(ui);
        });
        ui.add_space(separacion);
        ui.vertical(|ui| {
            // En una pantalla muy ancha no se estira: quedaría cada cosa en una punta.
            ui.set_width(ui.available_width().min(SEGUNDA));
            segunda(ui);
        });
    });
}

/// Todo el contenido de una hoja, que se desplaza si no entra.
pub fn desplazable(ui: &mut Ui, hoja: Rect, id: &str, f: impl FnOnce(&mut Ui)) {
    let zona = margen(hoja);
    // La barra va en el margen, no encima de lo que se lee.
    let con_barra = zona.with_max_x(hoja.right() - 6.0);
    let sobra = con_barra.right() - zona.right();
    en(ui, con_barra, abajo(), |ui| {
        ui.shrink_clip_rect(hoja);
        egui::ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink(false)
            // Sin pasar por encima de las esquinas redondeadas.
            .scroll_bar_rect(con_barra.shrink2(vec2(0.0, 8.0)))
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width() - sobra);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.add_space(30.0);
                f(ui);
                ui.add_space(30.0);
            });
    });
}

/// Algo que se puede cambiar: qué es, una aclaración y el control a la derecha.
pub fn ajuste(ui: &mut Ui, que: &str, detalle: &str, control: impl FnOnce(&mut Ui)) {
    // Con la letra más grande en una ventana chica no entran al lado: el control va abajo.
    if ui.available_width() < 440.0 {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.add(fuerte(que));
            if !detalle.is_empty() {
                ui.add_space(2.0);
                ui.add(chica(detalle));
            }
            ui.add_space(10.0);
            control(ui);
        });
        return;
    }
    a_la_derecha(ui, que, detalle, control);
}

/// Un [`ajuste`] con un control que siempre entra al lado.
pub fn a_la_derecha(ui: &mut Ui, que: &str, detalle: &str, control: impl FnOnce(&mut Ui)) {
    extremos(
        ui,
        40.0,
        |ui| {
            if detalle.is_empty() {
                ui.add(fuerte(que));
                return;
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.add(fuerte(que));
                ui.add_space(2.0);
                ui.add(chica(detalle));
            });
        },
        control,
    );
}

/// Un [`ajuste`] que se prende y se apaga. Devuelve si cambió.
pub fn si_o_no(ui: &mut Ui, valor: &mut bool, que: &str, detalle: &str) -> bool {
    let mut cambio = false;
    a_la_derecha(ui, que, detalle, |ui| {
        cambio = ui.add(Interruptor::nuevo(valor, que)).changed();
    });
    cambio
}
