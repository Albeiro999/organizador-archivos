//! Los ajustes, las reglas y qué es este programa.

use std::cell::Cell;

use eframe::egui::text::LayoutJob;
use eframe::egui::{CursorIcon, Frame, Label, Margin, Rect, Sense, Ui};

use super::aparte::Aparte;
use super::automatico::al_iniciar;
use super::lugar::{ajuste, desplazable, dos_columnas, extremos, linea, marco, si_o_no};
use super::{Luego, Pantallas};
use crate::ajustes::{Colores, Letra as Tamano};
use crate::modelo::{novedades, Modelo};
use crate::textos;
use crate::ui::{Boton, Enlace, Icono, Letra, Segmentos, Tema, Texto};

const COLUMNA: f32 = 500.0;

pub(super) fn mostrar(ui: &mut Ui, v: &mut Pantallas, m: &Modelo, ventana: Rect, luego: &Luego) {
    let hoja = marco(ui, ventana, false, false).hoja;
    desplazable(ui, hoja, "ajustes", |ui| {
        ui.add(Texto::titulo("Ajustes"));
        ui.add_space(8.0);
        dos_columnas(
            ui,
            COLUMNA,
            44.0,
            |ui| generales(ui, m, luego),
            |ui| {
                ui.add_space(17.0);
                reglas(ui, v, m, luego);
                ui.add_space(38.0);
                acerca_de(ui, v, m, luego);
            },
        );
    });
}

/// Un ajuste con su aire y su línea.
fn con_linea(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    ui.add_space(16.0);
    f(ui);
    ui.add_space(16.0);
    linea(ui);
}

fn generales(ui: &mut Ui, m: &Modelo, luego: &Luego) {
    let a = m.ajustes();
    let como_el_sistema = if cfg!(windows) {
        "Como Windows"
    } else {
        "Como el sistema"
    };
    con_linea(ui, |ui| {
        ajuste(ui, "Colores", "", |ui| {
            let mut v = a.colores;
            let opciones = [
                (Colores::Sistema, como_el_sistema),
                (Colores::Claro, "Claro"),
                (Colores::Oscuro, "Oscuro"),
            ];
            ui.add(Segmentos::nuevo("Colores", &mut v, &opciones));
            if v != a.colores {
                luego.hacer(move |m| m.cambiar_ajustes(|a| a.colores = v));
            }
        });
    });
    con_linea(ui, |ui| {
        ajuste(ui, "Tamaño de letra", "", |ui| {
            let mut v = a.letra;
            let opciones = [
                (Tamano::Normal, "Normal"),
                (Tamano::Grande, "Grande"),
                (Tamano::MasGrande, "Más grande"),
            ];
            ui.add(Segmentos::nuevo("Tamaño de letra", &mut v, &opciones));
            if v != a.letra {
                luego.hacer(move |m| m.cambiar_ajustes(|a| a.letra = v));
            }
        });
    });
    con_linea(ui, |ui| {
        let detalle = "Con Simples hay menos: junta PDF, hojas de cálculo y textos en Documentos.";
        ajuste(ui, "Cantidad de carpetas", detalle, |ui| {
            let mut v = a.simples;
            let opciones = [(false, "Detalladas"), (true, "Simples")];
            ui.add(Segmentos::nuevo("Cantidad de carpetas", &mut v, &opciones));
            if v != a.simples {
                luego.hacer(move |m| m.cambiar_ajustes(|a| a.simples = v));
            }
        });
    });
    if let Some(mut si) = m.menu() {
        con_linea(ui, |ui| {
            let detalle = "Agrega «Ordenar con Organizador» al hacer clic derecho en una carpeta. \
                           En Windows 11 está en «Mostrar más opciones».";
            if si_o_no(ui, &mut si, "Ordenar desde el Explorador", detalle) {
                luego.hacer(move |m| m.poner_menu(si));
            }
        });
    }
    if m.automatico().disponible {
        con_linea(ui, |ui| al_iniciar(ui, m, luego));
    }
    con_linea(ui, |ui| {
        let mut si = a.avisar_versiones;
        let detalle = "Pregunta en GitHub una vez por semana. No envía datos tuyos.";
        if si_o_no(ui, &mut si, "Avisar cuando haya una versión nueva", detalle) {
            luego.hacer(move |m| m.cambiar_ajustes(|a| a.avisar_versiones = si));
        }
    });
}

fn reglas(ui: &mut Ui, v: &mut Pantallas, m: &Modelo, luego: &Luego) {
    ui.add(Texto::subtitulo("Tus reglas"));
    ui.add_space(6.0);
    let reglas = &m.ajustes().reglas;
    let texto = match reglas.len() {
        0 => {
            "Decidí adónde va cada cosa: que los .xml vayan a Facturas, o que los .blend no se \
             muevan."
        }
        1 => "Vale para todas las carpetas.",
        _ => {
            "Valen para todas las carpetas. Si dos alcanzan al mismo archivo, gana la más precisa."
        }
    };
    ui.add(Texto::parrafo(texto).suave());
    ui.add_space(8.0);
    for r in reglas {
        let (cuales, que) = textos::regla(r);
        let cambiar = Cell::new(false);
        extremos(
            ui,
            46.0,
            |ui| cambiar.set(cambiar.get() | una_regla(ui, &cuales, &que)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                let quitar = Enlace::nuevo("Quitar").suave();
                let dicho = format!("Quitar la regla: {cuales} {que}");
                if ui.add(quitar.nombre(dicho)).clicked() {
                    let r = r.clone();
                    luego.hacer(move |m| m.cambiar_ajustes(|a| a.reglas.retain(|x| *x != r)));
                }
                let dicho = format!("Cambiar la regla: {cuales} {que}");
                let enlace = Enlace::nuevo("Cambiar").suave().nombre(dicho);
                cambiar.set(cambiar.get() | ui.add(enlace).clicked());
            },
        );
        if cambiar.get() {
            v.aparte = Some(Aparte::regla(r));
        }
        linea(ui);
    }
    ui.add_space(14.0);
    let agregar = Boton::nuevo("Agregar regla").icono(Icono::Mas);
    if ui.add(agregar).clicked() {
        v.aparte = Some(Aparte::Regla(Default::default()));
    }
}

/// Una regla en una frase. Devuelve si se tocó: es un atajo de «Cambiar», que va al lado.
fn una_regla(ui: &mut Ui, cuales: &str, que: &str) -> bool {
    let toca = ui.interact(ui.max_rect(), ui.unique_id().with("regla"), Sense::CLICK);
    let t = Tema::de(ui);
    let mut frase = LayoutJob::default();
    frase.append(cuales, 0.0, Letra::Fuerte.formato(t.tinta));
    let color = if toca.hovered() { t.tinta } else { t.suave };
    frase.append(&format!(" {que}"), 0.0, Letra::Cuerpo.formato(color));
    let aire = Frame::new().inner_margin(Margin::symmetric(0, 8));
    aire.show(ui, |ui| ui.add(Label::new(frase).selectable(false)));
    toca.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn acerca_de(ui: &mut Ui, v: &Pantallas, m: &Modelo, luego: &Luego) {
    let version = env!("CARGO_PKG_VERSION");
    let version = version.strip_suffix(".0").unwrap_or(version);
    ui.add(Texto::seccion(format!("Organizador de archivos {version}")));
    ui.add_space(6.0);
    let texto = "Programa libre, sin publicidad ni cuenta. Tus archivos nunca salen de esta \
                 computadora.";
    ui.add(Texto::parrafo(texto).suave());
    ui.add_space(12.0);
    if let Some(nueva) = m.version_nueva() {
        let bajar = Boton::nuevo(format!("Bajar la versión {nueva}")).icono(Icono::Descargar);
        if ui.add(bajar).clicked() {
            luego.hacer(|m| m.abrir_enlace(&novedades::pagina()));
        }
        ui.add_space(14.0);
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = eframe::egui::vec2(20.0, 10.0);
        if ui.add(Enlace::nuevo("Contar un problema")).clicked() {
            luego.hacer(|m| m.abrir_enlace(&novedades::ayuda()));
        }
        let copiar = ui.add(Enlace::nuevo("Copiar datos técnicos"));
        if copiar.clicked() {
            luego.copiar(ui, crate::fallos::para_ayuda(&v.equipo));
        }
        if ui.add(Enlace::nuevo("Licencias")).clicked() {
            luego.hacer(|m| m.ver_licencias());
        }
    });
}
