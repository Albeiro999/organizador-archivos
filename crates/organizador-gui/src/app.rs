//! La ventana: une el modelo con lo que se dibuja.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use eframe::egui::accesskit::Action;
use eframe::egui::{self, vec2, Color32, Theme, ThemePreference, ViewportCommand};
use organizador_sistema::escritorio::instancia::Instancia;
use organizador_sistema::escritorio::pantalla;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::ajustes::{Ajustes, Colores, Lectura, Ventana};
use crate::fallos;
use crate::modelo::Modelo;
use crate::pantallas::{Pantallas, Para};
use crate::pedidos::Pedido;
use crate::sistema::Sistema;
use crate::ui::{self, Tema};

/// La ventana más chica en la que se puede trabajar cómodo.
pub const MINIMO: [f32; 2] = [720.0, 480.0];

/// La ventana.
pub struct App {
    /// `None` solo mientras se cierra.
    modelo: Option<Modelo>,
    pantallas: Pantallas,
    instancia: Option<Arc<Instancia>>,
    con_foco: bool,
    /// Había algo moviéndose: si termina con la ventana tapada, se avisa.
    ocupada: bool,
    /// El selector de carpetas del sistema está abierto.
    eligiendo: Arc<AtomicBool>,
    /// Los colores con que se pintó la barra de título.
    barra: Option<Theme>,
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
        if let Some(v) = identificador(cc) {
            pantalla::poner_icono(v);
        }
        ui::instalar(&cc.egui_ctx, pantalla::animaciones());
        // El tamaño de letra es un ajuste: así se recuerda y se cambia de los dos lados.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        vestir(&cc.egui_ctx, &lectura.ajustes);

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
            pantallas: Pantallas::nuevas(equipo(cc)),
            instancia,
            con_foco: true,
            ocupada: false,
            eligiendo: Arc::default(),
            barra: None,
        }
    }

    /// Lo que pasa aunque no se dibuje nada.
    fn al_dia(&mut self, ctx: &egui::Context) {
        let Some(m) = &mut self.modelo else { return };
        // Cerrándose ya no lee: quien lo mandó abre una ventana nueva.
        if !m.puede_cerrar() {
            for t in self.instancia.iter().flat_map(|i| i.recibir()) {
                m.atender(Pedido::leer(&t));
            }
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
        recordar_tamano(m, &tamano, ctx.zoom_factor());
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
        let ocupada = m.operacion().is_some();
        if self.ocupada && !ocupada && !foco {
            let como = egui::UserAttentionType::Informational;
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(como));
        }
        self.ocupada = ocupada;
        if m.puede_cerrar() && !cerrar {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if let Some(e) = espera {
            ctx.request_repaint_after(e);
        }
        vestir(ctx, m.ajustes());
    }

    /// Abre el selector de carpetas del sistema. La ventana sigue andando mientras tanto.
    fn elegir_carpeta(&self, para: Para, frame: &eframe::Frame) {
        let Some(m) = &self.modelo else { return };
        if self.eligiendo.swap(true, Ordering::SeqCst) {
            return;
        }
        let titulo = match para {
            Para::Ordenar => "Elegí una carpeta para ordenar",
            Para::Automatico => "Elegí una carpeta para mantenerla ordenada",
            Para::Copias => "Elegí dónde buscar copias",
        };
        let eleccion = rfd::AsyncFileDialog::new()
            .set_title(titulo)
            .set_parent(frame)
            .pick_folders();
        let (buzon, abierto) = (m.mensajero(), self.eligiendo.clone());
        let hilo = std::thread::Builder::new().name("elegir carpeta".into());
        let r = hilo.spawn(move || {
            let elegidas = pollster::block_on(eleccion).unwrap_or_default();
            abierto.store(false, Ordering::SeqCst);
            let rutas: Vec<PathBuf> = elegidas.iter().map(|e| e.path().to_path_buf()).collect();
            if !rutas.is_empty() {
                buzon.enviar(Box::new(move |m| para.usar(m, rutas)));
            }
        });
        if let Err(e) = r {
            self.eligiendo.store(false, Ordering::SeqCst);
            fallos::anotar(&format!("no se pudo abrir el selector de carpetas: {e}"));
        }
    }

    /// La barra de título, de los colores de la ventana.
    fn pintar_barra(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let tema = ctx.theme();
        if self.barra == Some(tema) {
            return;
        }
        self.barra = Some(tema);
        if let Some(v) = identificador(frame) {
            let t = Tema::del_modo(tema == Theme::Dark);
            let rgb = |c: Color32| [c.r(), c.g(), c.b()];
            pantalla::pintar_barra(v, rgb(t.mesa), rgb(t.tinta), t.oscuro);
        }
    }
}

/// Pone los colores y el tamaño de letra que eligió la persona.
fn vestir(ctx: &egui::Context, a: &Ajustes) {
    let tema = match a.colores {
        Colores::Sistema => ThemePreference::System,
        Colores::Claro => ThemePreference::Light,
        Colores::Oscuro => ThemePreference::Dark,
    };
    if ctx.options(|o| o.theme_preference) != tema {
        ctx.set_theme(tema);
    }
    let escala = a.letra.escala();
    if (ctx.zoom_factor() - escala).abs() > 0.001 {
        ctx.set_zoom_factor(escala);
        // Con la letra más grande hace falta más lugar, pero no más que la pantalla.
        let entra = pantalla::zona_util().map_or(MINIMO, |z| {
            [z.ancho * 0.94 / escala, z.alto * 0.92 / escala]
        });
        let minimo = vec2(MINIMO[0].min(entra[0]), MINIMO[1].min(entra[1]));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(minimo));
    }
}

/// Con qué se está dibujando, para cuando alguien pide ayuda.
fn equipo(cc: &eframe::CreationContext) -> String {
    let mut t = String::new();
    #[cfg(any(windows, target_os = "macos"))]
    if let Some(w) = &cc.wgpu_render_state {
        let i = w.adapter.get_info();
        t = format!(
            "Dibuja con {:?}: {} ({})\n",
            i.backend, i.name, i.driver_info
        );
    }
    if t.is_empty() && cc.gl.is_some() {
        t = "Dibuja con OpenGL\n".into();
    }
    if let Some(z) = pantalla::zona_util() {
        let (ancho, alto) = (z.ancho * z.escala, z.alto * z.escala);
        t += &format!(
            "Pantalla de {ancho:.0} × {alto:.0} al {:.0} %",
            z.escala * 100.0
        );
    }
    t.trim_end().to_string()
}

/// El `HWND` de la ventana.
fn identificador(donde: &impl HasWindowHandle) -> Option<isize> {
    match donde.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
        _ => None,
    }
}

/// Guarda el tamaño para la próxima vez. Maximizada, se conserva el que tenía antes.
fn recordar_tamano(m: &mut Modelo, v: &egui::ViewportInfo, escala: f32) {
    let (Some(r), Some(maximizada)) = (v.inner_rect, v.maximized) else {
        return;
    };
    if v.minimized == Some(true) || v.fullscreen == Some(true) || r.width() < 100.0 {
        return;
    }
    let antes = m.ajustes().ventana;
    let nueva = match antes {
        Some(a) if maximizada => Ventana { maximizada, ..a },
        // Sin contar el tamaño de letra: la ventana se crea antes de aplicarlo.
        _ => Ventana {
            ancho: (r.width() * escala).round(),
            alto: (r.height() * escala).round(),
            maximizada,
        },
    };
    if antes != Some(nueva) {
        m.cambiar_ajustes(|a| a.ventana = Some(nueva));
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, entrada: &mut egui::RawInput) {
        abrir_es_apretar(entrada);
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.al_dia(ctx);
        self.pintar_barra(ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if let Some(m) = &mut self.modelo {
            self.pantallas.mostrar(ui, m);
        }
        if let Some(para) = self.pantallas.elegir_carpeta() {
            self.elegir_carpeta(para, frame);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(m) = self.modelo.take() {
            m.terminar();
        }
    }
}

/// Los botones que tienen un menú se le ofrecen a Windows para «desplegar», no para «apretar»,
/// y egui solo sabe de apretar. Sin esto no los puede abrir quien maneja la computadora con la
/// voz o con un lector de pantalla.
fn abrir_es_apretar(entrada: &mut egui::RawInput) {
    for e in &mut entrada.events {
        if let egui::Event::AccessKitActionRequest(pedido) = e {
            if matches!(pedido.action, Action::Expand | Action::Collapse) {
                pedido.action = Action::Click;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::widgets::Desplegable;
    use egui::accesskit::{ActionRequest, TreeId};

    #[test]
    fn un_menu_se_despliega_sin_raton_ni_teclado() {
        let ctx = egui::Context::default();
        ui::instalar(&ctx, false);
        ctx.enable_accesskit();
        let mut boton = None;
        let mut cuadro = |accion: Option<Action>| {
            let mut entrada = egui::RawInput::default();
            if let (Some(action), Some(id)) = (accion, boton) {
                let id: egui::Id = id;
                let pedido = ActionRequest {
                    action,
                    target_tree: TreeId::ROOT,
                    target_node: id.accesskit_id(),
                    data: None,
                };
                entrada
                    .events
                    .push(egui::Event::AccessKitActionRequest(pedido));
            }
            abrir_es_apretar(&mut entrada);
            let mut se_ve = false;
            let mut salida = ctx.run_ui(entrada, |ui| {
                let r = Desplegable::nuevo("Por tipo").mostrar(ui, |_| se_ve = true);
                boton = Some(r.id);
            });
            salida.textures_delta.clear();
            se_ve
        };
        assert!(!cuadro(None));
        cuadro(Some(Action::Expand));
        assert!(cuadro(None), "no se abrió");
        cuadro(Some(Action::Collapse));
        assert!(!cuadro(None), "no se cerró");
    }
}
