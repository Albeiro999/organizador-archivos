//! El modelo en manos de alguien muy apurado: acciones al azar, mientras otro cambia los
//! archivos en el disco y otro proceso ordena o vuelve atrás.
//!
//! En la suite corre unos segundos. Para dejarlo más tiempo:
//! `MONO_SEGUNDOS=60 cargo test -p organizador-gui mono`, y `MONO_SEMILLA=n` repite una vuelta.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::UNIX_EPOCH;

use organizador_core::nucleo::{Modo, Plan};
use organizador_sistema::escritorio::residente::Evento;

use super::pruebas::{quieto, Banco};
use super::*;
use crate::segundo_plano::Cuidador;

/// Números al azar que se pueden repetir (xorshift).
pub(crate) struct Azar(u64);

impl Azar {
    pub(crate) fn nuevo(semilla: u64) -> Azar {
        Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub(crate) fn hasta(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % n.max(1)
    }

    pub(crate) fn uno_en(&mut self, n: usize) -> bool {
        self.hasta(n) == 0
    }

    pub(crate) fn de<'a, T>(&mut self, v: &'a [T]) -> Option<&'a T> {
        v.get(self.hasta(v.len()))
    }
}

/// Las semillas que hay que probar: pocas en la suite, y todas las que entren en
/// `MONO_SEGUNDOS`.
pub(crate) fn semillas(pocas: u64) -> impl Iterator<Item = u64> {
    let numero = |v: &str| std::env::var(v).ok().and_then(|n| n.parse::<u64>().ok());
    let una = numero("MONO_SEMILLA");
    let limite = numero("MONO_SEGUNDOS").map(|s| Instant::now() + Duration::from_secs(s));
    (una.unwrap_or(1)..).take_while(move |n| match (una, limite) {
        (Some(u), _) => *n == u,
        (None, Some(l)) => Instant::now() < l,
        (None, None) => *n <= pocas,
    })
}

const NOMBRES: &[&str] = &[
    "foto.jpg",
    "foto (1).jpg",
    "Año nuevo.png",
    "informe.pdf",
    "Factura.XML",
    "tema.mp3",
    "peli.mkv",
    "peli.srt",
    "datos.csv",
    "notas.txt",
    "raro.zzz",
    "sin extension",
    "instalador.exe",
    "bajando.crdownload",
    ".oculto",
    "acceso.lnk",
];

/// Los archivos de una carpeta y sus subcarpetas, con lo que tienen adentro.
pub(crate) fn contenidos(raices: &[PathBuf]) -> BTreeMap<PathBuf, String> {
    let mut v = BTreeMap::new();
    let mut faltan = raices.to_vec();
    while let Some(c) = faltan.pop() {
        for e in fs::read_dir(&c).into_iter().flatten().flatten() {
            let r = e.path();
            if r.is_dir() {
                faltan.push(r);
            } else {
                v.insert(r.clone(), fs::read_to_string(&r).unwrap_or_default());
            }
        }
    }
    v
}

struct Mono {
    b: Banco,
    azar: Azar,
    raices: Vec<PathBuf>,
    /// Adónde va lo que se borra: así se sabe qué era, aunque justo se estuviera moviendo.
    papelera: PathBuf,
    /// Lo que tiene que haber en el disco: contenido y en cuántos archivos está.
    hay: BTreeMap<String, usize>,
    proximo: usize,
    reloj: Instant,
    hora: u64,
    cuidador: Cuidador,
    /// Otro proceso que está moviendo archivos.
    otro: Option<JoinHandle<()>>,
    /// Lo que se hizo, para entender un fallo.
    hecho: Vec<String>,
}

impl Mono {
    fn nuevo(semilla: u64) -> Mono {
        let mut b = Banco::nuevo();
        let raices: Vec<PathBuf> = ["Descargas", "Escritorio", "Fotos"]
            .iter()
            .map(|n| b.carpeta(n, &[]))
            .collect();
        b.conocida("Descargas", &raices[0]);
        b.conocida("Escritorio", &raices[1]);
        b.arrancar();
        let cuidador = Cuidador::nuevo(
            core_historial::directorio_base().unwrap(),
            b.sistema.clone(),
        );
        let papelera = b.carpeta("Papelera", &[]).join("borrado");
        let mut x = Mono {
            b,
            papelera,
            azar: Azar::nuevo(semilla),
            raices,
            hay: BTreeMap::new(),
            proximo: 0,
            reloj: Instant::now(),
            hora: 0,
            cuidador,
            otro: None,
            hecho: vec![format!("semilla {semilla}")],
        };
        // Cada tanto, muchos: alcanza para detener o cerrar por la mitad.
        for _ in 0..if semilla.is_multiple_of(4) { 250 } else { 12 } {
            x.archivo_nuevo();
        }
        x
    }

    fn m(&mut self) -> &mut Modelo {
        self.b.m()
    }

    #[track_caller]
    fn mal(&self, que: &str) -> ! {
        let desde = self.hecho.len().saturating_sub(60);
        panic!("{que}\n{}", self.hecho[desde..].join("\n"));
    }

    // ----------------------------------------------- alguien toca los archivos

    fn archivo_nuevo(&mut self) {
        self.proximo += 1;
        let raiz = self.azar.de(&self.raices).unwrap().clone();
        let carpeta = match self.azar.hasta(6) {
            0 => raiz.join("Viaje"),
            1 => raiz.join("Imágenes"),
            _ => raiz,
        };
        let nombre = self.azar.de(NOMBRES).unwrap();
        let otro = format!("{} {nombre}", self.proximo);
        // De vez en cuando, una copia de algo que ya está.
        let texto = match self.hay.keys().next() {
            Some(t) if self.azar.uno_en(4) => t.clone(),
            _ => format!("contenido {}", self.proximo),
        };
        // Sin pisar: el programa puede estar trayendo otro a ese mismo lugar.
        let escribir = |nombre: &str| {
            fs::create_dir_all(&carpeta)?;
            let ruta = carpeta.join(nombre);
            let mut f = fs::File::create_new(ruta)?;
            f.write_all(texto.as_bytes())
        };
        if escribir(nombre).is_ok() || escribir(&otro).is_ok() {
            *self.hay.entry(texto).or_default() += 1;
        }
    }

    fn tocar_el_disco(&mut self) {
        // Un archivo que se está moviendo puede no estar más: entonces no pasó nada.
        let archivos: Vec<PathBuf> = contenidos(&self.raices).into_keys().collect();
        let que = self.azar.hasta(4);
        let Some(ruta) = self.azar.de(&archivos).cloned() else {
            return self.archivo_nuevo();
        };
        match que {
            0 if fs::rename(&ruta, &self.papelera).is_ok() => {
                let texto = fs::read_to_string(&self.papelera).unwrap();
                self.se_fue(&texto);
            }
            1 => {
                self.proximo += 1;
                let raiz = self.azar.de(&self.raices).unwrap();
                let _ = fs::rename(&ruta, raiz.join(format!("movido {}.pdf", self.proximo)));
            }
            _ => self.archivo_nuevo(),
        }
    }

    fn otro_proceso(&mut self) {
        self.sin_otro();
        let raiz = self.azar.de(&self.raices).unwrap().clone();
        let deshace = self.azar.uno_en(3);
        self.otro = Some(std::thread::spawn(move || {
            let mut nada = |_, _| {};
            if deshace {
                if let Some(id) = core_historial::ultimo().unwrap().and_then(|r| r.id) {
                    let mut s = Seguimiento {
                        avance: &mut nada,
                        detener: &|| false,
                    };
                    let _ = controlador::deshacer_ids(&[id], OpcionesDeshacer::default(), &mut s);
                }
            } else if let Ok(p) = nucleo::planificar(&raiz, Modo::Tipo, &Opciones::default()) {
                controlador::aplicar_planes(&[p], TipoOperacion::Orden, None);
            }
        }));
    }

    fn sin_otro(&mut self) {
        if let Some(o) = self.otro.take() {
            o.join().unwrap();
        }
    }

    // ----------------------------------------------------- la persona apurada

    fn accion(&mut self) {
        let que = self.azar.hasta(36);
        self.hecho.push(format!("acción {que}"));
        let raiz = self.azar.de(&self.raices).unwrap().clone();
        let otra = self.azar.hasta(4);
        let si = self.azar.uno_en(2);
        let archivos = self
            .m()
            .pestana()
            .and_then(|p| p.vista())
            .map_or(0, |v| v.len());
        let cual = self.azar.hasta(archivos) as u32;
        let ids: Vec<String> = {
            let filas = self.m().historial().filas.clone().unwrap_or_default();
            let fila = self.azar.de(&filas).map(|f| f.id.clone());
            fila.into_iter().collect()
        };
        let m = self.b.m();
        match que {
            0 => m.abrir(&raiz),
            1 => m.atender(Pedido::Abrir {
                carpetas: vec![raiz.join("foto.jpg"), raiz.join("Viaje"), raiz],
            }),
            2 => m.mostrar(Some(otra)),
            3 => m.mostrar(None),
            4 if si => m.cerrar_pestana(otra),
            5 => m.cambiar_preferencias(|p| p.modo = Modo::todos()[otra % 3]),
            6 => m.cambiar_preferencias(|p| p.recursivo = si),
            7 => m.cambiar_preferencias(|p| p.juntar_carpetas = si),
            8 if archivos > 0 => {
                let c = ["Facturas", "Casa/Recibos", "Imágenes"][otra % 3];
                m.elegir_destino(cual, si.then_some(c)).unwrap();
            }
            9 if archivos > 0 => m.pestana_mut().unwrap().alternar(cual),
            10 => m.crear_regla(),
            11 => m.cambiar_ajustes(|a| a.simples = si),
            12 => m.reacomodar(if si {
                Reacomodar::Todo
            } else {
                Reacomodar::Nada
            }),
            13 => m.mover_tambien(Motivo::Oculto),
            14..=17 => m.ordenar(si),
            18 => m.detener(),
            19 | 20 => m.pedir_deshacer(ids),
            21 => m.confirmar_deshacer(si),
            22 => m.cancelar_dialogo(),
            23 => m.buscar_copias_tambien_en(&raiz),
            24 => m.buscar_copias(),
            25 => m.apartar_copias(),
            26 => m.copias_mut().volver(),
            27 if si => m.mantener_ordenada(&raiz),
            27 => m.quitar_automatico(&raiz),
            28 => {
                for id in ids {
                    m.preguntar(Dialogo::Olvidar(id));
                }
                m.confirmar_olvidar();
            }
            29 => m.buscar_en_historial(["foto", "", "peli", "raro"][otra]),
            30 => m.al_volver(),
            31 => m.actualizar(),
            32 | 33 => m.ir_a(
                [
                    Seccion::Ordenar,
                    Seccion::Copias,
                    Seccion::Historial,
                    Seccion::Automatico,
                ][otra],
            ),
            34 | 35 => m.mandar_a_la_papelera(),
            _ => {}
        }
        if let Some(p) = self.m().pestana_mut() {
            p.ordenar_igual = true;
        }
    }

    fn el_que_cuida(&mut self) {
        self.hora += 30;
        let hora = UNIX_EPOCH + Duration::from_secs(1_800_000_000 + 3600 * self.hora);
        let aviso = Evento::Mensaje(Pedido::Configuracion.a_texto());
        self.cuidador.hasta_terminar(aviso, hora);
        self.m().atender(Pedido::Novedades);
    }

    fn tick(&mut self, avanza: u64) {
        self.reloj = (self.reloj + Duration::from_millis(avanza)).max(Instant::now());
        let t = self.reloj;
        self.m().tick(t);
    }

    // ------------------------------------------------------------ lo que se exige

    #[track_caller]
    fn quieto(&mut self) {
        let limite = Instant::now() + Duration::from_secs(40);
        loop {
            self.tick(60);
            let m = self.m();
            if quieto(m) && m.copias.avance().is_none() && m.guardar_a.is_none() {
                break;
            }
            if Instant::now() > limite {
                self.mal("se quedó trabajando para siempre");
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        // Lo que se escribe en el disco va por otra fila.
        let (tx, rx) = channel();
        self.m().fila.agregar(move || tx.send(()).unwrap());
        rx.recv_timeout(Duration::from_secs(20)).unwrap();
        self.tick(1);
    }

    /// Un archivo menos con ese contenido.
    fn se_fue(&mut self, texto: &str) {
        let n = self.hay.get_mut(texto).unwrap();
        *n -= 1;
        if *n == 0 {
            self.hay.remove(texto);
        }
    }

    #[track_caller]
    fn nada_se_perdio(&mut self) {
        let mandados = std::mem::take(&mut *self.b.sistema.papelera.lock().unwrap());
        for texto in mandados {
            self.se_fue(&texto);
        }
        let mut hay: BTreeMap<String, usize> = BTreeMap::new();
        for texto in contenidos(&self.raices).into_values() {
            *hay.entry(texto).or_default() += 1;
        }
        if hay != self.hay {
            let falta: Vec<_> = self
                .hay
                .iter()
                .filter(|(t, n)| hay.get(*t) != Some(n))
                .collect();
            self.mal(&format!("cambiaron los archivos: {falta:?}"));
        }
    }

    /// Borrar del historial espera a que el otro proceso termine: la pantalla se entera después.
    #[track_caller]
    fn el_historial_es_el_que_hay(&mut self) {
        let limite = Instant::now() + Duration::from_secs(20);
        while self.m().seccion == Seccion::Historial {
            self.quieto();
            let r = core_historial::resumenes().unwrap();
            if self.m().historial.filas.as_deref() == Some(&r.filas) && r.ilegibles.is_empty() {
                break;
            }
            if Instant::now() > limite {
                self.mal("el historial que se ve no es el que hay");
            }
        }
    }

    /// Lo encontrado antes se sigue viendo hasta que llega lo nuevo.
    #[track_caller]
    fn lo_que_encontro_es_lo_que_hay(&mut self) {
        let limite = Instant::now() + Duration::from_secs(20);
        while self.m().seccion == Seccion::Historial {
            self.tick(1);
            let h = &self.b.m().historial;
            let i = Indice::leer().unwrap();
            let (hay, total) = i.buscar(h.busqueda(), historial::LIMITE);
            let vistos = h.hallados.iter().flatten().map(|h| &h.archivo);
            if vistos.clone().eq(hay.iter().copied()) && h.coinciden == total {
                break;
            }
            if Instant::now() > limite {
                let que = format!(
                    "se encontraron {} y hay {total}\nse ve {:?}\nhay {hay:?}",
                    h.coinciden,
                    vistos.collect::<Vec<_>>()
                );
                self.mal(&que);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Con todo quieto, la pantalla dice lo que hay en el disco.
    #[track_caller]
    fn la_pantalla_dice_la_verdad(&mut self) {
        self.sin_otro();
        self.quieto();
        // La persona vuelve a la ventana, más o menos rápido.
        let avanza = [0, 700, 5000][self.azar.hasta(3)];
        self.tick(avanza);
        self.m().al_volver();
        self.quieto();
        self.tick(2500);
        self.quieto();
        self.nada_se_perdio();
        self.el_historial_es_el_que_hay();
        self.lo_que_encontro_es_lo_que_hay();
        let m = self.b.m();
        for p in &m.pestanas {
            let opciones = Opciones {
                elegidas: p.elegidas.clone(),
                reacomodar: p.reacomodar,
                ..m.opciones(&p.preferencias)
            };
            let r = nucleo::planificar(&p.ruta, p.preferencias.modo, &opciones);
            let bien = match (&r, p.vista()) {
                (Ok(plan), Some(v)) => {
                    p.estado == Estado::Lista && p.al_dia() && mismos(plan, &v.plan)
                }
                (Err(_), None) => {
                    matches!(p.estado, Estado::Rechazada(_) | Estado::NoDisponible)
                }
                _ => false,
            };
            if !bien {
                let que = format!(
                    "{} no dice lo que hay: {:?}\nse ve {:?}\nhay {:?}",
                    p.ruta.display(),
                    p.estado,
                    p.vista().map(|v| en_corto(&v.plan)),
                    r.as_ref().map(en_corto)
                );
                self.mal(&que);
            }
        }
        if m.seccion == Seccion::Ordenar && m.actual.is_none() {
            for c in &m.conocidas {
                let p = m.ajustes.preferencias_de(&c.lugar.ruta);
                let r = nucleo::planificar(&c.lugar.ruta, p.modo, &m.opciones(&p)).unwrap();
                let Cuanto::Lista(v) = &c.cuanto else {
                    self.mal("no contó una carpeta conocida");
                };
                if !mismos(&r, &v.plan) {
                    let que = format!("{} dice {}", c.lugar.nombre, v.plan.len());
                    self.mal(&que);
                }
            }
        }
        let datos = m.datos.clone();
        let guardados = Ajustes::consultar(&datos);
        if guardados.as_ref() != Some(&m.ajustes) {
            let (a, c) = (m.ajustes.clone(), m.carteles.clone());
            let sin_leer = m.sin_leer;
            self.mal(&format!(
                "los ajustes que se ven no son los guardados ({sin_leer}):\n{a:?}\n{guardados:?}\n{c:?}"
            ));
        }
        let c = Configuracion::cargar();
        let rutas = |c: &Configuracion| -> BTreeSet<(String, bool)> {
            let una = |v: &Vigilada| (norm(&v.ruta), v.activa);
            c.carpetas.iter().map(una).collect()
        };
        if rutas(&c) != rutas(&m.automatico.config) {
            self.mal("el automático que se ve no es el guardado");
        }
        let se_rompio = |t: &str| t.contains("error del programa");
        let carteles: Vec<_> = m
            .carteles
            .iter()
            .flat_map(|c| c.detalles.iter().chain([&c.texto]))
            .filter(|t| se_rompio(t))
            .cloned()
            .collect();
        if !carteles.is_empty() {
            self.mal(&format!("hubo un error del programa: {carteles:?}"));
        }
    }

    /// Cierra en cualquier momento, y nada queda a medio mover.
    #[track_caller]
    fn cerrar_y_abrir(&mut self) {
        self.sin_otro();
        let (preguntar, detener) = (self.azar.uno_en(2), self.azar.uno_en(2));
        self.m().cerrar(!preguntar);
        if self.m().dialogo() == Some(&Dialogo::Cerrar) {
            self.m().cerrar_al_terminar(detener);
        }
        let limite = Instant::now() + Duration::from_secs(40);
        while !self.m().puede_cerrar() {
            self.tick(30);
            if Instant::now() > limite {
                self.mal("no termina de cerrar");
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        // La ventana todavía da alguna vuelta antes de irse.
        for _ in 0..self.azar.hasta(4) {
            self.tick(16);
            std::thread::sleep(Duration::from_millis(3));
        }
        self.b.apagar();
        let historial = core_historial::directorio_historial().unwrap();
        let a_medias = fs::read_dir(historial)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "encurso"))
            .count();
        if a_medias > 0 {
            self.mal("se cerró a la mitad de un movimiento");
        }
        self.nada_se_perdio();
        self.b.arrancar();
    }
}

fn en_corto(p: &Plan) -> Vec<(&Path, &Path)> {
    let corta = |r| Path::strip_prefix(r, &p.raiz).unwrap_or(r);
    p.iter()
        .map(|m| (corta(&m.origen), corta(&m.destino)))
        .collect()
}

/// Si mueven lo mismo a los mismos lugares.
fn mismos(a: &Plan, b: &Plan) -> bool {
    a.movimientos == b.movimientos
}

#[test]
fn mono() {
    for semilla in semillas(6) {
        let mut x = Mono::nuevo(semilla);
        for _ in 0..12 {
            for _ in 0..x.azar.hasta(14) {
                x.accion();
                if x.azar.uno_en(3) {
                    x.tocar_el_disco();
                }
                if x.azar.uno_en(12) {
                    x.otro_proceso();
                }
                if x.azar.uno_en(3) {
                    let avanza = x.azar.hasta(400) as u64;
                    x.tick(avanza);
                    std::thread::sleep(Duration::from_millis(x.azar.hasta(4) as u64));
                }
            }
            match x.azar.hasta(4) {
                0 => x.cerrar_y_abrir(),
                1 => x.el_que_cuida(),
                _ => {}
            }
            x.la_pantalla_dice_la_verdad();
        }
        x.sin_otro();
    }
}
