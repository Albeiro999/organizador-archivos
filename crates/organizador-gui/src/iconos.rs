//! Íconos dibujados con el `Painter` (no dependen de ninguna fuente).
//!
//! Cada ícono se dibuja en una grilla de 24x24 centrada en `centro` y escalada
//! a `tam` píxeles.

use eframe::egui::{
    epaint::PathShape, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind,
};

/// Íconos disponibles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icono {
    /// Carpeta con contorno.
    Carpeta,
    /// Carpeta rellena.
    CarpetaLlena,
    /// Cruz (cerrar / quitar).
    Equis,
    /// Lupa.
    Buscar,
    /// Reloj (historial).
    Reloj,
    /// Cuadrícula (ordenar).
    Cuadricula,
    /// Sol (tema claro).
    Sol,
    /// Luna (tema oscuro).
    Luna,
    /// Monitor (tema del sistema).
    Monitor,
    /// Flecha de deshacer.
    Deshacer,
    /// Tilde.
    Tilde,
    /// Triángulo de atención.
    Alerta,
    /// Más.
    Mas,
    /// Chevron hacia abajo.
    ChevAbajo,
    /// Chevron hacia la derecha.
    ChevDer,
    /// Flecha hacia la derecha.
    FlechaDer,
}

/// Dibuja `icono` centrado en `centro`, de `tam` píxeles de lado.
pub fn dibujar(painter: &Painter, icono: Icono, centro: Pos2, tam: f32, color: Color32) {
    let k = tam / 24.0;
    let p = |x: f32, y: f32| Pos2::new(centro.x + x * k, centro.y + y * k);
    let trazo = Stroke::new((tam * 0.085).max(1.4), color);
    let linea = |pts: &[(f32, f32)]| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| p(x, y)).collect();
        painter.add(Shape::line(v, trazo));
    };
    let cerrada = |pts: &[(f32, f32)]| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| p(x, y)).collect();
        painter.add(PathShape::closed_line(v, trazo));
    };
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_two_pos(p(x0, y0), p(x1, y1));
    let r = |v: f32| CornerRadius::same((v * k).round().clamp(0.0, 255.0) as u8);
    match icono {
        Icono::Carpeta => {
            painter.rect_stroke(
                rect(-10.0, -5.0, 10.0, 8.5),
                r(3.0),
                trazo,
                StrokeKind::Middle,
            );
            linea(&[(-10.0, -5.0), (-10.0, -8.0), (-3.5, -8.0), (-0.5, -5.0)]);
        }
        Icono::CarpetaLlena => {
            painter.rect_filled(rect(-10.0, -5.5, 10.0, 8.5), r(3.0), color);
            painter.add(Shape::convex_polygon(
                vec![p(-10.0, -8.0), p(-3.5, -8.0), p(-0.5, -4.5), p(-10.0, -4.5)],
                color,
                Stroke::NONE,
            ));
        }
        Icono::Equis => {
            linea(&[(-6.0, -6.0), (6.0, 6.0)]);
            linea(&[(-6.0, 6.0), (6.0, -6.0)]);
        }
        Icono::Buscar => {
            painter.circle_stroke(p(-2.0, -2.0), 7.0 * k, trazo);
            linea(&[(3.0, 3.0), (9.0, 9.0)]);
        }
        Icono::Reloj => {
            painter.circle_stroke(p(0.0, 0.0), 9.5 * k, trazo);
            linea(&[(0.0, -5.0), (0.0, 0.0), (4.0, 3.0)]);
        }
        Icono::Cuadricula => {
            for (x, y) in [(-9.0, -9.0), (1.0, -9.0), (-9.0, 1.0), (1.0, 1.0)] {
                painter.rect_stroke(
                    rect(x, y, x + 8.0, y + 8.0),
                    r(2.5),
                    trazo,
                    StrokeKind::Middle,
                );
            }
        }
        Icono::Sol => {
            painter.circle_stroke(p(0.0, 0.0), 4.6 * k, trazo);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (s, c) = a.sin_cos();
                linea(&[(c * 7.8, s * 7.8), (c * 10.3, s * 10.3)]);
            }
        }
        Icono::Luna => luna(painter, centro, k, trazo),
        Icono::Monitor => {
            painter.rect_stroke(
                rect(-10.0, -8.0, 10.0, 4.5),
                r(2.5),
                trazo,
                StrokeKind::Middle,
            );
            linea(&[(0.0, 4.5), (0.0, 9.0)]);
            linea(&[(-4.5, 9.0), (4.5, 9.0)]);
        }
        Icono::Deshacer => {
            // flecha hacia la izquierda y codo redondeado hacia abajo, a la derecha
            let (cx, cy, rad) = (3.0_f32, 2.5_f32, 5.5_f32);
            linea(&[(-4.5, -7.0), (-8.5, -3.0), (-4.5, 1.0)]);
            let mut arco: Vec<(f32, f32)> = vec![(-8.5, -3.0), (cx, -3.0)];
            for i in 0..=10 {
                let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 10.0;
                arco.push((cx + rad * a.cos(), cy + rad * a.sin()));
            }
            arco.push((-2.0, cy + rad));
            linea(&arco);
        }
        Icono::Tilde => linea(&[(-8.0, 0.5), (-3.0, 5.5), (8.0, -6.0)]),
        Icono::Alerta => {
            cerrada(&[(0.0, -9.5), (10.0, 7.5), (-10.0, 7.5)]);
            linea(&[(0.0, -3.0), (0.0, 2.0)]);
            painter.circle_filled(p(0.0, 5.0), 0.9 * k.max(0.8), color);
        }
        Icono::Mas => {
            linea(&[(-7.0, 0.0), (7.0, 0.0)]);
            linea(&[(0.0, -7.0), (0.0, 7.0)]);
        }
        Icono::ChevAbajo => linea(&[(-5.5, -2.5), (0.0, 3.0), (5.5, -2.5)]),
        Icono::ChevDer => linea(&[(-2.5, -5.5), (3.0, 0.0), (-2.5, 5.5)]),
        Icono::FlechaDer => {
            linea(&[(-8.0, 0.0), (8.0, 0.0)]);
            linea(&[(3.0, -5.0), (8.0, 0.0), (3.0, 5.0)]);
        }
    }
}

/// Luna creciente como contorno: arco del círculo grande fuera del chico + arco
/// del chico dentro del grande.
fn luna(painter: &Painter, centro: Pos2, k: f32, trazo: Stroke) {
    let (c1, r1) = ((0.0_f32, 0.0_f32), 9.5_f32);
    let (c2, r2) = ((5.2_f32, -4.2_f32), 7.8_f32);
    let pt = |c: (f32, f32), r: f32, a: f32| (c.0 + r * a.cos(), c.1 + r * a.sin());
    let dist = |a: (f32, f32), b: (f32, f32)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    let n = 90;
    let paso = std::f32::consts::TAU / n as f32;
    let mut fuera: Vec<(f32, f32)> = Vec::new();
    let mut dentro: Vec<(f32, f32)> = Vec::new();
    // El círculo grande se recorre desde un punto seguro (opuesto a c2).
    let base = (c2.1 - c1.1).atan2(c2.0 - c1.0) + std::f32::consts::PI;
    for i in 0..=n {
        let q = pt(c1, r1, base - std::f32::consts::PI + paso * i as f32);
        if dist(q, c2) >= r2 {
            fuera.push(q);
        }
    }
    for i in 0..=n {
        let q = pt(c2, r2, paso * i as f32);
        if dist(q, c1) <= r1 {
            dentro.push(q);
        }
    }
    if fuera.is_empty() || dentro.is_empty() {
        return;
    }
    // Ordenar el arco chico para que empiece cerca del final del grande.
    let fin = *fuera.last().unwrap_or(&fuera[0]);
    if dist(dentro[0], fin) > dist(*dentro.last().unwrap_or(&dentro[0]), fin) {
        dentro.reverse();
    }
    let pts: Vec<Pos2> = fuera
        .into_iter()
        .chain(dentro)
        .map(|(x, y)| Pos2::new(centro.x + x * k, centro.y + y * k))
        .collect();
    painter.add(PathShape::closed_line(pts, trazo));
}
