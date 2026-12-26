//! Lo que hay que recordar entre una revisión y otra (`automatico-visto.json`): desde cuándo
//! está suelto cada archivo, cuáles ya se guardaron y cuáles devolvió la persona.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Local, NaiveDateTime, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::Vigilada;
use crate::disco::{apartar_roto, con_paciencia, escribir_seguro, leer, Bloqueo};
use crate::historial::{self, Registro, TipoOperacion};
use crate::nucleo::{a_milisegundos, a_texto, norm, Huella, Movimiento, Plan};
use crate::unicode::casefold;

const ARCHIVO: &str = "automatico-visto.json";

/// Cuántos archivos guardados se recuerdan de cada carpeta.
const RECORDADOS: usize = 10_000;

/// Si un archivo no se pudo mover (suele estar abierto), cuánto se espera para volver a
/// probar. Cada vez el doble, hasta el máximo.
const REINTENTO: i64 = 15 * 60;
const REINTENTO_MAXIMO: i64 = 6 * 60 * 60;

/// Todo lo que se recuerda.
///
/// Las horas de acá adentro no son las del reloj, que puede cambiar de golpe: son los
/// segundos que pasaron desde que se empezó a cuidar (ver `Vigilante::poner_en_hora`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Memoria {
    /// Lo que decía el reloj en una de las últimas revisiones.
    pub ultima: i64,
    /// Lo que hay que restarle al reloj para tener la hora de acá adentro.
    pub desfase: i64,
    pub carpetas: Vec<Recuerdo>,
    /// Lo que haya agregado una versión más nueva: se conserva.
    #[serde(flatten)]
    extra: Map<String, Value>,
}

/// Lo que se recuerda de una carpeta.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Recuerdo {
    /// Como está en la configuración.
    pub ruta: PathBuf,
    /// La misma, resuelta.
    pub raiz: PathBuf,
    /// De qué encendido es lo que se recuerda (ver [`Vigilada::desde`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    encendida: Option<i64>,
    /// Archivos sueltos, por nombre.
    pub vistos: BTreeMap<String, Visto>,
    /// Los que ya se guardaron, para reconocerlos si vuelven.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    guardados: Vec<Guardado>,
    /// Se empezó a mover y no se anotó cómo terminó.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    a_medias: bool,
    /// Cuándo se avisó que había archivos sueltos.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avisada: Option<i64>,
    /// Aparecieron demasiados juntos y se espera que la persona diga qué hacer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub juntos: Option<Juntos>,
    /// La persona dijo que sí.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub permitida: bool,
    /// El último problema que se contó, para no repetirlo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problema: Option<String>,
    /// Con qué palabras, para seguir mostrándolo mientras dure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queja: Option<String>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

/// Un archivo suelto.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Visto {
    /// Desde cuándo está ahí sin ningún cambio.
    pub desde: i64,
    tamano: u64,
    mtime_ms: i64,
    /// Volvió porque la persona quiso: no se toca más mientras siga ahí.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub respetar: bool,
    /// En la última revisión no estaba. Recién se olvida si la próxima vez tampoco está.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    ausente: bool,
    /// Cuántas veces no se pudo mover.
    #[serde(skip_serializing_if = "es_cero")]
    intentos: u32,
    /// No volver a probar hasta esta hora.
    #[serde(skip_serializing_if = "es_cero")]
    pub no_antes: i64,
}

/// Un archivo que ya se guardó.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Guardado {
    nombre: String,
    /// Desde la carpeta que se cuida.
    destino: String,
    tamano: u64,
    mtime_ms: i64,
    /// Cuándo, en milisegundos desde 1970: para comparar con las fechas del disco.
    cuando_ms: i64,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Juntos {
    /// Cuántos hay.
    pub cuantos: usize,
    /// Cuántos había cuando se avisó, y cuándo fue.
    pub avisados: usize,
    pub avisado: i64,
}

fn es_cero<T: Default + PartialEq>(n: &T) -> bool {
    *n == T::default()
}

/// Último nombre de una ruta. El planificador no deja pasar los que no son texto.
pub(super) fn nombre(ruta: &Path) -> &str {
    ruta.file_name().and_then(|n| n.to_str()).unwrap_or("")
}

/// `false` solo si es seguro que no hay nada.
fn existe(ruta: &Path) -> bool {
    !matches!(fs::symlink_metadata(ruta), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

impl Memoria {
    /// Lo que hay en el disco, con su texto. `None` si no hay nada; si no se entiende, se lo
    /// deja aparte y también es `None`.
    pub fn leer(base: &Path) -> io::Result<Option<(Memoria, Vec<u8>)>> {
        let ruta = base.join(ARCHIVO);
        let Some(texto) = leer(&ruta)? else {
            return Ok(None);
        };
        match serde_json::from_slice(&texto) {
            Ok(m) => Ok(Some((m, texto))),
            Err(_) => {
                apartar_roto(&ruta);
                Ok(None)
            }
        }
    }

    pub fn a_texto(&self) -> io::Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(io::Error::other)
    }

    pub fn escribir(base: &Path, texto: &[u8]) -> io::Result<()> {
        con_paciencia(|| escribir_seguro(&base.join(ARCHIVO), texto))
    }

    /// Lo que se recuerda de una carpeta de la configuración.
    pub fn de(&self, ruta: &Path) -> Option<&Recuerdo> {
        let clave = norm(ruta);
        self.carpetas.iter().find(|r| norm(&r.ruta) == clave)
    }

    /// Lo mismo, para cambiarlo. Si no había nada, o era de otra carpeta, empieza de cero.
    pub fn recuerdo(&mut self, v: &Vigilada, raiz: &Path) -> &mut Recuerdo {
        let clave = norm(&v.ruta);
        let i = match self.carpetas.iter().position(|r| norm(&r.ruta) == clave) {
            Some(i) => i,
            None => {
                self.carpetas.push(Recuerdo::default());
                self.carpetas.len() - 1
            }
        };
        let r = &mut self.carpetas[i];
        if r.raiz != raiz {
            *r = Recuerdo {
                ruta: v.ruta.clone(),
                raiz: raiz.to_path_buf(),
                encendida: v.desde,
                guardados: del_historial(raiz),
                ..Recuerdo::default()
            };
        }
        if r.encendida != v.desde {
            r.apagar();
            r.encendida = v.desde;
        }
        r
    }
}

impl Recuerdo {
    /// Al apagar una carpeta se olvida desde cuándo está cada archivo: si se vuelve a
    /// encender, todos cuentan desde ese momento. Lo que devolvió la persona, no.
    pub fn apagar(&mut self) {
        self.vistos.retain(|_, x| x.respetar);
        self.juntos = None;
        self.permitida = false;
        self.sin_problema();
    }

    /// Se arregló, o ya no viene al caso.
    pub fn sin_problema(&mut self) {
        self.problema = None;
        self.queja = None;
    }

    /// Si la última vez el programa se cortó mientras movía, averigua en el historial hasta
    /// dónde llegó.
    pub fn terminar_lo_cortado(&mut self, bloqueo: &Bloqueo) {
        if !self.a_medias || historial::recuperar_con(bloqueo).is_err() {
            return;
        }
        let del_historial = del_historial(&self.raiz);
        let movidos: HashSet<(&str, Huella)> = del_historial.iter().map(Guardado::clave).collect();
        let vistos = &mut self.vistos;
        self.guardados.retain(|g| {
            let clave = g.clave();
            let dudoso = vistos
                .get(clave.0)
                .is_some_and(|x| !x.respetar && x.huella() == clave.1);
            if dudoso && movidos.contains(&clave) {
                vistos.remove(clave.0); // si está suelto, es que lo sacaron
            }
            !dudoso || movidos.contains(&clave)
        });
        self.a_medias = false;
    }

    /// Compara con lo que hay ahora en la carpeta.
    pub fn poner_al_dia(&mut self, plan: &Plan, hora: i64) {
        let mut antes = std::mem::take(&mut self.vistos);
        let mut nuevos = Vec::new();
        for m in plan {
            let n = nombre(&m.origen);
            let Some(mut x) = antes.remove(n) else {
                nuevos.push((n, m.huella, false));
                continue;
            };
            if x.huella() != m.huella {
                // Lo están escribiendo, o es otro con el mismo nombre.
                nuevos.push((n, m.huella, x.respetar));
                continue;
            }
            x.desde = x.desde.min(hora);
            x.ausente = false;
            self.vistos.insert(n.to_string(), x);
        }
        // De lo que ya no se podría mover solo importa lo que devolvió la persona.
        antes.retain(|_, x| x.respetar);
        if !nuevos.is_empty() {
            let conocidos = Conocidos::nuevo(&self.raiz, &self.guardados);
            for (n, huella, ya_se_respetaba) in nuevos {
                let con_otro_nombre = antes
                    .iter()
                    .find(|(v, x)| {
                        x.huella() == huella
                            && (casefold(v) == casefold(n) || !existe(&self.raiz.join(v)))
                    })
                    .map(|(v, _)| v.clone());
                if let Some(v) = &con_otro_nombre {
                    antes.remove(v);
                }
                let visto = Visto {
                    respetar: ya_se_respetaba
                        || con_otro_nombre.is_some()
                        || conocidos.volvio(n, huella),
                    ..Visto::nuevo(huella, hora)
                };
                self.vistos.insert(n.to_string(), visto);
            }
        }
        for (n, mut x) in antes {
            let falta = !existe(&self.raiz.join(&n));
            if !(falta && x.ausente) {
                x.ausente = falta;
                self.vistos.insert(n, x);
            }
        }
    }

    /// Si la persona devolvió ese archivo.
    pub fn respeta(&self, m: &Movimiento) -> bool {
        self.vistos
            .get(nombre(&m.origen))
            .is_some_and(|x| x.respetar)
    }

    /// Anota que la persona devolvió un archivo.
    pub fn respetar(&mut self, ruta: &Path) {
        let Ok(meta) = fs::symlink_metadata(ruta) else {
            return;
        };
        if meta.is_file() {
            let x = Visto {
                respetar: true,
                ..Visto::nuevo(Huella::de(&meta), 0)
            };
            self.vistos.insert(nombre(ruta).to_string(), x);
        }
    }

    /// Los que ya se pueden guardar: hace al menos `espera` que están sin cambios. Los que
    /// van juntos, cuando están todos.
    pub fn listos(&self, plan: &Plan, hora: i64, espera: i64) -> HashMap<PathBuf, Huella> {
        let listo = |m: &Movimiento| {
            self.vistos.get(nombre(&m.origen)).is_some_and(|x| {
                !x.respetar && hora - x.desde >= espera && x.no_antes <= hora && !m.es_carpeta
            })
        };
        let incompletos = grupos_con(plan, |m| !listo(m));
        plan.iter()
            .filter(|m| listo(m) && m.grupo.is_none_or(|g| !incompletos.contains(&g)))
            .map(|m| (m.origen.clone(), m.huella))
            .collect()
    }

    /// A qué hora le toca a cada uno de los que se van a guardar. Los que van juntos, cuando
    /// les toca a todos; los que devolvió la persona y los que van con ellos no están.
    pub fn turnos(&self, plan: &Plan, espera: i64) -> Vec<i64> {
        let suyo = |m: &Movimiento| {
            let x = self.vistos.get(nombre(&m.origen))?;
            (!x.respetar && !m.es_carpeta).then(|| (x.desde + espera).max(x.no_antes))
        };
        let mut grupos: HashMap<u32, Option<i64>> = HashMap::new();
        for m in plan {
            if let Some(g) = m.grupo {
                let t = suyo(m);
                let del_grupo = grupos.entry(g).or_insert(t);
                *del_grupo = del_grupo.zip(t).map(|(a, b)| a.max(b));
            }
        }
        let de = |m| suyo(m).and_then(|t| m.grupo.map_or(Some(t), |g| grupos[&g]));
        plan.iter().filter_map(de).collect()
    }

    /// Si ya se intentó mover ese archivo y no se pudo.
    pub fn fallo(&self, m: &Movimiento) -> bool {
        let x = self.vistos.get(nombre(&m.origen));
        x.is_some_and(|x| x.intentos > 0)
    }

    /// No se pudo mover: se vuelve a probar en un rato.
    pub fn postergar(&mut self, ruta: &Path, hora: i64) {
        if let Some(x) = self.vistos.get_mut(nombre(ruta)) {
            let espera = REINTENTO << x.intentos.min(10);
            x.no_antes = hora + espera.min(REINTENTO_MAXIMO);
            x.intentos += 1;
        }
    }

    /// Anota lo que se va a mover, **antes** de hacerlo: si el programa se corta justo ahí,
    /// igual se va a saber que fue él.
    pub fn se_van(&mut self, plan: &Plan) {
        let nuevos = plan.iter().map(|m| (&*m.origen, &*m.destino, m.huella));
        self.anotar(nuevos.collect(), a_milisegundos(SystemTime::now()));
        self.a_medias = true;
    }

    /// Corrige lo anotado con lo que de verdad pasó.
    pub fn se_fueron(&mut self, plan: &Plan, r: &Registro) {
        let ahora = a_milisegundos(SystemTime::now());
        let movidos: Vec<_> = r
            .movimientos
            .iter()
            .filter_map(|m| Some((Path::new(&m.origen), Path::new(&m.destino), m.huella()?)))
            .collect();
        for (origen, ..) in &movidos {
            self.vistos.remove(nombre(origen));
        }
        self.anotar(movidos, ahora);
        self.no_se_fueron(plan);
    }

    /// Lo que estaba suelto en esta carpeta y se guardó en otra operación.
    pub fn los_que_eran_suyos(&mut self, r: &Registro) {
        let clave = norm(&self.raiz);
        let suyos = r.movimientos.iter().filter_map(|m| {
            let origen = Path::new(&m.origen);
            let suelto = !m.carpeta && origen.parent().is_some_and(|d| norm(d) == clave);
            suelto.then_some((origen, Path::new(&m.destino), m.huella()?))
        });
        let suyos: Vec<_> = suyos.collect();
        for (origen, ..) in &suyos {
            self.vistos.remove(nombre(origen)); // si aparece de nuevo, es que lo sacaron
        }
        self.anotar(suyos, a_milisegundos(SystemTime::now()));
    }

    /// Borra lo anotado por [`Recuerdo::se_van`] de los que siguen en su lugar.
    pub fn no_se_fueron(&mut self, plan: &Plan) {
        let siguen: HashSet<(&str, Huella)> = plan
            .iter()
            .filter(|m| existe(&m.origen))
            .map(|m| (nombre(&m.origen), m.huella))
            .collect();
        self.guardados.retain(|g| !siguen.contains(&g.clave()));
        self.a_medias = false;
    }

    fn anotar(&mut self, nuevos: Vec<(&Path, &Path, Huella)>, cuando_ms: i64) {
        let repetidos: HashSet<(&str, Huella)> =
            nuevos.iter().map(|(o, _, h)| (nombre(o), *h)).collect();
        self.guardados.retain(|g| !repetidos.contains(&g.clave()));
        for (origen, destino, huella) in nuevos {
            self.guardados.push(Guardado {
                nombre: nombre(origen).to_string(),
                destino: a_texto(destino.strip_prefix(&self.raiz).unwrap_or(destino)),
                tamano: huella.tamano,
                mtime_ms: huella.mtime_ms,
                cuando_ms,
            });
        }
        let sobran = self.guardados.len().saturating_sub(RECORDADOS);
        self.guardados.drain(..sobran);
    }
}

/// Grupos en los que alguno cumple `f`.
pub(super) fn grupos_con(plan: &Plan, f: impl Fn(&Movimiento) -> bool) -> HashSet<u32> {
    plan.iter()
        .filter(|m| f(m))
        .filter_map(|m| m.grupo)
        .collect()
}

impl Visto {
    fn nuevo(huella: Huella, hora: i64) -> Visto {
        Visto {
            desde: hora,
            tamano: huella.tamano,
            mtime_ms: huella.mtime_ms,
            ..Visto::default()
        }
    }

    fn huella(&self) -> Huella {
        Huella {
            tamano: self.tamano,
            mtime_ms: self.mtime_ms,
        }
    }
}

impl Guardado {
    fn clave(&self) -> (&str, Huella) {
        (&self.nombre, self.huella())
    }

    fn huella(&self) -> Huella {
        Huella {
            tamano: self.tamano,
            mtime_ms: self.mtime_ms,
        }
    }
}

/// Para reconocer entre miles un archivo que ya se había guardado.
struct Conocidos<'a> {
    raiz: &'a Path,
    por_nombre: HashMap<String, Vec<&'a Guardado>>,
    por_huella: HashMap<Huella, Vec<&'a Guardado>>,
}

impl<'a> Conocidos<'a> {
    fn nuevo(raiz: &'a Path, guardados: &'a [Guardado]) -> Self {
        let mut c = Conocidos {
            raiz,
            por_nombre: HashMap::new(),
            por_huella: HashMap::new(),
        };
        for g in guardados {
            let (a, b) = (casefold(&g.nombre), casefold(nombre(Path::new(&g.destino))));
            if a != b {
                c.por_nombre.entry(b).or_default().push(g);
            }
            c.por_nombre.entry(a).or_default().push(g);
            c.por_huella.entry(g.huella()).or_default().push(g);
        }
        c
    }

    /// Si un archivo que acaba de aparecer es uno que ya se había guardado: la persona lo
    /// sacó de ahí o deshizo la operación.
    fn volvio(&self, n: &str, huella: Huella) -> bool {
        // Con ese nombre puede haber otro, que se guardó después.
        let ya_no_esta = |g: &&Guardado| match fs::symlink_metadata(self.raiz.join(&g.destino)) {
            Ok(m) => !Huella::de(&m).coincide(&g.huella()),
            Err(e) => e.kind() == io::ErrorKind::NotFound,
        };
        let tocayos = self.por_nombre.get(&casefold(n)).into_iter().flatten();
        for g in tocayos {
            if g.huella().coincide(&huella) {
                return true;
            }
            // Se llama igual pero cambió: o lo editaron antes de sacarlo, o es otro que se
            // bajó después. Si se bajó a los pocos segundos de irse el anterior, Windows le
            // pone la fecha de creación de aquel y queda suelto: ante la duda, no se toca.
            if ya_no_esta(g) && creado_ms(&self.raiz.join(n)).is_some_and(|c| c <= g.cuando_ms) {
                return true;
            }
        }
        // Le cambiaron el nombre y lo sacaron.
        huella.tamano > 0
            && self
                .por_huella
                .get(&huella)
                .into_iter()
                .flatten()
                .any(ya_no_esta)
    }
}

/// Cuándo se creó un archivo, si el disco lo guarda. Al moverlo no cambia.
fn creado_ms(ruta: &Path) -> Option<i64> {
    let creado = fs::symlink_metadata(ruta).ok()?.created().ok()?;
    (creado > UNIX_EPOCH).then(|| a_milisegundos(creado))
}

/// Lo que el modo automático guardó alguna vez en `raiz`, según el historial. Sirve cuando no
/// se recuerda nada de la carpeta: la primera vez, o si se dañó lo que se recordaba.
fn del_historial(raiz: &Path) -> Vec<Guardado> {
    let clave = norm(raiz);
    let mut v: Vec<Guardado> = Vec::new();
    for r in historial::listar().unwrap_or_default() {
        let suya = r
            .raiz
            .as_deref()
            .is_some_and(|x| norm(Path::new(x)) == clave);
        if r.tipo != TipoOperacion::Automatico || !suya {
            continue;
        }
        let cuando_ms = NaiveDateTime::parse_from_str(&r.fecha, "%Y-%m-%dT%H:%M:%S")
            .ok()
            .and_then(|f| Local.from_local_datetime(&f).earliest())
            .map_or(0, |f| f.timestamp_millis());
        v.extend(r.movimientos.iter().filter_map(|m| {
            let (origen, destino) = (Path::new(&m.origen), Path::new(&m.destino));
            Some(Guardado {
                nombre: nombre(origen).to_string(),
                destino: a_texto(destino.strip_prefix(raiz).unwrap_or(destino)),
                tamano: m.tamano?,
                mtime_ms: m.mtime_ms?,
                cuando_ms,
            })
        }));
    }
    let sobran = v.len().saturating_sub(RECORDADOS);
    v.drain(..sobran);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nucleo::{Modo, Razon};

    /// Un plan con esos archivos, su tamaño y su grupo.
    fn plan(raiz: &Path, v: &[(&str, u64, Option<u32>)]) -> Plan {
        let mut plan = Plan::nuevo(raiz.to_path_buf(), Modo::Tipo, false);
        plan.movimientos = v
            .iter()
            .map(|(n, tamano, grupo)| Movimiento {
                origen: raiz.join(n),
                destino: raiz.join("Videos").join(n),
                categoria: "Videos".into(),
                huella: Huella {
                    tamano: *tamano,
                    mtime_ms: 1,
                },
                razon: Razon::default(),
                fecha: None,
                grupo: *grupo,
                es_carpeta: false,
            })
            .collect();
        plan
    }

    #[test]
    fn los_grupos_se_esperan() {
        let t = tempfile::tempdir().unwrap();
        let raiz = t.path();
        let mut r = Recuerdo {
            raiz: raiz.to_path_buf(),
            ..Recuerdo::default()
        };
        let listos = |r: &Recuerdo, p: &Plan, hora| {
            let mut v: Vec<String> = r
                .listos(p, hora, 100)
                .keys()
                .map(|x| nombre(x).to_string())
                .collect();
            v.sort();
            v
        };
        let g = Some(1);
        r.poner_al_dia(&plan(raiz, &[("a.mkv", 1, g), ("solo.mkv", 1, None)]), 0);
        // Los subtítulos llegan después: la película los espera.
        let p = plan(
            raiz,
            &[("a.mkv", 1, g), ("a.srt", 1, g), ("solo.mkv", 1, None)],
        );
        r.poner_al_dia(&p, 60);
        let turnos = |r: &Recuerdo, p: &Plan| {
            let mut v = r.turnos(p, 100);
            v.sort();
            v
        };
        assert_eq!(turnos(&r, &p), [100, 160, 160]);
        assert_eq!(listos(&r, &p, 100), ["solo.mkv"]);
        assert_eq!(listos(&r, &p, 160), ["a.mkv", "a.srt", "solo.mkv"]);
        // Si cambia uno, esperan todos; si uno no se pudo mover, también.
        let p = plan(raiz, &[("a.mkv", 1, g), ("a.srt", 2, g)]);
        r.poner_al_dia(&p, 160);
        assert!(listos(&r, &p, 200).is_empty());
        assert_eq!(listos(&r, &p, 260).len(), 2);
        r.postergar(&raiz.join("a.srt"), 260);
        assert!(listos(&r, &p, 300).is_empty());
        assert_eq!(turnos(&r, &p), [260 + REINTENTO; 2]);
        assert_eq!(listos(&r, &p, 260 + REINTENTO).len(), 2);
        // Si la persona devolvió uno, el otro se queda con él.
        r.vistos.get_mut("a.srt").unwrap().respetar = true;
        assert!(listos(&r, &p, 1_000_000).is_empty() && turnos(&r, &p).is_empty());
    }

    #[test]
    fn el_problema_de_algunos_se_ve_mientras_sigan_ahi() {
        let t = tempfile::tempdir().unwrap();
        let mut r = Recuerdo {
            raiz: t.path().to_path_buf(),
            ..Recuerdo::default()
        };
        let p = plan(t.path(), &[("a.mkv", 1, None), ("b.mkv", 2, None)]);
        r.poner_al_dia(&p, 0);
        r.problema = Some("espacio".into());
        r.queja = Some("1 archivo no entra en el disco.".into());
        assert_eq!(
            r.sigue_el_problema(&p),
            None,
            "no le pasa a ninguno de estos"
        );
        r.postergar(&t.path().join("a.mkv"), 0);
        let problema = r.sigue_el_problema(&p).unwrap();
        assert!(problema.texto.contains("no entra") && !problema.a_todos);
        // La persona se lo llevó a otro lado.
        let p = plan(t.path(), &[("b.mkv", 2, None)]);
        assert_eq!(r.sigue_el_problema(&p), None);
    }

    #[test]
    fn cada_vez_se_reintenta_mas_espaciado() {
        let t = tempfile::tempdir().unwrap();
        let mut r = Recuerdo {
            raiz: t.path().to_path_buf(),
            ..Recuerdo::default()
        };
        r.poner_al_dia(&plan(t.path(), &[("a.mkv", 1, None)]), 0);
        let mut esperas = Vec::new();
        for _ in 0..100 {
            r.postergar(&t.path().join("a.mkv"), 0);
            esperas.push(r.vistos["a.mkv"].no_antes);
        }
        assert_eq!(esperas[..3], [REINTENTO, 2 * REINTENTO, 4 * REINTENTO]);
        assert_eq!(esperas[99], REINTENTO_MAXIMO);
    }
}
