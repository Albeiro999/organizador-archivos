//! Todo lo que se ordenó: buscar dónde quedó algo y deshacer.

use eframe::egui::{
    Align, Frame, Layout, Margin, Rect, ScrollArea, TextWrapMode, Ui, UiBuilder, Vec2,
};
use organizador_core::categorias::CARPETAS;
use organizador_core::historial::Resumen;
use organizador_core::textos::{miles, plural};

use super::lugar::{
    chica, columna, dos_renglones, en, extremos, fuerte, linea, marco, margen, FILA_LARGA,
};
use super::{Luego, Pantallas};
use crate::formato::{leer_momento, momento};
use crate::modelo::historial::{Hallado, LIMITE};
use crate::modelo::{Dialogo, Modelo};
use crate::textos;
use crate::ui::{
    cuadro, menu, Aviso, Boton, BotonIcono, Buscador, Hilera, Icono, ItemMenu, Letra, Nombre, Tema,
    Texto, Tono,
};

/// Alto de una operación, con su línea.
const FILA: f32 = 67.0;
const BUSCADOR: f32 = 620.0;
/// Lo que entra la barra de desplazamiento en el margen de la hoja.
const BARRA: f32 = 18.0;

pub(super) fn mostrar(ui: &mut Ui, v: &mut Pantallas, m: &Modelo, ventana: Rect, luego: &Luego) {
    let hoja = marco(ui, ventana, false, false).hoja;
    let zona = margen(hoja).with_min_y(hoja.top() + 30.0);
    let h = m.historial();
    let filas: &[Resumen] = h.filas.as_deref().map_or(&[], |f| f);
    en(ui, zona, super::lugar::abajo(), |ui| {
        ui.shrink_clip_rect(hoja);
        let titulo = if h.filas.is_some() && filas.is_empty() {
            "Todavía no se ordenó nada"
        } else {
            "¿Buscás algo que se movió?"
        };
        ui.add(Texto::titulo(titulo));
        if let Some(e) = &h.error {
            ui.add_space(16.0);
            Aviso::nuevo(Tono::Mal, "No se pudo leer el historial.")
                .detalle(e.as_str())
                .mostrar(ui, |_| {});
        }
        if filas.is_empty() {
            if h.filas.is_some() {
                ui.add_space(10.0);
                let texto = "Acá va a quedar anotado cada archivo que se mueva, para encontrarlo \
                             o para deshacerlo.";
                ui.add(Texto::parrafo(texto).suave());
            }
            return;
        }
        ui.add_space(18.0);
        let mut texto = h.busqueda().to_string();
        let buscador = Buscador::nuevo(&mut texto, "Buscar un archivo por su nombre");
        let ancho = BUSCADOR.min(ui.available_width());
        let r = ui.add(buscador.grande().ancho(ancho));
        if std::mem::take(&mut v.ir_al_buscador) {
            r.request_focus();
        }
        if texto != h.busqueda() {
            luego.hacer(move |m| m.buscar_en_historial(&texto));
        }
        if h.busqueda().trim().is_empty() {
            operaciones(ui, m, v, filas, luego);
        } else {
            hallados(ui, m, v, luego);
        }
    });
}

// ------------------------------------------------------------------- buscador

fn hallados(ui: &mut Ui, m: &Modelo, v: &Pantallas, luego: &Luego) {
    let h = m.historial();
    ui.add_space(14.0);
    let Some(hallados) = &h.hallados else {
        // Todavía está escribiendo: casi siempre tarda menos de lo que se llega a leer.
        return;
    };
    if hallados.is_empty() {
        ui.add(Texto::nuevo("No hay ninguno con ese nombre entre lo que se ordenó.").suave());
        return;
    }
    let cuantos = if h.coinciden > hallados.len() {
        format!("Los {LIMITE} más nuevos de {}", miles(h.coinciden))
    } else {
        plural(h.coinciden, "archivo", "archivos")
    };
    ui.add(chica(cuantos));
    ui.add_space(8.0);
    ScrollArea::vertical()
        .id_salt("hallados")
        .auto_shrink(false)
        .show(ui, |ui| {
            let ancho = BUSCADOR
                .max(ui.available_width() * 0.75)
                .min(ui.available_width() - 12.0);
            Frame::new()
                .fill(Tema::de(ui).campo)
                .corner_radius(14)
                .inner_margin(Margin::symmetric(18, 4))
                .show(ui, |ui| {
                    ui.set_width(ancho - 36.0);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    for (i, x) in hallados.iter().enumerate() {
                        if i > 0 {
                            linea(ui);
                        }
                        ui.add_space(12.0);
                        ui.push_id(i, |ui| un_hallado(ui, m, v, x, luego));
                        ui.add_space(12.0);
                    }
                });
            ui.add_space(24.0);
        });
}

fn un_hallado(ui: &mut Ui, m: &Modelo, v: &Pantallas, x: &Hallado, luego: &Luego) {
    let a = &x.archivo;
    extremos(
        ui,
        38.0,
        |ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            cuadro(ui, a.categoria, 34.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.add(Nombre::nuevo(&a.nombre).letra(Letra::Fuerte));
                let carpeta = a.ruta.parent().map(|p| m.ruta_legible(p));
                let desde = leer_momento(&a.fecha).map(|f| momento(f, v.ahora));
                let donde = match (x.esta, carpeta, desde) {
                    (true, Some(c), Some(d)) => format!("Está en {c} desde {d}"),
                    (true, Some(c), None) => format!("Está en {c}"),
                    (_, Some(c), _) => format!("Se guardó en {c}, pero ya no está ahí"),
                    _ => String::new(),
                };
                ui.add(chica(donde).una_linea());
            });
        },
        |ui| {
            let mostrar = Boton::nuevo("Mostrar").nombre(format!("Mostrar {}", a.nombre));
            if x.esta && ui.add(mostrar.chico()).clicked() {
                let ruta = a.ruta.clone();
                luego.hacer(move |m| m.mostrar_en_carpeta(&ruta));
            }
        },
    );
}

// ---------------------------------------------------------------- operaciones

fn operaciones(ui: &mut Ui, m: &Modelo, v: &Pantallas, filas: &[Resumen], luego: &Luego) {
    ui.add_space(29.0);
    let ancho = ui.available_width().min(FILA_LARGA);
    let titulo = ui.available_rect_before_wrap();
    let titulo = titulo.with_max_x(titulo.left() + ancho);
    let titulo = titulo.with_max_y(titulo.top() + 36.0);
    ui.advance_cursor_after_rect(titulo);
    let mut arriba = ui.new_child(
        UiBuilder::new()
            .max_rect(titulo)
            .layout(super::lugar::abajo()),
    );
    extremos(
        &mut arriba,
        36.0,
        |ui| {
            ui.add(Texto::subtitulo("Todo lo que se ordenó"));
        },
        |ui| {
            let mas =
                ui.add(BotonIcono::nuevo(Icono::Opciones, "Más opciones del historial").suave());
            menu(&mas, |ui| {
                let vaciar = ItemMenu::nuevo("Vaciar el historial").icono(Icono::Papelera);
                if ui.add(vaciar.peligro()).clicked() {
                    luego.hacer(|m| m.preguntar(Dialogo::OlvidarTodo));
                }
            });
        },
    );
    ui.add_space(1.0);
    let ilegibles = m.historial().ilegibles.len();
    if ilegibles > 0 {
        let texto = format!(
            "{} del historial no se {} leer.",
            plural(ilegibles, "archivo", "archivos"),
            if ilegibles == 1 { "puede" } else { "pueden" }
        );
        Aviso::nuevo(Tono::Atencion, texto)
            .detalle("Lo que se movió esas veces sigue en su lugar, pero no se puede deshacer desde acá.")
            .mostrar(ui, |_| {});
        ui.add_space(6.0);
    }
    // La barra va en el margen, como en las demás pantallas.
    let zona = ui.available_rect_before_wrap();
    let con_barra = zona.with_max_x(zona.right() + BARRA);
    en(ui, con_barra, super::lugar::abajo(), |ui| {
        ScrollArea::vertical()
            .id_salt("operaciones")
            .auto_shrink(false)
            .show_rows(ui, FILA, filas.len(), |ui, rango| {
                ui.set_max_width(ancho);
                for r in &filas[rango] {
                    ui.push_id(&r.id, |ui| una_operacion(ui, m, v, r, luego));
                }
            });
    });
}

fn una_operacion(ui: &mut Ui, m: &Modelo, v: &Pantallas, r: &Resumen, luego: &Luego) {
    let ancho = ui.available_width();
    let raiz = std::path::PathBuf::from(&r.raiz);
    let t = textos::fila(r, &m.nombre(&raiz), v.ahora);
    let ocupada = m.operacion().is_some();
    // De a poco, lo menos importante deja lugar.
    let (con_hilera, con_nota, con_fecha) = (ancho > 760.0, ancho > 620.0, ancho > 480.0);
    extremos(
        ui,
        FILA - 1.0,
        |ui| {
            if con_fecha {
                columna(ui, 146.0, |ui| {
                    ui.add(Texto::nuevo(t.cuando.as_str()).suave());
                });
            }
            let debajo = match (con_fecha, con_nota || t.nota.is_empty()) {
                (true, true) => return drop(ui.add(fuerte(t.que.as_str()).una_linea())),
                (true, false) => t.nota.clone(),
                (false, true) => t.cuando.clone(),
                (false, false) => format!("{}. {}", t.cuando, t.nota),
            };
            dos_renglones(ui, fuerte(t.que.as_str()), chica(debajo));
        },
        |ui| {
            let mas = ui.add(
                BotonIcono::nuevo(Icono::Opciones, format!("Más opciones para {}", t.que)).suave(),
            );
            menu(&mas, |ui| {
                let abrir = ItemMenu::nuevo("Abrir la carpeta").icono(Icono::Abrir);
                if ui.add(abrir).clicked() {
                    let raiz = raiz.clone();
                    luego.hacer(move |m| m.abrir_afuera(&raiz));
                }
                ItemMenu::separador(ui);
                let quitar = ItemMenu::nuevo("Quitar del historial").icono(Icono::Papelera);
                if ui.add(quitar.peligro()).clicked() {
                    let id = r.id.clone();
                    luego.hacer(move |m| m.preguntar(Dialogo::Olvidar(id)));
                }
            });
            columna(ui, 132.0, |ui| {
                if !t.se_puede_deshacer {
                    return;
                }
                let b = Boton::nuevo("Deshacer").icono(Icono::Deshacer).chico();
                let b = b.nombre(format!("Deshacer {}", t.que));
                if ui.add_enabled(!ocupada, b).clicked() {
                    let ids = vec![r.id.clone()];
                    luego.hacer(move |m| m.pedir_deshacer(ids));
                }
            });
            if con_nota {
                columna(ui, 158.0, |ui| {
                    ui.set_max_width(ui.available_width() - 10.0);
                    ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                    ui.add(chica(t.nota.as_str()));
                });
            }
            if con_hilera {
                columna(ui, 164.0, |ui| {
                    let partes = partes(r);
                    ui.add(Hilera::nueva(&partes).maximo(28));
                });
            }
        },
    );
    linea(ui);
}

/// De qué eran los archivos de una operación, para sus cuadraditos.
pub(super) fn partes(r: &Resumen) -> Vec<(&str, usize)> {
    let mut v: Vec<(&str, usize)> = r.categorias.iter().map(|(c, n)| (*c, *n)).collect();
    if v.is_empty() && r.carpetas > 0 {
        v.push((CARPETAS, r.carpetas));
    }
    v
}

/// Los cuadraditos y el botón de deshacer de algo que se hizo solo.
pub(super) fn resumida(ui: &mut Ui, m: &Modelo, v: &Pantallas, r: &Resumen, luego: &Luego) {
    let t = textos::fila(r, &m.nombre(std::path::Path::new(&r.raiz)), v.ahora);
    extremos(
        ui,
        66.0,
        |ui| {
            let zona = ui.available_rect_before_wrap();
            let layout = Layout::top_down(Align::Min);
            en(ui, zona.with_min_y(zona.top() + 14.0), layout, |ui| {
                ui.add(fuerte(t.que.as_str()).una_linea());
                ui.add(chica(t.cuando.as_str()));
            });
        },
        |ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            if t.se_puede_deshacer {
                let b = BotonIcono::nuevo(Icono::Deshacer, format!("Deshacer {}", t.que));
                if ui.add_enabled(m.operacion().is_none(), b.suave()).clicked() {
                    let ids = vec![r.id.clone()];
                    luego.hacer(move |m| m.pedir_deshacer(ids));
                }
            } else {
                ui.add(chica(t.nota.as_str()));
            }
            let partes = partes(r);
            ui.add(Hilera::nueva(&partes).lado(10.0).maximo(20));
        },
    );
    linea(ui);
}
