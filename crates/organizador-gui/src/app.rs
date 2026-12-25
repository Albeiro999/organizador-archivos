//! La ventana.

use std::path::PathBuf;

use eframe::egui;

/// Estado de la ventana.
pub struct App {
    carpetas: Vec<PathBuf>,
}

impl App {
    /// Prepara la ventana. `carpetas`: las que se pasaron al abrir el programa.
    pub fn nueva(_cc: &eframe::CreationContext, carpetas: Vec<PathBuf>) -> Self {
        App { carpetas }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Organizador de archivos");
            for c in &self.carpetas {
                ui.label(c.display().to_string());
            }
        });
    }
}
