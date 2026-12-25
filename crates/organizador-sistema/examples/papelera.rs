//! Ensayo: `papelera RUTA...` las manda; `papelera --id RUTA...` dice qué archivo es cada una.
fn main() {
    let mut args = std::env::args_os().skip(1).peekable();
    let id = args.next_if(|a| a == "--id").is_some();
    for a in args {
        if id {
            let f = std::fs::File::open(&a).unwrap();
            println!("{a:?}: {:?}", organizador_sistema::archivos::identidad(&f));
            continue;
        }
        let r = organizador_sistema::escritorio::papelera::mandar(a.as_ref());
        println!("{a:?}: {r:?}; sigue: {}", std::path::Path::new(&a).symlink_metadata().is_ok());
    }
}
