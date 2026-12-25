//! La única consulta que el programa hace por internet: si hay una versión nueva.

use std::io;
use std::time::Duration;

/// Lee `https://{servidor}{ruta}` con la configuración de red del sistema (proxy incluido).
/// No manda ningún dato aparte del pedido. Falla si la respuesta no es 200 o pasa de `maximo`
/// bytes.
pub fn leer(_servidor: &str, _ruta: &str, _maximo: usize, _espera: Duration) -> io::Result<String> {
    Err(io::ErrorKind::Unsupported.into())
}
