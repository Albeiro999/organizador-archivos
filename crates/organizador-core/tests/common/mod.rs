//! Utilidades compartidas por las pruebas de integración (equivalen a `conftest.py`).
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use chrono::{Local, TimeZone};

static ENTORNO: Mutex<()> = Mutex::new(());

/// Entorno aislado: historial propio en un directorio temporal y acceso exclusivo
/// a las variables de entorno mientras vive (las pruebas se serializan).
/// Al soltarse restaura `ORGANIZADOR_HOME`, `HOME` y `USERPROFILE`.
pub struct Entorno {
    _cerrojo: MutexGuard<'static, ()>,
    /// Directorio que hace de `ORGANIZADOR_HOME`.
    pub home_org: tempfile::TempDir,
    /// Carpeta de trabajo vacía (`tmp_path`).
    pub tmp: tempfile::TempDir,
    anteriores: Vec<(&'static str, Option<std::ffi::OsString>)>,
}

impl Entorno {
    pub fn nuevo() -> Self {
        let cerrojo = ENTORNO.lock().unwrap_or_else(|e| e.into_inner());
        let home_org = tempfile::tempdir().expect("tempdir");
        let tmp = tempfile::tempdir().expect("tempdir");
        let anteriores = ["ORGANIZADOR_HOME", "HOME", "USERPROFILE"]
            .into_iter()
            .map(|k| (k, std::env::var_os(k)))
            .collect();
        std::env::set_var("ORGANIZADOR_HOME", home_org.path());
        Entorno {
            _cerrojo: cerrojo,
            home_org,
            tmp,
            anteriores,
        }
    }

    /// Carpeta `trabajo` dentro del directorio temporal (fixture `carpeta`).
    pub fn carpeta(&self) -> PathBuf {
        let c = self.tmp.path().join("trabajo");
        fs::create_dir_all(&c).expect("crear carpeta");
        c
    }

    /// Apunta la carpeta personal a `ruta` (`HOME` y `USERPROFILE`).
    pub fn con_home(&self, ruta: &Path) {
        std::env::set_var("HOME", ruta);
        std::env::set_var("USERPROFILE", ruta);
    }

    /// Sin `ORGANIZADOR_HOME`.
    pub fn sin_organizador_home(&self) {
        std::env::remove_var("ORGANIZADOR_HOME");
    }
}

impl Drop for Entorno {
    fn drop(&mut self) {
        for (k, v) in &self.anteriores {
            match v {
                Some(v) => std::env::set_var(k, v),
                None => std::env::remove_var(k),
            }
        }
    }
}

/// Segundos Unix de `anio-mes-dia 12:00` en hora local (`ts` de `conftest.py`).
pub fn ts(anio: i32, mes: u32, dia: u32) -> i64 {
    Local
        .with_ymd_and_hms(anio, mes, dia, 12, 0, 0)
        .single()
        .expect("fecha local válida")
        .timestamp()
}

/// Crea un archivo (y sus carpetas) con ese contenido y, opcionalmente, fecha de modificación.
pub fn crear(ruta: &Path, contenido: &str, mtime: Option<i64>) -> PathBuf {
    fs::create_dir_all(ruta.parent().expect("padre")).expect("crear carpetas");
    fs::write(ruta, contenido).expect("escribir");
    if let Some(t) = mtime {
        let momento = std::time::UNIX_EPOCH + std::time::Duration::from_secs(t as u64);
        let archivo = std::fs::File::options()
            .write(true)
            .open(ruta)
            .expect("abrir");
        archivo.set_modified(momento).expect("mtime");
    }
    ruta.to_path_buf()
}

/// `crear` con contenido `"x"` y sin fecha.
pub fn mk(ruta: &Path) -> PathBuf {
    crear(ruta, "x", None)
}

/// Archivos regulares bajo `carpeta`, relativos y con `/`, ordenados.
pub fn archivos(carpeta: &Path) -> Vec<String> {
    let mut v = Vec::new();
    recorrer(carpeta, carpeta, &mut v);
    v.sort();
    v
}

fn recorrer(base: &Path, dir: &Path, v: &mut Vec<String>) {
    for e in fs::read_dir(dir).expect("leer") {
        let e = e.expect("entrada");
        let t = e.file_type().expect("tipo");
        if t.is_dir() {
            recorrer(base, &e.path(), v);
        } else if t.is_file() {
            let rel = e.path().strip_prefix(base).expect("prefijo").to_path_buf();
            let partes: Vec<String> = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            v.push(partes.join("/"));
        }
    }
}

pub fn leer(ruta: &Path) -> String {
    fs::read_to_string(ruta).expect("leer archivo")
}

/// Nombres (no rutas) de los hijos directos de `dir`, ordenados.
pub fn nombres(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .expect("leer")
        .map(|e| {
            e.expect("entrada")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    v.sort();
    v
}

pub fn nombre(p: &Path) -> String {
    p.file_name()
        .expect("nombre")
        .to_string_lossy()
        .into_owned()
}
