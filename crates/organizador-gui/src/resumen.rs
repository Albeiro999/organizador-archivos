//! Resumen, agrupación y filtrado de la vista previa (sin dependencias de ventanas).
//!
//! La estructura de grupos sale de [`controlador::construir_arbol`] (el mismo
//! árbol que usa la terminal); acá solo se le suman la categoría y el tamaño de
//! cada archivo y se calculan los totales.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use organizador_core::categorias::{categoria_de, nombres_de_categorias};
use organizador_core::controlador::{construir_arbol, TipoNodo};
use organizador_core::nucleo::Plan;
use organizador_core::unicode::casefold;

/// Un archivo de la vista previa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchivoVista {
    /// Ruta actual, relativa a la carpeta organizada.
    pub origen: String,
    /// Ruta final, relativa a la carpeta organizada.
    pub destino: String,
    /// Categoría (`Otros` si no se reconoce).
    pub categoria: String,
    /// Tamaño en bytes (0 si no se pudo leer).
    pub bytes: u64,
}

impl ArchivoVista {
    /// Solo el nombre del archivo (sin carpetas).
    pub fn nombre(&self) -> &str {
        self.origen.rsplit('/').next().unwrap_or(&self.origen)
    }
}

/// Carpeta de destino dentro de una carpeta organizada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrupoVista {
    /// Índice en [`Vista::raices`].
    pub raiz: usize,
    /// Carpeta de destino relativa (`Imágenes/2024`, o `.`).
    pub destino: String,
    /// Archivos que van a esa carpeta.
    pub archivos: Vec<ArchivoVista>,
}

/// Carpeta que se organiza.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaizVista {
    /// Ruta completa.
    pub ruta: PathBuf,
    /// Archivos a mover.
    pub archivos: usize,
}

/// Totales de una categoría.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumenCategoria {
    /// Nombre de la categoría.
    pub nombre: String,
    /// Cantidad de archivos.
    pub cantidad: usize,
    /// Tamaño total.
    pub bytes: u64,
}

/// Resultado completo de planificar: lo que muestra la vista previa.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vista {
    /// Carpetas organizadas (solo las válidas).
    pub raices: Vec<RaizVista>,
    /// Grupos en el orden del árbol del núcleo.
    pub grupos: Vec<GrupoVista>,
    /// Categorías con archivos, de la más a la menos numerosa.
    pub categorias: Vec<ResumenCategoria>,
    /// Total de archivos a mover.
    pub archivos: usize,
    /// Tamaño total.
    pub bytes: u64,
    /// Avisos de la planificación.
    pub avisos: Vec<String>,
}

impl Vista {
    /// Arma la vista; `tam` devuelve el tamaño de un archivo de origen.
    pub fn desde_planes(planes: &[Plan], tam: &dyn Fn(&Path) -> u64) -> Vista {
        let mut vista = Vista::default();
        let arbol = construir_arbol(planes);
        for (i, (plan, nodo_raiz)) in planes.iter().zip(&arbol).enumerate() {
            debug_assert_eq!(nodo_raiz.tipo, TipoNodo::Raiz);
            // destino relativo -> (categoría, tamaño)
            let mut datos: HashMap<String, (String, u64)> = HashMap::with_capacity(plan.len());
            for m in plan {
                let rel = m.destino.strip_prefix(&plan.raiz).unwrap_or(&m.destino);
                datos.insert(
                    rel.to_string_lossy().replace('\\', "/"),
                    (m.categoria.clone(), tam(&m.origen)),
                );
            }
            vista.raices.push(RaizVista {
                ruta: plan.raiz.clone(),
                archivos: plan.len(),
            });
            vista.avisos.extend(plan.avisos.iter().cloned());
            for grupo in &nodo_raiz.hijos {
                let mut archivos = Vec::with_capacity(grupo.hijos.len());
                for f in &grupo.hijos {
                    let nombre = f.destino.rsplit('/').next().unwrap_or(&f.destino);
                    let (categoria, bytes) = datos
                        .get(&f.destino)
                        .cloned()
                        .unwrap_or_else(|| (categoria_de(nombre).to_string(), 0));
                    archivos.push(ArchivoVista {
                        origen: f.texto.clone(),
                        destino: f.destino.clone(),
                        categoria,
                        bytes,
                    });
                }
                let destino = archivos
                    .first()
                    .map(|a| match a.destino.rsplit_once('/') {
                        Some((padre, _)) => padre.to_string(),
                        None => ".".to_string(),
                    })
                    .unwrap_or_else(|| ".".to_string());
                vista.grupos.push(GrupoVista {
                    raiz: i,
                    destino,
                    archivos,
                });
            }
        }
        vista.calcular_totales();
        vista
    }

    fn calcular_totales(&mut self) {
        let mut por_cat: HashMap<&str, (usize, u64)> = HashMap::new();
        for a in self.grupos.iter().flat_map(|g| &g.archivos) {
            let e = por_cat.entry(a.categoria.as_str()).or_default();
            e.0 += 1;
            e.1 += a.bytes;
        }
        let mut cats: Vec<ResumenCategoria> = por_cat
            .into_iter()
            .map(|(n, (c, b))| ResumenCategoria {
                nombre: n.to_string(),
                cantidad: c,
                bytes: b,
            })
            .collect();
        cats.sort_by(|a, b| {
            b.cantidad
                .cmp(&a.cantidad)
                .then_with(|| indice_categoria(&a.nombre).cmp(&indice_categoria(&b.nombre)))
        });
        self.archivos = cats.iter().map(|c| c.cantidad).sum();
        self.bytes = cats.iter().map(|c| c.bytes).sum();
        self.categorias = cats;
    }

    /// Cantidad de carpetas de destino distintas.
    pub fn carpetas_destino(&self) -> usize {
        self.grupos.len()
    }
}

/// Posición de la categoría en la tabla del núcleo (define su color). Las
/// desconocidas van al final.
pub fn indice_categoria(nombre: &str) -> usize {
    let todas = nombres_de_categorias();
    todas
        .iter()
        .position(|c| *c == nombre)
        .unwrap_or(todas.len())
}

/// `1,5 MB`, `512 B`, `120 GB` (unidades de 1024, coma decimal).
pub fn formatear_bytes(bytes: u64) -> String {
    const UNIDADES: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut valor = bytes as f64;
    let mut u = 0;
    while valor >= 1024.0 && u < UNIDADES.len() - 1 {
        valor /= 1024.0;
        u += 1;
    }
    let texto = if valor >= 100.0 {
        format!("{valor:.0}")
    } else {
        format!("{valor:.1}")
    };
    format!("{} {}", texto.replace('.', ","), UNIDADES[u])
}

/// Identifica un grupo para recordar si está colapsado (carpeta, destino).
pub type ClaveGrupo = (usize, String);

/// Fila de la lista de la vista previa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fila {
    /// Encabezado de una carpeta organizada (índice en `raices`).
    Raiz(usize),
    /// Encabezado de un grupo: (índice del grupo, archivos que coinciden).
    Grupo(usize, usize),
    /// Un archivo: (índice del grupo, índice del archivo).
    Archivo(usize, usize),
}

/// Filas visibles de la lista, ya filtradas y con los grupos colapsados aplicados.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listado {
    /// Filas en orden de aparición.
    pub filas: Arc<Vec<Fila>>,
    /// Archivos que cumplen el filtro (estén o no colapsados).
    pub coincidencias: usize,
}

impl Listado {
    /// Construye la lista. `consulta` filtra por nombre (sin distinguir mayúsculas)
    /// y `categoria` deja solo esa categoría.
    pub fn construir(
        vista: &Vista,
        consulta: &str,
        categoria: Option<&str>,
        colapsados: &HashSet<ClaveGrupo>,
    ) -> Listado {
        let consulta = casefold(consulta.trim());
        let con_raices = vista.raices.len() > 1;
        let mut filas = Vec::new();
        let mut coincidencias = 0;
        let mut raiz_actual: Option<usize> = None;
        for (g, grupo) in vista.grupos.iter().enumerate() {
            let buenos: Vec<usize> = grupo
                .archivos
                .iter()
                .enumerate()
                .filter(|(_, a)| coincide(a, &consulta, categoria))
                .map(|(i, _)| i)
                .collect();
            if buenos.is_empty() {
                continue;
            }
            if con_raices && raiz_actual != Some(grupo.raiz) {
                filas.push(Fila::Raiz(grupo.raiz));
                raiz_actual = Some(grupo.raiz);
            }
            coincidencias += buenos.len();
            filas.push(Fila::Grupo(g, buenos.len()));
            if !colapsados.contains(&(grupo.raiz, grupo.destino.clone())) {
                filas.extend(buenos.into_iter().map(|a| Fila::Archivo(g, a)));
            }
        }
        Listado {
            filas: Arc::new(filas),
            coincidencias,
        }
    }
}

/// ¿El archivo cumple el filtro? `consulta` ya viene en minúsculas (`casefold`).
pub fn coincide(a: &ArchivoVista, consulta: &str, categoria: Option<&str>) -> bool {
    if categoria.is_some_and(|c| c != a.categoria) {
        return false;
    }
    consulta.is_empty()
        || casefold(&a.origen).contains(consulta)
        || casefold(&a.destino).contains(consulta)
}

#[cfg(test)]
mod tests {
    use super::*;
    use organizador_core::nucleo::{Modo, Movimiento};

    fn plan(raiz: &str, archivos: &[(&str, &str, &str)]) -> Plan {
        let mut p = Plan::nuevo(PathBuf::from(raiz), Modo::Tipo, false);
        for (origen, dest, cat) in archivos {
            p.movimientos.push(Movimiento {
                origen: PathBuf::from(raiz).join(origen),
                destino: PathBuf::from(raiz).join(dest),
                categoria: cat.to_string(),
            });
        }
        p
    }

    fn vista_ejemplo() -> Vista {
        let p1 = plan(
            "/r/uno",
            &[
                ("foto.jpg", "Imágenes/foto.jpg", "Imágenes"),
                ("Vacaciones.PNG", "Imágenes/Vacaciones.PNG", "Imágenes"),
                ("informe.pdf", "PDF/informe.pdf", "PDF"),
                ("raro.xyz", "Otros/raro.xyz", "Otros"),
            ],
        );
        let p2 = plan("/r/dos", &[("tema.mp3", "Música/tema.mp3", "Música")]);
        Vista::desde_planes(&[p1, p2], &|o| o.to_string_lossy().len() as u64)
    }

    #[test]
    fn bytes_legibles() {
        assert_eq!(formatear_bytes(0), "0 B");
        assert_eq!(formatear_bytes(1023), "1023 B");
        assert_eq!(formatear_bytes(1024), "1,0 KB");
        assert_eq!(formatear_bytes(1536), "1,5 KB");
        assert_eq!(formatear_bytes(5 * 1024 * 1024), "5,0 MB");
        assert_eq!(formatear_bytes(120 * 1024 * 1024 * 1024), "120 GB");
        assert_eq!(formatear_bytes(u64::MAX), "16777216 TB");
    }

    #[test]
    fn totales_por_categoria() {
        let v = vista_ejemplo();
        assert_eq!(v.archivos, 5);
        assert_eq!(v.raices.len(), 2);
        assert_eq!(v.carpetas_destino(), 4);
        assert_eq!(v.categorias[0].nombre, "Imágenes");
        assert_eq!(v.categorias[0].cantidad, 2);
        // empate (1 y 1): sigue el orden de la tabla del núcleo
        let nombres: Vec<&str> = v.categorias.iter().map(|c| c.nombre.as_str()).collect();
        assert_eq!(nombres, ["Imágenes", "PDF", "Música", "Otros"]);
        assert_eq!(v.bytes, v.categorias.iter().map(|c| c.bytes).sum::<u64>());
        assert!(v.bytes > 0);
    }

    #[test]
    fn grupos_y_nombres() {
        let v = vista_ejemplo();
        let g = v.grupos.iter().find(|g| g.destino == "Imágenes").unwrap();
        assert_eq!(g.archivos.len(), 2);
        assert_eq!(g.archivos[0].nombre(), "foto.jpg");
        assert_eq!(g.archivos[0].destino, "Imágenes/foto.jpg");
    }

    #[test]
    fn indice_de_categoria_estable() {
        assert_eq!(indice_categoria("Imágenes"), 0);
        assert!(indice_categoria("Otros") < indice_categoria("no existe"));
        assert_eq!(indice_categoria("no existe"), nombres_de_categorias().len());
    }

    #[test]
    fn listado_sin_filtro_con_raices() {
        let v = vista_ejemplo();
        let l = Listado::construir(&v, "", None, &HashSet::new());
        assert_eq!(l.coincidencias, 5);
        assert_eq!(
            l.filas
                .iter()
                .filter(|f| matches!(f, Fila::Raiz(_)))
                .count(),
            2
        );
        assert_eq!(
            l.filas
                .iter()
                .filter(|f| matches!(f, Fila::Archivo(..)))
                .count(),
            5
        );
    }

    #[test]
    fn buscador_ignora_mayusculas_y_filtra_grupos() {
        let v = vista_ejemplo();
        let l = Listado::construir(&v, "  VACACIONES ", None, &HashSet::new());
        assert_eq!(l.coincidencias, 1);
        // la segunda carpeta no tiene coincidencias: no aparece su encabezado
        assert_eq!(
            l.filas
                .iter()
                .filter(|f| matches!(f, Fila::Raiz(_)))
                .count(),
            1
        );
        assert_eq!(l.filas.len(), 3); // carpeta + grupo + archivo
        assert_eq!(l.filas[1], Fila::Grupo(0, 1));
        let ninguno = Listado::construir(&v, "zzz", None, &HashSet::new());
        assert!(ninguno.filas.is_empty());
        // también busca en el destino
        assert_eq!(
            Listado::construir(&v, "música", None, &HashSet::new()).coincidencias,
            1
        );
    }

    #[test]
    fn filtro_por_categoria_y_colapsado() {
        let v = vista_ejemplo();
        let l = Listado::construir(&v, "", Some("Imágenes"), &HashSet::new());
        assert_eq!(l.coincidencias, 2);
        let mut col = HashSet::new();
        col.insert((0usize, "Imágenes".to_string()));
        let c = Listado::construir(&v, "", Some("Imágenes"), &col);
        assert_eq!(c.coincidencias, 2);
        assert_eq!(*c.filas, vec![Fila::Raiz(0), Fila::Grupo(0, 2)]);
    }
}
