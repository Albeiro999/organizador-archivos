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
pub mod tema;

use eframe::egui;

pub use fuentes::Letra;
pub use iconos::Icono;
pub use tema::Tema;

/// Prepara egui: letras, íconos, los dos temas y el foco visible con teclado.
///
/// `animaciones`: `false` si el sistema pide que no haya; entonces todo cambia de golpe.
pub fn instalar(ctx: &egui::Context, animaciones: bool) {
    ctx.set_fonts(fuentes::definiciones());
    ctx.add_glyph_rasterizer(iconos::dibujante());
    tema::instalar(ctx, animaciones);
    ctx.add_plugin(foco::Teclado);
}

/// Si hay que animar. Sigue a `Style::animation_time`, que es lo que mira egui.
pub fn animado(ui: &egui::Ui) -> bool {
    ui.style().animation_time > 0.0
}
