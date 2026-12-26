//! Un plan, listo para mostrar: una fila por carpeta de destino y sus archivos.
//!
//! Se arma una sola vez, en el hilo que analiza. El plan que se muestra es exactamente el
//! que después se aplica.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use organizador_core::categorias::{self, CARPETAS, OTROS};
use organizador_core::nucleo::{Modo, Movimiento, Plan, Razon};
use organizador_core::protegidos::Motivo;
use organizador_core::reglas::sin_tildes;

/// Cómo se nombra a lo que no se mueve.
pub const SE_QUEDAN: &str = "Se quedan donde están";

/// Una carpeta de destino.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grupo {
    /// Nombre de la carpeta (`Imágenes`, `2024`, `Facturas`).
    pub nombre: String,
    /// Si es una de las categorías del programa; si no, lleva ícono de carpeta.
    pub categoria: Option<&'static str>,
    /// Posiciones en el plan, en el orden en que se muestran.
    pub archivos: Vec<u32>,
    /// Bytes que suman.
    pub tamano: u64,
    /// Cuántos hay de cada categoría, de más a menos: en una carpeta por fecha se mezclan.
    pub mezcla: Vec<(&'static str, usize)>,
}

/// Un renglón de la lista de archivos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Renglon {
    /// Encabezado: la subcarpeta o, al buscar, la carpeta.
    Titulo(String, usize),
    /// Un archivo del plan.
    Archivo(u32),
    /// Al buscar, uno que se queda: su posición en `plan.omitidos`.
    Quieto(u32),
}

/// Lo que se queda en su lugar por el mismo motivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quietos {
    /// Por qué.
    pub motivo: Motivo,
    /// Rutas.
    pub rutas: Vec<PathBuf>,
    /// De esas, cuántas son carpetas.
    pub carpetas: usize,
}

/// Un plan listo para mostrar.
#[derive(Debug, Clone)]
pub struct Vista {
    /// El plan que se aplica al tocar «Ordenar».
    pub plan: Plan,
    /// Carpetas de destino, en el orden en que se muestran.
    pub grupos: Vec<Grupo>,
    /// Bytes de todo (las carpetas enteras no se cuentan).
    pub tamano: u64,
    /// Cuántas carpetas enteras hay entre lo que se mueve.
    pub carpetas: usize,
    /// Lo que no se mueve y conviene contar, por motivo.
    pub quietos: Vec<Quietos>,
    /// Nombre de cada archivo, en minúsculas y sin tildes.
    claves: Vec<String>,
    /// Lo mismo de los que se quedan, en orden alfabético y con su posición en `plan.omitidos`.
    claves_quietas: Vec<(u32, String)>,
    /// De cada archivo, su grupo.
    de_grupo: Vec<u32>,
    /// De los que van juntos, el que decide adónde.
    principales: HashMap<u32, u32>,
}

impl Vista {
    /// Prepara `plan` para mostrarlo.
    pub fn nueva(plan: Plan) -> Vista {
        let mut por_nombre: HashMap<String, usize> = HashMap::new();
        let mut grupos: Vec<Grupo> = Vec::new();
        let mut de_grupo = Vec::with_capacity(plan.len());
        let mut claves = Vec::with_capacity(plan.len());
        let mut principales = HashMap::new();
        for (i, m) in plan.iter().enumerate() {
            if let Some(juntos) = m.grupo.filter(|_| m.razon != Razon::Acompana) {
                principales.insert(juntos, i as u32);
            }
            let carpeta = plan.carpeta_de(m);
            let g = match por_nombre.get(carpeta) {
                Some(g) => *g,
                None => {
                    grupos.push(Grupo {
                        nombre: carpeta.to_string(),
                        categoria: categorias::por_nombre(carpeta).map(|c| c.nombre),
                        archivos: Vec::new(),
                        tamano: 0,
                        mezcla: Vec::new(),
                    });
                    por_nombre.insert(carpeta.to_string(), grupos.len() - 1);
                    grupos.len() - 1
                }
            };
            let categoria = categoria(m);
            let g_ = &mut grupos[g];
            g_.archivos.push(i as u32);
            g_.tamano += m.huella.tamano;
            match g_.mezcla.iter_mut().find(|(c, _)| *c == categoria) {
                Some((_, n)) => *n += 1,
                None => g_.mezcla.push((categoria, 1)),
            }
            de_grupo.push(g as u32);
            claves.push(sin_tildes(nombre(m)));
        }
        // Primero las que tienen más archivos; por fecha, primero lo más nuevo. Al final,
        // las carpetas enteras y lo que no se reconoció.
        let mut orden: Vec<usize> = (0..grupos.len()).collect();
        orden.sort_by_cached_key(|&g| {
            let x = &grupos[g];
            let es_fecha = plan.modo != Modo::Tipo && x.nombre.parse::<u16>().is_ok();
            (
                match x.nombre.as_str() {
                    OTROS => 2,
                    CARPETAS => 1,
                    _ => 0,
                },
                Reverse(es_fecha.then(|| x.nombre.clone())),
                Reverse(x.archivos.len()),
                x.nombre.clone(),
            )
        });
        let mut nuevo = vec![0u32; grupos.len()];
        for (n, g) in orden.iter().enumerate() {
            nuevo[*g] = n as u32;
        }
        for g in &mut de_grupo {
            *g = nuevo[*g as usize];
        }
        let mut sueltos: Vec<Option<Grupo>> = grupos.into_iter().map(Some).collect();
        let mut grupos: Vec<Grupo> = orden.iter().filter_map(|&g| sueltos[g].take()).collect();
        for g in &mut grupos {
            g.mezcla.sort_by_key(|(_, n)| Reverse(*n));
            g.archivos.sort_by_cached_key(|&i| {
                let sub = subcarpeta(&plan, i);
                // En las carpetas por fecha, lo más nuevo arriba.
                let por_fecha = sub.starts_with(|c: char| c.is_ascii_digit());
                let clave = como_se_cuenta(&claves[i as usize]);
                if por_fecha {
                    (Reverse(Some(sub)), String::new(), clave)
                } else {
                    (Reverse(None), sub, clave)
                }
            });
        }
        let mut quietos: Vec<Quietos> = Vec::new();
        for o in plan.omitidos.iter().filter(|o| !o.motivo.discreto()) {
            match quietos.iter_mut().find(|q| q.motivo == o.motivo) {
                Some(q) => {
                    q.rutas.push(o.ruta.clone());
                    q.carpetas += usize::from(o.es_carpeta);
                }
                None => quietos.push(Quietos {
                    motivo: o.motivo,
                    rutas: vec![o.ruta.clone()],
                    carpetas: usize::from(o.es_carpeta),
                }),
            }
        }
        quietos.sort_by_key(|q| Reverse(q.rutas.len()));
        let mut claves_quietas: Vec<(u32, String)> = (0..)
            .zip(&plan.omitidos)
            .filter(|(_, o)| !o.motivo.discreto())
            .map(|(i, o)| (i, sin_tildes(nombre_de(&o.ruta))))
            .collect();
        claves_quietas.sort_by_cached_key(|(_, clave)| como_se_cuenta(clave));
        Vista {
            tamano: plan.tamano(),
            carpetas: plan.carpetas(),
            plan,
            grupos,
            quietos,
            claves,
            claves_quietas,
            de_grupo,
            principales,
        }
    }

    /// Prepara `plan`, o devuelve `anterior` si dice lo mismo.
    pub fn renovar(plan: Plan, anterior: Option<Arc<Vista>>) -> Arc<Vista> {
        match anterior {
            Some(v) if v.plan == plan => v,
            _ => Arc::new(Vista::nueva(plan)),
        }
    }

    /// Cuántas cosas hay para mover, contando las carpetas enteras.
    pub fn len(&self) -> usize {
        self.plan.len()
    }

    /// Si no hay nada para mover.
    pub fn is_empty(&self) -> bool {
        self.plan.is_empty()
    }

    /// Cuántos no se mueven porque la carpeta ya es la de su tipo.
    pub fn ya_estan(&self) -> usize {
        let v = self.quietos.iter();
        v.filter(|q| matches!(q.motivo, Motivo::YaEsta(_)))
            .map(|q| q.rutas.len())
            .sum()
    }

    /// El archivo al que `m` acompaña: van a la misma carpeta, la que le toca a él.
    pub fn acompana_a(&self, m: &Movimiento) -> Option<&Movimiento> {
        let juntos = m.grupo.filter(|_| m.razon == Razon::Acompana)?;
        Some(self.movimiento(*self.principales.get(&juntos)?))
    }

    /// El movimiento número `i`.
    pub fn movimiento(&self, i: u32) -> &Movimiento {
        &self.plan[i as usize]
    }

    /// Carpeta de destino del archivo número `i`.
    pub fn grupo_de(&self, i: u32) -> usize {
        self.de_grupo[i as usize] as usize
    }

    /// Posición de la carpeta con ese nombre.
    pub fn posicion(&self, nombre: &str) -> Option<usize> {
        self.grupos.iter().position(|g| g.nombre == nombre)
    }

    /// Renglones de una carpeta, con un encabezado por subcarpeta si hay más de una.
    pub fn renglones_de(&self, grupo: usize) -> Vec<Renglon> {
        let Some(g) = self.grupos.get(grupo) else {
            return Vec::new();
        };
        self.con_titulos(&g.archivos, |i| subcarpeta(&self.plan, i))
    }

    /// Renglones de los archivos cuyo nombre tiene todas las palabras de `texto`, agrupados
    /// por carpeta de destino. Al final van los que se quedan: quien busca uno que no está en
    /// ninguna carpeta quiere saber qué pasó con él.
    pub fn buscar(&self, texto: &str) -> Vec<Renglon> {
        let t = sin_tildes(texto);
        let palabras: Vec<&str> = t.split_whitespace().collect();
        let coincide = |clave: &String| palabras.iter().all(|p| clave.contains(p));
        let hallados: Vec<u32> = self
            .grupos
            .iter()
            .flat_map(|g| g.archivos.iter().copied())
            .filter(|i| coincide(&self.claves[*i as usize]))
            .collect();
        let mut salida =
            self.con_titulos(&hallados, |i| self.grupos[self.grupo_de(i)].nombre.clone());
        let quietos = self.claves_quietas.iter().filter(|(_, c)| coincide(c));
        let quietos: Vec<Renglon> = quietos.map(|(i, _)| Renglon::Quieto(*i)).collect();
        if !quietos.is_empty() {
            salida.push(Renglon::Titulo(SE_QUEDAN.into(), quietos.len()));
            salida.extend(quietos);
        }
        salida
    }

    /// Todos, en orden alfabético y sin encabezados: así está la carpeta ahora.
    pub fn sueltos(&self) -> Vec<Renglon> {
        let mut v: Vec<u32> = (0..self.len() as u32).collect();
        v.sort_by_cached_key(|&i| como_se_cuenta(&self.claves[i as usize]));
        v.into_iter().map(Renglon::Archivo).collect()
    }

    fn con_titulos(&self, archivos: &[u32], titulo: impl Fn(u32) -> String) -> Vec<Renglon> {
        let mut salida = Vec::with_capacity(archivos.len() + 8);
        let mut actual: Option<(usize, String)> = None;
        let mut titulos = 0;
        for &i in archivos {
            let t = titulo(i);
            if actual.as_ref().is_none_or(|(_, a)| *a != t) {
                salida.push(Renglon::Titulo(t.clone(), 0));
                actual = Some((salida.len() - 1, t));
                titulos += 1;
            }
            if let Some(Renglon::Titulo(_, n)) =
                actual.as_ref().and_then(|(p, _)| salida.get_mut(*p))
            {
                *n += 1;
            }
            salida.push(Renglon::Archivo(i));
        }
        // Un solo encabezado (o uno vacío) no aporta nada.
        let sobra =
            titulos == 1 && matches!(salida.first(), Some(Renglon::Titulo(t, _)) if t.is_empty());
        if sobra {
            salida.remove(0);
        }
        salida
    }

    /// Los archivos que tienen que viajar con `i` (él incluido).
    pub fn juntos(&self, i: u32) -> Vec<u32> {
        match self.movimiento(i).grupo {
            None => vec![i],
            Some(g) => (0..self.len() as u32)
                .filter(|&j| self.movimiento(j).grupo == Some(g))
                .collect(),
        }
    }

    /// El plan sin los archivos que la persona sacó.
    pub fn plan_sin(&self, sacados: &HashSet<PathBuf>) -> Plan {
        if sacados.is_empty() {
            self.plan.clone()
        } else {
            self.plan.solo(|m| !sacados.contains(&m.origen))
        }
    }
}

/// Para ordenar nombres como los ordena una persona (y el Explorador): «foto 2» va antes que
/// «foto 10». Cada número queda precedido por cuántas cifras tiene.
fn como_se_cuenta(nombre: &str) -> String {
    /// Con más cifras que estas no es un número que alguien cuente.
    const CIFRAS: usize = 40;
    let mut salida = String::with_capacity(nombre.len() + 4);
    let mut resto = nombre;
    while let Some(desde) = resto.find(|c: char| c.is_ascii_digit()) {
        let (antes, numero) = resto.split_at(desde);
        let hasta = numero
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(numero.len());
        let (numero, despues) = numero.split_at(hasta);
        let valor = numero.trim_start_matches('0');
        salida.push_str(antes);
        salida.push(char::from(b'0' + valor.len().min(CIFRAS) as u8));
        salida.push_str(valor);
        resto = despues;
    }
    salida.push_str(resto);
    salida
}

/// Nombre actual del archivo.
pub fn nombre(m: &Movimiento) -> &str {
    nombre_de(&m.origen)
}

/// Última parte de una ruta.
pub fn nombre_de(p: &Path) -> &str {
    p.file_name().and_then(|n| n.to_str()).unwrap_or_default()
}

/// La categoría de un movimiento, como texto fijo ([`CARPETAS`] si es una carpeta entera).
pub fn categoria(m: &Movimiento) -> &'static str {
    if m.es_carpeta {
        CARPETAS
    } else {
        categorias::por_nombre(&m.categoria).map_or(OTROS, |c| c.nombre)
    }
}

/// Lo que hay entre la carpeta de destino y el archivo (`03-Marzo`, `Recibos`).
fn subcarpeta(plan: &Plan, i: u32) -> String {
    let Ok(rel) = plan[i as usize].destino.strip_prefix(&plan.raiz) else {
        return String::new();
    };
    let partes: Vec<_> = rel
        .components()
        .filter_map(|c| match c {
            Component::Normal(n) => n.to_str(),
            _ => None,
        })
        .collect();
    match partes.as_slice() {
        [_, medio @ .., _] => medio.join(" › "),
        _ => String::new(),
    }
}

/// En qué subcarpeta está el archivo ahora, si no está suelto en la raíz.
pub fn de_subcarpeta(plan: &Plan, m: &Movimiento) -> Option<String> {
    let rel = m.origen.parent()?.strip_prefix(&plan.raiz).ok()?;
    let partes: Vec<_> = rel.iter().filter_map(|c| c.to_str()).collect();
    (!partes.is_empty()).then(|| partes.join(" › "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use organizador_core::nucleo::Omitido;
    use organizador_core::nucleo::{Huella, Razon};

    fn plan(modo: Modo, archivos: &[(&str, &str)]) -> Plan {
        let raiz = PathBuf::from(if cfg!(windows) { "C:\\d" } else { "/d" });
        let mut p = Plan::nuevo(raiz.clone(), modo, false);
        for (origen, carpeta) in archivos {
            let origen = raiz.join(origen);
            let n = origen.file_name().unwrap().to_owned();
            p.movimientos.push(Movimiento {
                destino: raiz.join(carpeta).join(&n),
                categoria: categorias::categoria_de(n.to_str().unwrap()).to_string(),
                origen,
                huella: Huella {
                    tamano: 10,
                    mtime_ms: 0,
                },
                razon: Razon::Extension,
                fecha: None,
                grupo: None,
                es_carpeta: carpeta == &CARPETAS,
            });
        }
        p
    }

    #[test]
    fn los_numeros_se_ordenan_como_se_cuentan() {
        let en_orden = [
            "2024-01-05 factura",
            "10 cosas",
            "foto",
            "foto 0",
            "foto 2",
            "foto 2 (1)",
            "foto 2 (12)",
            "foto 010",
            "foto 11",
            "foto 100",
            "foto a",
            "v1.9",
            "v1.10",
            "v1.10.2",
        ];
        let mut v = en_orden;
        v.reverse();
        v.sort_by_key(|n| como_se_cuenta(n));
        // El número más chico va primero, tenga las cifras que tenga.
        assert_eq!(v[..2], ["10 cosas", "2024-01-05 factura"]);
        assert_eq!(v[2..], en_orden[2..]);
        let largo = "9".repeat(300);
        assert!(como_se_cuenta(&largo).ends_with(&largo));
        assert_eq!(como_se_cuenta("ñandú 7"), "ñandú 17");
    }

    fn nombres(v: &Vista, r: &[Renglon]) -> Vec<String> {
        r.iter()
            .map(|r| match r {
                Renglon::Titulo(t, n) => format!("[{t} {n}]"),
                Renglon::Archivo(i) => nombre(v.movimiento(*i)).to_string(),
                Renglon::Quieto(i) => {
                    let o = &v.plan.omitidos[*i as usize];
                    format!("{} ({:?})", nombre_de(&o.ruta), o.motivo)
                }
            })
            .collect()
    }

    /// En Imágenes, por tipo y año, las fotos van directo a su año.
    #[test]
    fn por_anio_en_la_carpeta_de_un_tipo() {
        let v = Vista::nueva(plan(
            Modo::TipoFecha,
            &[
                ("a.pdf", "PDF/2026"),
                ("b.pdf", "PDF/2025"),
                ("c.pdf", "PDF/2025"),
                ("d.jpg", "2024"),
                ("e.jpg", "2026"),
            ],
        ));
        let grupos: Vec<_> = v.grupos.iter().map(|g| g.nombre.as_str()).collect();
        assert_eq!(grupos, ["2026", "2024", "PDF"]);
    }

    #[test]
    fn a_quien_acompana_y_cuantos_ya_estan() {
        let mut p = plan(
            Modo::Fecha,
            &[
                ("a.srt", "2020/06-Junio"),
                ("a.mkv", "2020/06-Junio"),
                ("b.srt", "2024/06-Junio"),
            ],
        );
        for m in &mut p.movimientos[..2] {
            m.grupo = Some(7);
        }
        p.movimientos[0].razon = Razon::Acompana;
        for (n, motivo) in [
            ("a.jpg", Motivo::YaEsta("Imágenes")),
            ("b.jpg", Motivo::YaEsta("Imágenes")),
            ("c.jpg", Motivo::Regla),
        ] {
            let ruta = p.raiz.join(n);
            p.omitidos.push(Omitido {
                ruta,
                motivo,
                es_carpeta: false,
            });
        }
        let v = Vista::nueva(p);
        let de = |i| v.acompana_a(v.movimiento(i)).map(nombre);
        assert_eq!([de(0), de(1), de(2)], [Some("a.mkv"), None, None]);
        assert_eq!((v.ya_estan(), v.quietos.len()), (2, 2));
    }

    #[test]
    fn por_tipo() {
        let v = Vista::nueva(plan(
            Modo::Tipo,
            &[
                ("x.raro", "Otros"),
                ("y.raro", "Otros"),
                ("z.raro", "Otros"),
                ("b.pdf", "PDF"),
                ("Ábaco.jpg", "Imágenes"),
                ("c.png", "Imágenes"),
                ("a.xml", "Facturas"),
                ("Viaje", CARPETAS),
                ("Facu", CARPETAS),
            ],
        ));
        let filas: Vec<_> = v
            .grupos
            .iter()
            .map(|g| (g.nombre.as_str(), g.categoria, g.archivos.len()))
            .collect();
        // «Otros» va al final aunque sea la que más tiene.
        assert_eq!(
            filas,
            [
                ("Imágenes", Some("Imágenes"), 2),
                ("Facturas", None, 1),
                ("PDF", Some("PDF"), 1),
                (CARPETAS, None, 2),
                ("Otros", Some("Otros"), 3),
            ]
        );
        assert_eq!(v.grupos[3].mezcla, [(CARPETAS, 2)]);
        assert_eq!((v.len(), v.carpetas, v.grupos[4].tamano), (9, 2, 30));
        let r = v.renglones_de(0);
        assert_eq!(nombres(&v, &r), ["Ábaco.jpg", "c.png"]);
        for (n, g) in v.grupos.iter().enumerate() {
            assert!(g.archivos.iter().all(|i| v.grupo_de(*i) == n));
        }
        assert_eq!(
            nombres(&v, &v.sueltos()),
            [
                "a.xml",
                "Ábaco.jpg",
                "b.pdf",
                "c.png",
                "Facu",
                "Viaje",
                "x.raro",
                "y.raro",
                "z.raro"
            ]
        );
        assert!(v.renglones_de(99).is_empty());
    }

    #[test]
    fn por_fecha_lo_mas_nuevo_arriba() {
        let v = Vista::nueva(plan(
            Modo::Fecha,
            &[
                ("a.jpg", "2023/01-Enero"),
                ("b.jpg", "2023/01-Enero"),
                ("c.pdf", "2023/12-Diciembre"),
                ("d.jpg", "2025/02-Febrero"),
                ("e.xml", "Facturas"),
            ],
        ));
        let filas: Vec<_> = v.grupos.iter().map(|g| g.nombre.as_str()).collect();
        assert_eq!(filas, ["2025", "2023", "Facturas"]);
        assert_eq!(v.grupos[1].categoria, None);
        assert_eq!(v.grupos[1].mezcla, [("Imágenes", 2), ("PDF", 1)]);
        assert_eq!(
            nombres(&v, &v.renglones_de(1)),
            [
                "[12-Diciembre 1]",
                "c.pdf",
                "[01-Enero 2]",
                "a.jpg",
                "b.jpg"
            ]
        );
        assert_eq!(nombres(&v, &v.renglones_de(2)), ["e.xml"]);
    }

    #[test]
    fn buscar_como_escribe_la_gente() {
        let v = Vista::nueva(plan(
            Modo::Tipo,
            &[
                ("Presupuesto Baño.pdf", "PDF"),
                ("presupuesto_mudanza.xlsx", "Hojas de cálculo"),
                ("foto.jpg", "Imágenes"),
            ],
        ));
        assert_eq!(
            nombres(&v, &v.buscar("PRESUPUESTO")),
            [
                "[Hojas de cálculo 1]",
                "presupuesto_mudanza.xlsx",
                "[PDF 1]",
                "Presupuesto Baño.pdf"
            ]
        );
        assert_eq!(nombres(&v, &v.buscar("bano presu")).len(), 2);
        assert!(v.buscar("nada").is_empty());
    }

    #[test]
    fn sacar_archivos_y_lo_que_se_queda() {
        let mut p = plan(
            Modo::Tipo,
            &[
                ("peli.mkv", "Videos"),
                ("peli.srt", "Videos"),
                ("a.pdf", "PDF"),
            ],
        );
        p.movimientos[0].grupo = Some(1);
        p.movimientos[1].grupo = Some(1);
        for (n, motivo) in [
            ("desktop.ini", Motivo::DelSistema),
            ("x.crdownload", Motivo::DescargaSinTerminar),
            ("a.lnk", Motivo::AccesoDirecto),
            ("b.lnk", Motivo::AccesoDirecto),
        ] {
            p.omitidos.push(Omitido {
                ruta: p.raiz.join(n),
                motivo,
                es_carpeta: false,
            });
        }
        let v = Vista::nueva(p);
        assert_eq!(v.juntos(1), [0, 1]);
        assert_eq!(v.juntos(2), [2]);
        let sacados: HashSet<PathBuf> = v
            .juntos(0)
            .iter()
            .map(|i| v.movimiento(*i).origen.clone())
            .collect();
        assert_eq!(v.plan_sin(&sacados).len(), 1);
        assert_eq!(v.plan_sin(&HashSet::new()).len(), 3);
        let q: Vec<_> = v
            .quietos
            .iter()
            .map(|q| (q.motivo, q.rutas.len()))
            .collect();
        assert_eq!(
            q,
            [(Motivo::AccesoDirecto, 2), (Motivo::DescargaSinTerminar, 1)]
        );
    }

    #[test]
    fn de_donde_sale() {
        let p = plan(Modo::Tipo, &[("Viejo/2019/a.pdf", "PDF"), ("b.pdf", "PDF")]);
        assert_eq!(de_subcarpeta(&p, &p[0]).as_deref(), Some("Viejo › 2019"));
        assert_eq!(de_subcarpeta(&p, &p[1]), None);
    }
}
