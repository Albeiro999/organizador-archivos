//! Archivos repetidos: dónde buscar, cuál se queda y apartar los demás.

use std::path::PathBuf;

use chrono::NaiveDate;
use eframe::egui::{vec2, Align, Id, Layout, Rect, ScrollArea, Sense, Ui, Vec2, Widget};
use organizador_core::categorias::COPIAS;
use organizador_core::textos::plural;

use super::aparte::Aparte;
use super::carteles::barra;
use super::lugar::{
    abajo, cabecera, chica, columna, en, extremos, linea, marco, margen, pie, FILA_LARGA,
};
use super::{Luego, Pantallas, Para};
use crate::formato::{dia, fecha_de_archivo, tamano};
use crate::modelo::copias::{Etapa, Resultado};
use crate::modelo::hecho::Hecho;
use crate::modelo::operacion::Que;
use crate::modelo::Modelo;
use crate::textos;
use crate::ui::{
    flechas, llevar, menu, Aviso, Boton, BotonIcono, BotonPrincipal, Casilla, Icono, ItemMenu,
    Letra, Nombre, Opcion, Pasos, Texto, Tono,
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
        Etapa::Lista(_) => buscar_de_nuevo(ui, luego),
        Etapa::Hecho(h) if h.total() > 0 => {
            buscar_de_nuevo(ui, luego);
            if h.ids.is_empty() {
                return;
            }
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

fn buscar_de_nuevo(ui: &mut Ui, luego: &Luego) {
    if ui.add(Boton::nuevo("Buscar de nuevo")).clicked() {
        luego.hacer(|m| m.copias_mut().volver());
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
                            columna(ui, 150.0, |ui| {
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
const TITULO: f32 = 28.0;
/// Una copia, y en ella el renglón de la carpeta.
const COPIA: f32 = 32.0;
const CARPETA: f32 = 20.0;
/// Lo que se agrega por cada renglón de aclaración.
const RENGLON: f32 = 18.0;
/// Los datos que van en columnas al costado.
const ESTADO: f32 = 80.0;
const FECHA: f32 = 160.0;

/// Cómo se reparte un grupo según el ancho que hay.
#[derive(Clone, Copy)]
struct Reparto {
    foto: Vec2,
    /// Entra todo en un renglón. Si no, la carpeta ocupa lo que haya y el resto va abajo.
    ancho: bool,
}

impl Reparto {
    fn para(ancho: f32) -> Reparto {
        let foto = if ancho < 460.0 {
            vec2(64.0, 48.0)
        } else {
            vec2(100.0, 74.0)
        };
        Reparto {
            foto,
            ancho: ancho >= 740.0,
        }
    }

    fn titulo(self) -> f32 {
        TITULO + if self.ancho { 0.0 } else { RENGLON + 6.0 }
    }

    /// Cuánto mide el grupo número `i`.
    fn alto(self, r: &Resultado, i: usize) -> f32 {
        let copias = 0..r.hallazgos.grupos[i].copias.len();
        let copias: f32 = copias.map(|k| self.alto_de_copia(r, i, k)).sum();
        self.foto.y.max(self.titulo() + copias) + 2.0 * AIRE + 1.0
    }

    fn alto_de_copia(self, r: &Resultado, i: usize, k: usize) -> f32 {
        COPIA + RENGLON * self.aclaraciones(r, i, k).count() as f32
    }

    /// Qué renglones van debajo de la carpeta de una copia.
    fn aclaraciones(self, r: &Resultado, i: usize, k: usize) -> impl Iterator<Item = Aclaracion> {
        let copias = &r.hallazgos.grupos[i].copias;
        let queda = r.se_queda[i];
        // El que encabeza el grupo ya dice el nombre del que se queda.
        let otro_nombre = nombre_de(&copias[k].ruta) != nombre_de(&copias[queda].ruta);
        let datos = otro_nombre || !self.ancho;
        let por_que = if r.apartar[i] {
            k == queda
        } else {
            !self.ancho
        };
        let datos = datos.then_some(Aclaracion::Datos { otro_nombre });
        datos
            .into_iter()
            .chain(por_que.then_some(Aclaracion::PorQue))
    }
}

/// Un renglón debajo de la carpeta de una copia.
enum Aclaracion {
    /// El nombre, si es distinto del que encabeza, y la fecha si no tiene su columna.
    Datos { otro_nombre: bool },
    /// Que se queda, y por qué.
    PorQue,
}

fn grupos(ui: &mut Ui, v: &mut Pantallas, m: &Modelo, r: &Resultado, zona: Rect, luego: &Luego) {
    let hoy = v.ahora.date();
    // La barra va en el margen de la hoja.
    let zona = zona.with_max_x(zona.right() + 24.0);
    en(ui, zona, abajo(), |ui| {
        let ancho = (ui.available_width() - 24.0).min(FILA_LARGA);
        let reparto = Reparto::para(ancho);
        let cuantos = r.hallazgos.grupos.len();
        let mut desde = Vec::with_capacity(cuantos + 1);
        let mut total = 0.0;
        for i in 0..cuantos {
            desde.push(total);
            total += reparto.alto(r, i);
        }
        desde.push(total);
        ScrollArea::vertical()
            .id_salt("repetidos")
            .auto_shrink(false)
            .show_viewport(ui, |ui, visto| {
                ui.set_height(total + 20.0);
                let origen = ui.min_rect().min;
                let primero = desde.partition_point(|d| *d <= visto.top()).max(1) - 1;
                for i in primero..cuantos {
                    if desde[i] > visto.bottom() {
                        break;
                    }
                    let tamano = vec2(ancho, desde[i + 1] - desde[i]);
                    let rect = Rect::from_min_size(origen + vec2(0.0, desde[i]), tamano);
                    ui.push_id(i, |ui| un_grupo(ui, v, m, r, i, rect, reparto, hoy, luego));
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
    reparto: Reparto,
    hoy: NaiveDate,
    luego: &Luego,
) {
    let g = &r.hallazgos.grupos[i];
    let (queda, apartar) = (r.se_queda[i], r.apartar[i]);
    let Some(elegida) = g.copias.get(queda) else {
        return;
    };
    let dentro = rect.shrink2(vec2(0.0, AIRE));
    let foto = Rect::from_min_size(dentro.min, reparto.foto);
    let miniatura = v
        .miniaturas
        .de(ui, &elegida.ruta, elegida.huella, g.categoria, foto.width());
    en(ui, foto, abajo(), |ui| {
        miniatura.mostrar(ui, reparto.foto);
    });
    // Los nombres empiezan todos a la misma altura, haya foto o cuadro.
    let texto = dentro.with_min_x(foto.right() + 18.0);
    en(ui, texto, abajo(), |ui| {
        // El que se queda también cuenta: decir «copias» no daría lo mismo que el título.
        let cuantos = plural(g.copias.len(), "igual", "iguales");
        let cuantos = format!("{cuantos} de {}", tamano(g.tamano));
        extremos(
            ui,
            TITULO,
            |ui| {
                ui.add(Nombre::nuevo(nombre_de(&elegida.ruta)).letra(Letra::Seccion));
            },
            |ui| {
                opciones(ui, i, elegida.ruta.clone(), apartar, luego);
                if reparto.ancho {
                    ui.add_space(6.0);
                    ui.add(Texto::nuevo(cuantos.as_str()).suave());
                }
            },
        );
        if !reparto.ancho {
            renglon(ui, RENGLON, chica(cuantos));
            ui.add_space(6.0);
        }
        let mut opciones = Vec::with_capacity(g.copias.len());
        for k in 0..g.copias.len() {
            opciones.push(una_copia(ui, m, r, (i, k), reparto, hoy, luego));
        }
        let pasos = Pasos {
            fila: 1,
            costado: 0,
            pagina: 1,
        };
        if let Some(k) = flechas(ui, opciones[queda], queda, opciones.len(), pasos) {
            llevar(ui, opciones[k]);
            luego.hacer(move |m| m.copias_mut().elegir(i, k));
        }
    });
    let fin = rect.with_min_y(rect.bottom() - 1.0);
    en(ui, fin, abajo(), linea);
}

/// Una de las iguales: en qué carpeta está, que es lo que la distingue, y si se queda. Devuelve
/// el redondel con el que se elige.
fn una_copia(
    ui: &mut Ui,
    m: &Modelo,
    r: &Resultado,
    (i, k): (usize, usize),
    reparto: Reparto,
    hoy: NaiveDate,
    luego: &Luego,
) -> Id {
    let g = &r.hallazgos.grupos[i];
    let c = &g.copias[k];
    let (queda, apartar) = (k == r.se_queda[i], r.apartar[i]);
    let fecha = fecha_de_archivo(c.huella.mtime_ms).map(|f| dia(f, hoy));
    let fecha = fecha.unwrap_or_default();
    let alto = reparto.alto_de_copia(r, i, k);
    let (fila, _) = ui.allocate_exact_size(vec2(ui.available_width(), alto), Sense::hover());

    let al_medio = Layout::left_to_right(Align::Center);
    let opcion = en(ui, fila, al_medio, |ui| {
        let dicho = format!("Dejar {} en su lugar", m.ruta_legible(&c.ruta));
        let opcion = Opcion::nueva(queda, dicho).con_tab(queda);
        ui.add_enabled(apartar, opcion)
    });
    let hasta = en(ui, fila, Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let ver = BotonIcono::nuevo(
            Icono::MostrarEnCarpeta,
            format!("Mostrar {} en su carpeta", nombre_de(&c.ruta)),
        );
        if ui.add(ver.chico().suave()).clicked() {
            let ruta = c.ruta.clone();
            luego.hacer(move |m| m.mostrar_en_carpeta(&ruta));
        }
        if reparto.ancho {
            columna(ui, FECHA, |ui| {
                ui.add(chica(fecha.as_str()));
            });
            columna(ui, ESTADO, |ui| {
                let que = if queda || !apartar {
                    Texto::nuevo("Se queda")
                } else {
                    Texto::nuevo("Se aparta").suave()
                };
                ui.add(que.letra(Letra::ChicaMedia));
            });
        }
        ui.min_rect().left()
    });

    let texto = fila
        .with_min_x(opcion.rect.right() + 12.0)
        .with_max_x(hasta - 12.0);
    let texto = texto.shrink2(vec2(0.0, (COPIA - CARPETA) / 2.0));
    // Con el teclado se elige en el redondel: el texto no recibe el foco.
    let clic = ui.interact(texto, opcion.id.with("texto"), Sense::CLICK);
    if apartar && (opcion.clicked() || clic.clicked()) {
        luego.hacer(move |m| m.copias_mut().elegir(i, k));
    }
    en(ui, texto, abajo(), |ui| {
        let carpeta = m.ruta_legible(c.ruta.parent().unwrap_or(&c.ruta));
        let letra = if queda && apartar {
            Letra::Fuerte
        } else {
            Letra::Cuerpo
        };
        renglon(ui, CARPETA, Nombre::nuevo(&carpeta).letra(letra));
        for a in reparto.aclaraciones(r, i, k) {
            let mut sigue = String::new();
            let dice = match a {
                Aclaracion::Datos { otro_nombre } => {
                    let fecha = if reparto.ancho { "" } else { &fecha };
                    if otro_nombre && !fecha.is_empty() {
                        sigue = format!(", {fecha}");
                    }
                    let que = if otro_nombre {
                        nombre_de(&c.ruta)
                    } else {
                        fecha
                    };
                    que.to_owned()
                }
                Aclaracion::PorQue => {
                    let dice = textos::se_queda(r, i, reparto.ancho);
                    // Con poco lugar alcanza con el motivo: cuál se queda ya lo muestra el redondel.
                    if Nombre::nuevo(&dice).letra(Letra::Chica).entra(ui) {
                        dice
                    } else {
                        textos::se_queda(r, i, true)
                    }
                }
            };
            renglon(
                ui,
                RENGLON,
                Nombre::nuevo(&dice)
                    .seguido_de(&sigue)
                    .letra(Letra::Chica)
                    .suave(),
            );
        }
    });
    opcion.id
}

/// Algo en un renglón de ese alto: la lista se mide antes de dibujarla.
fn renglon(ui: &mut Ui, alto: f32, que: impl Widget) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), alto), Sense::hover());
    en(ui, rect, Layout::left_to_right(Align::Center), |ui| {
        ui.add(que);
    });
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
        "Las demás van a «Copias para revisar». No se borra nada."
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
        } else {
            buscar_de_nuevo(ui, luego);
        }
    });
}
