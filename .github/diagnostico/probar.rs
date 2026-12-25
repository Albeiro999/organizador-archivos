use organizador_sistema::escritorio::{abrir, inicio, instancia, menu, pantalla, red};
use std::path::Path;
use std::time::Duration;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let exe = Path::new(a.get(1).map_or("", |s| s));
    match a[0].as_str() {
        "poner" => {
            println!("menu: {:?} -> {}", menu::activar(exe, "Ordenar con Organizador"), menu::activo(exe));
            println!("inicio: {:?} -> {:?}", inicio::activar(exe, "--segundo-plano"), inicio::estado(exe));
        }
        "estado" => println!("menu {} inicio {:?}", menu::activo(exe), inicio::estado(exe)),
        "sacar" => {
            println!("menu: {:?} -> {}", menu::desactivar(), menu::activo(exe));
            println!("inicio: {:?} -> {:?}", inicio::desactivar(), inicio::estado(exe));
        }
        "zona" => println!("{:?} animaciones {}", pantalla::zona_util(), pantalla::animaciones()),
        "barra" => pantalla::pintar_barra(a[1].parse().unwrap(), [0x1f, 0x6f, 0x5c], [0xff, 0xf3, 0xd6], true),
        "leer" => {
            let r = red::leer(&a[1], &a[2], 500_000, Duration::from_secs(20));
            println!("{:?}", r.map(|t| t.len()));
        }
        "abrir" => println!("{:?}", abrir::abrir(exe)),
        "mostrar-lento" => { println!("{:?}", abrir::mostrar_en_carpeta(exe)); std::thread::sleep(Duration::from_secs(6)); }
        "mostrar" => println!("{:?}", abrir::mostrar_en_carpeta(exe)),
        "cambio" => {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::Storage::FileSystem::{FileBasicInfo, GetFileInformationByHandleEx, FILE_BASIC_INFO};
            let f = std::fs::File::open(exe).unwrap();
            let mut i = FILE_BASIC_INFO::default();
            let r = unsafe { GetFileInformationByHandleEx(f.as_raw_handle(), FileBasicInfo, std::ptr::from_mut(&mut i).cast(), size_of::<FILE_BASIC_INFO>() as u32) };
            println!("{r} hace {} s", (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64) - (i.ChangeTime / 10_000_000 - 11_644_473_600));
        }
        "enlace" => println!("{:?}", abrir::abrir_enlace(&a[1])),
        "enviar" => println!("{:?}", instancia::enviar(exe, instancia::Papel::SegundoPlano, &a[2])),
        "largas" => {
            let largo = |c: char| exe.join(c.to_string().repeat(120)).join(c.to_string().repeat(120));
            for (c, nombre) in [('t', "nota larga.txt"), ('b', "a.bat"), ('d', "carpeta")] {
                let ext = |p: &Path| std::path::PathBuf::from(format!(r"\\?\{}", p.display()));
                let d = largo(c);
                std::fs::create_dir_all(ext(&d)).unwrap();
                let r = d.join(nombre);
                if c == 'd' { std::fs::create_dir(ext(&r)).unwrap() } else { std::fs::write(ext(&r), "@echo si > C:\\diag\\larga.txt").unwrap() }
                println!("abrir {nombre}: {:?}", abrir::abrir(&r));
                println!("mostrar {nombre}: {:?}", abrir::mostrar_en_carpeta(&r));
            }
        }
        "residente" => {
            use organizador_sistema::escritorio::{residente, Identidad};
            use residente::*;
            let yo = instancia::tomar(exe, instancia::Papel::SegundoPlano).unwrap().unwrap();
            let id = Identidad { id: "Organizador.Prueba2", nombre: "Prueba", icono_png: include_bytes!("../../organizador-gui/assets/icono-256.png") };
            let fin = std::time::Instant::now() + Duration::from_secs(25);
            residente::correr(&id, exe, &yo, &mut |r, e| {
                println!("{e:?}");
                if matches!(e, Evento::Tiempo) {
                    r.estado("fotos & videos && cosas");
                    println!("{:?}", r.avisar(&Aviso { titulo: "Título & <cosa>".into(), texto: "Texto".into(), accion: "cuerpo".into(), botones: vec![("Botón uno".into(), "b1".into()), ("Botón dos".into(), "b2".into())] }));
                    r.menu(&[Renglon::Opcion { id: "x".into(), texto: "a & b && c".into(), activa: true }, Renglon::Opcion { id: "y".into(), texto: "apagada".into(), activa: false }]);
                }
                if std::time::Instant::now() > fin { Siguiente::Salir } else { Siguiente::Esperar(Duration::from_secs(5)) }
            }).unwrap();
        }
        x => panic!("{x}"),
    }
}
