//! Textos con los estilos de la guía, y nombres de archivo que se cortan en el medio.

use std::borrow::Cow;
use std::sync::Arc;

use eframe::egui;
use egui::text::LayoutJob;
use egui::{Align, Color32, Galley, Response, Role, Sense, TextWrapMode, Ui, Widget, WidgetInfo};

use super::base::{pintar_renglon, renglon};
use crate::ui::fuentes::Letra;
use crate::ui::tema::Tema;

/// De qué color va un texto.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Color {
    Tinta,
    Suave,
    Otro(Color32),
}

impl Color {
    fn en(self, t: &Tema) -> Color32 {
        match self {
            Color::Tinta => t.tinta,
            Color::Suave => t.suave,
            Color::Otro(c) => c,
        }
    }
}

/// Un texto con uno de los estilos de la guía. Pasa de renglón si no entra.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct Texto {
    texto: String,
    letra: Letra,
    color: Color,
    renglon: Option<f32>,
    una_linea: bool,
}

impl Texto {
    pub fn nuevo(texto: impl Into<String>) -> Self {
        Texto {
            texto: texto.into(),
            letra: Letra::Cuerpo,
            color: Color::Tinta,
            renglon: None,
            una_linea: false,
        }
    }

    /// El título de la pantalla.
    pub fn titulo(texto: impl Into<String>) -> Self {
        Self::nuevo(texto).letra(Letra::Titulo)
    }

    /// El título de una parte de la pantalla.
    pub fn subtitulo(texto: impl Into<String>) -> Self {
        Self::nuevo(texto).letra(Letra::Subtitulo)
    }

    /// El título de un bloque chico.
    pub fn seccion(texto: impl Into<String>) -> Self {
        Self::nuevo(texto).letra(Letra::Seccion)
    }

    /// Varias frases seguidas: con más aire entre renglones.
    pub fn parrafo(texto: impl Into<String>) -> Self {
        Texto {
            renglon: Some(1.45),
            ..Self::nuevo(texto)
        }
    }

    pub fn letra(mut self, letra: Letra) -> Self {
        self.letra = letra;
        self
    }

    /// En el color secundario.
    pub fn suave(mut self) -> Self {
        self.color = Color::Suave;
        self
    }

    pub fn color(mut self, color: Color32) -> Self {
        self.color = Color::Otro(color);
        self
    }

    /// Nunca pasa de renglón: si no entra termina en puntos suspensivos y se lee entero al pasar
    /// por encima. Para nombres de archivo conviene [`Nombre`].
    pub fn una_linea(mut self) -> Self {
        self.una_linea = true;
        self
    }

    /// Lo que va a ocupar de alto.
    pub fn alto(&self, ui: &Ui) -> f32 {
        self.armar(ui).size().y
    }

    fn armar(&self, ui: &Ui) -> Arc<Galley> {
        let mut formato = self.letra.formato(Color32::PLACEHOLDER);
        if let Some(factor) = self.renglon {
            formato.line_height = Some(factor * self.letra.tamano());
        }
        let mut job = LayoutJob::single_section(self.texto.clone(), formato);
        job.wrap.max_width = ui.available_width();
        job.halign = ui.layout().horizontal_placement();
        if self.una_linea {
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
        } else if ui.wrap_mode() == TextWrapMode::Extend {
            job.wrap.max_width = f32::INFINITY;
        }
        ui.fonts_mut(|f| f.layout_job(job))
    }
}

impl Widget for Texto {
    fn ui(self, ui: &mut Ui) -> Response {
        let galley = self.armar(ui);
        let (rect, mut r) = ui.allocate_exact_size(galley.size(), Sense::hover());
        let rol = if self.letra.es_titulo() {
            Role::Heading
        } else {
            Role::Label
        };
        if !self.texto.is_empty() {
            r.widget_info(|| WidgetInfo::labeled(rol, ui.is_enabled(), &self.texto));
        }
        if ui.is_rect_visible(rect) {
            let pos = match galley.job.halign {
                Align::LEFT => rect.left_top(),
                Align::Center => rect.center_top(),
                Align::RIGHT => rect.right_top(),
            };
            let cortado = galley.elided;
            ui.painter()
                .galley(pos, galley, self.color.en(Tema::de(ui)));
            if cortado {
                r = r.on_hover_text(self.texto);
            }
        }
        r
    }
}

/// Un nombre de archivo o de carpeta en un renglón. Si no entra se corta en el medio, así se ven
/// el comienzo y la extensión, y se lee entero al pasar por encima.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct Nombre<'a> {
    nombre: &'a str,
    sigue: &'a str,
    letra: Letra,
    color: Color,
}

impl<'a> Nombre<'a> {
    pub fn nuevo(nombre: &'a str) -> Self {
        Nombre {
            nombre,
            sigue: "",
            letra: Letra::Nombre,
            color: Color::Tinta,
        }
    }

    /// Algo más en el mismo renglón, como la fecha. Se lee siempre entero: si no entra todo, se
    /// corta el nombre.
    pub fn seguido_de(mut self, sigue: &'a str) -> Self {
        self.sigue = sigue;
        self
    }

    pub fn letra(mut self, letra: Letra) -> Self {
        self.letra = letra;
        self
    }

    pub fn suave(mut self) -> Self {
        self.color = Color::Suave;
        self
    }

    /// Si entra sin cortarse en lo que queda del renglón.
    pub fn entra(&self, ui: &Ui) -> bool {
        !self.armar(ui).1
    }

    fn entero(&self) -> String {
        [self.nombre, self.sigue].concat()
    }

    /// Lo que se dibuja, y si hubo que cortarlo.
    fn armar(&self, ui: &Ui) -> (Arc<Galley>, bool) {
        let ancho = ui.available_width();
        let (galley, cortado) = cortar_en_el_medio(ui, &self.entero(), self.letra, ancho);
        if !cortado || self.sigue.is_empty() {
            return (galley, cortado);
        }
        let queda = ancho - renglon(ui, self.sigue, self.letra).size().x;
        let (nombre, _) = cortar_en_el_medio(ui, self.nombre, self.letra, queda);
        let juntos = [nombre.text(), self.sigue].concat();
        (renglon(ui, &juntos, self.letra), true)
    }
}

impl Widget for Nombre<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (galley, cortado) = self.armar(ui);
        let (rect, r) = ui.allocate_exact_size(galley.size(), Sense::hover());
        r.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), self.entero()));
        if ui.is_rect_visible(rect) {
            let color = self.color.en(Tema::de(ui));
            pintar_renglon(
                ui.painter(),
                &galley,
                rect.left(),
                rect.center().y,
                self.letra,
                color,
            );
        }
        if cortado {
            r.on_hover_text(self.entero())
        } else {
            r
        }
    }
}

/// Arma `texto` en un renglón de hasta `ancho` puntos; si no entra termina en puntos
/// suspensivos. Para nombres de carpeta, donde lo que importa es el comienzo.
pub(crate) fn cortar_al_final(ui: &Ui, texto: &str, letra: Letra, ancho: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(texto.to_owned(), letra.formato(Color32::PLACEHOLDER));
    job.break_on_newline = false;
    job.wrap = egui::text::TextWrapping::truncate_at_width(ancho);
    ui.fonts_mut(|f| f.layout_job(job))
}

/// `nombre` con las palabras en el orden en que se dibujan. egui arma bien cada palabra árabe o
/// hebrea, pero las pone de izquierda a derecha: la frase quedaría al revés.
fn de_izquierda_a_derecha(nombre: &str) -> Cow<'_, str> {
    let al_reves = |c: char| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}');
    if !nombre.contains(al_reves) {
        return Cow::Borrowed(nombre);
    }
    let (base, extension) = nombre.split_at(nombre.rfind('.').unwrap_or(nombre.len()));
    let mut palabras: Vec<&str> = base.split(' ').collect();
    let otra = |p: &str| p.contains(|c: char| c.is_alphabetic() && !al_reves(c));
    let mut i = 0;
    while i < palabras.len() {
        // Un número entre dos palabras va con ellas; en la punta, no.
        let seguidas = palabras[i..].iter().take_while(|p| !otra(p));
        let suyas = seguidas.collect::<Vec<_>>();
        let suyas = suyas
            .iter()
            .rposition(|p| p.contains(al_reves))
            .map_or(0, |ultima| ultima + 1);
        if suyas > 0 && palabras[i].contains(al_reves) {
            palabras[i..i + suyas].reverse();
            i += suyas;
        } else {
            i += 1;
        }
    }
    Cow::Owned(palabras.join(" ") + extension)
}

/// Lo menos que se deja ver antes de los puntos suspensivos y antes de la extensión.
const COMIENZO: usize = 4;
const FINAL: usize = 3;

/// Arma `nombre` en un renglón de hasta `ancho` puntos. Si no entra le saca del medio y deja a
/// la vista el comienzo y el final con la extensión: `vacaciones en la pl…2024.jpg`.
///
/// Devuelve si hubo que cortarlo.
pub fn cortar_en_el_medio(ui: &Ui, nombre: &str, letra: Letra, ancho: f32) -> (Arc<Galley>, bool) {
    let nombre = &*de_izquierda_a_derecha(nombre);
    let entero = renglon(ui, nombre, letra);
    if entero.size().x <= ancho {
        return (entero, false);
    }
    let puntos = renglon(ui, "…", letra).size().x;
    let glifos: &[_] = entero.rows.first().map_or(&[], |f| &f.glyphs);
    let total = glifos.len();
    // Un corte vale solo donde empieza algo que ocupa lugar: así no se parten un emoji
    // compuesto ni una letra y su tilde.
    let vale = |i: usize| i == 0 || i == total || glifos[i].advance_width > 0.0;
    let desde = |i: usize| glifos.get(i).map_or(entero.size().x, |g| g.pos.x);

    let extension = nombre
        .rfind('.')
        .filter(|&i| i > 0 && nombre.len() - i <= 9)
        .map_or(0, |i| nombre[i..].chars().count());
    let disponible = ancho - puntos;

    // Al final le toca la extensión con un poco del nombre, hasta dos quintos del lugar.
    let mut fin = total.saturating_sub(extension);
    while fin > 0 {
        let antes = fin - 1;
        let final_ancho = entero.size().x - desde(antes);
        let vistos = total - extension - antes;
        let tope = if vistos <= FINAL { 0.6 } else { 0.4 };
        if final_ancho > disponible * tope {
            break;
        }
        fin = antes;
    }
    while !vale(fin) {
        fin += 1;
    }
    let mut hasta = 0;
    let lugar = disponible - (entero.size().x - desde(fin));
    while hasta < fin && desde(hasta + 1) <= lugar {
        hasta += 1;
    }
    while !vale(hasta) {
        hasta -= 1;
    }
    if hasta < COMIENZO && extension > 0 {
        // Angostísimo: vale más el comienzo que la extensión.
        fin = total;
        hasta = 0;
        while hasta < total && desde(hasta + 1) <= disponible {
            hasta += 1;
        }
        while !vale(hasta) {
            hasta -= 1;
        }
    }

    // El dibujo final puede medir apenas distinto por cómo se juntan las letras.
    loop {
        let comienzo: String = nombre.chars().take(hasta).collect();
        let cola: String = nombre.chars().skip(fin).collect();
        let galley = renglon(
            ui,
            &format!("{}…{}", comienzo.trim_end(), cola.trim_start()),
            letra,
        );
        if galley.size().x <= ancho || hasta == 0 {
            return (galley, true);
        }
        hasta -= 1;
        while !vale(hasta) {
            hasta -= 1;
        }
    }
}

/// Alto de un renglón de `letra`.
pub(crate) fn alto_de(ui: &Ui, letra: Letra) -> f32 {
    letra
        .renglon()
        .unwrap_or_else(|| ui.fonts_mut(|f| f.row_height(&letra.fuente())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lo_que_se_lee_al_reves_queda_en_orden() {
        for (nombre, dibujo) in [
            ("foto.jpg", "foto.jpg"),
            ("א ב ג.pdf", "ג ב א.pdf"),
            ("informe א ב final.pdf", "informe ב א final.pdf"),
            ("א 12 ב 3.pdf", "ב 12 א 3.pdf"),
            ("ב  א", "א  ב"),
        ] {
            assert_eq!(de_izquierda_a_derecha(nombre), dibujo);
        }
    }

    /// Con poco lugar, «21 de junio» no puede terminar leyéndose «1 de junio».
    #[test]
    fn la_fecha_que_sigue_a_un_nombre_se_lee_entera() {
        let ctx = egui::Context::default();
        crate::ui::instalar(&ctx, false);
        let nombre = Nombre::nuevo("VID-20260614-WA0007.mp4").seguido_de(", 21 de junio");
        let mut salida = ctx.run_ui(Default::default(), |ui| {
            for (ancho, cortado) in [(600.0, false), (240.0, true), (170.0, true)] {
                ui.set_max_width(ancho);
                let (galley, corta) = nombre.armar(ui);
                let dice = galley.text();
                assert_eq!(corta, cortado, "{ancho}: {dice}");
                assert!(galley.size().x <= ancho + 1.0, "{ancho}: {dice}");
                assert!(dice.starts_with("VID-"), "{dice}");
                assert!(dice.ends_with(", 21 de junio"), "{dice}");
            }
        });
        salida.textures_delta.clear();
    }
}
