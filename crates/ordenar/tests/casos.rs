//! Casos completos de la terminal (`tests/casos/*.toml`): argumentos, salida, código y
//! archivos resultantes. Si un cambio es a propósito, se actualizan con
//! `TRYCMD=overwrite cargo test -p ordenar --test casos` y se revisa el diff.

#[cfg(target_os = "linux")]
#[test]
fn casos() {
    trycmd::TestCases::new()
        // Nunca la carpeta personal de quien corre las pruebas. El historial va en la
        // carpeta temporal de cada caso (`ORGANIZADOR_HOME` en su `.toml`).
        .env("HOME", "/no-existe")
        .insert_var("[VERSION]", env!("CARGO_PKG_VERSION"))
        .expect("variable válida")
        .case("tests/casos/*.toml")
        .run();
}
