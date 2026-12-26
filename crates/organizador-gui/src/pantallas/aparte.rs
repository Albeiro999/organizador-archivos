//! Lo que se abre encima de la ventana: preguntas, opciones y listas.

use std::collections::BTreeSet;
use std::path::PathBuf;

use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{vec2, Align, Key, Layout, ScrollArea, Ui};
use organizador_core::apartadas::Apartada;
use organizador_core::categorias::{nombres_de_categorias, nombres_simples, CARPETAS, COPIAS};
use organizador_core::nucleo::{EstadoSubcarpeta, Movimiento, Reacomodar};
use organizador_core::reglas::{
    carpeta_escrita, problema_de_carpeta, problema_de_extension, sin_tildes, Accion, Regla,
};
use organizador_core::textos::plural;

use super::lugar::{chica, extremos, fuerte, linea, si_o_no};
use super::ordenar::{elegir, lista_de_quietos, Quieto};
use super::{Luego, Pantallas};
use crate::ajustes::{leer_no_mover, mostrar_no_mover, Preferencias};
use crate::formato::tamano;
use crate::modelo::hecho::{Hecho, Problemas};
use crate::modelo::pestana::Pestana;
use crate::modelo::{self, Modelo};
use crate::textos;
use crate::ui::{
    flechas, Boton, BotonIcono, Campo, Casilla, Desplegable, Dialogo, Icono, ItemMenu, Letra,
    Nombre, OpcionCarpeta, Pasos, Respuesta, Segmentos, Texto,
};
use crate::vista::{nombre, nombre_de, Quietos, SE_QUEDAN};

/// Una ventana abierta encima, con lo que la persona lleva elegido en ella.
pub(super) enum Aparte {
    /// A qué carpeta mandar un archivo.
    Destino {
        origen: PathBuf,
        nombre: String,
        /// La que se eligió de la lista.
        elegida: Option<String>,
        /// La que se escribió.
        otra: String,
        /// El foco ya se puso en la elegida.
        enfocada: bool,
    },
    /// Todo lo que se puede cambiar de cómo se ordena una carpeta.
    Opciones {
        p: Box<Preferencias>,
        no_mover: String,
        /// Volver a acomodar también lo que ya está en su lugar.
        todo: bool,
    },
    /// Una regla nueva o una que se está cambiando.
    Regla(UnaRegla),
    /// Qué archivos no se pudieron mover.
    Problemas {
        problemas: Vec<Problemas>,
        texto: String,
    },
    /// Qué archivos se quedaron donde estaban.
    Quietos {
        /// Ya se ordenó. Si no, desde acá se pueden volver a mover.
        ordenada: bool,
        raiz: PathBuf,
        quietos: Vec<Quietos>,
        renglones: Vec<Quieto>,
    },
    /// Las copias que ya se apartaron, para mandarlas a la Papelera.
    Apartadas,
}

/// Lo que se va escribiendo de una regla.
#[derive(Default)]
pub(super) struct UnaRegla {
    /// La que se está cambiando. `None`: es nueva.
    antes: Option<Regla>,
    extension: String,
    contiene: String,
    no_mover: bool,
    carpeta: String,
    /// El foco ya se puso en el primer campo.
    enfocada: bool,
}

impl Aparte {
    pub(super) fn destino(p: &Pestana, m: &Movimiento, grupo: &str) -> Aparte {
        let _ = p;
        Aparte::Destino {
            origen: m.origen.clone(),
            nombre: nombre(m).to_string(),
            elegida: Some(grupo.to_string()),
            otra: String::new(),
            enfocada: false,
        }
    }

    pub(super) fn opciones(p: &Pestana) -> Aparte {
        Aparte::Opciones {
            no_mover: mostrar_no_mover(&p.preferencias.no_mover),
            todo: p.reacomodar() == Reacomodar::Todo,
            p: Box::new(p.preferencias.clone()),
        }
    }

    /// Una regla que ya está, con lo que tiene puesto.
    pub(super) fn regla(r: &Regla) -> Aparte {
        let texto = |t: &Option<String>| t.clone().unwrap_or_default();
        let (no_mover, carpeta) = match &r.accion {
            Accion::Carpeta(c) => (false, c.clone()),
            Accion::NoMover => (true, String::new()),
        };
        Aparte::Regla(UnaRegla {
            antes: Some(r.clone()),
            extension: texto(&r.extension),
            contiene: texto(&r.contiene),
            no_mover,
            carpeta,
            enfocada: false,
        })
    }

    pub(super) fn problemas(h: &Hecho) -> Aparte {
        Aparte::Problemas {
            problemas: h.problemas.clone(),
            texto: h.lista_de_problemas(),
        }
    }
}

pub(super) fn mostrar(ui: &mut Ui, v: &mut Pantallas, m: &Modelo, luego: &Luego) {
    if let Some(d) = m.dialogo() {
        return pregunta(ui, m, d, luego);
    }
    let Some(mut a) = v.aparte.take() else { return };
    let sigue = match &mut a {
        Aparte::Destino {
            origen,
            nombre,
            elegida,
            otra,
            enfocada,
        } => destino(ui, m, origen, nombre, elegida, otra, enfocada, luego),
        Aparte::Opciones { p, no_mover, todo } => opciones(ui, m, p, no_mover, todo, luego),
        Aparte::Regla(r) => regla(ui, m, r, luego),
        Aparte::Problemas { problemas, texto } => lista_de_problemas(ui, problemas, texto, luego),
        Aparte::Apartadas => apartadas(ui, m, luego),
        Aparte::Quietos {
            ordenada,
            raiz,
            quietos,
            renglones,
        } => {
            let titulo = if *ordenada {
                "Se quedaron donde estaban"
            } else {
                SE_QUEDAN
            };
            let mover = m.pestana().filter(|_| !*ordenada).map(|p| (p, luego));
            let mut pidio = false;
            let r = Dialogo::nuevo(titulo, "Abrir la carpeta")
                .cancelar("Cerrar")
                .ancho(560.0)
                .mostrar_con(ui.ctx(), "quietos", |ui| {
                    ui.add_space(6.0);
                    let alto = alto_comodo(ui, 380.0);
                    ui.allocate_ui(vec2(ui.available_width(), alto), |ui| {
                        ui.set_height(alto);
                        pidio = lista_de_quietos(ui, "quietos", quietos, renglones, raiz, mover);
                    });
                });
            if r == Some(Respuesta::Confirmar) {
                let raiz = raiz.clone();
                luego.hacer(move |m| m.abrir_afuera(&raiz));
            }
            // Si se mueve alguno, atrás ya se ve cómo quedaría.
            r.is_none() && !pidio
        }
    };
    if sigue {
        v.aparte = Some(a);
    }
}

/// Hasta `quiere` puntos de alto, sin que los botones queden afuera de la ventana.
fn alto_comodo(ui: &Ui, quiere: f32) -> f32 {
    (ui.ctx().content_rect().height() - 260.0).clamp(120.0, quiere)
}

// ----------------------------------------------------------------- preguntas

fn pregunta(ui: &Ui, m: &Modelo, d: &modelo::Dialogo, luego: &Luego) {
    let t = textos::dialogo(d, m.operacion());
    let mut otra = false;
    let id = std::mem::discriminant(d);
    let r = Dialogo::nuevo(t.titulo, t.si)
        .texto(t.parrafos.join("\n\n"))
        .cancelar(t.no)
        .peligro(t.peligro)
        .mostrar_con(ui.ctx(), ("pregunta", id), |ui| {
            if let Some(texto) = &t.otra {
                ui.add_space(18.0);
                otra = ui.add(Boton::nuevo(texto.as_str())).clicked();
            }
        });
    if r == Some(Respuesta::Cancelar) {
        return luego.hacer(|m| m.cancelar_dialogo());
    }
    if r.is_none() && !otra {
        return;
    }
    match d {
        modelo::Dialogo::Deshacer(_) => luego.hacer(move |m| m.confirmar_deshacer(otra)),
        modelo::Dialogo::Cerrar => luego.hacer(move |m| m.cerrar_al_terminar(otra)),
        modelo::Dialogo::Olvidar(_) | modelo::Dialogo::OlvidarTodo => {
            luego.hacer(|m| m.confirmar_olvidar());
        }
    }
}

// ------------------------------------------------------------- elegir carpeta

/// Las carpetas que ya existen para el programa: primero las que inventó la persona.
fn carpetas_posibles(m: &Modelo) -> Vec<String> {
    let mut v = m.ajustes().carpetas_propias.clone();
    let del_programa = if m.ajustes().simples {
        nombres_simples()
    } else {
        nombres_de_categorias()
    };
    for c in del_programa {
        let sirve = c != CARPETAS && c != COPIAS;
        if sirve && !v.iter().any(|x| x == c) {
            v.push(c.to_string());
        }
    }
    v
}

/// La lista de carpetas para elegir una y un lugar para escribir otra. Devuelve si se apretó
/// Enter en una de la lista: con las flechas ya quedó elegida, así que es seguir.
fn elegir_carpeta(
    ui: &mut Ui,
    posibles: &[String],
    elegida: &mut Option<String>,
    otra: &mut String,
    enfocada: &mut bool,
    en: &str,
) -> bool {
    const ENTRE: f32 = 6.0;
    let por_fila = if ui.available_width() > 660.0 { 3 } else { 2 };
    let ancho = (ui.available_width() - 12.0 - ENTRE * (por_fila - 1) as f32) / por_fila as f32;
    let filas = posibles.len().div_ceil(por_fila) as f32;
    let alto = filas * (OpcionCarpeta::ALTO + ENTRE);
    let actual = posibles.iter().position(|c| elegida.as_ref() == Some(c));
    let actual = actual.unwrap_or(0);
    let mut ids = Vec::with_capacity(posibles.len());
    let mut seguir = false;
    ScrollArea::vertical()
        .id_salt("carpetas")
        .max_height(alto.min(alto_comodo(ui, 290.0)))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(ENTRE, ENTRE);
            for fila in posibles.chunks(por_fila) {
                ui.horizontal(|ui| {
                    for c in fila {
                        let es = otra.is_empty() && elegida.as_ref() == Some(c);
                        let opcion = OpcionCarpeta::nueva(c.as_str(), es, ancho);
                        let r = ui.add(opcion.con_tab(ids.len() == actual));
                        if r.clicked() {
                            *elegida = Some(c.clone());
                            otra.clear();
                        }
                        ids.push(r.id);
                    }
                });
            }
            let Some(id) = ids.get(actual).copied() else {
                return;
            };
            if !std::mem::replace(enfocada, true) {
                ui.memory_mut(|m| m.request_focus(id));
            }
            seguir = ui.memory(|m| m.had_focus_last_frame(id) && m.has_focus(id))
                && ui.input(|i| i.key_pressed(Key::Enter));
            let pasos = Pasos {
                fila: por_fila,
                costado: 1,
                pagina: 4 * por_fila,
            };
            if let Some(n) = flechas(ui, id, actual, ids.len(), pasos) {
                *elegida = Some(posibles[n].clone());
                otra.clear();
                ui.memory_mut(|m| m.request_focus(ids[n]));
            }
        });
    ui.add_space(16.0);
    let error = (!otra.trim().is_empty())
        .then(|| problema_de_carpeta(&carpeta_escrita(otra)))
        .flatten();
    let con_error = error.is_some();
    let donde = textos::carpeta_escrita(otra, en);
    let campo = Campo::nuevo(otra, "O escribí otra").nota(donde.as_str());
    ui.add(campo.ayuda("Facturas, o Casa/Recibos").error(error));
    if !con_error {
        ui.add_space(6.0);
        ui.add(chica(donde));
    }
    seguir
}

#[allow(clippy::too_many_arguments)]
fn destino(
    ui: &Ui,
    m: &Modelo,
    origen: &std::path::Path,
    nombre: &str,
    elegida: &mut Option<String>,
    otra: &mut String,
    enfocada: &mut bool,
    luego: &Luego,
) -> bool {
    let escrita = carpeta_escrita(otra);
    let vale = match escrita.as_str() {
        "" => elegida.clone(),
        t if problema_de_carpeta(t).is_none() => Some(escrita),
        _ => None,
    };
    let boton = match &vale {
        Some(c) => format!("Mandar a {}", c.replace('/', " › ")),
        None => "Mandar".to_string(),
    };
    let mut seguir = false;
    let r = Dialogo::nuevo("¿A qué carpeta va?", boton)
        .ancho(792.0)
        .con_campos()
        .se_puede(vale.is_some())
        .mostrar_con(ui.ctx(), "destino", |ui| {
            ui.add_space(4.0);
            ui.add(Nombre::nuevo(nombre).letra(Letra::Cuerpo).suave());
            ui.add_space(16.0);
            let posibles = carpetas_posibles(m);
            seguir = elegir_carpeta(ui, &posibles, elegida, otra, enfocada, &de_ejemplo(m, ""));
        });
    seguir &= r.is_none();
    if let (true, Some(c)) = (seguir || r == Some(Respuesta::Confirmar), vale) {
        let origen = origen.to_path_buf();
        luego.hacer(move |m| elegir(m, &origen, Some(&c)));
    }
    r.is_none() && !seguir
}

// ----------------------------------------------------------------- opciones

fn opciones(
    ui: &Ui,
    m: &Modelo,
    p: &mut Preferencias,
    no_mover: &mut String,
    todo: &mut bool,
    luego: &Luego,
) -> bool {
    // Si mientras tanto se pasó a otra carpeta, ya no se sabe de cuál se habla.
    let Some(pestana) = m.pestana().filter(|x| x.ruta == p.ruta) else {
        return false;
    };
    let titulo = format!("Cómo ordenar {}", pestana.nombre);
    let r = Dialogo::nuevo(titulo, "Listo")
        .ancho(580.0)
        .mostrar_con(ui.ctx(), "opciones", |ui| {
            ui.add_space(8.0);
            opciones_por_dentro(ui, pestana, p, no_mover, todo);
        });
    if r == Some(Respuesta::Confirmar) {
        p.no_mover = leer_no_mover(no_mover, &p.no_mover);
        let (nuevas, todo) = (p.clone(), *todo);
        luego.hacer(move |m| {
            m.cambiar_preferencias(|p| *p = nuevas);
            m.reacomodar(if todo {
                Reacomodar::Todo
            } else {
                Reacomodar::Nada
            });
        });
    }
    r.is_none()
}

fn opciones_por_dentro(
    ui: &mut Ui,
    pestana: &Pestana,
    p: &mut Preferencias,
    no_mover: &mut String,
    todo: &mut bool,
) {
    const AIRE: f32 = 14.0;
    let separar = |ui: &mut Ui| {
        ui.add_space(AIRE);
        linea(ui);
        ui.add_space(AIRE);
    };
    ui.add_space(AIRE);
    si_o_no(
        ui,
        &mut p.recursivo,
        "Ordenar también lo que hay en las subcarpetas",
        "Saca los archivos de adentro y quita las subcarpetas que queden vacías.",
    );
    if p.recursivo {
        subcarpetas(ui, pestana, &mut p.subcarpetas);
    }
    separar(ui);
    si_o_no(
        ui,
        &mut p.juntar_carpetas,
        "Juntar las carpetas sueltas",
        "Van enteras a una que se llama Carpetas. No se toca lo que tienen adentro.",
    );
    separar(ui);
    si_o_no(
        ui,
        todo,
        "Volver a acomodar lo que ya está ordenado",
        "Sirve si cambiaste de tipo a fecha, o al revés. Vale solo para esta vez.",
    );
    separar(ui);
    let como =
        "Nombres de archivos, separados con comas. Con .iso no se mueve ninguno que termine \
                así.";
    let campo = Campo::nuevo(no_mover, "No mover nunca").nota(como);
    ui.add(campo.ayuda("presupuesto.xlsx, .iso"));
    ui.add_space(6.0);
    ui.add(chica(como));
    separar(ui);
    si_o_no(
        ui,
        &mut p.accesos_directos,
        "Mover también accesos directos",
        "Los íconos que abren tus programas y páginas.",
    );
    separar(ui);
    si_o_no(
        ui,
        &mut p.internos,
        "Mover también archivos de programas",
        "Temporales y piezas sueltas que algún programa puede necesitar.",
    );
    separar(ui);
    si_o_no(
        ui,
        &mut p.ocultos,
        "Mover también archivos ocultos",
        "Los que el sistema no muestra normalmente.",
    );
    ui.add_space(AIRE);
}

/// En cuáles entrar. `elegidas`: `None` son todas.
fn subcarpetas(ui: &mut Ui, pestana: &Pestana, elegidas: &mut Option<BTreeSet<String>>) {
    let Some(todas) = &pestana.subcarpetas else {
        ui.add_space(12.0);
        ui.add(chica("Mirando qué subcarpetas hay…"));
        return;
    };
    let posibles: Vec<_> = todas
        .iter()
        .filter(|s| s.estado != EstadoSubcarpeta::Destino)
        .collect();
    ui.add_space(12.0);
    if posibles.is_empty() {
        ui.add(chica("No tiene subcarpetas para ordenar."));
        return;
    }
    let disponibles = || {
        posibles
            .iter()
            .filter(|s| s.estado == EstadoSubcarpeta::Disponible)
            .map(|s| s.nombre.clone())
    };
    let alto = posibles.len() as f32 * 34.0;
    ScrollArea::vertical()
        .id_salt("subcarpetas")
        .max_height(alto.min(204.0))
        .show_rows(ui, 34.0, posibles.len(), |ui, rango| {
            for s in &posibles[rango] {
                let cuantos = plural(s.archivos, "archivo", "archivos");
                let fila = vec2(ui.available_width() - 10.0, 34.0);
                let layout = Layout::left_to_right(Align::Center);
                ui.allocate_ui_with_layout(fila, layout, |ui| {
                    ui.set_height(34.0);
                    ui.spacing_mut().item_spacing.x = 10.0;
                    // Un nombre largo no puede tapar lo que va al lado.
                    let casilla = |ui: &mut Ui, marcada: bool, se_puede: bool, resto: f32| {
                        let casilla = Casilla::nueva(marcada, s.nombre.as_str()).con_texto();
                        ui.scope(|ui| {
                            ui.set_max_width(ui.available_width() - resto);
                            ui.add_enabled(se_puede, casilla)
                        })
                        .inner
                    };
                    if let EstadoSubcarpeta::Protegida(motivo) = s.estado {
                        casilla(ui, false, false, fila.x / 2.0);
                        ui.add(chica(motivo.explicacion()).una_linea());
                        return;
                    }
                    let entra = elegidas.as_ref().is_none_or(|e| e.contains(&s.nombre));
                    if casilla(ui, entra, true, 120.0).clicked() {
                        let mut e = elegidas.take().unwrap_or_else(|| disponibles().collect());
                        if entra {
                            e.remove(&s.nombre);
                        } else {
                            e.insert(s.nombre.clone());
                        }
                        // Si vuelven a estar todas, también entran las que aparezcan después.
                        *elegidas = Some(e).filter(|e| !disponibles().all(|d| e.contains(&d)));
                    }
                    ui.add(chica(cuantos));
                });
            }
        });
}

// -------------------------------------------------------------------- reglas

impl UnaRegla {
    /// La regla, como la guarda el programa.
    fn armar(&self) -> Regla {
        let texto = |t: &str| Some(t.trim().to_string()).filter(|t| !t.is_empty());
        Regla {
            // Se puede escribir «xml», «.xml» o «*.XML».
            extension: texto(self.extension.trim().trim_start_matches(['*', '.']))
                .map(|e| format!(".{}", e.to_lowercase())),
            contiene: texto(&self.contiene),
            accion: if self.no_mover {
                Accion::NoMover
            } else {
                Accion::Carpeta(carpeta_escrita(&self.carpeta))
            },
        }
    }
}

/// Una carpeta de la persona para dar un ejemplo: la que está mirando o la primera que conoce.
/// `menos`: una regla que manda a Documentos, en Documentos no arma otra adentro.
fn de_ejemplo(m: &Modelo, menos: &str) -> String {
    let abiertas = m.pestana().into_iter().chain(m.pestanas());
    let abiertas = abiertas.filter(|p| p.vista().is_some());
    let abiertas = abiertas.map(|p| p.nombre.as_str());
    let conocidas = m.conocidas().iter().map(|c| c.lugar.nombre);
    let menos = sin_tildes(menos);
    abiertas
        .chain(conocidas)
        .chain(["Descargas", "Escritorio"])
        .find(|n| sin_tildes(n) != menos)
        .unwrap_or_default()
        .to_string()
}

fn regla(ui: &Ui, m: &Modelo, r: &mut UnaRegla, luego: &Luego) -> bool {
    let armada = r.armar();
    let mal_extension = armada.extension.as_deref().and_then(problema_de_extension);
    let se_puede = armada.problema().is_none() && mal_extension.is_none();
    let titulo = match r.antes {
        Some(_) => "Cambiar la regla",
        None => "Una regla nueva",
    };
    let respuesta = Dialogo::nuevo(titulo, "Guardar la regla")
        .texto("Vale para todas las carpetas que ordenes, también en automático.")
        .ancho(580.0)
        .con_campos()
        .se_puede(se_puede)
        .mostrar_con(ui.ctx(), "regla", |ui| {
            ui.add_space(18.0);
            que_archivos(ui, m, r, &armada, mal_extension);
            ui.add_space(20.0);
            let que = [(false, "Van a una carpeta"), (true, "No se mueven")];
            ui.add(Segmentos::nuevo("Qué hacer", &mut r.no_mover, &que));
            ui.add_space(if r.no_mover { 6.0 } else { 16.0 });
            adonde(ui, m, r, &armada.accion);
        });
    if respuesta == Some(Respuesta::Confirmar) && se_puede {
        let antes = r.antes.take();
        luego.hacer(move |m| {
            m.cambiar_ajustes(|a| match antes {
                Some(antes) => a.cambiar_regla(&antes, armada),
                None => a.agregar_regla(armada),
            });
        });
    }
    respuesta.is_none()
}

/// Los dos campos que dicen a qué archivos se aplica, y en palabras, cuáles son.
fn que_archivos(ui: &mut Ui, m: &Modelo, r: &mut UnaRegla, armada: &Regla, mal: Option<String>) {
    const ENTRE: f32 = 16.0;
    let ancho = (ui.available_width() - ENTRE) / 2.0;
    let otra = m.ajustes().reglas.iter().find(|x| {
        armada
            .extension
            .as_ref()
            .or(armada.contiene.as_ref())
            .is_some()
            && Some(*x) != r.antes.as_ref()
            && x.mismos_archivos(armada)
    });
    let cuales = textos::regla_cuales(armada, otra);
    let con_error = mal.is_some();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = ENTRE;
        ui.scope(|ui| {
            ui.set_max_width(ancho);
            let extension = Campo::nuevo(&mut r.extension, "Los que terminan en").error(mal);
            let campo = ui.add(extension.ayuda(".xml").nota(&cuales));
            if !std::mem::replace(&mut r.enfocada, true) {
                campo.request_focus();
                // Si ya decía algo, se sigue escribiendo al final.
                let mut estado = TextEditState::load(ui.ctx(), campo.id).unwrap_or_default();
                let fin = CCursor::new(r.extension.chars().count());
                estado.cursor.set_char_range(Some(CCursorRange::one(fin)));
                estado.store(ui.ctx(), campo.id);
            }
        });
        let contiene = Campo::nuevo(&mut r.contiene, "Los que tienen en el nombre");
        ui.add(contiene.ayuda("factura").nota(&cuales).ancho(ancho));
    });
    if !con_error {
        ui.add_space(6.0);
        ui.add(chica(cuales));
    }
}

/// A qué carpeta van, y dónde va a estar.
fn adonde(ui: &mut Ui, m: &Modelo, r: &mut UnaRegla, accion: &Accion) {
    let posibles = carpetas_posibles(m);
    let escrita = carpeta_escrita(&r.carpeta);
    let primera = escrita.split('/').next().unwrap_or_default();
    let conocida = posibles
        .iter()
        .any(|c| c.to_lowercase() == primera.to_lowercase());
    let donde = textos::regla_donde(accion, &de_ejemplo(m, primera), conocida);
    if r.no_mover {
        ui.add(chica(donde));
        return;
    }
    let error = (!r.carpeta.trim().is_empty())
        .then(|| problema_de_carpeta(&escrita))
        .flatten();
    let con_error = error.is_some();
    // El botón va al lado del campo. Cuánto mide se sabe después de la primera vez.
    let id = ui.scope_id().with("ancho del botón");
    let boton: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(240.0);
    let etiqueta = Letra::ChicaMedia.renglon().unwrap_or(19.0) + 6.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width() - boton - 12.0);
            let carpeta = Campo::nuevo(&mut r.carpeta, "Nombre de la carpeta");
            ui.add(carpeta.ayuda("Mis facturas").nota(&donde).error(error));
        });
        ui.vertical(|ui| {
            ui.add_space(etiqueta + 3.0);
            let elegir = Desplegable::nuevo("Usar una de las de siempre").chico();
            let elegir = elegir.mostrar(ui, |ui| {
                let alto = (ui.ctx().content_rect().height() * 0.45).min(320.0);
                ScrollArea::vertical().max_height(alto).show(ui, |ui| {
                    for c in posibles {
                        if ui.add(ItemMenu::nuevo(c.as_str())).clicked() {
                            r.carpeta = c;
                        }
                    }
                });
            });
            let ancho = elegir.rect.width();
            if (ancho - boton).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(id, ancho));
                ui.ctx()
                    .request_discard("se midió el botón de las carpetas");
            }
        });
    });
    if !con_error {
        ui.add_space(6.0);
        ui.add(chica(donde));
    }
}

// ----------------------------------------------------------------- problemas

fn lista_de_problemas(ui: &Ui, problemas: &[Problemas], texto: &str, luego: &Luego) -> bool {
    /// Un renglón de la lista. Todos miden lo mismo.
    enum Renglon<'a> {
        Que(&'a Problemas),
        Hacer(&'a str),
        Archivo(&'a (String, String)),
        Nada,
    }
    const ALTO: f32 = 26.0;
    let mut renglones = Vec::new();
    for p in problemas {
        if !renglones.is_empty() {
            renglones.push(Renglon::Nada);
        }
        renglones.push(Renglon::Que(p));
        renglones.extend(p.clase.que_hacer().map(Renglon::Hacer));
        renglones.extend(p.archivos.iter().map(Renglon::Archivo));
    }
    let r = Dialogo::nuevo("Lo que no se pudo mover", "Copiar la lista")
        .cancelar("Cerrar")
        .ancho(560.0)
        .mostrar_con(ui.ctx(), "problemas", |ui| {
            ui.add_space(14.0);
            let alto = (renglones.len() as f32 * ALTO).min(alto_comodo(ui, 380.0));
            ScrollArea::vertical()
                .id_salt("problemas")
                .max_height(alto)
                .show_rows(ui, ALTO, renglones.len(), |ui, rango| {
                    let ancho = ui.available_width() - 10.0;
                    for r in &renglones[rango] {
                        let layout = Layout::left_to_right(Align::Center);
                        ui.allocate_ui_with_layout(vec2(ancho, ALTO), layout, |ui| {
                            ui.set_height(ALTO);
                            ui.set_width(ancho);
                            match r {
                                Renglon::Que(p) => {
                                    let cuantos = p.clase.contar(p.archivos.len());
                                    ui.add(fuerte(cuantos).una_linea());
                                }
                                Renglon::Hacer(que) => {
                                    ui.add(chica(*que).una_linea());
                                }
                                Renglon::Archivo((nombre, detalle)) if detalle.is_empty() => {
                                    ui.add(Nombre::nuevo(nombre).letra(Letra::Chica));
                                }
                                Renglon::Archivo((nombre, detalle)) => {
                                    let t = Texto::nuevo(format!("{nombre}: {detalle}"));
                                    ui.add(t.letra(Letra::Chica).una_linea());
                                }
                                Renglon::Nada => {}
                            }
                        });
                    }
                });
        });
    if r == Some(Respuesta::Confirmar) {
        luego.copiar(ui, texto.to_string());
    }
    r.is_none()
}

// ----------------------------------------------------------------- apartadas

fn apartadas(ui: &Ui, m: &Modelo, luego: &Luego) -> bool {
    /// Un archivo: cómo se llama y cuál queda en su lugar.
    const ALTO: f32 = 58.0;
    let lista = &m.copias().apartadas;
    if lista.is_empty() || m.operacion().is_some() {
        return false;
    }
    let (n, bytes) = m.copias().ocupan();
    let (texto, boton) = if m.hay_papelera() {
        (
            "De cada una queda otra idéntica: lo compruebo antes de mandarla. Desde la Papelera \
             las podés recuperar, y el lugar se libera cuando la vacíes.",
            "Mandar a la Papelera",
        )
    } else {
        (
            "De cada una quedó otra idéntica en su lugar. Si no las necesitás, borralas vos.",
            "Abrir la carpeta",
        )
    };
    let r = Dialogo::nuevo(
        format!(
            "{}, {}",
            plural(n, "copia apartada", "copias apartadas"),
            tamano(bytes)
        ),
        boton,
    )
    .texto(texto)
    .cancelar("Dejarlas")
    .ancho(620.0)
    .mostrar_con(ui.ctx(), "apartadas", |ui| {
        ui.add_space(14.0);
        let alto = (lista.len() as f32 * ALTO).min(alto_comodo(ui, 360.0));
        ScrollArea::vertical()
            .id_salt("apartadas")
            .max_height(alto)
            .show_rows(ui, ALTO, lista.len(), |ui, rango| {
                ui.set_max_width(ui.available_width() - 14.0);
                ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                for a in &lista[rango] {
                    ui.push_id(&a.ruta, |ui| una_apartada(ui, m, a, ALTO, luego));
                }
            });
    });
    if r == Some(Respuesta::Confirmar) {
        if m.hay_papelera() {
            luego.hacer(|m| m.mandar_a_la_papelera());
        } else if let Some(c) = lista[0].ruta.parent() {
            let carpeta = c.to_path_buf();
            luego.hacer(move |m| m.abrir_afuera(&carpeta));
        }
    }
    r.is_none()
}

fn una_apartada(ui: &mut Ui, m: &Modelo, a: &Apartada, alto: f32, luego: &Luego) {
    let nombre = nombre_de(&a.ruta);
    let queda = format!("Queda {}", m.ruta_legible(&a.igual_a));
    extremos(
        ui,
        alto - 1.0,
        |ui| {
            let ancho = ui.available_width();
            ui.allocate_ui_with_layout(vec2(ancho, 40.0), Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(Nombre::nuevo(nombre));
                ui.add(Nombre::nuevo(&queda).letra(Letra::Chica).suave());
            });
        },
        |ui| {
            let ver = BotonIcono::nuevo(Icono::MostrarEnCarpeta, "Mostrar en su carpeta");
            if ui.add(ver.chico().suave()).clicked() {
                let ruta = a.ruta.clone();
                luego.hacer(move |m| m.mostrar_en_carpeta(&ruta));
            }
        },
    );
    linea(ui);
}
