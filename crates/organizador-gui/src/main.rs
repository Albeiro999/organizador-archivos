//! Organizador de archivos (ventana). Binario `organizador` (`organizador.exe` en Windows).
//!
//! Las carpetas que se pasan como argumentos (o se sueltan sobre el .exe en
//! Windows) se agregan a la lista al abrir.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use std::path::PathBuf;

use eframe::egui;
use organizador_gui::app::App;

/// Ícono de la ventana generado por código (RGBA, 64x64): carpeta blanca sobre un
/// cuadrado redondeado azul.
fn icono_ventana() -> egui::IconData {
    const N: u32 = 64;
    let mut rgba = vec![0u8; (N * N * 4) as usize];
    let dentro_redondeado = |x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        let cx = x.clamp(x0 + r, x1 - r);
        let cy = y.clamp(y0 + r, y1 - r);
        (x - cx).powi(2) + (y - cy).powi(2) <= r * r
    };
    for py in 0..N {
        for px in 0..N {
            let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
            let mut c = [0u8; 4];
            if dentro_redondeado(x, y, 2.0, 2.0, 62.0, 62.0, 14.0) {
                let t = y / N as f32;
                c = [
                    (86.0 - 30.0 * t) as u8,
                    (108.0 - 30.0 * t) as u8,
                    (245.0 - 25.0 * t) as u8,
                    255,
                ];
                let cuerpo = dentro_redondeado(x, y, 14.0, 24.0, 50.0, 49.0, 4.0);
                let pestana = dentro_redondeado(x, y, 14.0, 17.0, 31.0, 30.0, 3.0);
                if cuerpo || pestana {
                    c = [255, 255, 255, 255];
                }
            }
            let i = ((py * N + px) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&c);
        }
    }
    egui::IconData {
        rgba,
        width: N,
        height: N,
    }
}

fn tamano_inicial() -> egui::Vec2 {
    // ORGANIZADOR_DEMO_TAM=900x600 (solo para capturas de pantalla)
    std::env::var("ORGANIZADOR_DEMO_TAM")
        .ok()
        .and_then(|t| {
            let (w, h) = t.split_once('x')?;
            Some(egui::vec2(w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or(egui::vec2(1100.0, 720.0))
}

/// Renderizadores a probar, en orden.
fn renderizadores() -> Vec<eframe::Renderer> {
    let pedido = std::env::var("ORGANIZADOR_GRAFICOS").unwrap_or_default();
    #[cfg(any(windows, target_os = "macos"))]
    let todos = vec![eframe::Renderer::Wgpu, eframe::Renderer::Glow];
    #[cfg(not(any(windows, target_os = "macos")))]
    let todos = vec![eframe::Renderer::Glow];
    match pedido.as_str() {
        "gl" => vec![eframe::Renderer::Glow],
        _ => todos,
    }
}

fn main() {
    let carpetas: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let mut errores = Vec::new();
    for renderer in renderizadores() {
        let inicio = std::time::Instant::now();
        let carpetas = carpetas.clone();
        let opciones = eframe::NativeOptions {
            renderer,
            viewport: egui::ViewportBuilder::default()
                .with_title("Organizador de archivos")
                .with_app_id("organizador")
                .with_inner_size(tamano_inicial())
                .with_min_inner_size([860.0, 580.0])
                .with_icon(icono_ventana())
                .with_drag_and_drop(true),
            ..Default::default()
        };
        let r = eframe::run_native(
            "Organizador de archivos",
            opciones,
            Box::new(move |cc| {
                eprintln!("ventana lista con {renderer} en {:?}", inicio.elapsed());
                #[cfg(any(windows, target_os = "macos"))]
                if let Some(w) = &cc.wgpu_render_state {
                    eprintln!("adaptador: {:?}", w.adapter.get_info());
                }
                Ok(Box::new(App::nueva(cc, carpetas)))
            }),
        );
        match r {
            Ok(()) => return,
            Err(e) => {
                eprintln!("{renderer}: {e}");
                errores.push(format!("{renderer}: {e}"));
            }
        }
    }
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Organizador de archivos")
        .set_description(format!(
            "No se pudo abrir la ventana en este equipo.\n\n{}",
            errores.join("\n")
        ))
        .show();
    std::process::exit(1);
}
