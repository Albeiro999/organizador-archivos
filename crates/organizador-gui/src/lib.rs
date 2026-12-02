//! Organizador de archivos: aplicación de escritorio (eframe/egui).
//!
//! Los módulos sin dependencia de ventanas (`config`, `resumen`, `modelo`) se
//! pueden probar sin abrir nada; `app`, `widgets`, `iconos` y `tema` dibujan.
#![forbid(unsafe_code)]

pub mod app;
pub mod config;
pub mod historial;
pub mod iconos;
pub mod modelo;
pub mod ordenar;
pub mod resumen;
pub mod tema;
pub mod widgets;
