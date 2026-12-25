//! Abrir carpetas, archivos y páginas con el programa que corresponda.

use std::io;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

/// Cuánto esperar para saber si salió bien. Lo que tarde más sigue abriéndose solo, sin
/// trabar la ventana.
const ESPERA: Duration = Duration::from_secs(2);

/// Abre una carpeta o un archivo como si la persona le hiciera doble clic.
pub fn abrir(ruta: &Path) -> io::Result<()> {
    let ruta = existente(ruta)?;
    en_otro_hilo(move || interno::abrir(&ruta))
}

/// Abre la carpeta que contiene a `ruta` y lo deja seleccionado (en Linux, solo la abre).
pub fn mostrar_en_carpeta(ruta: &Path) -> io::Result<()> {
    let ruta = existente(ruta)?;
    en_otro_hilo(move || interno::mostrar_en_carpeta(&ruta))
}

/// Abre una dirección en el navegador. Solo acepta `https://`.
pub fn abrir_enlace(url: &str) -> io::Result<()> {
    if !es_enlace(url) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "solo se abren direcciones https://",
        ));
    }
    let url = url.to_string();
    en_otro_hilo(move || interno::abrir_enlace(&url))
}

/// La ruta completa, si hay algo ahí.
fn existente(ruta: &Path) -> io::Result<std::path::PathBuf> {
    // Sin seguir enlaces: un acceso roto también se puede mostrar.
    crate::archivos::ruta_extendida(ruta).symlink_metadata()?;
    std::path::absolute(ruta)
}

/// Hay navegadores que reciben la dirección en una orden mal citada: nada que pueda cortarla
/// o agregarle opciones.
fn es_enlace(url: &str) -> bool {
    let Some(resto) = url.strip_prefix("https://") else {
        return false;
    };
    resto.starts_with(|c: char| c.is_ascii_alphanumeric())
        && resto
            .chars()
            .all(|c| c.is_ascii_graphic() && !r#""'<>\^`{|}"#.contains(c))
}

/// Abrir algo puede tardar (un disco de red, un programa pesado): se hace aparte y se espera
/// solo un rato para poder contar si falló.
fn en_otro_hilo(f: impl FnOnce() -> io::Result<()> + Send + 'static) -> io::Result<()> {
    let (listo, resultado) = mpsc::channel();
    std::thread::Builder::new()
        .name("abrir".into())
        .spawn(move || {
            let _ = listo.send(f());
        })?;
    match resultado.recv_timeout(ESPERA) {
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(io::Error::other("no se pudo abrir")),
        Err(mpsc::RecvTimeoutError::Timeout) => Ok(()),
        Ok(r) => r,
    }
}

#[cfg(windows)]
mod interno {
    use super::super::win::{ancho, comprobar, sin_prefijo};
    use super::{io, Path};
    use crate::archivos::ruta_extendida;
    use std::ffi::{OsStr, OsString};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::PathBuf;
    use std::{mem, ptr};
    use windows_sys::Win32::Foundation::{ERROR_FILENAME_EXCED_RANGE, MAX_PATH};
    use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
        COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::UI::Shell::{
        SHOpenFolderAndSelectItems, SHParseDisplayName, ShellExecuteExW, SEE_MASK_FLAG_NO_UI,
        SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    pub fn abrir(ruta: &Path) -> io::Result<()> {
        let mut que = corta(ruta)?;
        if ruta_extendida(ruta).is_dir() {
            // Sin la barra final, al lado de «Fotos.exe» la carpeta «Fotos» abre el programa.
            que.push("");
        }
        ejecutar(que.as_os_str()).map_err(|e| {
            // Con los programas no alcanza el nombre corto, y el error que da no dice nada.
            if entra(&sin_prefijo(ruta)) {
                e
            } else {
                demasiado_larga()
            }
        })
    }

    pub fn mostrar_en_carpeta(ruta: &Path) -> io::Result<()> {
        let nombre = ancho(corta(ruta)?);
        let _com = Com::iniciar();
        let mut lista = ptr::null_mut();
        // SAFETY: el nombre termina en cero y `lista` recibe algo que se libera abajo.
        comprobar(unsafe {
            SHParseDisplayName(
                nombre.as_ptr(),
                ptr::null_mut(),
                &mut lista,
                0,
                ptr::null_mut(),
            )
        })?;
        // SAFETY: `lista` es válida. Sin elementos aparte, el que se selecciona es ella misma.
        let r = unsafe { SHOpenFolderAndSelectItems(lista, 0, ptr::null(), 0) };
        // SAFETY: la pidió SHParseDisplayName y ya no se usa.
        unsafe { CoTaskMemFree(lista.cast()) };
        comprobar(r)
    }

    pub fn abrir_enlace(url: &str) -> io::Result<()> {
        ejecutar(url.as_ref())
    }

    fn ejecutar(que: &OsStr) -> io::Result<()> {
        let _com = Com::iniciar();
        let que = ancho(que);
        let mut pedido = SHELLEXECUTEINFOW {
            cbSize: mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            // Los errores los cuenta la ventana, y este hilo termina enseguida.
            fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
            lpFile: que.as_ptr(),
            nShow: SW_SHOWNORMAL,
            // SAFETY: es una estructura de C, donde cero quiere decir «sin esto».
            ..unsafe { mem::zeroed() }
        };
        // SAFETY: `pedido` tiene su tamaño, y el texto termina en cero y vive hasta el final.
        if unsafe { ShellExecuteExW(&mut pedido) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// El Explorador no entiende `\\?\` ni rutas de más de 260 letras. A esas se las nombra
    /// con sus nombres cortos (`DOCUME~1`), si el disco los guarda.
    fn corta(ruta: &Path) -> io::Result<PathBuf> {
        let comun = sin_prefijo(ruta);
        if entra(&comun) {
            return Ok(comun);
        }
        let larga = ancho(ruta_extendida(ruta));
        let mut salida = vec![0u16; larga.len()];
        // SAFETY: la ruta termina en cero y se dice cuánto entra en `salida`.
        let n =
            unsafe { GetShortPathNameW(larga.as_ptr(), salida.as_mut_ptr(), salida.len() as u32) }
                as usize;
        // Cero es una falla; más de lo que entra, que no entró.
        let corta = sin_prefijo(Path::new(&OsString::from_wide(
            salida.get(..n).unwrap_or_default(),
        )));
        if n == 0 || !entra(&corta) || corta.as_os_str().is_empty() {
            return Err(demasiado_larga());
        }
        Ok(corta)
    }

    /// Con lugar para el cero y para una barra al final.
    fn entra(ruta: &Path) -> bool {
        ruta.as_os_str().encode_wide().count() + 2 <= MAX_PATH as usize
    }

    fn demasiado_larga() -> io::Error {
        io::Error::from_raw_os_error(ERROR_FILENAME_EXCED_RANGE as i32)
    }

    /// COM iniciado en este hilo, como lo necesitan las extensiones del Explorador.
    struct Com;

    impl Com {
        fn iniciar() -> Option<Com> {
            let modo = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
            // SAFETY: el hilo es nuestro y termina después de soltar esto.
            let hr = unsafe { CoInitializeEx(ptr::null(), modo as u32) };
            (hr >= 0).then_some(Com)
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            // SAFETY: corresponde a un CoInitializeEx que salió bien en este mismo hilo.
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(unix)]
mod interno {
    use super::{io, Path};
    use std::ffi::OsStr;
    use std::process::{Command, Stdio};

    const PROGRAMA: &str = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };

    pub fn abrir(ruta: &Path) -> io::Result<()> {
        lanzar(&[ruta.as_os_str()])
    }

    pub fn mostrar_en_carpeta(ruta: &Path) -> io::Result<()> {
        if cfg!(target_os = "macos") {
            lanzar(&["-R".as_ref(), ruta.as_os_str()])
        } else {
            // No hay una forma común a todos los escritorios de dejarlo seleccionado.
            lanzar(&[ruta.parent().unwrap_or(ruta).as_os_str()])
        }
    }

    pub fn abrir_enlace(url: &str) -> io::Result<()> {
        lanzar(&[url.as_ref()])
    }

    fn lanzar(argumentos: &[&OsStr]) -> io::Result<()> {
        let mut proceso = Command::new(PROGRAMA)
            .args(argumentos)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                // Que falte el programa no es lo mismo que «no existe el archivo».
                if e.kind() == io::ErrorKind::NotFound {
                    io::Error::new(
                        io::ErrorKind::Unsupported,
                        format!("falta el programa «{PROGRAMA}»"),
                    )
                } else {
                    e
                }
            })?;
        // Puede quedar abierto lo que dure el programa: por eso esto corre en otro hilo.
        let salida = proceso.wait()?;
        if salida.success() {
            Ok(())
        } else {
            Err(io::Error::other("no hay un programa que pueda abrirlo"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_enlaces_seguros() {
        for si in [
            "https://ejemplo.com",
            "https://ejemplo.com/a/b?c=1&d=%20#e",
            "https://ejemplo.com:8443/",
        ] {
            assert!(es_enlace(si), "{si}");
        }
        for no in [
            "",
            "https://",
            "http://ejemplo.com",
            "HTTPS://ejemplo.com",
            "file:///etc/passwd",
            "C:\\Windows\\System32\\calc.exe",
            "https:///ejemplo.com",
            "https://-opcion",
            "https://ejemplo.com/a b",
            "https://ejemplo.com/\" --opcion",
            "https://ejemplo.com/\n",
            "https://ejemplo.com/ñ",
            " https://ejemplo.com",
        ] {
            assert!(!es_enlace(no), "{no}");
            let e = abrir_enlace(no).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
        }
    }

    #[test]
    fn lo_que_no_existe_se_avisa() {
        let t = tempfile::tempdir().unwrap();
        for f in [abrir, mostrar_en_carpeta] {
            let e = f(&t.path().join("no está")).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::NotFound, "{e}");
        }
    }

    /// El programa falso es el mismo archivo que se abre: deja una marca al lado.
    #[cfg(windows)]
    mod con_programa_falso {
        use super::*;
        use crate::archivos::ruta_extendida;
        use crate::escritorio::win::es_wine;
        use std::path::PathBuf;
        use std::time::Instant;

        /// Crea el programa en `carpeta` y devuelve su ruta y la de la marca.
        fn programa(carpeta: &Path, nombre: &str) -> (PathBuf, PathBuf) {
            std::fs::create_dir_all(ruta_extendida(carpeta)).unwrap();
            let ruta = carpeta.join(nombre);
            std::fs::write(
                ruta_extendida(&ruta),
                "@echo off\r\necho si > \"%~dp0marca.txt\"\r\n",
            )
            .unwrap();
            (ruta, carpeta.join("marca.txt"))
        }

        fn se_abrio(marca: &Path) -> bool {
            let marca = ruta_extendida(marca);
            let limite = Instant::now() + Duration::from_secs(20);
            while !marca.exists() {
                if Instant::now() > limite {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            true
        }

        #[test]
        fn abre_nombres_raros() {
            let t = tempfile::tempdir().unwrap();
            for nombre in [
                "con espacios, y comas.bat",
                "a & b.bat",
                "50% (1).bat",
                "-o.bat",
            ] {
                // El `cmd` de Wine se confunde con los `%` del nombre.
                if nombre.contains('%') && es_wine() {
                    continue;
                }
                let (ruta, marca) = programa(&t.path().join(nombre).join("c, d & e"), nombre);
                abrir(&ruta).unwrap();
                assert!(se_abrio(&marca), "{nombre}");
            }
            // Con el prefijo que devuelve `canonicalize`.
            let (ruta, marca) = programa(&t.path().join("otra"), "a.bat");
            abrir(&ruta.canonicalize().unwrap()).unwrap();
            assert!(se_abrio(&marca));
        }

        /// Windows no ejecuta programas ahí, aunque sí abre documentos: tiene que decirlo.
        #[test]
        fn las_rutas_larguisimas_abren_o_avisan() {
            let t = tempfile::tempdir().unwrap();
            let larga = t.path().join("x".repeat(120)).join("y".repeat(120));
            let (ruta, marca) = programa(&larga, "a.bat");
            assert!(ruta.as_os_str().len() > 260);
            match abrir(&ruta) {
                Ok(()) => assert!(se_abrio(&marca)),
                Err(e) => assert_eq!(e.raw_os_error(), Some(206), "{e}"),
            }
        }
    }
}
