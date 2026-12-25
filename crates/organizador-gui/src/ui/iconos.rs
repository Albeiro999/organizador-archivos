//! Los íconos, todos de la misma familia: caja de 20 × 20, trazo de 1,8 y puntas redondas.
//! Y el logo.
//!
//! Se dibujan a la medida justa en píxeles la primera vez que se usan en un tamaño, y quedan
//! guardados junto con las letras: salen nítidos a cualquier escala y no cuestan nada después.

use eframe::egui;
use egui::epaint::text::{
    FontPriority, GlyphBitmap, GlyphRasterizer, GlyphRasterizerRequest, RasterizedGlyph,
};
use egui::{pos2, vec2, Color32, ColorImage, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Vec2};

use super::dibujo::{self, Cuadradito};

/// Lado de la caja en que están dibujados.
const CAJA: f32 = 20.0;
const TRAZO: f32 = 1.8;
/// Para los puntos sueltos, que con el trazo común se pierden.
const PUNTO: f32 = 2.5;

macro_rules! iconos {
    ($($(#[$doc:meta])* $nombre:ident = $trazos:expr,)*) => {
        /// Un ícono. Se dibuja con [`pintar`].
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(u32)]
        pub enum Icono {
            $($(#[$doc])* $nombre,)*
        }

        impl Icono {
            pub const TODOS: &'static [Icono] = &[$(Icono::$nombre,)*];

            /// Los trazos: cada uno con su grosor.
            fn trazos(self) -> &'static [(&'static str, f32)] {
                match self {
                    $(Icono::$nombre => &$trazos,)*
                }
            }
        }
    };
}

iconos! {
    // Partes del programa
    Ordenar = [("M3 4h6v5H3zM11 4h6v5h-6zM3 11h6v5H3zM11 11h6v5h-6z", TRAZO)],
    Automatico = [("M4 10a6 6 0 0 1 10.5-4M16 10a6 6 0 0 1-10.5 4M14.5 2.5V6H11M5.5 17.5V14H9", TRAZO)],
    /// También es el de la carpeta "Copias para revisar".
    Copias = [("M3 7h9v10H3zM7 7V3h10v10h-5", TRAZO)],
    /// Un reloj: el historial, y cualquier cosa que tenga que ver con la hora.
    Reloj = [("O10 10 7M10 6v4l3 2", TRAZO)],
    Ajustes = [(
        "O10 10 2.6M10 2.5v2M10 15.5v2M2.5 10h2M15.5 10h2M4.7 4.7l1.4 1.4M13.9 13.9l1.4 1.4\
         M4.7 15.3l1.4-1.4M13.9 6.1l1.4-1.4",
        TRAZO,
    )],

    // Categorías
    Imagenes = [("M3 5h14v10H3zM3 13l4-4 3 3 3-3 4 4", TRAZO)],
    Videos = [("M3 5h14v10H3zM8.5 8v4l3.5-2z", TRAZO)],
    Musica = [("M7 15V5l9-2v10O5 15 2O14 13 2", TRAZO)],
    Documentos = [("M5 2h7l4 4v12H5zM8 9h5M8 12h5M8 15h3", TRAZO)],
    Pdf = [("M5 2h7l4 4v12H5zM12 2v4h4M8 11h5M8 14h5", TRAZO)],
    Planillas = [("M4 3h12v14H4zM4 8h12M4 12h12M9 8v9", TRAZO)],
    Presentaciones = [("M3 4h14v9H3zM10 13v3.5M6.5 16.5h7", TRAZO)],
    Comprimidos = [("M4 4h12v12H4zM10 4v3M10 9v3", TRAZO)],
    Programas = [("M3 4h14v12H3zM3 8h14", TRAZO)],
    Codigo = [("M6.6 6L2.6 10l4 4M13.4 6l4 4-4 4M11.4 4.6L8.6 15.4", TRAZO)],
    Tipografias = [("M4 6V4h12v2M10 4v12M7.5 16h5", TRAZO)],
    Libros = [("M10 5.4C8.4 4.4 6 4 3 4v11c3 0 5.4.4 7 1.6 1.6-1.2 4-1.6 7-1.6V4c-3 0-5.4.4-7 1.4zM10 5.4v11", TRAZO)],
    Diseno = [("M9.4 11L16.5 3.5M9.4 11a3 3 0 0 0-4.6 2.5c0 1.5-.7 2.5-2.3 3 3 1 8 .6 8-3a3 3 0 0 0-1.1-2.5z", TRAZO)],
    Edicion = [("O5.5 5.8 2.2O5.5 14.2 2.2M7.3 7.1L17 14.6M7.3 12.9L17 5.4", TRAZO)],
    Correo = [("M3 5h14v10H3zM3 6l7 5.2L17 6", TRAZO)],
    Datos = [("M4 5.3C4 3.9 6.7 3 10 3s6 .9 6 2.3-2.7 2.3-6 2.3-6-.9-6-2.3z", TRAZO)],
    Certificados = [("O6.6 13.4 3.4M9 11l7.2-7.2M13.4 6.6l2.4 2.4", TRAZO)],
    Juegos = [("M6.4 6h7.2a4.2 4.2 0 0 1 4.1 5l-.5 2.7a2 2 0 0 1-3.6.8L12.4 13H7.6l-1.2 1.5a2 2 0 0 1-3.6-.8L2.3 11a4.2 4.2 0 0 1 4.1-5z", TRAZO)],
    Enlaces = [("M8.6 11.4a3 3 0 0 0 4.2 0l3-3a3 3 0 0 0-4.2-4.2l-1 1M11.4 8.6a3 3 0 0 0-4.2 0l-3 3a3 3 0 0 0 4.2 4.2l1-1", TRAZO)],
    Otros = [("M5 10h.1M10 10h.1M15 10h.1", TRAZO)],

    // Carpetas
    Carpeta = [("M2.5 5.5a1.5 1.5 0 0 1 1.5-1.5h3.5l2 2h6.5a1.5 1.5 0 0 1 1.5 1.5v7a1.5 1.5 0 0 1-1.5 1.5h-12a1.5 1.5 0 0 1-1.5-1.5z", TRAZO)],
    CarpetaNueva = [("M2.5 5.5a1.5 1.5 0 0 1 1.5-1.5h3.5l2 2h6.5a1.5 1.5 0 0 1 1.5 1.5v7a1.5 1.5 0 0 1-1.5 1.5h-12a1.5 1.5 0 0 1-1.5-1.5zM10 8.8v4.4M7.8 11h4.4", TRAZO)],
    /// Mostrar un archivo en su carpeta.
    MostrarEnCarpeta = [("M2.5 14.6V5.5A1.5 1.5 0 0 1 4 4h3.3l2 2h5.7a1.5 1.5 0 0 1 1.5 1.5V9M2.5 14.6L4.7 9H18l-2.3 6.1a1.4 1.4 0 0 1-1.3.9H3.6a1.1 1.1 0 0 1-1.1-1.4z", TRAZO)],

    // Acciones
    Mas = [("M10 4v12M4 10h12", TRAZO)],
    Menos = [("M4 10h12", TRAZO)],
    Cerrar = [("M5 5l10 10M15 5L5 15", TRAZO)],
    Tilde = [("M4 10l4 4 8-8", TRAZO)],
    Buscar = [("O9 9 5.5M13 13l4 4", TRAZO)],
    Deshacer = [("M7 4L3.5 7.5 7 11M3.5 7.5H12a4 4 0 0 1 0 8H8", TRAZO)],
    /// Abrir algo afuera del programa.
    Abrir = [("M8.5 4H4v12h12v-4.5M11.5 3.5h5v5M16.2 3.8L9.5 10.5", TRAZO)],
    /// Más opciones: tres puntos.
    Opciones = [("M4.5 10h.01M10 10h.01M15.5 10h.01", PUNTO)],
    Editar = [("M3.6 16.4l.9-3.7 8.7-8.7a1.5 1.5 0 0 1 2.1 0l.7.7a1.5 1.5 0 0 1 0 2.1l-8.7 8.7zM11.6 5.6l2.8 2.8", TRAZO)],
    Papelera = [("M3.5 5.5h13M8 5.5v-2h4v2M5.2 5.5l.7 11h8.2l.7-11M8.5 9v4M11.5 9v4", TRAZO)],
    Descargar = [("M10 3.5v9M6 8.8l4 4 4-4M4 16.5h12", TRAZO)],
    Pausa = [("M7 5v10M13 5v10", PUNTO)],
    Seguir = [("M6.5 4.5l9 5.5-9 5.5z", TRAZO)],
    Abajo = [("M5 8l5 5 5-5", TRAZO)],
    Arriba = [("M5 12l5-5 5 5", TRAZO)],
    Derecha = [("M8 5l5 5-5 5", TRAZO)],
    Izquierda = [("M12 5l-5 5 5 5", TRAZO)],

    // Estados
    Alerta = [
        ("M10 3.4l7 12.1a.9.9 0 0 1-.8 1.4H3.8a.9.9 0 0 1-.8-1.4zM10 8v3.4", TRAZO),
        ("M10 14h.01", 2.1),
    ],
    Info = [("O10 10 7.2M10 9.6v4", TRAZO), ("M10 6.6h.01", 2.1)],
    /// Falló algo.
    Mal = [("O10 10 7.2M7.4 7.4l5.2 5.2M12.6 7.4l-5.2 5.2", TRAZO)],
    /// Salió bien.
    Bien = [("O10 10 7.2M6.8 10.2l2.3 2.3 4.2-4.6", TRAZO)],
    Escudo = [("M10 2.8l6 2.1v4.7c0 3.7-2.4 6.3-6 7.6-3.6-1.3-6-3.9-6-7.6V4.9zM7.4 9.9l1.9 1.9 3.4-3.7", TRAZO)],
    /// Un archivo en uso, o que no se deja tocar.
    Candado = [("M4.5 9h11v8h-11zM7 9V6.4a3 3 0 0 1 6 0V9", TRAZO)],
    /// Un archivo que está solo en la nube.
    Nube = [("M6 15.5a3.4 3.4 0 0 1-.6-6.8 4.8 4.8 0 0 1 9.2-.9 3.9 3.9 0 0 1-.4 7.7z", TRAZO)],
    Campana = [("M5 13.5V9a5 5 0 0 1 10 0v4.5l1.3 1.3H3.7zM8.6 17.4h2.8", TRAZO)],
    Ojo = [("M2.5 10c1.8-3.3 4.4-5 7.5-5s5.7 1.7 7.5 5c-1.8 3.3-4.4 5-7.5 5s-5.7-1.7-7.5-5zO10 10 2.3", TRAZO)],
    /// Reglas propias.
    Reglas = [("M3.5 6.2h7M15.6 6.2h.9M3.5 13.8h.9M9.5 13.8h7O13 6.2 2.2O7 13.8 2.2", TRAZO)],
}

/// Detalles que no entran en un solo trazo de los de arriba.
fn detalles(icono: Icono) -> &'static [(&'static str, f32)] {
    match icono {
        Icono::Datos => &[(
            "M4 5.3v9.4C4 16.1 6.7 17 10 17s6-.9 6-2.3V5.3M4 10c0 1.4 2.7 2.3 6 2.3s6-.9 6-2.3",
            TRAZO,
        )],
        Icono::Juegos => &[("M7 8.3v2.6M5.7 9.6h2.6", 1.6), ("M13.2 9.6h.01", 2.0)],
        _ => &[],
    }
}

/// Primer carácter de los de uso privado. Cada ícono es "una letra" de una familia propia, que
/// solo se pide desde [`pintar`]: no aparece en ningún texto.
const PRIMERO: u32 = 0xF0000;
const FAMILIA: &str = "iconos";

pub(super) fn familia() -> FontFamily {
    FontFamily::Name(FAMILIA.into())
}

/// El que dibuja los íconos cuando egui pide una de esas letras.
pub(super) fn dibujante() -> GlyphRasterizer {
    GlyphRasterizer::new("organizador::iconos", |pedido: &GlyphRasterizerRequest| {
        let codigo = pedido.cluster.chars().next()? as u32;
        let icono = *Icono::TODOS.get(codigo.checked_sub(PRIMERO)? as usize)?;
        (*pedido.family == familia()).then(|| rasterizar(icono, pedido.font_size_px))
    })
    // Antes que las letras: si no, el sistema podría ofrecer una propia para ese carácter.
    .with_priority(FontPriority::Highest)
}

/// Dibuja un ícono a `lado` píxeles, con margen de un píxel alrededor.
fn rasterizar(icono: Icono, lado: f32) -> RasterizedGlyph {
    let escala = lado / CAJA;
    let n = lado.ceil() as usize + 2;
    let margen = (n as f32 - lado) / 2.0;
    // Lo más cubierto entre todos los trazos: en los cruces no se suma ni se ve la unión.
    let mut cubierto = vec![0.0_f32; n * n];
    for (d, grosor) in icono.trazos().iter().chain(detalles(icono)) {
        let radio = grosor / 2.0 * escala;
        for linea in dibujo::camino(d) {
            let p: Vec<Pos2> = linea
                .puntos
                .iter()
                .map(|p| pos2(p.x * escala + margen, p.y * escala + margen))
                .collect();
            let lados = if linea.cerrada {
                p.len()
            } else {
                p.len().max(2) - 1
            };
            for i in 0..lados {
                capsula(&mut cubierto, n, p[i], p[(i + 1) % p.len()], radio);
            }
        }
    }
    RasterizedGlyph {
        bitmap: GlyphBitmap {
            image: ColorImage::new(
                [n, n],
                cubierto
                    .iter()
                    .map(|c| Color32::from_white_alpha((c * 255.0).round() as u8))
                    .collect(),
            ),
            offset_px: Vec2::splat(-margen.round()),
            is_color: false,
        },
        advance_px: lado,
    }
}

/// Una línea de punta redonda sobre la grilla de píxeles.
fn capsula(cubierto: &mut [f32], n: usize, a: Pos2, b: Pos2, radio: f32) {
    let limite = |v: f32| (v.max(0.0) as usize).min(n);
    let zona = Rect::from_two_pos(a, b).expand(radio + 1.0);
    let largo = (b - a).length_sq();
    for y in limite(zona.min.y)..limite(zona.max.y + 1.0) {
        for x in limite(zona.min.x)..limite(zona.max.x + 1.0) {
            let p = pos2(x as f32 + 0.5, y as f32 + 0.5);
            let t = if largo > 0.0 {
                ((p - a).dot(b - a) / largo).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let c = (radio - p.distance(a + t * (b - a)) + 0.5).clamp(0.0, 1.0);
            let v = &mut cubierto[y * n + x];
            *v = v.max(c);
        }
    }
}

/// Dibuja `icono` centrado en `rect`, tan grande como entre.
pub fn pintar(painter: &Painter, rect: Rect, icono: Icono, color: Color32) {
    let lado = rect.width().min(rect.height());
    let Some(letra) = char::from_u32(PRIMERO + icono as u32) else {
        return;
    };
    let galley = painter.layout_no_wrap(letra.into(), FontId::new(lado, familia()), color);
    let Some((fila, glifo)) = galley
        .rows
        .first()
        .and_then(|f| Some((f.pos, f.glyphs.first()?)))
    else {
        return;
    };
    // Dónde cae la imagen dentro del texto, para poner el texto donde haga falta.
    let adentro = fila.to_vec2() + glifo.pos.to_vec2() + glifo.uv_rect.offset;
    let esquina = rect.center() - glifo.uv_rect.size / 2.0;
    painter.galley(esquina - adentro, galley, color);
}

/// El mismo ícono, con centro y lado.
pub fn pintar_en(painter: &Painter, centro: Pos2, lado: f32, icono: Icono, color: Color32) {
    pintar(
        painter,
        Rect::from_center_size(centro, Vec2::splat(lado)),
        icono,
        color,
    );
}

const LOGO: Vec2 = vec2(44.0, 38.0);
const LOGO_CARPETA: &str = "M2 8a5 5 0 0 1 5-5h9.5a4 4 0 0 1 2.9 1.2L22 7h15a5 5 0 0 1 5 5v18\
                            a5 5 0 0 1-5 5H7a5 5 0 0 1-5-5z";
/// Esquina y giro en grados de cada cuadradito del logo; todos miden 7.
const LOGO_FICHAS: [(f32, f32, f32); 5] = [
    (10.0, 22.0, 0.0),
    (18.5, 22.0, 0.0),
    (27.0, 22.0, 0.0),
    (10.0, 13.5, 0.0),
    (20.0, 11.2, 18.0),
];

/// El logo: una carpeta con cuadraditos, uno todavía acomodándose.
pub fn logo(painter: &Painter, rect: Rect) {
    let escala = (rect.width() / LOGO.x).min(rect.height() / LOGO.y);
    let origen = rect.center() - LOGO * escala / 2.0;
    let pixel = 1.0 / painter.pixels_per_point();
    let mut mesh = Mesh::default();
    for linea in dibujo::camino(LOGO_CARPETA) {
        let puntos: Vec<Pos2> = linea
            .puntos
            .iter()
            .map(|p| origen + p.to_vec2() * escala)
            .collect();
        dibujo::rellenar(&mut mesh, &puntos, super::tema::CLARO.amarillo, pixel);
    }
    for (x, y, giro) in LOGO_FICHAS {
        dibujo::cuadradito(
            &mut mesh,
            &Cuadradito {
                centro: origen + vec2(x + 3.5, y + 3.5) * escala,
                lado: 7.0 * escala,
                radio: 1.8 * escala,
                giro: giro.to_radians(),
                color: super::tema::CLARO.sobre_amarillo,
            },
            pixel,
        );
    }
    painter.add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ninguno se sale de la caja (se vería cortado) ni queda vacío.
    #[test]
    fn todos_los_iconos_entran_en_su_caja() {
        for &icono in Icono::TODOS {
            let trazos: Vec<_> = icono.trazos().iter().chain(detalles(icono)).collect();
            assert!(!trazos.is_empty());
            for (d, grosor) in trazos {
                for linea in dibujo::camino(d) {
                    assert!(!linea.puntos.is_empty(), "{icono:?}");
                    for p in linea.puntos {
                        let r = grosor / 2.0;
                        assert!(
                            p.x - r >= 0.0 && p.y - r >= 0.0 && p.x + r <= CAJA && p.y + r <= CAJA,
                            "{icono:?} se sale en {p:?}"
                        );
                    }
                }
            }
        }
    }

    /// Centrados a ojo: el dibujo no puede quedar corrido más de un punto y medio de 20.
    #[test]
    fn los_iconos_estan_centrados() {
        for &icono in Icono::TODOS {
            let mut r = Rect::NOTHING;
            for (d, _) in icono.trazos().iter().chain(detalles(icono)) {
                for linea in dibujo::camino(d) {
                    linea.puntos.iter().for_each(|p| r.extend_with(*p));
                }
            }
            let corrido = r.center() - pos2(CAJA / 2.0, CAJA / 2.0);
            assert!(
                corrido.x.abs() <= 1.5 && corrido.y.abs() <= 1.5,
                "{icono:?}: {corrido:?}"
            );
        }
    }

    #[test]
    fn dibuja_a_la_medida_pedida() {
        for lado in [13.0, 18.0, 23.4, 27.0, 64.0] {
            let g = rasterizar(Icono::Mas, lado);
            let [w, h] = g.bitmap.image.resolution();
            assert_eq!(w, h);
            assert_eq!(w, lado.ceil() as usize + 2);
            let lleno = g.bitmap.image.pixels().iter().filter(|p| p.a() > 0).count();
            assert!(lleno > 0);
            // El margen queda libre: no hay nada cortado contra el borde.
            for i in 0..w {
                for (x, y) in [(i, 0), (0, i), (i, h - 1), (w - 1, i)] {
                    assert_eq!(g.bitmap.image[(x, y)].a(), 0);
                }
            }
        }
    }
}
