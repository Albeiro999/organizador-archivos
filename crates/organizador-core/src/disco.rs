//! Escrituras que sobreviven a un corte de luz y bloqueo entre procesos.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::error::{Error, Resultado};

/// Seis cifras hexadecimales al azar, para nombres temporales.
pub(crate) fn sufijo_aleatorio() -> String {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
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

/// En Unix el cambio de nombre también hay que asentarlo en la carpeta.
pub(crate) fn sincronizar_carpeta(directorio: &Path) {
    if cfg!(unix) {
        if let Ok(d) = File::open(directorio) {
            let _ = d.sync_all();
        }
    }
}

/// Mientras existe, ningún otro proceso del programa mueve archivos. El sistema lo suelta
/// solo si el proceso muere.
#[derive(Debug)]
pub struct Bloqueo {
    _archivo: File,
}

impl Bloqueo {
    /// Toma el bloqueo o falla enseguida: `Ok(None)` si lo tiene otro.
    pub fn intentar(base: &Path) -> Resultado<Option<Bloqueo>> {
        fs::create_dir_all(base)?;
        let archivo = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(Self::ruta(base))?;
        match archivo.try_lock() {
            Ok(()) => Ok(Some(Bloqueo { _archivo: archivo })),
            Err(TryLockError::WouldBlock) => Ok(None),
            // Hay discos de red que no saben bloquear: es mejor seguir que no poder usarlo.
            Err(TryLockError::Error(_)) => Ok(Some(Bloqueo { _archivo: archivo })),
        }
    }

    /// Espera hasta `espera` a que el otro termine.
    pub fn tomar(base: &Path, espera: Duration) -> Resultado<Bloqueo> {
        let limite = Instant::now() + espera;
        loop {
            if let Some(b) = Self::intentar(base)? {
                return Ok(b);
            }
            if Instant::now() >= limite {
                return Err(Error::Ocupado);
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    fn ruta(base: &Path) -> PathBuf {
        base.join("operacion.lock")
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
        drop(a);
        assert!(Bloqueo::tomar(t.path(), Duration::ZERO).is_ok());
    }
}
