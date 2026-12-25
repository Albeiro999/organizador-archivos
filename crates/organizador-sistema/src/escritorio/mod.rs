//! Integración con el escritorio: lo que hace un programa instalado además de mostrar su
//! ventana. La terminal no lo usa (feature `escritorio`).
//!
//! Lo que un sistema no tiene devuelve [`std::io::ErrorKind::Unsupported`], y el
//! `disponible()` de cada módulo dice si conviene ofrecerlo.
//!
//! En Windows todo lo que se anota queda en la parte del registro de esta persona, siempre
//! con el nombre `OrganizadorDeArchivos`. El desinstalador tiene que borrar:
//!
//! - `HKCU\Software\Classes\AppUserModelId\<Identidad::id>`
//! - `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, valor `OrganizadorDeArchivos`
//! - `HKCU\Software\Classes\Directory\shell\OrganizadorDeArchivos`
//! - `HKCU\Software\Classes\Directory\Background\shell\OrganizadorDeArchivos`

pub mod abrir;
pub mod inicio;
pub mod instancia;
pub mod menu;
pub mod pantalla;
pub mod papelera;
pub mod red;
#[cfg(windows)]
mod registro;
pub mod residente;
#[cfg(windows)]
mod win;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Con este nombre se anota el programa en el sistema. No es para mostrar.
#[cfg(windows)]
const CLAVE: &str = "OrganizadorDeArchivos";

/// Quién es el programa para el sistema.
#[derive(Debug, Clone, Copy)]
pub struct Identidad {
    /// Identificador fijo (`AppUserModelID`): une la ventana, los avisos y el acceso directo.
    pub id: &'static str,
    /// Nombre que ve la persona.
    pub nombre: &'static str,
    /// Ícono PNG cuadrado, incluido en el programa.
    pub icono_png: &'static [u8],
}

impl Identidad {
    /// Le dice al sistema quién es este proceso, para que agrupe sus ventanas y muestre sus
    /// avisos con nombre e ícono aunque no esté instalado. `datos`: dónde dejar el ícono.
    ///
    /// Hay que llamarla apenas arranca, antes de abrir ninguna ventana.
    pub fn registrar(&self, datos: &Path) -> io::Result<()> {
        // Primero lo que no necesita el disco: si no se puede escribir, igual queda.
        #[cfg(windows)]
        self.nombrar_proceso()?;
        let icono = self.guardar_icono(datos)?;
        #[cfg(windows)]
        self.anotar(&icono)?;
        let _ = icono;
        Ok(())
    }

    /// Deja el ícono en la carpeta de datos, si no estaba o cambió.
    fn guardar_icono(&self, datos: &Path) -> io::Result<PathBuf> {
        let ruta = datos.join("icono.png");
        if fs::read(&ruta).is_ok_and(|actual| actual == self.icono_png) {
            return Ok(ruta);
        }
        fs::create_dir_all(datos)?;
        // Con otro nombre primero: el sistema puede estar leyéndolo para un aviso.
        let temporal = datos.join(format!("icono.{}.tmp", std::process::id()));
        let r = fs::File::create(&temporal)
            .and_then(|mut f| f.write_all(self.icono_png))
            .and_then(|()| fs::rename(&temporal, &ruta));
        if r.is_err() {
            let _ = fs::remove_file(&temporal);
        }
        r.map(|()| ruta)
    }

    #[cfg(windows)]
    fn nombrar_proceso(&self) -> io::Result<()> {
        use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
        let id = win::ancho(self.id);
        // SAFETY: el texto termina en cero y Windows lo copia.
        win::comprobar(unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) })
    }

    /// Nombre e ícono de los avisos. Sin esto Windows no muestra los de un programa que no
    /// tiene acceso directo en el menú Inicio.
    #[cfg(windows)]
    fn anotar(&self, icono: &Path) -> io::Result<()> {
        let clave = format!(r"Software\Classes\AppUserModelId\{}", self.id);
        let icono = std::path::absolute(icono)?;
        for (valor, texto) in [
            ("DisplayName", self.nombre.as_ref()),
            ("IconUri", icono.as_os_str()),
        ] {
            // Se llama cada vez que arranca: solo escribe si cambió algo.
            if registro::leer_texto(&clave, valor)?.as_deref() != Some(texto) {
                registro::escribir_texto(&clave, valor, texto)?;
            }
        }
        Ok(())
    }
}

/// Ruta de este programa, para accesos directos y arranque.
pub fn este_programa() -> io::Result<PathBuf> {
    std::env::current_exe()
}

/// Un número que siempre es el mismo para el mismo texto, en cualquier versión del programa
/// (FNV-1a).
#[cfg(any(windows, test))]
fn huella(texto: &str) -> u64 {
    texto.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Si la línea de órdenes `orden` ejecuta el programa `exe`, y `exe` existe.
#[cfg(windows)]
fn ejecuta(orden: &std::ffi::OsStr, exe: &Path) -> bool {
    let orden = orden.to_string_lossy();
    let programa = match orden.trim_start().strip_prefix('"') {
        Some(resto) => resto.split('"').next(),
        None => orden.split_whitespace().next(),
    };
    // Windows no distingue mayúsculas en las rutas.
    programa.is_some_and(|p| p.to_lowercase() == exe.to_string_lossy().to_lowercase())
        && exe.exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    const YO: Identidad = Identidad {
        id: "Organizador.Pruebas",
        nombre: "Organizador de prueba",
        icono_png: b"no es un png, pero alcanza",
    };

    #[test]
    fn registrar_deja_el_icono_y_se_puede_repetir() {
        #[cfg(windows)]
        let _l = registro::Limpieza;
        let t = tempfile::tempdir().unwrap();
        let datos = t.path().join("datos nuevos");
        YO.registrar(&datos).unwrap();
        YO.registrar(&datos).unwrap();
        assert_eq!(fs::read(datos.join("icono.png")).unwrap(), YO.icono_png);
        assert_eq!(fs::read_dir(&datos).unwrap().count(), 1, "sin temporales");

        // Una versión nueva con otro ícono lo reemplaza.
        fs::write(datos.join("icono.png"), "el de antes").unwrap();
        YO.registrar(&datos).unwrap();
        assert_eq!(fs::read(datos.join("icono.png")).unwrap(), YO.icono_png);
    }

    /// Dos versiones distintas del programa tienen que llegar al mismo número.
    #[test]
    fn la_huella_es_estable() {
        assert_eq!(huella(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(huella("a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(huella("foobar"), 0x8594_4171_f739_67e8);
    }

    #[cfg(windows)]
    #[test]
    fn registrar_anota_nombre_e_icono() {
        let _l = registro::Limpieza;
        let t = tempfile::tempdir().unwrap();
        YO.registrar(t.path()).unwrap();
        let clave = r"Software\Classes\AppUserModelId\Organizador.Pruebas";
        let leer = |v| registro::leer_texto(clave, v).unwrap().unwrap();
        assert_eq!(leer("DisplayName"), YO.nombre);
        assert_eq!(Path::new(&leer("IconUri")), t.path().join("icono.png"));
    }

    #[cfg(windows)]
    #[test]
    fn reconoce_el_programa_de_una_orden() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("Mi Programa.exe");
        let si = |orden: String| ejecuta(orden.as_ref(), &exe);
        let ruta = exe.display().to_string();
        assert!(!si(format!("\"{ruta}\"")), "todavía no existe");
        fs::write(&exe, "").unwrap();
        assert!(si(format!("\"{ruta}\"")));
        assert!(si(format!("\"{}\" --algo", ruta.to_uppercase())));
        assert!(!si(format!("\"{ruta}2\" --algo")));
        assert!(!si(format!("{ruta} --algo")), "sin comillas se corta");
        assert!(!si(String::new()));
        assert!(!si("\"".into()));
    }
}
