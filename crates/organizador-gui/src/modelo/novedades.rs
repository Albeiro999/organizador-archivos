//! Si hay una versión nueva. Es la única consulta que hace el programa por internet, no
//! manda ningún dato y se puede apagar.

use serde_json::Value;

use crate::ajustes::Ajustes;

/// Dónde se publican las versiones.
pub const SERVIDOR: &str = "api.github.com";
/// Una vez por semana.
const CADA: i64 = 7 * 24 * 60 * 60;

/// Qué se le pide al servidor.
pub fn ruta() -> String {
    format!(
        "/repos/{}/releases/latest",
        env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://github.com/")
    )
}

/// La página donde se baja la última versión.
pub fn pagina() -> String {
    format!("{}/releases/latest", env!("CARGO_PKG_REPOSITORY"))
}

/// La licencia del programa.
pub fn licencia() -> String {
    format!("{}/blob/main/LICENSE", env!("CARGO_PKG_REPOSITORY"))
}

/// Dónde contar un problema.
pub fn ayuda() -> String {
    format!("{}/issues", env!("CARGO_PKG_REPOSITORY"))
}

/// Si ya hay que preguntar. La primera vez no pregunta: recién se instaló.
pub fn toca(a: &Ajustes, ahora: i64) -> bool {
    match a.ultima_consulta {
        // Si el reloj se atrasó, no esperar meses.
        Some(u) => a.avisar_versiones && !(0..CADA).contains(&(ahora - u)),
        None => false,
    }
}

/// La versión publicada, si es más nueva que esta y está terminada.
pub fn interpretar(respuesta: &str) -> Option<String> {
    let v: Value = serde_json::from_str(respuesta).ok()?;
    let si = |c: &str| v.get(c).and_then(Value::as_bool).unwrap_or(false);
    if si("draft") || si("prerelease") {
        return None;
    }
    let nueva = v.get("tag_name")?.as_str()?.trim_start_matches('v');
    es_mas_nueva(nueva, env!("CARGO_PKG_VERSION")).then(|| nueva.to_string())
}

/// Si `a` es más nueva que `b`. Lo que no parece una versión nunca lo es.
pub fn es_mas_nueva(a: &str, b: &str) -> bool {
    let partes = |s: &str| -> Option<Vec<u64>> {
        let v: Vec<u64> = s
            .split('.')
            .map(|p| p.parse().ok())
            .collect::<Option<_>>()?;
        (v.len() == 3).then_some(v)
    };
    matches!((partes(a), partes(b)), (Some(a), Some(b)) if a > b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparar() {
        assert!(es_mas_nueva("2.0.1", "2.0.0"));
        assert!(es_mas_nueva("2.10.0", "2.9.9"));
        assert!(es_mas_nueva("2.0.10", "2.0.9") && !es_mas_nueva("2.0.9", "2.0.10"));
        for (a, b) in [
            ("2.0.0", "2.0.0"),
            ("1.9.9", "2.0.0"),
            ("3.0.0-beta", "2.0.0"),
            ("", "2.0.0"),
            ("9", "2.0.0"),
            ("99999999999999999999999.0.0", "2.0.0"),
        ] {
            assert!(!es_mas_nueva(a, b), "{a} {b}");
        }
    }

    #[test]
    fn la_respuesta_de_github() {
        let r = |t: &str, extra: &str| format!(r#"{{"tag_name":"{t}"{extra},"name":"x"}}"#);
        assert_eq!(interpretar(&r("v99.1.0", "")).as_deref(), Some("99.1.0"));
        assert_eq!(interpretar(&r("v99.1.0", r#","prerelease":true"#)), None);
        assert_eq!(interpretar(&r("v0.1.0", "")), None);
        assert_eq!(interpretar(&r("v99.<b>.0", "")), None);
        assert_eq!(interpretar(&r("v99.1.0", r#","draft":true"#)), None);
        assert_eq!(interpretar(r#"{"tag_name":99}"#), None);
        // Algo enorme, o anidado sin fin, no rompe nada.
        assert_eq!(interpretar(&"[".repeat(500_000)), None);
        assert_eq!(interpretar(&r(&"9".repeat(500_000), "")), None);
        assert_eq!(interpretar("<html>"), None);
        assert_eq!(interpretar("{}"), None);
        // Lo que se abre es siempre la página de este proyecto, diga lo que diga la respuesta.
        assert!(pagina().starts_with(env!("CARGO_PKG_REPOSITORY")));
        assert!(ruta().starts_with("/repos/") && ruta().ends_with("/releases/latest"));
    }

    #[test]
    fn cada_cuanto() {
        let mut a = Ajustes::default();
        assert!(!toca(&a, 1_000_000_000), "recién instalado");
        a.ultima_consulta = Some(1_000_000_000);
        assert!(!toca(&a, 1_000_000_000 + CADA - 1));
        assert!(toca(&a, 1_000_000_000 + CADA));
        assert!(toca(&a, 900_000_000), "reloj atrasado");
        a.avisar_versiones = false;
        assert!(!toca(&a, 1_000_000_000 + CADA));
    }
}
