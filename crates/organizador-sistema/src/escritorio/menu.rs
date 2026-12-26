//! La opción «Ordenar con Organizador» al hacer clic derecho en una carpeta.
//!
//! En Windows 11 aparece dentro de «Mostrar más opciones»: el menú nuevo solo admite
//! programas instalados con un paquete firmado.

use std::io;
use std::path::Path;

/// Si este sistema lo permite.
pub fn disponible() -> bool {
    cfg!(windows)
}

/// Si está puesta y apunta a `exe`.
pub fn activo(exe: &Path) -> bool {
    interno::activo(exe)
}

/// La agrega para esta persona. Al elegirla se ejecuta `exe "<carpeta>"`.
///
/// La carpeta llega terminada en `\.`, que es la misma carpeta: si no, la raíz de un disco
/// (`E:\`) llegaría mal, porque la barra final se come la comilla.
pub fn activar(exe: &Path, texto: &str) -> io::Result<()> {
    interno::activar(exe, texto)
}

/// La quita.
pub fn desactivar() -> io::Result<()> {
    interno::desactivar()
}

#[cfg(windows)]
mod interno {
    use super::super::{ejecuta, registro, CLAVE};
    use super::{io, Path};
    use std::ffi::OsString;
    use std::ptr;
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

    /// Clic derecho sobre una carpeta, y en el fondo de una carpeta abierta (que es también
    /// el del escritorio).
    pub const LUGARES: [&str; 2] = [
        r"Software\Classes\Directory\shell",
        r"Software\Classes\Directory\Background\shell",
    ];

    pub fn activo(exe: &Path) -> bool {
        LUGARES.iter().all(|lugar| {
            registro::leer_texto(&format!(r"{lugar}\{CLAVE}\command"), "")
                .is_ok_and(|orden| orden.is_some_and(|o| ejecuta(&o, exe)))
        })
    }

    pub fn activar(exe: &Path, texto: &str) -> io::Result<()> {
        let citado = |despues: &str| {
            let mut s = OsString::from("\"");
            s.push(exe);
            s.push("\"");
            s.push(despues);
            s
        };
        let r = LUGARES.iter().try_for_each(|lugar| {
            let clave = format!(r"{lugar}\{CLAVE}");
            registro::escribir_texto(&clave, "", texto)?;
            registro::escribir_texto(&clave, "Icon", citado(",0"))?;
            registro::escribir_texto(&format!(r"{clave}\command"), "", citado(r#" "%V\.""#))
        });
        if r.is_err() {
            // A medias no sirve.
            let _ = desactivar();
        }
        avisar_al_explorador();
        r
    }

    pub fn desactivar() -> io::Result<()> {
        // Se intentan las dos aunque falle la primera.
        let r = LUGARES.map(|lugar| registro::borrar_clave(&format!(r"{lugar}\{CLAVE}")));
        avisar_al_explorador();
        r.into_iter().collect()
    }

    fn avisar_al_explorador() {
        // SAFETY: con SHCNE_ASSOCCHANGED los dos últimos parámetros tienen que ser nulos.
        unsafe {
            SHChangeNotify(
                SHCNE_ASSOCCHANGED as i32,
                SHCNF_IDLIST,
                ptr::null(),
                ptr::null(),
            );
        }
    }
}

#[cfg(not(windows))]
mod interno {
    use super::{io, Path};

    pub fn activo(_exe: &Path) -> bool {
        false
    }

    pub fn activar(_exe: &Path, _texto: &str) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub fn desactivar() -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn se_agrega_y_se_quita() {
        use super::super::{registro, CLAVE};
        let _l = registro::Limpieza;
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("Organizador, de & archivos ñ.exe");
        std::fs::write(&exe, "").unwrap();
        assert!(!activo(&exe));
        activar(&exe, "Ordenar con Organizador").unwrap();
        assert!(activo(&exe));
        assert!(!activo(&t.path().join("otro.exe")));
        for lugar in interno::LUGARES {
            let leer = |c: &str, v: &str| {
                registro::leer_texto(&format!(r"{lugar}\{CLAVE}{c}"), v)
                    .unwrap()
                    .unwrap()
                    .into_string()
                    .unwrap()
            };
            assert_eq!(leer("", ""), "Ordenar con Organizador");
            assert_eq!(leer("", "Icon"), format!("\"{}\",0", exe.display()));
            assert_eq!(
                leer(r"\command", ""),
                format!(r#""{}" "%V\.""#, exe.display())
            );
        }
        // Se quitó a mano una de las dos: ya no está del todo.
        registro::borrar_clave(&format!(r"{}\{CLAVE}", interno::LUGARES[1])).unwrap();
        assert!(!activo(&exe));

        desactivar().unwrap();
        desactivar().unwrap();
        for lugar in interno::LUGARES {
            let clave = format!(r"{lugar}\{CLAVE}");
            assert_eq!(registro::leer_texto(&clave, "").unwrap(), None);
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn en_otros_sistemas_no_se_ofrece() {
        assert!(!disponible());
        let e = activar(Path::new("/bin/o"), "Ordenar").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::Unsupported);
        assert!(!activo(Path::new("/bin/o")));
        desactivar().unwrap();
    }
}
