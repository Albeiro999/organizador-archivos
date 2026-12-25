//! Elegir qué carpeta ordenar.

use std::time::{Duration, Instant};

use eframe::egui::{vec2, Rect, Ui};

use super::lugar::desplazable;
use super::{Luego, Pantallas, Para};
use crate::modelo::novedades;
use crate::modelo::{Conocida, Cuanto, Modelo};
use crate::textos;
use crate::ui::{Boton, BotonPrincipal, Enlace, Icono, Letra, TarjetaCarpeta, Texto};

/// Aire entre tarjetas.
const ENTRE: f32 = 28.0;
/// Contar lo que hay suele tardar menos que esto: antes no se muestra nada a medias.
const PACIENCIA: Duration = Duration::from_millis(400);

pub(super) fn mostrar(ui: &mut Ui, v: &mut Pantallas, m: &Modelo, hoja: Rect, luego: &Luego) {
    let comoda = hoja.width() > 760.0 && hoja.height() > 600.0;
    let hoja = if comoda {
        // El margen de siempre y un poco más: es la primera impresión.
        hoja.shrink2(vec2(22.0, 0.0))
    } else {
        hoja
    };
    let contando = m
        .conocidas()
        .iter()
        .any(|c| matches!(c.cuanto, Cuanto::Contando));
    let desde = *v.inicio_desde.get_or_insert_with(Instant::now);
    let a_medias = contando && desde.elapsed() < PACIENCIA;
    // Las que tienen algo para ordenar van con su dibujo; las demás, en un renglón.
    let (tranquilas, con_algo): (Vec<_>, Vec<_>) =
        m.conocidas().iter().partition(|c| sueltos(c) == Some(0));
    let en_orden = !contando && con_algo.is_empty() && !tranquilas.is_empty();

    desplazable(ui, hoja, "inicio", |ui| {
        ui.add_space(if comoda { 34.0 } else { 0.0 });
        let (titulo, bajada) = if en_orden {
            (
                "Está todo en orden",
                "No hay nada para ordenar en tus carpetas de siempre.",
            )
        } else {
            (
                "¿Qué carpeta ordenamos?",
                "Primero te muestro cómo quedaría. No se mueve nada hasta que vos digas.",
            )
        };
        ui.add(Texto::nuevo(titulo).letra(Letra::TituloInicio));
        ui.add_space(10.0);
        ui.add(Texto::nuevo(bajada).letra(Letra::BajadaInicio).suave());
        if a_medias {
            ui.ctx().request_repaint_after(Duration::from_millis(30));
            return;
        }
        ui.add_space(if comoda { 46.0 } else { 26.0 });
        tarjetas(ui, m, &con_algo, luego);
        if !tranquilas.is_empty() {
            sin_nada(ui, &tranquilas, en_orden, luego);
        }
        botones(ui, v, m.conocidas().is_empty(), &con_algo, luego);
        if let Some(nueva) = m.version_nueva() {
            ui.add_space(34.0);
            let r = ui.add(Enlace::nuevo(format!(
                "Ya se puede bajar la versión {nueva}"
            )));
            if r.clicked() {
                luego.hacer(|m| m.abrir_enlace(&novedades::pagina()));
            }
        }
    });
}

/// Cuántos archivos sueltos tiene, si ya se sabe.
fn sueltos(c: &Conocida) -> Option<usize> {
    match &c.cuanto {
        Cuanto::Lista(v) => Some(v.len() - v.carpetas),
        _ => None,
    }
}

fn tarjetas(ui: &mut Ui, m: &Modelo, cuales: &[&Conocida], luego: &Luego) {
    let hay = cuales.len();
    let entran = ((ui.available_width() + ENTRE) / (TarjetaCarpeta::ANCHO + ENTRE)) as usize;
    // Cinco o seis quedan mejor en dos filas parejas que en una de cuatro y otra con el resto.
    let por_fila = match hay {
        5 | 6 if entran < hay => entran.min(3),
        _ => entran,
    }
    .max(1);
    for fila in cuales.chunks(por_fila) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = ENTRE;
            for c in fila {
                una(ui, m, c, luego);
            }
        });
        ui.add_space(24.0);
    }
}

fn una(ui: &mut Ui, m: &Modelo, c: &Conocida, luego: &Luego) {
    let texto = textos::tarjeta(&c.cuanto);
    let mut partes: Vec<(&str, usize)> = Vec::new();
    if let Cuanto::Lista(v) = &c.cuanto {
        for (categoria, n) in v.grupos.iter().flat_map(|g| &g.mezcla) {
            match partes.iter_mut().find(|(c, _)| c == categoria) {
                Some((_, total)) => *total += n,
                None => partes.push((categoria, *n)),
            }
        }
    }
    let detalle = if m.automatico().cuida(&c.lugar.ruta) && !texto.detalle.is_empty() {
        format!("{}. En automático", texto.detalle)
    } else {
        texto.detalle
    };
    let mut tarjeta = TarjetaCarpeta::nueva(c.lugar.nombre, sueltos(c))
        .detalle(detalle)
        .partes(&partes);
    if matches!(c.cuanto, Cuanto::NoSePuede(_)) {
        tarjeta = tarjeta.en_lugar_de_la_cantidad(texto.texto);
    }
    if ui.add(tarjeta).clicked() {
        let ruta = c.lugar.ruta.clone();
        luego.hacer(move |m| m.abrir(&ruta));
    }
}

/// Las que no tienen nada para mover. Igual se pueden abrir.
fn sin_nada(ui: &mut Ui, cuales: &[&Conocida], solas: bool, luego: &Luego) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 6.0);
        let texto = if solas {
            "Igual podés abrirlas:"
        } else {
            "Sin nada para ordenar:"
        };
        ui.add(Texto::nuevo(texto).suave());
        for c in cuales {
            if ui.add(Enlace::nuevo(c.lugar.nombre).suave()).clicked() {
                let ruta = c.lugar.ruta.clone();
                luego.hacer(move |m| m.abrir(&ruta));
            }
        }
    });
    ui.add_space(26.0);
}

/// `ninguna`: no hay ninguna carpeta a la vista, así que elegir una es lo que hay para hacer.
fn botones(ui: &mut Ui, v: &mut Pantallas, ninguna: bool, con_algo: &[&Conocida], luego: &Luego) {
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 10.0);
        let juntas: Vec<_> = con_algo
            .iter()
            .filter(|c| sueltos(c).is_some())
            .map(|c| c.lugar.ruta.clone())
            .collect();
        if juntas.len() > 1 {
            let boton = Boton::nuevo(format!("Abrir las {} juntas", juntas.len()));
            if ui.add(boton).clicked() {
                luego.hacer(move |m| m.abrir_varias(juntas));
            }
        }
        let elegir = if ninguna {
            let boton = BotonPrincipal::nuevo("Elegir una carpeta").mediano();
            ui.add(boton.icono(Icono::Carpeta))
        } else {
            ui.add(Boton::nuevo("Elegir otra carpeta").icono(Icono::Carpeta))
        };
        if elegir.clicked() {
            v.elegir = Some(Para::Ordenar);
        }
        ui.add(Texto::nuevo("o arrastrá una hasta acá").suave());
    });
}
