//! Lo que la ventana le pide al sistema operativo. Está detrás de un trait para poder probar
//! la ventana sin tocar la computadora de nadie.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use organizador_core::lugares::{self, Lugar};
pub use organizador_sistema::escritorio::inicio::Arranque;
use organizador_sistema::escritorio::instancia::{self, Papel};
use organizador_sistema::escritorio::{abrir, inicio, menu, papelera, red, residente, Identidad};
use organizador_sistema::reloj;

use crate::argumentos;
use crate::pedidos::Pedido;

/// Quién es el programa para el sistema. El instalador usa los mismos valores.
pub const IDENTIDAD: Identidad = Identidad {
    id: "OrganizadorDeArchivos.App",
    nombre: "Organizador de archivos",
    icono_png: include_bytes!("../assets/icono-256.png"),
};

/// Con qué argumento arranca el proceso que cuida las carpetas.
pub const SEGUNDO_PLANO: &str = "--segundo-plano";

/// Lo que se lee al hacer clic derecho en una carpeta.
const TEXTO_DEL_MENU: &str = "Ordenar con Organizador";

/// Todo lo que se le puede pedir.
pub trait Sistema: Send + Sync {
    /// Descargas, Escritorio, Documentos...
    fn conocidos(&self) -> Vec<Lugar>;
    /// Abre una carpeta o un archivo.
    fn abrir(&self, ruta: &Path) -> io::Result<()>;
    /// Abre la carpeta que contiene a `ruta` y lo deja seleccionado.
    fn mostrar_en_carpeta(&self, ruta: &Path) -> io::Result<()>;
    /// Abre una página en el navegador.
    fn abrir_enlace(&self, url: &str) -> io::Result<()>;
    /// Lee una página de internet.
    fn leer_de_internet(&self, servidor: &str, ruta: &str) -> io::Result<String>;

    /// Si hay una Papelera que se pueda usar.
    fn hay_papelera(&self) -> bool;
    /// Manda un archivo a la Papelera. Si no puede, lo deja donde está. Devuelve `false` si no
    /// entraba y la persona le dijo a Windows que lo borrara.
    fn mandar_a_la_papelera(&self, ruta: &Path) -> io::Result<bool>;
    /// La abre.
    fn abrir_papelera(&self) -> io::Result<()>;

    /// Hace cuánto está encendida la computadora, si se puede saber.
    fn encendida_hace(&self) -> Option<Duration> {
        None
    }

    /// Si acá se pueden cuidar carpetas con la ventana cerrada.
    fn puede_ser_automatico(&self) -> bool;
    /// Si el proceso que las cuida arranca con la sesión.
    fn arranque(&self) -> Arranque;
    /// Hace que arranque con la sesión, o que no.
    fn poner_arranque(&self, si: bool) -> io::Result<()>;
    /// Si ese proceso está andando.
    fn hay_segundo_plano(&self) -> bool;
    /// Lo pone a andar.
    fn iniciar_segundo_plano(&self) -> io::Result<()>;
    /// Le manda un mensaje. Si no está andando, no pasa nada.
    fn avisar_segundo_plano(&self, pedido: &Pedido) -> io::Result<()>;

    /// Muestra la ventana y le pasa un pedido. Si no está abierta, la abre.
    fn mostrar_ventana(&self, pedido: &Pedido) -> io::Result<()>;
    /// Le manda un mensaje a la ventana. Si no está abierta, no pasa nada.
    fn avisar_ventana(&self, pedido: &Pedido) -> io::Result<()>;

    /// Si se puede agregar una opción al menú del clic derecho.
    fn menu_disponible(&self) -> bool;
    /// Si está puesta.
    fn menu_activo(&self) -> bool;
    /// La pone o la saca.
    fn poner_menu(&self, si: bool) -> io::Result<()>;
}

/// El sistema de verdad.
pub struct Escritorio {
    datos: PathBuf,
    exe: PathBuf,
}

impl Escritorio {
    /// `datos`: la carpeta de datos del programa.
    pub fn nuevo(datos: PathBuf) -> Self {
        Escritorio {
            datos,
            exe: organizador_sistema::escritorio::este_programa().unwrap_or_default(),
        }
    }
}

impl Escritorio {
    /// Abre otra vez este programa.
    fn otro_proceso(
        &self,
        argumentos: impl IntoIterator<Item = std::ffi::OsString>,
    ) -> io::Result<()> {
        let mut c = std::process::Command::new(&self.exe);
        // Con la carpeta del programa como actual, no se queda agarrado a otra (por ejemplo,
        // la de un pendrive que después no se podría sacar).
        if let Some(d) = self.exe.parent() {
            c.current_dir(d);
        }
        c.args(argumentos)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
    }

    /// Le manda un pedido a otro proceso del programa, si está.
    fn avisar(&self, papel: Papel, pedido: &Pedido) -> io::Result<()> {
        if instancia::hay(&self.datos, papel) {
            instancia::enviar(&self.datos, papel, &pedido.a_texto())?;
        }
        Ok(())
    }
}

impl Sistema for Escritorio {
    fn conocidos(&self) -> Vec<Lugar> {
        lugares::conocidos()
    }

    fn abrir(&self, ruta: &Path) -> io::Result<()> {
        abrir::abrir(ruta)
    }

    fn mostrar_en_carpeta(&self, ruta: &Path) -> io::Result<()> {
        abrir::mostrar_en_carpeta(ruta)
    }

    fn abrir_enlace(&self, url: &str) -> io::Result<()> {
        abrir::abrir_enlace(url)
    }

    fn leer_de_internet(&self, servidor: &str, ruta: &str) -> io::Result<String> {
        red::leer(servidor, ruta, 512 * 1024, Duration::from_secs(20))
    }

    fn hay_papelera(&self) -> bool {
        papelera::disponible()
    }

    fn mandar_a_la_papelera(&self, ruta: &Path) -> io::Result<bool> {
        papelera::mandar(ruta)
    }

    fn abrir_papelera(&self) -> io::Result<()> {
        abrir::abrir_papelera()
    }

    fn encendida_hace(&self) -> Option<Duration> {
        reloj::encendida_hace()
    }

    fn puede_ser_automatico(&self) -> bool {
        residente::disponible() && inicio::disponible()
    }

    fn arranque(&self) -> Arranque {
        inicio::estado(&self.exe)
    }

    fn poner_arranque(&self, si: bool) -> io::Result<()> {
        if si {
            inicio::activar(&self.exe, SEGUNDO_PLANO)
        } else {
            inicio::desactivar()
        }
    }

    fn hay_segundo_plano(&self) -> bool {
        instancia::hay(&self.datos, Papel::SegundoPlano)
    }

    fn iniciar_segundo_plano(&self) -> io::Result<()> {
        self.otro_proceso([SEGUNDO_PLANO.into()])
    }

    fn avisar_segundo_plano(&self, pedido: &Pedido) -> io::Result<()> {
        self.avisar(Papel::SegundoPlano, pedido)
    }

    fn mostrar_ventana(&self, pedido: &Pedido) -> io::Result<()> {
        // Si se estaba cerrando, hay que abrir otra.
        let espera = Duration::from_secs(3);
        let texto = pedido.a_texto();
        if instancia::hay(&self.datos, Papel::Ventana)
            && instancia::enviar_y_esperar(&self.datos, Papel::Ventana, &texto, espera)?
        {
            return Ok(());
        }
        self.otro_proceso(argumentos::para(pedido))
    }

    fn avisar_ventana(&self, pedido: &Pedido) -> io::Result<()> {
        self.avisar(Papel::Ventana, pedido)
    }

    fn menu_disponible(&self) -> bool {
        menu::disponible()
    }

    fn menu_activo(&self) -> bool {
        menu::activo(&self.exe)
    }

    fn poner_menu(&self, si: bool) -> io::Result<()> {
        if si {
            menu::activar(&self.exe, TEXTO_DEL_MENU)
        } else {
            menu::desactivar()
        }
    }
}

/// Un sistema de mentira que anota lo que le piden.
#[cfg(test)]
pub mod prueba {
    use super::*;
    use std::sync::Mutex;

    /// Ver [`prueba`](self).
    #[derive(Default)]
    pub struct DeMentira {
        /// Carpetas conocidas.
        pub conocidos: Vec<Lugar>,
        /// Lo que se le pidió, en orden.
        pub pedidos: Mutex<Vec<String>>,
        /// Lo que contesta internet.
        pub internet: Mutex<Option<String>>,
        /// Arranque, segundo plano y menú.
        pub encendidos: Mutex<(bool, bool, bool)>,
        /// No tiene Papelera.
        pub sin_papelera: bool,
        /// Lo que decía cada archivo que se mandó ahí.
        pub papelera: Mutex<Vec<String>>,
    }

    impl DeMentira {
        fn anotar(&self, t: String) {
            if let Ok(mut p) = self.pedidos.lock() {
                p.push(t);
            }
        }

        /// Lo que se le pidió desde la última vez que se preguntó.
        pub fn tomar(&self) -> Vec<String> {
            self.pedidos
                .lock()
                .map(|mut p| std::mem::take(&mut *p))
                .unwrap_or_default()
        }

        /// Lo primero que se le pidió que empiece así. Lo que vino después queda para la próxima.
        pub fn tomar_uno(&self, que: &str) -> Option<String> {
            let mut p = self.pedidos.lock().ok()?;
            let i = p.iter().position(|p| p.starts_with(que))?;
            let mut hasta_ese: Vec<String> = p.drain(..=i).collect();
            hasta_ese.pop()
        }

        fn estado(&self) -> (bool, bool, bool) {
            self.encendidos.lock().map(|e| *e).unwrap_or_default()
        }
    }

    impl Sistema for DeMentira {
        fn conocidos(&self) -> Vec<Lugar> {
            self.conocidos.clone()
        }
        fn abrir(&self, ruta: &Path) -> io::Result<()> {
            self.anotar(format!("abrir {}", ruta.display()));
            Ok(())
        }
        fn mostrar_en_carpeta(&self, ruta: &Path) -> io::Result<()> {
            self.anotar(format!("mostrar {}", ruta.display()));
            Ok(())
        }
        fn abrir_enlace(&self, url: &str) -> io::Result<()> {
            self.anotar(format!("enlace {url}"));
            Ok(())
        }
        fn leer_de_internet(&self, servidor: &str, ruta: &str) -> io::Result<String> {
            self.anotar(format!("leer {servidor}{ruta}"));
            self.internet
                .lock()
                .ok()
                .and_then(|i| i.clone())
                .ok_or_else(|| io::ErrorKind::NotConnected.into())
        }
        fn hay_papelera(&self) -> bool {
            !self.sin_papelera
        }
        fn mandar_a_la_papelera(&self, ruta: &Path) -> io::Result<bool> {
            self.anotar(format!("papelera {}", ruta.display()));
            let texto = std::fs::read_to_string(ruta)?;
            std::fs::remove_file(ruta)?;
            if let Ok(mut p) = self.papelera.lock() {
                p.push(texto);
            }
            Ok(true)
        }
        fn abrir_papelera(&self) -> io::Result<()> {
            self.anotar("abrir la papelera".into());
            Ok(())
        }
        fn puede_ser_automatico(&self) -> bool {
            true
        }
        fn arranque(&self) -> Arranque {
            if self.estado().0 {
                Arranque::Activo
            } else {
                Arranque::Inactivo
            }
        }
        fn poner_arranque(&self, si: bool) -> io::Result<()> {
            self.anotar(format!("arranque {si}"));
            if let Ok(mut e) = self.encendidos.lock() {
                e.0 = si;
            }
            Ok(())
        }
        fn hay_segundo_plano(&self) -> bool {
            self.estado().1
        }
        fn iniciar_segundo_plano(&self) -> io::Result<()> {
            self.anotar("iniciar".into());
            if let Ok(mut e) = self.encendidos.lock() {
                e.1 = true;
            }
            Ok(())
        }
        fn avisar_segundo_plano(&self, pedido: &Pedido) -> io::Result<()> {
            if self.estado().1 {
                self.anotar(format!("avisar {pedido:?}"));
            }
            Ok(())
        }
        fn mostrar_ventana(&self, pedido: &Pedido) -> io::Result<()> {
            self.anotar(format!("mostrar ventana {pedido:?}"));
            Ok(())
        }
        fn avisar_ventana(&self, pedido: &Pedido) -> io::Result<()> {
            self.anotar(format!("ventana {pedido:?}"));
            Ok(())
        }
        fn menu_disponible(&self) -> bool {
            true
        }
        fn menu_activo(&self) -> bool {
            self.estado().2
        }
        fn poner_menu(&self, si: bool) -> io::Result<()> {
            self.anotar(format!("menú {si}"));
            if let Ok(mut e) = self.encendidos.lock() {
                e.2 = si;
            }
            Ok(())
        }
    }
}
