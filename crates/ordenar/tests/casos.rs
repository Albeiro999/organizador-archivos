//! Casos grabados del CLI original (`rust/app-cases/*.toml`), verificados con `trycmd`.
//! Los casos no se editan: son la referencia del comportamiento de la versión Python.

#[cfg(target_os = "linux")]
#[test]
fn casos_grabados() {
    trycmd::TestCases::new()
        .case("../../rust/app-cases/*.toml")
        .run();
}
