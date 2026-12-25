//! Una carpeta personal de mentira, para que las pruebas no toquen la de verdad.

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use tempfile::TempDir;

/// La carpeta de datos es una variable del proceso: las pruebas que la usan van de a una.
static DE_A_UNA: Mutex<()> = Mutex::new(());

/// Mientras exista, los datos del programa están adentro.
pub struct Casa {
    dir: TempDir,
    _turno: MutexGuard<'static, ()>,
}

impl Casa {
    pub fn nueva() -> Casa {
        let turno = DE_A_UNA.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("ORGANIZADOR_HOME", dir.path().join("datos"));
        Casa { dir, _turno: turno }
    }

    pub fn datos(&self) -> PathBuf {
        self.dir.path().join("datos")
    }

    /// Una carpeta con esos archivos. El contenido depende de la ruta.
    pub fn carpeta(&self, nombre: &str, archivos: &[&str]) -> PathBuf {
        // En macOS, la carpeta temporal es un enlace: el motor devuelve la ruta resuelta.
        let d = fs::canonicalize(self.dir.path()).unwrap().join(nombre);
        let d = PathBuf::from(d.to_string_lossy().trim_start_matches(r"\\?\"));
        fs::create_dir_all(&d).unwrap();
        for a in archivos {
            let r = d.join(a);
            fs::create_dir_all(r.parent().unwrap()).unwrap();
            fs::write(r, format!("contenido de {a}")).unwrap();
        }
        d
    }
}
