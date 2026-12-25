//! Si algo se rompe, que quede anotado: `errores.log`, en la carpeta de datos.
//!
//! Solo se guarda en esta computadora. No incluye nombres de archivos de la persona salvo
//! que formen parte del mensaje de error.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static RUTA: OnceLock<PathBuf> = OnceLock::new();

/// Para que el archivo no crezca sin límite.
const MAXIMO: u64 = 256 * 1024;

/// Desde ahora, todo error interno se anota en la carpeta `datos`.
pub fn vigilar(datos: &Path) {
    if RUTA.set(datos.join("errores.log")).is_err() {
        return;
    }
    let anterior = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let hilo = std::thread::current();
        anotar(&format!(
            "error interno en «{}»: {info}",
            hilo.name().unwrap_or("?")
        ));
        anterior(info);
    }));
}

/// Agrega una línea. Si no se puede escribir, no pasa nada.
pub fn anotar(texto: &str) {
    if let Some(r) = RUTA.get() {
        let _ = agregar(r, texto);
    }
}

/// Lo que hace falta saber para ayudar a alguien: la versión, el equipo y los últimos errores.
pub fn para_ayuda(equipo: &str) -> String {
    let mut t = format!(
        "Organizador de archivos {}\n{} {}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    if !equipo.is_empty() {
        t.push_str(equipo);
        t.push('\n');
    }
    let anotados = RUTA.get().and_then(|r| fs::read_to_string(r).ok());
    if let Some(e) = anotados {
        let lineas: Vec<&str> = e.lines().collect();
        t.push_str("\nÚltimos errores:\n");
        for l in &lineas[lineas.len().saturating_sub(20)..] {
            t.push_str(l);
            t.push('\n');
        }
    }
    match std::env::home_dir() {
        Some(casa) => sin_la_casa(&t, &casa),
        None => t,
    }
}

/// El texto puede terminar en una página pública: la carpeta personal suele tener el nombre
/// de la persona.
fn sin_la_casa(texto: &str, casa: &Path) -> String {
    match casa.to_string_lossy().trim_end_matches(['/', '\\']) {
        "" => texto.to_string(),
        c => texto.replace(c, "~"),
    }
}

/// Dónde se anotan.
pub fn ruta() -> Option<&'static Path> {
    RUTA.get().map(PathBuf::as_path)
}

fn agregar(ruta: &Path, texto: &str) -> std::io::Result<()> {
    if let Some(d) = ruta.parent() {
        fs::create_dir_all(d)?;
    }
    if fs::metadata(ruta).is_ok_and(|m| m.len() > MAXIMO) {
        fs::rename(ruta, ruta.with_extension("anterior.log"))?;
    }
    let mut f = OpenOptions::new().create(true).append(true).open(ruta)?;
    writeln!(
        f,
        "{} {} {} {}",
        organizador_core::historial::ahora_iso(),
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        texto.replace('\n', " ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anota_y_no_crece_sin_limite() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path().join("sub").join("errores.log");
        agregar(&r, "uno\ndos").unwrap();
        let s = fs::read_to_string(&r).unwrap();
        assert!(s.ends_with("uno dos\n") && s.lines().count() == 1);
        fs::write(&r, vec![b'x'; MAXIMO as usize + 1]).unwrap();
        agregar(&r, "tres").unwrap();
        assert!(fs::metadata(&r).unwrap().len() < 200);
        assert!(r.with_extension("anterior.log").exists());
    }

    #[test]
    fn el_nombre_de_la_persona_no_sale() {
        let casa = Path::new("/home/ana paz");
        assert_eq!(
            sin_la_casa("falló /home/ana paz/x.txt", casa),
            "falló ~/x.txt"
        );
        assert_eq!(sin_la_casa("falló /x", Path::new("/")), "falló /x");
    }
}
