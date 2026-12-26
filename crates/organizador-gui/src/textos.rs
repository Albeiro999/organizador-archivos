//! Las frases de la ventana. Están juntas para poder revisar que se lean bien con uno, con
//! varios y con ninguno.

use std::time::{Duration, Instant};

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeDelta};
use organizador_core::apartadas::{Envio, Porque};
use organizador_core::automatico::{Cada, Cuidado, Espera, Problema, Situacion, Turno, Vigilada};
use organizador_core::duplicados::Ventaja;
use organizador_core::fechas::{Fecha, Fuente};
use organizador_core::historial::{Corte, Estado as EstadoDeOperacion, Resumen, TipoOperacion};
use organizador_core::nucleo::Movimiento;
use organizador_core::protegidos::Motivo;
use organizador_core::reglas::{self, Accion, Regla};
use organizador_core::textos::{archivos_y_carpetas, enumerar, miles, plural, segun};
use organizador_core::unicode::casefold;

use crate::formato::{
    dia, leer_momento, mayuscula, momento, momento_corto, momento_que_viene, tamano,
};
use crate::modelo::automatico::{Automatico, Marcha};
use crate::modelo::copias::{Copias, Etapa, Resultado};
use crate::modelo::hecho::{Destino, Hecho, Otra};
use crate::modelo::historial::Hallado;
use crate::modelo::operacion::{Operacion, Que};
use crate::modelo::pestana::{Estado, Pestana, Sugerencia, Ver};
use crate::modelo::{Cuanto, Dialogo, Pregunta};
use crate::vista::Quietos;

/// Lo que se promete antes de mover nada.
pub const TRANQUILO: &str = "No se borra nada. Podés deshacerlo cuando quieras.";
/// Lo mismo, cuando se van a quitar carpetas que quedan vacías.
pub const TRANQUILO_CON_VACIAS: &str =
    "No se borra ningún archivo. Podés deshacerlo cuando quieras.";
/// Después de ordenar.
pub const SE_PUEDE_DESHACER: &str = "Podés deshacerlo cuando quieras desde Historial.";

fn archivos(n: usize) -> String {
    plural(n, "archivo", "archivos")
}

/// Un título y lo que va debajo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Titulo {
    /// En grande.
    pub titulo: String,
    /// Debajo, en una o dos frases. Puede estar vacío.
    pub bajada: String,
}

fn titulo(titulo: impl Into<String>, bajada: impl Into<String>) -> Titulo {
    Titulo {
        titulo: titulo.into(),
        bajada: bajada.into(),
    }
}

// ----------------------------------------------------------------- ordenar

/// `1.210 archivos sueltos`, `1 carpeta suelta`, `5 carpetas y 1.210 archivos sueltos`.
fn sueltos(archivos_: usize, carpetas: usize) -> String {
    let a = archivos(archivos_);
    let c = plural(carpetas, "carpeta", "carpetas");
    match (archivos_, carpetas) {
        (n, 0) => format!("{a} {}", segun(n, "suelto", "sueltos")),
        (0, n) => format!("{c} {}", segun(n, "suelta", "sueltas")),
        _ => format!("{c} y {a} sueltos"),
    }
}

/// Lo que encabeza la pantalla de una carpeta.
pub fn carpeta(p: &Pestana) -> Titulo {
    let nombre = &p.nombre;
    if let Some(h) = &p.hecho {
        return hecho(h, nombre);
    }
    let v =
        match (&p.estado, p.vista()) {
            (Estado::Rechazada(motivo), _) => {
                return titulo(format!("{nombre} no se puede ordenar"), motivo.clone())
            }
            (Estado::NoDisponible, _) => return titulo(
                format!("No se puede abrir {nombre}"),
                "Puede que la hayan borrado o que tenga otro nombre. Si está en un pendrive, un \
                 disco externo o la red, conectalo y volvé a intentar.",
            ),
            (_, Some(v)) => v,
            (_, None) => {
                let n = p.vistos();
                let bajada = if n == 0 {
                    String::new()
                } else {
                    format!("{} hasta ahora.", archivos(n))
                };
                return titulo(format!("Mirando {nombre}"), bajada);
            }
        };
    let (de_archivos, de_carpetas) = (v.len() - v.carpetas, v.carpetas);
    if v.is_empty() {
        let n = v.plan.carpetas_sueltas;
        // Las fotos de Imágenes, por tipo: están sueltas y es ahí donde van.
        let ya_estan = match v.ya_estan() {
            0 => String::new(),
            ya => format!(
                "{} ya {} en la carpeta de su tipo.",
                archivos(ya),
                segun(ya, "está", "están")
            ),
        };
        return match n {
            0 if !ya_estan.is_empty() => titulo(format!("{nombre} está en orden"), ya_estan),
            0 if v.quietos.is_empty() => titulo(
                format!("{nombre} está en orden"),
                "No hay archivos sueltos.",
            ),
            0 => titulo(
                format!("{nombre} está en orden"),
                "Lo único suelto es lo que conviene dejar donde está.",
            ),
            n => {
                let quedan = format!(
                    "{} {} sin tocar.",
                    segun(n, "Queda", "Quedan"),
                    segun(n, "1 carpeta tuya", &format!("{} carpetas tuyas", miles(n)))
                );
                titulo(
                    "Los archivos sueltos ya están ordenados",
                    format!("{ya_estan} {quedan}").trim_start(),
                )
            }
        };
    }
    // Sueltos son también los que ya están en la carpeta de su tipo: se cuentan los que se mueven.
    let cuantos = if v.plan.recursivo || v.ya_estan() > 0 {
        format!(
            "{} para ordenar",
            archivos_y_carpetas(de_archivos, de_carpetas)
        )
    } else {
        sueltos(de_archivos, de_carpetas)
    };
    if p.ver == Ver::Ahora {
        return titulo(cuantos, format!("Así está {nombre} ahora."));
    }
    let c = p.cuenta();
    let sin_elegir = v.len() - c.total();
    let ordenados = match (c.archivos, c.carpetas) {
        (0, 0) => return titulo(cuantos, "No hay nada elegido para ordenar."),
        (a, b) if sin_elegir > 0 => format!(
            "{} {}",
            segun(a + b, "Se ordenaría", "Se ordenarían"),
            miles(a + b)
        ),
        (1, 0) => "Quedaría ordenado".into(),
        (0, 1) => "Quedaría ordenada".into(),
        (0, _) => "Quedarían ordenadas".into(),
        _ => "Quedarían ordenados".into(),
    };
    let mut bajada = match c.destinos {
        1 => {
            let unico = c.por_grupo.iter().position(|n| *n > 0).unwrap_or(0);
            format!(
                "{ordenados} en la carpeta {}, dentro de {nombre}.",
                v.grupos[unico].nombre
            )
        }
        n => format!("{ordenados} en {} carpetas dentro de {nombre}.", miles(n)),
    };
    if c.se_vacian > 0 {
        bajada.push_str(&format!(
            " {} vacía{s} y se quita{n}.",
            segun(
                c.se_vacian,
                "1 carpeta queda",
                &format!("{} carpetas quedan", miles(c.se_vacian))
            ),
            s = segun(c.se_vacian, "", "s"),
            n = segun(c.se_vacian, "", "n"),
        ));
    }
    if sin_elegir > 0 {
        bajada.push_str(segun(
            sin_elegir,
            " El otro no se mueve.",
            " Los demás no se mueven.",
        ));
    }
    titulo(cuantos, bajada)
}

/// Lo que dice el botón principal.
pub fn boton_ordenar(p: &Pestana) -> String {
    let c = p.cuenta();
    match c.total() {
        0 => "Ordenar".into(),
        _ => format!("Ordenar {}", archivos_y_carpetas(c.archivos, c.carpetas)),
    }
}

/// La frase que tranquiliza, al lado del botón.
pub fn pie(p: &Pestana) -> &'static str {
    if p.hecho.as_ref().is_some_and(|h| !h.ids.is_empty()) {
        SE_PUEDE_DESHACER
    } else if p.cuenta().se_vacian > 0 {
        TRANQUILO_CON_VACIAS
    } else {
        TRANQUILO
    }
}

/// Lo que se cuenta después de ordenar.
pub fn hecho(h: &Hecho, nombre: &str) -> Titulo {
    if let (0, Some(e)) = (h.total(), &h.error) {
        return titulo(format!("No se pudo ordenar {nombre}"), e.clone());
    }
    let mut frases = Vec::new();
    match h.destinos.as_slice() {
        [] => {}
        [d] => frases.push(format!(
            "{} en la carpeta {}, dentro de {nombre}.",
            segun(h.total(), "Quedó", "Quedaron"),
            d.nombre
        )),
        v => frases.push(format!(
            "Quedaron en {} carpetas dentro de {nombre}.",
            miles(v.len())
        )),
    }
    if let Some((c, faltan)) = h.corte.filter(|(_, n)| *n > 0) {
        frases.push(match c {
            Corte::Detenida => format!("{} como {}.", quedo(faltan), estaba(faltan)),
            _ => format!(
                "{} sin mover: se desconectó el disco o dejó de responder.",
                quedo(faltan)
            ),
        });
    }
    if h.sacados > 0 {
        frases.push(format!(
            "{} que sacaste de la lista {} donde {}.",
            miles(h.sacados),
            segun(h.sacados, "sigue", "siguen"),
            estaba(h.sacados)
        ));
    }
    frases.extend(ya_no_estaban(h));
    if h.quitadas > 0 {
        frases.push(format!(
            "Se {} {} que {} {}.",
            segun(h.quitadas, "quitó", "quitaron"),
            plural(h.quitadas, "carpeta", "carpetas"),
            segun(h.quitadas, "quedó", "quedaron"),
            segun(h.quitadas, "vacía", "vacías")
        ));
    }
    if let Some(e) = &h.error_historial {
        frases.push(format!(
            "Se ordenó, pero no se pudo terminar de guardar el historial ({e})."
        ));
    }
    titulo(h.titulo(), frases.join(" "))
}

/// Los que la persona movió o borró entre que los vio y que les tocaba. No es una falla.
fn ya_no_estaban(h: &Hecho) -> Option<String> {
    let n = h.ya_no_estaban;
    (n > 0).then(|| {
        format!(
            "{} ya no {} cuando fui a {}.",
            archivos(n),
            estaba(n),
            segun(n, "moverlo", "moverlos")
        )
    })
}

/// Las otras carpetas que se ordenaron a la vez. El total cuenta también lo que se movió en la
/// que se está mirando, si se llegó a ordenar.
pub fn otras_ordenadas(h: Option<&Hecho>, otras: &[Otra]) -> Option<String> {
    let otras: Vec<&Otra> = otras.iter().filter(|o| !o.ids.is_empty()).collect();
    if otras.is_empty() {
        return None;
    }
    let nombres: Vec<&str> = otras.iter().map(|o| o.nombre.as_str()).collect();
    let archivos: usize = otras.iter().map(|o| o.archivos).sum();
    let carpetas: usize = otras.iter().map(|o| o.carpetas).sum();
    let n = otras.len();
    Some(format!(
        "{} {}: {} en total.",
        if h.is_some_and(|h| h.total() > 0) {
            segun(n, "También se ordenó", "También se ordenaron")
        } else {
            segun(n, "Se ordenó", "Se ordenaron")
        },
        enumerar(&nombres),
        archivos_y_carpetas(
            archivos + h.map_or(0, |h| h.archivos),
            carpetas + h.map_or(0, |h| h.carpetas)
        )
    ))
}

/// Las que quedaron sin mirar porque la persona detuvo todo antes.
pub fn sin_llegar(otras: &[Otra]) -> Option<String> {
    let faltan = otras.iter().filter(|o| !o.llego);
    let nombres: Vec<&str> = faltan.map(|o| o.nombre.as_str()).collect();
    (!nombres.is_empty()).then(|| format!("Se detuvo antes de llegar a {}.", enumerar(&nombres)))
}

/// Lo que salió mal en otra de las carpetas que se ordenaron a la vez, si algo salió mal.
pub fn problema_en_otra(h: &Hecho, nombre: &str) -> Option<String> {
    if let (0, Some(_)) = (h.total(), &h.error) {
        return Some(format!("No se pudo ordenar {nombre}"));
    }
    if let Some((Corte::Interrumpida, _)) = h.corte {
        return Some(format!("{nombre} quedó a medias"));
    }
    let n = h.fallidos();
    (n > 0).then(|| {
        format!(
            "En {nombre}, {} {} sin mover",
            archivos(n),
            segun(n, "quedó", "quedaron")
        )
    })
}

fn quedo(n: usize) -> String {
    format!("{} {}", segun(n, "Quedó", "Quedaron"), archivos(n))
}

fn estaba(n: usize) -> &'static str {
    segun(n, "estaba", "estaban")
}

/// `412 archivos`, `5 carpetas`: lo que quedó en una carpeta.
pub fn en_destino(d: &Destino) -> String {
    let carpetas: usize = d
        .mezcla
        .iter()
        .filter(|(c, _)| *c == organizador_core::categorias::CARPETAS)
        .map(|(_, n)| n)
        .sum();
    archivos_y_carpetas(d.cantidad() - carpetas, carpetas)
}

/// Antes de ordenar algo que puede dejar de funcionar: título y explicación.
pub fn advertencia(m: Motivo) -> Titulo {
    match m {
        Motivo::Proyecto => titulo(
            "Esta carpeta parece un proyecto",
            "Sus archivos dependen de estar juntos. Si los separás, puede dejar de abrir.",
        ),
        _ => titulo(
            "Esta carpeta parece un programa",
            "Si se separan sus archivos, el programa deja de abrir.",
        ),
    }
}

/// La fecha con la que se eligió la carpeta de `m`, y de dónde salió: «sacada el 16 de abril de
/// 2024». La del archivo suele ser la de cuando se copió, y al que acompaña a otro le toca la de
/// ese otro.
pub fn fecha_usada(m: &Movimiento, f: Fecha, con: Option<&str>, hoy: NaiveDate) -> String {
    let d = dia(f.dia, hoy);
    if let Some(otro) = con {
        return format!("del {d}, como {otro}");
    }
    match f.fuente {
        Fuente::Camara if m.categoria == "Videos" => format!("grabado el {d}"),
        Fuente::Camara => format!("sacada el {d}"),
        Fuente::Nombre => format!("{d} según su nombre"),
        Fuente::Modificacion => format!("modificado el {d}"),
        // La del archivo es imposible, como la de los .zip sin fechas.
        Fuente::Creacion | Fuente::Cambio => format!("llegó el {d}"),
    }
}

/// Encabeza lo que se dejó en su lugar a propósito: «2 archivos se quedaron donde estaban». Si la
/// persona además sacó algunos, no son los únicos.
pub fn se_quedaron(q: &[Quietos], sacados: usize) -> String {
    let n: usize = q.iter().map(|q| q.rutas.len()).sum();
    let carpetas = q.iter().map(|q| q.carpetas).sum();
    format!(
        "{}{} {} donde {}",
        archivos_y_carpetas(n - carpetas, carpetas),
        if sacados > 0 { " también" } else { "" },
        segun(n, "se quedó", "se quedaron"),
        estaba(n)
    )
}

/// `9 accesos directos, 2 descargas sin terminar y 1 archivo temporal.`
pub fn quietos(q: &[Quietos]) -> String {
    let partes: Vec<String> = q.iter().map(|q| q.motivo.contar(q.rutas.len())).collect();
    format!("{}.", enumerar(&partes))
}

/// Por qué se queda uno de los que se encontraron buscando. `escrito`: lo que hay en «No mover
/// nunca» que lo alcanza.
pub fn no_se_mueve(nombre: &str, motivo: Motivo, escrito: &[String]) -> String {
    let varios = que_alcanza_a_otros(nombre, escrito);
    let por = match motivo {
        Motivo::Excluido if escrito.is_empty() => "va junto con otro que pediste no mover",
        Motivo::Excluido if varios.is_empty() => "pediste no moverlo nunca",
        Motivo::Excluido => {
            return format!("Se queda: pediste no mover nunca los {}", enumerar(&varios))
        }
        Motivo::YaEsta(en) => return format!("Se queda: ya está en {en}"),
        Motivo::AccesoDirecto => "es un acceso directo",
        Motivo::DescargaSinTerminar => "es una descarga sin terminar",
        Motivo::Temporal => "es un archivo temporal",
        Motivo::InternoDePrograma => "es una pieza de un programa",
        Motivo::Programa => "es la carpeta de un programa",
        Motivo::Proyecto => "es la carpeta de un proyecto",
        Motivo::PaginaGuardada => "es una página guardada",
        Motivo::DatosDePrograma => "es una carpeta con datos de un programa",
        Motivo::Personal => "es una carpeta personal",
        Motivo::Regla => "lo dice una regla tuya",
        Motivo::EstePrograma => "es de este programa",
        Motivo::NombreOcupado => "adonde iría ya hay otro con ese nombre",
        Motivo::NombreRaro => "el sistema no admite su nombre",
        Motivo::NombreLargo => "tiene un nombre demasiado largo",
        Motivo::DelSistema => "es del sistema",
        Motivo::Oculto => "está oculto",
    };
    format!("Se queda: {por}")
}

/// De lo escrito en «No mover nunca», lo que no es el nombre de este archivo: `*.iso`.
fn que_alcanza_a_otros(nombre: &str, escrito: &[String]) -> Vec<String> {
    let nombre = casefold(nombre);
    let otros = escrito.iter().filter(|x| casefold(x) != nombre);
    otros.cloned().collect()
}

/// El botón que lo vuelve a mover. Si alcanza a otros, lo dice.
pub fn volver_a_mover(nombre: &str, escrito: &[String]) -> String {
    let varios = que_alcanza_a_otros(nombre, escrito);
    if varios.is_empty() {
        "Moverlo".into()
    } else {
        format!("Mover los {}", enumerar(&varios))
    }
}

/// Pregunta después de elegir una carpeta a mano.
pub fn sugerencia(s: &Sugerencia) -> Titulo {
    titulo(
        format!("¿Mandar siempre los {} a {}?", s.extension, s.carpeta),
        match s.otros {
            0 => "Vale también para los que lleguen después.".to_string(),
            1 => "Hay 1 más en esta carpeta.".to_string(),
            n => format!("Hay {} más en esta carpeta.", miles(n)),
        },
    )
}

/// Lo que quedó en «Otros» y ahora tiene un lugar mejor.
pub fn mejorables(n: usize) -> String {
    format!(
        "{} de Otros ahora {} una carpeta mejor.",
        archivos(n),
        segun(n, "tiene", "tienen")
    )
}

/// Lo que dice el botón que abre la lista de unos cuantos archivos.
pub fn ver_cuales(n: usize) -> &'static str {
    segun(n, "Ver cuál", "Ver cuáles")
}

/// Una carpeta de la pantalla inicial.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tarjeta {
    /// En grande. Vacío si no hay nada que contar.
    pub numero: String,
    /// Debajo del número.
    pub texto: String,
    /// Tamaño, debajo del nombre.
    pub detalle: String,
}

/// Lo que se cuenta de una carpeta conocida.
pub fn tarjeta(c: &Cuanto) -> Tarjeta {
    let t = |numero: String, texto: &str, detalle: String| Tarjeta {
        numero,
        texto: texto.into(),
        detalle,
    };
    match c {
        Cuanto::Contando => t(String::new(), "Mirando…", String::new()),
        Cuanto::NoSePuede(_) => t(String::new(), "No se puede ordenar", String::new()),
        Cuanto::Lista(v) if v.is_empty() => t(String::new(), "En orden", String::new()),
        Cuanto::Lista(v) => {
            let n = v.len() - v.carpetas;
            if n == 0 {
                let texto = segun(v.carpetas, "carpeta suelta", "carpetas sueltas");
                return t(miles(v.carpetas), texto, String::new());
            }
            t(
                miles(n),
                segun(n, "archivo suelto", "archivos sueltos"),
                tamano(v.tamano),
            )
        }
    }
}

// ---------------------------------------------------------------- en curso

/// Lo que se está haciendo: `Ordenando 312 de 1.210` y cuánto falta.
pub fn operacion(o: &Operacion, ahora: Instant) -> Titulo {
    let que = match o.que {
        Que::Ordenar => "Ordenando",
        Que::Deshacer => "Devolviendo",
        Que::Apartar => "Apartando",
        Que::Papelera => "Mandando a la Papelera",
    };
    let bajada = if o.deteniendo() {
        "Deteniendo. Termina con el archivo que está moviendo.".to_string()
    } else {
        o.falta(ahora).map(falta).unwrap_or_default()
    };
    titulo(
        format!("{que} {} de {}", miles(o.hechos()), archivos(o.total())),
        bajada,
    )
}

fn falta(d: Duration) -> String {
    match (d.as_secs() + 30) / 60 {
        0 => "Falta menos de 1 minuto.".into(),
        1 => "Falta cerca de 1 minuto.".into(),
        n => format!("Faltan unos {n} minutos."),
    }
}

// ---------------------------------------------------------------- diálogos

/// Lo que dice una ventana que pregunta.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextoDeDialogo {
    /// La pregunta.
    pub titulo: String,
    /// Lo que hay que saber para contestar.
    pub parrafos: Vec<String>,
    /// Botón principal.
    pub si: String,
    /// Otra forma de seguir.
    pub otra: Option<String>,
    /// Botón para no hacer nada. Es el que tiene el foco.
    pub no: String,
    /// Lo que se pierde no vuelve.
    pub peligro: bool,
}

/// Los textos de un diálogo. `o`: lo que se está haciendo, si hay algo.
pub fn dialogo(d: &Dialogo, o: Option<&Operacion>) -> TextoDeDialogo {
    match d {
        Dialogo::Deshacer(p) => volver_atras(p),
        Dialogo::Cerrar => TextoDeDialogo {
            titulo: "Todavía se están moviendo archivos".into(),
            parrafos: vec![format!(
                "{}{}",
                o.map(|o| format!("Van {} de {}. ", miles(o.hechos()), miles(o.total())))
                    .unwrap_or_default(),
                match o.map(|o| o.que) {
                    Some(Que::Papelera) => "Las que ya se mandaron están en la Papelera.",
                    _ => "Lo que ya se movió queda así y se puede deshacer.",
                }
            )],
            si: "Cerrar al terminar".into(),
            otra: Some("Detener y cerrar".into()),
            no: "Seguir acá".into(),
            peligro: false,
        },
        Dialogo::Olvidar(_) => TextoDeDialogo {
            titulo: "¿Quitar esto del historial?".into(),
            parrafos: vec![
                "Los archivos se quedan donde están, pero ya no vas a poder deshacerlo, ni \
                 buscar adónde fue cada uno."
                    .into(),
            ],
            si: "Quitar".into(),
            otra: None,
            no: "Dejarlo".into(),
            peligro: true,
        },
        Dialogo::OlvidarTodo => TextoDeDialogo {
            titulo: "¿Vaciar el historial?".into(),
            parrafos: vec![
                "Los archivos se quedan donde están, pero ya no vas a poder deshacer nada de lo \
                 que se ordenó hasta ahora, ni buscar adónde fue cada uno."
                    .into(),
            ],
            si: "Vaciar".into(),
            otra: None,
            no: "Dejarlo".into(),
            peligro: true,
        },
    }
}

fn volver_atras(p: &Pregunta) -> TextoDeDialogo {
    let e = &p.ensayo;
    let mut parrafos = Vec::new();
    if p.otras > 0 {
        parrafos.push(format!(
            "También se {} después, porque movi{} algunos de los mismos archivos.",
            segun(
                p.otras,
                "deshace 1 cosa que se hizo",
                &format!("deshacen {} cosas que se hicieron", miles(p.otras))
            ),
            segun(p.otras, "ó", "eron")
        ));
    } else if e.vuelven > 0 {
        parrafos.push(format!(
            "{} {} a donde {}.",
            segun(e.vuelven, "Vuelve", "Vuelven"),
            archivos_y_carpetas(e.vuelven - e.carpetas.min(e.vuelven), e.carpetas),
            segun(e.vuelven, "estaba", "estaban")
        ));
    }
    if e.cambiados > 0 {
        parrafos.push(format!(
            "{} {} desde que se {}. {} como {} ahora.",
            archivos(e.cambiados),
            segun(e.cambiados, "cambió", "cambiaron"),
            segun(e.cambiados, "ordenó", "ordenaron"),
            segun(e.cambiados, "Vuelve", "Vuelven"),
            segun(e.cambiados, "está", "están")
        ));
    }
    if e.no_estan > 0 {
        parrafos.push(format!(
            "{} ya no {} donde {} quedado: {}. {} no {}.",
            archivos(e.no_estan),
            segun(e.no_estan, "está", "están"),
            segun(e.no_estan, "había", "habían"),
            segun(
                e.no_estan,
                "se movió, se borró o está en la Papelera",
                "se movieron, se borraron o están en la Papelera"
            ),
            segun(e.no_estan, "Ese", "Esos"),
            segun(e.no_estan, "vuelve", "vuelven")
        ));
    }
    if e.ocupados > 0 {
        parrafos.push(format!(
            "{} no {} volver con su nombre: en su lugar ya hay {}.",
            archivos(e.ocupados),
            segun(e.ocupados, "puede", "pueden"),
            segun(e.ocupados, "otro archivo", "otros archivos")
        ));
    }
    TextoDeDialogo {
        titulo: format!("¿Deshacer lo que se ordenó en {}?", enumerar(&p.carpetas)),
        parrafos,
        si: "Deshacer".into(),
        otra: (e.ocupados > 0).then(|| {
            format!(
                "Deshacer y devolver {} con otro nombre",
                segun(e.ocupados, "ese", "esos")
            )
        }),
        no: "Dejar como está".into(),
        peligro: false,
    }
}

// --------------------------------------------------------------- historial

/// Una fila del historial.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fila {
    /// `Hoy, 10:42`.
    pub cuando: String,
    /// `1.210 archivos de Descargas`.
    pub que: String,
    /// Algo más que conviene saber.
    pub nota: String,
    /// Si todavía queda algo por deshacer.
    pub se_puede_deshacer: bool,
}

/// Los textos de una operación. `nombre`: cómo se llama su carpeta.
pub fn fila(r: &Resumen, nombre: &str, ahora: NaiveDateTime) -> Fila {
    let cuantos = archivos_y_carpetas(r.total - r.carpetas.min(r.total), r.carpetas);
    let que = match r.tipo {
        TipoOperacion::Copias => format!(
            "{} de {nombre}",
            plural(r.total, "copia apartada", "copias apartadas")
        ),
        _ if r.total == 0 => format!("Nada de {nombre}"),
        _ => format!("{cuantos} de {nombre}"),
    };
    let faltaron = |n: usize| {
        format!(
            "{} sin mover",
            segun(n, "1 quedó", &format!("{} quedaron", miles(n)))
        )
    };
    let nota = match r.estado {
        EstadoDeOperacion::Deshecha => "Deshecho".to_string(),
        // Puede ser uno que la persona devolvió buscándolo: no es que falte nada.
        EstadoDeOperacion::DeshechaEnParte => {
            let volvieron = r.total - (r.quedan + r.no_encontrados).min(r.total);
            let quedan = format!("{} {}", segun(r.quedan, "queda", "quedan"), miles(r.quedan));
            match volvieron {
                0 => format!("Deshecho en parte: {quedan}"),
                n => format!("{} {}, {quedan}", segun(n, "Volvió", "Volvieron"), miles(n)),
            }
        }
        _ => match (r.corte, r.fallos, r.tipo) {
            (Some(Corte::Detenida), ..) => "Detenido antes de terminar".into(),
            (Some(_), ..) => "Se cortó antes de terminar".into(),
            (None, n, _) if n > 0 => faltaron(n),
            (None, _, TipoOperacion::Automatico) => "Automático".into(),
            _ => String::new(),
        },
    };
    Fila {
        cuando: leer_momento(&r.fecha)
            .map(|f| momento_corto(f, ahora))
            .unwrap_or_default(),
        que,
        nota,
        se_puede_deshacer: r.quedan > 0,
    }
}

/// Volver atrás de una vez lo que se hizo de una vez, como ordenar varias carpetas.
pub fn deshacer_juntas(n: usize) -> String {
    format!("Deshacer las {} que se hicieron juntas", miles(n))
}

/// La cabecera de los archivos de una operación.
pub fn detalle(r: &Resumen, nombre: &str, ahora: NaiveDateTime) -> Titulo {
    let f = fila(r, nombre, ahora);
    let nota = if f.nota.is_empty() { "" } else { ". " };
    titulo(f.que, format!("{}{nota}{}", f.cuando, f.nota))
}

/// Dónde quedó un archivo que se movió a `carpeta`. Con `ahora`, dice también desde cuándo.
pub fn donde_quedo(x: &Hallado, carpeta: &str, ahora: Option<NaiveDateTime>) -> String {
    if !x.esta {
        return format!("Fue a {carpeta}, pero ya no está ahí");
    }
    match ahora.zip(leer_momento(&x.archivo.fecha)) {
        Some((ahora, f)) => format!("Está en {carpeta} desde {}", momento(f, ahora)),
        None => format!("Está en {carpeta}"),
    }
}

// --------------------------------------------------------------- automático

/// Cómo se llama cada forma de cuidar una carpeta.
pub fn cuidado(c: Cuidado) -> &'static str {
    match c {
        Cuidado::Avisar => "Solo avisarme",
        Cuidado::Ordenar => "Ordenar",
    }
}

/// Cuánto se espera antes de guardar un archivo.
pub fn espera(e: Espera) -> &'static str {
    match e {
        Espera::AlMomento => "Al momento",
        Espera::UnDia => "Después de 1 día",
        Espera::TresDias => "Después de 3 días",
        Espera::UnaSemana => "Después de 1 semana",
    }
}

/// Cada cuánto se avisa.
pub fn cada(c: Cada) -> &'static str {
    match c {
        Cada::Dia => "Una vez por día",
        Cada::Semana => "Una vez por semana",
    }
}

/// Cuánto se deja cada archivo en su lugar antes de guardarlo solo.
pub fn cuanto_espero(e: Espera) -> &'static str {
    match e {
        Espera::AlMomento => "Cada archivo se mueve apenas termina de llegar.",
        Espera::UnDia => {
            "Espero un día antes de mover cada archivo, así encontrás lo que acabás de bajar."
        }
        Espera::TresDias => {
            "Espero tres días antes de mover cada archivo, así encontrás lo que acabás de bajar."
        }
        Espera::UnaSemana => {
            "Espero una semana antes de mover cada archivo, así encontrás lo que acabás de bajar."
        }
    }
}

/// Lo que se pregunta cuando hay tantos para guardar que conviene que lo decida la persona. En
/// la ventana y en el aviso del sistema, igual.
pub fn en_espera(n: usize, nombre: &str) -> Titulo {
    titulo(
        format!("Hay {} para ordenar en {nombre}", archivos(n)),
        "Como son muchos, no se movió ninguno. ¿Los ordeno?",
    )
}

/// Por qué no se está cuidando una carpeta, o quedó algo sin guardar.
pub fn problema(p: &Problema, nombre: &str) -> Titulo {
    let que = if p.a_todos {
        format!("{nombre} no se está cuidando")
    } else {
        format!("Quedó algo sin ordenar en {nombre}")
    };
    titulo(que, p.texto.as_str())
}

/// `mañana a las 20:44` o, si falta muy poco, `en unos minutos`.
fn cuando(t: &Turno, ahora: NaiveDateTime) -> String {
    // Se revisa cada un minuto, como mucho: que a la hora que se dice ya esté.
    let minuto = t.primero.saturating_add(59).div_euclid(60) * 60;
    let f = DateTime::from_timestamp(minuto, 0).map(|f| f.with_timezone(&Local).naive_local());
    match f.filter(|f| *f - ahora > TimeDelta::minutes(5)) {
        Some(f) => momento_que_viene(f, ahora),
        None => "en unos minutos".into(),
    }
}

/// Los archivos sueltos de una carpeta que se ordena sola, y cuándo se van a guardar.
fn que_queda(s: &Situacion, marcha: Marcha, ahora: NaiveDateTime) -> String {
    let (n, otros) = (s.sueltos, s.devueltos);
    let hay = |n| format!("Hay {} {}", archivos(n), segun(n, "suelto", "sueltos"));
    let porque = segun(
        otros,
        "no se va a mover, porque lo devolviste vos.",
        "no se van a mover, porque los devolviste vos.",
    );
    if n == 0 {
        return match otros {
            0 => "No hay archivos para ordenar.".into(),
            _ => format!("{} que {porque}", hay(otros)),
        };
    }
    let mut texto = format!("{}.", hay(n));
    match (marcha, &s.turno) {
        (Marcha::Andando, Some(t)) if t.pregunta => {
            texto += &format!(
                " Son muchos: {} te voy a preguntar antes de moverlos. Si no querés esperar, \
                 ordenalos ahora.",
                cuando(t, ahora)
            );
        }
        (Marcha::Andando, Some(t)) => {
            let quienes = match t.cuantos {
                _ if n == 1 => "Se ordena".to_string(),
                c if c >= n => "Se ordenan".into(),
                0 | 1 => "El primero se ordena".into(),
                c => format!("Los primeros {} se ordenan", miles(c)),
            };
            texto += &format!(" {quienes} {}.", cuando(t, ahora));
        }
        (Marcha::EnPausa, _) => {
            texto += " Mientras esté en pausa ";
            texto += segun(n, "se queda ahí.", "se quedan ahí.");
        }
        _ => {}
    }
    match otros {
        0 => {}
        1 => texto += &format!(" Otro {porque}"),
        _ => texto += &format!(" Otros {} {porque}", miles(otros)),
    }
    texto
}

/// Cómo está una carpeta que se cuida sola: lo que hizo y, en otro renglón, lo que hay ahora.
/// Vacío si ya se cuenta de otra forma.
pub fn situacion(
    v: &Vigilada,
    s: Option<&Situacion>,
    marcha: Marcha,
    ahora: NaiveDateTime,
) -> String {
    let Some(s) = s.filter(|_| v.activa) else {
        return String::new();
    };
    if !s.disponible {
        return "Ahora no se puede abrir. Sigue cuando vuelva a estar.".into();
    }
    let sin_cuidar = s.problema.as_ref().is_some_and(|p| p.a_todos);
    if v.cuidado == Cuidado::Avisar {
        return match (s.sueltos, s.devueltos) {
            _ if sin_cuidar => String::new(),
            (0, 0) => "No hay archivos sueltos.".into(),
            (0, 1) => "Hay 1 archivo suelto. Por ese no te aviso, porque lo devolviste vos.".into(),
            (0, n) => format!(
                "Hay {} sueltos. Por esos no te aviso, porque los devolviste vos.",
                archivos(n)
            ),
            (n, _) => format!("Hay {} {}.", archivos(n), segun(n, "suelto", "sueltos")),
        };
    }
    let mut frases = Vec::new();
    if s.guardados_en_la_semana > 0 {
        frases.push(format!(
            "Ordenó {} esta semana.",
            archivos(s.guardados_en_la_semana)
        ));
    }
    if let Some(u) = s.ultima_vez.as_deref().and_then(leer_momento) {
        frases.push(format!("La última vez, {}.", momento(u, ahora)));
    }
    if frases.is_empty() {
        frases.push("Todavía no ordenó nada.".into());
    }
    let mut texto = frases.join(" ");
    // Si hay que decidir algo o no se puede, lo que falta va en un aviso.
    if s.en_espera.is_none() && !sin_cuidar {
        texto.push('\n');
        texto.push_str(&que_queda(s, marcha, ahora));
    }
    texto
}

/// Qué hace «Arrancar al iniciar Windows» y qué pasa si se apaga. `cuales`: las carpetas que se
/// cuidan; `None` si ahora no se sabe.
pub fn al_iniciar(si: bool, deshabilitado: bool, cuales: Option<&[String]>) -> String {
    let solo = "Solo arranca si hay alguna carpeta en automático.";
    let Some(cuales) = cuales else {
        return solo.into();
    };
    let ellas = match cuales.len() {
        0 => return format!("{solo} Ahora no hay ninguna."),
        1..=3 => enumerar(cuales),
        n => format!("las {} carpetas en automático", miles(n)),
    };
    let no_se_cuidan = segun(cuales.len(), "no se cuida", "no se cuidan");
    if deshabilitado {
        return format!(
            "Está deshabilitado en el Administrador de tareas, en «Aplicaciones de arranque». \
             Habilitalo ahí: si no, cuando prendas la computadora {no_se_cuidan} {ellas} hasta \
             que abras Organizador."
        );
    }
    if si {
        return format!(
            "Así {} {ellas} desde que prendés la computadora, con un ícono al lado del reloj. Si \
             apagás esto, la próxima vez {no_se_cuidan} hasta que abras Organizador.",
            segun(cuales.len(), "se cuida", "se cuidan")
        );
    }
    format!(
        "La próxima vez que prendas la computadora {no_se_cuidan} {ellas} hasta que abras \
         Organizador."
    )
}

/// Si la lista de carpetas se dañó, qué hay que hacer. Mejor que verla vacía sin saber por qué.
pub fn lista_danada(a: &Automatico) -> Option<Titulo> {
    a.danada.as_ref().map(|aparte| {
        titulo(
            "Hay que volver a elegir las carpetas en automático.",
            format!(
                "La lista estaba dañada: hasta que elijas otra vez no se cuida ninguna. La anterior \
                 quedó guardada en {}.",
                aparte.display()
            ),
        )
    })
}

/// Hay una lista de carpetas, pero ahora no se puede leer.
pub fn lista_sin_leer(a: &Automatico) -> Option<Titulo> {
    a.sin_leer.as_ref().map(|e| {
        titulo(
            "Ahora no se puede leer qué carpetas están en automático.",
            format!(
                "La lista sigue guardada, y en un rato se vuelve a probar. Puede que otro \
                 programa la esté usando ({e})."
            ),
        )
    })
}

// ------------------------------------------------------------------ copias

/// Por qué se queda una de las copias de un grupo. `ya_dice`: al lado ya se lee «Se queda».
pub fn se_queda(r: &Resultado, grupo: usize, ya_dice: bool) -> String {
    if !r.apartar[grupo] {
        return "Se queda".into();
    }
    let por_que = match r.hallazgos.grupos[grupo].ventaja {
        _ if r.se_queda[grupo] != 0 => "la elegiste vos",
        Ventaja::NoSeMueve => "pediste que no se mueva",
        Ventaja::CarpetaPropia => "está en una carpeta tuya",
        Ventaja::FueraDePaso => "no está en Descargas ni en el Escritorio",
        Ventaja::Guardado => "ya está en su carpeta",
        Ventaja::Original => "no tiene nombre de copia",
        Ventaja::MasViejo => "es la más antigua",
        Ventaja::Ninguna => "da igual cuál, son idénticas",
    };
    if ya_dice {
        mayuscula(por_que)
    } else {
        format!("Se queda: {por_que}")
    }
}

/// Lo que encabeza la pantalla de copias.
pub fn copias(c: &Copias) -> Titulo {
    match &c.etapa {
        Etapa::Elegir => titulo(
            "¿Hay archivos repetidos?",
            "Busca los que son idénticos por dentro, aunque tengan otro nombre. No se borra \
             ninguno.",
        ),
        Etapa::Buscando { .. } => {
            let a = c.avance().unwrap_or_default();
            let bajada = match a.total {
                0 => format!("{} hasta ahora.", archivos(a.vistos)),
                t => format!("{} de {} comparados.", tamano(a.leidos), tamano(t)),
            };
            titulo("Buscando copias", bajada)
        }
        Etapa::Lista(r) if r.hallazgos.grupos.is_empty() => titulo(
            "No hay archivos repetidos",
            format!("Se {}.", comparados(r.hallazgos.revisados)),
        ),
        Etapa::Lista(r) => {
            let n: usize = r.hallazgos.grupos.iter().map(|g| g.copias.len() - 1).sum();
            titulo(
                format!("Hay {} de más", plural(n, "copia", "copias")),
                "Son idénticas por dentro. Marqué la que conviene dejar; si preferís otra, elegila.",
            )
        }
        Etapa::Hecho(h) if h.total() == 0 => titulo(
            "No se pudo apartar nada",
            h.error
                .clone()
                .or_else(|| ya_no_estaban(h))
                .unwrap_or_default(),
        ),
        Etapa::Hecho(h) => {
            let mut frases = vec![match c.ocupan() {
                (_, 0) => "Están en «Copias para revisar».".to_string(),
                (n, bytes) => format!(
                    "{} en «Copias para revisar» y todavía {} {}.",
                    segun(n, "Está", "Están"),
                    segun(n, "ocupa", "ocupan"),
                    tamano(bytes)
                ),
            }];
            frases.extend(ya_no_estaban(h));
            titulo(
                format!(
                    "{} en su propia carpeta",
                    plural(h.total(), "copia", "copias")
                ),
                frases.join(" "),
            )
        }
        Etapa::Problema(e) => titulo("No se pudo buscar", e.clone()),
    }
}

fn comparados(n: usize) -> String {
    format!("{} {}", segun(n, "comparó", "compararon"), archivos(n))
}

/// Las que ya se apartaron y siguen ocupando lugar.
pub fn apartadas(c: &Copias) -> Option<String> {
    let (n, bytes) = c.ocupan();
    (n > 0).then(|| {
        format!(
            "Tenés {} que todavía {} {}.",
            plural(n, "copia apartada", "copias apartadas"),
            segun(n, "ocupa", "ocupan"),
            tamano(bytes)
        )
    })
}

/// Cómo terminó de mandarlas a la Papelera: una frase y lo que haya que saber.
pub fn envio(e: &Envio) -> (String, Vec<String>) {
    let titulo = match e.enviadas {
        0 => "No se mandó ninguna copia a la Papelera".to_string(),
        n => format!("{} en la Papelera", plural(n, "copia", "copias")),
    };
    let mut detalles = Vec::new();
    if e.enviadas > 0 {
        detalles.push(format!("Cuando la vacíes se liberan {}.", tamano(e.bytes)));
    }
    let cuantas = |p: &dyn Fn(&Porque) -> bool| e.quedaron.iter().filter(|(_, x)| p(x)).count();
    let mut contar = |n: usize, uno: &str, varias: &str| {
        if n > 0 {
            detalles.push(format!("{} {}", miles(n), segun(n, uno, varias)));
        }
    };
    contar(
        e.borradas,
        "no entraba en la Papelera y se borró, como le contestaste a Windows.",
        "no entraban en la Papelera y se borraron, como le contestaste a Windows.",
    );
    contar(
        cuantas(&|p| *p == Porque::EsLaUnica),
        "se quedó: no encontré la otra igual, así que puede ser la única.",
        "se quedaron: no encontré la otra igual, así que pueden ser las únicas.",
    );
    contar(
        cuantas(&|p| *p == Porque::Cambio),
        "no se mandó: ya no está ahí, o cambió después de apartarla.",
        "no se mandaron: ya no están ahí, o cambiaron después de apartarlas.",
    );
    contar(
        cuantas(&|p| *p == Porque::SinPapelera),
        "se quedó: ahí no hay Papelera, o no entra. Si no la necesitás, borrala vos.",
        "se quedaron: ahí no hay Papelera, o no entran. Si no las necesitás, borralas vos.",
    );
    let mut clases: Vec<_> = e
        .quedaron
        .iter()
        .filter_map(|(_, p)| match p {
            Porque::NoSePudo(c) => Some(*c),
            _ => None,
        })
        .collect();
    clases.sort();
    for grupo in clases.chunk_by(|a, b| a == b) {
        detalles.push(format!("{}.", grupo[0].contar(grupo.len())));
    }
    (titulo, detalles)
}

/// Lo que no se pudo comparar, si hay algo.
pub fn copias_sin_mirar(r: &Resultado) -> Option<String> {
    let h = &r.hallazgos;
    let mut v = Vec::new();
    if h.en_la_nube > 0 {
        v.push(format!(
            "{} {} solo en la nube: no se {} para no gastar tu conexión.",
            archivos(h.en_la_nube),
            segun(h.en_la_nube, "está", "están"),
            segun(h.en_la_nube, "bajó", "bajaron")
        ));
    }
    let n = h.sin_leer.len();
    if n > 0 {
        v.push(format!(
            "{} no se {} leer.",
            archivos(n),
            segun(n, "pudo", "pudieron")
        ));
    }
    (!v.is_empty()).then(|| v.join(" "))
}

/// Lo que dice el botón de apartar.
pub fn boton_apartar(r: &Resultado) -> String {
    match r.cuenta() {
        (0, _) => "Apartar copias".into(),
        (n, bytes) => format!(
            "Apartar {} ({})",
            plural(n, "copia", "copias"),
            tamano(bytes)
        ),
    }
}

// ------------------------------------------------------------------ reglas

/// Una regla, en dos partes: a cuáles se aplica y qué se hace.
pub fn regla(r: &Regla) -> (String, String) {
    let cuales = match (&r.extension, &r.contiene) {
        (Some(e), None) => format!("Los {e}"),
        (Some(e), Some(c)) => format!("Los {e} con «{c}» en el nombre"),
        (None, c) => format!(
            "Los que tienen «{}» en el nombre",
            c.as_deref().unwrap_or_default()
        ),
    };
    (cuales, que_hace(&r.accion))
}

/// Dónde queda la carpeta que se está escribiendo para un archivo de `en`.
pub fn carpeta_escrita(carpeta: &str, en: &str) -> String {
    match reglas::carpeta_escrita(carpeta).as_str() {
        "" => format!("Si no existe, se crea dentro de {en}."),
        c => format!("Queda en {en} › {}.", en_camino(c)),
    }
}

fn que_hace(a: &Accion) -> String {
    match a {
        Accion::Carpeta(c) => format!("van a {}", en_camino(c)),
        Accion::NoMover => "no se mueven".into(),
    }
}

/// `Casa/Recibos` como se muestra: `Casa › Recibos`.
fn en_camino(carpeta: &str) -> String {
    carpeta.replace('/', " › ")
}

/// Mientras se escribe una regla, qué archivos entran o qué falta para saberlo. `otra`: la que
/// ya había para esos mismos.
pub fn regla_cuales(r: &Regla, otra: Option<&Regla>) -> String {
    let mut t = match (&r.extension, &r.contiene) {
        (None, None) => {
            return "Falta decir cuáles: completá uno de los dos, o los dos.".into();
        }
        (Some(e), None) => format!("Entran los que terminen en {e}."),
        (None, Some(c)) => format!("Entran los que tengan «{c}» en el nombre."),
        (Some(e), Some(c)) => {
            format!("Entran los que terminen en {e} y además tengan «{c}» en el nombre.")
        }
    };
    if let Some(otra) = otra {
        t.push_str(&format!(
            " Ya tenés una regla para esos ({}): esta la reemplaza.",
            que_hace(&otra.accion)
        ));
    }
    t
}

/// Dónde va a quedar la carpeta de una regla, o qué falta para saberlo. `en`: una carpeta de la
/// persona, para el ejemplo. `conocida`: es una de las que ya se usan.
pub fn regla_donde(a: &Accion, en: &str, conocida: bool) -> String {
    match a {
        Accion::NoMover => "Se quedan donde están en todas las carpetas que ordenes.".into(),
        Accion::Carpeta(c) if c.is_empty() => {
            "Falta el nombre. Poné el que quieras: si la carpeta no existe, se crea.".into()
        }
        Accion::Carpeta(c) => format!(
            "{} dentro de la carpeta que ordenes. Por ejemplo, {en} › {}.",
            if conocida { "Está" } else { "Se crea" },
            en_camino(c)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ajustes::Preferencias;
    use crate::modelo::hecho::Problemas;
    use crate::vista::Vista;
    use organizador_core::categorias::categoria_de;
    use organizador_core::nucleo::{Ensayo, Huella, Modo, Omitido, Plan, Razon};
    use organizador_core::textos::ClaseFallo;
    use std::sync::Arc;

    #[test]
    fn por_que_se_queda_cada_uno() {
        let dice = |n: &str, m, x: &[&str]| {
            let x: Vec<String> = x.iter().map(|x| x.to_string()).collect();
            (no_se_mueve(n, m, &x), volver_a_mover(n, &x))
        };
        let e = Motivo::Excluido;
        assert_eq!(
            dice("Contrato.pdf", e, &["contrato.PDF"]),
            (
                "Se queda: pediste no moverlo nunca".into(),
                "Moverlo".into()
            )
        );
        assert_eq!(
            dice("ubuntu.iso", e, &["*.iso"]),
            (
                "Se queda: pediste no mover nunca los *.iso".into(),
                "Mover los *.iso".into()
            )
        );
        assert_eq!(
            dice("ubuntu.iso", e, &["ubuntu.iso", "*.iso", "ubuntu*"]).1,
            "Mover los *.iso y ubuntu*"
        );
        assert_eq!(
            dice("firma.png", e, &[]).0,
            "Se queda: va junto con otro que pediste no mover"
        );
        assert_eq!(
            dice("Juego.lnk", Motivo::AccesoDirecto, &[]).0,
            "Se queda: es un acceso directo"
        );
    }

    #[test]
    fn lo_que_paso_con_la_papelera() {
        let quedaron = |porque: &[Porque], veces: usize| -> Vec<_> {
            porque
                .iter()
                .flat_map(|p| std::iter::repeat_n((std::path::PathBuf::new(), p.clone()), veces))
                .collect()
        };
        let todos = [
            Porque::Cambio,
            Porque::EsLaUnica,
            Porque::SinPapelera,
            Porque::NoSePudo(ClaseFallo::Abierto),
        ];
        let (titulo, detalles) = envio(&Envio {
            enviadas: 1,
            bytes: 5_000_000,
            borradas: 1,
            quedaron: quedaron(&todos, 1),
        });
        assert_eq!(titulo, "1 copia en la Papelera");
        assert_eq!(
            detalles,
            [
                "Cuando la vacíes se liberan 4,8 MB.",
                "1 no entraba en la Papelera y se borró, como le contestaste a Windows.",
                "1 se quedó: no encontré la otra igual, así que puede ser la única.",
                "1 no se mandó: ya no está ahí, o cambió después de apartarla.",
                "1 se quedó: ahí no hay Papelera, o no entra. Si no la necesitás, borrala vos.",
                "1 está abierto en otro programa.",
            ]
        );
        let (titulo, detalles) = envio(&Envio {
            enviadas: 0,
            bytes: 0,
            borradas: 3,
            quedaron: quedaron(&todos, 3),
        });
        assert_eq!(titulo, "No se mandó ninguna copia a la Papelera");
        assert_eq!(detalles.len(), todos.len() + 1);
        for d in &detalles {
            assert!(d.starts_with("3 "), "{d}");
            revisar(d);
        }
    }

    /// Todo lo que se arma con números tiene que leerse bien y no dejar huecos.
    fn revisar(t: &str) {
        assert!(!t.contains("  "), "dos espacios: {t}");
        assert!(!t.contains(" ."), "{t}");
        assert!(!t.contains("{") && !t.contains("}"), "{t}");
        for mal in [
            "1 archivos",
            "1 carpetas",
            "1 copias",
            " 1 quedaron",
            "Quedaron 1 ",
        ] {
            assert!(!t.contains(mal), "«{mal}» en: {t}");
        }
    }

    fn plan(n: usize, carpetas: usize) -> Plan {
        let mut p = Plan::nuevo("/d".into(), Modo::Tipo, false);
        for i in 0..n + carpetas {
            let nombre = if i < n {
                format!("{i}.{}", ["jpg", "pdf", "mp3"][i % 3])
            } else {
                format!("c{i}")
            };
            let (carpeta, es_carpeta) = if i < n {
                (categoria_de(&nombre), false)
            } else {
                ("Carpetas", true)
            };
            p.movimientos.push(Movimiento {
                origen: format!("/d/{nombre}").into(),
                destino: format!("/d/{carpeta}/{nombre}").into(),
                categoria: carpeta.into(),
                huella: Huella {
                    tamano: 1024,
                    mtime_ms: 0,
                },
                razon: Razon::Extension,
                fecha: None,
                grupo: None,
                es_carpeta,
            });
        }
        p
    }

    fn pestana(p: Plan) -> Pestana {
        let mut x = Pestana::nueva(
            1,
            "/d".into(),
            "Descargas".into(),
            Preferencias::nuevas("/d".into()),
        );
        x.poner_vista(Arc::new(Vista::nueva(p)), Instant::now());
        x
    }

    fn titulos(p: &Pestana) -> (String, String) {
        let t = carpeta(p);
        revisar(&t.titulo);
        revisar(&t.bajada);
        revisar(&boton_ordenar(p));
        (t.titulo, t.bajada)
    }

    #[test]
    fn cuantos_hay_y_donde_quedarian() {
        let t = |n, c| titulos(&pestana(plan(n, c)));
        assert_eq!(
            t(1210, 0),
            (
                "1.210 archivos sueltos".into(),
                "Quedarían ordenados en 3 carpetas dentro de Descargas.".into()
            )
        );
        assert_eq!(
            t(1, 0),
            (
                "1 archivo suelto".into(),
                "Quedaría ordenado en la carpeta Imágenes, dentro de Descargas.".into()
            )
        );
        assert_eq!(
            t(0, 1),
            (
                "1 carpeta suelta".into(),
                "Quedaría ordenada en la carpeta Carpetas, dentro de Descargas.".into()
            )
        );
        assert_eq!(
            t(2, 5).0,
            "5 carpetas y 2 archivos sueltos",
            "el adjetivo concuerda con el último"
        );
        let p = pestana(plan(3, 1));
        assert_eq!(boton_ordenar(&p), "Ordenar 3 archivos y 1 carpeta");
        assert_eq!(pie(&p), TRANQUILO);
    }

    #[test]
    fn lo_que_cambia_segun_lo_elegido() {
        let mut p = pestana(plan(3, 0));
        p.ver = Ver::Ahora;
        assert_eq!(titulos(&p).1, "Así está Descargas ahora.");
        p.ver = Ver::Ordenada;
        for g in 0..3 {
            p.incluir_grupo(g, false);
        }
        assert_eq!(titulos(&p).1, "No hay nada elegido para ordenar.");
        assert_eq!(boton_ordenar(&p), "Ordenar");

        let mut con = plan(4, 0);
        con.recursivo = true;
        con.limpiar = true;
        con.se_vacian = vec!["/d/a".into()];
        let p = pestana(con.clone());
        assert_eq!(
            titulos(&p),
            (
                "4 archivos para ordenar".into(),
                "Quedarían ordenados en 3 carpetas dentro de Descargas. 1 carpeta queda vacía y \
                 se quita."
                    .into()
            )
        );
        assert_eq!(pie(&p), TRANQUILO_CON_VACIAS);
        con.se_vacian.push("/d/b".into());
        assert!(titulos(&pestana(con))
            .1
            .ends_with("2 carpetas quedan vacías y se quitan."));
    }

    /// Las fotos de Imágenes, por tipo: están sueltas y es ahí donde van.
    #[test]
    fn cuando_ya_es_la_carpeta_de_su_tipo() {
        let con = |n: usize, carpetas| {
            let mut p = plan(0, 0);
            p.carpetas_sueltas = carpetas;
            p.omitidos.extend((0..n).map(|i| Omitido {
                ruta: format!("/d/{i}.jpg").into(),
                motivo: Motivo::YaEsta("Imágenes"),
                es_carpeta: false,
            }));
            p.omitidos.push(Omitido {
                ruta: "/d/x.lnk".into(),
                motivo: Motivo::AccesoDirecto,
                es_carpeta: false,
            });
            let (titulo, bajada) = titulos(&pestana(p));
            format!("{titulo}: {bajada}")
        };
        assert_eq!(
            con(1, 0),
            "Descargas está en orden: 1 archivo ya está en la carpeta de su tipo."
        );
        assert_eq!(
            con(1200, 0),
            "Descargas está en orden: 1.200 archivos ya están en la carpeta de su tipo."
        );
        assert_eq!(
            con(12, 2),
            "Los archivos sueltos ya están ordenados: 12 archivos ya están en la carpeta de \
             su tipo. Quedan 2 carpetas tuyas sin tocar."
        );
        // Si además hay algo para mover, se cuenta solo eso.
        let mut p = plan(1, 0);
        p.omitidos.push(Omitido {
            ruta: "/d/carta.docx".into(),
            motivo: Motivo::YaEsta("Documentos"),
            es_carpeta: false,
        });
        assert_eq!(titulos(&pestana(p)).0, "1 archivo para ordenar");
    }

    #[test]
    fn que_fecha_se_uso() {
        let hoy = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let p = plan(1, 0);
        let mut m = p[0].clone();
        let mut de = |categoria: &str, fuente, anio, con| {
            m.categoria = categoria.into();
            let dia = NaiveDate::from_ymd_opt(anio, 4, 16).unwrap();
            let t = fecha_usada(&m, Fecha { dia, fuente }, con, hoy);
            revisar(&t);
            t
        };
        assert_eq!(
            de("Imágenes", Fuente::Camara, 2024, None),
            "sacada el 16 de abril de 2024"
        );
        assert_eq!(
            de("Videos", Fuente::Camara, 2024, None),
            "grabado el 16 de abril de 2024"
        );
        assert_eq!(
            de("Imágenes", Fuente::Nombre, 2024, None),
            "16 de abril de 2024 según su nombre"
        );
        assert_eq!(
            de("PDF", Fuente::Modificacion, 2026, None),
            "modificado el 16 de abril"
        );
        for fuente in [Fuente::Creacion, Fuente::Cambio] {
            assert_eq!(de("PDF", fuente, 2026, None), "llegó el 16 de abril");
        }
        // La de los subtítulos es la de la película.
        assert_eq!(
            de("Videos", Fuente::Camara, 2024, Some("Peli.mkv")),
            "del 16 de abril de 2024, como Peli.mkv"
        );
    }

    #[test]
    fn cuando_no_hay_nada_o_no_se_puede() {
        let mut vacio = plan(0, 0);
        assert_eq!(
            titulos(&pestana(vacio.clone())),
            (
                "Descargas está en orden".into(),
                "No hay archivos sueltos.".into()
            )
        );
        vacio.carpetas_sueltas = 1;
        assert_eq!(
            titulos(&pestana(vacio.clone())).1,
            "Queda 1 carpeta tuya sin tocar."
        );
        vacio.carpetas_sueltas = 5;
        assert_eq!(
            titulos(&pestana(vacio)),
            (
                "Los archivos sueltos ya están ordenados".into(),
                "Quedan 5 carpetas tuyas sin tocar.".into()
            )
        );
        let mut p = pestana(plan(1, 0));
        p.poner_problema(Estado::Rechazada("Es del sistema.".into()), Instant::now());
        assert_eq!(titulos(&p).0, "Descargas no se puede ordenar");
        p.poner_problema(Estado::NoDisponible, Instant::now());
        assert_eq!(titulos(&p).0, "No se puede abrir Descargas");
    }

    #[test]
    fn lo_que_paso() {
        let destino = |n: &str| Destino {
            nombre: n.into(),
            categoria: None,
            mezcla: vec![("PDF", 1)],
        };
        let mut h = Hecho {
            ids: vec!["x".into()],
            archivos: 1210,
            destinos: vec![destino("PDF"), destino("Imágenes")],
            quitadas: 1,
            ..Hecho::default()
        };
        let t = hecho(&h, "Descargas");
        assert_eq!(t.titulo, "Listo, 1.210 archivos ordenados");
        assert_eq!(
            t.bajada,
            "Quedaron en 2 carpetas dentro de Descargas. Se quitó 1 carpeta que quedó vacía."
        );
        h.quitadas = 3;
        h.corte = Some((Corte::Detenida, 1));
        assert_eq!(
            hecho(&h, "Descargas").bajada,
            "Quedaron en 2 carpetas dentro de Descargas. Quedó 1 archivo como estaba. Se \
             quitaron 3 carpetas que quedaron vacías."
        );
        h.corte = Some((Corte::Interrumpida, 7));
        assert!(hecho(&h, "Descargas")
            .bajada
            .contains("Quedaron 7 archivos sin mover"));
        let mut h = Hecho {
            ya_no_estaban: 1,
            ..h
        };
        h.corte = None;
        assert_eq!(
            hecho(&h, "Descargas").titulo,
            "Listo, 1.210 archivos ordenados"
        );
        assert!(hecho(&h, "Descargas")
            .bajada
            .contains(" 1 archivo ya no estaba cuando fui a moverlo. "));
        h.ya_no_estaban = 1200;
        assert!(hecho(&h, "Descargas")
            .bajada
            .contains(" 1.200 archivos ya no estaban cuando fui a moverlos. "));
        let mal = Hecho {
            error: Some("Está ocupado.".into()),
            ..Hecho::default()
        };
        assert_eq!(hecho(&mal, "Fotos").titulo, "No se pudo ordenar Fotos");
        let nada = Hecho {
            problemas: vec![Problemas {
                clase: ClaseFallo::Abierto,
                archivos: vec![("a".into(), String::new())],
            }],
            ..Hecho::default()
        };
        assert_eq!(hecho(&nada, "Fotos").titulo, "No se movió nada");
        assert_eq!(hecho(&nada, "Fotos").bajada, "");
    }

    #[test]
    fn antes_de_volver_atras() {
        let pregunta = |otras, e: Ensayo| Pregunta {
            carpetas: vec!["Descargas".into(), "Imágenes".into()],
            otras,
            ensayo: e,
            ..Pregunta::default()
        };
        let mut todos = String::new();
        for n in [1, 2, 1210] {
            let e = Ensayo {
                disponible: true,
                vuelven: n,
                carpetas: 0,
                ya_estaban: 0,
                no_estan: n,
                ocupados: n,
                cambiados: n,
            };
            let d = dialogo(&Dialogo::Deshacer(pregunta(0, e)), None);
            assert_eq!(
                d.titulo,
                "¿Deshacer lo que se ordenó en Descargas e Imágenes?"
            );
            todos.push_str(&d.parrafos.join("\n"));
            todos.push('\n');
            todos.push_str(d.otra.as_deref().unwrap());
            todos.push('\n');
            let otras = dialogo(&Dialogo::Deshacer(pregunta(n, Ensayo::default())), None);
            todos.push_str(&otras.parrafos.join("\n"));
            todos.push('\n');
        }
        for l in todos.lines() {
            revisar(l);
        }
        assert_eq!(
            todos.lines().take(6).collect::<Vec<_>>(),
            [
                "Vuelve 1 archivo a donde estaba.",
                "1 archivo cambió desde que se ordenó. Vuelve como está ahora.",
                "1 archivo ya no está donde había quedado: se movió, se borró o está en la \
                 Papelera. Ese no vuelve.",
                "1 archivo no puede volver con su nombre: en su lugar ya hay otro archivo.",
                "Deshacer y devolver ese con otro nombre",
                "También se deshace 1 cosa que se hizo después, porque movió algunos de los \
                 mismos archivos.",
            ]
        );
        assert!(todos.contains("Esos no vuelven."));
        assert!(
            todos.contains("También se deshacen 2 cosas que se hicieron después, porque movieron")
        );
        for d in [
            Dialogo::Cerrar,
            Dialogo::Olvidar("x".into()),
            Dialogo::OlvidarTodo,
        ] {
            let t = dialogo(&d, None);
            assert!(!t.titulo.is_empty() && !t.parrafos.is_empty());
            t.parrafos.iter().for_each(|p| revisar(p));
        }
    }

    #[test]
    fn el_historial_en_palabras() {
        let ahora = leer_momento("2026-12-25T12:00:00").unwrap();
        let mut r = Resumen {
            id: "x".into(),
            fecha: "2026-12-25T10:42:00".into(),
            raiz: "/d".into(),
            tipo: TipoOperacion::Orden,
            estado: EstadoDeOperacion::Aplicada,
            total: 1212,
            carpetas: 2,
            quedan: 1212,
            no_encontrados: 0,
            fallos: 0,
            corte: None,
            lote: None,
            categorias: Vec::new(),
        };
        let f = fila(&r, "Descargas", ahora);
        assert_eq!(f.cuando, "Hoy, 10:42");
        assert_eq!(f.que, "1.210 archivos y 2 carpetas de Descargas");
        assert!(f.nota.is_empty() && f.se_puede_deshacer);
        r.fallos = 1;
        assert_eq!(fila(&r, "x", ahora).nota, "1 quedó sin mover");
        r.fallos = 3;
        assert_eq!(fila(&r, "x", ahora).nota, "3 quedaron sin mover");
        r.corte = Some(Corte::Detenida);
        assert_eq!(fila(&r, "x", ahora).nota, "Detenido antes de terminar");
        r.estado = EstadoDeOperacion::DeshechaEnParte;
        r.quedan = 1;
        assert_eq!(fila(&r, "x", ahora).nota, "Volvieron 1.211, queda 1");
        r.quedan = 1_211;
        assert_eq!(fila(&r, "x", ahora).nota, "Volvió 1, quedan 1.211");
        r.no_encontrados = 1;
        assert_eq!(fila(&r, "x", ahora).nota, "Deshecho en parte: quedan 1.211");
        (r.estado, r.quedan) = (EstadoDeOperacion::Deshecha, 0);
        let f = fila(&r, "x", ahora);
        assert!(f.nota == "Deshecho" && !f.se_puede_deshacer);
        (r.tipo, r.total, r.carpetas) = (TipoOperacion::Copias, 1, 0);
        assert_eq!(fila(&r, "Fotos", ahora).que, "1 copia apartada de Fotos");
    }

    #[test]
    fn como_estan_las_que_se_cuidan_solas() {
        let ahora = leer_momento("2026-12-25T12:00:00").unwrap();
        let a_las = |t: &str| {
            let f = leer_momento(t).unwrap().and_local_timezone(Local);
            f.unwrap().timestamp()
        };
        let turno = |t: &str, cuantos, pregunta| {
            Some(Turno {
                primero: a_las(t),
                cuantos,
                pregunta,
            })
        };
        let mut v = Vigilada::nueva("/d");
        let mut s = Situacion {
            ruta: "/d".into(),
            disponible: true,
            ..Situacion::default()
        };
        let con = |v: &Vigilada, s: &Situacion, marcha| {
            let t = situacion(v, Some(s), marcha, ahora);
            t.lines().for_each(revisar);
            t
        };
        let t = |v: &Vigilada, s: &Situacion| con(v, s, Marcha::Andando);
        assert_eq!(
            t(&v, &s),
            "Todavía no ordenó nada.\nNo hay archivos para ordenar."
        );
        s.sueltos = 12;
        s.turno = turno("2026-12-26T20:43:10", 12, false);
        assert_eq!(
            t(&v, &s),
            "Todavía no ordenó nada.\nHay 12 archivos sueltos. Se ordenan mañana a las 20:44."
        );
        let segundo = |s: &Situacion| t(&v, s).lines().nth(1).unwrap_or_default().to_string();
        s.turno = turno("2026-12-28T20:44:00", 1, false);
        assert_eq!(
            segundo(&s),
            "Hay 12 archivos sueltos. El primero se ordena el lunes a las 20:44."
        );
        s.turno = turno("2027-01-01T01:30:00", 5, false);
        assert_eq!(
            segundo(&s),
            "Hay 12 archivos sueltos. Los primeros 5 se ordenan el 1 de enero a la 1:30."
        );
        // Lo que ya se tendría que haber guardado, o falta muy poco.
        for cuando in ["2026-12-20T08:00:00", "2026-12-25T12:04:00"] {
            s.turno = turno(cuando, 12, false);
            assert_eq!(
                segundo(&s),
                "Hay 12 archivos sueltos. Se ordenan en unos minutos."
            );
        }
        // Si nadie las está cuidando, no se promete nada.
        let sin = |m| con(&v, &s, m).lines().nth(1).unwrap().to_string();
        assert_eq!(sin(Marcha::Parada), "Hay 12 archivos sueltos.");
        assert_eq!(
            sin(Marcha::EnPausa),
            "Hay 12 archivos sueltos. Mientras esté en pausa se quedan ahí."
        );
        s.devueltos = 3;
        assert_eq!(
            segundo(&s),
            "Hay 12 archivos sueltos. Se ordenan en unos minutos. Otros 3 no se van a mover, \
             porque los devolviste vos."
        );
        (s.sueltos, s.turno) = (0, None);
        assert_eq!(
            segundo(&s),
            "Hay 3 archivos sueltos que no se van a mover, porque los devolviste vos."
        );
        s.guardados_en_la_semana = 14;
        s.ultima_vez = Some("2026-12-25T09:20:00".into());
        (s.sueltos, s.devueltos) = (1, 1);
        s.turno = turno("2026-12-25T21:00:00", 1, false);
        assert_eq!(
            t(&v, &s),
            "Ordenó 14 archivos esta semana. La última vez, hoy a las 9:20.\n\
             Hay 1 archivo suelto. Se ordena hoy a las 21:00. Otro no se va a mover, porque lo \
             devolviste vos."
        );
        v.cuidado = Cuidado::Avisar;
        (s.sueltos, s.turno) = (7, None);
        assert_eq!(t(&v, &s), "Hay 7 archivos sueltos.");
        s.sueltos = 0;
        assert_eq!(
            t(&v, &s),
            "Hay 1 archivo suelto. Por ese no te aviso, porque lo devolviste vos."
        );
        s.devueltos = 0;
        assert_eq!(t(&v, &s), "No hay archivos sueltos.");
        s.disponible = false;
        assert!(t(&v, &s).starts_with("Ahora no se puede abrir."));
        v.activa = false;
        assert_eq!(t(&v, &s), "");
    }

    #[test]
    fn cuando_son_muchos_o_no_se_puede() {
        let ahora = leer_momento("2026-12-25T12:00:00").unwrap();
        let manana = leer_momento("2026-12-26T20:44:00").unwrap();
        let v = Vigilada::nueva("/d");
        let mut s = Situacion {
            disponible: true,
            sueltos: 1434,
            turno: Some(Turno {
                primero: manana.and_local_timezone(Local).unwrap().timestamp(),
                cuantos: 1434,
                pregunta: true,
            }),
            ..Situacion::default()
        };
        let texto = |s: &Situacion, m| situacion(&v, Some(s), m, ahora);
        assert_eq!(
            texto(&s, Marcha::Andando),
            "Todavía no ordenó nada.\nHay 1.434 archivos sueltos. Son muchos: mañana a las 20:44 \
             te voy a preguntar antes de moverlos. Si no querés esperar, ordenalos ahora."
        );
        // Sin nadie que las cuide, nadie va a preguntar.
        assert!(texto(&s, Marcha::Parada).ends_with("Hay 1.434 archivos sueltos."));
        assert!(texto(&s, Marcha::EnPausa).ends_with("Mientras esté en pausa se quedan ahí."));

        (s.turno, s.en_espera) = (None, Some(1434));
        assert_eq!(texto(&s, Marcha::Andando), "Todavía no ordenó nada.");
        let t = en_espera(1434, "Descargas");
        revisar(&t.bajada);
        assert_eq!(t.titulo, "Hay 1.434 archivos para ordenar en Descargas");

        s.en_espera = None;
        s.problema = Some(Problema {
            texto: "Parece un programa.".into(),
            a_todos: true,
        });
        assert_eq!(texto(&s, Marcha::Andando), "Todavía no ordenó nada.");
        let t = problema(s.problema.as_ref().unwrap(), "Descargas");
        assert_eq!(t.titulo, "Descargas no se está cuidando");
        // Si les pasa a algunos, los demás se siguen contando.
        s.problema.as_mut().unwrap().a_todos = false;
        assert!(texto(&s, Marcha::Andando).contains("Hay 1.434 archivos sueltos."));
    }

    #[test]
    fn que_pasa_al_iniciar_windows() {
        let v = |n: usize| {
            ["Descargas", "Escritorio", "Fotos", "Música"].map(String::from)[..n].to_vec()
        };
        for n in 0..=4 {
            for (si, no) in [(true, false), (false, false), (false, true)] {
                revisar(&al_iniciar(si, no, Some(&v(n))));
            }
        }
        assert_eq!(
            al_iniciar(true, false, Some(&v(2))),
            "Así se cuidan Descargas y Escritorio desde que prendés la computadora, con un ícono \
             al lado del reloj. Si apagás esto, la próxima vez no se cuidan hasta que abras \
             Organizador."
        );
        assert_eq!(
            al_iniciar(false, false, Some(&v(1))),
            "La próxima vez que prendas la computadora no se cuida Descargas hasta que abras \
             Organizador."
        );
        assert!(
            al_iniciar(true, false, Some(&v(4))).contains("cuidan las 4 carpetas en automático")
        );
        let solo = "Solo arranca si hay alguna carpeta en automático.";
        assert_eq!(
            al_iniciar(true, false, Some(&[])),
            format!("{solo} Ahora no hay ninguna.")
        );
        assert_eq!(al_iniciar(true, false, None), solo);
    }

    #[test]
    fn reglas_en_palabras() {
        let r = |e: Option<&str>, c: Option<&str>, a| {
            let (x, y) = regla(&Regla {
                extension: e.map(Into::into),
                contiene: c.map(Into::into),
                accion: a,
            });
            format!("{x} {y}")
        };
        assert_eq!(
            r(Some(".xml"), None, Accion::Carpeta("Facturas".into())),
            "Los .xml van a Facturas"
        );
        assert_eq!(
            r(None, Some("recibo"), Accion::Carpeta("Casa/Recibos".into())),
            "Los que tienen «recibo» en el nombre van a Casa › Recibos"
        );
        assert_eq!(
            r(Some(".blend"), None, Accion::NoMover),
            "Los .blend no se mueven"
        );
        assert_eq!(
            r(Some(".pdf"), Some("factura"), Accion::NoMover),
            "Los .pdf con «factura» en el nombre no se mueven"
        );
    }

    #[test]
    fn una_regla_a_medio_escribir() {
        let r = |e: Option<&str>, c: Option<&str>, a| Regla {
            extension: e.map(Into::into),
            contiene: c.map(Into::into),
            accion: a,
        };
        let cuales = |e, c| regla_cuales(&r(e, c, Accion::NoMover), None);
        assert!(cuales(None, None).starts_with("Falta decir cuáles"));
        assert_eq!(
            cuales(Some(".xml"), None),
            "Entran los que terminen en .xml."
        );
        assert_eq!(
            cuales(None, Some("factura")),
            "Entran los que tengan «factura» en el nombre."
        );
        assert_eq!(
            cuales(Some(".pdf"), Some("factura")),
            "Entran los que terminen en .pdf y además tengan «factura» en el nombre."
        );
        let otra = r(Some(".xml"), None, Accion::Carpeta("Casa/Facturas".into()));
        assert_eq!(
            regla_cuales(&otra, Some(&otra)),
            "Entran los que terminen en .xml. Ya tenés una regla para esos (van a Casa › \
             Facturas): esta la reemplaza."
        );
        let donde =
            |c: &str, conocida| regla_donde(&Accion::Carpeta(c.into()), "Descargas", conocida);
        assert!(donde("", false).starts_with("Falta el nombre."));
        assert_eq!(
            carpeta_escrita("Casa/Recibos", "Descargas"),
            "Queda en Descargas › Casa › Recibos."
        );
        assert_eq!(
            donde("Mis facturas", false),
            "Se crea dentro de la carpeta que ordenes. Por ejemplo, Descargas › Mis facturas."
        );
        assert_eq!(
            donde("Documentos/Casa", true),
            "Está dentro de la carpeta que ordenes. Por ejemplo, Descargas › Documentos › Casa."
        );
    }

    #[test]
    fn cuanto_falta_en_palabras() {
        for (s, t) in [
            (10, "Falta menos de 1 minuto."),
            (65, "Falta cerca de 1 minuto."),
            (300, "Faltan unos 5 minutos."),
        ] {
            assert_eq!(falta(Duration::from_secs(s)), t);
        }
    }
}
