//! Le pone al `.exe` ícono, versión y manifiesto.

#[path = "../../empaquetado/recursos.rs"]
mod recursos;

fn main() {
    recursos::incrustar("organizador.exe", "Organizador de archivos");
}
