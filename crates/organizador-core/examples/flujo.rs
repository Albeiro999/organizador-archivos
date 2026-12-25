//! Ensayo: el recorrido entero con la Papelera de verdad.
use organizador_core::apartadas::{mandar, pendientes};
use organizador_core::controlador as ctl;
use organizador_core::duplicados::{buscar, planes, Copia};
use organizador_core::historial::{listar, TipoOperacion};
use organizador_core::nucleo::{ensayar_deshacer, OpcionesDeshacer, Seguimiento};

fn main() {
    let mut args = std::env::args().skip(1);
    let que = args.next().unwrap();
    let raices: Vec<_> = args.map(std::path::PathBuf::from).collect();
    let mut s = Seguimiento { avance: &mut |_, _| {}, detener: &|| false };
    match que.as_str() {
        "apartar" => {
            let h = buscar(&raices, &mut |_| {}, &|| false).unwrap();
            for g in &h.grupos {
                println!("grupo {:?}", g.copias.iter().map(|c| &c.ruta).collect::<Vec<_>>());
            }
            let sobran: Vec<&Copia> = h.grupos.iter().flat_map(|g| &g.copias[1..]).collect();
            let p = planes(&raices, &h.grupos, &sobran).unwrap();
            let a = ctl::aplicar_planes(&p, TipoOperacion::Copias, None);
            for r in &a.registros {
                for m in &r.movimientos {
                    println!("apartada {} -> {} (queda {:?})", m.origen, m.destino, m.igual_a);
                }
            }
        }
        "ver" => {
            for a in pendientes().unwrap() {
                println!("pendiente {} (queda {})", a.ruta.display(), a.igual_a.display());
            }
        }
        "mandar" => {
            let v = pendientes().unwrap();
            println!("{:?}", mandar(&v, &organizador_sistema::escritorio::papelera::mandar, &mut s));
        }
        _ => {
            for r in listar().unwrap().into_iter().filter(|r| !r.deshecha) {
                println!("va a pasar: {:?}", ensayar_deshacer(&r));
                let d = ctl::deshacer_ids(&[r.id.unwrap()], OpcionesDeshacer::default(), &mut s).unwrap();
                println!("restaurados {} no encontrados {}", d.restaurados, d.no_encontrados.len());
            }
        }
    }
}
