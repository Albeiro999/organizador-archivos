//! Lo que se le puede pasar a `organizador.exe`.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::pedidos::Pedido;
use crate::sistema::SEGUNDO_PLANO;

/// Qué hacer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Orden {
    /// Mostrar la ventana (o pedírselo a la que ya está abierta).
    Ventana(Pedido),
    /// Cuidar las carpetas sin ventana.
    SegundoPlano,
    /// Pedirle a todo lo que esté abierto que termine. Lo usa el instalador.
    Cerrar,
    /// Decir la versión.
    Version,
}

/// Interpreta los argumentos. Lo que no se entiende se ignora: la ventana abre igual.
pub fn leer(argumentos: impl IntoIterator<Item = OsString>) -> Orden {
    let mut carpetas = Vec::new();
    let mut pedido = None;
    let mut solo_carpetas = false;
    for a in argumentos {
        match a.to_str() {
            _ if solo_carpetas => carpetas.push(ruta(a)),
            Some("--") => solo_carpetas = true,
            Some(SEGUNDO_PLANO) => return Orden::SegundoPlano,
            Some("--cerrar") => return Orden::Cerrar,
            Some("--version" | "-V") => return Orden::Version,
            Some("--historial") => pedido = Some(Pedido::Historial),
            Some("--automatico") => pedido = Some(Pedido::Automatico),
            Some(x) if x.starts_with("--") || x.is_empty() => {}
            _ => carpetas.push(ruta(a)),
        }
    }
    Orden::Ventana(match pedido {
        Some(p) if carpetas.is_empty() => p,
        _ => Pedido::Abrir { carpetas },
    })
}

/// Con qué argumentos se abre una ventana que atienda ese pedido.
pub fn para(p: &Pedido) -> Vec<OsString> {
    match p {
        Pedido::Historial => vec!["--historial".into()],
        Pedido::Automatico => vec!["--automatico".into()],
        Pedido::Abrir { carpetas } if !carpetas.is_empty() => std::iter::once("--".into())
            .chain(carpetas.iter().map(|c| c.clone().into_os_string()))
            .collect(),
        _ => Vec::new(),
    }
}

/// Windows pasa `"D:\"` como `D:"`: la barra final se come la comilla.
fn ruta(a: OsString) -> PathBuf {
    match a.to_str().and_then(|s| s.strip_suffix('"')) {
        Some(s) if cfg!(windows) => PathBuf::from(format!("{s}\\")),
        _ => PathBuf::from(a),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(v: &[&str]) -> Orden {
        leer(v.iter().map(OsString::from))
    }

    fn abrir(v: &[&str]) -> Orden {
        Orden::Ventana(Pedido::Abrir {
            carpetas: v.iter().map(PathBuf::from).collect(),
        })
    }

    #[test]
    fn lo_que_se_entiende() {
        assert_eq!(l(&[]), abrir(&[]));
        assert_eq!(l(&["a", "b c"]), abrir(&["a", "b c"]));
        assert_eq!(l(&["--raro", "", "a"]), abrir(&["a"]));
        assert_eq!(l(&["--", "--cerrar"]), abrir(&["--cerrar"]));
        assert_eq!(l(&["--segundo-plano"]), Orden::SegundoPlano);
        assert_eq!(l(&["--cerrar"]), Orden::Cerrar);
        assert_eq!(l(&["--historial"]), Orden::Ventana(Pedido::Historial));
        #[cfg(windows)]
        assert_eq!(l(&["D:\""]), abrir(&["D:\\"]));
    }

    #[test]
    fn ida_y_vuelta() {
        for p in [
            Pedido::Historial,
            Pedido::Automatico,
            Pedido::Abrir { carpetas: vec![] },
            Pedido::Abrir {
                carpetas: vec!["--version".into(), "x y".into()],
            },
        ] {
            assert_eq!(leer(para(&p)), Orden::Ventana(p));
        }
    }
}
