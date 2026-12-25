//! Lo que Windows muestra de un `.exe`: ícono, datos de versión y manifiesto.
//!
//! Lo incluyen los `build.rs` de la ventana y de la terminal, así los dos salen iguales. Si algo
//! falla, falla la compilación: sin estos datos el programa aparece sin nombre ni ícono, y eso
//! recién se nota cuando ya está publicado.

use std::path::Path;

/// Español de Argentina.
const IDIOMA: u16 = 0x2c0a;

/// Incrusta los recursos en el programa que se está compilando. `archivo` es el nombre del
/// `.exe`; `descripcion`, el nombre que muestran el Administrador de tareas y las propiedades.
pub fn incrustar(archivo: &str, descripcion: &str) {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let icono = raiz.join("crates/organizador-gui/assets/icono.ico");
    let manifiesto = raiz.join("empaquetado/programa.manifest");
    for ruta in [&icono, &manifiesto, &raiz.join("empaquetado/recursos.rs")] {
        println!("cargo:rerun-if-changed={}", ruta.display());
    }
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    // El manifiesto pide cuatro números: no admite algo como «2.1.0-beta».
    let version = concat!(
        env!("CARGO_PKG_VERSION_MAJOR"),
        ".",
        env!("CARGO_PKG_VERSION_MINOR"),
        ".",
        env!("CARGO_PKG_VERSION_PATCH"),
        ".0"
    );
    let texto = std::fs::read_to_string(&manifiesto)
        .unwrap_or_else(|e| panic!("no se pudo leer {}: {e}", manifiesto.display()))
        .replace("{VERSION}", version);
    winresource::WindowsResource::new()
        .set_language(IDIOMA)
        .set_icon(&icono.display().to_string())
        .set_manifest(&texto)
        .set("ProductName", "Organizador de archivos")
        .set("FileDescription", descripcion)
        .set("CompanyName", "Albeiro999")
        .set("LegalCopyright", "© 2026 Albeiro999. Licencia MIT.")
        .set("OriginalFilename", archivo)
        .set("InternalName", archivo.trim_end_matches(".exe"))
        .compile()
        .unwrap_or_else(|e| panic!("no se pudieron incrustar los recursos de {archivo}: {e}"));
}
