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
        "mostrar" => println!("{:?}", abrir::mostrar_en_carpeta(exe)),
        "enlace" => println!("{:?}", abrir::abrir_enlace(&a[1])),
        "enviar" => println!("{:?}", instancia::enviar(exe, instancia::Papel::SegundoPlano, &a[2])),
        x => panic!("{x}"),
    }
}
