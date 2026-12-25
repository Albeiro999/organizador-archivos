//! Muestra los componentes de la interfaz, para verlos y compararlos con el diseño.
//!
//! ```text
//! cargo run -p organizador-gui --example galeria -- [opciones]
//!   --seccion  pantallas: ordenar inicio listo automatico copias historial ajustes
//!              componentes: letras colores iconos botones controles campos avisos archivos
//!              mosaico dialogo
//!   --tema claro|oscuro
//!   --escala 1.5          píxeles por punto
//!   --tam 1180x760        tamaño de la ventana, en píxeles
//!   --momento 350         congela la animación del mosaico a tantos milisegundos
//!   --avance 0.4          muestra una operación que va por esa parte
//!   --ahora               la vista «Ahora» en vez de «Ordenada»
//!   --sin-animaciones
//! ```

#[path = "galeria/muestras.rs"]
mod muestras;
#[path = "galeria/pantallas.rs"]
mod pantallas;

use eframe::egui;
use egui::{
    pos2, vec2, Align, Color32, ColorImage, CornerRadius, Layout, Rect, Sense, TextureHandle,
    Theme, Ui, UiBuilder, Vec2,
};
use organizador_gui::ui::*;

#[derive(Debug, Clone)]
struct Opciones {
    seccion: String,
    oscuro: bool,
    escala: Option<f32>,
    tam: Vec2,
    momento: Option<f64>,
    avance: Option<f32>,
    ordenada: bool,
    animaciones: bool,
}

fn opciones() -> Opciones {
    let mut o = Opciones {
        seccion: "ordenar".into(),
        oscuro: false,
        escala: None,
        tam: vec2(1180.0, 760.0),
        momento: None,
        avance: None,
        ordenada: true,
        animaciones: true,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut valor = || {
            args.next().unwrap_or_else(|| {
                eprintln!("a {a} le falta el valor");
                std::process::exit(2)
            })
        };
        match a.as_str() {
            "--seccion" => o.seccion = valor(),
            "--tema" => o.oscuro = valor() == "oscuro",
            "--escala" => o.escala = valor().parse().ok(),
            "--tam" => {
                if let Some((w, h)) = valor().split_once('x') {
                    o.tam = vec2(w.parse().unwrap_or(1180.0), h.parse().unwrap_or(760.0));
                }
            }
            "--momento" => o.momento = valor().parse().ok().map(|ms: f64| ms / 1000.0),
            "--avance" => o.avance = valor().parse().ok(),
            "--ahora" => o.ordenada = false,
            "--sin-animaciones" => o.animaciones = false,
            otra => {
                eprintln!("no conozco {otra}");
                std::process::exit(2)
            }
        }
    }
    o
}

/// Lo que habría en la carpeta de la maqueta.
const CARPETAS: [(&str, usize, &str); 9] = [
    ("Imágenes", 412, "1,6 GB"),
    ("PDF", 233, "512 MB"),
    ("Documentos", 201, "96 MB"),
    ("Videos", 118, "1,4 GB"),
    ("Programas", 86, "430 MB"),
    ("Comprimidos", 74, "310 MB"),
    ("Música", 52, "240 MB"),
    ("Planillas", 28, "12 MB"),
    ("Otros", 6, "1,1 MB"),
];

const ARCHIVOS: [(&str, &str); 7] = [
    ("IMG_20240815_193204.jpg", "3,4 MB, 15 de agosto de 2024"),
    ("cumple de mamá.jpg", "2,1 MB, 3 de junio de 2025"),
    (
        "Captura de pantalla 2025-11-02.png",
        "840 KB, 2 de noviembre de 2025",
    ),
    ("logo_final_FINAL(2).png", "96 KB, 19 de mayo de 2025"),
    (
        "WhatsApp Image 2026-01-07.jpeg",
        "212 KB, 7 de enero de 2026",
    ),
    ("vacaciones-playa-0147.jpg", "4,8 MB, 22 de enero de 2025"),
    ("fondo-escritorio-4k.webp", "6,2 MB, 11 de julio de 2025"),
];

/// Los fondos de las miniaturas inventadas: ángulo y colores.
const FOTOS: [(f32, &[(f32, u32)]); 7] = [
    (135.0, &[(0.0, 0x7ec8e3), (0.6, 0xf8d57e), (1.0, 0x3c7a57)]),
    (160.0, &[(0.0, 0x30475e), (1.0, 0xf05454)]),
    (120.0, &[(0.0, 0x9ad29b), (1.0, 0x2c5f2d)]),
    (200.0, &[(0.0, 0xf6c6ea), (1.0, 0x8e4ec6)]),
    (140.0, &[(0.0, 0xffd3b6), (1.0, 0xff8b94)]),
    (180.0, &[(0.0, 0xa8d8ff), (0.55, 0xe8e8e8), (1.0, 0xc2a878)]),
    (120.0, &[(0.0, 0x222222), (1.0, 0x888888)]),
];

fn degrade(ctx: &egui::Context, i: usize) -> TextureHandle {
    const N: usize = 72;
    let (angulo, paradas) = FOTOS[i];
    let a = f32::to_radians(angulo);
    let hacia = vec2(a.sin(), -a.cos());
    let largo = hacia.x.abs() + hacia.y.abs();
    let color = |c: u32| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
    let pixeles = (0..N * N)
        .map(|k| {
            let p = vec2((k % N) as f32 + 0.5, (k / N) as f32 + 0.5) / N as f32 - Vec2::splat(0.5);
            let t = (p.dot(hacia) / largo + 0.5).clamp(0.0, 1.0);
            let j = paradas.iter().rposition(|q| q.0 <= t).unwrap_or(0);
            let (de, desde) = paradas[j];
            let Some((hasta, fin)) = paradas.get(j + 1) else {
                return color(desde);
            };
            color(desde).lerp_to_gamma(color(*fin), (t - de) / (hasta - de))
        })
        .collect();
    ctx.load_texture(
        format!("foto{i}"),
        ColorImage::new([N, N], pixeles),
        egui::TextureOptions::LINEAR,
    )
}

/// Una foto inventada: cielo, sol y montañas.
fn paisaje(ctx: &egui::Context) -> TextureHandle {
    const TAM: [usize; 2] = [216, 160];
    let cumbres = [
        (0.0, 62.0),
        (30.0, 34.0),
        (52.0, 54.0),
        (70.0, 40.0),
        (108.0, 68.0),
    ];
    let pixeles = (0..TAM[0] * TAM[1])
        .map(|k| {
            let p = pos2((k % TAM[0]) as f32 / 2.0, (k / TAM[0]) as f32 / 2.0);
            let i = cumbres.iter().rposition(|c| c.0 <= p.x).unwrap_or(0).min(3);
            let ((x0, y0), (x1, y1)) = (cumbres[i], cumbres[i + 1]);
            if p.y > y0 + (y1 - y0) * (p.x - x0) / (x1 - x0) {
                Color32::from_rgb(0x2e, 0x6e, 0x62)
            } else if p.distance(pos2(80.0, 22.0)) < 10.0 {
                Color32::from_rgb(0xe3, 0xf0, 0xf5)
            } else {
                Color32::from_rgb(0x8f, 0xc4, 0xd9)
            }
        })
        .collect();
    ctx.load_texture(
        "paisaje",
        ColorImage::new(TAM, pixeles),
        egui::TextureOptions::LINEAR,
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Parte {
    Ordenar,
    Automatico,
    Copias,
    Historial,
    Ajustes,
}

struct Galeria {
    o: Opciones,
    parte: Parte,
    // Ordenar
    ordenada: bool,
    elegida: usize,
    pestana: usize,
    marcados: [bool; 7],
    busca: String,
    agrupar: usize,
    mosaico: Mosaico,
    fotos: Vec<TextureHandle>,
    // Las demás pantallas
    prendido: [bool; 4],
    solo: [bool; 3],
    cada: [usize; 3],
    se_queda: [usize; 3],
    paisaje: TextureHandle,
    tema: usize,
    letra: usize,
    simples: bool,
    ajustes: [bool; 3],
    // Muestras
    campo: String,
    otro: String,
    marca: Marca,
    dialogo: bool,
    contestado: Option<Respuesta>,
}

impl Galeria {
    fn nueva(ctx: &egui::Context, o: Opciones) -> Self {
        let grupos = CARPETAS.iter().map(|c| Grupo::nuevo(c.0, c.1)).collect();
        Galeria {
            parte: Parte::Ordenar,
            ordenada: o.ordenada,
            elegida: 0,
            pestana: 0,
            marcados: [true, true, true, true, true, false, true],
            busca: match o.seccion.as_str() {
                "historial" => "presupuesto".into(),
                _ => String::new(),
            },
            agrupar: 0,
            mosaico: Mosaico::nuevo("/home/ana/Descargas", grupos),
            fotos: (0..FOTOS.len()).map(|i| degrade(ctx, i)).collect(),
            prendido: [true, true, false, true],
            solo: [true, false, false],
            cada: [0, 1, 0],
            se_queda: [0; 3],
            paisaje: paisaje(ctx),
            tema: 0,
            letra: 0,
            simples: false,
            ajustes: [false, true, true],
            campo: String::new(),
            otro: String::new(),
            marca: Marca::Parcial,
            dialogo: true,
            contestado: None,
            o,
        }
    }
}

/// Donde van las pestañas, la hoja y el pie en una pantalla que los tiene.
fn con_pestanas(ui: &Ui, ventana: Rect) -> (Rect, Rect, Rect) {
    let main = Rect::from_min_max(
        pos2(ventana.left() + Riel::<Parte>::ANCHO, ventana.top() + 14.0),
        pos2(ventana.right() - 18.0, ventana.bottom() - 16.0),
    );
    let tira = Rect::from_min_size(main.min, vec2(main.width(), 44.0));
    let hoja = Rect::from_min_max(tira.left_bottom(), main.max - vec2(0.0, 72.0));
    let esquinas = CornerRadius {
        nw: 0,
        ..CornerRadius::same(16)
    };
    ui.painter().rect_filled(hoja, esquinas, Tema::de(ui).hoja);
    (tira, hoja, pie(ventana))
}

/// El renglón de abajo, afuera de la hoja.
fn pie(ventana: Rect) -> Rect {
    Rect::from_min_max(
        pos2(
            ventana.left() + Riel::<Parte>::ANCHO,
            ventana.bottom() - 72.0,
        ),
        ventana.max - vec2(18.0, 16.0),
    )
}

/// Donde va el título de una hoja con pestañas.
fn cabeza(hoja: Rect) -> Rect {
    Rect::from_min_max(
        hoja.min + vec2(26.0, 22.0),
        pos2(hoja.right() - 26.0, hoja.top() + 98.0),
    )
}

/// Un `Ui` en un lugar fijo.
fn en(ui: &mut Ui, rect: Rect, layout: Layout, f: impl FnOnce(&mut Ui)) {
    let mut hijo = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    hijo.spacing_mut().item_spacing = Vec2::ZERO;
    f(&mut hijo);
}

fn abajo() -> Layout {
    Layout::top_down(Align::Min)
}

impl eframe::App for Galeria {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ventana = ui.max_rect();
        ui.painter().rect_filled(ventana, 0, Tema::de(ui).mesa);
        match self.o.seccion.clone().as_str() {
            "ordenar" => self.ordenar(ui, ventana),
            "inicio" => self.inicio(ui, ventana),
            "listo" => self.listo(ui, ventana),
            "automatico" => self.automatico(ui, ventana),
            "copias" => self.copias(ui, ventana),
            "historial" => self.historial(ui, ventana),
            "ajustes" => self.ajustes(ui, ventana),
            otra => self.muestrario(ui, ventana, otra),
        }
    }
}

fn menu_de_archivo(ui: &mut Ui) {
    let _ = ui.add(ItemMenu::nuevo("Abrir").icono(Icono::Abrir));
    let _ = ui.add(ItemMenu::nuevo("Mostrar en su carpeta").icono(Icono::MostrarEnCarpeta));
    ItemMenu::separador(ui);
    let _ = ui.add(
        ItemMenu::nuevo("Mandar a otra carpeta")
            .icono(Icono::Carpeta)
            .detalle("Ahora va a Imágenes"),
    );
    let _ = ui.add(ItemMenu::nuevo("No mover este archivo").icono(Icono::Candado));
}

impl Galeria {
    fn riel(&mut self, ui: &mut Ui, ventana: Rect) {
        let arriba = [
            (Parte::Ordenar, Icono::Ordenar, "Ordenar"),
            (Parte::Automatico, Icono::Automatico, "Automático"),
            (Parte::Copias, Icono::Copias, "Copias"),
            (Parte::Historial, Icono::Reloj, "Historial"),
        ]
        .map(|(parte, icono, nombre)| ItemRiel {
            parte,
            icono,
            nombre,
        });
        let de_abajo = [ItemRiel {
            parte: Parte::Ajustes,
            icono: Icono::Ajustes,
            nombre: "Ajustes",
        }];
        en(ui, ventana, abajo(), |ui| {
            if let Some(p) = Riel::nuevo(&arriba, &de_abajo).mostrar(ui, self.parte) {
                self.parte = p;
            }
        });
    }

    /// La pantalla Ordenar, con las medidas de la maqueta.
    fn ordenar(&mut self, ui: &mut Ui, ventana: Rect) {
        let t = Tema::de(ui);
        self.riel(ui, ventana);
        let (tira, hoja, pie) = con_pestanas(ui, ventana);
        en(ui, tira, Layout::left_to_right(Align::Max), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (i, (nombre, cantidad)) in [("Descargas", "1.210"), ("Escritorio", "38")]
                .iter()
                .enumerate()
            {
                let p = Pestana::nueva(*nombre, self.pestana == i).cantidad(*cantidad);
                if p.mostrar(ui).clicked() {
                    self.pestana = i;
                }
            }
            Pestana::agregar(ui, "Agregar carpeta");
        });

        let cabeza = cabeza(hoja);
        en(ui, cabeza, abajo(), |ui| {
            ui.add(Texto::titulo("1.210 archivos sueltos"));
            ui.add_space(5.0);
            let frase = if self.ordenada {
                "Quedarían guardados en 9 carpetas dentro de Descargas."
            } else {
                "Así está Descargas ahora."
            };
            ui.add(Texto::nuevo(frase).suave());
        });
        en(ui, cabeza, Layout::right_to_left(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            Desplegable::nuevo(["Por tipo", "Por fecha", "Por tipo y fecha"][self.agrupar])
                .nombre("Cómo ordenar")
                .elegir(
                    ui,
                    &mut self.agrupar,
                    &[(0, "Por tipo"), (1, "Por fecha"), (2, "Por tipo y fecha")],
                );
            ui.add(Segmentos::nuevo(
                "Qué se muestra",
                &mut self.ordenada,
                &[(false, "Ahora"), (true, "Ordenada")],
            ));
        });

        let columna = Rect::from_min_max(
            pos2(hoja.left(), hoja.top() + 98.0),
            pos2(hoja.left() + 500.0, hoja.bottom()),
        );
        let filas = columna.shrink2(vec2(14.0, 6.0));
        // Congelado en un momento de la animación, o andando.
        match self.o.momento {
            Some(_) => {
                self.mosaico.vista_a_las(!self.ordenada, 0.0);
                match self.o.avance {
                    Some(a) => self.mosaico.progreso_a_las(a, 0.0),
                    None => self.mosaico.vista_a_las(self.ordenada, 0.0),
                }
            }
            None => match self.o.avance {
                Some(a) => self.mosaico.progreso(ui, a),
                None => self.mosaico.vista(ui, self.ordenada),
            },
        }
        let mut zonas = Vec::new();
        en(ui, filas, abajo(), |ui| {
            for (i, (carpeta, n, _)) in CARPETAS.iter().enumerate() {
                let llegada = match self.o.momento {
                    _ if self.o.avance.is_some() => 1.0,
                    Some(m) => self.mosaico.llegada_a_las(i, m),
                    None => self.mosaico.llegada(ui, i),
                };
                let r = FilaCarpeta::nueva(carpeta, format!("{n} archivos"))
                    .elegida(self.elegida == i)
                    .aparece(llegada)
                    .mostrar(ui);
                if r.fila.clicked() {
                    self.elegida = i;
                }
                zonas.push(r.zona);
            }
        });
        let desorden = Rect::from_min_max(
            columna.min + vec2(20.0, 14.0),
            columna.max - vec2(20.0, 26.0),
        );
        match self.o.momento {
            Some(m) => self
                .mosaico
                .pintar_a_las(ui.painter(), t, desorden, &zonas, m),
            None => self.mosaico.pintar(ui, desorden, &zonas),
        }

        let derecha = Rect::from_min_max(columna.right_top(), hoja.max);
        ui.painter().vline(
            derecha.left() + 0.5,
            derecha.y_range(),
            egui::Stroke::new(1.0, t.linea),
        );
        let lista = Rect::from_min_max(
            derecha.min + vec2(21.0, 14.0),
            pos2(derecha.right() - 18.0, derecha.bottom()),
        );
        let (carpeta, _, tamano) = CARPETAS[self.elegida];
        en(ui, lista, abajo(), |ui| {
            ui.shrink_clip_rect(derecha);
            ui.horizontal(|ui| {
                ui.add(Texto::subtitulo(carpeta));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(Texto::nuevo(tamano).suave());
                });
            });
            ui.add_space(12.0);
            ui.add(Buscador::nuevo(&mut self.busca, "Buscar un archivo"));
            ui.add_space(8.0);
            for (i, (nombre, detalle)) in ARCHIVOS.iter().enumerate() {
                let r = FilaArchivo::nueva(nombre, *detalle, Miniatura::imagen(&self.fotos[i]))
                    .marcada(self.marcados[i])
                    .ultima(i + 1 == ARCHIVOS.len())
                    .mostrar_con_menu(ui, menu_de_archivo);
                if r.casilla.is_some_and(|c| c.clicked()) {
                    self.marcados[i] = !self.marcados[i];
                }
            }
        });

        en(ui, pie, Layout::left_to_right(Align::Center), |ui| {
            ui.add(Texto::nuevo("No se borra nada. Podés deshacerlo cuando quieras.").suave());
        });
        en(ui, pie, Layout::right_to_left(Align::Center), |ui| {
            let boton = BotonPrincipal::nuevo(if self.o.avance.is_some() {
                "Ordenando"
            } else {
                "Ordenar 1.210 archivos"
            });
            ui.add(boton.ocupado(self.o.avance.is_some()));
        });
    }
}

fn main() -> eframe::Result {
    let o = opciones();
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Galería")
            .with_inner_size(o.tam / o.escala.unwrap_or(1.0)),
        ..Default::default()
    };
    eframe::run_native(
        "Galería",
        opciones,
        Box::new(move |cc| {
            instalar(&cc.egui_ctx, o.animaciones);
            cc.egui_ctx
                .set_theme(if o.oscuro { Theme::Dark } else { Theme::Light });
            if let Some(e) = o.escala {
                cc.egui_ctx.set_pixels_per_point(e);
            }
            Ok(Box::new(Galeria::nueva(&cc.egui_ctx, o)))
        }),
    )
}
