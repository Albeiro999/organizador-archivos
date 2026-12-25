//! Los componentes. Todos se usan con `ui.add(…)`, salvo los que contienen otras cosas, que
//! tienen un `mostrar`. Para deshabilitar uno alcanza con `ui.add_enabled(false, …)`.

mod archivos;
mod base;
mod bloques;
mod botones;
mod campos;
mod controles;
mod dialogo;
mod elegir;
mod menus;
mod navegacion;
mod texto;

pub use archivos::{
    FilaArchivo, FilaCarpeta, Miniatura, RespuestaCarpeta, RespuestaFila, TarjetaCarpeta,
};
pub use bloques::{cuadro, cuadro_en, Aceptada, Aviso, Invitacion, Tono};
pub use botones::{Boton, BotonIcono, BotonPrincipal, Enlace};
pub use campos::{Buscador, Campo};
pub use controles::{Casilla, Interruptor, Marca, Opcion, Segmentos};
pub use dialogo::{Dialogo, Respuesta};
pub use elegir::OpcionCarpeta;
pub use menus::{menu, menu_derecho, Desplegable, ItemMenu};
pub use navegacion::{ItemRiel, Pestana, RespuestaPestana, Riel};
pub use texto::{cortar_en_el_medio, Nombre, Texto};
