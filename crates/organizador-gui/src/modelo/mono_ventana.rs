//! Alguien que aprieta cualquier cosa en la ventana. Lo mismo que [`super::mono`], pero con el
//! mouse y el teclado: nada entra en pánico, nada se pierde y siempre termina.

use std::fs;
use std::io::Write;

use eframe::egui::{vec2, Context, Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2};
use egui_kittest::Harness;

use super::mono::{contenidos, semillas, Azar};
use super::pruebas::{quieto, Banco};
use super::*;
use crate::pantallas::Pantallas;
use crate::ui;

const TECLAS: &[Key] = &[
    Key::Tab,
    Key::Tab,
    Key::Enter,
    Key::Space,
    Key::Escape,
    Key::ArrowDown,
    Key::ArrowUp,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::PageDown,
    Key::End,
    Key::Home,
    Key::Delete,
    Key::Backspace,
    Key::F5,
];
const CON_CONTROL: &[Key] = &[
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::F,
    Key::W,
    Key::Z,
    Key::A,
    Key::Tab,
    Key::Plus,
    Key::Num0,
    Key::O,
];
const TEXTOS: &[&str] = &["a", "Facturas", "foto", "../x", " ", "ñandú", ".xml", "con"];

type Ventana = Harness<'static, (Pantallas, Banco)>;

fn ventana(b: Banco, azar: &mut Azar) -> Ventana {
    let tamano = [
        vec2(1180.0, 760.0),
        vec2(720.0, 480.0),
        vec2(1900.0, 1000.0),
    ][azar.hasta(3)];
    Harness::builder()
        .with_size(tamano)
        .with_max_steps(60)
        .with_context_setup(|ctx: &Context| ui::instalar(ctx, false))
        .build_ui_state(
            |ui, (p, b)| {
                b.m().tick(Instant::now());
                p.mostrar(ui, b.m());
                // En la prueba no hay selector de carpetas.
                p.elegir_carpeta();
            },
            (Pantallas::nuevas("Dibuja con nada".into()), b),
        )
}

/// Algo de la ventana que se pueda apretar o, cada tanto, cualquier punto.
fn donde(x: &Ventana, azar: &mut Azar) -> (Pos2, String) {
    let sirven: Vec<_> = x.ctx.viewport(|v| {
        let w = &v.prev_pass.widgets;
        let todos = w.layers().flat_map(|(_, w)| w);
        todos
            .filter(|w| w.enabled && w.sense.senses_click() && w.interact_rect.is_positive())
            .map(|w| w.interact_rect.center())
            .collect()
    });
    match azar.de(&sirven) {
        Some(p) if !azar.uno_en(6) => (*p, format!("botón en {p:?}")),
        _ => {
            let r = x.ctx.content_rect();
            let p = r.lerp_inside(vec2(
                azar.hasta(1000) as f32 / 1000.0,
                azar.hasta(1000) as f32 / 1000.0,
            ));
            (p, format!("punto {p:?}"))
        }
    }
}

fn apretar(x: &mut Ventana, azar: &mut Azar) -> String {
    let nada = Modifiers::NONE;
    match azar.hasta(12) {
        0..=6 => {
            let (pos, que) = donde(x, azar);
            let boton = if azar.uno_en(8) {
                PointerButton::Secondary
            } else {
                PointerButton::Primary
            };
            x.event(Event::PointerMoved(pos));
            for _ in 0..1 + usize::from(azar.uno_en(8)) {
                for pressed in [true, false] {
                    x.event(Event::PointerButton {
                        pos,
                        button: boton,
                        pressed,
                        modifiers: nada,
                    });
                }
            }
            que
        }
        7 | 8 => {
            let t = *azar.de(TECLAS).unwrap();
            x.key_press(t);
            format!("{t:?}")
        }
        9 => {
            let t = *azar.de(CON_CONTROL).unwrap();
            x.key_press_modifiers(Modifiers::COMMAND, t);
            format!("Ctrl {t:?}")
        }
        10 => {
            let t = *azar.de(TEXTOS).unwrap();
            x.event(Event::Text(t.into()));
            format!("escribe «{t}»")
        }
        _ => {
            let delta = vec2(0.0, azar.hasta(800) as f32 - 400.0);
            x.event(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta,
                modifiers: nada,
                phase: eframe::egui::TouchPhase::Move,
                source: eframe::egui::MouseWheelSource::Wheel,
            });
            format!("rueda {delta:?}")
        }
    }
}

fn una_vuelta(semilla: u64) {
    let mut azar = Azar::nuevo(semilla);
    let mut b = Banco::nuevo();
    let nombres: Vec<String> = (0..40)
        .map(|i| {
            let ext = ["jpg", "pdf", "xml", "mp3", "zzz", "mkv", "lnk"][i % 7];
            let carpeta = ["", "", "", "Viaje/", "Viaje/Más/"][i % 5];
            format!("{carpeta}archivo {i}.{ext}")
        })
        .collect();
    let nombres: Vec<&str> = nombres.iter().map(String::as_str).collect();
    let raices = [b.carpeta("Descargas", &nombres), b.carpeta("Fotos", &[])];
    for (i, n) in nombres.iter().take(6).enumerate() {
        fs::copy(raices[0].join(n), raices[1].join(format!("copia {i}.jpg"))).unwrap();
    }
    b.conocida("Descargas", &raices[0]);
    b.conocida("Imágenes", &raices[1]);
    b.arrancar();
    let textos = || {
        let mut v: Vec<String> = contenidos(&raices).into_values().collect();
        v.sort();
        v
    };
    let mut hay = textos();
    let mut x = ventana(b, &mut azar);
    let mut hecho = vec![format!("semilla {semilla}")];
    for paso in 0..120 {
        hecho.push(apretar(&mut x, &mut azar));
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| x.step()));
        if let Err(e) = r {
            eprintln!("{}", hecho.join("\n"));
            std::panic::resume_unwind(e);
        }
        if azar.uno_en(25) {
            let texto = format!("nuevo {paso}");
            let ruta = raices[0].join(format!("nuevo {paso}.txt"));
            let mut f = fs::File::create_new(ruta).unwrap();
            f.write_all(texto.as_bytes()).unwrap();
            hay.push(texto);
            x.state_mut().1.m().al_volver();
        }
        if azar.uno_en(3) {
            std::thread::sleep(Duration::from_millis(3));
        }
    }
    let limite = Instant::now() + Duration::from_secs(20);
    while !quieto(x.state_mut().1.m()) {
        assert!(Instant::now() < limite, "no termina\n{}", hecho.join("\n"));
        x.step();
        std::thread::sleep(Duration::from_millis(2));
    }
    // Lo que se mandó a la Papelera tiene que tener otro igual en las carpetas.
    let mut estan = textos();
    let papelera = x.state_mut().1.sistema.papelera.lock().unwrap().clone();
    let el_ultimo = papelera.iter().find(|t| !estan.contains(t));
    assert_eq!(el_ultimo, None, "\n{}", hecho.join("\n"));
    estan.extend(papelera);
    estan.sort();
    hay.sort();
    assert_eq!(estan, hay, "\n{}", hecho.join("\n"));
    let m = x.state_mut().1.m();
    let mal = m
        .carteles()
        .iter()
        .flat_map(|c| c.detalles.iter().chain([&c.texto]))
        .find(|t| t.contains("error del programa"));
    assert_eq!(mal, None, "\n{}", hecho.join("\n"));
}

#[test]
fn mono_en_la_ventana() {
    semillas(2).for_each(una_vuelta);
}
