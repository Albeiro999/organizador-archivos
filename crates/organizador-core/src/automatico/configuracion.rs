//! Qué carpetas se cuidan y cómo (`automatico.json`).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::{segundos, DIA, QUIETO};
use crate::disco::{apartar_roto, con_paciencia, escribir_seguro, leer};
use crate::error::{Error, Resultado};
use crate::historial::directorio_base;
use crate::nucleo::norm;
use crate::textos::strerror;

const ARCHIVO: &str = "automatico.json";

/// Qué hacer cuando una carpeta se desordena.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cuidado {
    /// Guardarlos sin preguntar. Queda en el historial y se puede deshacer.
    #[default]
    Ordenar,
    /// Solo avisar que hay archivos sueltos. También si una versión más nueva guardó acá
    /// algo que esta no conoce: es lo único que no mueve nada.
    #[serde(other)]
    Avisar,
}

/// Cuánto tiempo tiene que estar suelto un archivo antes de guardarlo solo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Espera {
    /// Apenas termina de llegar.
    AlMomento,
    /// Un día, para encontrar fácil lo que se acaba de bajar.
    #[default]
    UnDia,
    /// Tres días.
    TresDias,
    /// Una semana.
    #[serde(other)]
    UnaSemana,
}

impl Espera {
    pub(super) fn segundos(self) -> i64 {
        match self {
            Espera::AlMomento => QUIETO,
            Espera::UnDia => DIA,
            Espera::TresDias => 3 * DIA,
            Espera::UnaSemana => 7 * DIA,
        }
    }
}

/// Cada cuánto avisar, como mucho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cada {
    /// Una vez por día.
    Dia,
    /// Una vez por semana.
    #[default]
    #[serde(other)]
    Semana,
}

impl Cada {
    pub(super) fn segundos(self) -> i64 {
        match self {
            Cada::Dia => DIA,
            Cada::Semana => 7 * DIA,
        }
    }
}

/// Una carpeta que el programa cuida solo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vigilada {
    /// Carpeta.
    pub ruta: PathBuf,
    /// Si está encendida. Al apagarla se conserva lo elegido.
    pub activa: bool,
    /// Avisar u ordenar.
    #[serde(default)]
    pub cuidado: Cuidado,
    /// Con [`Cuidado::Ordenar`], cuánto esperar.
    #[serde(default)]
    pub espera: Espera,
    /// Con [`Cuidado::Avisar`], cada cuánto.
    #[serde(default)]
    pub cada: Cada,
    /// Cuándo se encendió (segundos desde 1970). Lo pone [`Configuracion::guardar`]; si
    /// cambia, los archivos que hay empiezan a contar de nuevo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desde: Option<i64>,
}

impl Vigilada {
    /// Una carpeta encendida, con lo que viene de fábrica.
    pub fn nueva(ruta: impl Into<PathBuf>) -> Vigilada {
        Vigilada {
            ruta: ruta.into(),
            activa: true,
            cuidado: Cuidado::default(),
            espera: Espera::default(),
            cada: Cada::default(),
            desde: None,
        }
    }
}

/// Lo que eligió la persona (`automatico.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Configuracion {
    /// Carpetas, en el orden en que se agregaron.
    pub carpetas: Vec<Vigilada>,
    /// Si está en pausa, hasta cuándo (segundos desde 1970).
    pub pausado_hasta: Option<i64>,
}

/// Lo que se encontró al leer la configuración.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leida {
    /// Lo que eligió la persona. Vacía si todavía no eligió nada.
    Bien(Configuracion),
    /// No se entendía y quedó aparte, con este nombre. Hay que elegir todo de nuevo: sigue así
    /// hasta que se guarde otra.
    Danada(PathBuf),
    /// Hay una, pero ahora no se puede leer, y por qué. No es lo mismo que no cuidar ninguna
    /// carpeta: no hay que escribirle encima.
    SinLeer(String),
}

impl Configuracion {
    /// Lee la configuración guardada. Una que no se entiende no se borra: queda al lado, con
    /// otro nombre.
    pub fn leer() -> Leida {
        let ruta = match directorio_base() {
            Ok(b) => b.join(ARCHIVO),
            Err(e) => return Leida::SinLeer(e.to_string()),
        };
        match leer(&ruta) {
            Ok(Some(texto)) => {
                if let Ok(c) = serde_json::from_slice(&texto) {
                    return Leida::Bien(c);
                }
                apartar_roto(&ruta);
                match apartada(&ruta).filter(|_| !ruta.exists()) {
                    Some(r) => Leida::Danada(r),
                    None => Leida::SinLeer("el archivo está dañado".into()),
                }
            }
            // La pudo haber apartado otro proceso, o la vez pasada.
            Ok(None) => apartada(&ruta).map_or_else(|| Leida::Bien(Self::default()), Leida::Danada),
            Err(e) => Leida::SinLeer(strerror(&e)),
        }
    }

    /// Lo guardado, solo para mirarlo: vacío si no hay nada, si no se entiende o si ahora no se
    /// puede leer. Para cambiarlo está [`Configuracion::editar`].
    pub fn cargar() -> Configuracion {
        match Self::leer() {
            Leida::Bien(c) => c,
            _ => Configuracion::default(),
        }
    }

    /// Lo mismo, sin tocar nada. `None`: hay algo guardado, pero no se puede leer.
    pub fn consultar() -> Option<Configuracion> {
        let ruta = directorio_base().ok()?.join(ARCHIVO);
        match leer(&ruta) {
            Ok(Some(texto)) => serde_json::from_slice(&texto).ok(),
            Ok(None) if apartada(&ruta).is_none() => Some(Configuracion::default()),
            _ => None,
        }
    }

    /// Cambia lo guardado y devuelve cómo quedó. Parte de lo que haya ahora en el disco: la
    /// ventana y el segundo plano escriben el mismo archivo. Si no se puede leer, no lo toca.
    pub fn editar(f: impl FnOnce(&mut Configuracion)) -> Resultado<Configuracion> {
        let antes = Self::la_de_antes()?;
        let mut c = antes.clone();
        f(&mut c);
        if c == antes {
            return Ok(c);
        }
        c.escribir(&antes)
    }

    /// Guarda la configuración en lugar de la que haya, salvo que esa no se pueda leer.
    pub fn guardar(&self) -> Resultado<()> {
        self.clone().escribir(&Self::la_de_antes()?).map(|_| ())
    }

    fn la_de_antes() -> Resultado<Configuracion> {
        match Self::leer() {
            Leida::Bien(c) => Ok(c),
            Leida::Danada(_) => Ok(Configuracion::default()),
            Leida::SinLeer(e) => Err(Error::OperacionInvalida(format!(
                "Ahora no se puede leer la lista de carpetas ({e}). Quedó como estaba."
            ))),
        }
    }

    fn escribir(mut self, antes: &Configuracion) -> Resultado<Configuracion> {
        let ruta = directorio_base()?.join(ARCHIVO);
        for v in &mut self.carpetas {
            let clave = norm(&v.ruta);
            let anterior = antes.carpetas.iter().find(|a| norm(&a.ruta) == clave);
            v.desde = match anterior {
                Some(a) if a.activa || !v.activa => a.desde,
                // Se está rehaciendo una lista dañada: lo suelto sigue contando igual.
                None if v.desde.is_some() => v.desde,
                _ => v.activa.then(|| segundos(SystemTime::now())),
            };
        }
        let texto = serde_json::to_vec_pretty(&self).map_err(std::io::Error::other)?;
        con_paciencia(|| escribir_seguro(&ruta, &texto))?;
        Ok(self)
    }

    /// Si hay al menos una carpeta encendida.
    pub fn hay_algo_que_hacer(&self) -> bool {
        self.carpetas.iter().any(|c| c.activa)
    }

    /// Si a esa hora está en pausa. Una pausa de más de un mes no la pidió nadie: es que
    /// cambió la hora de la computadora.
    pub fn en_pausa(&self, ahora: SystemTime) -> bool {
        self.pausado_hasta
            .is_some_and(|p| (1..=31 * DIA).contains(&p.saturating_sub(segundos(ahora))))
    }
}

/// La última que se apartó por estar dañada, si hay alguna (ver [`apartar_roto`]).
fn apartada(ruta: &Path) -> Option<PathBuf> {
    let nombre = ruta.file_stem()?.to_str()?;
    let con = |n: String| ruta.with_file_name(format!("{nombre} (dañado{n}).json"));
    (1..100)
        .map(|n| {
            con(if n == 1 {
                String::new()
            } else {
                format!(" {n}")
            })
        })
        .take_while(|r| r.exists())
        .last()
}
