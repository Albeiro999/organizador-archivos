//! Colores, espaciados y estilos de la interfaz, para tema claro y oscuro.
//!
//! Todo lo que se ve sale de acá: [`CLARO`] y [`OSCURO`] son paletas completas
//! y [`aplicar`] las instala en egui (colores de widgets, tipografías, márgenes).

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Theme, Visuals,
};

use crate::resumen::indice_categoria;

/// Radio de las tarjetas.
pub const RADIO_TARJETA: u8 = 14;
/// Radio de botones y campos.
pub const RADIO_BOTON: u8 = 10;
/// Aire dentro de una tarjeta.
pub const MARGEN_TARJETA: i8 = 16;
/// Ancho de la barra lateral.
pub const ANCHO_BARRA: f32 = 188.0;
/// Alto de los botones grandes.
pub const ALTO_BOTON: f32 = 38.0;

/// Colores de una variante (claro u oscuro).
#[derive(Debug, Clone, Copy)]
pub struct Paleta {
    /// Fondo del contenido.
    pub fondo: Color32,
    /// Fondo de la barra lateral.
    pub barra: Color32,
    /// Fondo de tarjetas.
    pub tarjeta: Color32,
    /// Fondo de tarjetas con el mouse encima / filas alternas.
    pub tarjeta_suave: Color32,
    /// Bordes sutiles.
    pub borde: Color32,
    /// Texto principal.
    pub texto: Color32,
    /// Texto secundario.
    pub texto_suave: Color32,
    /// Color de acento (botón primario, selección).
    pub acento: Color32,
    /// Acento con el mouse encima.
    pub acento_hover: Color32,
    /// Acento al presionar.
    pub acento_press: Color32,
    /// Fondo suave del acento (ítem seleccionado, realce).
    pub acento_suave: Color32,
    /// Texto/ícono en color de acento sobre fondo normal.
    pub acento_texto: Color32,
    /// Texto sobre el acento.
    pub sobre_acento: Color32,
    /// Éxito.
    pub ok: Color32,
    /// Fondo de éxito.
    pub ok_suave: Color32,
    /// Atención.
    pub atencion: Color32,
    /// Fondo de atención.
    pub atencion_suave: Color32,
    /// Error.
    pub error: Color32,
    /// Fondo de error.
    pub error_suave: Color32,
    /// Fondo de campos de texto.
    pub campo: Color32,
    /// Botón deshabilitado (fondo).
    pub deshabilitado: Color32,
    /// Texto deshabilitado.
    pub texto_deshabilitado: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Tema claro.
pub const CLARO: Paleta = Paleta {
    fondo: rgb(0xF4F5FA),
    barra: rgb(0xFFFFFF),
    tarjeta: rgb(0xFFFFFF),
    tarjeta_suave: rgb(0xF0F2F9),
    borde: rgb(0xE1E4EF),
    texto: rgb(0x1A1E33),
    texto_suave: rgb(0x646A86),
    acento: rgb(0x4257E0),
    acento_hover: rgb(0x3447C9),
    acento_press: rgb(0x2B3BB0),
    acento_suave: rgb(0xE6E9FD),
    acento_texto: rgb(0x3447C9),
    sobre_acento: rgb(0xFFFFFF),
    ok: rgb(0x16794A),
    ok_suave: rgb(0xE2F5EA),
    atencion: rgb(0x9A5B00),
    atencion_suave: rgb(0xFFF1D6),
    error: rgb(0xBF2B2B),
    error_suave: rgb(0xFDE6E6),
    campo: rgb(0xF0F2F9),
    deshabilitado: rgb(0xDADDEA),
    texto_deshabilitado: rgb(0x8C91A8),
};

/// Tema oscuro.
pub const OSCURO: Paleta = Paleta {
    fondo: rgb(0x13151D),
    barra: rgb(0x0E1016),
    tarjeta: rgb(0x1C1F2B),
    tarjeta_suave: rgb(0x242837),
    borde: rgb(0x2C3042),
    texto: rgb(0xEAECF5),
    texto_suave: rgb(0x9CA2BC),
    acento: rgb(0x5C70F2),
    acento_hover: rgb(0x7184FF),
    acento_press: rgb(0x4B5EDB),
    acento_suave: rgb(0x262C55),
    acento_texto: rgb(0xA9B6FF),
    sobre_acento: rgb(0xFFFFFF),
    ok: rgb(0x5BD698),
    ok_suave: rgb(0x173626),
    atencion: rgb(0xF4B84A),
    atencion_suave: rgb(0x3A2F14),
    error: rgb(0xFF8080),
    error_suave: rgb(0x3E1D22),
    campo: rgb(0x13151D),
    deshabilitado: rgb(0x2A2E3F),
    texto_deshabilitado: rgb(0x6D738D),
};

/// Paleta según el tema activo.
pub fn paleta(oscuro: bool) -> &'static Paleta {
    if oscuro {
        &OSCURO
    } else {
        &CLARO
    }
}

/// Un color fijo por categoría (el mismo en los dos temas), en el orden de la
/// tabla del núcleo; la última posición es para categorías desconocidas.
const COLORES_CATEGORIA: [Color32; 14] = [
    rgb(0x3B82F6), // Imágenes
    rgb(0x6366F1), // Documentos
    rgb(0x10B981), // Hojas de cálculo
    rgb(0xF59E0B), // Presentaciones
    rgb(0xEF4444), // PDF
    rgb(0xA855F7), // Videos
    rgb(0xEC4899), // Música
    rgb(0xF97316), // Comprimidos
    rgb(0x64748B), // Programas e instaladores
    rgb(0x14B8A6), // Código
    rgb(0x84CC16), // Fuentes
    rgb(0xA16207), // Libros electrónicos
    rgb(0x06B6D4), // Diseño
    rgb(0x94A3B8), // Otros
];

/// Color de una categoría por su nombre.
pub fn color_categoria(nombre: &str) -> Color32 {
    let i = indice_categoria(nombre).min(COLORES_CATEGORIA.len() - 1);
    COLORES_CATEGORIA[i]
}

fn visuals(p: &Paleta, dark: bool) -> Visuals {
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let radio = CornerRadius::same(RADIO_BOTON);
    v.panel_fill = p.fondo;
    v.window_fill = p.tarjeta;
    v.window_stroke = Stroke::new(1.0, p.borde);
    v.window_corner_radius = CornerRadius::same(RADIO_TARJETA + 2);
    v.menu_corner_radius = radio;
    v.extreme_bg_color = p.campo;
    v.text_edit_bg_color = Some(p.campo);
    v.faint_bg_color = p.tarjeta_suave;
    v.weak_text_color = Some(p.texto_suave);
    v.hyperlink_color = p.acento_texto;
    v.warn_fg_color = p.atencion;
    v.error_fg_color = p.error;
    v.selection.bg_fill = p.acento_suave;
    v.selection.stroke = Stroke::new(1.0, p.acento_texto);
    v.window_shadow = egui::Shadow {
        offset: [0, 10],
        blur: 32,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 140 } else { 50 }),
    };
    v.popup_shadow = v.window_shadow;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.tarjeta;
    w.noninteractive.weak_bg_fill = p.tarjeta;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.borde);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.texto);
    w.noninteractive.corner_radius = radio;
    for (wv, fondo) in [
        (&mut w.inactive, p.tarjeta_suave),
        (&mut w.hovered, p.acento_suave),
        (&mut w.active, p.acento_suave),
        (&mut w.open, p.acento_suave),
    ] {
        wv.bg_fill = fondo;
        wv.weak_bg_fill = fondo;
        wv.corner_radius = radio;
        wv.bg_stroke = Stroke::new(1.0, p.borde);
        wv.fg_stroke = Stroke::new(1.0, p.texto);
    }
    w.hovered.bg_stroke = Stroke::new(1.0, p.acento);
    w.hovered.expansion = 0.0;
    w.active.bg_stroke = Stroke::new(1.5, p.acento);
    w.active.expansion = 0.0;
    v
}

/// Instala estilos para los dos temas. Se llama una vez al crear la ventana.
pub fn aplicar(ctx: &egui::Context) {
    for (tema, p, dark) in [(Theme::Light, &CLARO, false), (Theme::Dark, &OSCURO, true)] {
        ctx.set_visuals_of(tema, visuals(p, dark));
        ctx.style_mut_of(tema, |s| {
            s.text_styles = [
                (
                    TextStyle::Heading,
                    FontId::new(26.0, FontFamily::Proportional),
                ),
                (
                    TextStyle::Name("Titulo".into()),
                    FontId::new(19.0, FontFamily::Proportional),
                ),
                (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
                (
                    TextStyle::Button,
                    FontId::new(15.0, FontFamily::Proportional),
                ),
                (
                    TextStyle::Small,
                    FontId::new(13.0, FontFamily::Proportional),
                ),
                (
                    TextStyle::Monospace,
                    FontId::new(14.0, FontFamily::Monospace),
                ),
            ]
            .into();
            s.spacing.item_spacing = egui::vec2(10.0, 10.0);
            s.spacing.button_padding = egui::vec2(14.0, 8.0);
            s.spacing.interact_size = egui::vec2(36.0, 34.0);
            s.spacing.window_margin = Margin::same(22);
            s.spacing.scroll.floating = true;
            s.spacing.scroll.bar_width = 8.0;
            s.spacing.scroll.foreground_color = false;
            s.interaction.tooltip_delay = 0.35;
        });
    }
}

/// Estilo de texto de títulos de sección.
pub fn titulo() -> TextStyle {
    TextStyle::Name("Titulo".into())
}
