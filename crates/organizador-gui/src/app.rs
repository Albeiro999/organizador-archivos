//! La aplicación egui: ventana, barra lateral, diálogos de confirmación.
//!
//! Las pantallas están en [`crate::ordenar`] y [`crate::historial`]; el estado
//! y los hilos, en [`crate::modelo`].
//!
//! # Variables de entorno de depuración (solo para sacar capturas)
//!
//! - `ORGANIZADOR_DEMO_VISTA=historial`: abre en el historial.
//! - `ORGANIZADOR_DEMO_TEMA=claro|oscuro`: fuerza el tema (no se guarda).
//! - `ORGANIZADOR_DEMO_MODAL=confirmar|deshacer`: abre ese diálogo al iniciar.
//! - `ORGANIZADOR_DEMO_BUSCAR=texto`: escribe ese texto en el buscador.
//! - `ORGANIZADOR_DEMO_ARRASTRE=1`: muestra el realce de "soltar carpetas".
//! - `ORGANIZADOR_DEMO_ORDENAR=1`: ordena solo apenas está lista la vista previa.
//! - `ORGANIZADOR_DEMO_TAM=900x600`: tamaño inicial de la ventana (lo lee `main`).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Margin, Order, Pos2, Rect,
    Sense, Stroke, Theme, ThemePreference, Vec2,
};

use crate::config::{Config, PrefTema};
use crate::iconos::{self, Icono};
use crate::modelo::{Despertar, Fase, Modelo};
use crate::resumen::{ClaveGrupo, Listado, Vista};
use crate::tema;
use crate::widgets::{self, paleta};

/// Pantalla visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pantalla {
    /// Carpetas, opciones y vista previa.
    Ordenar,
    /// Operaciones anteriores.
    Historial,
}

/// Diálogo de confirmación abierto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dialogo {
    /// Confirmar "Ordenar N archivos".
    Ordenar,
    /// Confirmar deshacer una operación del historial.
    Deshacer {
        /// ID de la operación.
        id: String,
        /// Carpeta que se había ordenado.
        carpeta: String,
        /// Archivos que se devuelven.
        cantidad: usize,
        /// Fecha legible.
        fecha: String,
    },
}

/// Lista ya filtrada, guardada hasta que cambie algo.
pub(crate) struct CacheListado {
    pub vista: Arc<Vista>,
    pub consulta: String,
    pub categoria: Option<String>,
    pub colapsados: u32,
    pub listado: Listado,
}

/// La aplicación.
pub struct App {
    pub(crate) m: Modelo,
    pub(crate) pantalla: Pantalla,
    pub(crate) busqueda: String,
    pub(crate) filtro_cat: Option<String>,
    pub(crate) colapsados: HashSet<ClaveGrupo>,
    pub(crate) version_colapsados: u32,
    pub(crate) cache: Option<CacheListado>,
    pub(crate) dialogo: Option<Dialogo>,
    pub(crate) accesos: Vec<(&'static str, PathBuf)>,
    pub(crate) arrastrando: bool,
    pub(crate) chips_abiertos: bool,
    tema_aplicado: Option<(PrefTema, Option<Theme>)>,
    tema_demo: Option<Theme>,
    demo_ordenar: bool,
}

fn entorno(nombre: &str) -> Option<String> {
    std::env::var(nombre).ok().filter(|v| !v.is_empty())
}

impl App {
    /// Crea la app; `carpetas` son las que llegaron como argumentos del programa.
    pub fn nueva(cc: &eframe::CreationContext<'_>, carpetas: Vec<PathBuf>) -> App {
        tema::aplicar(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();
        let despertar: Despertar = Arc::new(move || ctx.request_repaint());
        let ruta_config = Config::ruta_por_defecto();
        let config = ruta_config
            .as_deref()
            .map(Config::cargar)
            .unwrap_or_default();
        let mut m = Modelo::nuevo(config, ruta_config, despertar);
        let mut rechazadas = Vec::new();
        for c in carpetas {
            if let Err(e) = m.agregar_carpeta(c) {
                if e != "Esa carpeta ya está en la lista." {
                    rechazadas.push(e);
                }
            }
        }
        m.pedir_historial();
        let mut app = App::con_modelo(m);
        if !rechazadas.is_empty() {
            app.m.aviso = Some(crate::modelo::Aviso {
                tipo: crate::modelo::TipoAviso::Error,
                titulo: "No se pudieron agregar algunas carpetas.".into(),
                detalles: rechazadas,
                deshacer: Vec::new(),
            });
        }
        app.leer_demo();
        app
    }

    fn con_modelo(m: Modelo) -> App {
        let accesos = [
            ("Descargas", dirs::download_dir()),
            ("Escritorio", dirs::desktop_dir()),
            ("Documentos", dirs::document_dir()),
            ("Imágenes", dirs::picture_dir()),
        ]
        .into_iter()
        .filter_map(|(n, d)| d.filter(|d| d.is_dir()).map(|d| (n, d)))
        .collect();
        App {
            m,
            pantalla: Pantalla::Ordenar,
            busqueda: String::new(),
            filtro_cat: None,
            colapsados: HashSet::new(),
            version_colapsados: 0,
            cache: None,
            dialogo: None,
            accesos,
            arrastrando: false,
            chips_abiertos: false,
            tema_aplicado: None,
            tema_demo: None,
            demo_ordenar: false,
        }
    }

    fn leer_demo(&mut self) {
        if entorno("ORGANIZADOR_DEMO_VISTA").as_deref() == Some("historial") {
            self.pantalla = Pantalla::Historial;
        }
        self.tema_demo = match entorno("ORGANIZADOR_DEMO_TEMA").as_deref() {
            Some("claro") => Some(Theme::Light),
            Some("oscuro") => Some(Theme::Dark),
            _ => None,
        };
        match entorno("ORGANIZADOR_DEMO_MODAL").as_deref() {
            Some("confirmar") => self.dialogo = Some(Dialogo::Ordenar),
            Some("deshacer") => {
                self.dialogo = Some(Dialogo::Deshacer {
                    id: String::new(),
                    carpeta: "Descargas".into(),
                    cantidad: 38,
                    fecha: "02/12/2026 14:30".into(),
                })
            }
            _ => {}
        }
        if let Some(t) = entorno("ORGANIZADOR_DEMO_BUSCAR") {
            self.busqueda = t;
        }
        self.arrastrando = entorno("ORGANIZADOR_DEMO_ARRASTRE").is_some();
        self.demo_ordenar = entorno("ORGANIZADOR_DEMO_ORDENAR").is_some();
    }

    /// Cambia de pantalla (al abrir el historial lo vuelve a leer).
    pub(crate) fn ir_a(&mut self, pantalla: Pantalla) {
        if self.pantalla != pantalla {
            self.pantalla = pantalla;
            if pantalla == Pantalla::Historial {
                self.m.pedir_historial();
            }
        }
    }

    /// Lista filtrada actual (la recalcula solo si cambió algo).
    pub(crate) fn listado(&mut self) -> Option<(Arc<Vista>, &Listado)> {
        let vista = self.m.vista.clone()?;
        let valido = self.cache.as_ref().is_some_and(|c| {
            Arc::ptr_eq(&c.vista, &vista)
                && c.consulta == self.busqueda
                && c.categoria == self.filtro_cat
                && c.colapsados == self.version_colapsados
        });
        if !valido {
            let listado = Listado::construir(
                &vista,
                &self.busqueda,
                self.filtro_cat.as_deref(),
                &self.colapsados,
            );
            self.cache = Some(CacheListado {
                vista: vista.clone(),
                consulta: self.busqueda.clone(),
                categoria: self.filtro_cat.clone(),
                colapsados: self.version_colapsados,
                listado,
            });
        }
        self.cache.as_ref().map(|c| (vista, &c.listado))
    }

    fn entradas(&mut self, ctx: &egui::Context) {
        let (sobre, soltados) = ctx.input(|i| {
            (
                !i.raw.hovered_files.is_empty(),
                i.raw
                    .dropped_files
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    .collect::<Vec<_>>(),
            )
        });
        if entorno("ORGANIZADOR_DEMO_ARRASTRE").is_none() {
            self.arrastrando = sobre;
        }
        if !soltados.is_empty() {
            let mut errores = Vec::new();
            for ruta in soltados {
                if let Err(e) = self.m.agregar_carpeta(ruta) {
                    errores.push(e);
                }
            }
            if !errores.is_empty() {
                self.m.aviso = Some(crate::modelo::Aviso {
                    tipo: crate::modelo::TipoAviso::Error,
                    titulo: "No se pudieron agregar algunas carpetas.".into(),
                    detalles: errores,
                    deshacer: Vec::new(),
                });
            }
            self.pantalla = Pantalla::Ordenar;
        }
    }

    fn aplicar_tema(&mut self, ctx: &egui::Context) {
        let clave = (self.m.tema, self.tema_demo);
        if self.tema_aplicado == Some(clave) {
            return;
        }
        self.tema_aplicado = Some(clave);
        ctx.set_theme(match (self.tema_demo, self.m.tema) {
            (Some(t), _) => ThemePreference::from(t),
            (None, PrefTema::Sistema) => ThemePreference::System,
            (None, PrefTema::Claro) => ThemePreference::Light,
            (None, PrefTema::Oscuro) => ThemePreference::Dark,
        });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.aplicar_tema(ctx);
        self.entradas(ctx);
        if let Some(espera) = self.m.tick() {
            ctx.request_repaint_after(espera);
        }
        if self.m.calculando || self.m.fase != Fase::Libre {
            ctx.request_repaint(); // animaciones de espera
        }
        if self.demo_ordenar && self.m.puede_ordenar() && !self.m.calculando {
            self.demo_ordenar = false;
            self.m.ordenar();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let p = paleta(ui);
        let compacta = ui.ctx().content_rect().width() < 1000.0;
        egui::Panel::left("barra")
            .exact_size(if compacta { 72.0 } else { tema::ANCHO_BARRA })
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(p.barra)
                    .stroke(Stroke::new(1.0, p.borde))
                    .inner_margin(Margin::symmetric(if compacta { 12 } else { 14 }, 18)),
            )
            .show(ui, |ui| self.barra_lateral(ui, compacta));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.fondo)
                    .inner_margin(Margin::same(24)),
            )
            .show(ui, |ui| match self.pantalla {
                Pantalla::Ordenar => self.pantalla_ordenar(ui),
                Pantalla::Historial => self.pantalla_historial(ui),
            });
        self.dialogos(ui.ctx());
        if self.arrastrando {
            self.realce_arrastre(ui.ctx());
        }
    }
}

// ---------------------------------------------------------------- barra lateral

impl App {
    fn barra_lateral(&mut self, ui: &mut egui::Ui, compacta: bool) {
        let p = paleta(ui);
        // Marca
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(11), p.acento);
            iconos::dibujar(
                ui.painter(),
                Icono::CarpetaLlena,
                rect.center(),
                22.0,
                p.sobre_acento,
            );
            if !compacta {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(egui::RichText::new("Organizador").size(17.0).color(p.texto));
                    ui.label(
                        egui::RichText::new("de archivos")
                            .size(13.0)
                            .color(p.texto_suave),
                    );
                });
            }
        });
        ui.add_space(22.0);
        let pantallas = [
            (Pantalla::Ordenar, Icono::Cuadricula, "Ordenar"),
            (Pantalla::Historial, Icono::Reloj, "Historial"),
        ];
        for (pant, icono, texto) in pantallas {
            if item_nav(ui, icono, texto, self.pantalla == pant, compacta).clicked() {
                self.ir_a(pant);
            }
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            self.selector_tema(ui, compacta);
        });
    }

    fn selector_tema(&mut self, ui: &mut egui::Ui, compacta: bool) {
        let p = paleta(ui);
        let opciones = [
            (PrefTema::Sistema, Icono::Monitor, "Según el sistema"),
            (PrefTema::Claro, Icono::Sol, "Tema claro"),
            (PrefTema::Oscuro, Icono::Luna, "Tema oscuro"),
        ];
        if compacta {
            // un solo botón que va rotando
            let actual = opciones
                .iter()
                .position(|o| o.0 == self.m.tema)
                .unwrap_or(0);
            let (icono, ayuda) = (opciones[actual].1, opciones[actual].2);
            if widgets::boton_icono(ui, icono, 44.0, &format!("{ayuda} (tocá para cambiar)"))
                .clicked()
            {
                self.m.set_tema(opciones[(actual + 1) % 3].0);
            }
            return;
        }
        let ancho = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ancho, 38.0), Sense::hover());
        ui.painter().rect(
            rect,
            CornerRadius::same(tema::RADIO_BOTON + 1),
            p.campo,
            Stroke::new(1.0, p.borde),
            egui::StrokeKind::Inside,
        );
        let w = (ancho - 8.0) / 3.0;
        for (i, (valor, icono, ayuda)) in opciones.into_iter().enumerate() {
            let celda = Rect::from_min_size(
                Pos2::new(rect.left() + 4.0 + w * i as f32, rect.top() + 4.0),
                Vec2::new(w, 30.0),
            );
            let r = ui
                .interact(celda, ui.scope_id().with(("tema", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(ayuda);
            let elegido = self.m.tema == valor;
            if elegido {
                ui.painter().rect(
                    celda,
                    CornerRadius::same(tema::RADIO_BOTON - 3),
                    p.acento_suave,
                    Stroke::new(1.0, p.acento),
                    egui::StrokeKind::Inside,
                );
            } else if r.hovered() {
                ui.painter().rect_filled(
                    celda,
                    CornerRadius::same(tema::RADIO_BOTON - 3),
                    p.tarjeta_suave,
                );
            }
            let color = if elegido {
                p.acento_texto
            } else {
                p.texto_suave
            };
            iconos::dibujar(ui.painter(), icono, celda.center(), 17.0, color);
            if r.clicked() {
                self.m.set_tema(valor);
            }
        }
        ui.label(egui::RichText::new("Tema").size(13.0).color(p.texto_suave));
    }
}

fn item_nav(
    ui: &mut egui::Ui,
    icono: Icono,
    texto: &str,
    elegido: bool,
    compacta: bool,
) -> egui::Response {
    let p = paleta(ui);
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
    let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
    if elegido {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(11), p.acento_suave);
    } else if r.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(11), p.tarjeta_suave);
    }
    let color = if elegido {
        p.acento_texto
    } else if r.hovered() {
        p.texto
    } else {
        p.texto_suave
    };
    if compacta {
        iconos::dibujar(ui.painter(), icono, rect.center(), 22.0, color);
        return r.on_hover_text(texto);
    }
    iconos::dibujar(
        ui.painter(),
        icono,
        Pos2::new(rect.left() + 24.0, rect.center().y),
        21.0,
        color,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 46.0, rect.center().y),
        Align2::LEFT_CENTER,
        texto,
        FontId::proportional(16.0),
        color,
    );
    r
}

// ---------------------------------------------------------------------- diálogos

impl App {
    fn dialogos(&mut self, ctx: &egui::Context) {
        let Some(dialogo) = self.dialogo.clone() else {
            return;
        };
        let p = tema::paleta(ctx.global_style().visuals.dark_mode);
        let marco = egui::Frame::new()
            .fill(p.tarjeta)
            .stroke(Stroke::new(1.0, p.borde))
            .corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::same(26))
            .shadow(ctx.global_style().visuals.window_shadow);
        let respuesta = egui::Modal::new(Id::unique("dialogo"))
            .frame(marco)
            .backdrop_color(Color32::from_black_alpha(
                if p.fondo == tema::OSCURO.fondo {
                    170
                } else {
                    90
                },
            ))
            .show(ctx, |ui| {
                ui.set_width(440.0);
                match &dialogo {
                    Dialogo::Ordenar => self.contenido_confirmar_ordenar(ui),
                    Dialogo::Deshacer {
                        carpeta,
                        cantidad,
                        fecha,
                        id,
                    } => self.contenido_confirmar_deshacer(ui, id, carpeta, *cantidad, fecha),
                }
            });
        let (cerrar, confirmar) = respuesta.inner;
        if confirmar {
            match dialogo {
                Dialogo::Ordenar => self.m.ordenar(),
                Dialogo::Deshacer { id, .. } => {
                    if id.is_empty() {
                        self.m.deshacer_ultimo();
                    } else {
                        self.m.deshacer_ids(vec![id]);
                    }
                }
            }
            self.dialogo = None;
        } else if cerrar || respuesta.should_close() {
            self.dialogo = None;
        }
    }

    /// Devuelve `(cancelar, confirmar)`.
    fn contenido_confirmar_ordenar(&mut self, ui: &mut egui::Ui) -> (bool, bool) {
        let p = paleta(ui);
        let n = self.m.archivos_a_mover();
        ui.label(
            egui::RichText::new(format!(
                "¿Ordenar {}?",
                organizador_core::controlador::plural(n, "archivo", "archivos")
            ))
            .text_style(tema::titulo())
            .color(p.texto),
        );
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(
                "Los archivos se mueven a subcarpetas dentro de cada carpeta. No se borra nada y podés deshacerlo cuando quieras.",
            )
            .color(p.texto_suave),
        );
        ui.add_space(8.0);
        if let Some(v) = self.m.vista.clone() {
            egui::Frame::new()
                .fill(p.campo)
                .corner_radius(CornerRadius::same(tema::RADIO_BOTON))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 6.0;
                    for r in v.raices.iter().filter(|r| r.archivos > 0).take(5) {
                        let nombre = r
                            .ruta
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| r.ruta.display().to_string());
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 24.0),
                            Sense::hover(),
                        );
                        iconos::dibujar(
                            ui.painter(),
                            Icono::CarpetaLlena,
                            Pos2::new(rect.left() + 9.0, rect.center().y),
                            17.0,
                            p.acento_texto,
                        );
                        let cant = format!(
                            "{} {}",
                            r.archivos,
                            if r.archivos == 1 {
                                "archivo"
                            } else {
                                "archivos"
                            }
                        );
                        let wc = widgets::ancho_texto(ui, &cant, &FontId::proportional(14.0));
                        ui.painter().text(
                            Pos2::new(rect.right(), rect.center().y),
                            Align2::RIGHT_CENTER,
                            &cant,
                            FontId::proportional(14.0),
                            p.texto_suave,
                        );
                        widgets::texto_en_fila(
                            ui.painter(),
                            rect.left() + 26.0,
                            rect.center().y,
                            &nombre,
                            FontId::proportional(15.0),
                            p.texto,
                            rect.width() - wc - 40.0,
                        );
                        resp.on_hover_text(r.ruta.display().to_string());
                    }
                    if v.raices.iter().filter(|r| r.archivos > 0).count() > 5 {
                        ui.label(
                            egui::RichText::new(format!(
                                "… y {} carpetas más",
                                v.raices.iter().filter(|r| r.archivos > 0).count() - 5
                            ))
                            .color(p.texto_suave),
                        );
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · {}",
                            organizador_core::controlador::plural(
                                v.carpetas_destino(),
                                "carpeta de destino",
                                "carpetas de destino"
                            ),
                            crate::resumen::formatear_bytes(v.bytes)
                        ))
                        .size(13.5)
                        .color(p.texto_suave),
                    );
                });
        }
        ui.add_space(10.0);
        botones_dialogo(ui, "Ordenar ahora", true)
    }

    fn contenido_confirmar_deshacer(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        carpeta: &str,
        cantidad: usize,
        fecha: &str,
    ) -> (bool, bool) {
        let p = paleta(ui);
        ui.label(
            egui::RichText::new("¿Deshacer esta operación?")
                .text_style(tema::titulo())
                .color(p.texto),
        );
        ui.add_space(4.0);
        let donde = if id.is_empty() && fecha.is_empty() {
            String::new()
        } else {
            format!(" del {fecha}")
        };
        ui.label(
            egui::RichText::new(format!(
                "Vas a devolver {} a su lugar original en «{}»{}. Los archivos que hayas cambiado o borrado después se saltean.",
                organizador_core::controlador::plural(cantidad, "archivo", "archivos"),
                carpeta,
                donde
            ))
            .color(p.texto_suave),
        );
        ui.add_space(14.0);
        botones_dialogo(ui, "Sí, deshacer", true)
    }

    fn realce_arrastre(&self, ctx: &egui::Context) {
        let p = tema::paleta(ctx.global_style().visuals.dark_mode);
        let pintor = ctx.layer_painter(egui::LayerId::new(
            Order::Foreground,
            Id::unique("arrastre"),
        ));
        let area = ctx.content_rect();
        pintor.rect_filled(area, 0.0, p.fondo.gamma_multiply(0.82));
        let marco = area.shrink(18.0);
        pintor.rect_filled(
            marco,
            CornerRadius::same(20),
            p.acento_suave.gamma_multiply(0.9),
        );
        widgets::borde_punteado(&pintor, marco, 20.0, Stroke::new(2.5, p.acento));
        iconos::dibujar(
            &pintor,
            Icono::CarpetaLlena,
            marco.center() - Vec2::new(0.0, 36.0),
            56.0,
            p.acento_texto,
        );
        pintor.text(
            marco.center() + Vec2::new(0.0, 22.0),
            Align2::CENTER_CENTER,
            "Soltá las carpetas para agregarlas",
            FontId::proportional(22.0),
            p.acento_texto,
        );
    }
}

/// Fila de botones "Cancelar / Confirmar". Devuelve `(cancelar, confirmar)`.
fn botones_dialogo(ui: &mut egui::Ui, texto_ok: &str, activo: bool) -> (bool, bool) {
    let mut res = (false, false);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if widgets::boton_primario(ui, texto_ok, activo, None).clicked() {
            res.1 = true;
        }
        if widgets::boton(ui, None, "Cancelar", true).clicked() {
            res.0 = true;
        }
    });
    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        res.1 = activo;
    }
    res
}
