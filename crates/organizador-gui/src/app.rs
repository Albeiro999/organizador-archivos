//! La ventana: une el modelo con lo que se dibuja.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, ViewportCommand};
use organizador_sistema::escritorio::instancia::Instancia;

use crate::ajustes::{Lectura, Ventana};
use crate::modelo::Modelo;
use crate::pedidos::Pedido;
use crate::sistema::Sistema;

/// La ventana.
pub struct App {
    /// `None` solo mientras se cierra.
    modelo: Option<Modelo>,
    instancia: Option<Arc<Instancia>>,
    con_foco: bool,
}

impl App {
    /// Prepara la ventana. `pedido`: lo que se pidió al abrir el programa.
    pub fn nueva(
        cc: &eframe::CreationContext,
        datos: PathBuf,
        lectura: Lectura,
        sistema: Arc<dyn Sistema>,
        instancia: Option<Arc<Instancia>>,
        pedido: Pedido,
    ) -> App {
        let ctx = cc.egui_ctx.clone();
        let despertar = Arc::new(move || ctx.request_repaint());
        if let Some(i) = &instancia {
            let ctx = cc.egui_ctx.clone();
            i.al_llegar(move || ctx.request_repaint());
        }
        let mut modelo = Modelo::nuevo(datos, lectura, sistema, despertar);
        modelo.atender(pedido);
        modelo.al_frente(); // recién abierta, ya está al frente
        App {
            modelo: Some(modelo),
            instancia,
            con_foco: true,
        }
    }

    /// Lo que pasa aunque no se dibuje nada.
    fn al_dia(&mut self, ctx: &egui::Context) {
        let Some(m) = &mut self.modelo else { return };
        for t in self.instancia.iter().flat_map(|i| i.recibir()) {
            m.atender(Pedido::leer(&t));
        }
        let (foco, cerrar, sueltas, tamano) = ctx.input(|i| {
            let v = i.viewport();
            let sueltas: Vec<PathBuf> = i
                .raw
                .dropped_files
                .iter()
                .map(|f| f.path())
                .map(Into::into)
                .collect();
            (v.focused, v.close_requested(), sueltas, v.clone())
        });
        if !sueltas.is_empty() {
            m.abrir_varias(sueltas);
        }
        let foco = foco.unwrap_or(true);
        if foco && !self.con_foco {
            m.al_volver();
        }
        self.con_foco = foco;
        recordar_tamano(m, &tamano);
        if cerrar && !m.puede_cerrar() {
            m.cerrar(false);
            if !m.puede_cerrar() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }
        let espera = m.tick(Instant::now());
        if m.al_frente() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        if m.puede_cerrar() && !cerrar {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if let Some(e) = espera {
            ctx.request_repaint_after(e);
        }
    }
}

/// Guarda el tamaño para la próxima vez. Maximizada, se conserva el que tenía antes.
fn recordar_tamano(m: &mut Modelo, v: &egui::ViewportInfo) {
    let (Some(r), Some(maximizada)) = (v.inner_rect, v.maximized) else {
        return;
    };
    if v.minimized == Some(true) || v.fullscreen == Some(true) || r.width() < 100.0 {
        return;
    }
    let antes = m.ajustes().ventana;
    let nueva = match antes {
        Some(a) if maximizada => Ventana { maximizada, ..a },
        _ => Ventana {
            ancho: r.width().round(),
            alto: r.height().round(),
            maximizada,
        },
    };
    if antes != Some(nueva) {
        m.cambiar_ajustes(|a| a.ventana = Some(nueva));
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.al_dia(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Organizador de archivos");
            for p in self.modelo.iter().flat_map(|m| m.pestanas()) {
                let t = crate::textos::carpeta(p);
                ui.label(t.titulo);
                ui.label(t.bajada);
            }
        });
        ui.ctx().request_repaint_after(Duration::from_secs(60));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(m) = self.modelo.take() {
            m.terminar();
        }
    }
}
