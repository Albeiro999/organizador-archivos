//! Lo que hace la persona: el ratón, el teclado, lo que suelta encima y lo que toca afuera de
//! la ventana.

use std::fs;
use std::path::PathBuf;

use organizador_gui::modelo::{Modelo, Seccion};
use organizador_sistema::escritorio::residente::Evento;
use organizador_web_egui::egui::{
    vec2, Event, HoveredFile, ImeEvent, Key, Modifiers, MouseWheelSource, MouseWheelUnit,
    PointerButton, Pos2, RawInput, Rect, Theme, TouchDeviceId, TouchId, TouchPhase, ViewportId,
};
use serde_json::Value;

const ARCHIVO: &str = "/dev/entrada";

type Hacer = Box<dyn FnOnce(&mut Modelo)>;

/// Lo que pasó desde el cuadro anterior.
#[derive(Default)]
pub struct Leido {
    pub crudo: RawInput,
    /// Lo que se le pide a la ventana desde afuera.
    pub pedidos: Vec<Hacer>,
    /// Lo que se tocó en el ícono o en los avisos del que cuida las carpetas.
    pub tocados: Vec<Evento>,
    /// Las carpetas que se eligieron. Vacío si se arrepintió.
    pub elegidas: Option<Vec<PathBuf>>,
}

/// Lo que sigue igual entre un cuadro y el siguiente.
#[derive(Default)]
pub struct Entrada {
    encima: bool,
    sin_foco: bool,
}

impl Entrada {
    /// Lee lo que pasó. Cada renglón es una lista: qué pasó y sus datos. `letra`: cuánto se
    /// agrandó todo desde Ajustes.
    pub fn leer(&mut self, letra: f32) -> Leido {
        let mut l = Leido::default();
        let texto = fs::read_to_string(ARCHIVO).unwrap_or_default();
        for renglon in texto.lines() {
            if let Ok(Value::Array(v)) = serde_json::from_str(renglon) {
                self.anotar(&v, &mut l, letra);
            }
        }
        l.crudo.focused = !self.sin_foco;
        if self.encima {
            l.crudo.hovered_files.push(HoveredFile::default());
        }
        l
    }

    fn anotar(&mut self, v: &[Value], l: &mut Leido, letra: f32) {
        let n = |i: usize| v.get(i).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let par = |i: usize| vec2(n(i), n(i + 1)) / letra;
        let si = |i: usize| n(i) != 0.0;
        let texto = |i: usize| v.get(i).and_then(Value::as_str).unwrap_or_default();
        let rutas = || -> Vec<PathBuf> {
            let v = v.iter().skip(1).filter_map(Value::as_str);
            v.map(Into::into).collect()
        };
        let teclas = |i: usize| {
            let k = n(i) as u32;
            Modifiers {
                alt: k & 1 != 0,
                ctrl: k & 2 != 0,
                shift: k & 4 != 0,
                mac_cmd: k & 8 != 0,
                command: k & (2 | 8) != 0,
            }
        };
        let r = &mut l.crudo;
        match texto(0) {
            "ventana" => {
                r.time = v.get(1).and_then(Value::as_f64);
                r.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, par(2)));
                r.system_theme = Some(if si(5) { Theme::Dark } else { Theme::Light });
                r.max_texture_side = Some(n(6) as usize);
                r.viewports
                    .entry(ViewportId::ROOT)
                    .or_default()
                    .native_pixels_per_point = Some(n(4));
            }
            "mover" => r.events.push(Event::PointerMoved(par(1).to_pos2())),
            "salir" => r.events.push(Event::PointerGone),
            "boton" => r.events.push(Event::PointerButton {
                pos: par(1).to_pos2(),
                button: match n(3) as u32 {
                    1 => PointerButton::Middle,
                    2 => PointerButton::Secondary,
                    _ => PointerButton::Primary,
                },
                pressed: si(4),
                modifiers: teclas(5),
            }),
            // Además de contar como ratón: así las listas se arrastran con el dedo.
            "dedo" => r.events.push(Event::Touch {
                device_id: TouchDeviceId(0),
                id: TouchId(n(1) as u64),
                phase: match n(2) as u32 {
                    0 => TouchPhase::Start,
                    1 => TouchPhase::Move,
                    2 => TouchPhase::End,
                    _ => TouchPhase::Cancel,
                },
                pos: par(3).to_pos2(),
                force: None,
            }),
            "rueda" => r.events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: par(1),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
                modifiers: teclas(3),
            }),
            "tecla" => {
                if let Some(key) = Key::from_name(texto(1)) {
                    r.events.push(Event::Key {
                        key,
                        physical_key: None,
                        pressed: si(2),
                        repeat: si(3),
                        modifiers: teclas(4),
                    });
                }
            }
            "texto" => r.events.push(Event::Text(texto(1).into())),
            // Lo que se va escribiendo con el teclado de un teléfono o con una tilde suelta.
            "componiendo" => r.events.push(Event::Ime(ImeEvent::Preedit {
                text: texto(1).into(),
                active_range_chars: None,
            })),
            "compuesto" => r.events.push(Event::Ime(ImeEvent::Commit(texto(1).into()))),
            "pegar" => r.events.push(Event::Paste(texto(1).into())),
            "copiar" => r.events.push(Event::Copy),
            "cortar" => r.events.push(Event::Cut),
            "foco" => {
                self.sin_foco = !si(1);
                r.events.push(Event::WindowFocused(si(1)));
                if si(1) {
                    l.pedidos.push(Box::new(Modelo::al_volver));
                }
            }
            "encima" => self.encima = si(1),
            "abrir" => {
                let rutas = rutas();
                l.pedidos.push(Box::new(move |m| m.abrir_varias(rutas)));
            }
            // Una carpeta de quien mira la página. Si ya estaba abierta, empieza de nuevo.
            "traer" => {
                let ruta = PathBuf::from(texto(1));
                l.pedidos.push(Box::new(move |m| {
                    if let Some(i) = m.pestanas().iter().position(|p| p.ruta == ruta) {
                        m.cerrar_pestana(i);
                    }
                    m.abrir(&ruta);
                }));
            }
            "elegidas" => l.elegidas = Some(rutas()),
            "mirar" => l.pedidos.push(Box::new(Modelo::al_volver)),
            "ir" => {
                if let Some(s) = seccion(texto(1)) {
                    l.pedidos.push(Box::new(move |m| m.ir_a(s)));
                }
            }
            "menu" => l.tocados.push(Evento::Menu(texto(1).into())),
            "aviso" => l.tocados.push(Evento::Aviso(texto(1).into())),
            _ => {}
        }
    }
}

fn seccion(nombre: &str) -> Option<Seccion> {
    Some(match nombre {
        "ordenar" => Seccion::Ordenar,
        "automatico" => Seccion::Automatico,
        "copias" => Seccion::Copias,
        "historial" => Seccion::Historial,
        "ajustes" => Seccion::Ajustes,
        _ => return None,
    })
}
