//! Lo que se ve: manda cada cuadro como triángulos, para que los pinte la página.

use std::fs::File;
use std::io::Write;

use organizador_web_egui::egui::epaint::{textures::TextureFilter, ImageData, Primitive};
use organizador_web_egui::egui::{Context, FullOutput, OutputCommand, TextureId};
use serde_json::{json, Value};

const EMPIEZA: u32 = 1;
const TEXTURA: u32 = 2;
const TRIANGULOS: u32 = 3;
const SOLTAR: u32 = 4;
const TERMINA: u32 = 5;

/// Le cuenta algo a la página.
pub fn decir(que: &str, dato: &str) {
    decir_dato(que, &json!(dato));
}

/// Igual que [`decir`], con algo más que un texto.
pub fn decir_dato(que: &str, dato: &Value) {
    if let Ok(mut f) = File::options().write(true).open("/dev/mensajes") {
        let _ = f.write_all(json!([que, dato]).to_string().as_bytes());
    }
}

/// Dónde se dibuja.
pub struct Pantalla {
    archivo: Option<File>,
    cursor: String,
}

fn numero(t: TextureId) -> u32 {
    match t {
        TextureId::Managed(n) => n as u32,
        TextureId::User(n) => n as u32 | 1 << 31,
    }
}

impl Pantalla {
    pub fn abrir() -> Self {
        Pantalla {
            archivo: File::options().write(true).open("/dev/pantalla").ok(),
            cursor: String::new(),
        }
    }

    fn mandar<T: bytemuck::NoUninit>(&mut self, datos: &[T]) {
        if let Some(f) = &mut self.archivo {
            let _ = f.write_all(bytemuck::cast_slice(datos));
        }
    }

    /// Muestra un cuadro y hace lo que el programa le pide al navegador.
    pub fn mostrar(&mut self, ctx: &Context, salida: FullOutput) {
        let p = salida.pixels_per_point;
        self.mandar(&[EMPIEZA, p.to_bits()]);
        for (id, cambios) in &salida.textures_delta.set {
            for c in cambios {
                let ImageData::Color(imagen) = &c.image;
                let [ancho, alto] = imagen.resolution();
                let [x, y] = c.pos.unwrap_or([usize::MAX; 2]);
                let suave = c.options.magnification == TextureFilter::Linear;
                self.mandar(&[
                    TEXTURA,
                    numero(*id),
                    x as u32,
                    y as u32,
                    ancho as u32,
                    alto as u32,
                    u32::from(suave),
                ]);
                self.mandar(imagen.pixels());
            }
        }
        for forma in ctx.tessellate(salida.shapes, p) {
            let Primitive::Mesh(m) = &forma.primitive else {
                continue;
            };
            if m.indices.is_empty() {
                continue;
            }
            let r = forma.clip_rect;
            let px = |v: f32| (v * p).round().max(0.0) as u32;
            self.mandar(&[
                TRIANGULOS,
                numero(m.texture_id),
                px(r.min.x),
                px(r.min.y),
                px(r.max.x),
                px(r.max.y),
                m.indices.len() as u32,
                m.vertices.len() as u32,
            ]);
            self.mandar(&m.indices);
            self.mandar(&m.vertices);
        }
        for id in &salida.textures_delta.free {
            self.mandar(&[SOLTAR, numero(*id)]);
        }
        self.mandar(&[TERMINA]);

        let o = salida.platform_output;
        for c in o.commands {
            match c {
                OutputCommand::CopyText(t) => decir("copiar", &t),
                OutputCommand::OpenUrl(u) => decir("enlace", &u.url),
                _ => {}
            }
        }
        let cursor = format!("{:?}", o.cursor_icon);
        if cursor != self.cursor {
            decir("cursor", &cursor);
            self.cursor = cursor;
        }
    }
}
