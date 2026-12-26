//! Los colores, en claro y en oscuro, y cómo se le pasan a egui para que lo suyo (menús,
//! ayudas, barras de desplazamiento, texto elegido) combine con lo propio.

use eframe::egui;
use egui::style::{ScrollAnimation, ScrollStyle, WidgetVisuals};
use egui::{Color32, CornerRadius, Margin, Shadow, Stroke, Style, TextStyle, Theme, Ui, Vec2};

use super::fuentes::Letra;
use super::iconos::Icono;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Texto oscuro de los dos temas: es el que va sobre amarillo y sobre colores claros.
const TINTA: Color32 = rgb(0x16202e);

/// Todos los colores de un tema. Se pide con [`Tema::de`].
#[derive(Debug, PartialEq)]
pub struct Tema {
    pub oscuro: bool,
    /// Fondo de la ventana.
    pub mesa: Color32,
    /// Superficie de trabajo.
    pub hoja: Color32,
    /// Texto.
    pub tinta: Color32,
    /// Texto secundario.
    pub suave: Color32,
    /// Separadores y borde de botones.
    pub linea: Color32,
    /// Borde de casillas, interruptor apagado, carpetas que no son una categoría.
    pub control: Color32,
    /// Acción principal y lo activo.
    pub amarillo: Color32,
    /// Recuadro de invitación.
    pub amarillo_suave: Color32,
    /// Texto e íconos sobre amarillo, siempre oscuros.
    pub sobre_amarillo: Color32,
    /// Buscadores, fila elegida, fondo de segmentos.
    pub campo: Color32,
    /// Pestaña no elegida.
    pub tab: Color32,
    /// Segmento elegido, dentro de `campo`.
    pub segmento: Color32,
    /// Salió bien.
    pub ok: Color32,
    pub ok_suave: Color32,
    /// Falló algo. Nunca se muestra verde si algo falló.
    pub mal: Color32,
    pub mal_suave: Color32,
    /// Ícono de un aviso que pide atención, sobre `amarillo_suave`.
    pub atencion: Color32,
    /// Lengüeta de atrás de las carpetas dibujadas.
    pub carpeta_atras: Color32,
}

pub static CLARO: Tema = Tema {
    oscuro: false,
    mesa: rgb(0xe6ebf0),
    hoja: rgb(0xffffff),
    tinta: TINTA,
    suave: rgb(0x566273),
    linea: rgb(0xdbe2ea),
    control: rgb(0x8794a4),
    amarillo: rgb(0xffc531),
    amarillo_suave: rgb(0xfff1c9),
    sobre_amarillo: TINTA,
    campo: rgb(0xf1f4f8),
    tab: rgb(0xd3dbe4),
    segmento: rgb(0xffffff),
    ok: rgb(0x137a4b),
    ok_suave: rgb(0xdff4e8),
    mal: rgb(0xb3261e),
    mal_suave: rgb(0xfde8e6),
    atencion: rgb(0x8a5a00),
    carpeta_atras: rgb(0xeaa800),
};

pub static OSCURO: Tema = Tema {
    oscuro: true,
    mesa: rgb(0x101924),
    hoja: rgb(0x1a2532),
    tinta: rgb(0xeef3f8),
    suave: rgb(0xa3b1c1),
    linea: rgb(0x2c3a4a),
    control: rgb(0x6f8094),
    amarillo: rgb(0xffc531),
    amarillo_suave: rgb(0x3b3418),
    sobre_amarillo: TINTA,
    campo: rgb(0x131d29),
    tab: rgb(0x1f2c3b),
    segmento: rgb(0x2b3a4b),
    ok: rgb(0x6fd8a2),
    ok_suave: rgb(0x173527),
    mal: rgb(0xff9f96),
    mal_suave: rgb(0x47201f),
    atencion: rgb(0xffc531),
    carpeta_atras: rgb(0xeaa800),
};

/// Cómo se ve cada categoría: nombres con que aparece (el completo y el corto), ícono y color
/// en claro y en oscuro.
///
/// El color dice la familia; el ícono, cuál es. Los pares de una misma familia se eligieron
/// para distinguirse también con daltonismo, y todos los oscuros contrastan 3:1 con la hoja.
struct Apariencia {
    nombres: &'static [&'static str],
    icono: Icono,
    claro: Color32,
    oscuro: Color32,
}

const fn cat(
    nombres: &'static [&'static str],
    icono: Icono,
    claro: u32,
    oscuro: u32,
) -> Apariencia {
    Apariencia {
        nombres,
        icono,
        claro: rgb(claro),
        oscuro: rgb(oscuro),
    }
}

static CATEGORIAS: [Apariencia; 20] = [
    cat(&["Imágenes"], Icono::Imagenes, 0x09a37f, 0x147f64),
    cat(&["Videos"], Icono::Videos, 0x6d30a6, 0xb07ef6),
    cat(&["Música"], Icono::Musica, 0xdb6abe, 0xc245a5),
    cat(&["Documentos"], Icono::Documentos, 0x5275eb, 0x4a6de5),
    cat(&["PDF"], Icono::Pdf, 0xc40132, 0xca3a3a),
    cat(
        &["Hojas de cálculo", "Planillas"],
        Icono::Planillas,
        0x35630a,
        0x1db870,
    ),
    cat(&["Comprimidos"], Icono::Comprimidos, 0xcf6c0c, 0xd08d06),
    cat(
        &["Programas e instaladores", "Programas"],
        Icono::Programas,
        0x5c6b80,
        0x93a1b5,
    ),
    cat(&["Otros"], Icono::Otros, 0xa3aebb, 0x5f6f82),
    cat(&["Diseño"], Icono::Diseno, 0x0b6b5c, 0x5cc4bb),
    cat(
        &["Proyectos de edición"],
        Icono::Edicion,
        0xa06fd6,
        0xcba6fa,
    ),
    cat(&["Juegos"], Icono::Juegos, 0xa83a8c, 0xe47fd4),
    cat(
        &["Libros electrónicos", "Libros"],
        Icono::Libros,
        0x2746a6,
        0x7089c9,
    ),
    cat(
        &["Correo y contactos", "Correo"],
        Icono::Correo,
        0x3f9fd8,
        0x45b0ee,
    ),
    cat(
        &["Presentaciones"],
        Icono::Presentaciones,
        0xee6a54,
        0xee7c5e,
    ),
    cat(
        &["Datos y copias de seguridad", "Datos"],
        Icono::Datos,
        0x7ba43a,
        0xb6ca54,
    ),
    cat(
        &["Certificados y claves"],
        Icono::Certificados,
        0x96530f,
        0xcda57e,
    ),
    cat(&["Código"], Icono::Codigo, 0x35455c, 0xa9c2e0),
    cat(&["Fuentes"], Icono::Tipografias, 0x8a97a8, 0xdfe4ea),
    cat(
        &["Enlaces y torrents", "Enlaces"],
        Icono::Enlaces,
        0x7d8794,
        0x86888c,
    ),
];

fn apariencia(categoria: &str) -> Option<&'static Apariencia> {
    CATEGORIAS.iter().find(|a| a.nombres.contains(&categoria))
}

impl Tema {
    /// El tema con el que se está dibujando `ui`.
    pub fn de(ui: &Ui) -> &'static Tema {
        Self::del_modo(ui.visuals().dark_mode)
    }

    pub fn del_modo(oscuro: bool) -> &'static Tema {
        if oscuro {
            &OSCURO
        } else {
            &CLARO
        }
    }

    /// Color de una carpeta de destino. Depende solo del nombre, nunca del lugar que ocupa.
    /// Las que no son una categoría (`2024`, `Facturas`) van con el color neutro.
    pub fn color_de(&self, categoria: &str) -> Color32 {
        match apariencia(categoria) {
            Some(a) if self.oscuro => a.oscuro,
            Some(a) => a.claro,
            None => self.control,
        }
    }

    /// Blanco o tinta: lo que más contraste sobre `fondo`.
    pub fn sobre(&self, fondo: Color32) -> Color32 {
        if contraste(Color32::WHITE, fondo) >= contraste(TINTA, fondo) {
            Color32::WHITE
        } else {
            TINTA
        }
    }

    /// Texto de una pestaña no elegida: el suave común no llega a leerse bien ahí.
    pub(crate) fn suave_sobre_tab(&self) -> Color32 {
        mezclar(self.suave, self.tinta, 0.12)
    }

    /// Un borde o un fondo al pasar por encima: un paso hacia la tinta.
    pub(crate) fn encima(&self, color: Color32, cuanto: f32) -> Color32 {
        mezclar(color, self.tinta, cuanto)
    }
}

/// Ícono de una carpeta de destino.
pub fn icono_de(categoria: &str) -> Icono {
    match apariencia(categoria) {
        Some(a) => a.icono,
        None if categoria == organizador_core::categorias::COPIAS => Icono::Copias,
        None => Icono::Carpeta,
    }
}

/// `a` corrido hacia `b` en la proporción `t` (0 a 1).
pub(crate) fn mezclar(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

fn luminancia(c: Color32) -> f32 {
    let lineal = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lineal(c.r()) + 0.7152 * lineal(c.g()) + 0.0722 * lineal(c.b())
}

/// Contraste entre dos colores opacos según WCAG: de 1 (iguales) a 21 (negro y blanco).
pub fn contraste(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminancia(a), luminancia(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Le pasa los dos temas a egui. `animaciones`: `false` si el sistema pide que no haya.
pub(super) fn instalar(ctx: &egui::Context, animaciones: bool) {
    ctx.set_style_of(Theme::Light, estilo(&CLARO, animaciones));
    ctx.set_style_of(Theme::Dark, estilo(&OSCURO, animaciones));
}

fn estilo(t: &Tema, animaciones: bool) -> Style {
    let mut s = if t.oscuro {
        Theme::Dark.default_style()
    } else {
        Theme::Light.default_style()
    };

    s.text_styles = Letra::TODAS
        .iter()
        .map(|l| (l.estilo(), l.fuente()))
        .chain([
            (TextStyle::Body, Letra::Cuerpo.fuente()),
            (TextStyle::Button, Letra::Fuerte.fuente()),
            (TextStyle::Small, Letra::Chica.fuente()),
            (TextStyle::Heading, Letra::Subtitulo.fuente()),
            (TextStyle::Monospace, Letra::Cuerpo.fuente()),
        ])
        .collect();

    s.animation_time = if animaciones { 0.12 } else { 0.0 };
    s.scroll_animation = if animaciones {
        ScrollAnimation::default()
    } else {
        ScrollAnimation::none()
    };

    s.interaction.selectable_labels = false;
    s.interaction.tooltip_delay = 0.45;

    let e = &mut s.spacing;
    e.item_spacing = Vec2::splat(8.0);
    e.button_padding = Vec2::new(16.0, 8.0);
    // Alto mínimo de un renglón: el de los botones lo pone cada uno.
    e.interact_size = Vec2::new(40.0, 24.0);
    e.menu_margin = Margin::same(6);
    e.window_margin = Margin::same(24);
    e.icon_width = 18.0;
    e.icon_width_inner = 13.0;
    e.icon_spacing = 10.0;
    e.tooltip_width = 360.0;
    e.menu_width = 320.0;
    // Barra fina y siempre visible cuando hay más para ver; se ensancha al acercarse.
    e.scroll = ScrollStyle {
        bar_width: 9.0,
        floating_width: 5.0,
        floating_allocated_width: 9.0,
        handle_min_length: 32.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 3.0,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        dormant_handle_opacity: 0.24,
        active_handle_opacity: 0.38,
        interact_handle_opacity: 0.62,
        foreground_color: true,
        ..ScrollStyle::thin()
    };

    let v = &mut s.visuals;
    v.override_text_color = None;
    v.weak_text_color = Some(t.suave);
    v.hyperlink_color = t.tinta;
    v.faint_bg_color = t.campo;
    v.extreme_bg_color = t.campo;
    v.text_edit_bg_color = Some(t.campo);
    v.warn_fg_color = t.atencion;
    v.error_fg_color = t.mal;
    v.panel_fill = t.mesa;
    v.window_fill = t.hoja;
    v.window_stroke = Stroke::new(1.0, t.linea);
    v.window_corner_radius = CornerRadius::same(18);
    v.menu_corner_radius = CornerRadius::same(12);
    v.popup_shadow = sombra(t, 6, 20);
    v.window_shadow = sombra(t, 16, 48);
    v.selection.bg_fill = if t.oscuro {
        mezclar(t.campo, t.amarillo, 0.34)
    } else {
        mezclar(t.hoja, t.amarillo, 0.55)
    };
    v.selection.stroke = Stroke::new(1.0, t.tinta);
    v.text_cursor.stroke = Stroke::new(2.0, t.tinta);
    v.disabled_alpha = 0.45;

    let vis = |fondo: Color32, borde: Color32, texto: Color32| WidgetVisuals {
        bg_fill: fondo,
        weak_bg_fill: fondo,
        bg_stroke: Stroke::new(1.4, borde),
        corner_radius: CornerRadius::same(11),
        fg_stroke: Stroke::new(1.5, texto),
        expansion: 0.0,
    };
    v.widgets.noninteractive = WidgetVisuals {
        bg_stroke: Stroke::new(1.0, t.linea),
        ..vis(t.hoja, t.linea, t.tinta)
    };
    v.widgets.inactive = vis(t.hoja, t.linea, t.tinta);
    v.widgets.hovered = vis(
        t.encima(t.hoja, 0.03),
        mezclar(t.linea, t.control, 0.75),
        t.tinta,
    );
    v.widgets.active = vis(t.campo, t.control, t.tinta);
    v.widgets.open = vis(t.campo, t.control, t.tinta);
    s
}

/// Sombra de lo que flota de verdad (menús y diálogos): del color de la tinta y bien abierta.
fn sombra(t: &Tema, caida: i8, difusa: u8) -> Shadow {
    Shadow {
        offset: [0, caida],
        blur: difusa,
        spread: 0,
        color: if t.oscuro {
            Color32::from_black_alpha(110)
        } else {
            Color32::from_rgba_unmultiplied(0x16, 0x20, 0x2e, 34)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use organizador_core::categorias::{nombres_de_categorias, nombres_simples, COPIAS};

    fn temas() -> [&'static Tema; 2] {
        [&CLARO, &OSCURO]
    }

    #[test]
    fn el_texto_se_lee_sobre_cualquier_fondo_donde_va() {
        for t in temas() {
            let pares = [
                ("tinta/hoja", t.tinta, t.hoja),
                ("tinta/mesa", t.tinta, t.mesa),
                ("tinta/campo", t.tinta, t.campo),
                ("tinta/segmento", t.tinta, t.segmento),
                ("tinta/amarillo suave", t.tinta, t.amarillo_suave),
                ("tinta/ok suave", t.tinta, t.ok_suave),
                ("tinta/mal suave", t.tinta, t.mal_suave),
                ("suave/hoja", t.suave, t.hoja),
                ("suave/mesa", t.suave, t.mesa),
                ("suave/campo", t.suave, t.campo),
                ("suave sobre tab", t.suave_sobre_tab(), t.tab),
                ("sobre amarillo", t.sobre_amarillo, t.amarillo),
                ("ok/hoja", t.ok, t.hoja),
                ("ok/ok suave", t.ok, t.ok_suave),
                ("mal/hoja", t.mal, t.hoja),
                ("mal/mal suave", t.mal, t.mal_suave),
                ("atención/amarillo suave", t.atencion, t.amarillo_suave),
            ];
            for (que, texto, fondo) in pares {
                let c = contraste(texto, fondo);
                assert!(c >= 4.5, "{que} (oscuro: {}): {c:.2}", t.oscuro);
            }
            let c = contraste(t.control, t.hoja);
            assert!(c >= 3.0, "control/hoja (oscuro: {}): {c:.2}", t.oscuro);
        }
    }

    #[test]
    fn cada_categoria_tiene_su_icono_y_su_color() {
        for t in temas() {
            let mut vistos = Vec::new();
            for nombre in nombres_de_categorias() {
                assert_ne!(icono_de(nombre), Icono::Carpeta, "{nombre}");
                vistos.push((t.color_de(nombre).to_array(), icono_de(nombre) as u32));
            }
            let total = vistos.len();
            let mut colores: Vec<_> = vistos.iter().map(|v| v.0).collect();
            let mut iconos: Vec<_> = vistos.iter().map(|v| v.1).collect();
            colores.sort_unstable();
            colores.dedup();
            iconos.sort_unstable();
            iconos.dedup();
            assert_eq!(colores.len(), total, "hay dos categorías del mismo color");
            assert_eq!(iconos.len(), total, "hay dos categorías con el mismo ícono");
            for nombre in nombres_simples() {
                assert_ne!(icono_de(nombre), Icono::Carpeta, "{nombre}");
            }
        }
    }

    #[test]
    fn el_nombre_corto_y_el_largo_se_ven_igual() {
        for (largo, corto) in [
            ("Programas e instaladores", "Programas"),
            ("Hojas de cálculo", "Planillas"),
            ("Libros electrónicos", "Libros"),
        ] {
            assert_eq!(icono_de(largo), icono_de(corto));
            assert_eq!(CLARO.color_de(largo), CLARO.color_de(corto));
        }
    }

    #[test]
    fn lo_que_no_es_una_categoria_va_con_carpeta_neutra() {
        for nombre in ["2024", "Facturas", "", "imágenes"] {
            assert_eq!(icono_de(nombre), Icono::Carpeta);
            assert_eq!(CLARO.color_de(nombre), CLARO.control);
        }
        assert_eq!(icono_de(COPIAS), Icono::Copias);
    }

    /// Un cuadradito tiene que verse sobre la hoja, y el dibujo de adentro, sobre el cuadradito.
    #[test]
    fn los_colores_de_categoria_se_distinguen_del_fondo() {
        for a in &CATEGORIAS {
            let c = contraste(a.oscuro, OSCURO.hoja);
            assert!(c >= 3.0, "{:?} en oscuro: {c:.2}", a.nombres);
            for (t, color) in [(&CLARO, a.claro), (&OSCURO, a.oscuro)] {
                let c = contraste(t.sobre(color), color);
                assert!(c >= 3.0, "ícono de {:?}: {c:.2}", a.nombres);
            }
        }
    }
}
