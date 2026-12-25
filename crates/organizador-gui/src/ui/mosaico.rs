//! El mosaico: cada cuadradito representa unos cuantos archivos. En el desorden están tirados y
//! girados; al ordenar vuelan y se acomodan en filas, una por carpeta de destino.
//!
//! El mismo mosaico sirve para la vista previa (Ahora y Ordenada) y para mostrar cómo avanza la
//! operación de verdad. Cada cuadradito va de donde está a donde le toca, así que se puede
//! cambiar de idea a mitad de camino sin que nada salte.
//!
//! ```ignore
//! mosaico.vista(ui, ordenada);            // o mosaico.progreso(ui, 0.4);
//! mosaico.pintar(ui, columna, &zonas);    // una zona por carpeta, al lado de su nombre
//! ```

use eframe::egui;
use egui::emath::easing::cubic_out;
use egui::{lerp, pos2, vec2, Mesh, Painter, Pos2, Rect, Response, Sense, Ui, Vec2, Widget};

use super::dibujo::{cuadradito, Cuadradito};
use super::tema::Tema;

/// Lo que tarda todo en acomodarse, en segundos.
pub const DURACION: f64 = RETRASO + VUELO;
/// Hasta cuánto espera el último en salir. Sale antes la fila de arriba.
const RETRASO: f64 = 0.25;
/// Lo que vuela cada uno.
const VUELO: f64 = 0.45;

/// Cuadraditos en total, más o menos: con más no se distinguen y se amontonan.
const TOTAL: usize = 210;
/// Los que entran cómodos en una fila: si casi todo va a la misma carpeta, manda este.
const POR_FILA: usize = 96;

/// Medidas de un cuadradito acomodado, en puntos.
const LADO: f32 = 9.0;
const PASO: f32 = 11.4;
/// Radio de las esquinas respecto del lado.
const REDONDO: f32 = 0.278;
/// Tirados se ven un poco más grandes, como más cerca.
const TIRADO: f32 = 1.25;

/// Una carpeta de destino y lo que le toca.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grupo {
    carpeta: String,
    /// Categoría (que da el color) y cantidad de archivos.
    partes: Vec<(String, usize)>,
}

impl Grupo {
    /// Una carpeta que es una categoría: todos sus cuadraditos llevan el color de ella.
    pub fn nuevo(carpeta: impl Into<String>, cantidad: usize) -> Self {
        let carpeta = carpeta.into();
        Grupo {
            partes: vec![(carpeta.clone(), cantidad)],
            carpeta,
        }
    }

    /// Una carpeta con archivos de varias categorías (`2024`, `Facturas`): los cuadraditos
    /// llevan el color de lo que hay adentro.
    pub fn mezclado<C: Into<String>>(
        carpeta: impl Into<String>,
        partes: impl IntoIterator<Item = (C, usize)>,
    ) -> Self {
        Grupo {
            carpeta: carpeta.into(),
            partes: partes.into_iter().map(|(c, n)| (c.into(), n)).collect(),
        }
    }

    pub fn cantidad(&self) -> usize {
        self.partes.iter().map(|p| p.1).sum()
    }
}

/// Un cuadradito y su viaje entre el desorden (0) y su lugar (1).
#[derive(Debug, Clone)]
struct Ficha {
    grupo: usize,
    /// Lugar dentro de su grupo.
    orden: usize,
    categoria: usize,
    /// Dónde está tirado, de 0 a 1 dentro del área.
    tirada: Pos2,
    giro: f32,
    /// Hacia dónde se abre la curva del vuelo, de -1 a 1.
    curva: f32,
    /// Con qué avance de la operación le toca salir, de 0 a 1.
    turno: f32,
    desde: f32,
    hasta: f32,
    sale: f64,
}

impl Ficha {
    /// Cuánto hizo del camino, ya con la curva de salida suave.
    fn camino(&self, ahora: f64) -> f32 {
        // Sin animaciones la hora es la última que existe: restarle otra no dice nada.
        if self.quieta(ahora) {
            return self.hasta;
        }
        let t = ((ahora - self.sale) / VUELO).clamp(0.0, 1.0) as f32;
        lerp(self.desde..=self.hasta, cubic_out(t))
    }

    fn quieta(&self, ahora: f64) -> bool {
        self.desde == self.hasta || ahora >= self.sale + VUELO
    }

    fn mandar(&mut self, hasta: f32, sale: f64, ahora: f64) {
        if self.hasta != hasta {
            // Sin animaciones (ver `reloj`) no hay vuelo: ya está ahí.
            self.desde = if ahora < f64::MAX {
                self.camino(ahora)
            } else {
                hasta
            };
            self.hasta = hasta;
            self.sale = sale;
        }
    }
}

/// Cómo está el mosaico ahora.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Recuento {
    /// Los que todavía están donde estaban.
    pub esperan: usize,
    pub en_vuelo: usize,
    /// Los que ya están en su lugar.
    pub llegaron: usize,
}

/// Los cuadraditos de una carpeta que se ordena. Ver el módulo.
#[derive(Debug, Clone)]
pub struct Mosaico {
    grupos: Vec<Grupo>,
    categorias: Vec<String>,
    por_ficha: usize,
    fichas: Vec<Ficha>,
    /// Falso hasta que se dice cómo mostrarlo: la primera vez aparece así, sin volar.
    puesto: bool,
}

impl Mosaico {
    /// `semilla`: la ruta de la carpeta que se ordena. Con la misma, el desorden es el mismo.
    pub fn nuevo(semilla: &str, grupos: Vec<Grupo>) -> Self {
        let total: usize = grupos.iter().map(Grupo::cantidad).sum();
        let mayor = grupos.iter().map(Grupo::cantidad).max().unwrap_or(0);
        let por_ficha = total.div_ceil(TOTAL).max(mayor.div_ceil(POR_FILA)).max(1);
        let mut categorias: Vec<String> = Vec::new();
        let mut fichas = Vec::new();
        for (g, grupo) in grupos.iter().enumerate() {
            let cantidades: Vec<usize> = grupo.partes.iter().map(|p| p.1).collect();
            let reparto = repartir(&cantidades, fichas_para(grupo.cantidad(), por_ficha));
            let en_grupo: usize = reparto.iter().sum();
            let mut orden = 0;
            for ((categoria, _), n) in grupo.partes.iter().zip(reparto) {
                let c = categorias
                    .iter()
                    .position(|c| c == categoria)
                    .unwrap_or_else(|| {
                        categorias.push(categoria.clone());
                        categorias.len() - 1
                    });
                for _ in 0..n {
                    let mut azar = Azar::de(&[semilla, &grupo.carpeta], orden as u64);
                    fichas.push(Ficha {
                        grupo: g,
                        orden,
                        categoria: c,
                        tirada: Pos2::ZERO,
                        giro: azar.entre(-3.0, 3.0),
                        curva: azar.entre(-1.0, 1.0),
                        // Todas las filas avanzan parejas, con un poco de desprolijidad.
                        turno: ((orden as f32 + azar.entre(0.1, 0.9)) / en_grupo as f32)
                            .clamp(0.001, 1.0),
                        desde: 0.0,
                        hasta: 0.0,
                        sale: 0.0,
                    });
                    orden += 1;
                }
            }
        }
        let lugares = desparramar(
            fichas.len(),
            fichas.iter().map(|f| {
                Azar::de(
                    &[semilla, &grupos[f.grupo].carpeta, "lugar"],
                    f.orden as u64,
                )
            }),
        );
        for (f, lugar) in fichas.iter_mut().zip(lugares) {
            f.tirada = lugar;
        }
        Mosaico {
            grupos,
            categorias,
            por_ficha,
            fichas,
            puesto: false,
        }
    }

    pub fn grupos(&self) -> &[Grupo] {
        &self.grupos
    }

    /// Cuántos archivos representa cada cuadradito.
    pub fn archivos_por_cuadradito(&self) -> usize {
        self.por_ficha
    }

    /// La aclaración para quien quiera contar: «Cada cuadradito son 6 archivos».
    pub fn leyenda(&self) -> String {
        match self.por_ficha {
            1 => "Cada cuadradito es un archivo".to_owned(),
            n => format!("Cada cuadradito son {n} archivos"),
        }
    }

    /// Cuántos cuadraditos tiene cada grupo.
    pub fn cuadraditos(&self, grupo: usize) -> usize {
        self.fichas.iter().filter(|f| f.grupo == grupo).count()
    }

    /// Muestra cómo está ahora la carpeta o cómo quedaría. Se llama en cada cuadro: cuando
    /// `ordenada` cambia, los cuadraditos vuelan.
    pub fn vista(&mut self, ui: &Ui, ordenada: bool) {
        self.vista_a_las(ordenada, reloj(ui));
    }

    /// Muestra una operación que va por `hecho` (0 a 1): sale volando lo que ya se movió y el
    /// resto espera. Se llama en cada cuadro.
    pub fn progreso(&mut self, ui: &Ui, hecho: f32) {
        self.progreso_a_las(hecho, reloj(ui));
    }

    /// Como [`Mosaico::vista`], con la hora dada (en segundos, la de `InputState::time`).
    pub fn vista_a_las(&mut self, ordenada: bool, ahora: f64) {
        let hasta = f32::from(u8::from(ordenada));
        if !std::mem::replace(&mut self.puesto, true) {
            return self.dejar(hasta);
        }
        let filas = self.grupos.len().max(2) - 1;
        for f in &mut self.fichas {
            // La fila de arriba sale primero; dentro de cada una, de izquierda a derecha.
            let fila = f.grupo as f64 / filas as f64;
            let retraso = RETRASO * (0.75 * fila + 0.25 * f64::from(f.turno));
            f.mandar(hasta, ahora + retraso, ahora);
        }
    }

    /// Como [`Mosaico::progreso`], con la hora dada.
    pub fn progreso_a_las(&mut self, hecho: f32, ahora: f64) {
        self.puesto = true;
        for f in &mut self.fichas {
            let hasta = f32::from(u8::from(hecho >= f.turno));
            // Si llegan varios de golpe, que no salgan pegados.
            let retraso = 0.12 * f64::from(f.curva.abs());
            f.mandar(hasta, ahora + retraso, ahora);
        }
    }

    /// Los pone de una donde van, sin volar.
    fn dejar(&mut self, donde: f32) {
        for f in &mut self.fichas {
            f.desde = donde;
            f.hasta = donde;
        }
    }

    /// Cuánto hicieron de su camino los de un grupo, de 0 a 1. Sirve para que el nombre de la
    /// carpeta aparezca a la par de sus cuadraditos.
    pub fn llegada(&self, ui: &Ui, grupo: usize) -> f32 {
        self.llegada_a_las(grupo, reloj(ui))
    }

    /// Como [`Mosaico::llegada`], con la hora dada.
    pub fn llegada_a_las(&self, grupo: usize, ahora: f64) -> f32 {
        let suyas = self.fichas.iter().filter(|f| f.grupo == grupo);
        let (suma, n) = suyas.fold((0.0, 0), |(s, n), f| (s + f.camino(ahora), n + 1));
        if n == 0 {
            1.0
        } else {
            suma / n as f32
        }
    }

    /// Si hay alguno moviéndose.
    pub fn en_movimiento(&self, ahora: f64) -> bool {
        self.fichas.iter().any(|f| !f.quieta(ahora))
    }

    pub fn recuento(&self, ahora: f64) -> Recuento {
        let mut r = Recuento::default();
        for f in &self.fichas {
            match (f.quieta(ahora), f.hasta) {
                (false, _) => r.en_vuelo += 1,
                (true, h) if h > 0.0 => r.llegaron += 1,
                _ => r.esperan += 1,
            }
        }
        r
    }

    /// Dibuja el mosaico. `desorden`: dónde se desparraman. `filas`: para cada grupo, el lugar
    /// donde se acomodan los suyos, centrados en el alto; los que no están a la vista pueden ir
    /// como [`Rect::NOTHING`].
    ///
    /// Pide otro cuadro solo mientras algo se mueve.
    pub fn pintar(&self, ui: &Ui, desorden: Rect, filas: &[Rect]) {
        let ahora = reloj(ui);
        self.pintar_a_las(ui.painter(), Tema::de(ui), desorden, filas, ahora);
        if self.en_movimiento(ahora) {
            ui.request_repaint();
        }
    }

    /// Como [`Mosaico::pintar`], con la hora dada y sin pedir otro cuadro.
    pub fn pintar_a_las(&self, p: &Painter, t: &Tema, desorden: Rect, filas: &[Rect], ahora: f64) {
        let colores: Vec<_> = self.categorias.iter().map(|c| t.color_de(c)).collect();
        let pixel = 1.0 / p.pixels_per_point();
        let grilla = self.grilla(filas, pixel);
        let mut mesh = Mesh::default();
        // Los que vuelan pasan por encima de los quietos.
        for volando in [false, true] {
            for f in self.fichas.iter().filter(|f| f.quieta(ahora) != volando) {
                let c = f.camino(ahora);
                let Some(lugar) = self.lugar(f, desorden, filas, &grilla, c) else {
                    continue;
                };
                cuadradito(
                    &mut mesh,
                    &Cuadradito {
                        centro: lugar,
                        lado: grilla.lado * lerp(TIRADO..=1.0, c),
                        radio: grilla.lado * REDONDO * lerp(TIRADO..=1.0, c),
                        giro: f.giro * (1.0 - c),
                        color: colores[f.categoria],
                    },
                    pixel,
                );
            }
        }
        if !mesh.is_empty() {
            p.add(mesh);
        }
    }

    /// El centro de un cuadradito que hizo `c` de su camino.
    fn lugar(
        &self,
        f: &Ficha,
        desorden: Rect,
        filas: &[Rect],
        grilla: &Grilla,
        c: f32,
    ) -> Option<Pos2> {
        let margen = grilla.lado * TIRADO * 0.7;
        let zona = desorden.shrink(margen.min(desorden.width().min(desorden.height()) / 2.0));
        let tirada = zona.lerp_inside(f.tirada.to_vec2());
        let fila = filas.get(f.grupo).filter(|r| r.is_positive());
        let (Some(fila), true) = (fila, c > 0.0) else {
            // Su fila no está a la vista: mientras espera se ve; acomodado, no.
            return (c <= 0.0).then_some(tirada);
        };
        let destino = grilla.centro(
            fila.left_center(),
            grilla.columnas(fila.width()),
            f.orden,
            self.cuadraditos_de(f.grupo),
        );
        if c >= 1.0 {
            return Some(destino);
        }
        // No van derecho: se abren un poco, cada uno para su lado.
        let viaje = destino - tirada;
        let desvio = viaje.rot90() * (0.12 * f.curva * (c * std::f32::consts::PI).sin());
        Some(tirada + c * viaje + desvio)
    }

    fn cuadraditos_de(&self, grupo: usize) -> usize {
        // Están seguidos: el último del grupo dice cuántos son.
        let hasta = self.fichas.partition_point(|f| f.grupo <= grupo);
        hasta.checked_sub(1).map_or(0, |i| self.fichas[i].orden + 1)
    }

    /// El tamaño es el mismo para todas las filas (si no, no se podrían comparar), y se achica
    /// si en alguna no entran.
    fn grilla(&self, filas: &[Rect], pixel: f32) -> Grilla {
        let mut paso = PASO;
        for (g, fila) in filas.iter().enumerate().take(self.grupos.len()) {
            if fila.is_positive() {
                let n = self.cuadraditos_de(g);
                while paso > 4.0 && !Grilla::nueva(paso, pixel).entran(n, *fila) {
                    paso *= 0.94;
                }
            }
        }
        Grilla::nueva(paso, pixel)
    }
}

/// Cómo se acomodan, en múltiplos de un píxel para que los bordes queden nítidos.
#[derive(Debug, Clone, Copy)]
struct Grilla {
    paso: f32,
    lado: f32,
    pixel: f32,
}

impl Grilla {
    fn nueva(paso: f32, pixel: f32) -> Self {
        let entero = |v: f32| (v / pixel).round().max(1.0) * pixel;
        let lado = entero(paso * LADO / PASO);
        Grilla {
            paso: entero(paso).max(lado + pixel),
            lado,
            pixel,
        }
    }

    fn columnas(&self, ancho: f32) -> usize {
        (((ancho + self.paso - self.lado) / self.paso).floor() as usize).max(1)
    }

    fn alto(&self, renglones: usize) -> f32 {
        renglones as f32 * self.paso - (self.paso - self.lado)
    }

    fn entran(&self, n: usize, fila: Rect) -> bool {
        let renglones = n.div_ceil(self.columnas(fila.width()));
        self.alto(renglones) <= fila.height()
    }

    /// El centro del cuadradito `i` de `n`. `desde`: borde izquierdo y mitad del alto.
    fn centro(&self, desde: Pos2, columnas: usize, i: usize, n: usize) -> Pos2 {
        let redondo = |v: f32| (v / self.pixel).round() * self.pixel;
        let arriba = redondo(desde.y - self.alto(n.div_ceil(columnas)) / 2.0);
        pos2(
            redondo(desde.x) + (i % columnas) as f32 * self.paso + self.lado / 2.0,
            arriba + (i / columnas) as f32 * self.paso + self.lado / 2.0,
        )
    }
}

/// La hora para animar. Sin animaciones, una en la que ya llegó todo.
fn reloj(ui: &Ui) -> f64 {
    if super::animado(ui) {
        ui.input(|i| i.time)
    } else {
        f64::MAX
    }
}

/// Cuántos cuadraditos le tocan a una carpeta: siempre al menos uno.
fn fichas_para(archivos: usize, por_ficha: usize) -> usize {
    match archivos {
        0 => 0,
        n => ((n + por_ficha / 2) / por_ficha).max(1),
    }
}

/// Reparte `fichas` en proporción a `cantidades`, sin que sobre ni falte ninguna.
fn repartir(cantidades: &[usize], fichas: usize) -> Vec<usize> {
    let total: usize = cantidades.iter().sum();
    if total == 0 {
        return vec![0; cantidades.len()];
    }
    let mut acumulado = 0;
    let mut dadas = 0;
    cantidades
        .iter()
        .map(|c| {
            acumulado += c;
            let hasta = (acumulado * fichas + total / 2) / total;
            let n = hasta - dadas;
            dadas = hasta;
            n
        })
        .collect()
}

/// Lugares al azar en un cuadrado de lado 1. Tienen que parecer tirados, con claros y montones,
/// pero sin taparse: se prueba hasta que uno no caiga encima de otro.
fn desparramar(n: usize, azares: impl Iterator<Item = Azar>) -> Vec<Pos2> {
    const INTENTOS: usize = 12;
    // Una parte de lo que habría entre uno y otro si estuvieran repartidos parejo.
    let cerca_de_mas = 0.46 / (n.max(1) as f32).sqrt();
    let mut lugares: Vec<Pos2> = Vec::with_capacity(n);
    for mut azar in azares {
        let mut mejor = (f32::MIN, Pos2::ZERO);
        for _ in 0..INTENTOS {
            let p = pos2(azar.entre(0.0, 1.0), azar.entre(0.0, 1.0));
            let cerca = lugares
                .iter()
                .map(|q| p.distance_sq(*q))
                .fold(f32::MAX, f32::min)
                .sqrt();
            if cerca > mejor.0 {
                mejor = (cerca, p);
            }
            // Con esto alcanza: si se buscara siempre el más lejano quedarían en fila.
            if cerca > cerca_de_mas {
                break;
            }
        }
        lugares.push(mejor.1);
    }
    lugares
}

/// Lugares y giros para `n` cuadraditos tirados, de 0 a 1 y en radianes.
pub(crate) fn tirados(semilla: &str, n: usize) -> Vec<(Pos2, f32)> {
    let azar = |i: usize| Azar::de(&[semilla], i as u64);
    desparramar(n, (0..n).map(azar))
        .into_iter()
        .enumerate()
        .map(|(i, p)| (p, Azar::de(&[semilla, "giro"], i as u64).entre(-0.8, 0.8)))
        .collect()
}

/// Números al azar que con la misma semilla salen siempre iguales.
struct Azar(u64);

impl Azar {
    fn de(semilla: &[&str], n: u64) -> Self {
        // FNV-1a; el separador evita que ["ab", "c"] y ["a", "bc"] den lo mismo.
        let bytes = semilla
            .iter()
            .flat_map(|s| s.bytes().chain([0xff]))
            .chain(n.to_le_bytes());
        Azar(bytes.fold(0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        }))
    }

    /// SplitMix64.
    fn siguiente(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn entre(&mut self, a: f32, b: f32) -> f32 {
        let t = (self.siguiente() >> 40) as f32 / (1u64 << 24) as f32;
        a + t * (b - a)
    }
}

/// Unos pocos cuadraditos en hilera, para resumir una operación en una línea.
#[must_use = "hay que agregarlo con ui.add(…)"]
pub struct Hilera<'a> {
    partes: &'a [(&'a str, usize)],
    lado: f32,
    ancho: f32,
    maximo: usize,
}

impl<'a> Hilera<'a> {
    /// `partes`: categoría y cantidad de archivos.
    pub fn nueva(partes: &'a [(&'a str, usize)]) -> Self {
        Hilera {
            partes,
            lado: 8.0,
            ancho: 150.0,
            maximo: 42,
        }
    }

    pub fn lado(mut self, lado: f32) -> Self {
        self.lado = lado;
        self
    }

    /// Pasa de renglón al llegar a este ancho.
    pub fn ancho(mut self, ancho: f32) -> Self {
        self.ancho = ancho;
        self
    }

    /// Con más archivos, cada cuadradito representa varios.
    pub fn maximo(mut self, maximo: usize) -> Self {
        self.maximo = maximo.max(1);
        self
    }
}

impl Widget for Hilera<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let total: usize = self.partes.iter().map(|p| p.1).sum();
        let por_ficha = total.div_ceil(self.maximo).max(1);
        let fichas: Vec<&str> = self
            .partes
            .iter()
            .flat_map(|(c, n)| std::iter::repeat_n(*c, fichas_para(*n, por_ficha)))
            .collect();
        let pixel = 1.0 / ui.pixels_per_point();
        let grilla = Grilla::nueva(self.lado * 1.3125, pixel);
        let lado = (self.lado / pixel).round() * pixel;
        let grilla = Grilla { lado, ..grilla };
        // Renglones parejos: que no quede uno solo con lo que sobró.
        let renglones = fichas.len().div_ceil(grilla.columnas(self.ancho)).max(1);
        let columnas = fichas.len().div_ceil(renglones).max(1);
        let usadas = fichas.len().min(columnas);
        let tamano = if fichas.is_empty() {
            Vec2::ZERO
        } else {
            vec2(
                usadas as f32 * grilla.paso - (grilla.paso - grilla.lado),
                grilla.alto(renglones),
            )
        };
        let (rect, r) = ui.allocate_exact_size(tamano, Sense::hover());
        if ui.is_rect_visible(rect) && !fichas.is_empty() {
            let t = Tema::de(ui);
            let mut mesh = Mesh::default();
            for (i, categoria) in fichas.iter().enumerate() {
                cuadradito(
                    &mut mesh,
                    &Cuadradito {
                        centro: grilla.centro(rect.left_center(), columnas, i, fichas.len()),
                        lado,
                        radio: lado * 0.3,
                        giro: 0.0,
                        color: t.color_de(categoria),
                    },
                    pixel,
                );
            }
            ui.painter().add(mesh);
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_animaciones_llegan_de_golpe() {
        let grupos = vec![Grupo::nuevo("Imágenes", 5)];
        let mut m = Mosaico::nuevo("/d", grupos);
        for ordenada in [false, true, false, true] {
            m.vista_a_las(ordenada, f64::MAX);
            assert!(!m.en_movimiento(f64::MAX));
            assert_eq!(m.llegada_a_las(0, f64::MAX), f32::from(u8::from(ordenada)));
        }
        m.vista_a_las(false, f64::MAX);
        m.progreso_a_las(1.0, f64::MAX);
        assert_eq!(m.recuento(f64::MAX).llegaron, m.cuadraditos(0));
    }
}
