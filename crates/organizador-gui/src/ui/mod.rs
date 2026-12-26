//! La interfaz base: letras, colores, íconos, componentes y el mosaico de cuadraditos.
//! Las pantallas se arman con esto. `examples/galeria.rs` muestra todo.
//!
//! Al abrir la ventana se llama una vez a [`instalar`]; después, en cada pantalla:
//!
//! ```ignore
//! let t = Tema::de(ui);
//! ui.add(Texto::titulo("Ajustes"));
//! if ui.add(Boton::nuevo("Deshacer").icono(Icono::Deshacer)).clicked() { … }
//! ```

mod dibujo;
mod foco;
pub mod fuentes;
pub mod iconos;
mod lector;
pub mod mosaico;
pub mod tema;
pub mod widgets;

use eframe::egui;

pub(crate) use foco::{flechas, llevar, traer, Pasos};
pub use fuentes::Letra;
pub use iconos::Icono;
pub(crate) use lector::conjunto;
pub use mosaico::{Grupo, Hilera, Mosaico};
pub use tema::Tema;
pub use widgets::*;

/// Prepara egui: letras, íconos, los dos temas y el foco visible con teclado.
///
/// `animaciones`: `false` si el sistema pide que no haya; entonces todo cambia de golpe.
pub fn instalar(ctx: &egui::Context, animaciones: bool) {
    ctx.set_fonts(fuentes::definiciones());
    ctx.add_glyph_rasterizer(iconos::dibujante());
    tema::instalar(ctx, animaciones);
    ctx.add_plugin(foco::Teclado);
    ctx.add_plugin(lector::Barras);
    // Lo que trae Windows: hay quien hace el doble clic más despacio que lo que espera egui.
    ctx.options_mut(|o| o.input_options.max_double_click_delay = 0.5);
}

/// Si hay que animar. Sigue a `Style::animation_time`, que es lo que mira egui.
pub fn animado(ui: &egui::Ui) -> bool {
    ui.style().animation_time > 0.0
}
