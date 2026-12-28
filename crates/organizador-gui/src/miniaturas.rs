//! Las imágenes en chico que se ven al lado de cada archivo.
//!
//! Se cargan en otros hilos y solo las que están a la vista: pasar por encima de miles de
//! fotos no las lee todas. Un archivo que está solo en la nube no se abre nunca, porque eso
//! lo descargaría.

use std::collections::{HashMap, VecDeque};
use std::fs::{self, File};
use std::io::BufReader;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
#[cfg(not(target_family = "wasm"))]
use std::thread;

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions, Ui};
use image::{DynamicImage, ImageDecoder, ImageReader, Limits};
use organizador_core::categorias::separar_extension;
use organizador_core::nucleo::Huella;
use organizador_sistema::archivos::atributos;

use crate::ui::Miniatura;
use crate::vista::nombre_de;

#[cfg(not(target_family = "wasm"))]
const HILOS: usize = 2;
/// No vale la pena leer más que esto para un dibujo tan chico.
const PESO_MAXIMO: u64 = 80 << 20;
const LADO_MAXIMO: u32 = 24_000;
const MEMORIA_MAXIMA: u64 = 512 << 20;
/// Las que ocupan más que esto se abren de a una.
const GRANDE: u64 = 64 << 20;
/// Cuántas pueden esperar turno: si se pasa rápido por la lista, las primeras ya no están a
/// la vista y no hace falta cargarlas.
const EN_ESPERA: usize = 40;
/// Cuántas se conservan cargadas.
const GUARDADAS: usize = 500;

/// Las que se saben abrir.
const EXTENSIONES: [&str; 9] = [
    ".jpg", ".jpeg", ".jfif", ".png", ".gif", ".bmp", ".webp", ".ico", ".jpe",
];

struct Pedido {
    ruta: PathBuf,
    huella: Huella,
    lado: u32,
}

#[derive(Default)]
struct Cola {
    pedidos: Mutex<(VecDeque<Pedido>, bool)>,
    hay: Condvar,
}

struct Entrada {
    huella: Huella,
    lado: u32,
    /// `None` mientras se carga. `Some(None)`: no se puede mostrar.
    imagen: Option<Option<TextureHandle>>,
    /// En qué cuadro se usó por última vez.
    usada: u64,
}

struct Cargada {
    ruta: PathBuf,
    huella: Huella,
    lado: u32,
    imagen: Option<ColorImage>,
}

/// Las miniaturas cargadas y las que faltan.
pub struct Miniaturas {
    entradas: HashMap<PathBuf, Entrada>,
    cola: Arc<Cola>,
    listas: Receiver<Cargada>,
    enviar: Option<Sender<Cargada>>,
    cuadro: u64,
}

impl Default for Miniaturas {
    fn default() -> Self {
        let (enviar, listas) = channel();
        Miniaturas {
            entradas: HashMap::new(),
            cola: Arc::default(),
            listas,
            enviar: Some(enviar),
            cuadro: 0,
        }
    }
}

impl Miniaturas {
    /// Se llama una vez por cuadro, antes de dibujar.
    pub fn al_dia(&mut self, ctx: &Context) {
        self.cuadro += 1;
        #[cfg(target_family = "wasm")]
        self.adelantar(ctx);
        while let Ok(c) = self.listas.try_recv() {
            let Some(e) = self.entradas.get_mut(&c.ruta) else {
                continue;
            };
            if e.huella == c.huella && e.lado == c.lado {
                e.imagen = Some(
                    c.imagen
                        .map(|i| ctx.load_texture("miniatura", i, TextureOptions::LINEAR)),
                );
            }
        }
        if self.entradas.len() > GUARDADAS + GUARDADAS / 4 {
            let mut usos: Vec<u64> = self.entradas.values().map(|e| e.usada).collect();
            usos.sort_unstable_by(|a, b| b.cmp(a));
            let limite = usos[GUARDADAS];
            // Las de este cuadro y del anterior están a la vista.
            let vistas = self.cuadro.saturating_sub(2);
            self.entradas
                .retain(|_, e| e.usada > limite || e.usada >= vistas);
        }
    }

    /// La miniatura de un archivo, o el cuadro de su categoría si no es una imagen. `lado`:
    /// en puntos, el más corto del lugar donde se muestra.
    pub fn de<'a>(
        &mut self,
        ui: &Ui,
        ruta: &Path,
        huella: Huella,
        categoria: &'a str,
        lado: f32,
    ) -> Miniatura<'a> {
        if !se_puede(ruta, &huella) {
            return Miniatura::Categoria(categoria);
        }
        // Del tamaño justo en píxeles: así sale nítida.
        let lado = (lado * ui.ctx().pixels_per_point()).round().max(1.0) as u32;
        if let Some(e) = self.entradas.get_mut(ruta) {
            if e.huella == huella && e.lado == lado {
                e.usada = self.cuadro;
                return match &e.imagen {
                    None => Miniatura::Cargando,
                    Some(None) => Miniatura::Categoria(categoria),
                    Some(Some(t)) => Miniatura::imagen(t),
                };
            }
        }
        self.pedir(ui.ctx(), ruta, huella, lado);
        Miniatura::Cargando
    }

    fn pedir(&mut self, ctx: &Context, ruta: &Path, huella: Huella, lado: u32) {
        self.entradas.insert(
            ruta.to_path_buf(),
            Entrada {
                huella,
                lado,
                imagen: None,
                usada: self.cuadro,
            },
        );
        // Los hilos arrancan recién con la primera imagen.
        #[cfg(not(target_family = "wasm"))]
        if let Some(enviar) = self.enviar.take() {
            for i in 0..HILOS {
                let (cola, enviar, ctx) = (self.cola.clone(), enviar.clone(), ctx.clone());
                let _ = thread::Builder::new()
                    .name(format!("miniaturas {i}"))
                    .spawn(move || trabajar(&cola, &enviar, &ctx));
            }
        }
        let mut c = self
            .cola
            .pedidos
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        c.0.push_back(Pedido {
            ruta: ruta.to_path_buf(),
            huella,
            lado,
        });
        // Las que ya no entran se vuelven a pedir si aparecen de nuevo.
        while c.0.len() > EN_ESPERA {
            if let Some(p) = c.0.pop_front() {
                self.entradas.remove(&p.ruta);
            }
        }
        drop(c);
        self.cola.hay.notify_one();
        #[cfg(target_family = "wasm")]
        ctx.request_repaint();
    }

    /// En la página del programa no hay otros hilos: se carga una por cuadro.
    #[cfg(target_family = "wasm")]
    fn adelantar(&mut self, ctx: &Context) {
        let p = self
            .cola
            .pedidos
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .pop_back();
        if let (Some(p), Some(enviar)) = (p, &self.enviar) {
            let _ = enviar.send(atender(p));
            ctx.request_repaint();
        }
    }
}

impl Drop for Miniaturas {
    fn drop(&mut self) {
        let mut c = self
            .cola
            .pedidos
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        c.0.clear();
        c.1 = true;
        drop(c);
        self.cola.hay.notify_all();
    }
}

fn se_puede(ruta: &Path, huella: &Huella) -> bool {
    let extension = separar_extension(nombre_de(ruta)).1;
    (1..=PESO_MAXIMO).contains(&huella.tamano)
        && EXTENSIONES
            .iter()
            .any(|e| e.eq_ignore_ascii_case(extension))
}

#[cfg(not(target_family = "wasm"))]
fn trabajar(cola: &Cola, enviar: &Sender<Cargada>, ctx: &Context) {
    loop {
        let mut c = cola.pedidos.lock().unwrap_or_else(PoisonError::into_inner);
        let p = loop {
            if c.1 {
                return;
            }
            // Primero la última: es la que la persona tiene adelante.
            if let Some(p) = c.0.pop_back() {
                break p;
            }
            c = cola.hay.wait(c).unwrap_or_else(PoisonError::into_inner);
        };
        drop(c);
        if enviar.send(atender(p)).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

fn atender(p: Pedido) -> Cargada {
    // Un archivo dañado puede romper a quien lo lee: que no se lleve nada puesto.
    let imagen = catch_unwind(AssertUnwindSafe(|| cargar(&p.ruta, p.lado))).unwrap_or(None);
    Cargada {
        ruta: p.ruta,
        huella: p.huella,
        lado: p.lado,
        imagen,
    }
}

/// Lee una imagen y la achica hasta que su lado más corto mida `lado` píxeles.
fn cargar(ruta: &Path, lado: u32) -> Option<ColorImage> {
    let meta = fs::metadata(ruta).ok()?;
    if atributos(&meta).en_la_nube || !meta.is_file() {
        return None;
    }
    let archivo = BufReader::new(File::open(ruta).ok()?);
    let mut lector = ImageReader::new(archivo).with_guessed_format().ok()?;
    let mut limites = Limits::default();
    limites.max_image_width = Some(LADO_MAXIMO);
    limites.max_image_height = Some(LADO_MAXIMO);
    limites.max_alloc = Some(MEMORIA_MAXIMA);
    lector.limits(limites);
    let mut decodificador = lector.into_decoder().ok()?;
    // Los límites de arriba no cuentan la imagen ya armada, y un archivo de pocos bytes puede
    // decir que mide cualquier cosa.
    let ocupa = decodificador.total_bytes();
    if ocupa > MEMORIA_MAXIMA {
        return None;
    }
    static TURNO: Mutex<()> = Mutex::new(());
    let _turno = (ocupa > GRANDE).then(|| TURNO.lock().unwrap_or_else(PoisonError::into_inner));
    let orientacion = decodificador.orientation().ok();
    let imagen = DynamicImage::from_decoder(decodificador).ok()?;
    let (w, h) = medidas(imagen.width(), imagen.height(), lado)?;
    let mut chica = if (w, h) == (imagen.width(), imagen.height()) {
        imagen
    } else {
        imagen.thumbnail_exact(w, h)
    };
    if let Some(o) = orientacion {
        chica.apply_orientation(o);
    }
    let chica = chica.into_rgba8();
    let tamano = [chica.width() as usize, chica.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(
        tamano,
        chica.as_raw().as_slice(),
    ))
}

/// Las medidas de la miniatura. Nunca agranda, y una imagen muy alargada no se guarda entera:
/// se va a ver solo el medio.
fn medidas(w: u32, h: u32, lado: u32) -> Option<(u32, u32)> {
    let corto = w.min(h);
    if corto == 0 {
        return None;
    }
    if corto <= lado {
        return Some((w.min(lado * 8), h.min(lado * 8)));
    }
    let achicar = |v: u32| {
        let v = u64::from(v) * u64::from(lado) / u64::from(corto);
        (v.max(1) as u32).min(lado * 8)
    };
    Some((achicar(w), achicar(h)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn huella(ruta: &Path) -> Huella {
        Huella::de(&fs::metadata(ruta).unwrap())
    }

    #[test]
    fn el_lado_corto_manda_y_nunca_agranda() {
        assert_eq!(medidas(4000, 3000, 36), Some((48, 36)));
        assert_eq!(medidas(3000, 4000, 36), Some((36, 48)));
        assert_eq!(medidas(20, 16, 36), Some((20, 16)));
        assert_eq!(medidas(20_000, 100, 36), Some((288, 36)));
        assert_eq!(medidas(20_000, 10, 36), Some((288, 10)));
        assert_eq!(medidas(0, 10, 36), None);
    }

    #[test]
    fn carga_lo_que_puede_y_no_se_rompe_con_lo_demas() {
        let d = tempfile::tempdir().unwrap();
        let foto = d.path().join("foto.PNG");
        DynamicImage::new_rgb8(200, 100)
            .save_with_format(&foto, image::ImageFormat::Png)
            .unwrap();
        let i = cargar(&foto, 50).unwrap();
        assert_eq!(i.resolution(), [100, 50]);
        // Truncada, mentirosa, vacía, una carpeta y una que no está.
        let bytes = fs::read(&foto).unwrap();
        let rota = d.path().join("rota.png");
        fs::write(&rota, &bytes[..bytes.len() / 2]).unwrap();
        let mentira = d.path().join("mentira.jpg");
        fs::write(&mentira, b"no soy una foto").unwrap();
        let vacia = d.path().join("vacia.jpg");
        fs::write(&vacia, b"").unwrap();
        for r in [&rota, &mentira, &vacia, d.path(), &d.path().join("x.png")] {
            let _ = cargar(r, 50);
        }
        assert!(cargar(&mentira, 50).is_none() && cargar(d.path(), 50).is_none());
        assert!(se_puede(&foto, &huella(&foto)));
        assert!(
            !se_puede(&vacia, &huella(&vacia)),
            "vacía no se intenta abrir"
        );
        assert!(!se_puede(Path::new("a.pdf"), &huella(&foto)));
    }

    /// Un archivo de pocos bytes puede decir que es una imagen gigante. Este es un BMP
    /// comprimido, válido y vacío, de 20.000 × 20.000.
    #[test]
    fn una_imagen_que_no_entra_en_la_memoria_no_se_abre() {
        let mut bmp = b"BM".to_vec();
        for v in [
            1082,
            0,
            1078,
            40,
            20_000,
            20_000,
            0x0008_0001,
            1,
            4,
            0,
            0,
            256,
            0u32,
        ] {
            bmp.extend(v.to_le_bytes());
        }
        bmp.extend([0; 1024]); // los colores
        bmp.extend([0, 1, 0, 1]); // fin del dibujo
        let d = tempfile::tempdir().unwrap();
        let ruta = d.path().join("gigante.bmp");
        fs::write(&ruta, &bmp).unwrap();
        assert!(cargar(&ruta, 36).is_none());
        // De un tamaño razonable, el mismo archivo se abre.
        for i in [18, 22] {
            bmp[i..i + 4].copy_from_slice(&200u32.to_le_bytes());
        }
        fs::write(&ruta, &bmp).unwrap();
        assert!(cargar(&ruta, 36).is_some());
    }

    #[test]
    fn se_piden_una_vez_y_llegan_solas() {
        let d = tempfile::tempdir().unwrap();
        let foto = d.path().join("foto.png");
        DynamicImage::new_rgb8(80, 80).save(&foto).unwrap();
        let mut m = Miniaturas::default();
        let ctx = Context::default();
        let desde = Instant::now();
        let mut lista = false;
        while !lista && desde.elapsed() < Duration::from_secs(20) {
            m.al_dia(&ctx);
            let mut dibujado = ctx.run_ui(Default::default(), |ui| {
                let h = huella(&foto);
                let v = m.de(ui, &foto, h, "Imágenes", 36.0);
                lista = matches!(v, Miniatura::Imagen(_));
                let otro = m.de(ui, Path::new("/x/a.pdf"), h, "PDF", 36.0);
                assert!(matches!(otro, Miniatura::Categoria("PDF")));
            });
            dibujado.textures_delta.clear();
            thread::sleep(Duration::from_millis(5));
        }
        assert!(lista && m.entradas.len() == 1);
    }

    #[test]
    fn pasar_rapido_no_carga_todo() {
        let mut m = Miniaturas::default();
        m.enviar = None; // sin hilos: se acumulan
        let ctx = Context::default();
        let h = Huella {
            tamano: 10,
            mtime_ms: 0,
        };
        for i in 0..200 {
            m.pedir(&ctx, Path::new(&format!("/x/{i}.png")), h, 36);
        }
        assert_eq!(m.entradas.len(), EN_ESPERA);
        assert!(m.entradas.contains_key(Path::new("/x/199.png")));
    }
}
