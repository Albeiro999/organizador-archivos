//! Le pone al `.exe` ícono, versión y manifiesto.

#[path = "../../empaquetado/recursos.rs"]
mod recursos;

fn main() {
    recursos::incrustar("ordenar.exe", "Organizador de archivos (para la terminal)");
}
