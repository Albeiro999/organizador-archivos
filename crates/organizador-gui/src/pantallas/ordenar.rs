//! Una carpeta: qué tiene, cómo quedaría y ordenarla.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use chrono::NaiveDate;
use eframe::egui::accesskit::Role;
use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{
    pos2, vec2, Align, Id, Layout, Rect, ScrollArea, Sense, Stroke, Ui, UiBuilder, Vec2,
};
use organizador_core::categorias::{categoria_de, CARPETAS};
use organizador_core::nucleo::{Modo, Movimiento, Omitido, Reacomodar};
use organizador_core::protegidos::Motivo;
use organizador_core::textos::{archivos_y_carpetas, miles, plural};

use super::aparte::Aparte;
use super::lugar::{abajo, cabecera, chica, en, extremos, marco, pie, ANGOSTA};
use super::{inicio, resultado, Luego, Pantallas};
use crate::formato::{dia, fecha_de_archivo, tamano};
use crate::modelo::operacion::Operacion;
use crate::modelo::pestana::{Estado, Pestana, Ver};
use crate::modelo::{Modelo, Seccion};
use crate::textos;
use crate::ui::{
    self, flechas, traer, Aviso, Boton, BotonIcono, BotonPrincipal, Buscador, Casilla, Desplegable,
    Enlace, FilaArchivo, FilaCarpeta, Grupo, Icono, ItemMenu, Letra, Marca, Miniatura, Mosaico,
    Pasos, RespuestaFila, Segmentos, Tema, Texto, Tono,
};
use crate::vista::{
    categoria, de_subcarpeta, nombre, nombre_de, Quietos, Renglon, Vista, SE_QUEDAN,
};

/// Lo que ocupa el botón de volver antes del título de una lista.
const AIRE_DE_VOLVER: f32 = 38.0;
/// Desde acá entran las dos columnas.
const DOS_COLUMNAS: f32 = 720.0;

/// Ancho de la columna de las carpetas. Es el mismo antes, durante y después de ordenar: los
/// cuadraditos terminan justo donde se los vio llegar.
pub(super) fn ancho_de_carpetas(hoja: f32) -> f32 {
    (hoja * 0.5).clamp(360.0, 540.0)
}

/// Por dónde anda el teclado en una lista larga. Se entra con Tab y adentro se va con las flechas.
#[derive(Debug, Clone, Copy)]
struct Cursor {
    /// De qué lista es: en otra se empieza de nuevo.
    lista: Id,
    renglon: usize,
    /// En el botón de opciones y no en la casilla.
    en_opciones: bool,
    /// Todavía hay que llevarle el foco.
    falta: bool,
    /// Lo que tenía el foco en la lista la última vez que se dibujó.
    foco: Option<Id>,
}

/// Lo que esta pantalla recuerda mientras el programa está abierto.
#[derive(Default)]
pub(super) struct Memoria {
    /// El de cada carpeta abierta.
    mosaicos: HashMap<u64, Mosaico>,
    /// En qué pestaña se está mirando lo que se queda donde está.
    en_quietos: Option<u64>,
    /// En una ventana angosta, en qué pestaña se ve la lista en vez de las carpetas.
    en_lista: Option<u64>,
    /// Se está dibujando con el botón de volver antes del título.
    con_volver: bool,
    /// El renglón de la lista por el que anda el teclado.
    cursor: Option<Cursor>,
    /// La última pestaña que se mostró: al cambiar, la tira la trae a la vista.
    mostrada: Option<u64>,
    /// Las carpetas abiertas no entran en la tira.
    no_entran: bool,
    /// Todos los archivos en orden alfabético, para la vista «Ahora».
    sueltos: Option<(Arc<Vista>, Vec<Renglon>)>,
    /// Lo que se queda en su lugar, en renglones.
    quietos: Option<(Arc<Vista>, Vec<Quieto>)>,
}

impl Memoria {
    /// El mosaico de una carpeta. Si cambió lo que hay para mostrar, se arma de nuevo.
    pub(super) fn mosaico(&mut self, ui: &Ui, p: &Pestana, grupos: Vec<Grupo>) -> &mut Mosaico {
        mosaico(&mut self.mosaicos, ui, p, grupos)
    }

    /// Suelta lo de las carpetas que se cerraron.
    fn limpiar(&mut self, m: &Modelo) {
        if self.mosaicos.len() > m.pestanas().len() {
            self.mosaicos
                .retain(|id, _| m.pestanas().iter().any(|p| p.id == *id));
        }
    }

    fn sueltos(&mut self, v: &Arc<Vista>) -> &[Renglon] {
        if !self
            .sueltos
            .as_ref()
            .is_some_and(|(x, _)| Arc::ptr_eq(x, v))
        {
            self.sueltos = Some((v.clone(), v.sueltos()));
        }
        self.sueltos.as_ref().map_or(&[], |(_, r)| r)
    }

    fn quietos(&mut self, v: &Arc<Vista>) -> &[Quieto] {
        if !self
            .quietos
            .as_ref()
            .is_some_and(|(x, _)| Arc::ptr_eq(x, v))
        {
            self.quietos = Some((v.clone(), renglones_quietos(&v.quietos)));
        }
        self.quietos.as_ref().map_or(&[], |(_, r)| r)
    }
}

fn mosaico<'a>(
    mosaicos: &'a mut HashMap<u64, Mosaico>,
    ui: &Ui,
    p: &Pestana,
    grupos: Vec<Grupo>,
) -> &'a mut Mosaico {
    let semilla = p.ruta.to_string_lossy();
    let nuevo = !mosaicos.contains_key(&p.id);
    let m = mosaicos
        .entry(p.id)
        .or_insert_with(|| Mosaico::nuevo(&semilla, Vec::new()));
    if m.grupos() != grupos.as_slice() {
        *m = Mosaico::nuevo(&semilla, grupos);
        if nuevo && p.hecho.is_none() {
            // La primera vez se ve cómo está y enseguida se acomoda.
            m.vista(ui, false);
        }
    }
    m
}

pub(super) fn mostrar(ui: &mut Ui, v: &mut Pantallas, m: &Modelo, ventana: Rect, luego: &Luego) {
    v.ordenar.limpiar(m);
    let con_tira = !m.pestanas().is_empty();
    let lugar = marco(ui, ventana, con_tira, m.pestana().is_some());
    if con_tira {
        tira(ui, v, m, lugar.tira, luego);
    }
    let Some(p) = m.pestana() else {
        return inicio::mostrar(ui, v, m, lugar.hoja, luego);
    };
    if p.hecho.is_some() {
        return resultado::mostrar(ui, v, m, p, &lugar, luego);
    }
    let suya = m.operacion().filter(|o| o.es_de(p.id));
    let advertencia = p.advertencia();
    let mut titulo = match (suya, advertencia) {
        (Some(o), _) => textos::operacion(o, m.ahora()),
        (None, Some(a)) => textos::advertencia(a),
        // Si es rápido, ni se nombra.
        _ if p.vista().is_none() && p.estado == Estado::Analizando && !p.tarda(m.ahora()) => {
            textos::Titulo::default()
        }
        _ => textos::carpeta(p),
    };
    // En una ventana baja con la letra grande, lo que importa es que se vean las carpetas.
    let en_lista = v.ordenar.en_lista == Some(p.id)
        && lugar.hoja.width() < DOS_COLUMNAS
        && p.ver == Ver::Ordenada;
    let baja = lugar.hoja.height() < if en_lista { 400.0 } else { 300.0 };
    let vista = p.vista().filter(|_| p.estado == Estado::Lista);
    let hay = vista.is_some_and(|x| !x.is_empty()) && advertencia.is_none();

    let zona = Rect::from_min_max(
        lugar.hoja.min + vec2(26.0, if baja { 14.0 } else { 22.0 }),
        lugar.hoja.max - vec2(26.0, 0.0),
    );
    if baja && hay && suya.is_none() {
        titulo.bajada.clear();
    }
    // Mirando una lista, cómo ordenar se elige al volver: acá taparía todos los archivos.
    let sin_opciones = en_lista && lugar.hoja.height() < 300.0;
    let fin = cabecera(ui, zona, &titulo, |ui| {
        if hay && suya.is_none() && !sin_opciones {
            como_ordenar(ui, v, p, luego);
            let mut ver = p.ver;
            let opciones = [(Ver::Ahora, "Ahora"), (Ver::Ordenada, "Ordenada")];
            ui.add(Segmentos::nuevo("Qué se muestra", &mut ver, &opciones));
            if ver != p.ver {
                luego.hacer(move |m| m.pestana_mut().into_iter().for_each(|p| p.ver = ver));
            }
        }
    });
    let cuerpo = if baja {
        lugar.hoja.with_min_y(fin + 10.0)
    } else {
        let desde = (fin + 20.0).max(lugar.hoja.top() + 98.0);
        lugar.hoja.with_min_y(desde)
    };
    match vista {
        Some(x) if hay => {
            // En la ventana más chica con la letra grande, un aviso taparía los archivos. Lo mismo se
            // puede hacer desde los ajustes y las opciones de la carpeta.
            let cuerpo = if lugar.hoja.height() < 300.0 {
                cuerpo
            } else {
                avisos(ui, p, cuerpo, luego)
            };
            columnas(ui, v, m, p, x, suya, cuerpo, luego);
        }
        Some(_) if advertencia.is_none() => resultado::en_orden(ui, v, m, p, cuerpo, luego),
        _ => {}
    }
    pie_de_carpeta(ui, v, m, p, suya, lugar.pie, luego);
}

// ------------------------------------------------------------------- pestañas

fn tira(ui: &mut Ui, v: &mut Pantallas, m: &Modelo, zona: Rect, luego: &Luego) {
    const ENTRE: f32 = 4.0;
    let t = Tema::de(ui);
    let agregar = || ui::Pestana::agregar("Agregar carpeta");
    // Si no entran todas, agregar otra queda fijo a la derecha: al final de la tira no se vería.
    let fijo = v.ordenar.no_entran && m.actual().is_some();
    let mut carpetas = zona;
    if fijo {
        carpetas.max.x -= agregar().chico().ancho(ui) + ENTRE;
    }
    en(ui, carpetas, Layout::left_to_right(Align::Max), |ui| {
        // La rueda del mouse también mueve la tira, que solo va de costado.
        ui.style_mut().always_scroll_the_only_direction = true;
        ScrollArea::horizontal()
            .id_salt("carpetas abiertas")
            .auto_shrink(false)
            .scroll_bar_visibility(
                eframe::egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden,
            )
            .show(ui, |ui| {
                ui::conjunto(ui, carpetas, Role::TabList, "Carpetas abiertas");
                ui.spacing_mut().item_spacing.x = ENTRE;
                let mut ocupan = agregar().ancho(ui);
                for (i, p) in m.pestanas().iter().enumerate() {
                    let elegida = m.actual() == Some(i);
                    let r = una_pestana(p, elegida, t).mostrar(ui);
                    ocupan += r.respuesta.rect.width() + ENTRE;
                    if elegida && v.ordenar.mostrada != Some(p.id) {
                        v.ordenar.mostrada = Some(p.id);
                        r.respuesta.scroll_to_me(None);
                    }
                    if r.cerrar {
                        luego.hacer(move |m| m.cerrar_pestana(i));
                    } else if r.clicked() {
                        luego.hacer(move |m| m.mostrar(Some(i)));
                    }
                    r.respuesta.on_hover_text(p.ruta.display().to_string());
                }
                let no_entran = ocupan > zona.width();
                if v.ordenar.no_entran != no_entran {
                    v.ordenar.no_entran = no_entran;
                    ui.ctx()
                        .request_discard("cambió cuántas carpetas entran en la tira");
                }
                if m.actual().is_none() {
                    let r = ui::Pestana::nueva("Agregar carpeta", true).mostrar(ui);
                    if v.ordenar.mostrada.take().is_some() {
                        r.respuesta.scroll_to_me(None);
                    }
                } else if !fijo && ui.add(agregar()).clicked() {
                    luego.hacer(|m| m.mostrar(None));
                }
            });
    });
    if fijo {
        let resto = zona.with_min_x(carpetas.right() + ENTRE);
        en(ui, resto, Layout::left_to_right(Align::Max), |ui| {
            if ui.add(agregar().chico()).clicked() {
                luego.hacer(|m| m.mostrar(None));
            }
        });
    }
}

fn una_pestana<'a>(p: &'a Pestana, elegida: bool, t: &Tema) -> ui::Pestana<'a> {
    let x = ui::Pestana::nueva(p.nombre.as_str(), elegida).cerrable();
    if let Some(h) = &p.hecho {
        return if h.completo() {
            x.icono(Icono::Tilde, t.ok)
        } else {
            x.icono(Icono::Alerta, t.mal)
        };
    }
    match (&p.estado, p.vista()) {
        (Estado::Rechazada(_) | Estado::NoDisponible, _) => x.icono(Icono::Alerta, t.mal),
        (_, Some(v)) if !v.is_empty() => x.cantidad(miles(v.len())),
        _ => x,
    }
}

// ------------------------------------------------------------------- opciones

/// Los tres criterios y lo demás que se puede elegir para esta carpeta.
fn como_ordenar(ui: &mut Ui, v: &mut Pantallas, p: &Pestana, luego: &Luego) {
    // En la carpeta de un tipo, lo de ese tipo no va a otra igual adentro.
    let de_tipo = p.vista().is_some_and(|x| x.plan.de_tipo.is_some());
    let (por_tipo, por_tipo_y_anio) = if de_tipo {
        (
            "Lo de otro tipo, a su carpeta",
            "2026, y lo de otro tipo a su carpeta",
        )
    } else {
        (
            "Imágenes, Documentos, Música…",
            "Imágenes, y adentro cada año",
        )
    };
    let modos = [
        (Modo::Tipo, "Por tipo", por_tipo),
        (Modo::Fecha, "Por fecha", "2026, y adentro cada mes"),
        (Modo::TipoFecha, "Por tipo y año", por_tipo_y_anio),
    ];
    let actual = p.preferencias.modo;
    let texto = modos.iter().find(|x| x.0 == actual).map_or("", |x| x.1);
    Desplegable::nuevo(texto)
        .nombre("Cómo ordenar")
        .mostrar(ui, |ui| {
            for (modo, texto, detalle) in modos {
                let item = ItemMenu::nuevo(texto).detalle(detalle);
                if ui.add(item.elegido(modo == actual)).clicked() {
                    luego.hacer(move |m| m.cambiar_preferencias(|p| p.modo = modo));
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(38.0); // a la altura de los textos de arriba
                let que_fecha = "Las fotos van por el día en que se sacaron.";
                ui.add(Texto::nuevo(que_fecha).letra(Letra::Detalle).suave());
                ui.add_space(12.0);
            });
            ui.add_space(4.0);
            ItemMenu::separador(ui);
            let mas = ItemMenu::nuevo("Más opciones para esta carpeta").icono(Icono::Ajustes);
            if ui.add(mas).clicked() {
                v.aparte = Some(Aparte::opciones(p));
                luego.hacer(|m| m.pedir_subcarpetas());
            }
        });
}

/// Lo que se pregunta o se ofrece sin interrumpir. Devuelve lo que queda para lo demás.
fn avisos(ui: &mut Ui, p: &Pestana, cuerpo: Rect, luego: &Luego) -> Rect {
    if p.sugerencia.is_none() && p.mejorables() == 0 {
        return cuerpo;
    }
    let zona = cuerpo.shrink2(vec2(26.0, 0.0));
    let mut usado = en(ui, zona, abajo(), |ui| {
        if let Some(s) = &p.sugerencia {
            let t = textos::sugerencia(s);
            let cerrado = Aviso::nuevo(Tono::Nota, t.titulo)
                .detalle(t.bajada)
                .cerrable()
                .mostrar(ui, |ui| {
                    if ui.add(Boton::nuevo("Siempre así").chico()).clicked() {
                        luego.hacer(|m| m.crear_regla());
                    }
                });
            if cerrado {
                luego.hacer(|m| {
                    m.pestana_mut()
                        .into_iter()
                        .for_each(|p| p.sugerencia = None)
                });
            }
        } else {
            let cerrado = Aviso::nuevo(Tono::Nota, textos::mejorables(p.mejorables()))
                .cerrable()
                .mostrar(ui, |ui| {
                    if ui.add(Boton::nuevo("Mandarlos ahí").chico()).clicked() {
                        luego.hacer(|m| m.reacomodar(Reacomodar::Otros));
                    }
                });
            if cerrado {
                luego.hacer(|m| {
                    m.pestana_mut()
                        .into_iter()
                        .for_each(Pestana::dejar_mejorables)
                });
            }
        }
        ui.min_rect()
    });
    usado.max.y += 12.0;
    cuerpo.with_min_y(usado.bottom())
}

// ------------------------------------------------------------------- columnas

#[allow(clippy::too_many_arguments)]
fn columnas(
    ui: &mut Ui,
    v: &mut Pantallas,
    m: &Modelo,
    p: &Pestana,
    x: &Arc<Vista>,
    suya: Option<&Operacion>,
    zona: Rect,
    luego: &Luego,
) {
    if zona.width() < DOS_COLUMNAS {
        // No entran las dos: la lista se abre en el lugar de las carpetas.
        if v.ordenar.en_lista == Some(p.id) && suya.is_none() {
            // Al lado del título: en un renglón propio se llevaba el lugar de un archivo.
            let dentro = zona.shrink2(vec2(20.0, 0.0));
            let boton = Rect::from_min_size(dentro.min - vec2(6.0, 0.0), vec2(36.0, 36.0));
            let volver = BotonIcono::nuevo(Icono::Izquierda, "Volver a las carpetas");
            if ui.place(boton, volver).clicked() {
                v.ordenar.en_lista = None;
            }
            v.ordenar.con_volver = true;
            derecha(ui, v, m, p, x, suya, dentro, luego);
            v.ordenar.con_volver = false;
        } else {
            carpetas(ui, v, p, x, suya, zona, false, luego);
        }
        return;
    }
    let medio = zona.left() + ancho_de_carpetas(zona.width());
    carpetas(ui, v, p, x, suya, zona.with_max_x(medio), true, luego);
    ui.painter().vline(
        medio + 0.5,
        zona.y_range(),
        Stroke::new(1.0, Tema::de(ui).linea),
    );
    let lista = Rect::from_min_max(
        pos2(medio + 21.0, zona.top() + 14.0),
        pos2(zona.right() - 18.0, zona.bottom()),
    );
    derecha(ui, v, m, p, x, suya, lista, luego);
}

/// Lo que se va a mover, por carpeta de destino.
fn grupos(p: &Pestana, x: &Vista) -> Vec<Grupo> {
    x.grupos
        .iter()
        .zip(&p.cuenta().por_grupo)
        .map(|(g, n)| {
            if *n == g.archivos.len() {
                Grupo::mezclado(g.nombre.as_str(), g.mezcla.iter().copied())
            } else {
                // Los que la persona sacó no se muestran: se quedan donde están.
                let mut mezcla: Vec<(&str, usize)> = Vec::new();
                for i in g.archivos.iter().filter(|i| p.incluido(**i)) {
                    let c = categoria(x.movimiento(*i));
                    match mezcla.iter_mut().find(|(otra, _)| *otra == c) {
                        Some((_, n)) => *n += 1,
                        None => mezcla.push((c, 1)),
                    }
                }
                Grupo::mezclado(g.nombre.as_str(), mezcla)
            }
        })
        .collect()
}

/// La columna de las carpetas, con el mosaico encima. `con_lista`: si al lado se ve lo que va a
/// la elegida; entonces se elige con las flechas.
#[allow(clippy::too_many_arguments)]
fn carpetas(
    ui: &mut Ui,
    v: &mut Pantallas,
    p: &Pestana,
    x: &Arc<Vista>,
    suya: Option<&Operacion>,
    zona: Rect,
    con_lista: bool,
    luego: &Luego,
) {
    let ordenada = p.ver == Ver::Ordenada || suya.is_some();
    let en_quietos = v.ordenar.en_quietos == Some(p.id);
    let buscando = !p.busqueda().trim().is_empty();
    let sin_mover = ui
        .ctx()
        .animate_bool(ui.scope_id().with("sin mover"), ordenada);
    let Memoria {
        mosaicos,
        en_quietos: quietos_de,
        en_lista,
        ..
    } = &mut v.ordenar;
    let mosaico = mosaico(mosaicos, ui, p, grupos(p, x));
    match suya {
        Some(o) => mosaico.progreso(ui, o.fraccion_de(p.id)),
        None => mosaico.vista(ui, ordenada),
    }
    let mut zonas = vec![Rect::NOTHING; x.grupos.len()];
    let mut elegida = None;
    // La última fila es la de los que se quedan, si hay.
    let actual = if en_quietos && !x.quietos.is_empty() {
        x.grupos.len()
    } else {
        p.grupo()
    };
    let mut filas = Vec::with_capacity(x.grupos.len() + 1);
    en(ui, zona, abajo(), |ui| {
        ui.shrink_clip_rect(zona);
        // La barra va en el margen, sin tapar los cuadraditos.
        let dentro = zona.shrink2(vec2(14.0, 0.0)).with_max_x(zona.right() - 2.0);
        en(ui, dentro, abajo(), |ui| {
            // Con todo desparramado no hay ninguna lista para recorrer.
            let barra = if ordenada {
                ScrollBarVisibility::VisibleWhenNeeded
            } else {
                ScrollBarVisibility::AlwaysHidden
            };
            ScrollArea::vertical()
                .id_salt(("carpetas", p.id))
                .scroll_bar_visibility(barra)
                .auto_shrink(false)
                .show(ui, |ui| {
                    if ordenada {
                        ui::conjunto(ui, dentro, Role::ListBox, "Carpetas");
                    }
                    ui.set_max_width(ui.available_width() - 12.0);
                    ui.add_space(6.0);
                    for (i, g) in x.grupos.iter().enumerate() {
                        let van = p.cuenta().por_grupo[i];
                        let aparece = match (van, suya) {
                            (_, Some(_)) => 1.0,
                            (0, _) => sin_mover,
                            _ => mosaico.llegada(ui, i),
                        };
                        let r = FilaCarpeta::nueva(&g.nombre, cuantos(x, i, van))
                            .elegida(i == p.grupo() && ordenada && !en_quietos && !buscando)
                            .aparece(aparece)
                            .con_tab(!con_lista || i == actual)
                            .mostrar(ui);
                        if r.fila.clicked() {
                            elegida = Some(i);
                        }
                        zonas[i] = r.zona;
                        filas.push(r.fila.id);
                        if ordenada && ui.rect_contains_pointer(r.zona) {
                            // Al lado del puntero: debajo de la fila taparía el nombre de la que sigue.
                            r.fila.on_hover_text_at_pointer(mosaico.leyenda());
                        }
                    }
                    if !x.quietos.is_empty() {
                        let r = FilaCarpeta::nueva(
                            SE_QUEDAN,
                            textos::quietos(&x.quietos)
                                .trim_end_matches('.')
                                .to_string(),
                        )
                        .icono(Icono::Candado)
                        .elegida(en_quietos && ordenada)
                        .aparece(if suya.is_some() { 1.0 } else { sin_mover })
                        .con_tab(!con_lista || actual == x.grupos.len())
                        .mostrar(ui);
                        if r.fila.clicked() {
                            elegida = Some(x.grupos.len());
                        }
                        filas.push(r.fila.id);
                    }
                    if ordenada && suya.is_none() && x.ya_estan() > 0 {
                        ui.horizontal(|ui| {
                            ui.multiply_opacity(sin_mover);
                            ui.add_space(54.0); // a la altura de los textos de las filas
                            let enlace = Enlace::nuevo("Ver cómo quedaría por fecha");
                            if ui.add(enlace.suave().letra(Letra::Detalle)).clicked() {
                                luego.hacer(|m| m.cambiar_preferencias(|p| p.modo = Modo::Fecha));
                            }
                        });
                    }
                    if let Some(id) = filas.get(actual).filter(|_| con_lista) {
                        let pasos = Pasos {
                            fila: 1,
                            costado: 0,
                            pagina: 8,
                        };
                        if let Some(n) = flechas(ui, *id, actual, filas.len(), pasos) {
                            elegida = Some(n);
                            ui::llevar(ui, filas[n]);
                        }
                    }
                    ui.add_space(12.0);
                });
        });
        let desorden = Rect::from_min_max(zona.min + vec2(20.0, 14.0), zona.max - vec2(20.0, 26.0));
        mosaico.pintar(ui, desorden, &zonas);
    });
    if let Some(i) = elegida {
        *en_lista = Some(p.id);
        if i == x.grupos.len() {
            *quietos_de = Some(p.id);
            return;
        }
        *quietos_de = None;
        luego.hacer(move |m| {
            if let Some(p) = m.pestana_mut() {
                p.elegir_grupo(i);
            }
        });
    }
}

/// `412 archivos`, `180 de 412 archivos`, `5 carpetas`.
fn cuantos(x: &Vista, grupo: usize, van: usize) -> String {
    let g = &x.grupos[grupo];
    let enteras = g.archivos.iter();
    let enteras = enteras.filter(|i| x.movimiento(**i).es_carpeta).count();
    let todos = archivos_y_carpetas(g.archivos.len() - enteras, enteras);
    match van {
        0 => "No se mueve ninguno".into(),
        n if n == g.archivos.len() => todos,
        n => format!("{} de {todos}", miles(n)),
    }
}

// --------------------------------------------------------------------- lista

#[allow(clippy::too_many_arguments)]
fn derecha(
    ui: &mut Ui,
    v: &mut Pantallas,
    m: &Modelo,
    p: &Pestana,
    x: &Arc<Vista>,
    suya: Option<&Operacion>,
    zona: Rect,
    luego: &Luego,
) {
    en(ui, zona, abajo(), |ui| {
        ui.shrink_clip_rect(zona.expand2(vec2(6.0, 0.0)));
        if suya.is_some() {
            ui.disable();
        }
        if v.ordenar.en_quietos == Some(p.id) && p.ver == Ver::Ordenada && !x.quietos.is_empty() {
            quietos(ui, v, p, x, luego);
        } else {
            archivos(ui, v, m, p, x, luego);
        }
    });
}

fn archivos(
    ui: &mut Ui,
    v: &mut Pantallas,
    m: &Modelo,
    p: &Pestana,
    x: &Arc<Vista>,
    luego: &Luego,
) {
    let buscando = !p.busqueda().trim().is_empty();
    let todos = p.ver == Ver::Ahora && !buscando;
    let grupo = p.grupo();
    let vacio = Vec::new();
    let sueltos;
    let renglones: &[Renglon] = if todos {
        sueltos = v.ordenar.sueltos(x).to_vec();
        &sueltos
    } else {
        p.renglones()
    };

    let hallados = || {
        let a = renglones.iter();
        a.filter(|r| !matches!(r, Renglon::Titulo(..))).count()
    };
    let (titulo, detalle) = match x.grupos.get(grupo) {
        _ if buscando => match hallados() {
            0 => ("No hay ninguno con ese nombre".to_string(), String::new()),
            n => (
                plural(n, "archivo encontrado", "archivos encontrados"),
                String::new(),
            ),
        },
        // Los que se quedan no están en la lista.
        _ if todos && !x.quietos.is_empty() => {
            ("Lo que se va a ordenar".to_string(), tamano(x.tamano))
        }
        _ if todos => ("Todo lo que está suelto".to_string(), tamano(x.tamano)),
        Some(g) => (g.nombre.clone(), tamano(g.tamano)),
        None => Default::default(),
    };
    let volver = v.ordenar.con_volver;
    extremos(
        ui,
        if volver { 36.0 } else { 26.0 },
        |ui| {
            if volver {
                ui.add_space(AIRE_DE_VOLVER);
            }
            ui.spacing_mut().item_spacing.x = 10.0;
            if !buscando {
                let (van, de) = if todos {
                    (p.cuenta().total(), x.len())
                } else {
                    let g = x.grupos.get(grupo).map_or(&vacio, |g| &g.archivos);
                    (
                        p.cuenta().por_grupo.get(grupo).copied().unwrap_or(0),
                        g.len(),
                    )
                };
                let marca = Marca::de(van, de);
                let que = if todos {
                    "Ordenar todos".to_string()
                } else {
                    format!("Ordenar todo lo de {titulo}")
                };
                if ui.add(Casilla::nueva(marca, que)).clicked() {
                    let incluir = marca != Marca::Si;
                    luego.hacer(move |m| {
                        let Some(p) = m.pestana_mut() else { return };
                        let cuales = if todos {
                            0..p.cuenta().por_grupo.len()
                        } else {
                            grupo..grupo + 1
                        };
                        cuales.for_each(|g| p.incluir_grupo(g, incluir));
                    });
                }
            }
            ui.add(Texto::subtitulo(titulo.as_str()).una_linea());
        },
        |ui| {
            ui.add(Texto::nuevo(detalle.as_str()).suave());
        },
    );
    ui.add_space(12.0);
    let mut texto = p.busqueda().to_string();
    let r = ui.add(Buscador::nuevo(&mut texto, "Buscar un archivo"));
    if std::mem::take(&mut v.ir_al_buscador) {
        r.request_focus();
    }
    let cambio = texto != p.busqueda();
    if cambio {
        luego.hacer(move |m| m.pestana_mut().into_iter().for_each(|p| p.buscar(&texto)));
    }
    ui.add_space(8.0);

    let cual = Id::unique(("lista", p.id, grupo, todos, buscando));
    let mut lista = ScrollArea::vertical().id_salt(cual).auto_shrink(false);
    if cambio {
        lista = lista.vertical_scroll_offset(0.0);
        v.ordenar.cursor = None;
    }
    lista.show_rows(ui, FilaArchivo::ALTO, renglones.len(), |ui, rango| {
        lista_de_archivos(ui, v, m, p, x, cual, renglones, rango, luego);
    });
}

/// Los renglones a la vista y, siempre, el del teclado: si dejara de dibujarse al desplazar la
/// lista, perdería el foco.
#[allow(clippy::too_many_arguments)]
fn lista_de_archivos(
    ui: &mut Ui,
    v: &mut Pantallas,
    m: &Modelo,
    p: &Pestana,
    x: &Vista,
    cual: Id,
    renglones: &[Renglon],
    rango: std::ops::Range<usize>,
    luego: &Luego,
) {
    let es_archivo = |n: usize| {
        matches!(
            renglones.get(n),
            Some(Renglon::Archivo(_) | Renglon::Quieto(_))
        )
    };
    let Some(primero) = (0..renglones.len()).find(|n| es_archivo(*n)) else {
        return;
    };
    let mut cursor = v
        .ordenar
        .cursor
        .filter(|c| c.lista == cual && es_archivo(c.renglon))
        .unwrap_or(Cursor {
            lista: cual,
            renglon: primero,
            en_opciones: false,
            falta: false,
            foco: v.ordenar.cursor.and_then(|c| c.foco),
        });
    let enfocado = ui.memory(|m| m.focused());
    let tenia = cursor.foco.take().filter(|id| enfocado == Some(*id));
    let mut sigue = false;
    let todo = ui.max_rect();
    let lugar = |n: usize| {
        let y = todo.top() + (n as f32 - rango.start as f32) * FilaArchivo::ALTO;
        Rect::from_x_y_ranges(todo.x_range(), y..=y + FilaArchivo::ALTO)
    };
    let hoy = v.ahora.date();
    let por_pagina = rango.len().saturating_sub(3).max(1);
    let en_el_teclado = cursor.renglon;
    let aparte = Some(en_el_teclado).filter(|n| !rango.contains(n));
    let mut ir_a = None;
    for n in rango.clone().chain(aparte) {
        let zona = lugar(n);
        let nuevo = UiBuilder::new().max_rect(zona).layout(abajo());
        let ultima = renglones.len() == n + 1 || !es_archivo(n + 1);
        let es_el_del_teclado = n == en_el_teclado;
        let r = match &renglones[n] {
            Renglon::Titulo(t, cuantos) => {
                en(ui, zona, abajo(), |ui| encabezado(ui, t, *cuantos));
                continue;
            }
            Renglon::Archivo(i) => un_archivo(
                &mut ui.new_child(nuevo.scope_id(cual.with(i))),
                v,
                m,
                p,
                x,
                *i,
                ultima,
                es_el_del_teclado,
                hoy,
                luego,
            ),
            Renglon::Quieto(i) => uno_quieto(
                &mut ui.new_child(nuevo.scope_id(cual.with(("quieto", i)))),
                m,
                p,
                &x.plan.omitidos[*i as usize],
                ultima,
                es_el_del_teclado,
                luego,
            ),
        };
        let tocado = r.fila.clicked() || r.casilla.as_ref().is_some_and(|c| c.clicked());
        if tocado {
            cursor.renglon = n;
        }
        if !es_el_del_teclado {
            continue;
        }
        // Los que se quedan no llevan casilla; si no hay nada que hacer con ellos, tampoco botón.
        let primero = r.casilla.or(r.accion);
        let a_opciones = cursor.en_opciones || primero.is_none();
        for (r, en_opciones) in [(primero, false), (r.opciones, true)] {
            let Some(r) = r else { continue };
            sigue |= tenia == Some(r.id);
            if cursor.falta && a_opciones == en_opciones {
                cursor.falta = false;
                r.request_focus();
            }
            if r.has_focus() {
                cursor.foco = Some(r.id);
                cursor.en_opciones = en_opciones;
                let pasos = Pasos {
                    fila: 1,
                    costado: 0,
                    pagina: por_pagina,
                };
                ir_a = ir_a.or(flechas(ui, r.id, n, renglones.len(), pasos));
            }
        }
    }
    if let Some(n) = ir_a {
        // Los encabezados se saltean en el sentido en que se iba.
        let destino = if n > en_el_teclado {
            (n..renglones.len()).find(|n| es_archivo(*n))
        } else {
            (0..=n).rev().find(|n| es_archivo(*n)).or(Some(primero))
        };
        if let Some(n) = destino {
            cursor.renglon = n;
            cursor.falta = true;
            ui.scroll_to_rect(lugar(n), None);
            ui.request_repaint();
        }
    } else if tenia.is_some() && !sigue {
        // Lo que tenía el foco ya no está, porque cambió la lista: lo sigue el que quedó ahí.
        cursor.falta = true;
        ui.request_repaint();
    }
    v.ordenar.cursor = Some(cursor);
}

/// El renglón que separa las subcarpetas o, al buscar, las carpetas.
fn encabezado(ui: &mut Ui, titulo: &str, cuantos: usize) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), FilaArchivo::ALTO),
        Sense::hover(),
    );
    let abajo = rect.with_min_y(rect.bottom() - 32.0);
    let titulo = if titulo.is_empty() { "Sueltos" } else { titulo };
    en(ui, abajo, Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(8.0);
        ui.add(chica(miles(cuantos)));
        ui.add_space(12.0);
        let resto = ui.available_rect_before_wrap();
        en(ui, resto, Layout::left_to_right(Align::Center), |ui| {
            ui.add(Texto::nuevo(titulo).letra(Letra::ChicaMedia).una_linea());
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn un_archivo(
    ui: &mut Ui,
    v: &mut Pantallas,
    m: &Modelo,
    p: &Pestana,
    x: &Vista,
    i: u32,
    ultima: bool,
    con_tab: bool,
    hoy: NaiveDate,
    luego: &Luego,
) -> RespuestaFila {
    let mov = x.movimiento(i);
    let incluido = p.incluido(i);
    let miniatura = if mov.es_carpeta {
        Miniatura::Categoria(categoria(mov))
    } else {
        let huella = mov.huella;
        v.miniaturas
            .de(ui, &mov.origen, huella, categoria(mov), 36.0)
    };
    let aparte = &mut v.aparte;
    let grupo = &x.grupos[x.grupo_de(i)].nombre;
    let mut detalle = detalle(x, mov, hoy);
    if !incluido && !p.busqueda().trim().is_empty() {
        detalle = format!("Se queda por esta vez, {detalle}");
    }
    let r = FilaArchivo::nueva(nombre(mov), detalle, miniatura)
        .marcada(incluido)
        .ultima(ultima)
        .con_tab(con_tab)
        .mostrar_con_menu(ui, |ui| menu(ui, aparte, p, i, mov, grupo, luego));
    if r.casilla.as_ref().is_some_and(|c| c.clicked()) || r.fila.clicked() {
        luego.hacer(move |m| {
            if let Some(p) = m.pestana_mut() {
                p.alternar(i);
            }
        });
    }
    if r.fila.double_clicked() {
        m.abrir_afuera(&mov.origen);
    }
    r
}

/// Uno que se encontró buscando y que se queda: por qué y, si es por algo que pidió la persona,
/// un botón para que se mueva.
fn uno_quieto(
    ui: &mut Ui,
    m: &Modelo,
    p: &Pestana,
    o: &Omitido,
    ultima: bool,
    con_tab: bool,
    luego: &Luego,
) -> RespuestaFila {
    let nombre = nombre_de(&o.ruta);
    let escrito = match o.motivo {
        Motivo::Excluido => p.no_mover_de(nombre),
        _ => Vec::new(),
    };
    let categoria = if o.es_carpeta {
        CARPETAS
    } else {
        categoria_de(nombre)
    };
    let detalle = textos::no_se_mueve(nombre, o.motivo, &escrito);
    let mut fila = FilaArchivo::nueva(nombre, detalle, Miniatura::Categoria(categoria))
        .ultima(ultima)
        .con_tab(con_tab);
    if !escrito.is_empty() {
        let texto = textos::volver_a_mover(nombre, &escrito);
        let dicho = format!("{texto}: {nombre}");
        fila = fila.accion(Boton::nuevo(texto).nombre(dicho));
    } else if o.motivo == Motivo::Regla {
        let dicho = format!("Ver tus reglas, por {nombre}");
        fila = fila.accion(Boton::nuevo("Ver tus reglas").nombre(dicho));
    }
    let r = fila.mostrar_con_menu(ui, |ui| {
        let ruta = o.ruta.clone();
        if ui
            .add(ItemMenu::nuevo("Abrir").icono(Icono::Abrir))
            .clicked()
        {
            let r = ruta.clone();
            luego.hacer(move |m| m.abrir_afuera(&r));
        }
        let mostrar = ItemMenu::nuevo("Mostrar en su carpeta").icono(Icono::MostrarEnCarpeta);
        if ui.add(mostrar).clicked() {
            luego.hacer(move |m| m.mostrar_en_carpeta(&ruta));
        }
    });
    if r.accion.as_ref().is_some_and(|a| a.clicked()) {
        if escrito.is_empty() {
            luego.hacer(|m| m.ir_a(Seccion::Ajustes));
        } else {
            let carpeta = p.ruta.clone();
            luego.hacer(move |m| m.volver_a_mover(&carpeta, &escrito));
        }
    }
    if r.fila.double_clicked() {
        m.abrir_afuera(&o.ruta);
    }
    r
}

/// `3,4 MB, 15 de agosto de 2024`, y antes que eso lo que la persona no espera. Si la carpeta se
/// eligió por la fecha, cuál fue.
fn detalle(x: &Vista, m: &Movimiento, hoy: NaiveDate) -> String {
    let mut partes = Vec::new();
    let nuevo = nombre_de(&m.destino);
    if nuevo != nombre(m) {
        partes.push(format!("Va a llamarse {nuevo}"));
    }
    partes.push(if m.es_carpeta {
        "Carpeta".into()
    } else {
        tamano(m.huella.tamano)
    });
    partes.extend(match m.fecha {
        Some(f) => Some(textos::fecha_usada(m, f, x.acompana_a(m).map(nombre), hoy)),
        None => fecha_de_archivo(m.huella.mtime_ms).map(|f| dia(f, hoy)),
    });
    partes.extend(de_subcarpeta(&x.plan, m).map(|s| format!("en {s}")));
    partes.join(", ")
}

/// Lo que se puede hacer con un archivo.
fn menu(
    ui: &mut Ui,
    aparte: &mut Option<Aparte>,
    p: &Pestana,
    i: u32,
    m: &Movimiento,
    grupo: &str,
    luego: &Luego,
) {
    let item =
        |ui: &mut Ui, texto: &str, icono| ui.add(ItemMenu::nuevo(texto).icono(icono)).clicked();
    let ruta = m.origen.clone();
    if item(ui, "Abrir", Icono::Abrir) {
        let r = ruta.clone();
        luego.hacer(move |m| m.abrir_afuera(&r));
    }
    if item(ui, "Mostrar en su carpeta", Icono::MostrarEnCarpeta) {
        let r = ruta.clone();
        luego.hacer(move |m| m.mostrar_en_carpeta(&r));
    }
    ItemMenu::separador(ui);
    let mandar = ItemMenu::nuevo("Mandar a otra carpeta")
        .icono(Icono::Carpeta)
        .detalle(format!("Ahora va a {grupo}"));
    if ui.add(mandar).clicked() {
        *aparte = Some(Aparte::destino(p, m, grupo));
    }
    if p.elegida(i).is_some() && item(ui, "Dejar que elija el programa", Icono::Deshacer) {
        let r = ruta.clone();
        luego.hacer(move |m| elegir(m, &r, None));
    }
    let (texto, icono) = if p.incluido(i) {
        ("No moverlo esta vez", Icono::Menos)
    } else {
        ("Moverlo con los demás", Icono::Mas)
    };
    if item(ui, texto, icono) {
        luego.hacer(move |m| {
            if let Some(p) = m.pestana_mut() {
                p.alternar(i);
            }
        });
    }
    if item(ui, "Dejarlo siempre donde está", Icono::Candado) {
        let n = nombre(m).to_string();
        luego.hacer(move |m| m.dejar_siempre(&n));
    }
}

/// Elige la carpeta de un archivo por su ruta: su posición puede haber cambiado mientras la
/// persona lo pensaba.
pub(super) fn elegir(m: &mut Modelo, origen: &Path, carpeta: Option<&str>) {
    let v = m.pestana().and_then(|p| p.vista().cloned());
    let i = v.and_then(|v| v.plan.iter().position(|x| x.origen == origen));
    if let Some(i) = i {
        // Lo que se escribe a mano ya se revisó antes de llegar acá.
        let _ = m.elegir_destino(i as u32, carpeta);
    }
}

// ----------------------------------------------------- lo que se queda en su lugar

/// Un renglón de la lista de lo que no se mueve.
pub(super) enum Quieto {
    /// Un motivo: su posición en la lista de motivos.
    Motivo(usize),
    /// Un archivo: motivo y posición.
    Archivo(usize, usize),
}

pub(super) fn renglones_quietos(q: &[Quietos]) -> Vec<Quieto> {
    let mut v = Vec::new();
    for (i, q) in q.iter().enumerate() {
        v.push(Quieto::Motivo(i));
        v.extend((0..q.rutas.len()).map(|n| Quieto::Archivo(i, n)));
    }
    v
}

fn quietos(ui: &mut Ui, v: &mut Pantallas, p: &Pestana, x: &Arc<Vista>, luego: &Luego) {
    let volver = v.ordenar.con_volver;
    extremos(
        ui,
        if volver { 36.0 } else { 26.0 },
        |ui| {
            if volver {
                ui.add_space(AIRE_DE_VOLVER);
            }
            ui.add(Texto::subtitulo(SE_QUEDAN).una_linea());
        },
        |_| {},
    );
    ui.add_space(8.0);
    let renglones = v.ordenar.quietos(x);
    lista_de_quietos(
        ui,
        ("quietos", p.id),
        &x.quietos,
        renglones,
        &p.ruta,
        Some((p, luego)),
    );
}

/// `mover`: `None` si ya se ordenó y no tiene sentido ofrecer moverlos. Devuelve si la persona
/// pidió mover alguno.
pub(super) fn lista_de_quietos(
    ui: &mut Ui,
    id: impl eframe::egui::AsIdSalt,
    quietos: &[Quietos],
    renglones: &[Quieto],
    raiz: &Path,
    mover: Option<(&Pestana, &Luego)>,
) -> bool {
    let mut pidio = false;
    const ALTO: f32 = 28.0;
    /// Cuántos renglones ocupa un motivo.
    const MOTIVO: usize = 3;
    // Todos los renglones miden lo mismo: un motivo ocupa varios.
    let desde: Vec<usize> = renglones
        .iter()
        .scan(0, |y, r| {
            let este = *y;
            *y += match r {
                Quieto::Motivo(_) => MOTIVO,
                Quieto::Archivo(..) => 1,
            };
            Some(este)
        })
        .collect();
    let total = desde.last().map_or(0, |d| d + MOTIVO);
    ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink(false)
        .show_viewport(ui, |ui, visto| {
            let ancho = ui.available_width() - 10.0;
            ui.set_height(total as f32 * ALTO);
            let origen = ui.min_rect().min;
            let primero = desde.partition_point(|d| ((d + MOTIVO) as f32) * ALTO < visto.top());
            for n in primero..renglones.len() {
                let y = desde[n] as f32 * ALTO;
                // Uno más de los que se ven: si no, con Tab no se llegaría al que sigue.
                if y > visto.bottom() + ALTO {
                    break;
                }
                let alto = match renglones[n] {
                    Quieto::Motivo(_) => MOTIVO as f32 * ALTO,
                    Quieto::Archivo(..) => ALTO,
                };
                let rect = Rect::from_min_size(origen + vec2(0.0, y), vec2(ancho, alto));
                match renglones[n] {
                    Quieto::Motivo(i) => {
                        pidio |= un_motivo(ui, &quietos[i], rect, n > 0, mover.map(|(_, l)| l));
                    }
                    Quieto::Archivo(i, k) => {
                        let ruta = &quietos[i].rutas[k];
                        let corta = ruta.strip_prefix(raiz).unwrap_or(ruta);
                        let corta = corta.to_string_lossy();
                        let mover = mover.filter(|_| quietos[i].motivo == Motivo::Excluido);
                        en(ui, rect, Layout::right_to_left(Align::Center), |ui| {
                            if let Some((p, luego)) = mover {
                                pidio |= mover_uno(ui, p, nombre_de(ruta), rect, luego);
                                ui.add_space(12.0);
                            }
                            let resto = ui.available_rect_before_wrap();
                            en(ui, resto, Layout::left_to_right(Align::Center), |ui| {
                                ui.add(ui::Nombre::nuevo(&corta).letra(Letra::Chica).suave());
                            });
                        });
                    }
                }
            }
        });
    pidio
}

/// Al lado de uno que la persona pidió no mover: la manera de volver atrás solo eso.
fn mover_uno(ui: &mut Ui, p: &Pestana, nombre: &str, rect: Rect, luego: &Luego) -> bool {
    let escrito = p.no_mover_de(nombre);
    if escrito.is_empty() {
        return false;
    }
    let texto = textos::volver_a_mover(nombre, &escrito);
    let dicho = format!("{texto}: {nombre}");
    let enlace = Enlace::nuevo(texto).suave().letra(Letra::Chica);
    let r = ui.add(enlace.nombre(dicho));
    traer(ui, &r, rect);
    if r.clicked() {
        let carpeta = p.ruta.clone();
        luego.hacer(move |m| m.volver_a_mover(&carpeta, &escrito));
    }
    r.clicked()
}

fn un_motivo(ui: &mut Ui, q: &Quietos, rect: Rect, con_linea: bool, luego: Option<&Luego>) -> bool {
    let mut pidio = false;
    if con_linea {
        let linea = Stroke::new(1.0, Tema::de(ui).linea);
        ui.painter().hline(rect.x_range(), rect.top() + 12.5, linea);
    }
    let dentro = rect.with_min_y(rect.top() + 22.0);
    let mut hijo = ui.new_child(
        UiBuilder::new()
            .id_salt(("motivo", q.motivo.explicacion()))
            .max_rect(dentro)
            .layout(abajo()),
    );
    hijo.spacing_mut().item_spacing = Vec2::ZERO;
    extremos(
        &mut hijo,
        50.0,
        |ui| {
            ui.vertical(|ui| {
                let cuantos = q.motivo.contar(q.rutas.len());
                ui.add(Texto::nuevo(cuantos).letra(Letra::Fuerte).una_linea());
                ui.add_space(2.0);
                ui.add(chica(q.motivo.explicacion()).una_linea());
            });
        },
        |ui| {
            let Some(luego) = luego.filter(|_| q.motivo.se_puede_forzar()) else {
                return;
            };
            if ui.add(Boton::nuevo("Mover también").chico()).clicked() {
                let motivo = q.motivo;
                luego.hacer(move |m| m.mover_tambien(motivo));
                pidio = true;
            }
        },
    );
    pidio
}

// ----------------------------------------------------------------------- pie

fn pie_de_carpeta(
    ui: &mut Ui,
    v: &mut Pantallas,
    m: &Modelo,
    p: &Pestana,
    suya: Option<&Operacion>,
    zona: Rect,
    luego: &Luego,
) {
    let otra_cosa = m.operacion().is_some() && suya.is_none();
    if let Some(o) = suya {
        let frase = "Podés detenerlo: lo que ya se movió queda así y se puede deshacer.";
        return pie(ui, zona, frase, |ui| {
            let texto = if o.deteniendo() {
                "Deteniendo"
            } else {
                "Ordenando"
            };
            ui.add(BotonPrincipal::nuevo(texto).ocupado(true));
            if ui
                .add_enabled(!o.deteniendo(), Boton::nuevo("Detener"))
                .clicked()
            {
                luego.hacer(|m| m.detener());
            }
        });
    }
    match &p.estado {
        Estado::Rechazada(_) => {
            return pie(ui, zona, "", |ui| {
                if ui
                    .add(BotonPrincipal::nuevo("Elegir otra carpeta"))
                    .clicked()
                {
                    luego.hacer(|m| m.mostrar(None));
                }
            })
        }
        Estado::NoDisponible => {
            return pie(ui, zona, "", |ui| {
                if ui.add(BotonPrincipal::nuevo("Volver a intentar")).clicked() {
                    luego.hacer(|m| m.actualizar());
                }
                if ui.add(Boton::nuevo("Quitarla de la lista")).clicked() {
                    luego.hacer(|m| {
                        if let Some(i) = m.actual() {
                            m.cerrar_pestana(i);
                        }
                    });
                }
            })
        }
        _ => {}
    }
    let Some(x) = p.vista() else { return };
    if p.advertencia().is_some() {
        return pie(ui, zona, "", |ui| {
            if ui
                .add(BotonPrincipal::nuevo("Elegir otra carpeta"))
                .clicked()
            {
                luego.hacer(|m| m.mostrar(None));
            }
            if ui.add(Boton::nuevo("Ordenarla igual")).clicked() {
                luego.hacer(|m| {
                    m.pestana_mut()
                        .into_iter()
                        .for_each(|p| p.ordenar_igual = true)
                });
            }
        });
    }
    if x.is_empty() {
        return resultado::pie_en_orden(ui, m, p, zona, luego);
    }
    let otras = m.pestanas().iter().filter(|p| p.se_puede_ordenar()).count();
    let nada = p.cuenta().total() == 0;
    let frase = if otra_cosa {
        "Espero a que termine lo que se está moviendo."
    } else if nada {
        "Sacaste todo de la lista."
    } else {
        textos::pie(p)
    };
    // Un instante de análisis no apaga el botón: parpadearía con cada cambio.
    let listo = p.se_puede_ordenar() || (!nada && !p.al_dia() && !p.tarda(m.ahora()));
    let angosta = zona.width() < ANGOSTA;
    pie(ui, zona, frase, |ui| {
        let ordenar = BotonPrincipal::nuevo(textos::boton_ordenar(p));
        if ui.add_enabled(listo && !otra_cosa, ordenar).clicked() {
            luego.hacer(|m| m.ordenar(false));
        }
        if nada {
            if ui.add(Boton::nuevo("Volver a elegir todo")).clicked() {
                luego.hacer(|m| m.pestana_mut().into_iter().for_each(Pestana::incluir_todo));
            }
        } else if otras > 1 && !otra_cosa {
            let texto = if angosta {
                "Ordenar todas".to_string()
            } else {
                format!("Ordenar las {otras} carpetas")
            };
            if ui.add(Boton::nuevo(texto)).clicked() {
                luego.hacer(|m| m.ordenar(true));
            }
        }
    });
    let _ = v;
}
