//! Configuración guardada en `<ORGANIZADOR_HOME o ~/.organizador>/config.json`.
//!
//! Sin dependencias de ventanas. Un archivo ausente o dañado nunca da error:
//! se usan los valores por defecto.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use organizador_core::historial;
use organizador_core::nucleo::{Modo, Opciones};
use serde::{Deserialize, Serialize};

/// Preferencia de tema de la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PrefTema {
    /// Seguir al sistema.
    #[default]
    Sistema,
    /// Siempre claro.
    Claro,
    /// Siempre oscuro.
    Oscuro,
}

/// Lo que se recuerda entre una sesión y otra.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Carpetas agregadas.
    pub carpetas: Vec<PathBuf>,
    /// Modo: `tipo`, `fecha` o `tipo-fecha`.
    pub modo: String,
    /// Incluir subcarpetas.
    pub recursivo: bool,
    /// Incluir archivos ocultos.
    pub incluir_ocultos: bool,
    /// Patrones a excluir, tal como se escriben (`*.tmp, *.log`).
    pub excluir: String,
    /// Tema.
    pub tema: PrefTema,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            carpetas: Vec::new(),
            modo: Modo::Tipo.as_str().to_string(),
            recursivo: false,
            incluir_ocultos: false,
            excluir: String::new(),
            tema: PrefTema::Sistema,
        }
    }
}

impl Config {
    /// Carpeta base: `$ORGANIZADOR_HOME` o `~/.organizador` (la misma del historial).
    pub fn directorio_base() -> Option<PathBuf> {
        historial::directorio_historial()
            .ok()
            .and_then(|d| d.parent().map(Path::to_path_buf))
    }

    /// Ruta de `config.json`.
    pub fn ruta_por_defecto() -> Option<PathBuf> {
        Self::directorio_base().map(|d| d.join("config.json"))
    }

    /// Lee la configuración; si no existe o está dañada, devuelve la de fábrica.
    pub fn cargar(ruta: &Path) -> Config {
        fs::read(ruta)
            .ok()
            .and_then(|b| serde_json::from_slice::<Config>(&b).ok())
            .unwrap_or_default()
    }

    /// Guarda de forma atómica (archivo temporal + renombrar).
    pub fn guardar(&self, ruta: &Path) -> io::Result<()> {
        if let Some(dir) = ruta.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        let tmp = ruta.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, ruta)
    }

    /// Modo como valor del núcleo (`Tipo` si el texto no se reconoce).
    pub fn modo(&self) -> Modo {
        self.modo.parse().unwrap_or_default()
    }

    /// Opciones de planificación según la configuración.
    pub fn opciones(&self) -> Opciones {
        Opciones {
            recursivo: self.recursivo,
            incluir_ocultos: self.incluir_ocultos,
            excluir: separar_patrones(&self.excluir),
        }
    }
}

/// Separa `"*.tmp, *.log  thumbs.db"` en patrones (por comas, punto y coma o espacios).
pub fn separar_patrones(texto: &str) -> Vec<String> {
    texto
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("sub").join("config.json");
        let c = Config {
            carpetas: vec![PathBuf::from("/tmp/a"), PathBuf::from("/tmp/b")],
            modo: "tipo-fecha".into(),
            recursivo: true,
            incluir_ocultos: true,
            excluir: "*.tmp, *.log".into(),
            tema: PrefTema::Oscuro,
        };
        c.guardar(&ruta).unwrap();
        assert_eq!(Config::cargar(&ruta), c);
        assert_eq!(c.modo(), Modo::TipoFecha);
        assert_eq!(c.opciones().excluir, vec!["*.tmp", "*.log"]);
        assert!(!ruta.with_extension("json.tmp").exists());
    }

    #[test]
    fn ausente_o_danada_da_valores_por_defecto() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("config.json");
        assert_eq!(Config::cargar(&ruta), Config::default());
        fs::write(&ruta, "{esto no es json").unwrap();
        assert_eq!(Config::cargar(&ruta), Config::default());
    }

    #[test]
    fn campos_faltantes_y_modo_invalido() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("config.json");
        fs::write(&ruta, r#"{"modo":"loco","tema":"claro"}"#).unwrap();
        let c = Config::cargar(&ruta);
        assert_eq!(c.tema, PrefTema::Claro);
        assert_eq!(c.modo(), Modo::Tipo);
        assert!(c.carpetas.is_empty());
    }

    #[test]
    fn patrones() {
        assert_eq!(separar_patrones(""), Vec::<String>::new());
        assert_eq!(
            separar_patrones(" *.tmp,, *.log; thumbs.db "),
            vec!["*.tmp", "*.log", "thumbs.db"]
        );
    }
}
