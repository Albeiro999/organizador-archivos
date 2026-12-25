//! La ventana de verdad, con el motor de verdad, en un sistema donde se puede todo: sirve para
//! ver en Linux lo que en Windows depende del sistema (modo automático, menú del Explorador).
//!
//! Conviene darle una carpeta de datos aparte:
//! `ORGANIZADOR_HOME=/tmp/datos cargo run --example ventana -- CARPETA...`

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use eframe::egui;
use organizador_core::historial;
use organizador_core::lugares::Lugar;
use organizador_gui::ajustes::Ajustes;
use organizador_gui::app::App;
use organizador_gui::argumentos::{self, Orden};
use organizador_gui::pedidos::Pedido;
use organizador_gui::sistema::{Arranque, Escritorio, Sistema};

struct Vitrina {
    real: Escritorio,
    datos: PathBuf,
    arranque: AtomicBool,
    menu: AtomicBool,
}

impl Sistema for Vitrina {
    fn conocidos(&self) -> Vec<Lugar> {
        self.real.conocidos()
    }
    fn abrir(&self, ruta: &Path) -> io::Result<()> {
        eprintln!("abrir {}", ruta.display());
        Ok(())
    }
    fn mostrar_en_carpeta(&self, ruta: &Path) -> io::Result<()> {
        eprintln!("mostrar {}", ruta.display());
        Ok(())
    }
    fn abrir_enlace(&self, url: &str) -> io::Result<()> {
        eprintln!("enlace {url}");
        Ok(())
    }
    fn leer_de_internet(&self, _: &str, _: &str) -> io::Result<String> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn hay_papelera(&self) -> bool {
        true
    }
    fn mandar_a_la_papelera(&self, ruta: &Path) -> io::Result<bool> {
        let papelera = self.datos.join("papelera");
        std::fs::create_dir_all(&papelera)?;
        std::fs::rename(ruta, papelera.join(ruta.file_name().unwrap_or_default()))?;
        Ok(true)
    }
    fn abrir_papelera(&self) -> io::Result<()> {
        eprintln!("abrir la Papelera");
        Ok(())
    }
    fn puede_ser_automatico(&self) -> bool {
        true
    }
    fn arranque(&self) -> Arranque {
        if self.arranque.load(Ordering::Relaxed) {
            Arranque::Activo
        } else {
            Arranque::Inactivo
        }
    }
    fn poner_arranque(&self, si: bool) -> io::Result<()> {
        self.arranque.store(si, Ordering::Relaxed);
        Ok(())
    }
    fn hay_segundo_plano(&self) -> bool {
        true
    }
    fn iniciar_segundo_plano(&self) -> io::Result<()> {
        Ok(())
    }
    fn avisar_segundo_plano(&self, _: &Pedido) -> io::Result<()> {
        Ok(())
    }
    fn mostrar_ventana(&self, _: &Pedido) -> io::Result<()> {
        Ok(())
    }
    fn avisar_ventana(&self, _: &Pedido) -> io::Result<()> {
        Ok(())
    }
    fn menu_disponible(&self) -> bool {
        true
    }
    fn menu_activo(&self) -> bool {
        self.menu.load(Ordering::Relaxed)
    }
    fn poner_menu(&self, si: bool) -> io::Result<()> {
        self.menu.store(si, Ordering::Relaxed);
        Ok(())
    }
}

fn main() -> eframe::Result {
    let datos = historial::directorio_base().expect("no hay carpeta de datos");
    let pedido = match argumentos::leer(std::env::args_os().skip(1)) {
        Orden::Ventana(p) => p,
        _ => Pedido::Abrir { carpetas: vec![] },
    };
    let sistema = Arc::new(Vitrina {
        real: Escritorio::nuevo(datos.clone()),
        datos: datos.clone(),
        arranque: AtomicBool::new(true),
        menu: AtomicBool::new(true),
    });
    let lectura = Ajustes::leer(&datos);
    let tamano = lectura
        .ajustes
        .ventana
        .map_or([1180.0, 760.0], |v| [v.ancho, v.alto]);
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(tamano),
        ..Default::default()
    };
    eframe::run_native(
        "Organizador de archivos",
        opciones,
        Box::new(move |cc| {
            Ok(Box::new(App::nueva(
                cc, datos, lectura, sistema, None, pedido,
            )))
        }),
    )
}
