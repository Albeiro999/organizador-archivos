//! Qué pasó al ordenar o al volver atrás, listo para contarlo.

use organizador_core::categorias::{self, categoria_de, CARPETAS, OTROS};
use organizador_core::controlador::{Aplicacion, Devolucion};
use organizador_core::historial::{Corte, Encontrado, Registro};
use organizador_core::nucleo::{Fallo, Movido};
use organizador_core::textos::{archivos_y_carpetas, miles, segun, ClaseFallo};

use crate::vista::{Quietos, Vista};

/// Lo que quedó en una carpeta de destino.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destino {
    /// Nombre de la carpeta.
    pub nombre: String,
    /// Si es una categoría del programa.
    pub categoria: Option<&'static str>,
    /// Cuántos de cada categoría, de más a menos.
    pub mezcla: Vec<(&'static str, usize)>,
}

impl Destino {
    /// Cuántos en total.
    pub fn cantidad(&self) -> usize {
        self.mezcla.iter().map(|(_, n)| n).sum()
    }
}

/// Archivos que no se pudieron mover por lo mismo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problemas {
    /// Qué pasó.
    pub clase: ClaseFallo,
    /// Cuáles: nombre y, si aporta algo, el detalle.
    pub archivos: Vec<(String, String)>,
}

/// Otra de las carpetas que se ordenaron a la vez.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Otra {
    /// Su pestaña.
    pub pestana: u64,
    /// Cómo se la muestra.
    pub nombre: String,
    /// Operaciones que hay que deshacer para volver atrás. Vacío si no se movió nada.
    pub ids: Vec<String>,
    /// Archivos movidos.
    pub archivos: usize,
    /// Carpetas enteras movidas.
    pub carpetas: usize,
    /// Si se la llegó a mirar: la persona puede haber detenido todo antes.
    pub llego: bool,
}

impl Otra {
    /// `h`: lo que pasó con ella. `None` si se detuvo antes, o si está adentro de otra que se
    /// ordenó primero y ya no le quedaba nada.
    pub fn nueva(pestana: u64, nombre: &str, h: Option<&Hecho>, detenido: bool) -> Otra {
        Otra {
            pestana,
            nombre: nombre.to_string(),
            ids: h.map(|h| h.ids.clone()).unwrap_or_default(),
            archivos: h.map_or(0, |h| h.archivos),
            carpetas: h.map_or(0, |h| h.carpetas),
            llego: h.is_some() || !detenido,
        }
    }
}

/// Resultado de ordenar una carpeta (o de apartar copias).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hecho {
    /// Operaciones que hay que deshacer para volver atrás.
    pub ids: Vec<String>,
    /// Archivos movidos.
    pub archivos: usize,
    /// Carpetas enteras movidas.
    pub carpetas: usize,
    /// Dónde quedaron.
    pub destinos: Vec<Destino>,
    /// Lo que no se pudo mover, por motivo.
    pub problemas: Vec<Problemas>,
    /// Los que la persona movió o borró antes de que les tocara. No es una falla.
    pub ya_no_estaban: usize,
    /// Los que la persona sacó de la lista antes de ordenar.
    pub sacados: usize,
    /// Si no se llegó al final, por qué, y cuántos faltaron.
    pub corte: Option<(Corte, usize)>,
    /// Carpetas que se quitaron porque quedaron vacías.
    pub quitadas: usize,
    /// Lo que se dejó en su lugar a propósito.
    pub quietos: Vec<Quietos>,
    /// Las demás carpetas que se ordenaron a la vez y siguen así.
    pub otras: Vec<Otra>,
    /// No se pudo ordenar nada, y por qué.
    pub error: Option<String>,
    /// Se ordenó, pero el historial no se pudo cerrar.
    pub error_historial: Option<String>,
}

impl Hecho {
    /// A partir de lo que devolvió el motor para una carpeta. `vista`: la que se aplicó.
    pub fn nuevo(registro: Option<&Registro>, vista: Option<&Vista>) -> Hecho {
        let mut h = Hecho {
            quietos: vista.map(|v| v.quietos.clone()).unwrap_or_default(),
            ..Hecho::default()
        };
        if let Some(r) = registro {
            h.sumar(r);
            // El mismo orden que tenía la vista previa.
            if let Some(v) = vista {
                h.destinos
                    .sort_by_key(|d| v.posicion(&d.nombre).unwrap_or(usize::MAX));
            }
        }
        h
    }

    /// A partir de varias carpetas a la vez.
    pub fn de_todo(a: &Aplicacion) -> Hecho {
        let mut h = Hecho::default();
        for r in &a.registros {
            h.sumar(r);
        }
        h.destinos.sort_by_key(|d| std::cmp::Reverse(d.cantidad()));
        if h.total() == 0 {
            h.error = a.errores.first().map(|(_, e)| e.to_string());
        }
        h
    }

    fn sumar(&mut self, r: &Registro) {
        self.ids.extend(r.id.clone());
        let raiz = r.raiz.as_deref().unwrap_or_default();
        for m in &r.movimientos {
            if m.carpeta {
                self.carpetas += 1;
            } else {
                self.archivos += 1;
            }
            let nombre = primera_carpeta(raiz, &m.destino);
            let categoria = categoria(m);
            let d = match self.destinos.iter().position(|d| d.nombre == nombre) {
                Some(i) => &mut self.destinos[i],
                None => {
                    self.destinos.push(Destino {
                        nombre: nombre.to_string(),
                        categoria: categorias::por_nombre(nombre).map(|c| c.nombre),
                        mezcla: Vec::new(),
                    });
                    let ultimo = self.destinos.len() - 1;
                    &mut self.destinos[ultimo]
                }
            };
            match d.mezcla.iter_mut().find(|(c, _)| *c == categoria) {
                Some((_, n)) => *n += 1,
                None => d.mezcla.push((categoria, 1)),
            }
        }
        for d in &mut self.destinos {
            d.mezcla.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        }
        self.ya_no_estaban += r.fallos.iter().filter(|f| f.ya_no_estaba()).count();
        agrupar(
            &mut self.problemas,
            r.fallos.iter().filter(|f| !f.ya_no_estaba()),
        );
        self.quitadas += r.carpetas_borradas.len();
        if let Some(c) = r.corte {
            let faltan =
                r.planificados - (r.movimientos.len() + r.fallos.len()).min(r.planificados);
            self.corte = Some((c, faltan));
        }
        if self.error_historial.is_none() {
            self.error_historial = r.error_historial.clone();
        }
    }

    /// Cuántas cosas se movieron.
    pub fn total(&self) -> usize {
        self.archivos + self.carpetas
    }

    /// Cuántas no se pudieron mover.
    pub fn fallidos(&self) -> usize {
        self.problemas.iter().map(|p| p.archivos.len()).sum()
    }

    /// Si salió todo bien: solo entonces se muestra en verde.
    pub fn completo(&self) -> bool {
        self.error.is_none() && self.corte.is_none() && self.problemas.is_empty()
    }

    /// Título de la pantalla.
    pub fn titulo(&self) -> String {
        let n = self.total();
        let cuantos = archivos_y_carpetas(self.archivos, self.carpetas);
        if n == 0 {
            return "No se movió nada".into();
        }
        let ordenados = match (self.archivos, self.carpetas) {
            (1, 0) => "ordenado",
            (0, 1) => "ordenada",
            (0, _) => "ordenadas",
            _ => "ordenados",
        };
        match self.corte {
            Some((Corte::Detenida, _)) => format!("Detenido, con {cuantos} {ordenados}"),
            Some((Corte::Interrumpida, _)) => format!("Se cortó, con {cuantos} {ordenados}"),
            None if self.problemas.is_empty() => format!("Listo, {cuantos} {ordenados}"),
            None => format!(
                "{} {cuantos} y {} {} sin mover",
                segun(n, "Se ordenó", "Se ordenaron"),
                miles(self.fallidos()),
                segun(self.fallidos(), "quedó", "quedaron")
            ),
        }
    }

    /// Todo lo que no se pudo mover, para copiarlo y pedir ayuda.
    pub fn lista_de_problemas(&self) -> String {
        let mut t = String::new();
        for p in &self.problemas {
            t.push_str(&p.clase.contar(p.archivos.len()));
            t.push('\n');
            for (n, detalle) in &p.archivos {
                t.push_str("  ");
                t.push_str(n);
                if !detalle.is_empty() {
                    t.push_str(": ");
                    t.push_str(detalle);
                }
                t.push('\n');
            }
        }
        t
    }
}

fn agrupar<'a>(problemas: &mut Vec<Problemas>, fallos: impl IntoIterator<Item = &'a Fallo>) {
    for f in fallos {
        let clase = f.clase.unwrap_or(ClaseFallo::Otro);
        let nombre = ultima_parte(&f.origen).to_string();
        // Si la explicación es la de siempre, el encabezado ya la dice.
        let detalle = if clase != ClaseFallo::Otro && f.error == clase.explicacion() {
            String::new()
        } else {
            f.error.clone()
        };
        match problemas.iter_mut().find(|p| p.clase == clase) {
            Some(p) => p.archivos.push((nombre, detalle)),
            None => problemas.push(Problemas {
                clase,
                archivos: vec![(nombre, detalle)],
            }),
        }
    }
    problemas.sort_by_key(|p| std::cmp::Reverse(p.archivos.len()));
}

fn categoria(m: &Movido) -> &'static str {
    if m.carpeta {
        return CARPETAS;
    }
    m.categoria
        .as_deref()
        .and_then(categorias::por_nombre)
        .map_or_else(|| categoria_de(ultima_parte(&m.destino)), |c| c.nombre)
}

fn ultima_parte(ruta: &str) -> &str {
    ruta.rsplit(['/', '\\']).next().unwrap_or(ruta)
}

/// `Imágenes` en `C:\Descargas\Imágenes\2024\a.jpg`.
fn primera_carpeta<'a>(raiz: &str, destino: &'a str) -> &'a str {
    let resto = destino
        .strip_prefix(raiz)
        .unwrap_or(destino)
        .trim_start_matches(['/', '\\']);
    match resto.split_once(['/', '\\']) {
        Some((carpeta, _)) => carpeta,
        None => OTROS,
    }
}

/// Lo que se cuenta después de volver atrás.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vuelta {
    /// Primera frase.
    pub titulo: String,
    /// Lo demás que haya que saber.
    pub detalles: Vec<String>,
    /// Si volvió todo.
    pub completa: bool,
    /// Los que tienen su lugar ocupado: se pueden devolver con otro nombre.
    pub ocupados: usize,
    /// Operaciones en las que quedó algo por devolver.
    pub pendientes: Vec<String>,
}

impl Vuelta {
    /// A partir de lo que devolvió el motor al deshacer `ids`.
    pub fn nueva(d: &Devolucion, ids: &[String]) -> Vuelta {
        let volvieron = d.restaurados + d.ya_estaban;
        let mut v = Vuelta {
            completa: d.completa() && d.no_encontrados.is_empty(),
            ..Vuelta::default()
        };
        v.titulo = if volvieron == 0 {
            "No volvió ningún archivo".into()
        } else {
            format!(
                "{} {} a donde {}",
                archivos_y_carpetas(volvieron.saturating_sub(d.carpetas), d.carpetas),
                segun(volvieron, "volvió", "volvieron"),
                segun(volvieron, "estaba", "estaban")
            )
        };
        let n = d.renombrados.len();
        if n > 0 {
            v.detalles.push(format!(
                "{} {} con otro nombre, porque su lugar estaba ocupado.",
                miles(n),
                segun(n, "volvió", "volvieron")
            ));
        }
        let n = d.no_encontrados.len();
        if n > 0 {
            v.detalles.push(format!(
                "{} ya no {} donde {} quedado: {}.",
                miles(n),
                segun(n, "estaba", "estaban"),
                segun(n, "había", "habían"),
                segun(
                    n,
                    "se movió, se borró o está en la Papelera",
                    "se movieron, se borraron o están en la Papelera"
                )
            ));
        }
        v.ocupados = d
            .saltados
            .len()
            .saturating_sub(d.no_encontrados.len())
            .min(d.pendientes);
        if v.ocupados > 0 {
            v.detalles.push(format!(
                "{} no {} volver: en su lugar hay {} con el mismo nombre.",
                miles(v.ocupados),
                segun(v.ocupados, "pudo", "pudieron"),
                segun(v.ocupados, "otro", "otros")
            ));
        }
        let mut problemas = Vec::new();
        agrupar(&mut problemas, &d.fallos);
        for p in &problemas {
            v.detalles
                .push(format!("{}.", p.clase.contar(p.archivos.len())));
            v.detalles.extend(p.clase.que_hacer().map(str::to_string));
        }
        if d.incompleta && problemas.is_empty() {
            v.detalles.push(format!(
                "{} {} por devolver. Podés seguir desde Historial.",
                segun(d.pendientes, "Falta", "Faltan"),
                miles(d.pendientes)
            ));
        }
        for (_, e) in &d.errores {
            v.detalles.push(e.to_string());
        }
        if let Some(e) = &d.error_historial {
            v.detalles.push(format!(
                "Los archivos volvieron, pero no se pudo anotar en el historial ({e})."
            ));
        }
        if d.pendientes > 0 {
            v.pendientes = ids.to_vec();
        }
        v
    }

    /// Si era un solo archivo y volvió, se cuenta por su nombre.
    pub fn nombrar(&mut self, a: &Encontrado, carpeta: &str) {
        if self.completa && self.detalles.is_empty() {
            let nombre = ultima_parte(&a.origen.to_string_lossy()).to_string();
            self.titulo = format!("{nombre} volvió a {carpeta}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use organizador_core::nucleo::Saltado;
    use organizador_core::Error;

    fn movido(destino: &str, carpeta: bool) -> Movido {
        Movido {
            origen: format!("C:\\D\\{}", ultima_parte(destino)),
            destino: format!("C:\\D\\{destino}"),
            carpeta,
            ..Movido::default()
        }
    }

    fn fallo(n: &str, clase: ClaseFallo) -> Fallo {
        Fallo {
            origen: format!("C:\\D\\{n}"),
            error: clase.explicacion().into(),
            clase: Some(clase),
            ..Fallo::default()
        }
    }

    #[test]
    fn cuenta_lo_que_quedo_en_cada_lugar() {
        let mut r = Registro {
            id: Some("x".into()),
            raiz: Some("C:\\D".into()),
            movimientos: vec![
                movido("PDF\\a.pdf", false),
                movido("Imágenes\\a.jpg", false),
                movido("Imágenes\\2024\\b.jpg", false),
                movido("Facturas\\f.xml", false),
                movido("Facturas\\g.pdf", false),
                movido("Facturas\\h.pdf", false),
                movido("Carpetas\\Viaje", true),
            ],
            ..Registro::default()
        };
        let h = Hecho::nuevo(Some(&r), None);
        assert_eq!((h.archivos, h.carpetas, h.total()), (6, 1, 7));
        assert_eq!(h.titulo(), "Listo, 6 archivos y 1 carpeta ordenados");
        assert!(h.completo());
        let d: Vec<_> = h
            .destinos
            .iter()
            .map(|d| (d.nombre.as_str(), d.categoria, d.cantidad()))
            .collect();
        assert_eq!(
            d,
            [
                ("PDF", Some("PDF"), 1),
                ("Imágenes", Some("Imágenes"), 2),
                ("Facturas", None, 3),
                ("Carpetas", None, 1),
            ]
        );
        assert_eq!(h.destinos[2].mezcla, [("PDF", 2), ("Documentos", 1)]);

        r.movimientos.truncate(1);
        r.fallos = vec![
            fallo("Informe.docx", ClaseFallo::Abierto),
            fallo("Tesis.docx", ClaseFallo::Abierto),
            Fallo {
                origen: "C:\\D\\raro".into(),
                error: "algo que no conocemos".into(),
                ..Fallo::default()
            },
        ];
        let h = Hecho::nuevo(Some(&r), None);
        assert!(!h.completo());
        assert_eq!(h.titulo(), "Se ordenó 1 archivo y 3 quedaron sin mover");
        assert_eq!(
            h.lista_de_problemas(),
            "2 están abiertos en otro programa\n  Informe.docx\n  Tesis.docx\n\
             1 no se pudo mover\n  raro: algo que no conocemos\n"
        );
        r.fallos.truncate(1);
        assert_eq!(
            Hecho::nuevo(Some(&r), None).titulo(),
            "Se ordenó 1 archivo y 1 quedó sin mover"
        );
        r.fallos.clear();
        r.corte = Some(Corte::Detenida);
        r.planificados = 10;
        let h = Hecho::nuevo(Some(&r), None);
        assert_eq!(h.corte, Some((Corte::Detenida, 9)));
        assert_eq!(h.titulo(), "Detenido, con 1 archivo ordenado");
        assert!(!h.completo());
        assert_eq!(Hecho::default().titulo(), "No se movió nada");
    }

    #[test]
    fn la_vuelta_en_palabras() {
        let ids = ["x".to_string()];
        let v = Vuelta::nueva(
            &Devolucion {
                restaurados: 1210,
                ..Devolucion::default()
            },
            &ids,
        );
        assert_eq!(v.titulo, "1.210 archivos volvieron a donde estaban");
        assert!(v.completa && v.detalles.is_empty() && v.pendientes.is_empty());

        let saltado = Saltado {
            origen: "a".into(),
            destino: "b".into(),
            motivo: "x".into(),
        };
        let v = Vuelta::nueva(
            &Devolucion {
                restaurados: 1,
                no_encontrados: vec![Movido::default()],
                saltados: vec![saltado.clone(), saltado],
                fallos: vec![fallo("a", ClaseFallo::Abierto)],
                pendientes: 2,
                ..Devolucion::default()
            },
            &ids,
        );
        assert_eq!(v.titulo, "1 archivo volvió a donde estaba");
        assert!(!v.completa);
        assert_eq!((v.ocupados, v.pendientes.len()), (1, 1));
        assert_eq!(
            v.detalles,
            [
                "1 ya no estaba donde había quedado: se movió, se borró o está en la Papelera.",
                "1 no pudo volver: en su lugar hay otro con el mismo nombre.",
                "1 está abierto en otro programa.",
                "Cerrá el programa que lo usa y volvé a intentar.",
            ]
        );
        let v = Vuelta::nueva(
            &Devolucion {
                pendientes: 3,
                errores: vec![("x".into(), Error::NoDisponible("E:\\Fotos".into()))],
                ..Devolucion::default()
            },
            &ids,
        );
        assert_eq!(v.titulo, "No volvió ningún archivo");
        assert!(v.detalles[0].contains("E:\\Fotos"));
        let v = Vuelta::nueva(
            &Devolucion {
                restaurados: 3,
                carpetas: 1,
                pendientes: 1,
                incompleta: true,
                ..Devolucion::default()
            },
            &ids,
        );
        assert_eq!(v.titulo, "2 archivos y 1 carpeta volvieron a donde estaban");
        assert_eq!(
            v.detalles,
            ["Falta 1 por devolver. Podés seguir desde Historial."]
        );
    }
}
