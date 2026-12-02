//! Incrusta el ícono en el .exe cuando se compila en Windows para Windows.
//! Si algo falla solo avisa (el programa funciona igual, con el ícono por defecto).

fn main() {
    println!("cargo:rerun-if-changed=assets/icono.ico");
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut recurso = winresource::WindowsResource::new();
            recurso.set_icon("assets/icono.ico");
            recurso.set("ProductName", "Organizador de archivos");
            recurso.set("FileDescription", "Organizador de archivos");
            if let Err(e) = recurso.compile() {
                println!("cargo:warning=no se pudo incrustar el ícono del .exe: {e}");
            }
        }
    }
}
