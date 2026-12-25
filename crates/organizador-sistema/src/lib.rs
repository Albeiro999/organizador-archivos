//! Lo que depende del sistema operativo.
//!
//! Es el único crate del proyecto que puede llamar a funciones del sistema con
//! `unsafe`: el núcleo y la terminal lo tienen prohibido. Cada función tiene una
//! alternativa razonable en los sistemas donde no hay una equivalente directa.

pub mod archivos;
