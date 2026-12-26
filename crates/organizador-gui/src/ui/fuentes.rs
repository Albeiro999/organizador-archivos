//! Las letras: Atkinson Hyperlegible Next para leer y Gabarito para títulos, cantidades y el
//! botón principal. Van incluidas en el programa, así se ve igual en cualquier computadora.
//!
//! Lo que no tienen (otros alfabetos, emojis en nombres de archivo) lo pone el sistema: eframe
//! busca una letra instalada la primera vez que hace falta.
//!
//! Los archivos salen de las versiones oficiales, recortados a latín, puntuación y símbolos:
//! `pyftsubset Original.ttf --unicodes=U+0020-024F,… --layout-features=ccmp,locl,liga,calt,kern,mark,mkmk`.
//! Las dos letras tienen licencia OFL (en `assets/fuentes/`).

use std::sync::Arc;

use eframe::egui;
use egui::epaint::text::{FontTweak, VariationCoords};
use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, TextFormat, TextStyle};

const ATKINSON: &[u8] = include_bytes!("../../assets/fuentes/AtkinsonHyperlegibleNext.ttf");
const GABARITO: &[u8] = include_bytes!("../../assets/fuentes/Gabarito.ttf");

/// Alto de las mayúsculas respecto del tamaño de la letra: con esto se centra el texto en un
/// botón por lo que se ve y no por la caja, que deja más aire abajo que arriba.
const MAYUSCULA_ATKINSON: f32 = 0.668;
const MAYUSCULA_GABARITO: f32 = 0.681;

/// Una letra con su grosor. Cada una es una familia aparte para que un [`FontId`] común alcance
/// para pedirla (egui no deja poner el grosor en el `FontId`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Cara {
    Texto,
    TextoMedio,
    TextoFuerte,
    TextoNegrita,
    TituloMedio,
    Titulo,
    TituloFuerte,
}

impl Cara {
    const TODAS: [Cara; 7] = [
        Cara::Texto,
        Cara::TextoMedio,
        Cara::TextoFuerte,
        Cara::TextoNegrita,
        Cara::TituloMedio,
        Cara::Titulo,
        Cara::TituloFuerte,
    ];

    fn nombre(self) -> &'static str {
        match self {
            Cara::Texto => "texto",
            Cara::TextoMedio => "texto-medio",
            Cara::TextoFuerte => "texto-fuerte",
            Cara::TextoNegrita => "texto-negrita",
            Cara::TituloMedio => "titulo-medio",
            Cara::Titulo => "titulo",
            Cara::TituloFuerte => "titulo-fuerte",
        }
    }

    fn grosor(self) -> f32 {
        match self {
            Cara::Texto => 400.0,
            Cara::TextoMedio | Cara::TituloMedio => 500.0,
            Cara::TextoFuerte => 600.0,
            Cara::TextoNegrita | Cara::Titulo => 700.0,
            Cara::TituloFuerte => 800.0,
        }
    }

    fn es_titulo(self) -> bool {
        matches!(self, Cara::TituloMedio | Cara::Titulo | Cara::TituloFuerte)
    }

    fn familia(self) -> FontFamily {
        // La de todos los días es también la de siempre de egui.
        if self == Cara::Texto {
            return FontFamily::Proportional;
        }
        FontFamily::Name(self.nombre().into())
    }
}

/// Los estilos de letra de la aplicación.
///
/// ```ignore
/// ui.add(Texto::nuevo("1.210 archivos sueltos").letra(Letra::Titulo));
/// ui.label(RichText::new("Descargas").text_style(Letra::Fuerte.estilo()));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Letra {
    /// Título de la pantalla inicial.
    TituloInicio,
    /// Título de cada pantalla.
    Titulo,
    /// Título de una parte de la pantalla.
    Subtitulo,
    /// Título de un renglón o un bloque chico.
    Seccion,
    /// La frase que va debajo del título de la pantalla inicial.
    BajadaInicio,
    /// La frase que va debajo del título de una pantalla.
    Bajada,
    /// El texto de siempre.
    Cuerpo,
    /// Apenas más marcado que el de siempre.
    CuerpoMedio,
    /// Nombres, botones, lo que se busca con la vista.
    Fuerte,
    /// Nombres de archivo en listas largas.
    Nombre,
    /// Aclaraciones.
    Chica,
    /// Aclaración que acompaña a una cantidad.
    ChicaMedia,
    /// Lo más chico que se usa: detalles bajo un nombre.
    Detalle,
    /// Riel de navegación.
    Riel,
    /// Riel de navegación, la parte abierta.
    RielElegido,
    /// Cantidad al lado de un nombre (pestañas).
    Cantidad,
    /// Cantidad que manda (tarjetas de carpeta).
    CantidadGrande,
    /// Botón principal.
    BotonPrincipal,
    /// Botón principal mediano.
    BotonMediano,
    /// Lo que se escribe en el buscador grande.
    BuscadorGrande,
}

impl Letra {
    pub const TODAS: [Letra; 20] = [
        Letra::TituloInicio,
        Letra::Titulo,
        Letra::Subtitulo,
        Letra::Seccion,
        Letra::BajadaInicio,
        Letra::Bajada,
        Letra::Cuerpo,
        Letra::CuerpoMedio,
        Letra::Fuerte,
        Letra::Nombre,
        Letra::Chica,
        Letra::ChicaMedia,
        Letra::Detalle,
        Letra::Riel,
        Letra::RielElegido,
        Letra::Cantidad,
        Letra::CantidadGrande,
        Letra::BotonPrincipal,
        Letra::BotonMediano,
        Letra::BuscadorGrande,
    ];

    fn cara(self) -> Cara {
        match self {
            Letra::TituloInicio | Letra::Titulo | Letra::CantidadGrande => Cara::TituloFuerte,
            Letra::Subtitulo | Letra::Seccion | Letra::BotonPrincipal | Letra::BotonMediano => {
                Cara::Titulo
            }
            Letra::Cantidad => Cara::TituloMedio,
            Letra::Fuerte => Cara::TextoFuerte,
            Letra::RielElegido => Cara::TextoNegrita,
            Letra::Riel | Letra::ChicaMedia | Letra::CuerpoMedio => Cara::TextoMedio,
            Letra::BajadaInicio
            | Letra::Bajada
            | Letra::Cuerpo
            | Letra::Nombre
            | Letra::Chica
            | Letra::Detalle
            | Letra::BuscadorGrande => Cara::Texto,
        }
    }

    pub fn tamano(self) -> f32 {
        match self {
            Letra::TituloInicio => 42.0,
            Letra::Titulo => 32.0,
            Letra::CantidadGrande => 25.0,
            Letra::Subtitulo => 20.0,
            Letra::BajadaInicio | Letra::BotonPrincipal => 18.0,
            Letra::Seccion | Letra::BuscadorGrande => 17.0,
            Letra::Bajada | Letra::BotonMediano => 16.5,
            Letra::Cuerpo | Letra::CuerpoMedio | Letra::Fuerte => 15.5,
            Letra::Nombre => 15.0,
            Letra::Chica | Letra::ChicaMedia | Letra::Cantidad => 14.0,
            Letra::Detalle | Letra::Riel | Letra::RielElegido => 13.0,
        }
    }

    fn nombre(self) -> &'static str {
        match self {
            Letra::TituloInicio => "título de inicio",
            Letra::Titulo => "título",
            Letra::Subtitulo => "subtítulo",
            Letra::Seccion => "sección",
            Letra::BajadaInicio => "bajada de inicio",
            Letra::Bajada => "bajada",
            Letra::Cuerpo => "cuerpo",
            Letra::CuerpoMedio => "cuerpo medio",
            Letra::Fuerte => "fuerte",
            Letra::Nombre => "nombre",
            Letra::Chica => "chica",
            Letra::ChicaMedia => "chica media",
            Letra::Detalle => "detalle",
            Letra::Riel => "riel",
            Letra::RielElegido => "riel elegido",
            Letra::Cantidad => "cantidad",
            Letra::CantidadGrande => "cantidad grande",
            Letra::BotonPrincipal => "botón principal",
            Letra::BotonMediano => "botón mediano",
            Letra::BuscadorGrande => "buscador grande",
        }
    }

    pub fn fuente(self) -> FontId {
        FontId::new(self.tamano(), self.cara().familia())
    }

    /// Para usarla con `RichText::text_style`.
    pub fn estilo(self) -> TextStyle {
        match self {
            Letra::Cuerpo => TextStyle::Body,
            otra => TextStyle::Name(otra.nombre().into()),
        }
    }

    pub fn es_titulo(self) -> bool {
        matches!(
            self,
            Letra::TituloInicio | Letra::Titulo | Letra::Subtitulo | Letra::Seccion
        )
    }

    /// Espacio extra entre letras, en puntos. Los títulos grandes van apenas más juntos.
    pub fn espaciado(self) -> f32 {
        match self {
            Letra::TituloInicio | Letra::Titulo => -0.01 * self.tamano(),
            _ => 0.0,
        }
    }

    /// Alto de renglón en puntos; `None` para el propio de la letra.
    pub fn renglon(self) -> Option<f32> {
        let factor = match self {
            Letra::TituloInicio | Letra::Titulo => 1.08,
            Letra::Subtitulo => 1.15,
            Letra::Seccion => 1.2,
            Letra::CantidadGrande => 1.0,
            _ => return None,
        };
        Some(factor * self.tamano())
    }

    /// Alto de las mayúsculas, en puntos.
    pub fn mayuscula(self) -> f32 {
        let relativa = if self.cara().es_titulo() {
            MAYUSCULA_GABARITO
        } else {
            MAYUSCULA_ATKINSON
        };
        relativa * self.tamano()
    }

    /// El formato completo, para armar un [`egui::text::LayoutJob`] con varias letras.
    pub fn formato(self, color: Color32) -> TextFormat {
        TextFormat {
            font_id: self.fuente(),
            color,
            extra_letter_spacing: self.espaciado(),
            line_height: self.renglon(),
            ..Default::default()
        }
    }
}

impl From<Letra> for TextStyle {
    fn from(letra: Letra) -> Self {
        letra.estilo()
    }
}

impl From<Letra> for egui::FontSelection {
    fn from(letra: Letra) -> Self {
        egui::FontSelection::FontId(letra.fuente())
    }
}

/// Las letras incluidas en el programa.
pub fn definiciones() -> FontDefinitions {
    let mut d = FontDefinitions::empty();
    for cara in Cara::TODAS {
        let datos = if cara.es_titulo() { GABARITO } else { ATKINSON };
        d.font_data.insert(
            cara.nombre().into(),
            Arc::new(FontData::from_static(datos).tweak(FontTweak {
                coords: VariationCoords::new([(b"wght", cara.grosor())]),
                ..Default::default()
            })),
        );
    }
    for cara in Cara::TODAS {
        // A cada letra la respalda la otra: Gabarito tiene flechas y Atkinson, más símbolos.
        let respaldo = if cara.es_titulo() {
            match cara {
                Cara::TituloMedio => Cara::TextoMedio,
                _ => Cara::TextoNegrita,
            }
        } else {
            match cara {
                Cara::Texto | Cara::TextoMedio => Cara::TituloMedio,
                _ => Cara::Titulo,
            }
        };
        d.families.insert(
            cara.familia(),
            vec![cara.nombre().into(), respaldo.nombre().into()],
        );
    }
    // Los íconos se piden como letras de una familia propia (ver `iconos`), que igual necesita
    // una de verdad para las medidas.
    d.families
        .insert(super::iconos::familia(), vec![Cara::Texto.nombre().into()]);
    // No se usa letra monoespaciada, pero egui la pide en algunos lugares.
    d.families
        .insert(FontFamily::Monospace, vec![Cara::Texto.nombre().into()]);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lo que aparece en los textos del programa tiene que estar en la letra incluida: si no,
    /// se vería con otra según la computadora.
    #[test]
    fn las_letras_cubren_los_textos_del_programa() {
        let ctx = egui::Context::default();
        ctx.set_fonts(definiciones());
        let texto = "ABCDEFGHIJKLMNÑOPQRSTUVWXYZabcdefghijklmnñopqrstuvwxyzÁÉÍÓÚÜáéíóúü\
                     0123456789¿?¡!.,;:…-–—()[]/\\%&+=“”‘’«»‹›°ºª×€$@#*_'\"";
        let mut salida = ctx.run_ui(Default::default(), |ui| {
            for letra in Letra::TODAS {
                for c in texto.chars() {
                    assert!(
                        ui.fonts_mut(|f| f.has_glyph(&letra.fuente(), c)),
                        "falta {c:?} en {letra:?}"
                    );
                }
            }
        });
        salida.textures_delta.clear();
    }

    #[test]
    fn cada_letra_tiene_un_nombre_propio() {
        let mut nombres: Vec<_> = Letra::TODAS.iter().map(|l| l.nombre()).collect();
        nombres.sort_unstable();
        nombres.dedup();
        assert_eq!(nombres.len(), Letra::TODAS.len());
    }

    /// El grosor tiene que llegar de verdad al dibujo: más grueso, más ancho.
    #[test]
    fn los_grosores_se_notan() {
        let ctx = egui::Context::default();
        ctx.set_fonts(definiciones());
        let mut salida = ctx.run_ui(Default::default(), |ui| {
            let ancho = |cara: Cara| {
                let fuente = FontId::new(20.0, cara.familia());
                ui.fonts_mut(|f| {
                    f.layout_no_wrap("Hamburguesas".into(), fuente, Color32::BLACK)
                        .size()
                        .x
                })
            };
            assert!(ancho(Cara::Texto) < ancho(Cara::TextoMedio));
            assert!(ancho(Cara::TextoMedio) < ancho(Cara::TextoFuerte));
            assert!(ancho(Cara::TextoFuerte) < ancho(Cara::TextoNegrita));
            assert!(ancho(Cara::TituloMedio) < ancho(Cara::Titulo));
            assert!(ancho(Cara::Titulo) < ancho(Cara::TituloFuerte));
        });
        salida.textures_delta.clear();
    }
}
