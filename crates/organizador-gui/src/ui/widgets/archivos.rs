//! Carpetas y archivos: la tarjeta de la pantalla inicial, la miniatura y la fila de una lista.

use std::borrow::Cow;
use std::sync::LazyLock;

use eframe::egui;
use egui::load::SizedTexture;
use egui::{
    pos2, vec2, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Response, Role, Sense, Shape,
    TextureHandle, Ui, Vec2, Widget, WidgetInfo,
};
use organizador_core::textos::miles;

use super::base::{apretable, blanco, pintar_renglon, renglon, toque, transicion, RAPIDO};
use super::bloques::pintar_cuadro;
use super::botones::{Boton, BotonIcono};
use super::controles::{pintar_casilla, Marca};
use super::menus::{esta_abierto, menu, menu_derecho};
use super::texto::{alto_de, cortar_al_final, cortar_en_el_medio};
use crate::ui::dibujo::{camino, cuadradito, rellenar, Cuadradito};
use crate::ui::foco;
use crate::ui::fuentes::Letra;
use crate::ui::iconos::Icono;
use crate::ui::lector;
use crate::ui::mosaico::tirados;
use crate::ui::tema::{icono_de, mezclar, Tema};

/// Una carpeta de la pantalla inicial: el dibujo con sus archivos asomando, cuántos hay sueltos,
/// el nombre y lo que ocupan. Toda la tarjeta se aprieta.
#[must_use = "hay que agregarla con ui.add(…)"]
pub struct TarjetaCarpeta<'a> {
    nombre: Cow<'a, str>,
    detalle: Cow<'a, str>,
    cantidad: Option<usize>,
    en_lugar: Option<Cow<'a, str>>,
    partes: &'a [(&'a str, usize)],
}

impl<'a> TarjetaCarpeta<'a> {
    pub const ANCHO: f32 = 208.0;
    const DIBUJO: f32 = 150.0;

    /// `cantidad`: archivos sueltos; `None` mientras se cuentan.
    pub fn nueva(nombre: impl Into<Cow<'a, str>>, cantidad: Option<usize>) -> Self {
        TarjetaCarpeta {
            nombre: nombre.into(),
            detalle: "".into(),
            cantidad,
            en_lugar: None,
            partes: &[],
        }
    }

    /// Lo que va debajo del nombre: cuánto ocupan.
    pub fn detalle(mut self, detalle: impl Into<Cow<'a, str>>) -> Self {
        self.detalle = detalle.into();
        self
    }

    /// Qué decir en lugar de la cantidad, si no se puede saber.
    pub fn en_lugar_de_la_cantidad(mut self, frase: impl Into<Cow<'a, str>>) -> Self {
        self.cantidad = None;
        self.en_lugar = Some(frase.into());
        self
    }

    /// Categoría y cantidad de lo que hay adentro: da los colores de los cuadraditos.
    pub fn partes(mut self, partes: &'a [(&'a str, usize)]) -> Self {
        self.partes = partes;
        self
    }

    fn frase(&self) -> String {
        match self.cantidad {
            None => self.en_lugar.as_deref().unwrap_or("Contando…").to_owned(),
            Some(0) => "Sin archivos sueltos".to_owned(),
            Some(1) => "1 archivo suelto".to_owned(),
            Some(n) => format!("{} archivos sueltos", miles(n)),
        }
    }
}

/// Las piezas de la carpeta, en una caja de 208 × 150.
struct Piezas {
    atras: Vec<Pos2>,
    papel: Vec<Pos2>,
    frente: Vec<Pos2>,
}

static PIEZAS: LazyLock<Piezas> = LazyLock::new(|| {
    let una = |d| camino(d).into_iter().flat_map(|l| l.puntos).collect();
    Piezas {
        atras: una(
            "M4 22a12 12 0 0 1 12-12h50a10 10 0 0 1 7.5 3.4L82 23h110a12 12 0 0 1 12 12v99\
                    a12 12 0 0 1-12 12H16a12 12 0 0 1-12-12z",
        ),
        papel: una("M23 32h162a7 7 0 0 1 7 7v76a7 7 0 0 1-7 7H23a7 7 0 0 1-7-7V39a7 7 0 0 1 7-7z"),
        frente: una(
            "M4 74a10 10 0 0 1 10-10h180a10 10 0 0 1 10 10l-4 62a12 12 0 0 1-12 11H20\
                     a12 12 0 0 1-12-11z",
        ),
    }
});

/// Con cuántos cuadraditos se muestra una cantidad: crece despacio, que lo que cuenta es la
/// impresión de pocos o muchos.
fn asomados(cantidad: usize) -> usize {
    let curva = 21.0 * (cantidad.max(1) as f32).log10() - 19.0;
    cantidad.min(8).max(curva as usize).min(46)
}

impl Widget for TarjetaCarpeta<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let ancho = Self::ANCHO;
        let alto_nombre = Letra::Seccion.renglon().unwrap_or_default();
        let alto = Self::DIBUJO + 10.0 + alto_nombre + 1.0 + alto_de(ui, Letra::Chica) + 2.0;
        let (rect, r) = ui.allocate_exact_size(vec2(ancho, alto), Sense::click());
        foco::traer(ui, &r, rect);
        r.widget_info(|| {
            let mut dicho = format!("{}, {}", self.nombre, self.frase());
            if !self.detalle.is_empty() {
                dicho = format!("{dicho}, {}", self.detalle);
            }
            WidgetInfo::labeled(Role::Button, ui.is_enabled(), dicho)
        });
        if !ui.is_rect_visible(rect) {
            return r;
        }
        let t = Tema::de(ui);
        let q = toque(ui, &r);
        // Al pasar por encima la carpeta se abre un poco y los archivos asoman más.
        let abre = q.encima * (1.0 - 0.6 * q.apretado);
        let p = ui.painter();
        let pixel = 1.0 / p.pixels_per_point();
        let origen = rect.min.to_vec2();
        let mover = |puntos: &[Pos2], d: Vec2| -> Vec<Pos2> {
            puntos.iter().map(|q| *q + origen + d).collect()
        };
        let mut mesh = Mesh::default();
        rellenar(
            &mut mesh,
            &mover(&PIEZAS.atras, Vec2::ZERO),
            t.carpeta_atras,
            pixel,
        );
        rellenar(
            &mut mesh,
            &mover(&PIEZAS.papel, vec2(0.0, -2.0 * abre)),
            t.hoja,
            pixel,
        );
        self.archivos(&mut mesh, t, rect.min, abre, pixel);
        rellenar(
            &mut mesh,
            &mover(&PIEZAS.frente, vec2(0.0, 5.0 * abre)),
            t.amarillo,
            pixel,
        );
        p.add(mesh);

        let x = rect.left() + 22.0;
        let baja = 5.0 * abre;
        let color = t.sobre_amarillo;
        match self.cantidad {
            Some(n) if n > 0 => {
                let numero = renglon(ui, &miles(n), Letra::CantidadGrande);
                let que = if n == 1 {
                    "archivo suelto"
                } else {
                    "archivos sueltos"
                };
                let que = renglon(ui, que, Letra::ChicaMedia);
                let y = rect.top() + Self::DIBUJO - 18.0 + baja;
                pintar_renglon(p, &que, x, y - 9.0, Letra::ChicaMedia, color);
                pintar_renglon(p, &numero, x, y - 33.7, Letra::CantidadGrande, color);
            }
            _ => {
                let frase = renglon(ui, &self.frase(), Letra::ChicaMedia);
                let y = rect.top() + 105.0 + baja;
                pintar_renglon(p, &frase, x, y, Letra::ChicaMedia, color);
            }
        }

        let y = rect.top() + Self::DIBUJO + 10.0;
        let (nombre, cortado) = cortar_en_el_medio(ui, &self.nombre, Letra::Seccion, ancho - 8.0);
        let x = rect.left() + 4.0;
        pintar_renglon(
            p,
            &nombre,
            x,
            y + alto_nombre / 2.0,
            Letra::Seccion,
            t.tinta,
        );
        let detalle = renglon(ui, &self.detalle, Letra::Chica);
        let y = y + alto_nombre + 1.0 + detalle.size().y / 2.0;
        pintar_renglon(p, &detalle, x, y, Letra::Chica, t.suave);

        let dibujo = Rect::from_min_max(
            rect.min + vec2(4.0, 10.0),
            pos2(rect.right() - 4.0, rect.top() + 147.0),
        );
        foco::anillo(ui, &r, dibujo, 12);
        if cortado {
            r.on_hover_text(self.nombre)
        } else {
            r
        }
    }
}

impl TarjetaCarpeta<'_> {
    /// Los cuadraditos que asoman detrás del frente. Siempre en el mismo lugar para la misma
    /// carpeta.
    fn archivos(&self, mesh: &mut Mesh, t: &Tema, origen: Pos2, abre: f32, pixel: f32) {
        let n = asomados(self.cantidad.unwrap_or(0));
        let total: usize = self.partes.iter().map(|p| p.1).sum();
        if total == 0 {
            return;
        }
        for (i, (lugar, giro)) in tirados(&self.nombre, n).into_iter().enumerate() {
            // El color sale de lo que hay: salteado, para que no queden juntos los iguales.
            let mut resto = (i * 7 + 3) % n * total / n;
            let categoria = self
                .partes
                .iter()
                .find(|(_, c)| {
                    let es = resto < *c;
                    resto = resto.saturating_sub(*c);
                    es
                })
                .map_or("", |p| p.0);
            let sube = (3.0 + 3.0 * (1.0 - lugar.y)) * abre;
            cuadradito(
                mesh,
                &Cuadradito {
                    centro: origen + vec2(29.0 + lugar.x * 150.0, 44.0 + lugar.y * 34.0 - sube),
                    lado: 10.0,
                    radio: 2.5,
                    giro,
                    color: t.color_de(categoria),
                },
                pixel,
            );
        }
    }
}

/// Cómo se ve un archivo en chico: su imagen, o el cuadro de su categoría.
#[derive(Clone, Copy)]
pub enum Miniatura<'a> {
    /// Una imagen ya cargada. Se recorta para llenar el lugar.
    Imagen(SizedTexture),
    /// El cuadro de una categoría.
    Categoria(&'a str),
    /// Todavía se está cargando.
    Cargando,
}

impl Miniatura<'_> {
    pub fn imagen(textura: &TextureHandle) -> Self {
        Miniatura::Imagen(SizedTexture::from_handle(textura))
    }

    /// Reserva lugar y la dibuja. Las imágenes pueden ser más anchas que altas; las demás van
    /// cuadradas.
    pub fn mostrar(self, ui: &mut Ui, tamano: Vec2) -> Response {
        let tamano = match self {
            Miniatura::Categoria(_) => Vec2::splat(tamano.y),
            _ => tamano,
        };
        let (rect, r) = ui.allocate_exact_size(tamano, Sense::hover());
        if ui.is_rect_visible(rect) {
            self.pintar(ui.painter(), Tema::de(ui), rect, 1.0);
        }
        r
    }

    /// La dibuja en un lugar ya reservado. `fuerza`: 1 normal, menos para atenuarla.
    pub fn pintar(self, p: &Painter, t: &Tema, rect: Rect, fuerza: f32) {
        let radio = CornerRadius::same(if rect.height() <= 40.0 { 7 } else { 9 });
        match self {
            Miniatura::Imagen(imagen) => {
                let uv = recorte(imagen.size, rect.size());
                p.rect_filled(rect, radio, t.campo);
                p.add(Shape::Rect(
                    egui::epaint::RectShape::filled(
                        rect,
                        radio,
                        Color32::WHITE.gamma_multiply(fuerza),
                    )
                    .with_texture(imagen.id, uv),
                ));
            }
            Miniatura::Categoria(categoria) => {
                let color = t.color_de(categoria);
                pintar_cuadro(
                    p,
                    rect,
                    color.gamma_multiply(fuerza),
                    icono_de(categoria),
                    t.sobre(color).gamma_multiply(fuerza),
                );
            }
            Miniatura::Cargando => {
                p.rect_filled(rect, radio, t.campo);
            }
        }
    }
}

/// La parte del medio de una imagen de `imagen` que llena un lugar de `lugar` sin deformarse.
fn recorte(imagen: Vec2, lugar: Vec2) -> Rect {
    let entera = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    if imagen.min_elem() <= 0.0 || lugar.min_elem() <= 0.0 {
        return entera;
    }
    let (a, b) = (imagen.x / imagen.y, lugar.x / lugar.y);
    let visto = if a > b {
        vec2(b / a, 1.0)
    } else {
        vec2(1.0, a / b)
    };
    Rect::from_center_size(entera.center(), visto)
}

/// Una carpeta de destino: su cuadro, el nombre y cuántos archivos le tocan. A la derecha queda
/// lugar para sus cuadraditos (ver [`crate::ui::Mosaico`]).
#[must_use = "hay que llamar a mostrar(…)"]
pub struct FilaCarpeta<'a> {
    carpeta: &'a str,
    detalle: Cow<'a, str>,
    icono: Option<Icono>,
    elegida: bool,
    aparece: f32,
    con_tab: bool,
}

/// Lo que devuelve una [`FilaCarpeta`].
pub struct RespuestaCarpeta {
    pub fila: Response,
    /// Donde se acomodan sus cuadraditos.
    pub zona: Rect,
}

impl<'a> FilaCarpeta<'a> {
    pub const ALTO: f32 = 50.0;
    /// Con esto entran todos los nombres que pone el programa.
    const NOMBRE: f32 = 214.0;
    /// Y con esto, casi todos: también «Programas e instaladores».
    const CASI: f32 = 186.0;
    const MARGEN: f32 = 12.0;
    const CUADRO: f32 = 30.0;
    /// Entre el nombre y los cuadraditos.
    const AIRE: f32 = 16.0;

    /// Lugar para el nombre en una fila de este ancho. Es igual en todas, así los cuadraditos
    /// empiezan a la misma altura. Si falta lugar, ellos ceden primero, mientras se distingan; y
    /// después, los nombres largos.
    fn ancho_del_nombre(fila: f32) -> f32 {
        let queda = fila - 2.0 * Self::MARGEN - Self::CUADRO - Self::AIRE;
        let comodo = queda - 190.0;
        comodo
            .max((queda - 130.0).min(Self::CASI))
            .clamp(132.0, Self::NOMBRE)
    }

    pub fn nueva(carpeta: &'a str, detalle: impl Into<Cow<'a, str>>) -> Self {
        FilaCarpeta {
            carpeta,
            detalle: detalle.into(),
            icono: None,
            elegida: false,
            aparece: 1.0,
            con_tab: true,
        }
    }

    /// Para una fila que no es una carpeta de destino: lleva este ícono, en gris, y el texto
    /// usa todo el ancho.
    pub fn icono(mut self, icono: Icono) -> Self {
        self.icono = Some(icono);
        self
    }

    /// La que tiene sus archivos a la vista en la otra columna.
    pub fn elegida(mut self, elegida: bool) -> Self {
        self.elegida = elegida;
        self
    }

    /// De 0 (no se ve) a 1: mientras los cuadraditos están en desorden las filas no están.
    pub fn aparece(mut self, cuanto: f32) -> Self {
        self.aparece = cuanto;
        self
    }

    /// Si se llega con Tab. En una lista donde siempre hay una elegida, solo a esa.
    pub fn con_tab(mut self, con_tab: bool) -> Self {
        self.con_tab = con_tab;
        self
    }

    pub fn mostrar(self, ui: &mut Ui) -> RespuestaCarpeta {
        const MARGEN: f32 = FilaCarpeta::MARGEN;
        const CUADRO: f32 = FilaCarpeta::CUADRO;
        let t = Tema::de(ui);
        let sentido = if self.aparece > 0.5 {
            apretable(self.con_tab)
        } else {
            Sense::hover()
        };
        let (rect, fila) = ui.allocate_exact_size(vec2(ui.available_width(), Self::ALTO), sentido);
        foco::traer(ui, &fila, rect);
        let x = rect.left() + MARGEN + CUADRO + 12.0;
        let para_el_nombre = Self::ancho_del_nombre(rect.width());
        let zona = Rect::from_min_max(
            pos2(x + para_el_nombre + Self::AIRE, rect.top() + 5.0),
            pos2(rect.right() - 4.0, rect.bottom() - 5.0),
        );
        if self.aparece <= 0.0 {
            return RespuestaCarpeta { fila, zona };
        }
        lector::una_de_varias(&fila, Role::ListBoxOption, self.elegida, || {
            format!("{}, {}", self.carpeta, self.detalle)
        });
        if ui.is_rect_visible(rect) {
            let q = toque(ui, &fila);
            let v = transicion(ui, fila.id, self.elegida, RAPIDO);
            let mut p = ui.painter().clone();
            p.multiply_opacity(self.aparece);
            let fondo = v.max(0.6 * q.encima);
            p.rect_filled(rect, 10, t.campo.gamma_multiply(fondo));
            let cuadro = Rect::from_center_size(
                pos2(rect.left() + MARGEN + CUADRO / 2.0, rect.center().y),
                Vec2::splat(CUADRO),
            );
            let ancho = match self.icono {
                Some(icono) => {
                    pintar_cuadro(&p, cuadro, t.tab, icono, t.suave);
                    rect.right() - x - MARGEN
                }
                None => {
                    super::bloques::cuadro_en(&p, t, cuadro, self.carpeta);
                    para_el_nombre
                }
            };
            let nombre = cortar_al_final(ui, self.carpeta, Letra::Fuerte, ancho);
            let detalle = cortar_al_final(ui, &self.detalle, Letra::Detalle, ancho);
            let (a, b) = (
                1.15 * Letra::Fuerte.tamano(),
                1.15 * Letra::Detalle.tamano(),
            );
            let arriba = rect.center().y - (a + b) / 2.0;
            pintar_renglon(&p, &nombre, x, arriba + a / 2.0, Letra::Fuerte, t.tinta);
            let y = arriba + a + b / 2.0;
            pintar_renglon(&p, &detalle, x, y, Letra::Detalle, t.suave);
            foco::anillo_adentro(ui, &fila, rect, 10);
            if nombre.elided {
                let r = Rect::from_min_size(pos2(x, arriba), vec2(ancho, a));
                ui.interact(r, fila.id.with("nombre"), Sense::hover())
                    .on_hover_text(self.carpeta);
            }
        }
        RespuestaCarpeta { fila, zona }
    }
}

/// Una fila de una lista de archivos: casilla, miniatura, nombre y un detalle.
#[must_use = "hay que llamar a mostrar(…)"]
pub struct FilaArchivo<'a> {
    nombre: &'a str,
    detalle: Cow<'a, str>,
    miniatura: Miniatura<'a>,
    marcada: Option<bool>,
    accion: Option<Boton<'a>>,
    ultima: bool,
    con_tab: bool,
}

/// Lo que se hizo con una [`FilaArchivo`].
pub struct RespuestaFila {
    /// La fila entera.
    pub fila: Response,
    /// La casilla, si tiene.
    pub casilla: Option<Response>,
    /// El botón, si tiene.
    pub accion: Option<Response>,
    /// El botón de más opciones, si tiene.
    pub opciones: Option<Response>,
}

impl<'a> FilaArchivo<'a> {
    pub const ALTO: f32 = 52.0;

    pub fn nueva(
        nombre: &'a str,
        detalle: impl Into<Cow<'a, str>>,
        miniatura: Miniatura<'a>,
    ) -> Self {
        FilaArchivo {
            nombre,
            detalle: detalle.into(),
            miniatura,
            marcada: None,
            accion: None,
            ultima: false,
            con_tab: true,
        }
    }

    /// Con casilla. La fila no la cambia: hay que mirar [`RespuestaFila::casilla`].
    pub fn marcada(mut self, marcada: bool) -> Self {
        self.marcada = Some(marcada);
        self
    }

    /// Con un botón a la derecha, antes del de más opciones.
    pub fn accion(mut self, boton: Boton<'a>) -> Self {
        self.accion = Some(boton);
        self
    }

    /// La última de la lista no lleva línea abajo.
    pub fn ultima(mut self, ultima: bool) -> Self {
        self.ultima = ultima;
        self
    }

    /// Si se llega con Tab. En una lista larga, solo a una fila; a las demás se va con las flechas.
    pub fn con_tab(mut self, con_tab: bool) -> Self {
        self.con_tab = con_tab;
        self
    }

    pub fn mostrar(self, ui: &mut Ui) -> RespuestaFila {
        self.dibujar(ui, None::<fn(&mut Ui)>)
    }

    /// Con un botón de más opciones a la derecha, que abre un menú con lo que agregue `menu`.
    /// El botón derecho del mouse sobre la fila abre el mismo.
    pub fn mostrar_con_menu(self, ui: &mut Ui, menu: impl FnOnce(&mut Ui)) -> RespuestaFila {
        self.dibujar(ui, Some(menu))
    }

    fn dibujar(self, ui: &mut Ui, contenido: Option<impl FnOnce(&mut Ui)>) -> RespuestaFila {
        const CASILLA: f32 = 18.0;
        const FOTO: f32 = 36.0;
        const AIRE: f32 = 12.0;
        let t = Tema::de(ui);
        // Se llega con Tab a la casilla y al botón; la fila en sí sería una parada de más.
        let tamano = vec2(ui.available_width(), Self::ALTO);
        let (rect, fila) = ui.allocate_exact_size(tamano, Sense::CLICK);
        fila.widget_info(|| {
            WidgetInfo::labeled(
                Role::ListItem,
                ui.is_enabled(),
                format!("{}, {}", self.nombre, self.detalle),
            )
        });
        let centro = rect.center().y;
        let mut x = rect.left();
        let casilla = self.marcada.map(|marcada| {
            let cuadro = Rect::from_min_size(pos2(x, centro - CASILLA / 2.0), Vec2::splat(CASILLA));
            x += CASILLA + AIRE;
            let id = fila.id.with("casilla");
            let r = ui.interact(blanco(cuadro), id, apretable(self.con_tab));
            foco::traer(ui, &r, rect);
            r.widget_info(|| {
                WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), marcada, self.nombre)
            });
            if ui.is_rect_visible(rect) {
                pintar_casilla(ui, &r, cuadro, Marca::from(marcada));
            }
            r
        });

        let mut fin = rect.right();
        let mut opciones = None;
        let zona = Rect::from_center_size(pos2(rect.right() - 16.0, centro), Vec2::splat(32.0));
        if contenido.is_some() {
            fin = zona.left() - 4.0;
        }
        let accion = self.accion.map(|boton| {
            let lugar = Rect::from_x_y_ranges(x..=fin, rect.top()..=rect.bottom() - 1.0);
            let mut hijo = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(lugar)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            let r = hijo.add(boton.chico().con_tab(self.con_tab));
            fin = r.rect.left() - AIRE;
            r
        });
        if let Some(contenido) = contenido {
            let recuerdo = fila.id.with("opciones");
            let en_uso = ui.data(|d| d.get_temp(recuerdo)).unwrap_or(false);
            let mut hijo = ui.new_child(egui::UiBuilder::new().max_rect(zona));
            if !en_uso && !fila.contains_pointer() {
                // En reposo se ve menos, sin dejar de verse: está en cada renglón.
                hijo.multiply_opacity(0.8);
            }
            let boton = hijo.place(
                zona,
                BotonIcono::nuevo(
                    Icono::Opciones,
                    format!("Más opciones para {}", self.nombre),
                )
                .lado(32.0)
                .suave()
                .con_tab(self.con_tab),
            );
            let en_uso = boton.has_focus() || esta_abierto(ui.ctx(), boton.id);
            ui.data_mut(|d| d.insert_temp(recuerdo, en_uso));
            // Son dos entradas al mismo menú, y nunca están las dos abiertas a la vez.
            if esta_abierto(ui.ctx(), fila.id) || fila.secondary_clicked() {
                menu_derecho(&fila, contenido);
            } else {
                menu(&boton, contenido);
            }
            opciones = Some(boton);
        }

        if ui.is_rect_visible(rect) {
            let entra = transicion(
                ui,
                fila.id.with("entra"),
                self.marcada != Some(false),
                RAPIDO,
            );
            let foto = Rect::from_min_size(pos2(x, centro - FOTO / 2.0), Vec2::splat(FOTO));
            let p = ui.painter();
            self.miniatura
                .pintar(p, t, foto, egui::lerp(0.4..=1.0, entra));
            x = foto.right() + AIRE;
            let ancho = fin - x;
            let (nombre, cortado) = cortar_en_el_medio(ui, self.nombre, Letra::Nombre, ancho);
            // Los dos renglones miden lo mismo: el nombre y el detalle quedan a la par del centro.
            let alto_nombre = alto_de(ui, Letra::Nombre);
            let alto_detalle = alto_nombre;
            let arriba = centro - alto_nombre;
            pintar_renglon(
                p,
                &nombre,
                x,
                arriba + alto_nombre / 2.0,
                Letra::Nombre,
                mezclar(t.suave, t.tinta, entra),
            );
            let (detalle, _) = cortar_en_el_medio(ui, &self.detalle, Letra::Detalle, ancho);
            pintar_renglon(
                p,
                &detalle,
                x,
                arriba + alto_nombre + alto_detalle / 2.0,
                Letra::Detalle,
                t.suave,
            );
            if !self.ultima {
                let y = rect.bottom() - 0.5;
                p.hline(rect.x_range(), y, egui::Stroke::new(1.0, t.linea));
            }
            if cortado {
                let zona = Rect::from_min_max(pos2(x, arriba), pos2(fin, arriba + alto_nombre));
                ui.interact(zona, fila.id.with("nombre"), Sense::hover())
                    .on_hover_text(self.nombre);
            }
        }
        RespuestaFila {
            fila,
            casilla,
            accion,
            opciones,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asoman_mas_cuantos_mas_hay_pero_con_tope() {
        assert_eq!(asomados(0), 0);
        assert_eq!(asomados(1), 1);
        assert_eq!(asomados(5), 5);
        assert!((12..=16).contains(&asomados(38)));
        assert!((40..=46).contains(&asomados(1210)));
        assert_eq!(asomados(2_000_000), 46);
        assert!((0..5000).all(|n| asomados(n) <= asomados(n + 1)));
    }

    #[test]
    fn entran_los_nombres_que_pone_el_programa() {
        let ctx = egui::Context::default();
        crate::ui::instalar(&ctx, false);
        let mut salida = ctx.run_ui(Default::default(), |ui| {
            for nombre in organizador_core::categorias::nombres_de_categorias() {
                let ancho = renglon(ui, nombre, Letra::Fuerte).size().x;
                assert!(ancho <= FilaCarpeta::NOMBRE, "{nombre}: {ancho}");
            }
            // En una ventana mediana, el más largo de los que son comunes.
            let ancho = renglon(ui, "Programas e instaladores", Letra::Fuerte)
                .size()
                .x;
            assert!(ancho <= FilaCarpeta::ancho_del_nombre(386.0), "{ancho}");
        });
        salida.textures_delta.clear();
    }

    #[test]
    fn la_miniatura_no_se_deforma() {
        let r = recorte(vec2(400.0, 100.0), vec2(36.0, 36.0));
        assert_eq!(r.size(), vec2(0.25, 1.0));
        assert_eq!(r.center(), pos2(0.5, 0.5));
        let r = recorte(vec2(100.0, 200.0), vec2(100.0, 100.0));
        assert_eq!(r.size(), vec2(1.0, 0.5));
        // Una imagen vacía no puede dar una división por cero.
        assert!(recorte(Vec2::ZERO, vec2(36.0, 36.0)).is_finite());
    }
}
