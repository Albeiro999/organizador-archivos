//! Lo que el programa recuerda de una vez a la otra (`ajustes.json`).
//!
//! Nunca da error al leer: lo que falta o no se entiende toma su valor de fábrica, campo por
//! campo, y un archivo dañado se guarda aparte en vez de pisarlo.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use organizador_core::disco::escribir_seguro;
use organizador_core::duplicados::Criterio;
use organizador_core::lugares::{self, Nombres};
use organizador_core::nucleo::{norm, Modo, Opciones};
use organizador_core::reglas::{Accion, Regla};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Colores de la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Colores {
    /// Los que use el sistema.
    #[default]
    Sistema,
    /// Siempre claros.
    Claro,
    /// Siempre oscuros.
    Oscuro,
}

/// Tamaño de letra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Letra {
    /// El de fábrica.
    #[default]
    Normal,
    /// 15 % más grande.
    Grande,
    /// 30 % más grande.
    MasGrande,
}

impl Letra {
    /// Por cuánto se multiplica todo.
    pub fn escala(self) -> f32 {
        match self {
            Letra::Normal => 1.0,
            Letra::Grande => 1.15,
            Letra::MasGrande => 1.3,
        }
    }

    /// El tamaño que sigue. En el más grande, se queda.
    pub fn mas(self) -> Self {
        match self {
            Letra::Normal => Letra::Grande,
            Letra::Grande | Letra::MasGrande => Letra::MasGrande,
        }
    }

    /// El tamaño anterior. En el normal, se queda.
    pub fn menos(self) -> Self {
        match self {
            Letra::MasGrande => Letra::Grande,
            Letra::Grande | Letra::Normal => Letra::Normal,
        }
    }
}

/// Cómo se ordena una carpeta. Se recuerda aunque la persona la cierre, y es lo que usa el
/// modo automático.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferencias {
    /// Carpeta.
    pub ruta: PathBuf,
    /// Criterio.
    pub modo: Modo,
    /// Ordenar también lo que hay en sus subcarpetas.
    pub recursivo: bool,
    /// Con `recursivo`, cuáles (`None`: todas las que se pueda).
    pub subcarpetas: Option<BTreeSet<String>>,
    /// Llevar también las carpetas sueltas, enteras, a «Carpetas».
    pub juntar_carpetas: bool,
    /// Nombres o patrones (`*.iso`) que no se mueven.
    pub no_mover: Vec<String>,
    /// Mover también accesos directos.
    pub accesos_directos: bool,
    /// Mover también temporales y piezas de programas.
    pub internos: bool,
    /// Mover también archivos ocultos.
    pub ocultos: bool,
}

impl Default for Preferencias {
    fn default() -> Self {
        Preferencias {
            ruta: PathBuf::new(),
            modo: Modo::Tipo,
            recursivo: false,
            subcarpetas: None,
            juntar_carpetas: false,
            no_mover: Vec::new(),
            accesos_directos: false,
            internos: false,
            ocultos: false,
        }
    }
}

impl Preferencias {
    /// Las de fábrica para `ruta`. Las fotos se buscan por cuándo se sacaron: Imágenes empieza
    /// por fecha, que por tipo ya está en orden.
    pub fn nuevas(ruta: PathBuf) -> Self {
        let de_fotos = Nombres::de(&ruta, &lugares::conocidos()).es("Imágenes");
        Preferencias {
            modo: if de_fotos { Modo::Fecha } else { Modo::Tipo },
            ruta,
            ..Default::default()
        }
    }

    fn de_fabrica(&self) -> bool {
        *self == Preferencias::nuevas(self.ruta.clone())
    }
}

/// Tamaño de la ventana al cerrarla.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ventana {
    /// Ancho sin maximizar.
    pub ancho: f32,
    /// Alto sin maximizar.
    pub alto: f32,
    /// Si estaba maximizada.
    #[serde(default)]
    pub maximizada: bool,
}

/// Todo lo que se recuerda.
#[derive(Debug, Clone, PartialEq)]
pub struct Ajustes {
    /// Colores.
    pub colores: Colores,
    /// Tamaño de letra.
    pub letra: Letra,
    /// Menos carpetas y más generales.
    pub simples: bool,
    /// Reglas de la persona.
    pub reglas: Vec<Regla>,
    /// Nombres de carpeta que usó alguna vez en una regla o a mano.
    pub carpetas_propias: Vec<String>,
    /// Carpetas abiertas, en orden.
    pub abiertas: Vec<PathBuf>,
    /// La que se estaba mirando.
    pub actual: Option<PathBuf>,
    /// Cómo se ordena cada una.
    pub preferencias: Vec<Preferencias>,
    /// Ventana.
    pub ventana: Option<Ventana>,
    /// Que el modo automático arranque con la sesión.
    pub arrancar_solo: bool,
    /// Avisar si hay una versión nueva.
    pub avisar_versiones: bool,
    /// Última vez que se preguntó, en segundos desde 1970.
    pub ultima_consulta: Option<i64>,
    /// La última versión que se encontró, si es más nueva que esta.
    pub version_nueva: Option<String>,
    /// Lo que escribió una versión más nueva y esta no conoce: se conserva.
    otros: Map<String, Value>,
    /// Lo mismo, para las reglas y las preferencias sueltas que esta versión no entiende.
    sin_entender: BTreeMap<&'static str, Vec<Value>>,
}

impl Default for Ajustes {
    fn default() -> Self {
        Ajustes {
            colores: Colores::Sistema,
            letra: Letra::Normal,
            simples: false,
            reglas: Vec::new(),
            carpetas_propias: Vec::new(),
            abiertas: Vec::new(),
            actual: None,
            preferencias: Vec::new(),
            ventana: None,
            arrancar_solo: true,
            avisar_versiones: true,
            ultima_consulta: None,
            version_nueva: None,
            otros: Map::new(),
            sin_entender: BTreeMap::new(),
        }
    }
}

/// Lo que se leyó, con lo que haya que contarle a la persona.
#[derive(Debug, Default)]
pub struct Lectura {
    /// Los ajustes.
    pub ajustes: Ajustes,
    /// El archivo estaba dañado: quedó guardado con este nombre.
    pub danado: Option<PathBuf>,
    /// Hay ajustes, pero ahora no se pueden leer: por qué. No hay que escribirles encima.
    pub sin_leer: Option<String>,
    /// No había ajustes: es la primera vez que se abre esta versión.
    pub primera_vez: bool,
}

impl Ajustes {
    /// Dónde se guardan, dentro de la carpeta de datos.
    pub fn ruta(datos: &Path) -> PathBuf {
        datos.join("ajustes.json")
    }

    /// Lee los ajustes. La primera vez toma lo que se pueda de la 1.0.
    pub fn leer(datos: &Path) -> Lectura {
        let ruta = Self::ruta(datos);
        let sin_leer = |e: io::Error| Lectura {
            sin_leer: Some(organizador_core::textos::strerror(&e)),
            ..Default::default()
        };
        let bytes = match con_paciencia(|| fs::read(&ruta)) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Lectura {
                    ajustes: de_la_primera_version(datos).unwrap_or_default(),
                    primera_vez: true,
                    ..Default::default()
                }
            }
            Err(e) => return sin_leer(e),
        };
        match serde_json::from_slice(&bytes) {
            Ok(Value::Object(campos)) => Lectura {
                ajustes: Self::de_campos(campos),
                ..Default::default()
            },
            _ => {
                // Si ya hubo otro dañado, ese también se conserva.
                let aparte = (1..)
                    .map(|n| match n {
                        1 => datos.join("ajustes.danado.json"),
                        n => datos.join(format!("ajustes.danado-{n}.json")),
                    })
                    .find(|r| !r.exists())
                    .unwrap_or_default();
                match con_paciencia(|| fs::rename(&ruta, &aparte)) {
                    Ok(()) => Lectura {
                        danado: Some(aparte),
                        ..Default::default()
                    },
                    Err(e) => sin_leer(e),
                }
            }
        }
    }

    /// Lee los ajustes sin tocar nada. `None`: hay, pero ahora no se pueden leer.
    pub fn consultar(datos: &Path) -> Option<Ajustes> {
        match con_paciencia(|| fs::read(Self::ruta(datos))) {
            Ok(b) => match serde_json::from_slice(&b) {
                Ok(Value::Object(campos)) => Some(Self::de_campos(campos)),
                _ => None,
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                Some(de_la_primera_version(datos).unwrap_or_default())
            }
            Err(_) => None,
        }
    }

    fn de_campos(mut c: Map<String, Value>) -> Ajustes {
        let fabrica = Ajustes::default();
        let c = &mut c;
        let mut sin_entender = BTreeMap::new();
        let mut entendidos = |clave, entiende: fn(&Value) -> bool| {
            let (si, no): (Vec<Value>, Vec<Value>) = match c.remove(clave) {
                Some(Value::Array(v)) => v.into_iter().partition(entiende),
                _ => Default::default(),
            };
            if !no.is_empty() {
                sin_entender.insert(clave, no);
            }
            Value::Array(si)
        };
        let reglas = entendidos("reglas", |v| regla(v).is_some());
        let preferencias = entendidos("preferencias", |v| Preferencias::deserialize(v).is_ok());
        Ajustes {
            colores: campo(c, "colores"),
            letra: campo(c, "letra"),
            simples: campo(c, "simples"),
            reglas: serde_json::from_value(reglas).unwrap_or_default(),
            carpetas_propias: lista(c, "carpetas_propias"),
            abiertas: lista(c, "abiertas"),
            actual: campo(c, "actual"),
            preferencias: serde_json::from_value(preferencias).unwrap_or_default(),
            ventana: campo::<Option<Ventana>>(c, "ventana")
                .filter(|v| v.ancho.is_finite() && v.alto.is_finite()),
            arrancar_solo: si_o_no(c, "arrancar_solo", fabrica.arrancar_solo),
            avisar_versiones: si_o_no(c, "avisar_versiones", fabrica.avisar_versiones),
            ultima_consulta: campo(c, "ultima_consulta"),
            version_nueva: campo(c, "version_nueva"),
            otros: std::mem::take(c),
            sin_entender,
        }
    }

    /// El contenido de `ajustes.json`.
    pub fn a_json(&self) -> Vec<u8> {
        let mut c = self.otros.clone();
        let mut poner = |clave: &str, v: Value| {
            c.insert(clave.to_string(), v);
        };
        poner("colores", valor(&self.colores));
        poner("letra", valor(&self.letra));
        poner("simples", valor(&self.simples));
        poner("reglas", valor(&self.reglas));
        poner("carpetas_propias", valor(&self.carpetas_propias));
        poner("abiertas", valor(&self.abiertas));
        poner("actual", valor(&self.actual));
        poner("preferencias", valor(&self.preferencias));
        poner("ventana", valor(&self.ventana));
        poner("arrancar_solo", valor(&self.arrancar_solo));
        poner("avisar_versiones", valor(&self.avisar_versiones));
        poner("ultima_consulta", valor(&self.ultima_consulta));
        poner("version_nueva", valor(&self.version_nueva));
        for (clave, v) in &self.sin_entender {
            if let Some(Value::Array(lista)) = c.get_mut(*clave) {
                lista.extend(v.iter().cloned());
            }
        }
        serde_json::to_vec_pretty(&Value::Object(c)).unwrap_or_default()
    }

    /// Guarda los ajustes.
    pub fn guardar(&self, datos: &Path) -> io::Result<()> {
        escribir(datos, &self.a_json())
    }

    /// Cómo se ordena `ruta`.
    pub fn preferencias_de(&self, ruta: &Path) -> Preferencias {
        let clave = norm(ruta);
        self.preferencias
            .iter()
            .find(|p| norm(&p.ruta) == clave)
            .cloned()
            .unwrap_or_else(|| Preferencias::nuevas(ruta.to_path_buf()))
    }

    /// Recuerda cómo se ordena una carpeta.
    pub fn poner_preferencias(&mut self, p: Preferencias) {
        let clave = norm(&p.ruta);
        self.preferencias.retain(|x| norm(&x.ruta) != clave);
        if !p.de_fabrica() {
            self.preferencias.push(p);
        }
    }

    /// Todo lo que el motor necesita para ordenar una carpeta con estas preferencias.
    pub fn opciones(&self, p: &Preferencias) -> Opciones {
        Opciones {
            recursivo: p.recursivo,
            subcarpetas: p.subcarpetas.clone(),
            juntar_carpetas: p.juntar_carpetas,
            incluir_ocultos: p.ocultos,
            excluir: p.no_mover.clone(),
            accesos_directos: p.accesos_directos,
            internos: p.internos,
            simples: self.simples,
            reglas: self.reglas.clone(),
            carpetas_propias: self.carpetas_propias.clone(),
            ..Opciones::default()
        }
    }

    /// Con qué criterio ordena `ruta` el modo automático: el que la persona eligió para esa
    /// carpeta, pero siempre solo con los archivos sueltos.
    pub fn para_automatico(&self, ruta: &Path) -> (Modo, Opciones) {
        let p = self.preferencias_de(ruta);
        let o = Opciones {
            recursivo: false,
            subcarpetas: None,
            juntar_carpetas: false,
            ..self.opciones(&p)
        };
        (p.modo, o)
    }

    /// Con qué se elige cuál de varias copias se queda. Lo que no se mueve nunca tampoco se
    /// aparta. Mira el disco para saber cuáles son las carpetas de siempre.
    pub fn para_copias(&self) -> Criterio {
        let no_mover = self.preferencias.iter();
        Criterio {
            no_mover: no_mover
                .map(|p| (p.ruta.clone(), p.no_mover.clone()))
                .collect(),
            reglas: self.reglas.clone(),
            ..Criterio::nuevo()
        }
    }

    /// Agrega una regla. Si ya había una para los mismos archivos, la reemplaza.
    pub fn agregar_regla(&mut self, regla: Regla) {
        if let Accion::Carpeta(c) = &regla.accion {
            self.recordar_carpeta(c);
        }
        self.reglas.retain(|r| !r.mismos_archivos(&regla));
        self.reglas.push(regla);
    }

    /// Cambia una regla y la deja en su lugar: entre dos igual de precisas gana la de más abajo.
    /// Si ya no está, la agrega.
    pub fn cambiar_regla(&mut self, antes: &Regla, nueva: Regla) {
        let Some(lugar) = self.reglas.iter().position(|r| r == antes) else {
            return self.agregar_regla(nueva);
        };
        if let Accion::Carpeta(c) = &nueva.accion {
            self.recordar_carpeta(c);
        }
        // Otra para los mismos archivos sobra, como al agregar.
        let mut n = 0..;
        self.reglas
            .retain(|r| n.next() == Some(lugar) || !r.mismos_archivos(&nueva));
        if let Some(r) = self.reglas.iter_mut().find(|r| *r == antes) {
            *r = nueva;
        }
    }

    /// Recuerda una carpeta que eligió la persona: lo que se guarde ahí ya está ordenado,
    /// aunque después la regla se borre.
    pub fn recordar_carpeta(&mut self, carpeta: &str) {
        let primera = carpeta
            .split(['/', '\\'])
            .next()
            .unwrap_or_default()
            .trim()
            .to_string();
        let conocida = organizador_core::categorias::por_nombre(&primera).is_some()
            || self
                .carpetas_propias
                .iter()
                .any(|c| c.to_lowercase() == primera.to_lowercase());
        if !primera.is_empty() && !conocida {
            self.carpetas_propias.push(primera);
        }
    }
}

/// Prueba unas veces: en Windows el antivirus, una copia de seguridad o el proceso que cuida las
/// carpetas pueden tener tomado el archivo por un instante.
fn con_paciencia<T>(f: impl Fn() -> io::Result<T>) -> io::Result<T> {
    for n in 1..5 {
        match f() {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                std::thread::sleep(Duration::from_millis(40) * n);
            }
            r => return r,
        }
    }
    f()
}

/// Escribe el contenido de [`Ajustes::a_json`]. Si falla, lo que había sigue como estaba.
pub fn escribir(datos: &Path, json: &[u8]) -> io::Result<()> {
    let ruta = Ajustes::ruta(datos);
    con_paciencia(|| escribir_seguro(&ruta, json))
}

/// La regla, si esta versión la entiende entera. Una con condiciones que no conocemos no se
/// aplica (movería archivos de más), salvo que sea para dejarlos quietos.
fn regla(v: &Value) -> Option<Regla> {
    let conocidas = ["extension", "contiene", "accion"];
    let entera = |r: &Regla| {
        r.accion == Accion::NoMover
            || v.as_object()
                .is_some_and(|o| o.keys().all(|k| conocidas.contains(&k.as_str())))
    };
    Regla::deserialize(v)
        .ok()
        .filter(|r| r.problema().is_none() && entera(r))
}

fn valor<T: Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

/// Saca `clave` y la interpreta; si falta o no se entiende, el valor de fábrica.
fn campo<T: DeserializeOwned + Default>(c: &mut Map<String, Value>, clave: &str) -> T {
    c.remove(clave)
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

fn si_o_no(c: &mut Map<String, Value>, clave: &str, si_falta: bool) -> bool {
    c.remove(clave)
        .and_then(|v| v.as_bool())
        .unwrap_or(si_falta)
}

/// Saca una lista y se queda con los elementos que se entienden.
fn lista<T: DeserializeOwned>(c: &mut Map<String, Value>, clave: &str) -> Vec<T> {
    match c.remove(clave) {
        Some(Value::Array(v)) => v
            .into_iter()
            .filter_map(|v| serde_json::from_value(v).ok())
            .collect(),
        _ => Vec::new(),
    }
}

/// Lo que sirve de `config.json`, el archivo de la 1.0 (que se deja como está).
fn de_la_primera_version(datos: &Path) -> Option<Ajustes> {
    let bytes = fs::read(datos.join("config.json")).ok()?;
    let Ok(Value::Object(mut c)) = serde_json::from_slice(&bytes) else {
        return None;
    };
    let carpetas: Vec<PathBuf> = lista(&mut c, "carpetas");
    let modo = campo::<String>(&mut c, "modo").parse().unwrap_or_default();
    let recursivo = campo(&mut c, "recursivo");
    let ocultos = campo(&mut c, "incluir_ocultos");
    let no_mover = patrones_viejos(&campo::<String>(&mut c, "excluir"));
    let mut a = Ajustes {
        colores: match campo::<String>(&mut c, "tema").as_str() {
            "claro" => Colores::Claro,
            "oscuro" => Colores::Oscuro,
            _ => Colores::Sistema,
        },
        actual: carpetas.first().cloned(),
        abiertas: carpetas.clone(),
        ..Default::default()
    };
    // La 1.0 tenía las mismas opciones para todas las carpetas.
    for ruta in carpetas {
        a.poner_preferencias(Preferencias {
            ruta,
            modo,
            recursivo,
            no_mover: no_mover.clone(),
            ocultos,
            ..Default::default()
        });
    }
    Some(a)
}

/// Separa lo que la persona escribe en «No mover»: por comas, punto y coma o renglones. Los
/// espacios son parte del nombre.
pub fn separar_nombres(texto: &str) -> Vec<String> {
    texto
        .split([',', ';', '\n'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

/// Una terminación sola, como `.iso`.
fn es_terminacion(p: &str) -> bool {
    p.starts_with('.') && !p.contains(['*', '?', '['])
}

/// Cómo se muestra lo que no se mueve, para poder cambiarlo: `.iso` en vez de `*.iso`, que no
/// lo entiende cualquiera.
pub fn mostrar_no_mover(nombres: &[String]) -> String {
    let nombres = nombres.iter().map(|p| match p.strip_prefix('*') {
        Some(fin) if es_terminacion(fin) => fin,
        _ => p.as_str(),
    });
    nombres.collect::<Vec<_>>().join(", ")
}

/// Lo que la persona dejó escrito. `antes`: lo que había, porque el nombre de un archivo puede
/// tener comas y partirlo sería dejar de cuidarlo.
pub fn leer_no_mover(texto: &str, antes: &[String]) -> Vec<String> {
    let mut texto = texto.to_string();
    let mut nombres = Vec::new();
    for n in antes.iter().filter(|n| n.contains([',', ';'])) {
        if let Some(i) = texto.find(n.as_str()) {
            texto.replace_range(i..i + n.len(), ",");
            nombres.push(n.clone());
        }
    }
    let otros = separar_nombres(&texto).into_iter();
    nombres.extend(
        otros.map(|p| match es_terminacion(&p) && !antes.contains(&p) {
            true => format!("*{p}"),
            false => p,
        }),
    );
    nombres
}

/// La 1.0 también separaba por espacios: `*.tmp *.log` eran dos patrones.
fn patrones_viejos(texto: &str) -> Vec<String> {
    separar_nombres(texto)
        .into_iter()
        .flat_map(|p| {
            let palabras: Vec<&str> = p.split_whitespace().collect();
            if palabras.len() > 1 && palabras.iter().all(|x| x.starts_with("*.")) {
                palabras.into_iter().map(str::to_string).collect()
            } else {
                vec![p]
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regla(ext: &str, carpeta: &str) -> Regla {
        Regla {
            extension: Some(ext.into()),
            contiene: None,
            accion: Accion::Carpeta(carpeta.into()),
        }
    }

    #[test]
    fn ida_y_vuelta() {
        let t = tempfile::tempdir().unwrap();
        let l = Ajustes::leer(t.path());
        assert!(l.primera_vez && l.ajustes == Ajustes::default());
        let mut a = Ajustes {
            colores: Colores::Oscuro,
            letra: Letra::MasGrande,
            simples: true,
            abiertas: vec!["/a".into(), "/b".into()],
            actual: Some("/b".into()),
            ventana: Some(Ventana {
                ancho: 900.0,
                alto: 600.0,
                maximizada: true,
            }),
            avisar_versiones: false,
            ultima_consulta: Some(7),
            version_nueva: Some("2.1.0".into()),
            ..Default::default()
        };
        a.agregar_regla(regla(".xml", "Facturas"));
        a.poner_preferencias(Preferencias {
            ruta: "/a".into(),
            modo: Modo::Fecha,
            no_mover: vec!["*.iso".into()],
            subcarpetas: Some(["Trabajo".to_string()].into()),
            ..Default::default()
        });
        a.guardar(t.path()).unwrap();
        let l = Ajustes::leer(t.path());
        assert!(!l.primera_vez && l.danado.is_none());
        assert_eq!(l.ajustes, a);
    }

    #[test]
    fn lo_que_no_se_entiende_no_arrastra_al_resto() {
        let t = tempfile::tempdir().unwrap();
        fs::write(
            Ajustes::ruta(t.path()),
            r#"{"colores":"violeta","letra":"grande","simples":"sí","abiertas":["/a",3,"/b"],
               "reglas":[{"extension":".xml","accion":{"carpeta":"Facturas"}},{"accion":"volar"},
                         {"extension":".a","accion":{"carpeta":"../afuera"}},
                         {"extension":".pdf","mas_de":30,"accion":{"carpeta":"Viejos"}},
                         {"extension":".iso","mas_de":30,"accion":"no-mover"}],
               "ventana":{"ancho":"x"},"algo_del_futuro":{"x":[1,2]}}"#,
        )
        .unwrap();
        let a = Ajustes::leer(t.path()).ajustes;
        assert_eq!(a.colores, Colores::Sistema);
        assert_eq!(a.letra, Letra::Grande);
        assert!(!a.simples && a.avisar_versiones && a.ventana.is_none());
        assert_eq!(a.abiertas, [PathBuf::from("/a"), PathBuf::from("/b")]);
        assert_eq!(a.reglas[0], regla(".xml", "Facturas"));
        assert_eq!(a.reglas[1].extension.as_deref(), Some(".iso"));
        assert_eq!(a.reglas.len(), 2);
        // Lo que escribió una versión más nueva sigue ahí al guardar, las veces que sea.
        a.guardar(t.path()).unwrap();
        let mut a = Ajustes::leer(t.path()).ajustes;
        a.agregar_regla(regla(".csv", "Cuentas"));
        a.guardar(t.path()).unwrap();
        let v: Value = serde_json::from_slice(&fs::read(Ajustes::ruta(t.path())).unwrap()).unwrap();
        assert_eq!(v["algo_del_futuro"]["x"][1], 2);
        let reglas = v["reglas"].as_array().unwrap();
        assert_eq!(reglas.len(), 6, "{reglas:?}");
        assert!(reglas.iter().any(|r| r["mas_de"] == 30));
        assert!(reglas.iter().any(|r| r["accion"] == "volar"));
    }

    /// Mientras uno lee y otro escribe, ninguno de los dos falla.
    #[test]
    fn leer_y_guardar_a_la_vez() {
        let t = tempfile::tempdir().unwrap();
        let mut a = Ajustes::default();
        a.agregar_regla(regla(".xml", "Facturas"));
        a.guardar(t.path()).unwrap();
        std::thread::scope(|s| {
            let lector = s.spawn(|| {
                for _ in 0..80 {
                    std::thread::sleep(Duration::from_millis(1));
                    let leidos = Ajustes::consultar(t.path());
                    assert_eq!(leidos.map(|a| a.reglas.len()), Some(1));
                }
            });
            while !lector.is_finished() {
                a.guardar(t.path()).unwrap();
            }
        });
    }

    /// Un ajuste que existe pero no se puede leer no es lo mismo que no tener ninguno.
    #[test]
    fn si_no_se_pueden_leer_no_se_empieza_de_cero() {
        let t = tempfile::tempdir().unwrap();
        // Una carpeta en su lugar: leerla falla en todos los sistemas.
        fs::create_dir_all(Ajustes::ruta(t.path())).unwrap();
        let l = Ajustes::leer(t.path());
        assert!(l.sin_leer.is_some() && l.danado.is_none() && !l.primera_vez);
        assert_eq!(Ajustes::consultar(t.path()), None);
    }

    #[test]
    fn consultar_no_toca_nada() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(Ajustes::consultar(t.path()), Some(Ajustes::default()));
        let mut a = Ajustes::default();
        a.agregar_regla(regla(".xml", "Facturas"));
        a.guardar(t.path()).unwrap();
        assert_eq!(Ajustes::consultar(t.path()), Some(a));
        fs::write(Ajustes::ruta(t.path()), "{").unwrap();
        assert_eq!(Ajustes::consultar(t.path()), None);
        assert!(Ajustes::ruta(t.path()).exists());
    }

    #[test]
    fn lo_que_usa_el_automatico() {
        let mut a = Ajustes::default();
        a.agregar_regla(regla(".xml", "Facturas"));
        a.poner_preferencias(Preferencias {
            ruta: "/d".into(),
            modo: Modo::Fecha,
            recursivo: true,
            juntar_carpetas: true,
            accesos_directos: true,
            ..Default::default()
        });
        let (modo, o) = a.para_automatico(Path::new("/d"));
        assert_eq!(
            (modo, o.reglas.len(), o.accesos_directos),
            (Modo::Fecha, 1, true)
        );
        // Solo, nunca entra en carpetas ni las mueve.
        assert!(!o.recursivo && !o.juntar_carpetas && o.subcarpetas.is_none());
    }

    #[test]
    fn un_archivo_danado_se_guarda_aparte() {
        let t = tempfile::tempdir().unwrap();
        fs::write(Ajustes::ruta(t.path()), "{\"colores\": \"osc").unwrap();
        let l = Ajustes::leer(t.path());
        let aparte = l.danado.expect("avisa");
        assert_eq!(l.ajustes, Ajustes::default());
        assert_eq!(fs::read_to_string(&aparte).unwrap(), "{\"colores\": \"osc");
        assert!(!Ajustes::ruta(t.path()).exists());
        // Si vuelve a pasar, el primero tampoco se pierde.
        fs::write(Ajustes::ruta(t.path()), "").unwrap();
        let otro = Ajustes::leer(t.path()).danado.unwrap();
        assert!(otro != aparte && otro.exists());
        assert_eq!(fs::read_to_string(&aparte).unwrap(), "{\"colores\": \"osc");
    }

    #[test]
    fn toma_lo_de_la_primera_version() {
        let t = tempfile::tempdir().unwrap();
        let viejo = r#"{"carpetas":["/d","/e"],"modo":"tipo-fecha","recursivo":true,
            "incluir_ocultos":false,"excluir":"*.tmp *.log, mi nota.txt","tema":"oscuro"}"#;
        fs::write(t.path().join("config.json"), viejo).unwrap();
        let l = Ajustes::leer(t.path());
        assert!(l.primera_vez);
        let a = l.ajustes;
        assert_eq!(a.colores, Colores::Oscuro);
        assert_eq!(a.actual, Some("/d".into()));
        let p = a.preferencias_de(Path::new("/e"));
        assert_eq!((p.modo, p.recursivo), (Modo::TipoFecha, true));
        assert_eq!(p.no_mover, ["*.tmp", "*.log", "mi nota.txt"]);
        assert_eq!(
            fs::read_to_string(t.path().join("config.json")).unwrap(),
            viejo
        );
        // Con ajustes propios, el archivo viejo ya no cuenta.
        Ajustes::default().guardar(t.path()).unwrap();
        assert_eq!(Ajustes::leer(t.path()).ajustes, Ajustes::default());
    }

    #[test]
    fn reglas_y_carpetas_propias() {
        let mut a = Ajustes::default();
        a.agregar_regla(regla(".xml", "Facturas/2026"));
        a.agregar_regla(regla(".XML", "Trabajo"));
        a.agregar_regla(regla(".csv", "Documentos"));
        assert_eq!(
            a.reglas,
            [regla(".XML", "Trabajo"), regla(".csv", "Documentos")]
        );
        // «Facturas» se sigue recordando: lo que quedó ahí no se vuelve a repartir.
        assert_eq!(a.carpetas_propias, ["Facturas", "Trabajo"]);
        a.recordar_carpeta("facturas");
        assert_eq!(a.carpetas_propias.len(), 2);
    }

    #[test]
    fn cambiar_una_regla_la_deja_en_su_lugar() {
        let mut a = Ajustes::default();
        for (e, c) in [(".xml", "Facturas"), (".csv", "Cuentas"), (".txt", "Notas")] {
            a.agregar_regla(regla(e, c));
        }
        a.cambiar_regla(&regla(".csv", "Cuentas"), regla(".csv", "Trabajo/Cuentas"));
        assert_eq!(
            a.reglas,
            [
                regla(".xml", "Facturas"),
                regla(".csv", "Trabajo/Cuentas"),
                regla(".txt", "Notas")
            ]
        );
        assert!(a.carpetas_propias.contains(&"Trabajo".to_string()));
        // Si pasa a hablar de los mismos archivos que otra, queda una sola.
        a.cambiar_regla(&regla(".txt", "Notas"), regla(".xml", "Notas"));
        assert_eq!(
            a.reglas,
            [regla(".csv", "Trabajo/Cuentas"), regla(".xml", "Notas")]
        );
        // Una que ya no está se agrega: lo que la persona escribió no se pierde.
        a.cambiar_regla(&regla(".zip", "x"), regla(".zip", "y"));
        assert_eq!(a.reglas.last(), Some(&regla(".zip", "y")));
    }

    #[test]
    fn preferencias_por_carpeta() {
        let mut a = Ajustes::default();
        let p = Preferencias {
            ruta: "/d".into(),
            recursivo: true,
            ..Default::default()
        };
        a.poner_preferencias(p.clone());
        assert_eq!(a.preferencias_de(Path::new("/d")), p);
        assert!(!a.preferencias_de(Path::new("/otra")).recursivo);
        // Volver a lo de fábrica no deja basura guardada.
        a.poner_preferencias(Preferencias::nuevas("/d".into()));
        assert!(a.preferencias.is_empty());
    }

    #[test]
    fn imagenes_empieza_por_fecha() {
        let mut a = Ajustes::default();
        let fotos = Path::new("/d/Imágenes");
        for (ruta, modo) in [
            ("/d/Imágenes", Modo::Fecha),
            ("/d/Pictures", Modo::Fecha),
            ("/d/Descargas", Modo::Tipo),
            ("/d/Videos", Modo::Tipo),
        ] {
            let ruta = Path::new(ruta);
            assert_eq!(a.preferencias_de(ruta).modo, modo);
            // El automático la ordena igual que la ventana.
            assert_eq!(a.para_automatico(ruta).0, modo);
        }
        // Quien prefiere por tipo lo elige una vez y se recuerda.
        let mut p = a.preferencias_de(fotos);
        p.modo = Modo::Tipo;
        a.poner_preferencias(p.clone());
        let t = tempfile::tempdir().unwrap();
        a.guardar(t.path()).unwrap();
        let mut a = Ajustes::leer(t.path()).ajustes;
        assert_eq!(a.preferencias_de(fotos), p);
        assert_eq!(a.para_automatico(fotos).0, Modo::Tipo);
        p.modo = Modo::Fecha;
        a.poner_preferencias(p);
        assert!(a.preferencias.is_empty());
    }

    /// Lo que ya estaba guardado dice cómo se ordenaba: no cambia solo.
    #[test]
    fn lo_guardado_antes_no_cambia_de_criterio() {
        let t = tempfile::tempdir().unwrap();
        let guardado =
            r#"{"preferencias":[{"ruta":"/d/Imágenes","modo":"tipo","recursivo":true}]}"#;
        fs::write(Ajustes::ruta(t.path()), guardado).unwrap();
        let p = Ajustes::leer(t.path())
            .ajustes
            .preferencias_de(Path::new("/d/Imágenes"));
        assert_eq!((p.modo, p.recursivo), (Modo::Tipo, true));
        // La 1.0 usaba el mismo criterio para todas.
        let t = tempfile::tempdir().unwrap();
        let viejo = r#"{"carpetas":["/d/Imágenes"],"modo":"tipo"}"#;
        fs::write(t.path().join("config.json"), viejo).unwrap();
        let a = Ajustes::leer(t.path()).ajustes;
        assert_eq!(a.para_automatico(Path::new("/d/Imágenes")).0, Modo::Tipo);
    }

    #[test]
    fn nombres_que_no_se_mueven() {
        assert!(separar_nombres(" , ;\n").is_empty());
        assert_eq!(
            separar_nombres("*.iso, mi nota.txt;\nfoto [1].jpg "),
            ["*.iso", "mi nota.txt", "foto [1].jpg"]
        );
    }

    #[test]
    fn lo_que_no_se_mueve_se_muestra_y_se_vuelve_a_leer_igual() {
        let leidos = leer_no_mover("mi nota.txt, .iso, *.tmp, .*", &[]);
        assert_eq!(leidos, ["mi nota.txt", "*.iso", "*.tmp", ".*"]);
        assert_eq!(mostrar_no_mover(&leidos), "mi nota.txt, .iso, .tmp, .*");
        // «Dejarlo siempre donde está» guarda el nombre tal cual, con sus comas.
        let antes = ["Factura, enero; pagada.pdf", "*.iso", ".env"].map(String::from);
        let texto = mostrar_no_mover(&antes);
        assert_eq!(leer_no_mover(&texto, &antes), antes);
        let texto = format!("{texto}, otra.txt");
        assert_eq!(leer_no_mover(&texto, &antes)[3..], ["otra.txt"]);
        assert_eq!(leer_no_mover("otra.txt", &antes), ["otra.txt"]);
    }
}
