//! Las pantallas. Cada una lee el [`Modelo`] y dibuja; lo que pide la persona se anota en
//! [`Luego`] y se hace cuando ya está todo dibujado.

mod ajustes;
mod aparte;
mod automatico;
mod carteles;
mod copias;
mod detalle;
mod historial;
mod inicio;
mod lugar;
mod ordenar;
#[cfg(test)]
mod pruebas;
mod resultado;

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Instant;

use chrono::NaiveDateTime;
use eframe::egui::{Align2, Color32, FontId, Id, Order, Rect, Ui};

use crate::formato;
use crate::miniaturas::Miniaturas;
use crate::modelo::carteles::Accion;
use crate::modelo::{Modelo, Seccion};
use crate::ui::{iconos, Icono, ItemRiel, Letra, Riel, Tema};

use aparte::Aparte;

/// Para qué se está eligiendo una carpeta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Para {
    /// Para ordenarla.
    Ordenar,
    /// Para mantenerla ordenada.
    Automatico,
    /// Para buscar copias.
    Copias,
}

impl Para {
    /// Hace lo que corresponda con las carpetas elegidas.
    pub fn usar(self, m: &mut Modelo, carpetas: Vec<PathBuf>) {
        match self {
            Para::Ordenar => m.abrir_varias(carpetas),
            Para::Automatico => {
                for c in carpetas {
                    m.mantener_ordenada(&c);
                }
            }
            Para::Copias => {
                for c in carpetas {
                    m.buscar_copias_tambien_en(&c);
                }
            }
        }
    }
}

type Orden = Box<dyn FnOnce(&mut Modelo)>;

/// Lo que la persona pidió mientras se dibujaba.
#[derive(Default)]
struct Luego(RefCell<Vec<Orden>>);

impl Luego {
    fn hacer(&self, f: impl FnOnce(&mut Modelo) + 'static) {
        self.0.borrow_mut().push(Box::new(f));
    }

    /// Copia un texto y lo dice.
    fn copiar(&self, ui: &Ui, texto: String) {
        ui.ctx().copy_text(texto);
        self.hacer(|m| m.nota("Copiado. Pegalo donde quieras."));
    }

    /// Hace lo que dice un botón. Copiar no es cosa del modelo.
    fn accion(&self, ui: &Ui, a: &Accion) {
        match a {
            Accion::Copiar(t) => self.copiar(ui, t.clone()),
            otra => {
                let a = otra.clone();
                self.hacer(move |m| m.hacer(a));
            }
        }
    }
}

/// Lo que las pantallas recuerdan mientras están abiertas y al modelo no le importa.
#[derive(Default)]
pub struct Pantallas {
    miniaturas: Miniaturas,
    ordenar: ordenar::Memoria,
    /// Una ventana que se abrió encima, si hay.
    aparte: Option<Aparte>,
    /// Hay que abrir el selector de carpetas del sistema.
    elegir: Option<Para>,
    /// Llevar el foco al buscador de la pantalla.
    ir_al_buscador: bool,
    /// Lo que se puede contar de este equipo para pedir ayuda.
    equipo: String,
    /// Desde cuándo se está mostrando la pantalla de inicio.
    inicio_desde: Option<Instant>,
    ahora: NaiveDateTime,
}

impl Pantallas {
    /// `equipo`: con qué se dibuja y otros datos que sirven para pedir ayuda.
    pub fn nuevas(equipo: String) -> Self {
        Pantallas {
            equipo,
            ..Pantallas::default()
        }
    }

    /// Dibuja la ventana y hace lo que se haya pedido.
    pub fn mostrar(&mut self, ui: &mut Ui, m: &mut Modelo) {
        self.miniaturas.al_dia(ui.ctx());
        self.ahora = formato::ahora();
        let ventana = ui.max_rect();
        ui.painter().rect_filled(ventana, 0, Tema::de(ui).mesa);
        let luego = Luego::default();
        if !self.hay_algo_encima(m) {
            self.atajos(ui, m, &luego);
        }
        self.riel(ui, ventana, m, &luego);
        match m.seccion() {
            Seccion::Ordenar => ordenar::mostrar(ui, self, m, ventana, &luego),
            Seccion::Automatico => automatico::mostrar(ui, self, m, ventana, &luego),
            Seccion::Copias => copias::mostrar(ui, self, m, ventana, &luego),
            Seccion::Historial => historial::mostrar(ui, self, m, ventana, &luego),
            Seccion::Ajustes => ajustes::mostrar(ui, self, m, ventana, &luego),
        }
        self.sin_buscador(m, &luego);
        carteles::mostrar(ui, m, ventana, &luego);
        aparte::mostrar(ui, self, m, &luego);
        soltar(ui, ventana);
        let pedido = luego.0.into_inner();
        if !pedido.is_empty() {
            for f in pedido {
                f(m);
            }
            ui.ctx().request_repaint();
        }
    }

    /// Si hay que abrir el selector de carpetas. Lo dice una sola vez.
    pub fn elegir_carpeta(&mut self) -> Option<Para> {
        self.elegir.take()
    }

    /// Si hay una ventana que espera respuesta: lo demás no recibe el teclado.
    fn hay_algo_encima(&self, m: &Modelo) -> bool {
        self.aparte.is_some() || m.dialogo().is_some()
    }

    /// Si nadie atendió el pedido, acá no hay buscador: el del historial encuentra cualquier
    /// archivo que se haya movido.
    fn sin_buscador(&mut self, m: &Modelo, luego: &Luego) {
        if !self.ir_al_buscador {
            return;
        }
        let h = m.historial();
        if m.seccion() == Seccion::Historial && h.viendo.is_none() {
            // Mientras se lee todavía no está; si no hay nada anotado, no va a estar.
            self.ir_al_buscador = h.filas.is_none() && h.error.is_none();
        } else if m.pestana().is_some_and(|p| p.analizando()) {
            self.ir_al_buscador = false;
        } else {
            luego.hacer(|m| m.ir_a(Seccion::Historial));
        }
    }

    fn riel(&self, ui: &mut Ui, ventana: Rect, m: &Modelo, luego: &Luego) {
        let arriba = [
            (Seccion::Ordenar, Icono::Ordenar, "Ordenar"),
            (Seccion::Automatico, Icono::Automatico, "Automático"),
            (Seccion::Copias, Icono::Copias, "Copias"),
            (Seccion::Historial, Icono::Reloj, "Historial"),
        ]
        .map(|(parte, icono, nombre)| ItemRiel {
            parte,
            icono,
            nombre,
        });
        let de_abajo = [ItemRiel {
            parte: Seccion::Ajustes,
            icono: Icono::Ajustes,
            nombre: "Ajustes",
        }];
        lugar::en(ui, ventana, lugar::abajo(), |ui| {
            if let Some(s) = Riel::nuevo(&arriba, &de_abajo).mostrar(ui, m.seccion()) {
                luego.hacer(move |m| m.ir_a(s));
            }
        });
    }

    fn atajos(&mut self, ui: &Ui, m: &Modelo, luego: &Luego) {
        use eframe::egui::{Key, KeyboardShortcut, Modifiers};
        let ctx = ui.ctx();
        let escribe = ctx.egui_wants_keyboard_input();
        let tocado = |modificador: Modifiers, tecla: Key| {
            ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(modificador, tecla)))
        };
        let control = Modifiers::COMMAND;
        // El mismo gesto que en un navegador. En muchos teclados el «+» es la tecla del «=».
        let letra = m.ajustes().letra;
        for (teclas, nueva) in [
            (&[Key::Plus, Key::Equals][..], letra.mas()),
            (&[Key::Minus], letra.menos()),
            (&[Key::Num0], Default::default()),
        ] {
            let mut alguna = false;
            for tecla in teclas {
                alguna |= tocado(control, *tecla);
            }
            if alguna && nueva != letra {
                luego.hacer(move |m| m.cambiar_ajustes(|a| a.letra = nueva));
            }
        }
        if tocado(Modifiers::NONE, Key::F5) {
            luego.hacer(|m| m.actualizar());
        }
        if tocado(control, Key::O) {
            self.elegir = Some(Para::Ordenar);
        }
        if tocado(control, Key::F) {
            self.ir_al_buscador = true;
        }
        let secciones = [
            (Key::Num1, Seccion::Ordenar),
            (Key::Num2, Seccion::Automatico),
            (Key::Num3, Seccion::Copias),
            (Key::Num4, Seccion::Historial),
            (Key::Num5, Seccion::Ajustes),
        ];
        for (tecla, s) in secciones {
            if tocado(control, tecla) {
                luego.hacer(move |m| m.ir_a(s));
            }
        }
        if m.seccion() != Seccion::Ordenar {
            return;
        }
        if tocado(control, Key::Tab) && !m.pestanas().is_empty() {
            let otra = m.actual().map_or(0, |i| (i + 1) % m.pestanas().len());
            luego.hacer(move |m| m.mostrar(Some(otra)));
        }
        if tocado(control, Key::W) {
            if let Some(i) = m.actual() {
                luego.hacer(move |m| m.cerrar_pestana(i));
            }
        }
        // Mientras se escribe, Ctrl+Z es de lo que se está escribiendo.
        let hecho = m.pestana().and_then(|p| p.hecho.as_ref());
        if let Some(h) = hecho.filter(|h| !h.ids.is_empty() && !escribe) {
            if tocado(control, Key::Z) {
                let ids = h.ids.clone();
                luego.hacer(move |m| m.pedir_deshacer(ids));
            }
        }
    }
}

/// Mientras se arrastra algo por encima de la ventana.
fn soltar(ui: &Ui, ventana: Rect) {
    if ui.ctx().input(|i| i.raw.hovered_files.is_empty()) {
        return;
    }
    let t = Tema::de(ui);
    let p = ui.ctx().layer_painter(eframe::egui::LayerId::new(
        Order::Foreground,
        Id::unique("soltar"),
    ));
    let velo = if t.oscuro {
        Color32::from_black_alpha(150)
    } else {
        Color32::from_rgba_unmultiplied(0x16, 0x20, 0x2e, 110)
    };
    p.rect_filled(ventana, 0, velo);
    let caja = Rect::from_center_size(ventana.center(), eframe::egui::vec2(430.0, 170.0));
    p.rect_filled(caja, 18, t.amarillo);
    let arriba = caja.center() - eframe::egui::vec2(0.0, 26.0);
    iconos::pintar_en(&p, arriba, 44.0, Icono::Descargar, t.sobre_amarillo);
    let letra: FontId = Letra::Subtitulo.fuente();
    p.text(
        caja.center() + eframe::egui::vec2(0.0, 34.0),
        Align2::CENTER_CENTER,
        "Soltá la carpeta y te muestro cómo quedaría",
        letra,
        t.sobre_amarillo,
    );
}
