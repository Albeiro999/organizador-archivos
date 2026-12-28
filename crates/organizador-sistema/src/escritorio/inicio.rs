//! Arrancar junto con la sesión.

use std::io;
use std::path::Path;

/// Si este sistema lo permite.
pub fn disponible() -> bool {
    interno::DISPONIBLE
}

/// Cómo está.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arranque {
    /// Va a arrancar con la sesión.
    Activo,
    /// No está configurado (o apunta a un programa que ya no existe).
    Inactivo,
    /// Está configurado, pero la persona lo deshabilitó desde el Administrador de tareas:
    /// solo ella lo puede volver a habilitar.
    Deshabilitado,
}

/// Cómo está ahora para el programa `exe`. Si lo que arranca es otra copia del programa, para
/// esta es [`Arranque::Inactivo`].
pub fn estado(exe: &Path) -> Arranque {
    interno::estado(exe)
}

/// Hace que `exe argumentos` arranque con la sesión de esta persona. `argumentos` va tal cual,
/// ya con comillas si hacen falta.
///
/// En Windows, si la persona lo había deshabilitado, sigue deshabilitado: conviene mirar
/// [`estado`] después. Falla si la orden completa pasa de los 260 caracteres que admite.
pub fn activar(exe: &Path, argumentos: &str) -> io::Result<()> {
    interno::activar(exe, argumentos)
}

/// Lo deja sin efecto.
pub fn desactivar() -> io::Result<()> {
    interno::desactivar()
}

#[cfg(windows)]
mod interno {
    use super::super::{ejecuta, registro, CLAVE};
    use super::{io, Arranque, Path};
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStrExt;

    pub const DISPONIBLE: bool = true;

    pub const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// Donde el Administrador de tareas y Configuración anotan lo que la persona deshabilitó.
    /// Es de ellos: acá solo se lee.
    pub const APROBADOS: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

    /// Lo que admite Windows en esa clave.
    const MAXIMO: usize = 260;

    pub fn estado(exe: &Path) -> Arranque {
        match registro::leer_texto(RUN, CLAVE) {
            Ok(Some(orden)) if ejecuta(&orden, exe) => {}
            _ => return Arranque::Inactivo,
        }
        // El primer byte es par si está habilitado e impar si no. Sin nada anotado, lo está.
        match registro::leer_bytes(APROBADOS, CLAVE) {
            Ok(Some(datos)) if datos.first().is_some_and(|b| b % 2 == 1) => Arranque::Deshabilitado,
            _ => Arranque::Activo,
        }
    }

    pub fn activar(exe: &Path, argumentos: &str) -> io::Result<()> {
        let mut orden = OsString::from("\"");
        orden.push(exe);
        orden.push("\"");
        if !argumentos.is_empty() {
            orden.push(" ");
            orden.push(argumentos);
        }
        if orden.encode_wide().count() > MAXIMO {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "la carpeta del programa tiene un nombre demasiado largo para arrancar con \
                 Windows",
            ));
        }
        registro::escribir_texto(RUN, CLAVE, orden)
    }

    pub fn desactivar() -> io::Result<()> {
        registro::borrar_valor(RUN, CLAVE)
    }
}

/// Los escritorios de Linux arrancan lo que haya en `~/.config/autostart`.
#[cfg(all(unix, not(target_os = "macos")))]
mod interno {
    use super::{io, Arranque, Path};
    use std::env;
    use std::fs;
    use std::path::PathBuf;

    pub const DISPONIBLE: bool = true;

    const ARCHIVO: &str = "organizador-de-archivos.desktop";

    pub fn estado(exe: &Path) -> Arranque {
        carpeta().map_or(Arranque::Inactivo, |c| estado_en(&c, exe))
    }

    pub fn activar(exe: &Path, argumentos: &str) -> io::Result<()> {
        activar_en(&carpeta()?, exe, argumentos)
    }

    pub fn desactivar() -> io::Result<()> {
        desactivar_en(&carpeta()?)
    }

    fn carpeta() -> io::Result<PathBuf> {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::home_dir().map(|h| h.join(".config")))
            .map(|c| c.join("autostart"))
            .ok_or_else(|| io::Error::other("no se pudo determinar la carpeta personal"))
    }

    pub fn estado_en(carpeta: &Path, exe: &Path) -> Arranque {
        let (Ok(texto), Ok(programa)) = (fs::read_to_string(carpeta.join(ARCHIVO)), citar(exe))
        else {
            return Arranque::Inactivo;
        };
        let clave = |k: &str| {
            texto
                .lines()
                .filter_map(|l| l.split_once('='))
                .find(|(c, _)| c.trim() == k)
                .map(|(_, v)| v.trim())
        };
        let es_este = clave("Exec")
            .and_then(|orden| orden.strip_prefix(&programa))
            .is_some_and(|resto| resto.is_empty() || resto.starts_with(' '));
        if !es_este || !exe.exists() {
            Arranque::Inactivo
        } else if clave("Hidden") == Some("true")
            || clave("X-GNOME-Autostart-enabled") == Some("false")
        {
            Arranque::Deshabilitado
        } else {
            Arranque::Activo
        }
    }

    pub fn activar_en(carpeta: &Path, exe: &Path, argumentos: &str) -> io::Result<()> {
        let mut orden = citar(exe)?;
        if !argumentos.is_empty() {
            orden.push(' ');
            orden.push_str(&escapar(&argumentos.replace('%', "%%")));
        }
        let texto = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=Organizador de archivos\n\
             Exec={orden}\n\
             Terminal=false\n\
             X-GNOME-Autostart-enabled=true\n"
        );
        fs::create_dir_all(carpeta)?;
        fs::write(carpeta.join(ARCHIVO), texto)
    }

    pub fn desactivar_en(carpeta: &Path) -> io::Result<()> {
        match fs::remove_file(carpeta.join(ARCHIVO)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// Un argumento de `Exec`: entre comillas, con sus símbolos especiales escapados y `%`
    /// repetido.
    fn citar(exe: &Path) -> io::Result<String> {
        let ruta = exe.to_str().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "la ruta del programa tiene caracteres que no se pueden guardar",
            )
        })?;
        let mut s = String::from("\"");
        for c in ruta.chars() {
            match c {
                '"' | '`' | '$' | '\\' => s.extend(['\\', c]),
                '%' => s.push_str("%%"),
                c => s.push(c),
            }
        }
        s.push('"');
        Ok(escapar(&s))
    }

    /// Escapes comunes a cualquier valor de un `.desktop`; van aparte de los de arriba.
    fn escapar(s: &str) -> String {
        s.replace('\\', r"\\")
            .replace('\n', r"\n")
            .replace('\r', r"\r")
            .replace('\t', r"\t")
    }
}

#[cfg(any(target_os = "macos", target_family = "wasm"))]
mod interno {
    use super::{io, Arranque, Path};

    pub const DISPONIBLE: bool = false;

    pub fn estado(_exe: &Path) -> Arranque {
        Arranque::Inactivo
    }

    pub fn activar(_exe: &Path, _argumentos: &str) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub fn desactivar() -> io::Result<()> {
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::super::{registro, CLAVE};
    use super::*;
    use std::fs;

    fn programa(nombre: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join(nombre);
        fs::write(&exe, "").unwrap();
        (t, exe)
    }

    fn marcar(primero: u8) {
        let mut datos = [0u8; 12];
        datos[0] = primero;
        registro::escribir_bytes(interno::APROBADOS, CLAVE, &datos).unwrap();
    }

    #[test]
    fn se_activa_y_se_desactiva() {
        let _l = registro::Limpieza;
        let (t, exe) = programa("Organizador, de & archivos ñ.exe");
        assert_eq!(estado(&exe), Arranque::Inactivo);
        activar(&exe, "--segundo-plano").unwrap();
        assert_eq!(estado(&exe), Arranque::Activo);
        let orden = registro::leer_texto(interno::RUN, CLAVE).unwrap().unwrap();
        assert_eq!(
            orden.to_string_lossy(),
            format!("\"{}\" --segundo-plano", exe.display())
        );
        activar(&exe, "").unwrap();
        let orden = registro::leer_texto(interno::RUN, CLAVE).unwrap().unwrap();
        assert_eq!(orden.to_string_lossy(), format!("\"{}\"", exe.display()));

        // La que arranca es otra copia del programa.
        let copia = t.path().join("copia.exe");
        fs::write(&copia, "").unwrap();
        assert_eq!(estado(&copia), Arranque::Inactivo);

        fs::remove_file(&exe).unwrap();
        assert_eq!(estado(&exe), Arranque::Inactivo, "ya no existe");
        desactivar().unwrap();
        desactivar().unwrap();
        assert_eq!(registro::leer_texto(interno::RUN, CLAVE).unwrap(), None);
    }

    #[test]
    fn respeta_lo_que_se_deshabilito_en_el_administrador_de_tareas() {
        let _l = registro::Limpieza;
        let (_t, exe) = programa("o.exe");
        activar(&exe, "").unwrap();
        for (byte, esperado) in [
            (2, Arranque::Activo),
            (3, Arranque::Deshabilitado),
            (6, Arranque::Activo),
            (7, Arranque::Deshabilitado),
        ] {
            marcar(byte);
            assert_eq!(estado(&exe), esperado, "{byte}");
        }
        activar(&exe, "").unwrap();
        assert_eq!(estado(&exe), Arranque::Deshabilitado, "activar no lo pisa");
        desactivar().unwrap();
        assert_eq!(estado(&exe), Arranque::Inactivo);
    }

    #[test]
    fn avisa_si_la_orden_no_entra() {
        let _l = registro::Limpieza;
        let largo = |n: usize| std::path::PathBuf::from(format!(r"C:\{}.exe", "x".repeat(n - 7)));
        activar(&largo(258), "").unwrap();
        let e = activar(&largo(259), "").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
        assert!(activar(&largo(258), "-a").is_err());
    }
}

#[cfg(all(test, unix, not(target_os = "macos")))]
mod tests {
    use super::interno::{activar_en, desactivar_en, estado_en};
    use super::*;
    use std::fs;

    #[test]
    fn se_activa_y_se_desactiva() {
        let t = tempfile::tempdir().unwrap();
        let carpeta = t.path().join("autostart");
        for nombre in ["organizador", "con espacios, ñ y 100% \"$HOME\" `a` \\b"] {
            let exe = t.path().join(nombre);
            assert_eq!(estado_en(&carpeta, &exe), Arranque::Inactivo);
            activar_en(&carpeta, &exe, "--segundo-plano").unwrap();
            assert_eq!(estado_en(&carpeta, &exe), Arranque::Inactivo, "no existe");
            fs::write(&exe, "").unwrap();
            assert_eq!(estado_en(&carpeta, &exe), Arranque::Activo);
            assert_eq!(
                estado_en(&carpeta, &t.path().join("otro")),
                Arranque::Inactivo
            );
        }
        desactivar_en(&carpeta).unwrap();
        desactivar_en(&carpeta).unwrap();
        assert_eq!(fs::read_dir(&carpeta).unwrap().count(), 0);
    }

    #[test]
    fn la_orden_queda_bien_citada() {
        let t = tempfile::tempdir().unwrap();
        let orden = |exe: &str, args: &str| {
            activar_en(t.path(), Path::new(exe), args).unwrap();
            let archivo = fs::read_dir(t.path()).unwrap().next().unwrap().unwrap();
            let texto = fs::read_to_string(archivo.path()).unwrap();
            let linea = texto.lines().find(|l| l.starts_with("Exec=")).unwrap();
            linea.to_string()
        };
        assert_eq!(orden("/opt/a b/o", "--x"), "Exec=\"/opt/a b/o\" --x");
        assert_eq!(orden("/50%/o", ""), "Exec=\"/50%%/o\"");
        // Un `$` lleva una barra por las comillas, y esa barra se duplica por ser un valor.
        assert_eq!(orden("/a$b/o", ""), "Exec=\"/a\\\\$b/o\"");
        assert_eq!(orden("/a\\b/o", ""), "Exec=\"/a\\\\\\\\b/o\"");
    }

    #[test]
    fn respeta_lo_que_se_deshabilito() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("o");
        fs::write(&exe, "").unwrap();
        let carpeta = t.path().join("autostart");
        activar_en(&carpeta, &exe, "").unwrap();
        let archivo = fs::read_dir(&carpeta).unwrap().next().unwrap().unwrap();
        let texto = fs::read_to_string(archivo.path()).unwrap();

        let apagado = texto.replace("enabled=true", "enabled=false");
        fs::write(archivo.path(), &apagado).unwrap();
        assert_eq!(estado_en(&carpeta, &exe), Arranque::Deshabilitado);
        fs::write(archivo.path(), format!("{texto}Hidden=true\n")).unwrap();
        assert_eq!(estado_en(&carpeta, &exe), Arranque::Deshabilitado);

        activar_en(&carpeta, &exe, "").unwrap();
        assert_eq!(estado_en(&carpeta, &exe), Arranque::Activo);
    }
}
