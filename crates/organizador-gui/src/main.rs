//! Organizador de archivos. Binario `organizador` (`organizador.exe` en Windows).
//!
//! Las carpetas que se pasan como argumentos (o se sueltan sobre el .exe) se abren en la
//! ventana. Si ya hay una abierta, se las pasa a esa.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use organizador_core::historial;
use organizador_gui::ajustes::{Ajustes, Ventana};
use organizador_gui::app::App;
use organizador_gui::argumentos::{self, Orden};
use organizador_gui::pedidos::Pedido;
use organizador_gui::sistema::{Escritorio, IDENTIDAD};
use organizador_gui::{fallos, segundo_plano};
use organizador_sistema::escritorio::instancia::{self, Instancia, Papel};
use organizador_sistema::escritorio::pantalla;

/// La ventana más chica en la que se puede trabajar cómodo.
const MINIMO: [f32; 2] = [720.0, 480.0];
/// La que se abre la primera vez, si entra.
const COMODO: [f32; 2] = [1180.0, 760.0];
/// Cuánto se espera a que termine lo que esté abierto.
const ESPERA: Duration = Duration::from_secs(15);

fn main() -> ExitCode {
    let orden = argumentos::leer(std::env::args_os().skip(1));
    if orden == Orden::Version {
        println!("Organizador de archivos {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let datos = match historial::directorio_base() {
        Ok(d) => d,
        Err(e) => return no_se_puede(&e.to_string()),
    };
    match orden {
        Orden::Cerrar => cerrar(&datos),
        Orden::SegundoPlano => {
            fallos::vigilar(&datos);
            presentarse(&datos);
            ExitCode::from(segundo_plano::correr(datos) as u8)
        }
        Orden::Ventana(pedido) => {
            fallos::vigilar(&datos);
            // Si ya hay una ventana, que lo haga ella.
            let instancia = match instancia::tomar(&datos, Papel::Ventana) {
                Ok(Some(i)) => Some(i),
                Ok(None) => {
                    match instancia::enviar(&datos, Papel::Ventana, &pedido.a_texto()) {
                        Ok(()) => return ExitCode::SUCCESS,
                        // No contesta: mejor dos ventanas que ninguna. El motor no deja que
                        // muevan archivos a la vez.
                        Err(e) => fallos::anotar(&format!("la otra ventana no contesta: {e}")),
                    }
                    None
                }
                Err(e) => {
                    fallos::anotar(&format!("no se pudo saber si hay otra ventana: {e}"));
                    None
                }
            };
            presentarse(&datos);
            let instancia = instancia.map(Arc::new);
            let r = ventana(datos, pedido, instancia.clone());
            // El lugar se libera solo cuando el proceso termina del todo: para el instalador
            // es la señal de que ya puede reemplazar el programa.
            std::mem::forget(instancia);
            r
        }
        Orden::Version => ExitCode::SUCCESS,
    }
}

/// Le dice al sistema quién es el programa. Si falla, los avisos salen sin nombre: no es para
/// dejar de abrir.
fn presentarse(datos: &Path) {
    if let Err(e) = IDENTIDAD.registrar(datos) {
        fallos::anotar(&format!("no se pudo registrar el programa: {e}"));
    }
}

/// Pide a la ventana y al segundo plano que terminen, y espera a que lo hagan.
fn cerrar(datos: &Path) -> ExitCode {
    let papeles = [Papel::Ventana, Papel::SegundoPlano];
    let limite = Instant::now() + ESPERA;
    for p in papeles {
        if instancia::hay(datos, p) {
            // Si no se puede avisar, igual se espera: puede estar terminando.
            let _ = instancia::enviar(datos, p, &Pedido::Cerrar.a_texto());
        }
    }
    while papeles.iter().any(|p| instancia::hay(datos, *p)) {
        if Instant::now() > limite {
            return ExitCode::FAILURE;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    ExitCode::SUCCESS
}

/// Renderizadores a probar, en orden. DirectX 12 trae uno por software, así que anda hasta
/// sin placa de video; si no está, se prueba con OpenGL.
fn renderizadores() -> Vec<eframe::Renderer> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        // Para probar el segundo sin tener que romper el primero.
        if std::env::var_os("ORGANIZADOR_GRAFICOS").is_some_and(|v| v == "gl") {
            return vec![eframe::Renderer::Glow];
        }
        vec![eframe::Renderer::Wgpu, eframe::Renderer::Glow]
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    vec![eframe::Renderer::Glow]
}

fn icono() -> egui::IconData {
    image::load_from_memory(IDENTIDAD.icono_png).map_or_else(
        |_| egui::IconData::default(),
        |i| {
            let i = i.into_rgba8();
            egui::IconData {
                width: i.width(),
                height: i.height(),
                rgba: i.into_raw(),
            }
        },
    )
}

/// El tamaño con el que se cerró la última vez o uno cómodo, sin pasarse de la pantalla.
fn tamano(guardado: Option<Ventana>) -> [f32; 2] {
    let quiere = guardado.map_or(COMODO, |v| [v.ancho, v.alto]);
    let entra = pantalla::zona_util().map_or(quiere, |z| [z.ancho * 0.94, z.alto * 0.92]);
    [0, 1].map(|i| quiere[i].min(entra[i]).max(MINIMO[i].min(entra[i])))
}

fn ventana(datos: PathBuf, pedido: Pedido, instancia: Option<Arc<Instancia>>) -> ExitCode {
    let mut errores = Vec::new();
    for renderer in renderizadores() {
        let inicio = Instant::now();
        let lectura = Ajustes::leer(&datos);
        let guardada = lectura.ajustes.ventana;
        let (datos, pedido, instancia) = (datos.clone(), pedido.clone(), instancia.clone());
        let sistema = Arc::new(Escritorio::nuevo(datos.clone()));
        let opciones = eframe::NativeOptions {
            renderer,
            viewport: egui::ViewportBuilder::default()
                .with_title(IDENTIDAD.nombre)
                .with_app_id("organizador")
                .with_inner_size(tamano(guardada))
                .with_min_inner_size(MINIMO)
                .with_maximized(guardada.is_some_and(|v| v.maximizada))
                .with_icon(icono())
                .with_drag_and_drop(true),
            centered: true,
            ..Default::default()
        };
        let r = eframe::run_native(
            IDENTIDAD.nombre,
            opciones,
            Box::new(move |cc| {
                // Sirve para las pruebas en Windows y cuando alguien pide ayuda.
                eprintln!("ventana lista con {renderer} en {:?}", inicio.elapsed());
                #[cfg(any(windows, target_os = "macos"))]
                if let Some(w) = &cc.wgpu_render_state {
                    eprintln!("adaptador: {:?}", w.adapter.get_info());
                }
                Ok(Box::new(App::nueva(
                    cc, datos, lectura, sistema, instancia, pedido,
                )))
            }),
        );
        match r {
            Ok(()) => return ExitCode::SUCCESS,
            Err(e) => {
                fallos::anotar(&format!("no se pudo dibujar con {renderer}: {e}"));
                errores.push(format!("{renderer}: {e}"));
            }
        }
    }
    no_se_puede(&errores.join("\n"))
}

fn no_se_puede(por_que: &str) -> ExitCode {
    eprintln!("{por_que}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(IDENTIDAD.nombre)
        .set_description(format!(
            "No se pudo abrir la ventana en este equipo.\n\n{por_que}"
        ))
        .show();
    ExitCode::FAILURE
}
