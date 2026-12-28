//! El programa de verdad, adentro de su página.
//!
//! La página le hace de computadora: los archivos viven en la memoria del navegador, y la
//! pantalla y el teclado son dos archivos más (`/dev/pantalla` y `/dev/entrada`). Así todo lo
//! que hay de este lado es código común, el mismo que corre en Windows.
#![cfg(target_family = "wasm")]

mod cuidado;
mod entrada;
mod pantalla;
mod sistema;

use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use organizador_core::historial;
use organizador_gui::ajustes::{Ajustes, Colores};
use organizador_gui::modelo::{Modelo, Seccion};
use organizador_gui::pantallas::{Pantallas, Para};
use organizador_gui::{trabajos, ui};
use organizador_web_egui::egui::{Context, ThemePreference, ViewportId};
use serde_json::{json, Value};

use cuidado::Cuidado;
use entrada::Entrada;
use pantalla::{decir, decir_dato, Pantalla};
use sistema::Pagina;

struct Programa {
    ctx: Context,
    modelo: Modelo,
    pantallas: Pantallas,
    sistema: Arc<Pagina>,
    cuidado: Cuidado,
    entrada: Entrada,
    pantalla: Pantalla,
    /// Para qué se está eligiendo una carpeta.
    eligiendo: Option<Para>,
    /// Lo último que se le contó a la página.
    contado: Value,
    /// Si se está escribiendo en un campo.
    escribe: bool,
    /// Lo que hay que hacer cuando se haya visto este cuadro, que ya dice que empezó.
    por_hacer: Vec<Box<dyn FnOnce()>>,
}

thread_local! {
    static PROGRAMA: RefCell<Option<Programa>> = const { RefCell::new(None) };
}

/// Abre el programa. Llamarlo de nuevo es cerrarlo y volverlo a abrir.
#[no_mangle]
pub extern "C" fn abrir() {
    let datos = historial::directorio_base().expect("falta ORGANIZADOR_HOME");
    PROGRAMA.with(|p| *p.borrow_mut() = Some(Programa::nuevo(&datos)));
}

/// Atiende lo que pasó desde la última vez y dibuja. Devuelve en cuántos milisegundos hay que
/// volver a llamarlo si no pasa nada antes.
#[no_mangle]
pub extern "C" fn cuadro() -> f64 {
    PROGRAMA.with(|p| {
        let mut p = p.borrow_mut();
        p.as_mut().map_or(f64::INFINITY, Programa::cuadro)
    })
}

impl Programa {
    fn nuevo(datos: &Path) -> Self {
        let ctx = Context::default();
        // La página avisa si quien la mira pidió menos movimiento.
        ui::instalar(&ctx, std::env::var_os("SIN_ANIMACIONES").is_none());
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let despertar = {
            let ctx = ctx.clone();
            Arc::new(move || ctx.request_repaint())
        };
        let sistema = Arc::new(Pagina::default());
        let lectura = Ajustes::leer(datos);
        Programa {
            ctx,
            modelo: Modelo::nuevo(datos.into(), lectura, sistema.clone(), despertar),
            pantallas: Pantallas::nuevas("Corre en la página del programa".into()),
            cuidado: Cuidado::nuevo(datos, sistema.clone()),
            sistema,
            entrada: Entrada::default(),
            pantalla: Pantalla::abrir(),
            eligiendo: None,
            contado: Value::Null,
            escribe: false,
            por_hacer: Vec::new(),
        }
    }

    fn cuadro(&mut self) -> f64 {
        let ya = std::mem::replace(&mut self.por_hacer, trabajos::pendientes());
        // Recién abierto, el primer cuadro ya es con la carpeta mirada.
        let seguir = !ya.is_empty() || self.contado.is_null();
        ya.into_iter().for_each(|hacer| hacer());
        let leido = self.entrada.leer(self.ctx.zoom_factor());
        for hacer in leido.pedidos {
            hacer(&mut self.modelo);
        }
        if let Some(rutas) = leido.elegidas {
            let para = self.eligiendo.take().filter(|_| !rutas.is_empty());
            if let Some(para) = para {
                para.usar(&mut self.modelo, rutas);
            }
        }
        let cuidar = self.cuidado.al_dia(leido.tocados);
        for p in self.sistema.ventana.recibir() {
            self.modelo.atender(p);
        }
        let mut espera = self.modelo.tick(Instant::now());
        // Lo que se encadena se hace en el momento: si no, se vería un paso a medias.
        let mut mas = if seguir {
            trabajos::pendientes()
        } else {
            Vec::new()
        };
        while !mas.is_empty() {
            mas.into_iter().for_each(|hacer| hacer());
            espera = self.modelo.tick(Instant::now());
            mas = trabajos::pendientes();
        }
        if self.modelo.al_frente() {
            decir("al frente", "");
        }
        self.contar();
        self.vestir();
        let (modelo, pantallas) = (&mut self.modelo, &mut self.pantallas);
        let salida = self
            .ctx
            .run_ui(leido.crudo, |ui| pantallas.mostrar(ui, modelo));
        if let Some(para) = self.pantallas.elegir_carpeta() {
            self.eligiendo = Some(para);
            decir("elegir", "");
        }
        let pronto = salida
            .viewport_output
            .get(&ViewportId::ROOT)
            .map(|v| v.repaint_delay);
        self.pantalla.mostrar(&self.ctx, salida);
        // En un teléfono, para que aparezca y se vaya el teclado.
        let escribe = self.ctx.text_edit_focused();
        if escribe != self.escribe {
            decir_dato("escribe", &json!(escribe));
            self.escribe = escribe;
        }
        if !self.por_hacer.is_empty() {
            return 0.0;
        }
        [cuidar, espera, pronto]
            .into_iter()
            .flatten()
            .min()
            .map_or(f64::INFINITY, |d| d.as_secs_f64() * 1000.0)
    }

    /// Le cuenta a la página qué se está haciendo, para que pueda acompañar.
    fn contar(&mut self) {
        let m = &self.modelo;
        let pantalla = match m.seccion() {
            Seccion::Ordenar => "ordenar",
            Seccion::Automatico => "automatico",
            Seccion::Copias => "copias",
            Seccion::Historial => "historial",
            Seccion::Ajustes => "ajustes",
        };
        let cuidadas = m.automatico().config.carpetas.iter();
        let cuidadas: Vec<_> = cuidadas.filter(|c| c.activa).map(|c| &c.ruta).collect();
        let abiertas: Vec<_> = m.pestanas().iter().map(|p| &p.ruta).collect();
        let ahora = json!({
            "pantalla": pantalla,
            "abiertas": abiertas,
            "copias": m.copias().resultado().is_some(),
            "cuidadas": cuidadas,
        });
        if ahora != self.contado {
            decir_dato("estado", &ahora);
            self.contado = ahora;
        }
    }

    /// Los colores y el tamaño de letra que se eligieron en Ajustes.
    fn vestir(&self) {
        let a = self.modelo.ajustes();
        let tema = match a.colores {
            Colores::Sistema => ThemePreference::System,
            Colores::Claro => ThemePreference::Light,
            Colores::Oscuro => ThemePreference::Dark,
        };
        if self.ctx.options(|o| o.theme_preference) != tema {
            self.ctx.set_theme(tema);
        }
        let escala = a.letra.escala();
        if (self.ctx.zoom_factor() - escala).abs() > 0.001 {
            self.ctx.set_zoom_factor(escala);
        }
    }
}
