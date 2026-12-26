//! Lo que se dicen entre sí la ventana, el proceso en segundo plano y las veces que se abre
//! el programa de más.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Un mensaje. Viaja como una línea de JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "que")]
pub enum Pedido {
    /// Mostrar la ventana, con estas carpetas si hay alguna.
    Abrir {
        /// Carpetas para ordenar.
        #[serde(default)]
        carpetas: Vec<PathBuf>,
    },
    /// Mostrar el historial.
    Historial,
    /// Mostrar la pantalla del modo automático.
    Automatico,
    /// Cambió lo que hay que cuidar, o cómo: volver a leerlo.
    Configuracion,
    /// Revisar las carpetas ahora.
    Revisar,
    /// Ordenar esta carpeta aunque sean muchos archivos juntos.
    Permitir {
        /// Carpeta.
        carpeta: PathBuf,
    },
    /// El segundo plano movió archivos: lo que se está mostrando puede haber cambiado.
    Novedades,
    /// Terminar (por ejemplo, para instalar otra versión).
    Cerrar,
    /// Algo de una versión más nueva: se ignora.
    #[serde(other)]
    Desconocido,
}

impl Pedido {
    /// Para mandarlo.
    pub fn a_texto(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Lo que llegó. Si no se entiende, se ignora.
    pub fn leer(texto: &str) -> Pedido {
        serde_json::from_str(texto).unwrap_or(Pedido::Desconocido)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        for p in [
            Pedido::Abrir {
                carpetas: vec!["C:\\Año \"nuevo\"\nx".into()],
            },
            Pedido::Abrir { carpetas: vec![] },
            Pedido::Permitir {
                carpeta: "/a".into(),
            },
            Pedido::Cerrar,
        ] {
            let t = p.a_texto();
            assert!(!t.contains('\n'), "{t}");
            assert_eq!(Pedido::leer(&t), p);
        }
        assert_eq!(Pedido::leer(r#"{"que":"volar"}"#), Pedido::Desconocido);
        assert_eq!(Pedido::leer("basura"), Pedido::Desconocido);
        assert_eq!(
            Pedido::leer(r#"{"que":"abrir"}"#),
            Pedido::Abrir { carpetas: vec![] }
        );
    }
}
