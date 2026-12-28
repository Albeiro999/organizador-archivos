//! Escrituras que sobreviven a un corte de luz y bloqueo entre procesos.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use organizador_sistema::archivos::mover_sin_pisar;

use crate::error::{Error, Resultado};

/// Seis cifras hexadecimales al azar, para nombres temporales.
pub(crate) fn sufijo_aleatorio() -> String {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    // En el navegador no hay otros procesos, y preguntar por este rompe el programa.
    #[cfg(not(target_family = "wasm"))]
    h.write_u32(std::process::id());
    format!("{:06x}", h.finish() & 0xff_ffff)
}

/// Reemplaza `destino` por `contenido` sin que pueda quedar a medias: escribe otro archivo,
/// espera a que esté en el disco y recién ahí le pone el nombre.
pub fn escribir_seguro(destino: &Path, contenido: &[u8]) -> io::Result<()> {
    let directorio = destino.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(directorio)?;
    let nombre = destino
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temporal = directorio.join(format!(".{nombre}.{}.tmp", sufijo_aleatorio()));
    let r = (|| {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporal)?;
        f.write_all(contenido)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&temporal, destino)
    })();
    if r.is_err() {
        let _ = fs::remove_file(&temporal);
    } else {
        sincronizar_carpeta(directorio);
    }
    r
}

/// Repite `f` unas veces si falla. En Windows el antivirus, o la otra ventana que lo está
/// guardando, pueden tener tomado un archivo por un instante.
pub(crate) fn con_paciencia<T>(mut f: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    const INTENTOS: u32 = 5;
    for n in 1..INTENTOS {
        match f() {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                std::thread::sleep(Duration::from_millis(20) * n);
            }
            r => return r,
        }
    }
    f()
}

/// Lee un archivo del programa. `None` si no existe.
pub(crate) fn leer(ruta: &Path) -> io::Result<Option<Vec<u8>>> {
    match con_paciencia(|| fs::read(ruta)) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Le cambia el nombre a un archivo del programa que no se entiende: así no se pierde lo que
/// tenía ni se vuelve a tropezar con él.
pub(crate) fn apartar_roto(ruta: &Path) {
    let parte = |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
    let (nombre, ext) = (parte(ruta.file_stem()), parte(ruta.extension()));
    for n in 1..100 {
        let n = if n == 1 {
            String::new()
        } else {
            format!(" {n}")
        };
        let otro = ruta.with_file_name(format!("{nombre} (dañado{n}).{ext}"));
        match mover_sin_pisar(ruta, &otro) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            _ => return,
        }
    }
}

/// En Unix el cambio de nombre también hay que asentarlo en la carpeta.
pub(crate) fn sincronizar_carpeta(directorio: &Path) {
    if cfg!(unix) {
        if let Ok(d) = File::open(directorio) {
            let _ = d.sync_all();
        }
    }
}

/// El que se toma para mover archivos.
const OPERACION: &str = "operacion.lock";

/// Mientras existe, ningún otro proceso del programa mueve archivos. El sistema lo suelta
/// solo si el proceso muere.
#[derive(Debug)]
pub struct Bloqueo {
    _archivo: File,
}

impl Bloqueo {
    /// Toma el bloqueo o falla enseguida: `Ok(None)` si lo tiene otro.
    pub fn intentar(base: &Path) -> Resultado<Option<Bloqueo>> {
        Self::intentar_en(&base.join(OPERACION))
    }

    /// Espera hasta `espera` a que el otro termine.
    pub fn tomar(base: &Path, espera: Duration) -> Resultado<Bloqueo> {
        Self::tomar_en(&base.join(OPERACION), espera)
    }

    fn intentar_en(ruta: &Path) -> Resultado<Option<Bloqueo>> {
        fs::create_dir_all(ruta.parent().unwrap_or(Path::new(".")))?;
        let archivo = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(ruta)?;
        match archivo.try_lock() {
            Ok(()) => Ok(Some(Bloqueo { _archivo: archivo })),
            Err(TryLockError::WouldBlock) => Ok(None),
            // Hay discos de red que no saben bloquear: es mejor seguir que no poder usarlo.
            Err(TryLockError::Error(_)) => Ok(Some(Bloqueo { _archivo: archivo })),
        }
    }

    /// Igual que [`Bloqueo::tomar`], con otro archivo: para cuidar algo que no es mover.
    pub(crate) fn tomar_en(ruta: &Path, espera: Duration) -> Resultado<Bloqueo> {
        let limite = Instant::now() + espera;
        loop {
            if let Some(b) = Self::intentar_en(ruta)? {
                return Ok(b);
            }
            if Instant::now() >= limite {
                return Err(Error::Ocupado);
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escribe_y_reemplaza() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("sub").join("a.json");
        escribir_seguro(&p, b"uno").unwrap();
        escribir_seguro(&p, b"dos").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"dos");
        assert_eq!(fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn el_bloqueo_es_exclusivo_y_se_suelta() {
        let t = tempfile::tempdir().unwrap();
        let a = Bloqueo::intentar(t.path()).unwrap().expect("libre");
        assert!(Bloqueo::intentar(t.path()).unwrap().is_none());
        assert!(matches!(
            Bloqueo::tomar(t.path(), Duration::from_millis(60)),
            Err(Error::Ocupado)
        ));
        // Otro archivo es otro bloqueo.
        assert!(Bloqueo::tomar_en(&t.path().join("otro.lock"), Duration::ZERO).is_ok());
        drop(a);
        assert!(Bloqueo::tomar(t.path(), Duration::ZERO).is_ok());
    }

    #[test]
    fn leer_y_apartar_lo_que_no_se_entiende() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.json");
        assert!(leer(&p).unwrap().is_none());
        for texto in ["uno", "dos", "tres"] {
            fs::write(&p, texto).unwrap();
            assert_eq!(leer(&p).unwrap().unwrap(), texto.as_bytes());
            apartar_roto(&p);
            assert!(!p.exists());
        }
        let leido = |n: &str| fs::read_to_string(t.path().join(n)).unwrap();
        assert_eq!(leido("a (dañado).json"), "uno");
        assert_eq!(leido("a (dañado 2).json"), "dos");
        assert_eq!(leido("a (dañado 3).json"), "tres");
        apartar_roto(&p); // si ya no está, no pasa nada
        assert!(leer(t.path()).is_err(), "una carpeta no se lee");
    }
}
