//! Archivos repetidos: dónde buscar, cuál se queda y apartar los demás.

use std::path::PathBuf;

use chrono::NaiveDate;
use eframe::egui::{vec2, Rect, ScrollArea, Ui, Vec2};
use organizador_core::categorias::COPIAS;
use organizador_core::duplicados::Repetido;
use organizador_core::textos::plural;

use super::aparte::Aparte;
use super::carteles::barra;
use super::lugar::{abajo, cabecera, chica, en, extremos, linea, marco, margen, pie, FILA_LARGA};
use super::{Luego, Pantallas, Para};
use crate::formato::{dia, fecha_de_archivo, tamano};
use crate::modelo::copias::{Etapa, Resultado};
use crate::modelo::hecho::Hecho;
use crate::modelo::operacion::Que;
use crate::modelo::Modelo;
use crate::textos;
use crate::ui::{
    flechas, menu, Aviso, Boton, BotonIcono, BotonPrincipal, Casilla, Icono, ItemMenu, Letra,
    Nombre, Opcion, Pasos, Texto, Tono,
};
use crate::vista::nombre_de;

pub(super) fn mostrar(ui: &mut Ui, v: &mut Pantallas, m: &Modelo, ventana: Rect, luego: &Luego) {
    let lugar = marco(ui, ventana, false, true);
    let zona = margen(lugar.hoja).with_min_y(lugar.hoja.top() + 30.0);
    let c = m.copias();
    let apartando = m
        .operacion()
        .filter(|o| matches!(o.que, Que::Apartar | Que::Papelera));
    let titulo = match apartando {
        Some(o) => textos::operacion(o, m.ahora()),
        None => textos::copias(c),
    };
    let fin = cabecera(ui, zona, &titulo, |ui| match &c.etapa {
        _ if apartando.is_some() => {}
        Etapa::Lista(_) => {
            if ui.add(Boton::nuevo("Buscar de nuevo")).clicked() {
                luego.hacer(|m| m.copias_mut().volver());
            }
        }
        Etapa::Hecho(h) if !h.ids.is_empty() => {
            let b = Boton::nuevo("Deshacer").icono(Icono::Deshacer);
            if ui.add_enabled(m.operacion().is_none(), b).clicked() {
                let ids = h.ids.clone();
                luego.hacer(move |m| m.pedir_deshacer(ids));
            }
        }
        _ => {}
    });
    let cuerpo = zona.with_min_y(fin + 18.0);
    if let Some(o) = apartando {
        en(ui, cuerpo, abajo(), |ui| avance(ui, o.fraccion()));
        let (frase, boton) = match o.que {
            Que::Papelera => (
                "De cada una queda otra idéntica en su lugar.",
                "Mandando a la Papelera",
            ),
            _ => (
                "Van a «Copias para revisar». No se borra nada.",
                "Apartando",
            ),
        };
        return pie(ui, lugar.pie, frase, |ui| {
            ui.add(BotonPrincipal::nuevo(boton).ocupado(true));
            if ui
                .add_enabled(!o.deteniendo(), Boton::nuevo("Detener"))
                .clicked()
            {
                luego.hacer(|m| m.detener());
            }
        });
    }
    match &c.etapa {
        Etapa::Elegir => donde(ui, v, m, cuerpo, lugar.pie, luego),
        Etapa::Buscando { .. } => {
            let a = c.avance().unwrap_or_default();
            if a.total > 0 {
                let cuanto = a.leidos as f32 / a.total as f32;
                en(ui, cuerpo, abajo(), |ui| avance(ui, cuanto));
            }
            pie(
                ui,
                lugar.pie,
                "Podés usar otras partes del programa mientras tanto.",
                |ui| {
                    ui.add(BotonPrincipal::nuevo("Buscando").ocupado(true));
                    if ui.add(Boton::nuevo("Detener")).clicked() {
                        luego.hacer(|m| m.copias_mut().volver());
                    }
                },
            );
        }
        Etapa::Lista(r) => {
            let cuerpo = sin_mirar(ui, r, cuerpo);
            // Hasta el borde de la hoja: ahí se corta lo que sigue.
            grupos(ui, v, m, r, cuerpo.with_max_y(lugar.hoja.bottom()), luego);
            al_pie(ui, m, r, lugar.pie, luego);
        }
        Etapa::Hecho(h) => hecho(ui, v, m, h, cuerpo, lugar.pie, luego),
        Etapa::Problema(_) => pie(ui, lugar.pie, "", |ui| {
            if ui.add(BotonPrincipal::nuevo("Volver a intentar")).clicked() {
                luego.hacer(|m| m.copias_mut().volver());
            }
        }),
    }
}

fn avance(ui: &mut Ui, cuanto: f32) {
    ui.add_space(4.0);
    let ancho = ui.available_width().min(620.0);
    barra(ui, vec2(ancho, 8.0), cuanto);
}

// ------------------------------------------------------------- dónde se busca

fn donde(ui: &mut Ui, v: &mut Pantallas, m: &Modelo, zona: Rect, al_pie: Rect, luego: &Luego) {
    let hay = !m.copias().elegidas().is_empty();
    let zona = las_apartadas(ui, v, m, zona);
    en(ui, zona, abajo(), |ui| {
        ScrollArea::vertical()
            .id_salt("dónde buscar")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.set_max_width(620.0_f32.min(ui.available_width() - 14.0));
                ui.add(Texto::seccion("Buscar en"));
                ui.add_space(8.0);
                for (i, d) in m.copias().donde.iter().enumerate() {
                    extremos(
                        ui,
                        46.0,
                        |ui| {
                            super::lugar::columna(ui, 150.0, |ui| {
                                let casilla = Casilla::nueva(d.elegida, d.nombre.as_str());
                                if ui.add(casilla.con_texto()).clicked() {
                                    luego.hacer(move |m| {
                                        if let Some(d) = m.copias_mut().donde.get_mut(i) {
                                            d.elegida = !d.elegida;
                                        }
                                    });
                                }
                            });
                            let ruta = d.ruta.display().to_string();
                            ui.add(Nombre::nuevo(&ruta).letra(Letra::Chica).suave());
                        },
                        |_| {},
                    );
                    linea(ui);
                }
                ui.add_space(18.0);
                let agregar = Boton::nuevo("Agregar carpeta").icono(Icono::Mas);
                if ui.add(agregar).clicked() {
                    v.elegir = Some(Para::Copias);
                }
                ui.add_space(24.0);
            });
    });
    let frase = "Mira también adentro de las subcarpetas. Con muchos videos puede tardar.";
    pie(ui, al_pie, frase, |ui| {
        let buscar = BotonPrincipal::nuevo("Buscar copias").icono(Icono::Buscar);
        if ui.add_enabled(hay, buscar).clicked() {
            luego.hacer(|m| m.buscar_copias());
        }
    });
}

/// Lo que ya se apartó no se olvida: sigue ocupando lugar hasta que la persona decida.
fn las_apartadas(ui: &mut Ui, v: &mut Pantallas, m: &Modelo, zona: Rect) -> Rect {
    let Some(texto) = textos::apartadas(m.copias()) else {
        return zona;
    };
    let ancho = 620.0_f32.min(zona.width());
    let fin = en(ui, zona.with_max_x(zona.left() + ancho), abajo(), |ui| {
        Aviso::nuevo(Tono::Nota, texto).mostrar(ui, |ui| {
            if ui.add(Boton::nuevo("Revisarlas").chico()).clicked() {
                v.aparte = Some(Aparte::Apartadas);
            }
        });
        ui.min_rect().bottom()
    });
    zona.with_min_y(fin + 26.0)
}

// ----------------------------------------------------------------- resultados

fn sin_mirar(ui: &mut Ui, r: &Resultado, zona: Rect) -> Rect {
    let Some(texto) = textos::copias_sin_mirar(r) else {
        return zona;
    };
    en(ui, zona, abajo(), |ui| {
        Aviso::nuevo(Tono::Nota, texto).mostrar(ui, |_| {});
        zona.with_min_y(ui.min_rect().bottom() + 10.0)
    })
}

/// Medidas de un grupo.
const AIRE: f32 = 18.0;
const FOTO: Vec2 = vec2(100.0, 74.0);
const TITULO: f32 = 28.0;
const COPIA: f32 = 32.0;

fn alto_de(g: &Repetido) -> f32 {
    FOTO.y.max(TITULO + COPIA * g.copias.len() as f32) + 2.0 * AIRE + 1.0
}

fn grupos(ui: &mut Ui, v: &mut Pantallas, m: &Modelo, r: &Resultado, zona: Rect, luego: &Luego) {
    let grupos = &r.hallazgos.grupos;
    let mut desde = Vec::with_capacity(grupos.len() + 1);
    let mut total = 0.0;
    for g in grupos {
        desde.push(total);
        total += alto_de(g);
    }
    let hoy = v.ahora.date();
    // La barra va en el margen de la hoja.
    let zona = zona.with_max_x(zona.right() + 24.0);
    en(ui, zona, abajo(), |ui| {
        ScrollArea::vertical()
            .id_salt("repetidos")
            .auto_shrink(false)
            .show_viewport(ui, |ui, visto| {
                let ancho = (ui.available_width() - 24.0).min(FILA_LARGA);
                ui.set_height(total + 20.0);
                let origen = ui.min_rect().min;
                let primero = desde.partition_point(|d| *d <= visto.top()).max(1) - 1;
                for i in primero..grupos.len() {
                    if desde[i] > visto.bottom() {
                        break;
                    }
                    let tamano = vec2(ancho, alto_de(&grupos[i]));
                    let rect = Rect::from_min_size(origen + vec2(0.0, desde[i]), tamano);
                    ui.push_id(i, |ui| un_grupo(ui, v, m, r, i, rect, hoy, luego));
                }
            });
    });
}

#[allow(clippy::too_many_arguments)]
fn un_grupo(
    ui: &mut Ui,
    v: &mut Pantallas,
    m: &Modelo,
    r: &Resultado,
    i: usize,
    rect: Rect,
    hoy: NaiveDate,
    luego: &Luego,
) {
    let g = &r.hallazgos.grupos[i];
    let (queda, apartar) = (r.se_queda[i], r.apartar[i]);
    let Some(elegida) = g.copias.get(queda) else {
        return;
    };
    let dentro = rect.shrink2(vec2(0.0, AIRE));
    let foto = Rect::from_min_size(dentro.min, FOTO);
    let miniatura = v
        .miniaturas
        .de(ui, &elegida.ruta, elegida.huella, g.categoria, FOTO.x);
    en(ui, foto, abajo(), |ui| {
        miniatura.mostrar(ui, FOTO);
    });
    // Los nombres empiezan todos a la misma altura, haya foto o cuadro.
    let texto = dentro.with_min_x(foto.right() + 18.0);
    en(ui, texto, abajo(), |ui| {
        extremos(
            ui,
            TITULO,
            |ui| {
                ui.add(Nombre::nuevo(nombre_de(&elegida.ruta)).letra(Letra::Seccion));
            },
            |ui| {
                opciones(ui, i, elegida.ruta.clone(), apartar, luego);
                ui.add_space(6.0);
                // El que se queda también cuenta: decir «copias» no daría lo mismo que el título.
                let cuantos = plural(g.copias.len(), "igual", "iguales");
                ui.add(Texto::nuevo(format!("{cuantos} de {}", tamano(g.tamano))).suave());
            },
        );
        let mut opciones = Vec::with_capacity(g.copias.len());
        for (k, c) in g.copias.iter().enumerate() {
            extremos(
                ui,
                COPIA,
                |ui| {
                    let donde = m.ruta_legible(&c.ruta);
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let opcion = Opcion::nueva(k == queda, format!("Dejar {donde} en su lugar"));
                    let opcion = ui.add_enabled(apartar, opcion.con_tab(k == queda));
                    opciones.push(opcion.id);
                    let clic = opcion.clicked();
                    let camino = Nombre::nuevo(&donde).letra(Letra::Cuerpo);
                    let camino = if k == queda || !apartar {
                        camino
                    } else {
                        camino.suave()
                    };
                    // Con el teclado se elige en el redondel: el nombre no recibe el foco.
                    let texto = ui.add(camino).interact(eframe::egui::Sense::CLICK);
                    if apartar && (clic || texto.clicked()) {
                        luego.hacer(move |m| m.copias_mut().elegir(i, k));
                    }
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let ver = BotonIcono::nuevo(
                        Icono::MostrarEnCarpeta,
                        format!("Mostrar {} en su carpeta", nombre_de(&c.ruta)),
                    );
                    if ui.add(ver.chico().suave()).clicked() {
                        let ruta = c.ruta.clone();
                        luego.hacer(move |m| m.mostrar_en_carpeta(&ruta));
                    }
                    let fecha = fecha_de_archivo(c.huella.mtime_ms).map(|f| dia(f, hoy));
                    super::lugar::columna(ui, 150.0, |ui| {
                        ui.add(chica(fecha.unwrap_or_default()));
                    });
                    super::lugar::columna(ui, 80.0, |ui| {
                        let que = match (apartar, k == queda) {
                            (false, _) | (_, true) => "Se queda",
                            _ => "Se aparta",
                        };
                        ui.add(Texto::nuevo(que).letra(Letra::ChicaMedia));
                    });
                },
            );
        }
        let pasos = Pasos {
            fila: 1,
            costado: 0,
            pagina: 1,
        };
        if let Some(k) = flechas(ui, opciones[queda], queda, opciones.len(), pasos) {
            ui.memory_mut(|m| m.request_focus(opciones[k]));
            luego.hacer(move |m| m.copias_mut().elegir(i, k));
        }
    });
    let fin = rect.with_min_y(rect.bottom() - 1.0);
    en(ui, fin, abajo(), linea);
}

fn opciones(ui: &mut Ui, i: usize, ruta: PathBuf, apartar: bool, luego: &Luego) {
    let mas = ui.add(
        BotonIcono::nuevo(
            Icono::Opciones,
            format!("Más opciones para {}", nombre_de(&ruta)),
        )
        .chico()
        .suave(),
    );
    menu(&mas, |ui| {
        if ui
            .add(ItemMenu::nuevo("Abrir").icono(Icono::Abrir))
            .clicked()
        {
            luego.hacer(move |m| m.abrir_afuera(&ruta));
        }
        ItemMenu::separador(ui);
        let (texto, icono) = if apartar {
            ("Dejar todas donde están", Icono::Candado)
        } else {
            ("Apartar las que sobran", Icono::Copias)
        };
        if ui.add(ItemMenu::nuevo(texto).icono(icono)).clicked() {
            luego.hacer(move |m| m.copias_mut().apartar(i, !apartar));
        }
    });
}

fn al_pie(ui: &mut Ui, m: &Modelo, r: &Resultado, zona: Rect, luego: &Luego) {
    if r.hallazgos.grupos.is_empty() {
        return pie(ui, zona, "", |ui| {
            if ui
                .add(BotonPrincipal::nuevo("Buscar en otras carpetas"))
                .clicked()
            {
                luego.hacer(|m| m.copias_mut().volver());
            }
        });
    }
    let frase = if m.operacion().is_some() {
        "Espero a que termine lo que se está moviendo."
    } else {
        "Las demás van a la carpeta «Copias para revisar». No se borra nada."
    };
    pie(ui, zona, frase, |ui| {
        let se_puede = r.cuenta().0 > 0 && m.operacion().is_none();
        let apartar = BotonPrincipal::nuevo(textos::boton_apartar(r));
        if ui.add_enabled(se_puede, apartar).clicked() {
            luego.hacer(|m| m.apartar_copias());
        }
    });
}

// ----------------------------------------------------------------- ya está

#[allow(clippy::too_many_arguments)]
fn hecho(
    ui: &mut Ui,
    v: &mut Pantallas,
    m: &Modelo,
    h: &Hecho,
    zona: Rect,
    al_pie: Rect,
    luego: &Luego,
) {
    if !h.problemas.is_empty() {
        en(
            ui,
            zona.with_max_x(zona.left() + 620.0_f32.min(zona.width())),
            abajo(),
            |ui| {
                for p in h.problemas.iter().take(3) {
                    let mut aviso = Aviso::nuevo(Tono::Mal, p.clase.contar(p.archivos.len()));
                    if let Some(que) = p.clase.que_hacer() {
                        aviso = aviso.detalle(que);
                    }
                    aviso.mostrar(ui, |_| {});
                    ui.add_space(10.0);
                }
                ui.add_space(4.0);
                if ui
                    .add(Boton::nuevo(textos::ver_cuales(h.fallidos())))
                    .clicked()
                {
                    v.aparte = Some(Aparte::problemas(h));
                }
            },
        );
    }
    let frase = if h.ids.is_empty() {
        ""
    } else {
        textos::SE_PUEDE_DESHACER
    };
    pie(ui, al_pie, frase, |ui| {
        if h.total() > 0 {
            if m.hay_papelera() && !m.copias().apartadas.is_empty() {
                let mandar = BotonPrincipal::nuevo("Mandar a la Papelera");
                if ui.add_enabled(m.operacion().is_none(), mandar).clicked() {
                    v.aparte = Some(Aparte::Apartadas);
                }
            }
            if ui.add(Boton::nuevo("Abrir las copias")).clicked() {
                let raices = m.copias().elegidas();
                luego.hacer(move |m| {
                    let donde = raices.into_iter().map(|r| r.join(COPIAS));
                    for r in donde.filter(|r| r.is_dir()) {
                        m.abrir_afuera(&r);
                    }
                });
            }
        }
        if ui.add(Boton::nuevo("Buscar de nuevo")).clicked() {
            luego.hacer(|m| m.copias_mut().volver());
        }
    });
}
