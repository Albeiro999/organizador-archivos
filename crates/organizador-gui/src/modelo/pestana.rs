//! Una carpeta abierta: qué tiene, cómo quedaría y qué eligió la persona.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use organizador_core::categorias::separar_extension;
use organizador_core::nucleo::{excluye, Plan, Reacomodar, Subcarpeta};
use organizador_core::protegidos::Motivo;

use super::hecho::Hecho;
use crate::ajustes::Preferencias;
use crate::trabajos::soltar;
use crate::vista::{nombre, Renglon, Vista};

/// En qué está el análisis de la carpeta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Estado {
    /// Todavía no hay nada para mostrar.
    Analizando,
    /// Hay una vista previa.
    Lista,
    /// No se puede ordenar, con el motivo para mostrar.
    Rechazada(String),
    /// No se puede abrir ahora: la borraron o su disco no está conectado.
    NoDisponible,
}

/// Qué se está mirando.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ver {
    /// La carpeta como está.
    Ahora,
    /// Cómo quedaría.
    #[default]
    Ordenada,
}

/// Cuánto hay elegido para ordenar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cuenta {
    /// Archivos.
    pub archivos: usize,
    /// Carpetas enteras.
    pub carpetas: usize,
    /// Bytes.
    pub tamano: u64,
    /// Carpetas de destino que reciben algo.
    pub destinos: usize,
    /// De cada carpeta de destino de la vista, cuántos.
    pub por_grupo: Vec<usize>,
    /// Subcarpetas que quedarían vacías y se quitan.
    pub se_vacian: usize,
}

impl Cuenta {
    /// Archivos y carpetas.
    pub fn total(&self) -> usize {
        self.archivos + self.carpetas
    }
}

/// Convertir en regla lo que la persona acaba de elegir para un archivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sugerencia {
    /// Con punto y en minúsculas.
    pub extension: String,
    /// Carpeta que eligió.
    pub carpeta: String,
    /// Cuántos más hay con esa extensión en esta carpeta.
    pub otros: usize,
}

/// Una carpeta abierta.
pub struct Pestana {
    /// Identifica la pestaña mientras el programa está abierto.
    pub id: u64,
    /// Carpeta.
    pub ruta: PathBuf,
    /// Cómo se la muestra (`Descargas`).
    pub nombre: String,
    /// Cómo se ordena.
    pub preferencias: Preferencias,
    /// En qué está el análisis.
    pub estado: Estado,
    /// Qué se está mirando.
    pub ver: Ver,
    /// Lo que pasó al ordenarla, hasta que la persona siga con otra cosa.
    pub hecho: Option<Hecho>,
    /// Parece un programa o un proyecto, y la persona dijo que la ordene igual.
    pub ordenar_igual: bool,
    /// Pregunta pendiente después de elegir una carpeta a mano.
    pub sugerencia: Option<Sugerencia>,
    /// Sus subcarpetas, para elegir en cuáles entrar. `None` hasta que se piden.
    pub subcarpetas: Option<Vec<Subcarpeta>>,
    /// Qué hacer con lo que ya está ordenado. Vale una vez: no se recuerda.
    pub(super) reacomodar: Reacomodar,
    /// Cuántos de «Otros» tendrían hoy una carpeta mejor.
    pub(super) mejorables: usize,
    pub(super) elegidas: BTreeMap<PathBuf, String>,
    vista: Option<Arc<Vista>>,
    al_dia: bool,
    /// Lo que había en «No mover nunca» al pedir el último análisis, y con lo que se hizo la vista:
    /// lo que se ve sigue siendo eso hasta que llegue otra.
    no_mover_pedido: Vec<String>,
    no_mover_visto: Vec<String>,
    /// Archivos que la persona sacó. Se recuerdan por su ruta: la vista puede cambiar.
    sacados: HashSet<PathBuf>,
    /// Lo mismo, por posición en la vista.
    fuera: Vec<bool>,
    cuenta: Cuenta,
    grupo: usize,
    busqueda: String,
    renglones: Vec<Renglon>,
    pub(super) version: u64,
    pub(super) cancelar: Arc<AtomicBool>,
    pub(super) vistos: Arc<AtomicUsize>,
    pub(super) empezo: Option<Instant>,
    pub(super) termino: Option<Instant>,
    /// La persona volvió a la ventana mientras se analizaba, o recién analizada: hay que mirar
    /// otra vez.
    pub(super) otra_vez: bool,
    /// Cuándo volver a analizar, si hay cambios.
    pub(super) pendiente: Option<Instant>,
}

impl Pestana {
    pub(crate) fn nueva(id: u64, ruta: PathBuf, nombre: String, p: Preferencias) -> Self {
        Pestana {
            id,
            ruta,
            nombre,
            no_mover_pedido: p.no_mover.clone(),
            no_mover_visto: Vec::new(),
            preferencias: p,
            estado: Estado::Analizando,
            ver: Ver::Ordenada,
            hecho: None,
            ordenar_igual: false,
            sugerencia: None,
            subcarpetas: None,
            reacomodar: Reacomodar::Nada,
            mejorables: 0,
            elegidas: BTreeMap::new(),
            vista: None,
            al_dia: false,
            sacados: HashSet::new(),
            fuera: Vec::new(),
            cuenta: Cuenta::default(),
            grupo: 0,
            busqueda: String::new(),
            renglones: Vec::new(),
            version: 0,
            cancelar: Arc::default(),
            vistos: Arc::default(),
            empezo: None,
            termino: None,
            pendiente: None,
            otra_vez: false,
        }
    }

    // ------------------------------------------------------- para mostrar

    /// Lo que se haría, si ya se sabe.
    pub fn vista(&self) -> Option<&Arc<Vista>> {
        self.vista.as_ref()
    }

    /// Si la vista corresponde a lo que está elegido ahora. Mientras no, no se ordena.
    pub fn al_dia(&self) -> bool {
        self.al_dia && self.pendiente.is_none()
    }

    /// Si se está analizando desde hace lo suficiente como para mostrarlo.
    pub fn tarda(&self, ahora: Instant) -> bool {
        self.empezo
            .is_some_and(|d| ahora.saturating_duration_since(d) > Duration::from_millis(250))
    }

    /// Cuántas cosas lleva vistas el análisis en curso.
    pub fn vistos(&self) -> usize {
        self.vistos.load(Ordering::Relaxed)
    }

    /// Cuánto hay elegido.
    pub fn cuenta(&self) -> &Cuenta {
        &self.cuenta
    }

    /// Si parece un programa o un proyecto y la persona todavía no dijo qué hacer.
    pub fn advertencia(&self) -> Option<Motivo> {
        self.vista
            .as_ref()
            .filter(|v| !v.is_empty() && !self.ordenar_igual)
            .and_then(|v| v.plan.parece)
    }

    /// Qué se hace con lo que ya está ordenado.
    pub fn reacomodar(&self) -> Reacomodar {
        self.reacomodar
    }

    /// Cuántos de «Otros» tendrían hoy una carpeta mejor, si vale la pena ofrecerlo.
    pub fn mejorables(&self) -> usize {
        match self.reacomodar {
            Reacomodar::Nada => self.mejorables,
            _ => 0,
        }
    }

    /// La persona prefiere dejar en «Otros» lo que está en «Otros».
    pub fn dejar_mejorables(&mut self) {
        self.mejorables = 0;
    }

    /// Si se puede tocar «Ordenar».
    pub fn se_puede_ordenar(&self) -> bool {
        self.estado == Estado::Lista
            && self.al_dia()
            && self.cuenta.total() > 0
            && self.advertencia().is_none()
    }

    /// Posición de la carpeta de destino elegida en la lista.
    pub fn grupo(&self) -> usize {
        self.grupo
    }

    /// Lo que se está buscando.
    pub fn busqueda(&self) -> &str {
        &self.busqueda
    }

    /// Renglones de la lista de archivos: los de la carpeta elegida, o lo encontrado.
    pub fn renglones(&self) -> &[Renglon] {
        &self.renglones
    }

    /// Si el archivo número `i` se va a mover.
    pub fn incluido(&self, i: u32) -> bool {
        self.fuera.get(i as usize).is_some_and(|f| !f)
    }

    /// Carpeta que la persona eligió a mano para el archivo número `i`.
    pub fn elegida(&self, i: u32) -> Option<&str> {
        let v = self.vista.as_ref()?;
        self.elegidas
            .get(&v.movimiento(i).origen)
            .map(String::as_str)
    }

    /// Lo que hay escrito en «No mover nunca» que dejó quieto a un archivo de la vista.
    pub fn no_mover_de(&self, nombre: &str) -> Vec<String> {
        let escrito = self.no_mover_visto.iter();
        escrito.filter(|p| excluye(p, nombre)).cloned().collect()
    }

    /// El plan, sin lo que la persona sacó. Es lo que se aplica.
    pub fn plan(&self) -> Option<Plan> {
        self.vista.as_ref().map(|v| v.plan_sin(&self.sacados))
    }

    // --------------------------------------------------- lo que elige la persona

    /// Elige una carpeta de destino para ver sus archivos.
    pub fn elegir_grupo(&mut self, grupo: usize) {
        self.busqueda.clear();
        self.grupo = grupo;
        self.armar_renglones();
    }

    /// Busca entre los archivos de todas las carpetas. Vacío: vuelve a la elegida.
    pub fn buscar(&mut self, texto: &str) {
        if self.busqueda != texto {
            self.busqueda = texto.to_string();
            self.armar_renglones();
        }
    }

    /// Incluye o saca un archivo, junto con los que tienen que viajar con él.
    pub fn alternar(&mut self, i: u32) {
        let Some(v) = self.vista.clone() else { return };
        let incluir = !self.incluido(i);
        self.marcar(&v, &v.juntos(i), incluir);
    }

    /// Incluye o saca todos los de una carpeta de destino.
    pub fn incluir_grupo(&mut self, grupo: usize, incluir: bool) {
        let Some(v) = self.vista.clone() else { return };
        if let Some(g) = v.grupos.get(grupo) {
            self.marcar(&v, &g.archivos, incluir);
        }
    }

    /// Vuelve a incluir todo.
    pub fn incluir_todo(&mut self) {
        self.sacados.clear();
        self.fuera.fill(false);
        self.contar();
    }

    fn marcar(&mut self, v: &Vista, cuales: &[u32], incluir: bool) {
        for &i in cuales {
            let origen = &v.movimiento(i).origen;
            if incluir {
                self.sacados.remove(origen);
            } else {
                self.sacados.insert(origen.clone());
            }
            if let Some(f) = self.fuera.get_mut(i as usize) {
                *f = !incluir;
            }
        }
        self.contar();
    }

    /// Guarda la carpeta elegida a mano para un archivo (`None`: la que le toque) y, si
    /// tiene sentido, prepara la pregunta de si hacer siempre lo mismo.
    pub(super) fn elegir_destino(&mut self, i: u32, carpeta: Option<&str>) {
        let Some(v) = self.vista.clone() else { return };
        // Elegir la carpeta a la que ya iba no cambia nada: tampoco hay regla que ofrecer.
        if carpeta.is_some_and(|c| self.ya_va_a(&v, i, c)) {
            return;
        }
        self.sugerencia = None;
        for j in v.juntos(i) {
            let m = v.movimiento(j);
            match carpeta {
                Some(c) => {
                    self.elegidas
                        .insert(m.origen.clone(), c.trim().replace('\\', "/"));
                }
                None => {
                    self.elegidas.remove(&m.origen);
                }
            }
        }
        let m = v.movimiento(i);
        let extension = separar_extension(nombre(m)).1.to_lowercase();
        if let Some(c) = carpeta.filter(|_| !extension.is_empty() && !m.es_carpeta) {
            let otros = v
                .plan
                .iter()
                .filter(|x| {
                    !x.es_carpeta
                        && x.origen != m.origen
                        && separar_extension(nombre(x)).1.to_lowercase() == extension
                })
                .count();
            self.sugerencia = Some(Sugerencia {
                extension,
                carpeta: c.trim().to_string(),
                otros,
            });
        }
    }

    /// Si `carpeta` es adonde este archivo iba a ir de todos modos. Lo elegido a mano manda: la
    /// vista puede ser todavía la de antes.
    fn ya_va_a(&self, v: &Vista, i: u32, carpeta: &str) -> bool {
        let m = v.movimiento(i);
        let carpeta = carpeta.trim().replace('\\', "/");
        match self.elegidas.get(&m.origen) {
            Some(elegida) => *elegida == carpeta,
            None => m.destino.parent() == Some(&v.plan.raiz.join(carpeta)),
        }
    }

    // ------------------------------------------------------------ interno

    /// Llegó un análisis. Se conserva lo que la persona tenía elegido, si sigue existiendo.
    pub(crate) fn poner_vista(&mut self, vista: Arc<Vista>, ahora: Instant) {
        self.estado = Estado::Lista;
        self.al_dia = true;
        self.empezo = None;
        self.termino = Some(ahora);
        self.no_mover_visto.clone_from(&self.no_mover_pedido);
        // Si no cambió nada, tampoco cambia lo que se está mirando.
        if self.vista.as_ref().is_some_and(|v| Arc::ptr_eq(v, &vista)) {
            return;
        }
        let elegido = self
            .vista
            .as_ref()
            .and_then(|v| v.grupos.get(self.grupo))
            .map(|g| g.nombre.clone());
        self.grupo = elegido.and_then(|n| vista.posicion(&n)).unwrap_or(0);
        self.fuera = vista
            .plan
            .iter()
            .map(|m| self.sacados.contains(&m.origen))
            .collect();
        soltar(self.vista.replace(vista));
        self.contar();
        self.armar_renglones();
    }

    /// No se pudo analizar.
    pub(crate) fn poner_problema(&mut self, estado: Estado, ahora: Instant) {
        self.estado = estado;
        soltar(self.vista.take());
        self.al_dia = false;
        self.empezo = None;
        self.termino = Some(ahora);
        self.fuera.clear();
        self.renglones.clear();
        self.contar();
    }

    /// Pasa a esperar un análisis nuevo; devuelve su versión. Mientras tanto se puede ordenar
    /// lo que se está viendo, salvo que haya cambiado lo que la persona eligió: el motor
    /// revisa cada archivo antes de moverlo.
    pub(super) fn por_analizar(&mut self, ahora: Instant) -> u64 {
        self.dejar_de_analizar();
        self.cancelar = Arc::default();
        self.vistos = Arc::default();
        self.no_mover_pedido.clone_from(&self.preferencias.no_mover);
        self.al_dia &= self.pendiente.is_none();
        self.pendiente = None;
        self.otra_vez = false;
        self.empezo = Some(ahora);
        self.version
    }

    /// Lo que devuelva el análisis en curso ya no sirve.
    pub(super) fn dejar_de_analizar(&mut self) {
        self.cancelar.store(true, Ordering::Relaxed);
        self.version += 1;
        self.empezo = None;
    }

    /// Lo que cambia hace que la vista ya no valga: se vuelve a analizar en `espera`.
    pub(super) fn cambio(&mut self, ahora: Instant, espera: Duration) {
        self.pendiente = Some(ahora + espera);
    }

    /// Si hay un análisis en curso.
    pub fn analizando(&self) -> bool {
        self.empezo.is_some()
    }

    fn contar(&mut self) {
        let mut c = Cuenta::default();
        if let Some(v) = &self.vista {
            c.por_grupo = vec![0; v.grupos.len()];
            for (i, m) in v.plan.iter().enumerate() {
                if self.fuera[i] {
                    continue;
                }
                c.por_grupo[v.grupo_de(i as u32)] += 1;
                c.tamano += m.huella.tamano;
                *(if m.es_carpeta {
                    &mut c.carpetas
                } else {
                    &mut c.archivos
                }) += 1;
            }
            c.destinos = c.por_grupo.iter().filter(|n| **n > 0).count();
            // Sacar un archivo puede hacer que su carpeta ya no quede vacía.
            c.se_vacian = match v.plan.se_vacian.len() {
                n if n == 0 || c.total() == v.len() => n,
                _ => v.plan_sin(&self.sacados).se_vacian.len(),
            };
        }
        self.cuenta = c;
    }

    fn armar_renglones(&mut self) {
        self.renglones = match &self.vista {
            None => Vec::new(),
            Some(v) if self.busqueda.trim().is_empty() => v.renglones_de(self.grupo),
            Some(v) => v.buscar(&self.busqueda),
        };
    }

    /// Si es la carpeta `ruta`.
    pub fn es(&self, ruta: &Path) -> bool {
        organizador_core::nucleo::norm(&self.ruta) == organizador_core::nucleo::norm(ruta)
    }
}

impl Drop for Pestana {
    /// Al cerrarla, el análisis en curso no sirve más.
    fn drop(&mut self) {
        self.cancelar.store(true, Ordering::Relaxed);
        soltar(self.vista.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use organizador_core::nucleo::{Huella, Modo, Movimiento, Razon};

    fn vista(archivos: &[(&str, &str, Option<u32>)]) -> Arc<Vista> {
        Arc::new(vista_suelta(archivos))
    }

    fn vista_suelta(archivos: &[(&str, &str, Option<u32>)]) -> Vista {
        let raiz = PathBuf::from("/d");
        let mut p = Plan::nuevo(raiz.clone(), Modo::Tipo, false);
        for (n, carpeta, grupo) in archivos {
            p.movimientos.push(Movimiento {
                origen: raiz.join(n),
                destino: raiz.join(carpeta).join(n),
                categoria: organizador_core::categorias::categoria_de(n).into(),
                huella: Huella {
                    tamano: 10,
                    mtime_ms: 0,
                },
                razon: Razon::Extension,
                fecha: None,
                grupo: *grupo,
                es_carpeta: *carpeta == "Carpetas",
            });
        }
        Vista::nueva(p)
    }

    fn pestana() -> Pestana {
        Pestana::nueva(
            1,
            "/d".into(),
            "d".into(),
            Preferencias::nuevas("/d".into()),
        )
    }

    const ARCHIVOS: &[(&str, &str, Option<u32>)] = &[
        ("a.jpg", "Imágenes", None),
        ("b.jpg", "Imágenes", None),
        ("peli.mkv", "Videos", Some(1)),
        ("peli.srt", "Videos", Some(1)),
        ("x.xml", "Documentos", None),
        ("y.XML", "Documentos", None),
        ("z.xml", "Documentos", None),
        ("Viaje", "Carpetas", None),
    ];

    fn posicion(p: &Pestana, n: &str) -> u32 {
        let v = p.vista().unwrap();
        (0..v.len() as u32)
            .find(|i| nombre(v.movimiento(*i)) == n)
            .unwrap()
    }

    #[test]
    fn sacar_e_incluir_cuenta_bien() {
        let ahora = Instant::now();
        let mut p = pestana();
        assert!(!p.se_puede_ordenar() && p.plan().is_none());
        p.poner_vista(vista(ARCHIVOS), ahora);
        let c = p.cuenta().clone();
        assert_eq!((c.archivos, c.carpetas, c.destinos), (7, 1, 4));
        assert_eq!((c.tamano, c.total()), (80, 8));
        assert!(p.se_puede_ordenar());
        // La película se lleva sus subtítulos.
        let peli = posicion(&p, "peli.mkv");
        p.alternar(peli);
        assert!(!p.incluido(peli) && !p.incluido(posicion(&p, "peli.srt")));
        assert_eq!((p.cuenta().archivos, p.cuenta().destinos), (5, 3));
        assert_eq!(p.plan().unwrap().len(), 6);
        // Lo sacado se recuerda aunque la carpeta se vuelva a mirar y haya archivos nuevos.
        let mut mas = ARCHIVOS.to_vec();
        mas.insert(0, ("0.pdf", "PDF", None));
        p.poner_vista(vista(&mas), ahora);
        assert!(!p.incluido(posicion(&p, "peli.mkv")) && p.incluido(posicion(&p, "0.pdf")));
        assert_eq!(p.cuenta().total(), 7);
        let img = p.vista().unwrap().posicion("Imágenes").unwrap();
        p.incluir_grupo(img, false);
        assert_eq!(p.cuenta().por_grupo[img], 0);
        p.incluir_todo();
        assert_eq!(p.cuenta().total(), 9);
        for g in 0..p.vista().unwrap().grupos.len() {
            p.incluir_grupo(g, false);
        }
        assert!(!p.se_puede_ordenar());
        assert!(p.plan().unwrap().is_empty());
    }

    #[test]
    fn la_carpeta_elegida_se_conserva() {
        let ahora = Instant::now();
        let mut p = pestana();
        p.poner_vista(vista(ARCHIVOS), ahora);
        let videos = p.vista().unwrap().posicion("Videos").unwrap();
        p.elegir_grupo(videos);
        assert_eq!(p.renglones().len(), 2);
        p.poner_vista(vista(&ARCHIVOS[2..]), ahora);
        assert_eq!(p.vista().unwrap().grupos[p.grupo()].nombre, "Videos");
        // Si ya no está, la primera.
        p.poner_vista(vista(&ARCHIVOS[..2]), ahora);
        assert_eq!(p.grupo(), 0);
        p.buscar("B.J");
        assert_eq!(p.renglones().len(), 2, "encabezado y archivo");
        p.elegir_grupo(0);
        assert_eq!((p.busqueda(), p.renglones().len()), ("", 2));
    }

    #[test]
    fn mientras_se_analiza_de_nuevo_no_se_ordena() {
        let t = Instant::now();
        let mut p = pestana();
        p.poner_vista(vista(ARCHIVOS), t);
        p.cambio(t, Duration::from_millis(100));
        assert!(!p.al_dia() && !p.se_puede_ordenar());
        let anterior = p.cancelar.clone();
        let v = p.por_analizar(t);
        assert!(anterior.load(Ordering::Relaxed), "el anterior se cancela");
        assert_eq!(v, 1);
        assert!(p.vista().is_some(), "se sigue viendo lo anterior");
        assert!(!p.se_puede_ordenar(), "la persona cambió algo");
        // Mirar de nuevo porque sí no impide ordenar.
        p.poner_vista(vista(ARCHIVOS), t);
        p.por_analizar(t);
        assert!(p.analizando() && p.se_puede_ordenar());
        assert!(!p.tarda(t) && p.tarda(t + Duration::from_secs(1)));
        p.poner_problema(Estado::NoDisponible, t);
        assert!(p.vista().is_none() && p.cuenta().total() == 0);
    }

    #[test]
    fn elegir_a_mano_y_ofrecer_la_regla() {
        let mut p = pestana();
        p.poner_vista(vista(ARCHIVOS), Instant::now());
        let x = posicion(&p, "x.xml");
        p.elegir_destino(x, Some(" Facturas\\2026 "));
        assert_eq!(p.elegida(x), Some("Facturas/2026"));
        let s = p.sugerencia.clone().unwrap();
        assert_eq!((s.extension.as_str(), s.otros), (".xml", 2));
        p.elegir_destino(x, None);
        assert!(p.elegida(x).is_none() && p.sugerencia.is_none());
        // Confirmar la carpeta a la que ya iba no cambia nada ni pregunta por una regla.
        p.elegir_destino(x, Some("Documentos"));
        assert!(p.elegida(x).is_none() && p.sugerencia.is_none());
        // Salvo que antes se hubiera elegido otra: ahí es volver atrás.
        p.elegir_destino(x, Some("Facturas"));
        p.elegir_destino(x, Some("Documentos"));
        assert_eq!(p.elegida(x), Some("Documentos"));
        p.elegir_destino(x, None);
        // Una carpeta entera no tiene extensión que valga.
        p.elegir_destino(posicion(&p, "Viaje"), Some("Fotos"));
        assert!(p.sugerencia.is_none());
        let peli = posicion(&p, "peli.mkv");
        p.elegir_destino(peli, Some("Cine"));
        assert_eq!(p.elegidas.len(), 3, "los subtítulos van con la película");
    }

    #[test]
    fn un_programa_no_se_ordena_sin_avisar() {
        let mut p = pestana();
        let mut v = vista_suelta(ARCHIVOS);
        v.plan.parece = Some(Motivo::Programa);
        p.poner_vista(Arc::new(v), Instant::now());
        assert_eq!(p.advertencia(), Some(Motivo::Programa));
        assert!(!p.se_puede_ordenar());
        p.ordenar_igual = true;
        assert!(p.advertencia().is_none() && p.se_puede_ordenar());
    }
}
