//! Las carpetas que se mantienen ordenadas solas.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use eframe::egui::{vec2, Align, Frame, Layout, Margin, Rect, Sense, Ui, Vec2};
use organizador_core::automatico::{Cada, Cuidado, Espera, Vigilada};
use organizador_core::nucleo::norm;

use super::historial::resumida;
use super::lugar::{a_la_derecha, chica, desplazable, dos_columnas, en, linea, marco};
use super::{Luego, Pantallas, Para};
use crate::formato::momento_que_viene;
use crate::modelo::automatico::Marcha;
use crate::modelo::carteles::Accion;
use crate::modelo::Modelo;
use crate::sistema::Arranque;
use crate::textos;
use crate::ui::{
    iconos, menu, Aviso, Boton, BotonIcono, Desplegable, Icono, Interruptor, ItemMenu, Letra,
    Nombre, Segmentos, Tema, Texto, Tono,
};

const COLUMNA: f32 = 560.0;
/// Cuántas de las últimas veces se muestran.
const ULTIMAS: usize = 6;

pub(super) fn mostrar(ui: &mut Ui, v: &mut Pantallas, m: &Modelo, ventana: Rect, luego: &Luego) {
    let hoja = marco(ui, ventana, false, false).hoja;
    let a = m.automatico();
    desplazable(ui, hoja, "automatico", |ui| {
        super::lugar::extremos(
            ui,
            Letra::Titulo.renglon().unwrap_or(34.0),
            |ui| {
                ui.add(Texto::titulo("Carpetas en automático"));
            },
            |ui| {
                if a.config.hay_algo_que_hacer() && en_pausa(m).is_none() {
                    pausar(ui, luego);
                }
            },
        );
        // Mostrarlas todas apagadas sería mentir.
        let no_se_sabe = a.sin_leer.is_some() && a.config.carpetas.is_empty();
        let bajada = if !a.disponible {
            "En este sistema todavía no se puede. Podés ordenarlas a mano cuando quieras.".into()
        } else if a.parado() || no_se_sabe {
            // El aviso de abajo dice qué pasa ahora.
            "Cuando está en marcha, Organizador las revisa aunque esta ventana esté cerrada.".into()
        } else if a.config.hay_algo_que_hacer() {
            "Organizador las revisa aunque esta ventana esté cerrada.".into()
        } else {
            format!(
                "Prendé la que quieras y voy ordenando lo que esté suelto, aunque cierres esta \
                 ventana. {}",
                textos::cuanto_espero(Espera::default())
            )
        };
        ui.add_space(6.0);
        ui.add(Texto::nuevo(bajada).suave());
        if !a.disponible {
            return;
        }
        ui.add_space(20.0);
        avisos(ui, m, v, luego);
        if no_se_sabe {
            return;
        }
        let mut agregar = false;
        dos_columnas(
            ui,
            COLUMNA,
            40.0,
            |ui| {
                for (ruta, vigilada) in carpetas(m) {
                    ui.push_id(&ruta, |ui| una_carpeta(ui, m, v, &ruta, vigilada, luego));
                    linea(ui);
                }
                ui.add_space(18.0);
                let boton = Boton::nuevo("Agregar carpeta").icono(Icono::Mas);
                agregar = ui.add(boton).clicked();
            },
            |ui| {
                ui.add_space(4.0);
                lo_que_hizo(ui, m, v, luego);
                if a.config.hay_algo_que_hacer() {
                    ui.add_space(26.0);
                    Frame::new()
                        .fill(Tema::de(ui).campo)
                        .corner_radius(14)
                        .inner_margin(Margin::symmetric(18, 16))
                        .show(ui, |ui| al_iniciar(ui, m, luego));
                }
            },
        );
        if agregar {
            v.elegir = Some(Para::Automatico);
        }
    });
}

/// Las que ya se cuidan y, después, las que casi todo el mundo tiene.
fn carpetas(m: &Modelo) -> Vec<(PathBuf, Option<&Vigilada>)> {
    let config = &m.automatico().config.carpetas;
    let mut v: Vec<_> = config.iter().map(|c| (c.ruta.clone(), Some(c))).collect();
    for c in m.conocidas() {
        if m.automatico().de(&c.lugar.ruta).is_none() {
            v.push((c.lugar.ruta.clone(), None));
        }
    }
    v
}

// --------------------------------------------------------------------- avisos

/// Hasta cuándo está en pausa, si lo está.
fn en_pausa(m: &Modelo) -> Option<chrono::NaiveDateTime> {
    let config = &m.automatico().config;
    let hasta = chrono::DateTime::from_timestamp(config.pausado_hasta?, 0)?;
    let si = config.en_pausa(SystemTime::now());
    si.then(|| hasta.with_timezone(&chrono::Local).naive_local())
}

fn avisos(ui: &mut Ui, m: &Modelo, v: &Pantallas, luego: &Luego) {
    let a = m.automatico();
    if let Some(t) = textos::lista_sin_leer(a) {
        Aviso::nuevo(Tono::Atencion, t.titulo)
            .detalle(t.bajada)
            .mostrar(ui, |_| {});
    } else if let Some(t) = textos::lista_danada(a) {
        let aviso = Aviso::nuevo(Tono::Atencion, t.titulo).detalle(t.bajada);
        if aviso.cerrable().mostrar(ui, |_| {}) {
            luego.hacer(|m| m.empezar_sin_carpetas());
        }
    } else if let Some(e) = &a.error {
        Aviso::nuevo(Tono::Mal, "No se pudo guardar el cambio.")
            .detalle(e.as_str())
            .mostrar(ui, |_| {});
    } else if let Some(hasta) = en_pausa(m).filter(|_| a.config.hay_algo_que_hacer()) {
        let titulo = format!("En pausa. Sigue {}.", momento_que_viene(hasta, v.ahora));
        Aviso::nuevo(Tono::Nota, titulo).mostrar(ui, |ui| {
            if ui.add(Boton::nuevo("Seguir ahora").chico()).clicked() {
                luego.hacer(|m| m.pausar(None));
            }
        });
    } else if a.parado() && a.arranque.is_some() {
        Aviso::nuevo(Tono::Atencion, "Ahora no se está revisando ninguna.")
            .detalle("Se cerró la parte del programa que las cuida.")
            .mostrar(ui, |ui| {
                if ui
                    .add(Boton::nuevo("Volver a ponerla en marcha").chico())
                    .clicked()
                {
                    luego.hacer(|m| m.hacer(Accion::Reiniciar));
                }
            });
    } else {
        return;
    }
    ui.add_space(14.0);
}

fn pausar(ui: &mut Ui, luego: &Luego) {
    const HORA: i64 = 60 * 60;
    Desplegable::nuevo("Pausar")
        .icono(Icono::Pausa)
        .mostrar(ui, |ui| {
            for (texto, cuanto) in [
                ("Por 1 hora", HORA),
                ("Hasta mañana", 24 * HORA),
                ("Por 1 semana", 7 * 24 * HORA),
            ] {
                if ui.add(ItemMenu::nuevo(texto)).clicked() {
                    let hasta = chrono::Utc::now().timestamp() + cuanto;
                    luego.hacer(move |m| m.pausar(Some(hasta)));
                }
            }
        });
}

// ----------------------------------------------------------------- una carpeta

fn una_carpeta(
    ui: &mut Ui,
    m: &Modelo,
    v: &Pantallas,
    ruta: &Path,
    vigilada: Option<&Vigilada>,
    luego: &Luego,
) {
    const CUADRO: f32 = 40.0;
    const AIRE: f32 = 14.0;
    const ENTRE: f32 = 8.0;
    const CONTROLES: f32 = 46.0 + ENTRE + 36.0;
    let t = Tema::de(ui);
    let nombre = m.nombre(ruta);
    let activa = vigilada.is_some_and(|x| x.activa);
    ui.add_space(18.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = vec2(AIRE, 0.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(CUADRO), Sense::hover());
        let (fondo, tinta) = if activa {
            (t.amarillo, t.sobre_amarillo)
        } else {
            (t.tab, t.suave)
        };
        ui.painter().rect_filled(rect, 11, fondo);
        iconos::pintar_en(ui.painter(), rect.center(), 22.0, Icono::Carpeta, tinta);
        ui.vertical(|ui| {
            ui.set_width(ui.available_width() - CONTROLES - AIRE);
            ui.add(Texto::seccion(nombre.as_str()));
            let camino = ruta.display().to_string();
            ui.add(Nombre::nuevo(&camino).letra(Letra::Chica).suave());
        });
        // A la altura del cuadro, aunque el texto ocupe varios renglones.
        let (zona, _) = ui.allocate_exact_size(vec2(CONTROLES, CUADRO), Sense::hover());
        let mas = en(ui, zona, Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = ENTRE;
            let mut si = activa;
            let que = format!("Poner {nombre} en automático");
            if ui.add(Interruptor::nuevo(&mut si, que)).changed() {
                let ruta = ruta.to_path_buf();
                luego.hacer(move |m| m.cambiar_automatico(&ruta, move |x| x.activa = si));
            }
            let mas = BotonIcono::nuevo(Icono::Opciones, format!("Más opciones para {nombre}"));
            ui.add(mas.suave())
        });
        menu(&mas, |ui| {
            let ver = ItemMenu::nuevo("Ver cómo quedaría").icono(Icono::Ordenar);
            if ui.add(ver).clicked() {
                let ruta = ruta.to_path_buf();
                luego.hacer(move |m| m.abrir(&ruta));
            }
            let abrir = ItemMenu::nuevo("Abrir la carpeta").icono(Icono::Abrir);
            if ui.add(abrir).clicked() {
                let ruta = ruta.to_path_buf();
                luego.hacer(move |m| m.abrir_afuera(&ruta));
            }
            let conocida = m
                .conocidas()
                .iter()
                .any(|c| norm(&c.lugar.ruta) == norm(ruta));
            if vigilada.is_some() && !conocida {
                ItemMenu::separador(ui);
                let quitar = ItemMenu::nuevo("Quitarla de la lista").icono(Icono::Papelera);
                if ui.add(quitar.peligro()).clicked() {
                    let ruta = ruta.to_path_buf();
                    luego.hacer(move |m| m.quitar_automatico(&ruta));
                }
            }
        });
    });
    if let Some(x) = vigilada.filter(|x| x.activa) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(CUADRO + AIRE);
            ui.vertical(|ui| como(ui, m, v, &nombre, x, luego));
        });
    }
    ui.add_space(18.0);
}

/// Qué hacer con ella, cuándo y cómo viene.
fn como(ui: &mut Ui, m: &Modelo, v: &Pantallas, nombre: &str, x: &Vigilada, luego: &Luego) {
    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 8.0);
        let ruta = x.ruta.clone();
        let mut cuidado = x.cuidado;
        let opciones = [Cuidado::Avisar, Cuidado::Ordenar].map(|c| (c, textos::cuidado(c)));
        ui.add(Segmentos::nuevo(
            format!("Qué hacer con {nombre}"),
            &mut cuidado,
            &opciones,
        ));
        if cuidado != x.cuidado {
            let ruta = ruta.clone();
            luego.hacer(move |m| m.cambiar_automatico(&ruta, move |x| x.cuidado = cuidado));
        }
        match x.cuidado {
            Cuidado::Avisar => {
                let mut cada = x.cada;
                let opciones = [Cada::Dia, Cada::Semana].map(|c| (c, textos::cada(c)));
                let d = Desplegable::nuevo(textos::cada(cada)).nombre("Cada cuánto");
                if d.elegir(ui, &mut cada, &opciones) {
                    luego.hacer(move |m| m.cambiar_automatico(&ruta, move |x| x.cada = cada));
                }
            }
            Cuidado::Ordenar => {
                let mut espera = x.espera;
                let opciones = [
                    Espera::AlMomento,
                    Espera::UnDia,
                    Espera::TresDias,
                    Espera::UnaSemana,
                ]
                .map(|e| (e, textos::espera(e)));
                let d = Desplegable::nuevo(textos::espera(espera)).nombre("Cuándo");
                if d.elegir(ui, &mut espera, &opciones) {
                    luego.hacer(move |m| m.cambiar_automatico(&ruta, move |x| x.espera = espera));
                }
            }
        }
    });
    let situacion = m.automatico().situacion(&x.ruta);
    let marcha = m.automatico().marcha();
    let texto = textos::situacion(x, situacion, marcha, v.ahora);
    if !texto.is_empty() {
        ui.add_space(10.0);
        ui.add(chica(texto));
    }
    let Some(s) = situacion.filter(|s| s.disponible) else {
        return;
    };
    let ver = |ui: &mut Ui| {
        if ui.add(Boton::nuevo("Ver cómo quedaría").chico()).clicked() {
            let ruta = x.ruta.clone();
            luego.hacer(move |m| m.abrir(&ruta));
        }
    };
    // Para no tener que esperar a que pregunte: desde ahí se ordenan.
    if marcha == Marcha::Andando && s.turno.is_some_and(|t| t.pregunta) {
        ui.add_space(12.0);
        ver(ui);
    }
    if let Some(p) = &s.problema {
        ui.add_space(12.0);
        let t = textos::problema(p, nombre);
        let aviso = Aviso::nuevo(Tono::Atencion, t.titulo).detalle(t.bajada);
        aviso.mostrar(ui, |_| {});
    }
    if let Some(n) = s.en_espera {
        ui.add_space(12.0);
        let t = textos::en_espera(n, nombre);
        let aviso = Aviso::nuevo(Tono::Atencion, t.titulo).detalle(t.bajada);
        let botones = |ui: &mut Ui| {
            // En pausa, o sin nadie que las cuide, decirle que sí no haría nada.
            if marcha == Marcha::Andando && ui.add(Boton::nuevo("Ordenarlos").chico()).clicked() {
                let ruta = x.ruta.clone();
                luego.hacer(move |m| m.permitir_automatico(&ruta));
            }
            ver(ui);
        };
        // En la ventana más chica y con la letra más grande no entran en un renglón.
        let apretado = ui.available_width() < 360.0;
        aviso.mostrar(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(8.0);
            if apretado {
                ui.vertical(botones);
            } else {
                botones(ui);
            }
        });
    }
}

// ------------------------------------------------------------- la otra columna

fn lo_que_hizo(ui: &mut Ui, m: &Modelo, v: &Pantallas, luego: &Luego) {
    ui.add(Texto::subtitulo("Lo que hizo solo"));
    let ultimas = m.historial().automaticas(v.ahora, 30);
    if ultimas.is_empty() {
        ui.add_space(8.0);
        let texto = "Acá vas a ver cada vez que ordene algo, por si querés deshacerlo.";
        ui.add(Texto::parrafo(texto).suave());
        return;
    }
    for r in ultimas.into_iter().take(ULTIMAS) {
        ui.push_id(&r.id, |ui| resumida(ui, m, v, r, luego));
    }
}

/// «Arrancar al iniciar Windows». Está también en los ajustes: es la misma fila.
pub(super) fn al_iniciar(ui: &mut Ui, m: &Modelo, luego: &Luego) {
    let a = m.automatico();
    let deshabilitado = a.arranque == Some(Arranque::Deshabilitado);
    let que = "Arrancar al iniciar Windows";
    let activas = a.config.carpetas.iter().filter(|c| c.activa);
    let cuales: Vec<String> = activas.map(|c| m.nombre(&c.ruta)).collect();
    let mut si = m.ajustes().arrancar_solo && !deshabilitado;
    let se_sabe = a.sin_leer.is_none() || !cuales.is_empty();
    let detalle = textos::al_iniciar(si, deshabilitado, se_sabe.then_some(&cuales));
    a_la_derecha(ui, que, &detalle, |ui| {
        let r = ui.add_enabled(!deshabilitado, Interruptor::nuevo(&mut si, que));
        if r.changed() {
            luego.hacer(move |m| m.poner_arrancar_solo(si));
        }
    });
}
