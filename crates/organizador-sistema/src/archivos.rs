//! Operaciones de archivos que la biblioteca estándar no ofrece.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Lo que el sistema informa de un archivo sin abrirlo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Atributos {
    /// Windows no lo muestra normalmente (atributo «oculto»).
    pub oculto: bool,
    /// Es del propio sistema (`desktop.ini`, por ejemplo). No se toca nunca.
    pub sistema: bool,
    /// El contenido no está en el disco (OneDrive y similares): leerlo lo descargaría.
    pub en_la_nube: bool,
}

/// Atributos de un archivo o carpeta. En sistemas que no son Windows, todos `false`:
/// ahí lo oculto se reconoce por el punto inicial del nombre.
#[cfg(windows)]
pub fn atributos(meta: &fs::Metadata) -> Atributos {
    use std::os::windows::fs::MetadataExt;
    const OCULTO: u32 = 0x2;
    const SISTEMA: u32 = 0x4;
    const SIN_CONEXION: u32 = 0x1000;
    const TRAER_AL_ABRIR: u32 = 0x4_0000;
    const TRAER_AL_LEER: u32 = 0x40_0000;
    let a = meta.file_attributes();
    Atributos {
        oculto: a & OCULTO != 0,
        sistema: a & SISTEMA != 0,
        en_la_nube: a & (SIN_CONEXION | TRAER_AL_ABRIR | TRAER_AL_LEER) != 0,
    }
}

/// Atributos de un archivo o carpeta. En sistemas que no son Windows, todos `false`:
/// ahí lo oculto se reconoce por el punto inicial del nombre.
#[cfg(not(windows))]
pub fn atributos(_meta: &fs::Metadata) -> Atributos {
    Atributos::default()
}

/// Cambia un archivo de lugar **sin reemplazar nunca** lo que haya en `destino`.
///
/// `std::fs::rename` pisa el destino en todos los sistemas; esta función no.
/// Errores que conviene distinguir:
///
/// - [`io::ErrorKind::AlreadyExists`]: ya hay algo en `destino`.
/// - [`io::ErrorKind::CrossesDevices`]: están en discos distintos; hay que copiar.
/// - [`en_uso`]: otro programa tiene abierto el archivo.
pub fn mover_sin_pisar(origen: &Path, destino: &Path) -> io::Result<()> {
    interno::mover_sin_pisar(origen, destino)
}

/// Si el error se debe a que otro programa tiene abierto el archivo.
pub fn en_uso(e: &io::Error) -> bool {
    // ERROR_SHARING_VIOLATION y ERROR_LOCK_VIOLATION
    cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33))
}

/// Abre un archivo para leerlo. En Windows, además, nadie lo puede cambiar, mover ni borrar
/// mientras siga abierto; si alguien ya lo está escribiendo, falla con [`en_uso`].
pub fn abrir_quieto(ruta: &Path) -> io::Result<fs::File> {
    let mut opciones = fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opciones.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
    }
    opciones.read(true).open(ruta)
}

/// Forma de la ruta que no tiene el límite de 260 caracteres de Windows (`\\?\C:\…`).
/// En los demás sistemas la devuelve igual.
pub fn ruta_extendida(ruta: &Path) -> PathBuf {
    interno::ruta_extendida(ruta)
}

/// Qué archivo es, se llame como se llame. Dos rutas con la misma identidad llevan al mismo
/// archivo: son dos nombres suyos (un enlace duro) o dos caminos a la misma carpeta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Identidad {
    disco: u64,
    numero: u64,
}

/// Identidad de un archivo abierto. `None` si el disco no la informa.
pub fn identidad(archivo: &fs::File) -> io::Result<Option<Identidad>> {
    let i = interno::identidad(archivo)?;
    // Cero es que no hay; todos unos, que el número no entra en 64 bits (ReFS).
    Ok((i.numero != 0 && i.numero != u64::MAX).then_some(i))
}

/// Cuándo cambió por última vez algo de un archivo, aunque haya sido solo el nombre. No la
/// escriben los programas sino el disco, así que en lo recién descomprimido es la de verdad
/// aunque las otras dos digan 1980. No lo abre para leerlo: si está en la nube, no lo baja.
///
/// Da error si el disco no la guarda (FAT y exFAT).
pub fn ultimo_cambio(ruta: &Path) -> io::Result<SystemTime> {
    let (segundos, resto) = interno::ultimo_cambio(ruta)?;
    let desde_1970 = Duration::new(segundos.unsigned_abs(), 0);
    let t = if segundos < 0 {
        UNIX_EPOCH.checked_sub(desde_1970)
    } else {
        UNIX_EPOCH.checked_add(desde_1970)
    };
    t.and_then(|t| t.checked_add(resto))
        .ok_or_else(|| io::ErrorKind::Unsupported.into())
}

#[cfg(unix)]
mod interno {
    use super::{fs, io, Duration, Identidad, Path, PathBuf};
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    use rustix::io::Errno;
    use std::os::unix::fs::MetadataExt;

    pub fn mover_sin_pisar(origen: &Path, destino: &Path) -> io::Result<()> {
        match renameat_with(CWD, origen, CWD, destino, RenameFlags::NOREPLACE) {
            Ok(()) => Ok(()),
            // El sistema de archivos no sabe renombrar sin reemplazar.
            Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => con_enlace(origen, destino),
            Err(e) => Err(e.into()),
        }
    }

    /// Crear un enlace falla si el destino existe, así que tampoco pisa nada.
    fn con_enlace(origen: &Path, destino: &Path) -> io::Result<()> {
        match fs::hard_link(origen, destino) {
            Ok(()) => fs::remove_file(origen).inspect_err(|_| {
                // No se puede quitar el nombre anterior: que no quede con dos.
                let _ = fs::remove_file(destino);
            }),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(e),
            Err(e) if e.kind() == io::ErrorKind::CrossesDevices => Err(e),
            Err(_) => {
                // Ni siquiera hay enlaces (FAT, algunos discos de red): queda comprobar antes.
                if fs::symlink_metadata(destino).is_ok() {
                    return Err(io::Error::from(io::ErrorKind::AlreadyExists));
                }
                fs::rename(origen, destino)
            }
        }
    }

    pub fn ruta_extendida(ruta: &Path) -> PathBuf {
        ruta.to_path_buf()
    }

    pub fn identidad(archivo: &fs::File) -> io::Result<Identidad> {
        let m = archivo.metadata()?;
        Ok(Identidad {
            disco: m.dev(),
            numero: m.ino(),
        })
    }

    /// Segundos desde 1970, y lo que pasó después de ese segundo.
    pub fn ultimo_cambio(ruta: &Path) -> io::Result<(i64, Duration)> {
        let m = fs::symlink_metadata(ruta)?;
        let resto = u64::try_from(m.ctime_nsec()).unwrap_or(0);
        Ok((m.ctime(), Duration::from_nanos(resto)))
    }
}

/// La prueba que hay en la página del programa: los archivos están en la memoria del navegador.
#[cfg(target_family = "wasm")]
mod interno {
    use super::{fs, io, Duration, Identidad, Path, PathBuf};

    pub fn mover_sin_pisar(origen: &Path, destino: &Path) -> io::Result<()> {
        // Nadie más usa esa memoria: entre mirar y mover no puede cambiar nada.
        if fs::symlink_metadata(destino).is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::rename(origen, destino)
    }

    pub fn ruta_extendida(ruta: &Path) -> PathBuf {
        ruta.to_path_buf()
    }

    pub fn identidad(_archivo: &fs::File) -> io::Result<Identidad> {
        Ok(Identidad {
            disco: 0,
            numero: 0,
        })
    }

    pub fn ultimo_cambio(_ruta: &Path) -> io::Result<(i64, Duration)> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(windows)]
mod interno {
    use super::{fs, io, Duration, Identidad, Path, PathBuf};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::{Component, Prefix};
    use windows_sys::Win32::Storage::FileSystem::{
        FileBasicInfo, GetFileInformationByHandle, GetFileInformationByHandleEx, MoveFileExW,
        BY_HANDLE_FILE_INFORMATION, FILE_BASIC_INFO, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE,
    };

    fn ancha(ruta: &Path) -> Vec<u16> {
        ruta_extendida(ruta)
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    pub fn mover_sin_pisar(origen: &Path, destino: &Path) -> io::Result<()> {
        let (o, d) = (ancha(origen), ancha(destino));
        // SAFETY: las dos cadenas terminan en cero y viven durante la llamada. Sin
        // MOVEFILE_REPLACE_EXISTING no reemplaza, y sin MOVEFILE_COPY_ALLOWED no copia.
        let ok = unsafe { MoveFileExW(o.as_ptr(), d.as_ptr(), 0) };
        if ok != 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub fn ruta_extendida(ruta: &Path) -> PathBuf {
        // Con el prefijo Windows no interpreta `.`, `..` ni `/`: solo se agrega a
        // rutas absolutas ya normalizadas por `std::path::absolute`.
        let Ok(abs) = std::path::absolute(ruta) else {
            return ruta.to_path_buf();
        };
        let mut partes = abs.components();
        let Some(Component::Prefix(p)) = partes.next() else {
            return abs;
        };
        let mut salida = match p.kind() {
            Prefix::Disk(_) => {
                let mut s = std::ffi::OsString::from(r"\\?\");
                s.push(p.as_os_str());
                s
            }
            Prefix::UNC(servidor, recurso) => {
                let mut s = std::ffi::OsString::from(r"\\?\UNC\");
                s.push(servidor);
                s.push(r"\");
                s.push(recurso);
                s
            }
            _ => return abs, // ya es extendida o es un dispositivo
        };
        for c in partes {
            if let Component::Normal(n) = c {
                salida.push(r"\");
                salida.push(n);
            }
        }
        PathBuf::from(salida)
    }

    pub fn identidad(archivo: &fs::File) -> io::Result<Identidad> {
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: el archivo está abierto durante la llamada, e `info` es una estructura
        // de números que la función completa.
        let ok = unsafe { GetFileInformationByHandle(archivo.as_raw_handle(), &mut info) };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Identidad {
            disco: info.dwVolumeSerialNumber.into(),
            numero: u64::from(info.nFileIndexHigh) << 32 | u64::from(info.nFileIndexLow),
        })
    }

    /// Segundos desde 1970, y lo que pasó después de ese segundo.
    pub fn ultimo_cambio(ruta: &Path) -> io::Result<(i64, Duration)> {
        /// Windows cuenta de a 100 nanosegundos desde 1601.
        const POR_SEGUNDO: i64 = 10_000_000;
        const DE_1601_A_1970: i64 = 11_644_473_600;
        // Solo se le preguntan los atributos, sin cerrarle el paso a quien lo tenga abierto.
        let archivo = fs::File::options()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
            .open(ruta)?;
        let mut info = FILE_BASIC_INFO::default();
        // SAFETY: el archivo está abierto durante la llamada, e `info` es una estructura de
        // números del tamaño que se dice, que la función completa.
        let ok = unsafe {
            GetFileInformationByHandleEx(
                archivo.as_raw_handle(),
                FileBasicInfo,
                (&raw mut info).cast(),
                size_of::<FILE_BASIC_INFO>() as u32,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        if info.ChangeTime <= 0 {
            return Err(io::ErrorKind::Unsupported.into()); // el disco no la guarda
        }
        let resto = 100 * (info.ChangeTime % POR_SEGUNDO) as u64;
        Ok((
            info.ChangeTime / POR_SEGUNDO - DE_1601_A_1970,
            Duration::from_nanos(resto),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mueve_y_nunca_pisa() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("a.txt"), t.path().join("b.txt"));
        fs::write(&a, "a").unwrap();
        mover_sin_pisar(&a, &b).unwrap();
        assert!(!a.exists());
        assert_eq!(fs::read_to_string(&b).unwrap(), "a");

        fs::write(&a, "otro").unwrap();
        let e = mover_sin_pisar(&a, &b).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists, "{e}");
        assert_eq!(fs::read_to_string(&b).unwrap(), "a");
        assert_eq!(fs::read_to_string(&a).unwrap(), "otro");
    }

    #[test]
    fn origen_inexistente() {
        let t = tempfile::tempdir().unwrap();
        let e = mover_sin_pisar(&t.path().join("no"), &t.path().join("b")).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::NotFound);
    }

    /// Dos hilos que quieren el mismo nombre: gana uno y el otro se entera.
    #[test]
    fn dos_a_la_vez_no_pierden_archivos() {
        let t = tempfile::tempdir().unwrap();
        let (d1, d2, destino) = (t.path().join("1"), t.path().join("2"), t.path().join("d"));
        for d in [&d1, &d2, &destino] {
            fs::create_dir(d).unwrap();
        }
        const N: usize = 1500;
        for i in 0..N {
            fs::write(d1.join(format!("{i}")), "1").unwrap();
            fs::write(d2.join(format!("{i}")), "2").unwrap();
        }
        let mover = |d: &Path| {
            (0..N)
                .filter(|i| {
                    let n = format!("{i}");
                    mover_sin_pisar(&d.join(&n), &destino.join(&n)).is_ok()
                })
                .count()
        };
        let (a, b) = std::thread::scope(|s| {
            let h1 = s.spawn(|| mover(&d1));
            let h2 = s.spawn(|| mover(&d2));
            (h1.join().unwrap(), h2.join().unwrap())
        });
        assert_eq!(a + b, N, "cada nombre lo gana uno solo");
        let quedan = [&d1, &d2, &destino]
            .iter()
            .map(|d| fs::read_dir(d).unwrap().count())
            .sum::<usize>();
        assert_eq!(quedan, 2 * N, "no se perdió ninguno");
    }

    #[test]
    fn dos_nombres_del_mismo_archivo() {
        let t = tempfile::tempdir().unwrap();
        let p = |n: &str| t.path().join(n);
        fs::write(p("a.txt"), "igual").unwrap();
        fs::write(p("b.txt"), "igual").unwrap();
        fs::hard_link(p("a.txt"), p("enlace.txt")).unwrap();
        let id = |n: &str| {
            let f = fs::File::open(p(n)).unwrap();
            identidad(&f).unwrap().expect("el disco la informa")
        };
        assert_eq!(id("a.txt"), id("enlace.txt"));
        assert_ne!(id("a.txt"), id("b.txt"));
        // Cambiar de nombre o de contenido no lo convierte en otro.
        let antes = id("b.txt");
        fs::rename(p("b.txt"), p("c.txt")).unwrap();
        fs::write(p("c.txt"), "distinto").unwrap();
        assert_eq!(id("c.txt"), antes);
    }

    /// Lo que sale de un `.zip` sin fechas dice 1980 en todas partes menos acá.
    #[test]
    fn el_ultimo_cambio_no_lo_elige_quien_crea_el_archivo() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path().join("ñandú.pdf");
        let antes = SystemTime::now();
        fs::write(&r, "x").unwrap();
        let viejo = UNIX_EPOCH + Duration::from_secs(315_532_800);
        let f = fs::File::options().write(true).open(&r).unwrap();
        #[cfg(windows)]
        let fechas = {
            use std::os::windows::fs::FileTimesExt;
            fs::FileTimes::new().set_modified(viejo).set_created(viejo)
        };
        #[cfg(not(windows))]
        let fechas = fs::FileTimes::new().set_modified(viejo);
        f.set_times(fechas).unwrap();
        assert_eq!(fs::metadata(&r).unwrap().modified().unwrap(), viejo);
        // Abierto por otro programa también se sabe, y no hay que esperarlo.
        let cambio = ultimo_cambio(&r).unwrap();
        let margen = Duration::from_secs(5);
        assert!(cambio + margen >= antes && cambio <= SystemTime::now() + margen);
        drop(f);
        assert!(ultimo_cambio(t.path()).is_ok(), "las carpetas también");
        let e = ultimo_cambio(&t.path().join("no está")).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::NotFound);
    }

    #[cfg(windows)]
    #[test]
    fn lo_abierto_quieto_no_se_toca() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("a.txt"), t.path().join("b.txt"));
        fs::write(&a, "igual").unwrap();
        let abierto = abrir_quieto(&a).unwrap();
        assert!(en_uso(&fs::write(&a, "otra cosa").unwrap_err()));
        assert!(en_uso(&fs::remove_file(&a).unwrap_err()));
        assert!(en_uso(&mover_sin_pisar(&a, &b).unwrap_err()));
        assert_eq!(fs::read_to_string(&a).unwrap(), "igual");
        drop(abierto);
        let escribiendo = fs::File::options().append(true).open(&a).unwrap();
        assert!(en_uso(&abrir_quieto(&a).unwrap_err()));
        drop(escribiendo);
        mover_sin_pisar(&a, &b).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn rutas_extendidas_en_windows() {
        let f = |s: &str| ruta_extendida(Path::new(s)).to_string_lossy().into_owned();
        assert_eq!(f(r"C:\a\b.txt"), r"\\?\C:\a\b.txt");
        assert_eq!(f("C:/a/./b.txt"), r"\\?\C:\a\b.txt");
        assert_eq!(f(r"\\nas\fotos\a.jpg"), r"\\?\UNC\nas\fotos\a.jpg");
        assert_eq!(f(r"\\?\C:\a"), r"\\?\C:\a");
    }
}
