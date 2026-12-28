//! La computadora inventada: una donde se puede todo y no se rompe nada.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};

use organizador_core::lugares::Lugar;
use organizador_gui::pedidos::Pedido;
use organizador_gui::sistema::{Arranque, Sistema};

use crate::pantalla::decir;

/// La carpeta de cada persona, donde están Descargas y las demás.
const CASA: &str = "/Usuarios/Juli";
/// Adonde va lo que se manda a la Papelera.
const PAPELERA: &str = "/Papelera";

/// Lo que la ventana y el que cuida las carpetas se dicen. En Windows son dos procesos.
#[derive(Default)]
pub struct Buzon(Mutex<Vec<Pedido>>);

impl Buzon {
    fn dejar(&self, p: &Pedido) {
        let mut b = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        b.push(p.clone());
    }

    /// Lo que llegó desde la última vez.
    pub fn recibir(&self) -> Vec<Pedido> {
        std::mem::take(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// El sistema operativo de esa computadora.
#[derive(Default)]
pub struct Pagina {
    /// Para la ventana.
    pub ventana: Buzon,
    /// Para el que cuida las carpetas.
    pub cuidador: Buzon,
    /// Si hay alguien cuidándolas.
    pub cuidando: AtomicBool,
    sin_arranque: AtomicBool,
    sin_menu: AtomicBool,
}

impl Sistema for Pagina {
    fn conocidos(&self) -> Vec<Lugar> {
        [
            "Descargas",
            "Escritorio",
            "Documentos",
            "Imágenes",
            "Videos",
            "Música",
        ]
        .map(|nombre| Lugar {
            nombre,
            ruta: Path::new(CASA).join(nombre),
        })
        .into()
    }
    fn abrir(&self, ruta: &Path) -> io::Result<()> {
        decir("abrir", &ruta.display().to_string());
        Ok(())
    }
    fn mostrar_en_carpeta(&self, ruta: &Path) -> io::Result<()> {
        decir("mostrar", &ruta.display().to_string());
        Ok(())
    }
    fn abrir_enlace(&self, url: &str) -> io::Result<()> {
        decir("enlace", url);
        Ok(())
    }
    fn leer_de_internet(&self, _: &str, _: &str) -> io::Result<String> {
        Err(io::ErrorKind::Unsupported.into())
    }

    fn hay_papelera(&self) -> bool {
        true
    }
    fn mandar_a_la_papelera(&self, ruta: &Path) -> io::Result<bool> {
        fs::create_dir_all(PAPELERA)?;
        let nombre = ruta.file_name().unwrap_or_default().to_string_lossy();
        // En la Papelera puede haber dos con el mismo nombre: vienen de carpetas distintas.
        let libre = (1..)
            .map(|n| match n {
                1 => Path::new(PAPELERA).join(&*nombre),
                n => Path::new(PAPELERA).join(format!("({n}) {nombre}")),
            })
            .find(|r| !r.exists());
        fs::rename(ruta, libre.unwrap_or_else(|| PathBuf::from(PAPELERA)))?;
        Ok(true)
    }
    fn abrir_papelera(&self) -> io::Result<()> {
        decir("abrir", PAPELERA);
        Ok(())
    }

    fn puede_ser_automatico(&self) -> bool {
        true
    }
    fn arranque(&self) -> Arranque {
        if self.sin_arranque.load(Relaxed) {
            Arranque::Inactivo
        } else {
            Arranque::Activo
        }
    }
    fn poner_arranque(&self, si: bool) -> io::Result<()> {
        self.sin_arranque.store(!si, Relaxed);
        Ok(())
    }
    fn hay_segundo_plano(&self) -> bool {
        self.cuidando.load(Relaxed)
    }
    fn iniciar_segundo_plano(&self) -> io::Result<()> {
        self.cuidando.store(true, Relaxed);
        Ok(())
    }
    fn avisar_segundo_plano(&self, pedido: &Pedido) -> io::Result<()> {
        if self.cuidando.load(Relaxed) {
            self.cuidador.dejar(pedido);
        }
        Ok(())
    }

    fn mostrar_ventana(&self, pedido: &Pedido) -> io::Result<()> {
        self.ventana.dejar(pedido);
        Ok(())
    }
    fn avisar_ventana(&self, pedido: &Pedido) -> io::Result<()> {
        self.ventana.dejar(pedido);
        Ok(())
    }

    fn menu_disponible(&self) -> bool {
        true
    }
    fn menu_activo(&self) -> bool {
        !self.sin_menu.load(Relaxed)
    }
    fn poner_menu(&self, si: bool) -> io::Result<()> {
        self.sin_menu.store(!si, Relaxed);
        Ok(())
    }
}
