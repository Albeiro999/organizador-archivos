//! Figuras que egui no trae: trazos con la notación de los SVG, polígonos con entradas y
//! cuadraditos girados. Todo con bordes suavizados a un píxel.

use std::f32::consts::{PI, TAU};

use eframe::egui;
use egui::emath::Rot2;
use egui::{pos2, vec2, Color32, Mesh, Pos2, Vec2};

/// Una línea de un dibujo, ya convertida en puntos.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Linea {
    pub puntos: Vec<Pos2>,
    pub cerrada: bool,
}

/// Convierte un trazo escrito como en SVG en líneas de puntos.
///
/// Entiende `M L H V C S A Z` y sus minúsculas (relativas), y además `O x y r`, un círculo.
/// Es para los dibujos del programa: si uno está mal escrito, se corta ahí.
pub(crate) fn camino(d: &str) -> Vec<Linea> {
    let mut lector = Lector {
        resto: d.as_bytes(),
    };
    let mut lineas: Vec<Linea> = Vec::new();
    let mut pluma = Pluma::default();
    let mut orden = b'M';
    loop {
        match lector.orden() {
            Some(o) => orden = o,
            // Números sin orden repiten la anterior; tras `M`, son líneas.
            None if lector.queda() => {
                orden = match orden {
                    b'M' => b'L',
                    b'm' => b'l',
                    o => o,
                }
            }
            None => break,
        }
        if trazar(orden, &mut lector, &mut pluma, &mut lineas).is_none() {
            debug_assert!(false, "dibujo mal escrito: {d}");
            break;
        }
    }
    for l in &mut lineas {
        l.puntos.dedup_by(|a, b| a.distance_sq(*b) < 1e-8);
        if l.cerrada
            && l.puntos.len() > 1
            && l.puntos[0].distance_sq(l.puntos[l.puntos.len() - 1]) < 1e-8
        {
            l.puntos.pop();
        }
    }
    lineas
}

#[derive(Default)]
struct Pluma {
    donde: Pos2,
    /// Hacia dónde venía la última curva, para seguirla con `S`.
    venia: Vec2,
}

/// Agrega a `lineas` lo que dice una orden. `None` si le faltan números o no la conoce.
fn trazar(
    orden: u8,
    lector: &mut Lector,
    pluma: &mut Pluma,
    lineas: &mut Vec<Linea>,
) -> Option<()> {
    let hasta = |lineas: &mut Vec<Linea>, p: Pos2| lineas.last_mut().map(|l| l.puntos.push(p));
    let ini = pluma.donde;
    let base = if orden.is_ascii_lowercase() {
        ini.to_vec2()
    } else {
        Vec2::ZERO
    };
    let venia = std::mem::take(&mut pluma.venia);
    match orden.to_ascii_uppercase() {
        b'M' => {
            pluma.donde = lector.punto()? + base;
            lineas.push(Linea {
                puntos: vec![pluma.donde],
                cerrada: false,
            });
        }
        b'L' => {
            pluma.donde = lector.punto()? + base;
            hasta(lineas, pluma.donde)?;
        }
        b'H' => {
            pluma.donde.x = lector.numero()? + base.x;
            hasta(lineas, pluma.donde)?;
        }
        b'V' => {
            pluma.donde.y = lector.numero()? + base.y;
            hasta(lineas, pluma.donde)?;
        }
        o @ (b'C' | b'S') => {
            let a = if o == b'C' {
                lector.punto()? + base
            } else {
                ini + venia
            };
            let (b, c) = (lector.punto()? + base, lector.punto()? + base);
            const PASOS: usize = 16;
            for i in 1..=PASOS {
                let t = i as f32 / PASOS as f32;
                let u = 1.0 - t;
                let p = u * u * u * ini.to_vec2()
                    + 3.0 * u * u * t * a.to_vec2()
                    + 3.0 * u * t * t * b.to_vec2()
                    + t * t * t * c.to_vec2();
                hasta(lineas, p.to_pos2())?;
            }
            pluma.donde = c;
            pluma.venia = c - b;
        }
        b'A' => {
            let radio = lector.numero()?;
            let _radio_y = lector.numero()?;
            let _giro = lector.numero()?;
            let grande = lector.numero()? != 0.0;
            let horario = lector.numero()? != 0.0;
            let fin = lector.punto()? + base;
            arco(ini, fin, radio, grande, horario, |p| {
                hasta(lineas, p);
            });
            pluma.donde = fin;
        }
        b'O' => {
            let centro = lector.punto()? + base;
            let radio = lector.numero()?;
            const LADOS: usize = 40;
            lineas.push(Linea {
                puntos: (0..LADOS)
                    .map(|i| centro + radio * Vec2::angled(i as f32 / LADOS as f32 * TAU))
                    .collect(),
                cerrada: true,
            });
        }
        b'Z' => {
            let l = lineas.last_mut()?;
            l.cerrada = true;
            pluma.donde = *l.puntos.first()?;
        }
        _ => return None,
    }
    Some(())
}

/// Arco de círculo entre dos puntos, como el `A` de los SVG (sin radios distintos ni giro).
fn arco(
    ini: Pos2,
    fin: Pos2,
    radio: f32,
    grande: bool,
    horario: bool,
    mut punto: impl FnMut(Pos2),
) {
    let media = (fin - ini) / 2.0;
    let mitad = media.length();
    if mitad == 0.0 {
        return;
    }
    let radio = radio.max(mitad);
    // Los dos centros posibles quedan a los costados de la línea que une las puntas.
    let costado = media.rot90() / mitad * (radio * radio - mitad * mitad).max(0.0).sqrt();
    let centro = ini + media + if grande == horario { costado } else { -costado };
    let desde = (ini - centro).angle();
    let mut barrido = (fin - centro).angle() - desde;
    if horario && barrido <= 0.0 {
        barrido += TAU;
    } else if !horario && barrido >= 0.0 {
        barrido -= TAU;
    }
    let pasos = (barrido.abs() / (PI / 16.0)).ceil().max(1.0) as usize;
    for i in 1..pasos {
        punto(centro + radio * Vec2::angled(desde + barrido * i as f32 / pasos as f32));
    }
    punto(fin);
}

struct Lector<'a> {
    resto: &'a [u8],
}

impl Lector<'_> {
    fn saltear(&mut self) {
        while let [b' ' | b',' | b'\n', r @ ..] = self.resto {
            self.resto = r;
        }
    }

    fn queda(&mut self) -> bool {
        self.saltear();
        !self.resto.is_empty()
    }

    fn orden(&mut self) -> Option<u8> {
        self.saltear();
        match self.resto {
            [o, r @ ..] if o.is_ascii_alphabetic() => {
                self.resto = r;
                Some(*o)
            }
            _ => None,
        }
    }

    /// Un número; termina donde empieza el siguiente aunque estén pegados (`4-4`, `.1.2`).
    fn numero(&mut self) -> Option<f32> {
        self.saltear();
        let mut largo = 0;
        let mut punto = false;
        for (i, c) in self.resto.iter().enumerate() {
            match c {
                b'-' if i == 0 => {}
                b'.' if !punto => punto = true,
                b'0'..=b'9' => {}
                _ => break,
            }
            largo = i + 1;
        }
        let (n, r) = self.resto.split_at(largo);
        self.resto = r;
        std::str::from_utf8(n).ok()?.parse().ok()
    }

    fn punto(&mut self) -> Option<Pos2> {
        Some(pos2(self.numero()?, self.numero()?))
    }
}

/// Agrega a `mesh` un polígono relleno, que puede tener entradas pero no cruzarse.
/// `pixel`: cuánto mide un píxel en puntos, para suavizar el borde.
pub(crate) fn rellenar(mesh: &mut Mesh, puntos: &[Pos2], color: Color32, pixel: f32) {
    let n = puntos.len();
    if n < 3 {
        return;
    }
    let area: f32 = (0..n)
        .map(|i| {
            let (a, b) = (puntos[i], puntos[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    let sentido = area.signum();
    // Hacia afuera en cada punto: promedio de las normales de los dos lados que se juntan.
    let normal = |a: Pos2, b: Pos2| sentido * vec2(b.y - a.y, a.x - b.x).normalized();
    let base = mesh.vertices.len() as u32;
    for i in 0..n {
        let (a, p, b) = (puntos[(i + n - 1) % n], puntos[i], puntos[(i + 1) % n]);
        let (n1, n2) = (normal(a, p), normal(p, b));
        let suma = (n1 + n2) / 2.0;
        // En las puntas el borde se aleja más, con tope para que no salga una espina.
        let afuera = suma / suma.length_sq().max(0.25) * (pixel / 2.0);
        mesh.colored_vertex(p - afuera, color);
        mesh.colored_vertex(p + afuera, Color32::TRANSPARENT);
    }
    for i in 0..n as u32 {
        let j = (i + 1) % n as u32;
        let (d1, f1, d2, f2) = (2 * i, 2 * i + 1, 2 * j, 2 * j + 1);
        mesh.add_triangle(base + d1, base + d2, base + f2);
        mesh.add_triangle(base + d1, base + f2, base + f1);
    }
    // Se recortan orejas hasta que queda un triángulo.
    let mut quedan: Vec<u32> = (0..n as u32).collect();
    while quedan.len() > 2 {
        let m = quedan.len();
        let oreja = (0..m).find(|&i| {
            let (ia, ib, ic) = (quedan[(i + m - 1) % m], quedan[i], quedan[(i + 1) % m]);
            let (a, b, c) = (
                puntos[ia as usize],
                puntos[ib as usize],
                puntos[ic as usize],
            );
            let cruz = |o: Pos2, p: Pos2, q: Pos2| {
                sentido * ((p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x))
            };
            cruz(a, b, c) > 0.0
                && quedan.iter().all(|&j| {
                    let p = puntos[j as usize];
                    j == ia
                        || j == ib
                        || j == ic
                        || cruz(a, b, p) < 0.0
                        || cruz(b, c, p) < 0.0
                        || cruz(c, a, p) < 0.0
                })
        });
        // Si no hay ninguna (puntos en línea), sacar cualquiera no se nota.
        let i = oreja.unwrap_or(0);
        let (a, b, c) = (quedan[(i + m - 1) % m], quedan[i], quedan[(i + 1) % m]);
        mesh.add_triangle(base + 2 * a, base + 2 * b, base + 2 * c);
        quedan.remove(i);
    }
}

/// Un cuadradito: la figura que representa a los archivos en todo el programa.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Cuadradito {
    pub centro: Pos2,
    pub lado: f32,
    pub radio: f32,
    /// En radianes.
    pub giro: f32,
    pub color: Color32,
}

/// Puntos por esquina. Con cinco no se ve el quiebre ni a escala 3.
const ESQUINA: usize = 5;

/// Agrega un cuadradito a `mesh`, con el borde suavizado.
pub(crate) fn cuadradito(mesh: &mut Mesh, c: &Cuadradito, pixel: f32) {
    let mitad = c.lado / 2.0;
    let radio = c.radio.min(mitad);
    let giro = Rot2::from_angle(c.giro);
    let base = mesh.vertices.len() as u32;
    let n = (4 * ESQUINA) as u32;
    for k in 0..4 {
        let signo = [
            vec2(1.0, 1.0),
            vec2(-1.0, 1.0),
            vec2(-1.0, -1.0),
            vec2(1.0, -1.0),
        ][k];
        let centro = signo * (mitad - radio);
        for i in 0..ESQUINA {
            let a = (k as f32 + i as f32 / (ESQUINA - 1) as f32) * PI / 2.0;
            let hacia = Vec2::angled(a);
            let borde = centro + hacia * radio;
            mesh.colored_vertex(c.centro + giro * (borde - hacia * pixel / 2.0), c.color);
            mesh.colored_vertex(
                c.centro + giro * (borde + hacia * pixel / 2.0),
                Color32::TRANSPARENT,
            );
        }
    }
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.add_triangle(base + 2 * i, base + 2 * j, base + 2 * j + 1);
        mesh.add_triangle(base + 2 * i, base + 2 * j + 1, base + 2 * i + 1);
        if i >= 2 {
            mesh.add_triangle(base, base + 2 * (i - 1), base + 2 * i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(mesh: &Mesh) -> f32 {
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| {
                t.iter()
                    .all(|i| mesh.vertices[*i as usize].color != Color32::TRANSPARENT)
            })
            .map(|t| {
                let [a, b, c] = t.map(|i| mesh.vertices[i as usize].pos);
                ((b - a).x * (c - a).y - (b - a).y * (c - a).x).abs() / 2.0
            })
            .sum()
    }

    #[test]
    fn lee_numeros_pegados_y_ordenes_repetidas() {
        let l = camino("M3 13l4-4 3 3.5.5-1H9V.5");
        assert_eq!(
            l[0].puntos,
            [
                pos2(3.0, 13.0),
                pos2(7.0, 9.0),
                pos2(10.0, 12.5),
                pos2(10.5, 11.5),
                pos2(9.0, 11.5),
                pos2(9.0, 0.5),
            ]
        );
        assert!(!l[0].cerrada);
    }

    #[test]
    fn un_cuadrado_cerrado_vuelve_al_principio() {
        let l = camino("M3 5h14v10H3z M1 1h2");
        assert_eq!(l.len(), 2);
        assert!(l[0].cerrada);
        assert_eq!(l[0].puntos.len(), 4);
    }

    /// `S` sigue derecho desde donde venía la curva anterior.
    #[test]
    fn las_curvas_seguidas_no_hacen_quiebre() {
        let corta = camino("M4 5C4 3.9 6.7 3 10 3s6 .9 6 2");
        let larga = camino("M4 5C4 3.9 6.7 3 10 3C13.3 3 16 3.9 16 5");
        for (a, b) in corta[0].puntos.iter().zip(&larga[0].puntos) {
            assert!(a.distance(*b) < 1e-4, "{a:?} {b:?}");
        }
    }

    /// Los cuatro arcos posibles entre dos puntos, por el lado en que pasan.
    #[test]
    fn los_arcos_van_para_el_lado_que_dicen() {
        let pasa_por = |d: &str, x: f32, y: f32| {
            let l = camino(d);
            let cerca = l[0].puntos.iter().map(|p| p.distance(pos2(x, y)));
            cerca.fold(f32::MAX, f32::min) < 0.1
        };
        // Media vuelta de (0,0) a (2,0): horario pasa por arriba (y negativa).
        assert!(pasa_por("M0 0a1 1 0 0 1 2 0", 1.0, -1.0));
        assert!(pasa_por("M0 0a1 1 0 0 0 2 0", 1.0, 1.0));
        // De (0,1) a (1,0): un cuarto de vuelta y tres cuartos, para cada lado.
        let k = std::f32::consts::FRAC_1_SQRT_2;
        assert!(pasa_por("M0 1a1 1 0 0 1 1-1", 1.0 - k, 1.0 - k));
        assert!(pasa_por("M0 1a1 1 0 0 0 1-1", k, k));
        assert!(pasa_por("M0 1a1 1 0 1 1 1-1", -k, -k));
        assert!(pasa_por("M0 1a1 1 0 1 0 1-1", 1.0 + k, 1.0 + k));
    }

    #[test]
    fn un_poligono_con_entradas_se_rellena_justo() {
        // Una L de 3 unidades cuadradas, en los dos sentidos.
        let mut ele = [
            pos2(0.0, 0.0),
            pos2(1.0, 0.0),
            pos2(1.0, 1.0),
            pos2(2.0, 1.0),
            pos2(2.0, 2.0),
            pos2(0.0, 2.0),
        ];
        for _ in 0..2 {
            let mut mesh = Mesh::default();
            rellenar(&mut mesh, &ele, Color32::WHITE, 0.0);
            assert!((area(&mesh) - 3.0).abs() < 1e-4);
            ele.reverse();
        }
    }

    #[test]
    fn el_cuadradito_mide_lo_mismo_girado() {
        for giro in [0.0, 0.4, 2.0] {
            let mut mesh = Mesh::default();
            cuadradito(
                &mut mesh,
                &Cuadradito {
                    centro: pos2(50.0, 50.0),
                    lado: 10.0,
                    radio: 2.5,
                    giro,
                    color: Color32::WHITE,
                },
                0.0,
            );
            // Las esquinas redondeadas sacan (4 − π)·r², y un poco más por ser de pocos lados.
            let esperada = 100.0 - (4.0 - PI) * 2.5 * 2.5;
            assert!((area(&mesh) - esperada).abs() < 1.0, "{}", area(&mesh));
        }
    }
}
