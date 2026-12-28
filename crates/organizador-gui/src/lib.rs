//! Aplicación de escritorio del organizador de archivos (eframe/egui).
#![forbid(unsafe_code)]

// En la página del programa dibuja el navegador: de eframe solo hace falta egui.
#[cfg(target_family = "wasm")]
extern crate organizador_web_egui as eframe;

pub mod ajustes;
#[cfg(not(target_family = "wasm"))]
pub mod app;
pub mod argumentos;
pub mod fallos;
pub mod formato;
pub mod miniaturas;
pub mod modelo;
pub mod pantallas;
pub mod pedidos;
pub mod segundo_plano;
pub mod sistema;
pub mod textos;
pub mod trabajos;
pub mod ui;
pub mod vista;
