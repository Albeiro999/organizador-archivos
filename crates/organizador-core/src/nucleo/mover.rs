//! Cambiar un archivo de lugar sin pisar nada y sin dejar copias a medias.

use std::collections::HashSet;
use std::fs::{self, File, FileTimes, OpenOptions};
use std::io;
use std::path::Path;

use organizador_sistema::archivos::{mover_sin_pisar, ruta_extendida};

use super::{lexists, Huella};
use crate::disco::{sincronizar_carpeta, sufijo_aleatorio};
use crate::textos::{ClaseFallo, Problema};

/// Cómo empieza el nombre de una copia que todavía no terminó.
const PROVISORIO: &str = ".organizador-";

/// Mueve un archivo regular. Falla con `AlreadyExists` si ya hay algo en `destino`.
///
/// Solo copia si el destino está en otro disco. Cualquier otro problema (el archivo está
/// abierto en otro programa, no hay permiso) se informa y no deja nada nuevo en el disco.
pub fn mover_archivo(origen: &Path, destino: &Path) -> io::Result<()> {
    match mover_sin_pisar(origen, destino) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            if fs::symlink_metadata(origen)?.is_dir() {
                return Err(io::Error::other(
                    "es una carpeta y el destino está en otro disco: hay que moverla a mano",
                ));
            }
            copiar_y_borrar(origen, destino)
        }
        r => r,
    }
}

/// Copia con un nombre provisorio, comprueba, le pone el nombre definitivo y recién
/// después quita el original. Si algo falla, el original queda intacto y no hay copia.
fn copiar_y_borrar(origen: &Path, destino: &Path) -> io::Result<()> {
    if lexists(destino) {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    let (origen, destino) = (&ruta_extendida(origen), &ruta_extendida(destino));
    // Corto y fijo: agregar algo a un nombre largo podría pasar el límite del disco.
    let temporal = &destino.with_file_name(format!("{PROVISORIO}{}.tmp", sufijo_aleatorio()));
    if let Err(e) = copiar(origen, temporal).and_then(|()| mover_sin_pisar(temporal, destino)) {
        quitar(temporal);
        return Err(e);
    }
    if let Some(d) = destino.parent() {
        sincronizar_carpeta(d);
    }
    match fs::remove_file(origen) {
        // El original sigue ahí (abierto o protegido): no dejar dos.
        Err(e) if lexists(origen) => {
            quitar(destino);
            Err(e)
        }
        _ => Ok(()),
    }
}

/// Copia el contenido, los atributos y las fechas, y espera a que esté en el disco.
fn copiar(origen: &Path, temporal: &Path) -> io::Result<()> {
    let meta = fs::metadata(origen)?;
    let antes = Huella::de(&meta);
    fs::copy(origen, temporal)?;
    let copiado = fs::metadata(temporal)?.len();
    if copiado != antes.tamano || Huella::de(&fs::metadata(origen)?) != antes {
        return Err(Problema(ClaseFallo::Cambio).into());
    }
    let permisos = meta.permissions();
    if permisos.readonly() {
        permitir_escribir(temporal)?;
    }
    let f = OpenOptions::new().write(true).open(temporal)?;
    let mut tiempos = FileTimes::new();
    if let Ok(a) = meta.accessed() {
        tiempos = tiempos.set_accessed(a);
    }
    if let Ok(m) = meta.modified() {
        tiempos = tiempos.set_modified(m);
    }
    f.set_times(tiempos)?;
    f.sync_all()?;
    drop(f);
    if permisos.readonly() {
        fs::set_permissions(temporal, permisos)?;
    }
    Ok(())
}

fn permitir_escribir(ruta: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let modo = fs::metadata(ruta)?.permissions().mode();
        fs::set_permissions(ruta, fs::Permissions::from_mode(modo | 0o200))
    }
    #[cfg(not(unix))]
    {
        let mut p = fs::metadata(ruta)?.permissions();
        // En Windows solo quita esa marca; no le da permisos a nadie.
        #[allow(clippy::permissions_set_readonly_false)]
        p.set_readonly(false);
        fs::set_permissions(ruta, p)
    }
}

/// Borra un archivo que creó esta misma operación.
fn quitar(ruta: &Path) {
    if fs::remove_file(ruta).is_err() && lexists(ruta) {
        let _ = permitir_escribir(ruta);
        let _ = fs::remove_file(ruta);
    }
}

/// Borra las copias sin terminar que un corte haya dejado en las carpetas de `rutas`: el
/// original no se quita hasta que la copia está entera. Hay que tener tomado el bloqueo de las
/// operaciones, para no borrar una que se esté haciendo.
pub(crate) fn quitar_provisorios<'a>(rutas: impl Iterator<Item = &'a String>) {
    let carpetas: HashSet<&Path> = rutas.filter_map(|r| Path::new(r).parent()).collect();
    for e in carpetas
        .into_iter()
        .filter_map(|c| fs::read_dir(c).ok())
        .flatten()
        .flatten()
    {
        let nombre = e.file_name();
        let es = nombre
            .to_str()
            .and_then(|n| n.strip_prefix(PROVISORIO)?.strip_suffix(".tmp"))
            .is_some_and(|n| n.len() == 6 && n.bytes().all(|b| b.is_ascii_hexdigit()));
        if es {
            quitar(&e.path());
        }
    }
}

/// Compara dos archivos byte a byte.
pub fn son_iguales(a: &Path, b: &Path) -> io::Result<bool> {
    use std::io::{BufRead, BufReader};
    let (fa, fb) = (File::open(a)?, File::open(b)?);
    if fa.metadata()?.len() != fb.metadata()?.len() {
        return Ok(false);
    }
    let (mut ra, mut rb) = (
        BufReader::with_capacity(1 << 17, fa),
        BufReader::with_capacity(1 << 17, fb),
    );
    loop {
        let (x, y) = (ra.fill_buf()?, rb.fill_buf()?);
        let n = x.len().min(y.len());
        if n == 0 {
            return Ok(x.is_empty() && y.is_empty());
        }
        if x[..n] != y[..n] {
            return Ok(false);
        }
        ra.consume(n);
        rb.consume(n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn copiar_y_borrar_conserva_fecha_y_no_deja_restos() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("a.bin"), t.path().join("b.bin"));
        fs::write(&a, vec![7u8; 300_000]).unwrap();
        let cuando = UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        File::options()
            .write(true)
            .open(&a)
            .unwrap()
            .set_modified(cuando)
            .unwrap();
        copiar_y_borrar(&a, &b).unwrap();
        assert!(!a.exists());
        assert_eq!(fs::metadata(&b).unwrap().modified().unwrap(), cuando);
        assert_eq!(fs::read_dir(t.path()).unwrap().count(), 1);

        fs::write(&a, "x").unwrap();
        let e = copiar_y_borrar(&a, &b).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_dir(t.path()).unwrap().count(), 2, "sin temporales");
    }

    #[test]
    fn de_solo_lectura() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("a.txt"), t.path().join("b.txt"));
        fs::write(&a, "hola").unwrap();
        let mut p = fs::metadata(&a).unwrap().permissions();
        p.set_readonly(true);
        fs::set_permissions(&a, p).unwrap();
        // Según el sistema se puede quitar el original o no; lo que no puede pasar es
        // que queden dos o ninguno.
        let r = copiar_y_borrar(&a, &b);
        assert_eq!(r.is_ok(), b.exists());
        assert_eq!(r.is_err(), a.exists());
        let queda = if r.is_ok() { &b } else { &a };
        assert!(fs::metadata(queda).unwrap().permissions().readonly());
        permitir_escribir(queda).unwrap();
    }

    /// Con un disco distinto de verdad, si el sistema de pruebas tiene uno.
    #[cfg(target_os = "linux")]
    #[test]
    fn entre_discos() {
        use std::os::unix::fs::MetadataExt;
        let t = tempfile::tempdir().unwrap();
        let Ok(otro) = tempfile::tempdir_in("/dev/shm") else {
            return;
        };
        if fs::metadata(t.path()).unwrap().dev() == fs::metadata(otro.path()).unwrap().dev() {
            return;
        }
        let (a, b) = (t.path().join("a.txt"), otro.path().join("b.txt"));
        fs::write(&a, "hola").unwrap();
        mover_archivo(&a, &b).unwrap();
        assert!(!a.exists());
        assert_eq!(fs::read_to_string(&b).unwrap(), "hola");
        fs::write(&a, "otro").unwrap();
        assert_eq!(
            mover_archivo(&a, &b).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read_to_string(&b).unwrap(), "hola");
    }

    #[test]
    fn comparar_contenido() {
        let t = tempfile::tempdir().unwrap();
        let p = |n: &str, c: &[u8]| {
            let r = t.path().join(n);
            fs::write(&r, c).unwrap();
            r
        };
        let grande = vec![1u8; 400_000];
        let mut distinto = grande.clone();
        distinto[399_999] = 2;
        let (a, b, c) = (p("a", &grande), p("b", &grande), p("c", &distinto));
        assert!(son_iguales(&a, &b).unwrap());
        assert!(!son_iguales(&a, &c).unwrap());
        assert!(!son_iguales(&a, &p("d", b"x")).unwrap());
    }
}
