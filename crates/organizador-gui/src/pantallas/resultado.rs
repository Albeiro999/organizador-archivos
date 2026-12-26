//! Una carpeta que se acaba de ordenar, o que ya estaba en orden.

use eframe::egui::{pos2, vec2, Rect, ScrollArea, Ui};
use organizador_core::categorias::CARPETAS;
use organizador_core::historial::Corte;
use organizador_core::nucleo::Modo;
use organizador_core::textos::{miles, plural, segun};

use super::aparte::Aparte;
use super::lugar::{abajo, cabecera, en, linea, pie, Marco};
use super::ordenar::{ancho_de_carpetas, renglones_quietos};
use super::{Luego, Pantallas};
use crate::modelo::hecho::{Destino, Hecho};
use crate::modelo::pestana::Pestana;
use crate::modelo::{Modelo, Seccion};
use crate::textos;
use crate::ui::{
    Aviso, Boton, BotonPrincipal, Enlace, FilaCarpeta, Grupo, Icono, Invitacion, Texto, Tono,
};
use crate::vista::Quietos;

/// Con menos que esto, lo que hay que decir va debajo de las carpetas.
const DOS_COLUMNAS: f32 = 820.0;
/// Un texto más ancho cuesta leerlo.
const RENGLON: f32 = 560.0;

/// Lo que pasó al ordenar.
pub(super) fn mostrar(
    ui: &mut Ui,
    v: &mut Pantallas,
    m: &Modelo,
    p: &Pestana,
    lugar: &Marco,
    luego: &Luego,
) {
    let Some(h) = &p.hecho else { return };
    let hoja = lugar.hoja;
    // En una ventana baja con la letra grande, lo que importa es que se vea qué se puede hacer.
    let baja = hoja.height() < 300.0;
    let zona = Rect::from_min_max(
        hoja.min + vec2(26.0, if baja { 14.0 } else { 22.0 }),
        hoja.max - vec2(26.0, 0.0),
    );
    let mut titulo = textos::hecho(h, &p.nombre);
    if baja && h.completo() {
        titulo.bajada.clear();
    }
    let fin = cabecera(ui, zona, &titulo, |ui| {
        if h.ids.is_empty() {
            return;
        }
        // Con varias a la vez, el que deshace todo está al lado de lo que las cuenta.
        let varias = h.otras.iter().any(|o| !o.ids.is_empty());
        let texto = if varias {
            "Deshacer solo esta"
        } else {
            "Deshacer"
        };
        let deshacer = Boton::nuevo(texto).icono(Icono::Deshacer);
        if ui.add_enabled(m.operacion().is_none(), deshacer).clicked() {
            let ids = h.ids.clone();
            luego.hacer(move |m| m.pedir_deshacer(ids));
        }
    });
    let cuerpo = if baja {
        hoja.with_min_y(fin + 10.0)
    } else {
        hoja.with_min_y((fin + 20.0).max(hoja.top() + 98.0))
    };
    if h.destinos.is_empty() {
        let zona = cuerpo.shrink2(vec2(26.0, 0.0));
        let zona = zona.with_max_x(zona.right().min(zona.left() + RENGLON));
        en(ui, zona, abajo(), |ui| {
            ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| bloques(ui, v, m, p, Some(h), &h.quietos, luego));
        });
    } else if cuerpo.width() >= DOS_COLUMNAS {
        let ancho = ancho_de_carpetas(cuerpo.width());
        let izquierda = cuerpo.with_max_x(cuerpo.left() + ancho);
        carpetas(ui, v, p, &h.destinos, izquierda, luego);
        let derecha = Rect::from_min_max(
            pos2(izquierda.right() + 22.0, cuerpo.top() + 4.0),
            cuerpo.max - vec2(20.0, 0.0),
        );
        en(ui, derecha, abajo(), |ui| {
            ScrollArea::vertical()
                .id_salt(("bloques", p.id))
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.set_max_width((ui.available_width() - 6.0).min(RENGLON));
                    bloques(ui, v, m, p, Some(h), &h.quietos, luego);
                    ui.add_space(24.0);
                });
        });
    } else {
        // Primero lo que hay que decir: las carpetas ya se vieron mientras se ordenaba.
        let zona = cuerpo.shrink2(vec2(26.0, 0.0));
        let mut alto = 0.0;
        en(ui, zona, abajo(), |ui| {
            // En la ventana más chica no siempre entra, y no puede taparle los botones de abajo.
            let r = ScrollArea::vertical()
                .id_salt(("bloques", p.id))
                .min_scrolled_height(0.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    bloques(ui, v, m, p, Some(h), &h.quietos, luego);
                });
            alto = zona.top() + r.content_size.y + 12.0;
        });
        if cuerpo.bottom() - alto > 60.0 {
            carpetas(ui, v, p, &h.destinos, cuerpo.with_min_y(alto), luego);
        }
    }
    al_pie(ui, m, p, h, lugar.pie, luego);
}

/// Las carpetas donde quedó cada cosa. Al apretar una, se abre.
fn carpetas(
    ui: &mut Ui,
    v: &mut Pantallas,
    p: &Pestana,
    destinos: &[Destino],
    zona: Rect,
    luego: &Luego,
) {
    let grupos = destinos
        .iter()
        .map(|d| Grupo::mezclado(d.nombre.as_str(), d.mezcla.iter().copied()))
        .collect();
    let mosaico = v.ordenar.mosaico(ui, p, grupos);
    mosaico.vista(ui, true);
    let mosaico = mosaico.clone();
    let mut zonas = vec![Rect::NOTHING; destinos.len()];
    en(ui, zona, abajo(), |ui| {
        ui.shrink_clip_rect(zona);
        let dentro = zona.shrink2(vec2(14.0, 0.0)).with_max_x(zona.right() - 2.0);
        en(ui, dentro, abajo(), |ui| {
            ScrollArea::vertical()
                .id_salt(("carpetas", p.id))
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 12.0);
                    ui.add_space(6.0);
                    for (i, d) in destinos.iter().enumerate() {
                        let cuantos = textos::en_destino(d);
                        let r = FilaCarpeta::nueva(&d.nombre, cuantos).mostrar(ui);
                        zonas[i] = r.zona;
                        if r.fila.clicked() {
                            let ruta = p.ruta.join(&d.nombre);
                            luego.hacer(move |m| m.abrir_afuera(&ruta));
                        }
                        r.fila.on_hover_text(format!("Abrir {}", d.nombre));
                    }
                    ui.add_space(12.0);
                });
        });
        mosaico.pintar(ui, zona, &zonas);
    });
}

/// Lo que hay que decir, de lo más a lo menos importante.
fn bloques(
    ui: &mut Ui,
    v: &mut Pantallas,
    m: &Modelo,
    p: &Pestana,
    h: Option<&Hecho>,
    quietos: &[Quietos],
    luego: &Luego,
) {
    let mut primero = true;
    let mut aire = |ui: &mut Ui, cuanto: f32| {
        if !std::mem::take(&mut primero) {
            ui.add_space(cuanto);
        }
    };
    if let Some(h) = h {
        for problema in h.problemas.iter().take(3) {
            aire(ui, 10.0);
            let n = problema.archivos.len();
            let mut aviso = Aviso::nuevo(Tono::Mal, problema.clase.contar(n));
            if let Some(que) = problema.clase.que_hacer() {
                aviso = aviso.detalle(que);
            }
            aviso.mostrar(ui, |_| {});
        }
        if !h.problemas.is_empty() || h.corte.is_some() || h.total() == 0 {
            aire(ui, 14.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                // Si lo que había ya no estaba, no hay nada que intentar otra vez.
                let texto = if h.completo() {
                    "Mirar de nuevo"
                } else {
                    "Volver a intentar"
                };
                if ui.add(Boton::nuevo(texto)).clicked() {
                    luego.hacer(|m| m.actualizar());
                }
                if !h.problemas.is_empty()
                    && ui
                        .add(Boton::nuevo(textos::ver_cuales(h.fallidos())))
                        .clicked()
                {
                    v.aparte = Some(Aparte::problemas(h));
                }
            });
        } else if p.se_puede_ordenar() {
            aire(ui, 10.0);
            let n = p.cuenta().total();
            let texto = format!(
                "Hay {} más",
                plural(n, "archivo suelto", "archivos sueltos")
            );
            Aviso::nuevo(Tono::Nota, texto).mostrar(ui, |ui| {
                if ui.add(Boton::nuevo("Ver").chico()).clicked() {
                    luego.hacer(|m| m.actualizar());
                }
            });
        }
        for DeOtras { tono, texto, boton } in de_las_otras(m, h) {
            aire(ui, 10.0);
            let mut aviso = Aviso::nuevo(tono, texto.titulo);
            if !texto.bajada.is_empty() {
                aviso = aviso.detalle(texto.bajada);
            }
            aviso.mostrar(ui, |ui| {
                let Some((dice, que)) = boton else { return };
                let boton = Boton::nuevo(dice).chico();
                if ui.add_enabled(m.operacion().is_none(), boton).clicked() {
                    luego.hacer(move |m| match que {
                        AlTocar::Deshacer(ids) => m.pedir_deshacer(ids),
                        AlTocar::Ver(i) => m.mostrar(Some(i)),
                    });
                }
            });
        }
        // Con el disco desconectado o algo a medias no es momento de ofrecer nada.
        if matches!(h.corte, Some((Corte::Interrumpida, _))) || h.total() == 0 {
            return;
        }
    }
    if m.automatico().disponible {
        aire(ui, 24.0);
        que_siga_asi(ui, m, p, luego);
    }
    if h.is_some_and(|h| h.archivos > 1) {
        aire(ui, 24.0);
        ui.add(Texto::seccion("¿Adónde fue cada uno?"));
        ui.add_space(6.0);
        let texto = "Buscalo por su nombre. Si preferís que alguno siga donde estaba, desde ahí \
                     lo devolvés sin deshacer lo demás.";
        ui.add(Texto::parrafo(texto).suave());
        ui.add_space(10.0);
        if ui.add(Enlace::nuevo("Buscar un archivo")).clicked() {
            v.ir_al_buscador = true;
        }
    }
    let n: usize = quietos.iter().map(|q| q.rutas.len()).sum();
    if n > 0 {
        aire(ui, 24.0);
        linea(ui);
        ui.add_space(18.0);
        let titulo = if h.is_some() {
            format!(
                "{} donde {}",
                segun(
                    n,
                    "1 archivo se quedó",
                    &format!("{} se quedaron", plural(n, "archivo", "archivos"))
                ),
                segun(n, "estaba", "estaban")
            )
        } else {
            "Lo que conviene dejar suelto".to_string()
        };
        ui.add(Texto::seccion(titulo));
        ui.add_space(6.0);
        ui.add(Texto::parrafo(textos::quietos(quietos)).suave());
        ui.add_space(10.0);
        if ui.add(Enlace::nuevo(textos::ver_cuales(n))).clicked() {
            v.aparte = Some(Aparte::Quietos {
                ordenada: h.is_some(),
                raiz: p.ruta.clone(),
                renglones: renglones_quietos(quietos),
                quietos: quietos.to_vec(),
            });
        }
    }
}

/// Un aviso sobre las otras carpetas que se ordenaron a la vez.
struct DeOtras {
    tono: Tono,
    texto: textos::Titulo,
    boton: Option<(String, AlTocar)>,
}

/// Lo que hace su botón.
enum AlTocar {
    Deshacer(Vec<String>),
    Ver(usize),
}

/// En cuáles algo salió mal, y cuánto fue en total.
fn de_las_otras(m: &Modelo, h: &Hecho) -> Vec<DeOtras> {
    let aviso = |tono, titulo, bajada, boton| DeOtras {
        tono,
        texto: textos::Titulo { titulo, bajada },
        boton,
    };
    let mut avisos = Vec::new();
    for o in &h.otras {
        // Lo que se ve al ir: puede haber cambiado desde entonces.
        let abiertas = m.pestanas().iter().enumerate();
        let suya = abiertas
            .filter(|(_, p)| p.id == o.pestana)
            .find_map(|(i, p)| Some((i, p.hecho.as_ref()?)));
        let Some((i, suyo)) = suya else { continue };
        if let Some(titulo) = textos::problema_en_otra(suyo, &o.nombre) {
            let ver = (format!("Ver {}", o.nombre), AlTocar::Ver(i));
            avisos.push(aviso(Tono::Mal, titulo, String::new(), Some(ver)));
        }
    }
    let sin_llegar = textos::sin_llegar(&h.otras).unwrap_or_default();
    if let Some(titulo) = textos::otras_ordenadas(Some(h), &h.otras) {
        let con_algo = h.otras.iter().filter(|o| !o.ids.is_empty());
        let dice = match con_algo.count() + usize::from(!h.ids.is_empty()) {
            1 => "Deshacer".to_string(),
            n => format!("Deshacer las {} carpetas", miles(n)),
        };
        let ids = h.otras.iter().flat_map(|o| &o.ids).chain(&h.ids);
        let deshacer = AlTocar::Deshacer(ids.cloned().collect());
        avisos.push(aviso(
            Tono::Bien,
            titulo,
            sin_llegar,
            Some((dice, deshacer)),
        ));
    } else if !sin_llegar.is_empty() {
        avisos.push(aviso(Tono::Nota, sin_llegar, String::new(), None));
    }
    avisos
}

/// Ofrecer que se mantenga ordenada sola, o contar que ya es así.
fn que_siga_asi(ui: &mut Ui, m: &Modelo, p: &Pestana, luego: &Luego) {
    let nombre = &p.nombre;
    if m.automatico().cuida(&p.ruta) {
        let titulo = format!("{nombre} está en automático");
        Aviso::nuevo(Tono::Bien, titulo).mostrar(ui, |ui| {
            if ui.add(Boton::nuevo("Cambiar cómo").chico()).clicked() {
                luego.hacer(|m| m.ir_a(Seccion::Automatico));
            }
        });
        return;
    }
    // Si ya la tuvo prendida, vuelve como estaba.
    let espera = m.automatico().de(&p.ruta).map(|v| v.espera);
    let r = Invitacion::nueva(
        "Que no se vuelva a desordenar",
        format!(
            "Puedo ir ordenando lo que quede suelto en {nombre}. {}",
            textos::cuanto_espero(espera.unwrap_or_default())
        ),
        "Poner en automático",
    )
    .mostrar(ui);
    if r.is_some() {
        let ruta = p.ruta.clone();
        luego.hacer(move |m| m.mantener_ordenada(&ruta));
    }
}

fn al_pie(ui: &mut Ui, m: &Modelo, p: &Pestana, h: &Hecho, zona: Rect, luego: &Luego) {
    let frase = if h.ids.is_empty() { "" } else { textos::pie(p) };
    pie(ui, zona, frase, |ui| {
        abrir_carpeta(ui, p, luego);
        // La que sigue, si hay otra abierta con algo para ordenar.
        let i = m
            .pestanas()
            .iter()
            .position(|x| x.id != p.id && x.hecho.is_none() && x.se_puede_ordenar());
        if let Some(i) = i {
            let texto = format!("Seguir con {}", m.pestanas()[i].nombre);
            if ui.add(Boton::nuevo(texto)).clicked() {
                luego.hacer(move |m| m.mostrar(Some(i)));
            }
        }
    });
}

fn abrir_carpeta(ui: &mut Ui, p: &Pestana, luego: &Luego) {
    let texto = format!("Abrir {}", p.nombre);
    if ui.add(BotonPrincipal::nuevo(texto)).clicked() {
        let ruta = p.ruta.clone();
        luego.hacer(move |m| m.abrir_afuera(&ruta));
    }
}

/// No hay nada suelto.
pub(super) fn en_orden(
    ui: &mut Ui,
    v: &mut Pantallas,
    m: &Modelo,
    p: &Pestana,
    cuerpo: Rect,
    luego: &Luego,
) {
    let Some(x) = p.vista().cloned() else { return };
    let zona = cuerpo.shrink2(vec2(26.0, 0.0));
    let zona = zona.with_max_x(zona.right().min(zona.left() + RENGLON));
    en(ui, zona, abajo(), |ui| {
        ScrollArea::vertical()
            .id_salt(("en orden", p.id))
            .auto_shrink(false)
            .show(ui, |ui| {
                if p.mejorables() > 0 {
                    Aviso::nuevo(Tono::Nota, textos::mejorables(p.mejorables())).mostrar(ui, |ui| {
                        if ui.add(Boton::nuevo("Mandarlos ahí").chico()).clicked() {
                            luego.hacer(|m| {
                                m.reacomodar(organizador_core::nucleo::Reacomodar::Otros)
                            });
                        }
                    });
                    ui.add_space(16.0);
                }
                if x.ya_estan() > 0 {
                    Aviso::nuevo(Tono::Nota, "¿Preferís ordenarlos por fecha?")
                        .detalle("Van a una carpeta por año, y adentro cada mes.")
                        .mostrar(ui, |ui| {
                            let boton = Boton::nuevo("Ver cómo quedaría")
                                .nombre("Ver cómo quedaría por fecha")
                                .chico();
                            if ui.add(boton).clicked() {
                                luego.hacer(|m| m.cambiar_preferencias(|p| p.modo = Modo::Fecha));
                            }
                        });
                    ui.add_space(16.0);
                }
                let sueltas = x.plan.carpetas_sueltas;
                // En la que se llama Carpetas ya están juntas.
                let juntas = p.preferencias.juntar_carpetas || p.nombre == CARPETAS;
                if sueltas > 1 && !juntas {
                    Aviso::nuevo(Tono::Nota, "¿También querés juntar tus carpetas?")
                        .detalle("Van enteras a una que se llama Carpetas. No se toca lo que tienen adentro.")
                        .mostrar(ui, |ui| {
                            if ui.add(Boton::nuevo("Ver cómo quedaría").chico()).clicked() {
                                luego.hacer(|m| {
                                    m.cambiar_preferencias(|p| p.juntar_carpetas = true)
                                });
                            }
                        });
                    ui.add_space(16.0);
                }
                bloques(ui, v, m, p, None, &x.quietos, luego);
                ui.add_space(24.0);
            });
    });
}

pub(super) fn pie_en_orden(ui: &mut Ui, _m: &Modelo, p: &Pestana, zona: Rect, luego: &Luego) {
    pie(ui, zona, "", |ui| abrir_carpeta(ui, p, luego));
}
