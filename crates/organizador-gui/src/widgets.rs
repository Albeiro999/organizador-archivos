//! Widgets propios (dibujados con el `Painter`) para que la app no parezca un
//! formulario gris: botones, interruptor, control segmentado, chips, tarjetas.

use std::sync::Arc;

use eframe::egui::{
    self, text::LayoutJob, Align2, Color32, CornerRadius, CursorIcon, FontId, Galley,
    InnerResponse, Margin, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    TextFormat, Ui, Vec2,
};

use crate::iconos::{self, Icono};
use crate::tema::{self, Paleta, ALTO_BOTON, MARGEN_TARJETA, RADIO_BOTON, RADIO_TARJETA};

/// Paleta del tema activo en este `Ui`.
pub fn paleta(ui: &Ui) -> &'static Paleta {
    tema::paleta(ui.visuals().dark_mode)
}

/// Ancho de un texto en una sola línea.
pub fn ancho_texto(ui: &Ui, texto: &str, fuente: &FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(texto.to_string(), fuente.clone(), Color32::WHITE)
        .size()
        .x
}

/// Texto de una línea que se corta con `…` si no entra en `max_ancho`.
pub fn texto_truncado(
    painter: &Painter,
    texto: &str,
    fuente: FontId,
    color: Color32,
    max_ancho: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        texto.to_string(),
        TextFormat {
            font_id: fuente,
            color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_ancho.max(1.0));
    painter.layout_job(job)
}

/// Texto que corta en varias líneas (hasta `max_filas`).
pub fn texto_envuelto(
    painter: &Painter,
    texto: &str,
    fuente: FontId,
    color: Color32,
    max_ancho: f32,
    max_filas: usize,
) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        texto.to_string(),
        TextFormat {
            font_id: fuente,
            color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: max_ancho.max(1.0),
        max_rows: max_filas,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    painter.layout_job(job)
}

/// Como [`texto_envuelto`] pero con las líneas centradas respecto de `centro_x`.
pub fn texto_centrado(
    painter: &Painter,
    texto: &str,
    fuente: FontId,
    color: Color32,
    max_ancho: f32,
    max_filas: usize,
) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        texto.to_string(),
        TextFormat {
            font_id: fuente,
            color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: max_ancho.max(1.0),
        max_rows: max_filas,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    job.halign = egui::Align::Center;
    painter.layout_job(job)
}

/// Texto centrado verticalmente a partir de `x`, dentro de una fila.
pub fn texto_en_fila(
    painter: &Painter,
    x: f32,
    cy: f32,
    texto: &str,
    fuente: FontId,
    color: Color32,
    max_ancho: f32,
) -> f32 {
    let g = texto_truncado(painter, texto, fuente, color, max_ancho);
    let ancho = g.size().x;
    let pos = Pos2::new(x, cy - g.size().y / 2.0);
    painter.galley(pos, g, color);
    ancho
}

/// Tarjeta con fondo sutil, borde fino y esquinas redondeadas.
pub fn tarjeta<R>(ui: &mut Ui, contenido: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let p = paleta(ui);
    egui::Frame::new()
        .fill(p.tarjeta)
        .stroke(Stroke::new(1.0, p.borde))
        .corner_radius(CornerRadius::same(RADIO_TARJETA))
        .inner_margin(Margin::same(MARGEN_TARJETA))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contenido(ui)
        })
}

fn cursor(r: Response, activo: bool) -> Response {
    if activo {
        r.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        r
    }
}

/// Botón principal (relleno con el color de acento).
pub fn boton_primario(ui: &mut Ui, texto: &str, activo: bool, ancho: Option<f32>) -> Response {
    let p = paleta(ui);
    let f = FontId::proportional(16.5);
    let color = if activo {
        p.sobre_acento
    } else {
        p.texto_deshabilitado
    };
    let g = ui.painter().layout_no_wrap(texto.to_string(), f, color);
    let tam = Vec2::new(ancho.unwrap_or(g.size().x + 44.0), ALTO_BOTON + 8.0);
    let (rect, r) = ui.allocate_exact_size(
        tam,
        if activo {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let r = cursor(r, activo);
    let fondo = if !activo {
        p.deshabilitado
    } else if r.is_pointer_button_down_on() {
        p.acento_press
    } else if r.hovered() {
        p.acento_hover
    } else {
        p.acento
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIO_BOTON + 2), fondo);
    let pos = rect.center() - g.size() / 2.0;
    ui.painter().galley(pos, g, color);
    r
}

/// Botón secundario con borde, y un ícono opcional a la izquierda.
pub fn boton(ui: &mut Ui, icono: Option<Icono>, texto: &str, activo: bool) -> Response {
    let p = paleta(ui);
    let f = FontId::proportional(15.0);
    let color = if activo {
        p.texto
    } else {
        p.texto_deshabilitado
    };
    let g = ui.painter().layout_no_wrap(texto.to_string(), f, color);
    let ico = if icono.is_some() { 24.0 } else { 0.0 };
    let tam = Vec2::new(g.size().x + 28.0 + ico, ALTO_BOTON);
    let (rect, r) = ui.allocate_exact_size(
        tam,
        if activo {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let r = cursor(r, activo);
    let (fondo, borde, fg) = if !activo {
        (Color32::TRANSPARENT, p.borde, p.texto_deshabilitado)
    } else if r.hovered() {
        (p.acento_suave, p.acento, p.acento_texto)
    } else {
        (p.tarjeta, p.borde, p.texto)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(RADIO_BOTON),
        fondo,
        Stroke::new(1.0, borde),
        StrokeKind::Inside,
    );
    let g = ui
        .painter()
        .layout_no_wrap(texto.to_string(), FontId::proportional(15.0), fg);
    let mut x = rect.center().x - (g.size().x + ico) / 2.0;
    if let Some(i) = icono {
        iconos::dibujar(
            ui.painter(),
            i,
            Pos2::new(x + 8.0, rect.center().y),
            17.0,
            fg,
        );
        x += ico;
    }
    ui.painter()
        .galley(Pos2::new(x, rect.center().y - g.size().y / 2.0), g, fg);
    r
}

/// Botón cuadrado chico solo con ícono.
pub fn boton_icono(ui: &mut Ui, icono: Icono, tam: f32, ayuda: &str) -> Response {
    let p = paleta(ui);
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(tam), Sense::click());
    let r = cursor(r, true);
    let (fondo, fg) = if r.hovered() {
        (p.tarjeta_suave, p.texto)
    } else {
        (Color32::TRANSPARENT, p.texto_suave)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(8), fondo);
    iconos::dibujar(ui.painter(), icono, rect.center(), tam * 0.5, fg);
    r.on_hover_text(ayuda)
}

/// Dibuja un interruptor tipo "switch" (animado) en `rect`.
pub fn pintar_interruptor(ui: &Ui, rect: Rect, id: egui::Id, valor: bool) {
    let p = paleta(ui);
    let t = ui.ctx().animate_bool_responsive(id, valor);
    let fondo = p.deshabilitado.lerp_to_gamma(p.acento, t);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(12), fondo);
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t);
    ui.painter()
        .circle_filled(Pos2::new(x, rect.center().y), 9.0, Color32::WHITE);
}

/// Control segmentado. Devuelve `true` si cambió la selección.
pub fn segmentado(ui: &mut Ui, etiquetas: &[&str], actual: &mut usize) -> bool {
    let p = paleta(ui);
    let f = FontId::proportional(14.5);
    let ancho_total = ui.available_width();
    let altos = 38.0;
    let anchos: Vec<f32> = etiquetas.iter().map(|e| ancho_texto(ui, e, &f)).collect();
    let extra =
        ((ancho_total - 8.0 - anchos.iter().sum::<f32>()) / etiquetas.len() as f32).max(8.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ancho_total, altos), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(RADIO_BOTON + 1),
        p.campo,
        Stroke::new(1.0, p.borde),
        StrokeKind::Inside,
    );
    let mut cambio = false;
    let mut x = rect.left() + 4.0;
    for (i, e) in etiquetas.iter().enumerate() {
        let w = anchos[i] + extra;
        let celda = Rect::from_min_size(Pos2::new(x, rect.top() + 4.0), Vec2::new(w, altos - 8.0));
        let r = ui.interact(celda, ui.scope_id().with(("seg", i)), Sense::click());
        let r = cursor(r, true);
        let elegido = *actual == i;
        if elegido {
            ui.painter().rect(
                celda,
                CornerRadius::same(RADIO_BOTON - 2),
                p.acento_suave,
                Stroke::new(1.0, p.acento),
                StrokeKind::Inside,
            );
        } else if r.hovered() {
            ui.painter()
                .rect_filled(celda, CornerRadius::same(RADIO_BOTON - 2), p.tarjeta_suave);
        }
        let color = if elegido {
            p.acento_texto
        } else {
            p.texto_suave
        };
        ui.painter()
            .text(celda.center(), Align2::CENTER_CENTER, *e, f.clone(), color);
        if r.clicked() && !elegido {
            *actual = i;
            cambio = true;
        }
        x += w;
    }
    cambio
}

/// Chip redondeado (con puntito de color opcional). Sirve de leyenda y de filtro.
pub fn chip(
    ui: &mut Ui,
    color: Option<Color32>,
    texto: &str,
    elegido: bool,
    activo: bool,
) -> Response {
    let p = paleta(ui);
    let f = FontId::proportional(13.5);
    let g = ui.painter().layout_no_wrap(texto.to_string(), f, p.texto);
    let punto = if color.is_some() { 16.0 } else { 0.0 };
    let tam = Vec2::new(g.size().x + 24.0 + punto, 30.0);
    let (rect, r) = ui.allocate_exact_size(
        tam,
        if activo {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let r = cursor(r, activo);
    let (fondo, borde, fg) = if elegido {
        (p.acento_suave, p.acento, p.acento_texto)
    } else if r.hovered() && activo {
        (p.tarjeta_suave, p.acento, p.texto)
    } else if activo {
        (p.tarjeta, p.borde, p.texto)
    } else {
        (Color32::TRANSPARENT, p.borde, p.texto_deshabilitado)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(15),
        fondo,
        Stroke::new(1.0, borde),
        StrokeKind::Inside,
    );
    let mut x = rect.left() + 12.0;
    if let Some(c) = color {
        ui.painter()
            .circle_filled(Pos2::new(x + 4.0, rect.center().y), 4.5, c);
        x += punto;
    }
    let g = ui
        .painter()
        .layout_no_wrap(texto.to_string(), FontId::proportional(13.5), fg);
    ui.painter()
        .galley(Pos2::new(x, rect.center().y - g.size().y / 2.0), g, fg);
    r
}

/// Ancho que ocupa una insignia con ese texto.
pub fn ancho_insignia(painter: &Painter, texto: &str) -> f32 {
    painter
        .layout_no_wrap(
            texto.to_string(),
            FontId::proportional(13.0),
            Color32::WHITE,
        )
        .size()
        .x
        + 20.0
}

/// Insignia chica de estado (texto sobre fondo suave) con su borde izquierdo en `izq`.
pub fn insignia(
    painter: &Painter,
    izq: f32,
    cy: f32,
    texto: &str,
    fg: Color32,
    bg: Color32,
) -> f32 {
    let g = painter.layout_no_wrap(texto.to_string(), FontId::proportional(13.0), fg);
    let w = g.size().x + 20.0;
    let rect = Rect::from_min_size(Pos2::new(izq, cy - 11.0), Vec2::new(w, 22.0));
    painter.rect_filled(rect, CornerRadius::same(11), bg);
    painter.galley(Pos2::new(izq + 10.0, cy - g.size().y / 2.0), g, fg);
    w
}

/// Contorno de un rectángulo redondeado como lista de puntos (para dibujarlo punteado).
pub fn contorno_redondeado(rect: Rect, radio: f32) -> Vec<Pos2> {
    let mut pts = Vec::new();
    let esquinas = [
        (
            Pos2::new(rect.right() - radio, rect.top() + radio),
            -std::f32::consts::FRAC_PI_2,
        ),
        (Pos2::new(rect.right() - radio, rect.bottom() - radio), 0.0),
        (
            Pos2::new(rect.left() + radio, rect.bottom() - radio),
            std::f32::consts::FRAC_PI_2,
        ),
        (
            Pos2::new(rect.left() + radio, rect.top() + radio),
            std::f32::consts::PI,
        ),
    ];
    for (c, a0) in esquinas {
        for i in 0..=8 {
            let a = a0 + std::f32::consts::FRAC_PI_2 * i as f32 / 8.0;
            pts.push(Pos2::new(c.x + radio * a.cos(), c.y + radio * a.sin()));
        }
    }
    if let Some(&p0) = pts.first() {
        pts.push(p0);
    }
    pts
}

/// Borde punteado redondeado.
pub fn borde_punteado(painter: &Painter, rect: Rect, radio: f32, trazo: Stroke) {
    let pts = contorno_redondeado(rect, radio);
    painter.extend(Shape::dashed_line(&pts, trazo, 7.0, 5.0));
}

/// Dibuja `f` dentro de `rect` sin tocar el cursor del `Ui` padre (posición absoluta).
pub fn en_rect<R>(ui: &mut Ui, rect: Rect, f: impl FnOnce(&mut Ui) -> R) -> R {
    let mut hijo = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    f(&mut hijo)
}
