//! Modo interactivo (sin argumentos y con terminal), probado en proceso con
//! entrada simulada. Port de `test_interactivo_*`.

use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Mutex;

use ordenar::{main_con, Es};

static ENTORNO: Mutex<()> = Mutex::new(());

struct Ctx {
    _g: std::sync::MutexGuard<'static, ()>,
    tmp: tempfile::TempDir,
    previo: Option<std::ffi::OsString>,
}

impl Ctx {
    fn nuevo() -> Self {
        let g = ENTORNO.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::tempdir().unwrap();
        let previo = std::env::var_os("ORGANIZADOR_HOME");
        std::env::set_var("ORGANIZADOR_HOME", tmp.path().join("org_home"));
        Ctx { _g: g, tmp, previo }
    }

    fn carpeta(&self) -> PathBuf {
        let c = self.tmp.path().join("trabajo");
        fs::create_dir_all(&c).unwrap();
        c
    }

    /// Ejecuta el modo interactivo con estas líneas de entrada.
    fn interactivo(&self, entrada: &str) -> (i32, String, String) {
        let mut stdin = Cursor::new(entrada.as_bytes().to_vec());
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let codigo = {
            let mut es = Es {
                stdin: &mut stdin,
                stdout: &mut out,
                stderr: &mut err,
            };
            main_con(&[], true, &mut es)
        };
        (
            codigo,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }
}

impl Drop for Ctx {
    fn drop(&mut self) {
        match &self.previo {
            Some(v) => std::env::set_var("ORGANIZADOR_HOME", v),
            None => std::env::remove_var("ORGANIZADOR_HOME"),
        }
    }
}

#[test]
fn confirma_mueve_y_deshace() {
    let t = Ctx::nuevo();
    let c = t.carpeta();
    fs::write(c.join("a.jpg"), "x").unwrap();
    let (codigo, out, _) = t.interactivo(&format!("\"{}\"\ns\n\n", c.display()));
    assert_eq!(codigo, 0);
    assert!(c.join("Imágenes/a.jpg").exists());
    assert!(out.starts_with("Organizador de archivos\nOrdena una carpeta"));
    assert!(out.contains("¿Mover estos archivos? (s/n): "));
    assert!(out.contains("Si te arrepentís, escribí 'deshacer' como carpeta.\n"));
    let (codigo, out, _) = t.interactivo("deshacer\n\n");
    assert_eq!(codigo, 0);
    assert!(c.join("a.jpg").exists());
    assert!(out.contains("se restauraron 1 archivo."));
}

#[test]
fn sin_confirmar_no_mueve() {
    let t = Ctx::nuevo();
    let c = t.carpeta();
    fs::write(c.join("a.jpg"), "x").unwrap();
    let (codigo, _, _) = t.interactivo(&format!("{}\nn\n\n", c.display()));
    assert_eq!(codigo, 0);
    assert!(c.join("a.jpg").exists());
    assert!(!c.join("Imágenes").exists());
}

#[test]
fn fin_de_entrada_termina_con_salto_de_linea() {
    let t = Ctx::nuevo();
    let (codigo, out, _) = t.interactivo("");
    assert_eq!(codigo, 0);
    assert!(out.ends_with("Enter para salir): \n"));
}

#[test]
fn fin_de_entrada_en_la_confirmacion_conserva_el_codigo() {
    let t = Ctx::nuevo();
    let c = t.carpeta();
    fs::write(c.join("a.jpg"), "x").unwrap();
    let (codigo, out, _) = t.interactivo(&format!("{}\n", c.display()));
    assert_eq!(codigo, 0);
    assert!(out.ends_with("(s/n): \n"));
    assert!(c.join("a.jpg").exists());
}

#[test]
fn carpeta_invalida_vuelve_a_preguntar() {
    let t = Ctx::nuevo();
    let (codigo, out, err) = t.interactivo("noexiste\n\n");
    assert_eq!(codigo, 1); // el último código es el del último intento
    assert_eq!(err, "Error: La carpeta 'noexiste' no existe.\n");
    assert_eq!(out.matches("Carpeta a ordenar").count(), 2);
}

#[test]
fn quita_comillas_y_respuestas_si() {
    let t = Ctx::nuevo();
    let c = t.carpeta();
    fs::write(c.join("a.jpg"), "x").unwrap();
    let (codigo, _, _) = t.interactivo(&format!("  '{}'  \nSÍ\n\n", c.display()));
    assert_eq!(codigo, 0);
    assert!(c.join("Imágenes/a.jpg").exists());
}
