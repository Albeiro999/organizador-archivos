//! El modelo entero, con archivos de verdad en una carpeta temporal.

use std::fs;
use std::sync::MutexGuard;
use std::time::UNIX_EPOCH;

use tempfile::TempDir;

use organizador_core::duplicados::Ventaja;
use organizador_sistema::escritorio::residente::{Evento, Siguiente};

use super::*;
use crate::segundo_plano::Cuidador;
use crate::sistema::prueba::DeMentira;

/// La carpeta de datos es una variable del proceso: estas pruebas van de a una.
static DE_A_UNA: Mutex<()> = Mutex::new(());

pub(crate) struct Banco {
    m: Option<Modelo>,
    pub(crate) sistema: Arc<DeMentira>,
    casa: TempDir,
    _turno: MutexGuard<'static, ()>,
}

impl Banco {
    pub(crate) fn nuevo() -> Banco {
        let turno = DE_A_UNA.lock().unwrap_or_else(|e| e.into_inner());
        let casa = tempfile::tempdir().unwrap();
        std::env::set_var("ORGANIZADOR_HOME", casa.path().join("datos"));
        Banco {
            m: None,
            sistema: Arc::new(DeMentira::default()),
            casa,
            _turno: turno,
        }
    }

    pub(crate) fn carpeta(&self, nombre: &str, archivos: &[&str]) -> PathBuf {
        // En macOS, la carpeta temporal es un enlace: el motor devuelve la ruta resuelta.
        let d = fs::canonicalize(self.casa.path()).unwrap().join(nombre);
        let d = PathBuf::from(d.to_string_lossy().trim_start_matches(r"\\?\"));
        fs::create_dir_all(&d).unwrap();
        for a in archivos {
            let r = d.join(a);
            fs::create_dir_all(r.parent().unwrap()).unwrap();
            fs::write(r, format!("contenido de {a}")).unwrap();
        }
        d
    }

    pub(crate) fn conocida(&mut self, nombre: &'static str, ruta: &Path) {
        Arc::get_mut(&mut self.sistema)
            .unwrap()
            .conocidos
            .push(Lugar {
                nombre,
                ruta: ruta.to_path_buf(),
            });
    }

    pub(crate) fn arrancar(&mut self) {
        self.apagar();
        let datos = core_historial::directorio_base().unwrap();
        let lectura = Ajustes::leer(&datos);
        self.m = Some(Modelo::nuevo(
            datos,
            lectura,
            self.sistema.clone(),
            Arc::new(|| {}),
        ));
    }

    pub(crate) fn apagar(&mut self) {
        if let Some(m) = self.m.take() {
            m.terminar();
        }
    }

    pub(crate) fn m(&mut self) -> &mut Modelo {
        self.m.as_mut().unwrap()
    }

    /// Deja pasar el tiempo hasta que se cumpla.
    #[track_caller]
    pub(crate) fn hasta(&mut self, que: &str, f: impl Fn(&Modelo) -> bool) {
        let limite = Instant::now() + Duration::from_secs(30);
        loop {
            let m = self.m();
            m.tick(Instant::now());
            if f(m) {
                return;
            }
            assert!(Instant::now() < limite, "nunca pasó: {que}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[track_caller]
    pub(crate) fn abrir(&mut self, ruta: &Path) {
        self.m().abrir(ruta);
        self.quieto();
    }

    /// Espera a que se le pida algo que empiece así al sistema.
    #[track_caller]
    pub(crate) fn pedido(&mut self, que: &str) -> String {
        let limite = Instant::now() + Duration::from_secs(10);
        loop {
            let hallado = self
                .sistema
                .tomar()
                .into_iter()
                .find(|p| p.starts_with(que));
            if let Some(p) = hallado {
                return p;
            }
            assert!(Instant::now() < limite, "nadie pidió: {que}");
            self.m().tick(Instant::now());
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Hasta que no quede nada por hacer.
    #[track_caller]
    pub(crate) fn quieto(&mut self) {
        self.hasta("que se quede quieto", quieto);
    }
}

/// Si no queda nada por hacer.
pub(crate) fn quieto(m: &Modelo) -> bool {
    m.operacion.is_none()
        && !m.contando
        && !m.historial.leyendo
        && !m.preparando_deshacer
        && !m.automatico.cambiando // lo que falta guardar pisaría lo que ponga la prueba
        && m.pestanas
            .iter()
            .all(|p| !p.analizando() && p.pendiente.is_none())
}

fn hay(d: &Path, r: &str) -> bool {
    d.join(r).exists()
}

/// Todos los archivos que hay adentro.
fn todo(d: &Path) -> Vec<String> {
    let mut v = Vec::new();
    let mut faltan = vec![d.to_path_buf()];
    while let Some(c) = faltan.pop() {
        for e in fs::read_dir(c).unwrap() {
            let r = e.unwrap().path();
            if r.is_dir() {
                faltan.push(r);
            } else {
                v.push(
                    r.strip_prefix(d)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    v.sort();
    v
}

fn indice(m: &Modelo, n: &str) -> u32 {
    let v = m.pestana().unwrap().vista().unwrap();
    (0..v.len() as u32)
        .find(|i| crate::vista::nombre(v.movimiento(*i)) == n)
        .unwrap_or_else(|| panic!("no está {n}"))
}

#[test]
fn ordenar_y_volver_atras() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("Downloads", &["a.jpg", "b.pdf", "c.mp3", "raro.jpg"]);
    b.conocida("Descargas", &d);
    b.conocida("Música", &d.join("no existe"));
    b.arrancar();
    b.hasta("contar lo conocido", |m| {
        m.conocidas.len() == 1 && matches!(&m.conocidas[0].cuanto, Cuanto::Lista(v) if v.len() == 4)
    });
    // La carpeta conocida ya estaba contada: se ve al instante.
    b.m().abrir(&d);
    assert_eq!(b.m().pestana().unwrap().cuenta().archivos, 4);
    assert_eq!(b.m().pestana().unwrap().nombre, "Descargas");
    b.quieto();
    assert!(b.m().pestana().unwrap().se_puede_ordenar());
    let raro = indice(b.m(), "raro.jpg");
    b.m().pestana_mut().unwrap().alternar(raro);

    b.m().ordenar(false);
    assert_eq!(b.m().operacion().unwrap().total(), 3);
    b.m().ordenar(false); // apretar dos veces no hace nada
    b.quieto();
    assert!(hay(&d, "Imágenes/a.jpg") && hay(&d, "PDF/b.pdf") && hay(&d, "raro.jpg"));
    let p = b.m().pestana().unwrap();
    let h = p.hecho.as_ref().unwrap();
    assert!(h.completo() && h.archivos == 3 && h.destinos.len() == 3);
    // Lo que se sacó sigue afuera.
    assert_eq!((p.vista().unwrap().len(), p.cuenta().total()), (1, 0));
    let ids = h.ids.clone();
    assert_eq!(b.m().historial().filas.as_ref().unwrap().len(), 1);

    b.m().pedir_deshacer(ids.clone());
    b.m().pedir_deshacer(ids);
    b.quieto();
    assert!(hay(&d, "a.jpg") && hay(&d, "b.pdf") && !hay(&d, "PDF"));
    let m = b.m();
    assert!(m.pestana().unwrap().hecho.is_none());
    assert_eq!(m.pestana().unwrap().vista().unwrap().len(), 4);
    let c = m.carteles().last().unwrap();
    assert_eq!(
        (c.tono, c.texto.as_str()),
        (Tono::Bien, "3 archivos volvieron a donde estaban")
    );
    // Lo que solo cuenta algo se va solo.
    let luego = Instant::now() + Duration::from_secs(60);
    m.tick(luego);
    assert!(m.carteles().is_empty());
}

#[test]
fn varias_a_la_vez_y_una_dentro_de_otra() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg", "sub/b.jpg", "sub/c.pdf"]);
    let sub = d.join("sub");
    b.arrancar();
    b.abrir(&sub);
    b.abrir(&d);
    b.m().cambiar_preferencias(|p| p.recursivo = true);
    b.quieto();
    assert_eq!(b.m().pestana().unwrap().cuenta().archivos, 3);
    b.m().ordenar(true);
    // Los dos de «sub» se mueven una sola vez.
    assert_eq!(b.m().operacion().unwrap().total(), 3);
    b.quieto();
    assert!(hay(&d, "Imágenes/a.jpg") && hay(&d, "sub/Imágenes/b.jpg"));
    let hechos: Vec<_> = b
        .m()
        .pestanas()
        .iter()
        .map(|p| p.hecho.as_ref().unwrap().archivos)
        .collect();
    assert_eq!(hechos, [2, 1]);
    let filas = b.m().historial().filas.clone().unwrap();
    let lote = b.m().historial().lote(&filas[0].id);
    assert_eq!(lote.len(), 2, "se pueden deshacer juntas");
    b.m().pedir_deshacer(lote);
    b.quieto();
    assert!(hay(&d, "a.jpg") && hay(&d, "sub/b.jpg") && !hay(&d, "sub/Imágenes"));
}

#[test]
fn dejar_uno_siempre_donde_esta_y_volver_atras() {
    use crate::vista::Renglon;
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["Contrato.pdf", "a.iso", "b.iso", "c.jpg"]);
    let otra = b.carpeta("otra", &["x.jpg"]);
    b.arrancar();
    b.abrir(&d);
    let otras = ["*.iso".to_string(), "*.bak".to_string()];
    b.m().cambiar_preferencias(|p| p.no_mover = otras.to_vec());
    let sueltos = |m: &Modelo| m.pestana().unwrap().vista().unwrap().len();
    let escrito = |m: &Modelo| m.pestana().unwrap().preferencias.no_mover.clone();
    b.quieto();
    assert_eq!(sueltos(b.m()), 2);

    b.m().dejar_siempre("Contrato.pdf");
    let c = b.m().carteles().last().unwrap().clone();
    assert_eq!(c.texto, "Contrato.pdf no se va a mover nunca");
    assert!(
        c.hasta.is_some(),
        "se va solo: también se puede desde el buscador"
    );
    b.quieto();
    assert_eq!(sueltos(b.m()), 1);
    // Desde el aviso, aunque ya se esté mirando otra carpeta. No toca lo demás.
    b.abrir(&otra);
    assert_eq!(b.m().carteles().len(), 1);
    b.m().hacer(c.botones[0].1.clone());
    b.quieto();
    assert!(b.m().carteles().is_empty(), "el aviso ya no corresponde");
    b.m().mostrar(Some(0));
    assert_eq!((sueltos(b.m()), escrito(b.m())), (2, otras.to_vec()));

    // Desde el buscador, que también encuentra los que se quedan.
    b.m().dejar_siempre("Contrato.pdf");
    b.quieto();
    let p = b.m().pestana_mut().unwrap();
    p.buscar("CONTRATO");
    let r = p.renglones();
    assert_eq!(r[0], Renglon::Titulo("Se quedan donde están".into(), 1));
    assert!(matches!(r[1..], [Renglon::Quieto(_)]), "{r:?}");
    let que = p.no_mover_de("contrato.PDF");
    assert_eq!(que, ["Contrato.pdf"]);
    b.m().volver_a_mover(&d, &que);
    b.quieto();
    assert!(
        b.m().carteles().is_empty(),
        "se volvió atrás de otra manera"
    );
    let r = b.m().pestana().unwrap().renglones();
    assert!(matches!(r[..], [_, Renglon::Archivo(_)]), "{r:?}");

    // «Mover también» saca lo que dejaba quieto a alguno, y nada más.
    assert_eq!(b.m().pestana().unwrap().no_mover_de("a.iso"), ["*.iso"]);
    b.m().mover_tambien(Motivo::Excluido);
    b.quieto();
    assert_eq!((sueltos(b.m()), escrito(b.m())), (4, vec!["*.bak".into()]));

    // Con la carpeta cerrada no queda nada que deshacer. Y de los avisos, el último.
    b.m().dejar_siempre("a.iso");
    b.m().dejar_siempre("b.iso");
    b.m().tick(Instant::now());
    let textos: Vec<_> = b.m().carteles().iter().map(|c| c.texto.clone()).collect();
    assert_eq!(textos, ["b.iso no se va a mover nunca"]);
    b.m().cerrar_pestana(0);
    b.quieto();
    assert!(b.m().carteles().is_empty());
}

/// Al ordenar varias se ve el resultado de una: tiene que saber lo que pasó con las demás.
#[test]
fn cada_carpeta_sabe_lo_que_paso_con_las_que_se_ordenaron_con_ella() {
    let mut b = Banco::nuevo();
    let nombres = ["Uno", "Dos", "Tres"];
    let d = nombres.map(|n| b.carpeta(n, &["a.jpg", "b.jpg", "c.pdf"]));
    b.arrancar();
    for d in &d {
        b.abrir(d);
    }
    b.m().mostrar(Some(0));
    // En una hay algo que no deja: un archivo que se llama como la carpeta de destino.
    fs::write(d[2].join("PDF"), "x").unwrap();
    b.m().ordenar(true);
    b.quieto();
    let hecho = |m: &Modelo, i: usize| m.pestanas()[i].hecho.clone();
    let h = hecho(b.m(), 0).unwrap();
    assert_eq!((h.archivos, h.otras.len()), (3, 2));
    assert_eq!(
        crate::textos::otras_ordenadas(Some(&h), &h.otras).unwrap(),
        "También se ordenaron Dos y Tres: 8 archivos en total."
    );
    let tercera = hecho(b.m(), 2).unwrap();
    assert_eq!(
        crate::textos::problema_en_otra(&tercera, "Tres").unwrap(),
        "En Tres, 1 archivo quedó sin mover"
    );
    assert_eq!(crate::textos::problema_en_otra(&h, "Uno"), None);

    // Deshacer solo una: en las otras ya no se cuenta.
    b.m().pedir_deshacer(h.ids);
    b.quieto();
    assert!(hay(&d[0], "a.jpg") && !hay(&d[1], "a.jpg") && !hay(&d[2], "a.jpg"));
    assert!(hecho(b.m(), 0).is_none());
    let h = hecho(b.m(), 1).unwrap();
    assert_eq!(
        crate::textos::otras_ordenadas(Some(&h), &h.otras).unwrap(),
        "También se ordenó Tres: 5 archivos en total."
    );
    // Y las que quedan, todas juntas.
    let ids = h.otras.iter().flat_map(|o| &o.ids).chain(&h.ids).cloned();
    let ids: Vec<String> = ids.collect();
    b.m().pedir_deshacer(ids);
    b.quieto();
    assert!(d.iter().all(|d| hay(d, "a.jpg") && hay(d, "c.pdf")));
    assert!(b.m().pestanas().iter().all(|p| p.hecho.is_none()));
    assert_eq!(
        b.m().carteles().last().unwrap().texto,
        "5 archivos volvieron a donde estaban"
    );

    // Si se detiene antes de llegar a la que se mira, lo de las demás se cuenta en un aviso.
    b.m().ordenar(true);
    b.quieto();
    let ids: Vec<u64> = b.m().pestanas().iter().map(|p| p.id).collect();
    let primera = hecho(b.m(), 0);
    // En la que tocaba cuando se detuvo no se llegó a mover nada.
    let detenida = Hecho {
        corte: Some((Corte::Detenida, 3)),
        ..Hecho::default()
    };
    for p in &mut b.m().pestanas {
        p.hecho = None;
    }
    b.m().mostrar(Some(2));
    b.m().termino_de_ordenar(Some(vec![
        (ids[0], primera),
        (ids[1], Some(detenida)),
        (ids[2], None),
    ]));
    let c = b.m().carteles().last().unwrap().clone();
    assert_eq!(c.texto, "Se ordenó Uno: 3 archivos en total.");
    assert_eq!(c.detalles, ["Se detuvo antes de llegar a Tres."]);
    assert!(matches!(&c.botones[0].1, Accion::Deshacer(v) if v.len() == 1));
    b.quieto();
}

/// Con un disco desconectado se dice cuál carpeta falta, y no todas las que se iban a deshacer.
#[test]
fn deshacer_varias_con_una_que_no_se_puede_abrir() {
    let mut b = Banco::nuevo();
    let d = ["Uno", "Dos"].map(|n| b.carpeta(n, &["a.jpg"]));
    b.arrancar();
    for d in &d {
        b.abrir(d);
    }
    b.m().ordenar(true);
    b.quieto();
    let h = b.m().pestanas()[0].hecho.clone().unwrap();
    let ids = h.ids.iter().chain(&h.otras[0].ids).cloned().collect();
    let otro_nombre = d[1].with_file_name("Dos de antes");
    fs::rename(&d[1], &otro_nombre).unwrap();
    b.m().pedir_deshacer(ids);
    b.quieto();
    let c = b.m().carteles().last().unwrap();
    assert_eq!(c.texto, "Ahora no se puede abrir Dos.");
    assert!(
        c.detalles[0].ends_with("si le cambiaste el nombre, volvé a ponerle el que tenía."),
        "{c:?}"
    );
    assert!(hay(&d[0], "Imágenes/a.jpg") && hay(&otro_nombre, "Imágenes/a.jpg"));
}

#[test]
fn cerrar_mientras_se_mueven_archivos() {
    let mut b = Banco::nuevo();
    let nombres: Vec<String> = (0..1500).map(|i| format!("{i}.jpg")).collect();
    let d = b.carpeta("d", &nombres.iter().map(String::as_str).collect::<Vec<_>>());
    b.arrancar();
    b.abrir(&d);
    // Detener antes de mover nada no deja una operación vacía en el historial.
    b.m().ordenar(false);
    b.m().detener();
    b.quieto();
    let h = b.m().pestana().unwrap().hecho.clone().unwrap();
    assert!(
        !h.completo() && (h.total() > 0) == !h.ids.is_empty(),
        "{h:?}"
    );
    b.m().pedir_deshacer(h.ids);
    b.quieto();

    b.m().ordenar(false);
    b.hasta("avanzar un poco", |m| {
        m.operacion().is_some_and(|o| o.hechos() > 20)
    });
    b.m().cerrar(false);
    assert_eq!(b.m().dialogo(), Some(&Dialogo::Cerrar));
    assert!(!b.m().puede_cerrar());
    b.m().cerrar_al_terminar(true);
    b.hasta("que se pueda cerrar", Modelo::puede_cerrar);
    b.apagar();
    // Lo que se alcanzó a mover está anotado y no se perdió nada.
    let r = core_historial::ultimo().unwrap().unwrap();
    let movidos = fs::read_dir(d.join("Imágenes")).map_or(0, |x| x.count());
    assert_eq!(r.movimientos.len(), movidos);
    let sueltos = fs::read_dir(&d).unwrap().count() - usize::from(movidos > 0);
    assert_eq!(sueltos + movidos, 1500);
    if movidos < 1500 {
        assert_eq!(r.corte, Some(core_historial::Corte::Detenida));
    }
    // Sin nada en curso, se cierra sin preguntar.
    b.arrancar();
    b.m().cerrar(false);
    assert!(b.m().puede_cerrar() && b.m().dialogo().is_none());
}

#[test]
fn elegir_a_mano_y_hacer_siempre_lo_mismo() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.xml", "b.xml", "c.pdf"]);
    b.arrancar();
    b.abrir(&d);
    let a = indice(b.m(), "a.xml");
    assert!(b.m().elegir_destino(a, Some("../afuera")).is_err());
    assert!(b.m().elegir_destino(a, Some(" ")).is_err());
    b.m().elegir_destino(a, Some("Facturas")).unwrap();
    b.quieto();
    let destinos = |m: &Modelo| {
        let v = m.pestana().unwrap().vista().unwrap().clone();
        let mut x: Vec<_> = v
            .plan
            .iter()
            .map(|m| {
                (
                    crate::vista::nombre(m).to_string(),
                    v.plan.carpeta_de(m).to_string(),
                )
            })
            .collect();
        x.sort();
        x.into_iter().map(|(_, c)| c).collect::<Vec<_>>()
    };
    let antes = destinos(b.m());
    assert_eq!((antes[0].as_str(), antes[2].as_str()), ("Facturas", "PDF"));
    assert_ne!(antes[1], "Facturas");
    assert_eq!(
        b.m().pestana().unwrap().sugerencia.as_ref().unwrap().otros,
        1
    );
    b.m().hacer(Accion::CrearRegla);
    b.quieto();
    assert_eq!(destinos(b.m()), ["Facturas", "Facturas", "PDF"]);
    assert!(b.m().pestana().unwrap().sugerencia.is_none());

    // Al volver a abrir el programa, todo sigue igual.
    b.arrancar();
    b.quieto();
    assert_eq!(b.m().pestana().unwrap().ruta, d);
    assert_eq!(b.m().ajustes().reglas.len(), 1);
    assert_eq!(destinos(b.m()), ["Facturas", "Facturas", "PDF"]);
}

#[test]
fn abrir_lo_que_arrastran() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg", "b.jpg"]);
    let otra = b.carpeta("otra", &[]);
    b.arrancar();
    b.m().atender(Pedido::Abrir {
        carpetas: vec![
            d.join("a.jpg"),
            d.join("b.jpg"),
            otra.clone(),
            otra.join("no está"),
        ],
    });
    assert!(b.m().al_frente() && !b.m().al_frente());
    b.hasta("abrir las tres", |m| m.pestanas.len() == 3);
    b.quieto();
    let m = b.m();
    assert_eq!(m.pestana().unwrap().ruta, d, "se muestra la primera");
    assert_eq!(m.pestanas()[0].cuenta().archivos, 2);
    assert_eq!(m.pestanas()[2].estado, Estado::NoDisponible);
    let raiz = PathBuf::from(if cfg!(windows) { r"C:\Windows" } else { "/etc" });
    b.abrir(&raiz);
    assert!(matches!(
        b.m().pestana().unwrap().estado,
        Estado::Rechazada(_)
    ));
    // Cerrar deja elegida la de al lado; cerrar todas, la pantalla de inicio.
    b.m().cerrar_pestana(3);
    assert_eq!(b.m().actual(), Some(2));
    b.m().cerrar_pestana(0);
    assert_eq!(b.m().actual(), Some(1));
    b.m().cerrar_pestana(1);
    b.m().cerrar_pestana(0);
    b.m().cerrar_pestana(0);
    assert_eq!((b.m().actual(), b.m().pestanas().len()), (None, 0));
}

#[test]
fn antes_de_volver_atras_avisa_lo_que_no_se_espera() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg", "b.jpg", "c.jpg"]);
    b.arrancar();
    b.abrir(&d);
    b.m().ordenar(false);
    b.quieto();
    let ids = b.m().pestana().unwrap().hecho.as_ref().unwrap().ids.clone();
    fs::remove_file(d.join("Imágenes/a.jpg")).unwrap();
    fs::write(d.join("b.jpg"), "otro").unwrap();
    b.m().pedir_deshacer(ids.clone());
    b.hasta("preguntar", |m| m.dialogo().is_some());
    let Some(Dialogo::Deshacer(p)) = b.m().dialogo().cloned() else {
        panic!("otro diálogo");
    };
    assert_eq!(
        (
            p.ensayo.vuelven,
            p.ensayo.no_estan,
            p.ensayo.ocupados,
            p.total
        ),
        (1, 1, 1, 3)
    );
    b.m().cancelar_dialogo();
    assert!(!hay(&d, "c.jpg"), "todavía no se tocó nada");
    b.m().pedir_deshacer(ids);
    b.hasta("preguntar otra vez", |m| m.dialogo().is_some());
    b.m().confirmar_deshacer(false);
    b.quieto();
    assert!(hay(&d, "c.jpg") && hay(&d, "Imágenes/b.jpg"));
    let c = b.m().carteles().last().unwrap().clone();
    assert_eq!(c.tono, Tono::Aviso);
    assert!(c.hasta.is_none(), "se queda hasta que lo cierren");
    let (texto, accion) = c.botones[0].clone();
    assert_eq!(texto, "Devolver con otro nombre");
    b.m().hacer(accion);
    b.quieto();
    assert!(hay(&d, "b (1).jpg") && !hay(&d, "Imágenes"));
    assert_eq!(fs::read_to_string(d.join("b.jpg")).unwrap(), "otro");
}

#[test]
fn buscar_donde_quedo_y_olvidar() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["Presupuesto baño.pdf", "foto.jpg"]);
    b.arrancar();
    b.abrir(&d);
    b.m().ordenar(false);
    b.quieto();
    b.m().ir_a(Seccion::Historial);
    b.quieto();
    b.m().buscar_en_historial("bano presu");
    b.hasta("encontrar", |m| m.historial().hallados.is_some());
    let h = b.m().historial();
    let hallados = h.hallados.as_ref().unwrap();
    assert_eq!((hallados.len(), h.coinciden), (1, 1));
    assert!(
        hallados[0].esta
            && hallados[0]
                .archivo
                .ruta
                .ends_with("PDF/Presupuesto baño.pdf")
    );
    let presupuesto = hallados[0].archivo.clone();
    let ruta = presupuesto.ruta.clone();
    b.m().mostrar_en_carpeta(&ruta);
    assert!(b.pedido("mostrar").ends_with("Presupuesto baño.pdf"));
    // Lo que se borra del historial también desaparece de la búsqueda.
    let id = b.m().historial().filas.as_ref().unwrap()[0].id.clone();
    b.m().preguntar(Dialogo::Olvidar(id));
    b.m().confirmar_olvidar();
    b.hasta("olvidar", |m| {
        m.historial().filas.as_ref().is_some_and(|f| f.is_empty())
    });
    b.hasta("buscar de nuevo", |m| {
        m.historial()
            .hallados
            .as_ref()
            .is_some_and(|h| h.is_empty())
    });
    assert!(hay(&d, "PDF/Presupuesto baño.pdf"));
}

#[test]
fn buscar_un_archivo_y_devolver_solo_ese() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("Descargas", &["contrato.pdf", "foto.jpg", "otra.jpg"]);
    b.arrancar();
    b.abrir(&d);
    b.m().ordenar(false);
    b.quieto();
    b.m().ir_a(Seccion::Historial);
    let buscar = |b: &mut Banco, que: &str| {
        b.m().buscar_en_historial(que);
        b.hasta("encontrar", |m| m.historial().hallados.is_some());
        b.m().historial().hallados.clone().unwrap()
    };
    let contrato = buscar(&mut b, "contrato").remove(0).archivo;
    b.m().devolver(contrato, false);
    b.quieto();
    assert!(hay(&d, "contrato.pdf") && !hay(&d, "PDF"));
    assert!(hay(&d, "Imágenes/foto.jpg") && hay(&d, "Imágenes/otra.jpg"));
    let cartel = b.m().carteles().last().unwrap().clone();
    assert_eq!(cartel.texto, "contrato.pdf volvió a Descargas");
    // Ya no se busca lo que volvió, y el resto se puede deshacer.
    b.hasta("buscar de nuevo", |m| {
        m.historial()
            .hallados
            .as_ref()
            .is_some_and(|h| h.is_empty())
    });
    // Con su lugar ocupado no pisa: ofrece devolverlo con otro nombre.
    fs::write(d.join("foto.jpg"), "otra foto").unwrap();
    let foto = buscar(&mut b, "foto").remove(0).archivo;
    b.m().devolver(foto, false);
    b.quieto();
    assert!(hay(&d, "Imágenes/foto.jpg"));
    let cartel = b.m().carteles().last().unwrap().clone();
    let (texto, accion) = cartel.botones[0].clone();
    assert_eq!(texto, "Devolver con otro nombre");
    b.m().hacer(accion);
    b.quieto();
    assert_eq!(fs::read(d.join("foto.jpg")).unwrap(), b"otra foto");
    assert!(hay(&d, "foto (1).jpg") && hay(&d, "Imágenes/otra.jpg"));
}

#[test]
fn ver_lo_que_movio_una_operacion_y_devolver_de_a_uno() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("Descargas", &["b.pdf", "A.pdf", "foto.jpg"]);
    let otra = b.carpeta("Escritorio", &["c.pdf"]);
    b.arrancar();
    for c in [&otra, &d] {
        b.abrir(c);
        b.m().ordenar(false);
        b.quieto();
    }
    b.m().ir_a(Seccion::Historial);
    b.quieto();
    let id = b.m().historial().filas.as_ref().unwrap()[0].id.clone();
    b.m().ver_operacion(&id);
    let nombres = |m: &Modelo| -> Option<Vec<String>> {
        let v = m.historial().viendo.as_ref()?.archivos.as_ref()?;
        Some(v.iter().map(|x| x.archivo.nombre.clone()).collect())
    };
    // Los de esa operación y no los de la otra, por carpeta y por nombre.
    b.hasta("ver los archivos", |m| nombres(m).is_some());
    assert_eq!(nombres(b.m()).unwrap(), ["foto.jpg", "A.pdf", "b.pdf"]);
    let devolver = |b: &mut Banco| {
        let v = b.m().historial().viendo.as_ref().unwrap();
        let a = v.archivos.as_ref().unwrap()[0].archivo.clone();
        b.m().devolver(a, false);
        b.quieto();
    };
    devolver(&mut b);
    assert!(hay(&d, "foto.jpg") && hay(&d, "PDF/A.pdf"));
    b.hasta("que se vaya de la lista", |m| {
        nombres(m).is_some_and(|n| n == ["A.pdf", "b.pdf"])
    });
    // Cuando volvieron todos no queda nada que ver.
    devolver(&mut b);
    b.hasta("que quede uno", |m| {
        nombres(m).is_some_and(|n| n == ["b.pdf"])
    });
    devolver(&mut b);
    b.hasta("volver a la lista", |m| m.historial().viendo.is_none());
    assert!(hay(&d, "A.pdf") && hay(&d, "b.pdf") && !hay(&d, "PDF"));
    assert!(hay(&otra, "PDF/c.pdf"));
}

#[test]
fn un_programa_no_se_desarma_sin_preguntar() {
    let mut b = Banco::nuevo();
    let d = b.carpeta(
        "juego",
        &["juego.exe", "motor.dll", "datos.pak", "leeme.txt"],
    );
    b.arrancar();
    b.abrir(&d);
    assert!(b.m().pestana().unwrap().advertencia().is_some());
    b.m().ordenar(false);
    assert!(b.m().operacion().is_none());
    b.m().pestana_mut().unwrap().ordenar_igual = true;
    assert!(b.m().pestana().unwrap().se_puede_ordenar());
}

/// La persona lo enciende en la ventana, el otro proceso hace su trabajo y la ventana lo
/// cuenta y lo deshace.
#[test]
fn mantener_ordenada_una_carpeta() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("Descargas", &["a.pdf", "b.jpg", "Viaje/foto.jpg"]);
    b.arrancar();
    b.m().mantener_ordenada(&d);
    assert!(b.m().automatico().cuida(&d), "se ve al instante");
    b.hasta("que quede andando", |m| m.automatico().en_marcha);
    assert_eq!(b.pedido("iniciar"), "iniciar");

    let hora = |h: u64| UNIX_EPOCH + Duration::from_secs(1_800_000_000 + 3600 * h);
    let mut c = Cuidador::nuevo(
        core_historial::directorio_base().unwrap(),
        b.sistema.clone(),
    );
    assert!(c.hasta_terminar(Evento::Tiempo, hora(0)).is_empty());
    fs::write(d.join("tarde.txt"), "llegó después").unwrap();
    assert!(c.hasta_terminar(Evento::Tiempo, hora(5)).is_empty());
    assert_eq!(c.hasta_terminar(Evento::Tiempo, hora(24)).len(), 1);
    assert!(hay(&d, "PDF/a.pdf") && hay(&d, "Imágenes/b.jpg"));
    assert!(hay(&d, "tarde.txt") && hay(&d, "Viaje/foto.jpg"));

    // La ventana se entera y lo muestra.
    b.m().atender(Pedido::Novedades);
    let ruta = d.clone();
    b.hasta("que muestre lo que guardó", move |m| {
        let s = m.automatico().situacion(&ruta);
        s.is_some_and(|s| s.guardados_en_la_semana == 2 && s.sueltos == 1)
    });
    b.quieto();
    let fila = b.m().historial().filas.as_ref().unwrap()[0].clone();
    assert_eq!(fila.tipo, TipoOperacion::Automatico);

    // Lo deshace desde la ventana: el otro proceso no lo vuelve a tocar.
    b.m().pedir_deshacer(vec![fila.id]);
    b.quieto();
    assert!(hay(&d, "a.pdf") && hay(&d, "b.jpg"));
    for h in 25..200 {
        c.hasta_terminar(Evento::Tiempo, hora(h));
    }
    assert!(hay(&d, "a.pdf") && hay(&d, "b.jpg") && hay(&d, "Documentos/tarde.txt"));

    // Al apagarla, el otro proceso termina solo.
    b.m().cambiar_automatico(&d, |v| v.activa = false);
    b.pedido("avisar Configuracion");
    let aviso = Evento::Mensaje(Pedido::Configuracion.a_texto());
    assert_eq!(c.al(aviso, hora(201)).1, Siguiente::Salir);
}

/// Cambiar una regla con la carpeta abierta no toca lo que la persona ya decidió a mano.
#[test]
fn cambiar_una_regla_respeta_lo_elegido_a_mano() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("Bajadas", &["a.xml", "b.xml", "c.xml"]);
    b.arrancar();
    b.abrir(&d);
    let adonde = |b: &mut Banco| -> Vec<String> {
        let plan = b.m().pestana().unwrap().plan().unwrap();
        let mut v: Vec<_> = plan
            .iter()
            .map(|m| format!("{}: {}", crate::vista::nombre(m), plan.carpeta_de(m)))
            .collect();
        v.sort();
        v
    };
    let a = indice(b.m(), "a.xml");
    b.m().pestana_mut().unwrap().alternar(a);
    let mano = indice(b.m(), "b.xml");
    b.m().elegir_destino(mano, Some("Banco")).unwrap();
    let regla = |accion| Regla {
        extension: Some(".xml".into()),
        contiene: None,
        accion,
    };
    let antes = regla(AccionDeRegla::Carpeta("Facturas".into()));
    b.m().cambiar_ajustes(|x| x.agregar_regla(antes.clone()));
    b.quieto();
    assert_eq!(adonde(&mut b), ["b.xml: Banco", "c.xml: Facturas"]);
    let nueva = regla(AccionDeRegla::NoMover);
    b.m().cambiar_ajustes(|x| x.cambiar_regla(&antes, nueva));
    b.quieto();
    assert_eq!(adonde(&mut b), ["b.xml: Banco"]);
    b.m().cambiar_ajustes(|x| x.reglas.clear());
    b.quieto();
    assert_eq!(adonde(&mut b), ["b.xml: Banco", "c.xml: Documentos"]);
}

/// El inicio dice cuántos hay para ordenar: si la regla llega mientras se cuenta, se cuenta otra vez.
#[test]
fn una_regla_nueva_mientras_se_cuenta() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.xml", "b.pdf"]);
    b.conocida("Descargas", &d);
    b.arrancar();
    assert!(b.m().contando);
    b.m().cambiar_ajustes(|a| {
        a.agregar_regla(Regla {
            extension: Some(".xml".into()),
            contiene: None,
            accion: AccionDeRegla::NoMover,
        });
    });
    b.quieto();
    b.m().ir_a(Seccion::Ordenar);
    b.quieto();
    assert!(matches!(&b.m().conocidas[0].cuanto, Cuanto::Lista(v) if v.len() == 1));
}

#[test]
fn apartar_copias_y_volver_atras() {
    let mut b = Banco::nuevo();
    let d = b.carpeta(
        "Fotos",
        &["Viaje/playa.jpg", "Viaje/sierra.jpg", "otra.jpg"],
    );
    fs::copy(d.join("Viaje/playa.jpg"), d.join("playa (1).jpg")).unwrap();
    fs::copy(d.join("Viaje/playa.jpg"), d.join("playa (2).jpg")).unwrap();
    let antes = todo(&d);
    b.arrancar();
    b.m().buscar_copias_tambien_en(&d);
    b.m().buscar_copias();
    b.hasta("encontrarlas", |m| m.copias().resultado().is_some());
    assert_eq!(b.m().copias().resultado().unwrap().cuenta().0, 2);
    b.m().apartar_copias();
    b.quieto();
    let ids = match &b.m().copias().etapa {
        copias::Etapa::Hecho(h) if h.archivos == 2 => h.ids.clone(),
        otra => panic!("{otra:?}"),
    };
    // Una sola se quedó en su lugar, y las otras siguen estando.
    let playas = |v: &[String]| v.iter().filter(|r| r.contains("playa")).count();
    let ahora = todo(&d);
    assert_eq!((ahora.len(), playas(&ahora)), (antes.len(), 3));
    assert_eq!(ahora.iter().filter(|r| antes.contains(r)).count(), 3);
    assert!(hay(&d, "Viaje/sierra.jpg") && hay(&d, "otra.jpg"));
    b.m().pedir_deshacer(ids);
    b.quieto();
    assert_eq!(todo(&d), antes);
}

#[test]
fn las_copias_apartadas_se_mandan_a_la_papelera() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("Fotos", &["Viaje/playa.jpg", "Casa/mesa.jpg", "otra.jpg"]);
    fs::copy(d.join("Viaje/playa.jpg"), d.join("playa (1).jpg")).unwrap();
    fs::copy(d.join("Casa/mesa.jpg"), d.join("mesa (1).jpg")).unwrap();
    b.arrancar();
    b.m().ir_a(Seccion::Copias);
    b.m().buscar_copias_tambien_en(&d);
    b.m().buscar_copias();
    b.hasta("encontrarlas", |m| m.copias().resultado().is_some());
    b.m().apartar_copias();
    b.hasta("contarlas", |m| m.copias().ocupan().0 == 2);
    b.quieto();

    // Una se quedó sin la otra: no se manda.
    fs::remove_file(d.join("Casa/mesa.jpg")).unwrap();
    b.m().mandar_a_la_papelera();
    b.hasta("mandarlas", |m| m.copias().ocupan().0 == 1);
    b.quieto();
    let mandadas = b.sistema.tomar();
    assert!(mandadas.len() == 1 && mandadas[0].contains("playa (1).jpg"));
    let c = b.m().carteles().last().unwrap().clone();
    assert_eq!(
        (c.texto.as_str(), c.tono),
        ("1 copia en la Papelera", Tono::Aviso)
    );
    assert!(c.detalles.iter().any(|d| d.contains("puede ser la única")));
    assert_eq!(c.botones[0].1, Accion::AbrirPapelera);
    assert!(matches!(b.m().copias().etapa, Etapa::Elegir));
    assert_eq!(todo(&d).iter().filter(|r| r.contains("mesa")).count(), 1);

    // Al volver a la pantalla se acuerda de la que quedó.
    b.arrancar();
    assert_eq!(b.m().copias().ocupan().0, 0);
    b.m().ir_a(Seccion::Copias);
    b.hasta("recordarla", |m| m.copias().ocupan().0 == 1);
}

/// Lo que va a la Papelera no se deshace desde el programa: al cerrar no se promete.
#[test]
fn al_cerrar_se_dice_donde_esta_lo_que_ya_se_hizo() {
    let dice = |que| {
        let o = Operacion::nueva(que, 12, Instant::now());
        crate::textos::dialogo(&Dialogo::Cerrar, Some(&o))
            .parrafos
            .concat()
    };
    assert!(dice(Que::Apartar).ends_with("se puede deshacer."));
    assert_eq!(
        dice(Que::Papelera),
        "Van 0 de 12. Las que ya se mandaron están en la Papelera."
    );
}

#[test]
fn avisa_si_hay_una_version_nueva() {
    let mut b = Banco::nuevo();
    b.arrancar();
    b.quieto();
    // Recién instalado no pregunta nada.
    assert!(b.sistema.tomar().iter().all(|p| !p.starts_with("leer")));
    *b.sistema.internet.lock().unwrap() = Some(r#"{"tag_name":"v99.0.0"}"#.into());
    b.m().cambiar_ajustes(|a| a.ultima_consulta = Some(1));
    b.arrancar();
    b.hasta("enterarse", |m| m.version_nueva() == Some("99.0.0"));
    b.apagar();
    // Sin permiso, no pregunta.
    let datos = core_historial::directorio_base().unwrap();
    let mut a = Ajustes::leer(&datos).ajustes;
    (a.avisar_versiones, a.ultima_consulta, a.version_nueva) = (false, Some(1), Some("0.1".into()));
    a.guardar(&datos).unwrap();
    b.sistema.tomar();
    b.arrancar();
    b.quieto();
    assert!(b.sistema.tomar().iter().all(|p| !p.starts_with("leer")));
    assert_eq!(
        b.m().version_nueva(),
        None,
        "una anotada de antes ya no es nueva"
    );
}

#[test]
fn cuando_los_ajustes_estan_danados() {
    let mut b = Banco::nuevo();
    let datos = core_historial::directorio_base().unwrap();
    fs::create_dir_all(&datos).unwrap();
    fs::write(Ajustes::ruta(&datos), "{").unwrap();
    b.arrancar();
    assert!(b.m().carteles()[0].texto.contains("empiezan de cero"));
    assert!(datos.join("ajustes.danado.json").exists());
}

#[test]
fn el_menu_del_clic_derecho() {
    let mut b = Banco::nuevo();
    b.arrancar();
    b.m().ir_a(Seccion::Ajustes);
    b.hasta("saber cómo está", |m| m.menu() == Some(false));
    b.m().poner_menu(true);
    b.pedido("menú true");
    b.hasta("ponerlo", |m| m.menu() == Some(true));
}

/// Lo que cambia en el disco enseguida después de mirarlo también se termina viendo.
#[test]
fn volver_rapido_a_la_ventana() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg"]);
    b.conocida("Descargas", &d);
    b.arrancar();
    b.abrir(&d);
    // Todo esto pasa en menos de lo que se considera reciente.
    fs::write(d.join("b.pdf"), "nuevo").unwrap();
    b.m().al_volver();
    b.hasta("ver lo nuevo", |m| {
        m.pestana().unwrap().cuenta().total() == 2
    });
    b.m().mostrar(None);
    b.quieto();
    fs::write(d.join("c.pdf"), "nuevo").unwrap();
    b.m().al_volver();
    b.hasta(
        "contar lo nuevo",
        |m| matches!(&m.conocidas[0].cuanto, Cuanto::Lista(v) if v.len() == 3),
    );
    // Y después ya no se mira más sin motivo.
    b.quieto();
    b.hasta("que no quede nada por mirar", |m| m.mirar_a.is_none());
}

/// Lo que se ordena mientras se estaban contando las carpetas no queda contado como antes.
#[test]
fn contar_de_nuevo_lo_que_cambio_mientras_se_contaba() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg", "b.jpg"]);
    b.conocida("Descargas", &d);
    b.arrancar();
    b.abrir(&d);
    // Como si la cuenta de antes todavía no hubiera terminado.
    b.m().contando = true;
    b.m().ordenar(false);
    b.hasta("terminar", |m| m.operacion.is_none());
    b.m().termino_de_contar();
    b.m().mostrar(None);
    b.quieto();
    assert!(matches!(&b.m().conocidas[0].cuanto, Cuanto::Lista(v) if v.is_empty()));
}

/// Con la ventana ya cerrándose no arranca nada que mueva archivos.
#[test]
fn deshacer_y_cerrar_enseguida() {
    let mut b = Banco::nuevo();
    let nombres: Vec<String> = (0..600).map(|i| format!("{i}.jpg")).collect();
    let d = b.carpeta("d", &nombres.iter().map(String::as_str).collect::<Vec<_>>());
    b.arrancar();
    b.abrir(&d);
    b.m().ordenar(false);
    b.quieto();
    let ids = b.m().pestana().unwrap().hecho.as_ref().unwrap().ids.clone();
    b.m().pedir_deshacer(ids);
    std::thread::sleep(Duration::from_millis(300)); // la respuesta ya llegó
    b.m().cerrar(false);
    assert!(b.m().puede_cerrar());
    b.m().tick(Instant::now());
    assert!(b.m().operacion.is_none(), "se cortaría a la mitad");
    b.apagar();
    assert_eq!(todo(&d).len(), 600);

    // Si la ventana desaparece sin preguntar, se espera a que termine el archivo en curso.
    b.arrancar();
    b.hasta("leer el historial", |m| m.historial.filas.is_some());
    let ids = vec![b.m().historial().filas.as_ref().unwrap()[0].id.clone()];
    b.m().pedir_deshacer(ids);
    b.hasta("empezar", |m| m.operacion.is_some());
    b.apagar();
    let antes = todo(&d);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(todo(&d), antes, "quedó algo moviendo archivos");
}

/// Pide deshacer y enseguida ordena: no queda un pedido que no hizo nada y no lo dijo.
#[test]
fn deshacer_y_ordenar_enseguida() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg", "b.jpg"]);
    b.arrancar();
    b.abrir(&d);
    b.m().ordenar(false);
    b.quieto();
    let ids = b.m().pestana().unwrap().hecho.as_ref().unwrap().ids.clone();
    fs::write(d.join("a.jpg"), "otro").unwrap();
    b.m().al_volver();
    b.hasta("ver el nuevo", |m| {
        m.pestana().unwrap().cuenta().total() == 1
    });
    b.quieto();
    b.m().pedir_deshacer(ids);
    std::thread::sleep(Duration::from_millis(300)); // la respuesta ya llegó
    b.m().ordenar(false);
    b.quieto();
    let m = b.m();
    assert!(m.dialogo().is_none());
    let c = m.carteles().last().unwrap();
    assert!(c.detalles[0].contains("cuando termine"), "{c:?}");
    assert_eq!(todo(&d).len(), 3);
}

/// Las copias que se encontraron ya no están donde dice la lista: se busca de nuevo.
#[test]
fn las_copias_se_vuelven_a_buscar_si_se_movieron() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["Viaje/playa.jpg"]);
    fs::copy(d.join("Viaje/playa.jpg"), d.join("playa (1).jpg")).unwrap();
    fs::copy(d.join("Viaje/playa.jpg"), d.join("playa (2).jpg")).unwrap();
    b.arrancar();
    b.abrir(&d);
    b.m().ir_a(Seccion::Copias);
    b.m().buscar_copias();
    b.hasta("encontrarlas", |m| m.copias().resultado().is_some());
    b.m().ir_a(Seccion::Ordenar);
    b.m().ordenar(false);
    b.quieto();
    assert!(hay(&d, "Imágenes/playa (1).jpg"));
    b.m().ir_a(Seccion::Copias);
    b.hasta("buscarlas de nuevo", |m| m.copias().resultado().is_some());
    let r = b.m().copias().resultado().unwrap().clone();
    for c in &r.hallazgos.grupos[0].copias {
        assert!(c.ruta.exists(), "{}", c.ruta.display());
    }
    b.m().apartar_copias();
    b.quieto();
    assert!(matches!(&b.m().copias().etapa, Etapa::Hecho(h) if h.completo() && h.total() == 2));
}

/// «No mover nunca» vale también para las copias, y si se cambia después de buscar se busca otra
/// vez.
#[test]
fn las_copias_respetan_lo_que_no_se_mueve_nunca() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["Viaje/playa.jpg"]);
    fs::copy(d.join("Viaje/playa.jpg"), d.join("costa.jpg")).unwrap();
    b.arrancar();
    b.abrir(&d);
    b.m().ir_a(Seccion::Copias);
    b.m().buscar_copias();
    let se_queda = |m: &Modelo| {
        let r = m.copias().resultado()?;
        let g = &r.hallazgos.grupos[0];
        let madre = g.copias[0].ruta.parent()?.file_name()?;
        Some((madre.to_str()?.to_string(), g.ventaja))
    };
    b.hasta("encontrarlas", |m| se_queda(m).is_some());
    let suya = ("Viaje".to_string(), Ventaja::CarpetaPropia);
    assert_eq!(se_queda(b.m()), Some(suya));
    b.m().ir_a(Seccion::Ordenar);
    b.m().dejar_siempre("costa.jpg");
    b.m().ir_a(Seccion::Copias);
    b.hasta("buscarlas de nuevo", |m| se_queda(m).is_some());
    let quieta = ("d".to_string(), Ventaja::NoSeMueve);
    assert_eq!(se_queda(b.m()), Some(quieta));
}

/// Se cerró el proceso que cuida las carpetas: al abrir la ventana vuelve a andar, una vez.
#[test]
fn retomar_lo_automatico_al_abrir() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg"]);
    let cambiar = |b: &Banco, si| b.sistema.encendidos.lock().unwrap().1 = si;
    let iniciados = |b: &Banco| {
        let p = b.sistema.tomar();
        p.iter().filter(|p| *p == "iniciar").count()
    };
    // Sin nada para cuidar, no arranca.
    b.arrancar();
    b.hasta("mirar", |m| m.automatico.arranque.is_some());
    b.apagar();
    assert_eq!(iniciados(&b), 0);

    let mut c = Configuracion::default();
    c.carpetas.push(Vigilada::nueva(&d));
    c.pausado_hasta = Some(7);
    c.guardar().unwrap();
    let guardada = Configuracion::cargar();
    b.arrancar();
    b.hasta("que ande", |m| m.automatico.en_marcha);
    b.apagar();
    assert_eq!(iniciados(&b), 1);
    assert_eq!(Configuracion::cargar(), guardada, "no cambia nada más");
    // Si ya está andando, no se lanza otro.
    b.arrancar();
    b.hasta("mirar", |m| m.automatico.en_marcha);
    b.apagar();
    assert_eq!(iniciados(&b), 0);
    // Si se cierra solo a cada rato, no se insiste: lo cuenta la pantalla.
    cambiar(&b, false);
    b.arrancar();
    b.hasta("que ande", |m| m.automatico.en_marcha);
    cambiar(&b, false);
    for _ in 0..3 {
        b.m().leer_automatico();
        b.hasta("que se note", |m| m.automatico.parado());
    }
    assert_eq!(iniciados(&b), 1);
}

/// Apagar y prender enseguida: al otro proceso el aviso le llega cuando ya está terminando.
#[test]
fn prender_lo_automatico_justo_cuando_se_estaba_apagando() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg"]);
    b.arrancar();
    b.hasta("mirar", |m| m.automatico.arranque.is_some());
    b.m().mantener_ordenada(&d);
    b.hasta("que ande", |m| m.automatico.en_marcha);
    b.pedido("iniciar");
    b.m().cambiar_automatico(&d, |v| v.activa = false);
    b.m().mantener_ordenada(&d);
    b.pedido("avisar");
    b.pedido("avisar");
    b.sistema.encendidos.lock().unwrap().1 = false; // terminó igual
    b.pedido("iniciar");
}

/// Lo mismo que ve la persona: qué está prendido.
fn prendidas(m: &Modelo) -> Vec<PathBuf> {
    let c = m.automatico().config.carpetas.iter();
    c.filter(|c| c.activa).map(|c| c.ruta.clone()).collect()
}

/// Otro programa tiene tomado el archivo justo cuando la persona cambia algo: no se le escribe
/// encima, se dice, y lo que se ve vuelve a ser lo que hay.
#[test]
fn sin_poder_leer_la_lista_de_carpetas_no_se_pierde() {
    let mut b = Banco::nuevo();
    let (d, otra) = (b.carpeta("d", &["a.jpg"]), b.carpeta("otra", &["b.jpg"]));
    b.arrancar();
    b.m().mantener_ordenada(&d);
    b.hasta("que ande", |m| m.automatico.en_marcha);
    let ruta = core_historial::directorio_base()
        .unwrap()
        .join("automatico.json");
    let guardada = fs::read(&ruta).unwrap();
    let tomarla = || {
        fs::remove_file(&ruta).unwrap();
        fs::create_dir(&ruta).unwrap(); // una carpeta no se puede leer
    };
    let soltarla = || {
        fs::remove_dir(&ruta).unwrap();
        fs::write(&ruta, &guardada).unwrap();
    };
    tomarla();
    b.m().mantener_ordenada(&otra);
    b.hasta("que se sepa", |m| m.automatico.sin_leer.is_some());
    let como_antes = std::slice::from_ref(&d);
    assert_eq!(prendidas(b.m()), como_antes, "vale lo que se sabía");
    assert!(b
        .m()
        .automatico()
        .error
        .as_ref()
        .unwrap()
        .contains("Quedó como estaba"));
    // No se estaba mirando esa pantalla: se dice acá.
    let cartel = b.m().carteles().last().unwrap().clone();
    assert_eq!(cartel.texto, "No se pudo guardar el cambio.");
    soltarla();
    // Mientras se mira, se vuelve a probar solo.
    b.m().ir_a(Seccion::Automatico);
    b.hasta("que se pueda", |m| m.automatico.sin_leer.is_none());
    b.m().mantener_ordenada(&otra);
    b.hasta("que quede", |m| !m.automatico.cambiando);
    assert_eq!(prendidas(b.m()), [d.clone(), otra.clone()]);
    b.apagar();
    assert_eq!(Configuracion::cargar().carpetas.len(), 2);

    // Si nunca se llegó a leer, tampoco se la da por vacía.
    let guardada = fs::read(&ruta).unwrap();
    tomarla();
    b.arrancar();
    b.hasta("que se sepa", |m| m.automatico.sin_leer.is_some());
    b.m().poner_arrancar_solo(false);
    b.hasta("que falle", |m| m.automatico.error.is_some());
    b.apagar();
    assert!(ruta.is_dir(), "no se escribió nada");
    b.sistema.encendidos.lock().unwrap().1 = false; // y nadie las está cuidando
    b.arrancar();
    b.hasta("que se sepa", |m| {
        m.automatico.sin_leer.is_some() && m.revisar_automatico_a.is_some()
    });
    fs::remove_dir(&ruta).unwrap();
    fs::write(&ruta, guardada).unwrap();
    // Se vuelve a probar solo, se mire lo que se mire, y ahí se las vuelve a cuidar.
    assert_eq!(b.m().seccion(), Seccion::Ordenar);
    b.m().tick(Instant::now() + Duration::from_secs(60));
    b.hasta("que se lea", |m| prendidas(m) == [d.clone(), otra.clone()]);
    b.hasta("que ande", |m| m.automatico.en_marcha);
}

/// Una lista que no se entiende: se dice al abrir y en su pantalla, hasta que la persona vuelva
/// a elegir o diga que no hace falta.
#[test]
fn una_lista_de_carpetas_danada_se_cuenta() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg"]);
    let datos = core_historial::directorio_base().unwrap();
    let ruta = datos.join("automatico.json");
    fs::create_dir_all(&datos).unwrap();
    let avisos = |b: &mut Banco| {
        let c = b.m().carteles().iter();
        c.filter(|c| c.texto.contains("volver a elegir")).count()
    };
    fs::write(&ruta, "{ cortado por la mit").unwrap();
    for _ in 0..2 {
        b.arrancar();
        b.hasta("que se sepa", |m| m.automatico.danada.is_some());
        assert_eq!(avisos(&mut b), 1);
        b.m().ir_a(Seccion::Automatico);
        b.m().poner_arrancar_solo(true); // no es elegir
        b.hasta("que se guarde", |m| !m.automatico.cambiando);
        b.m().leer_automatico();
        b.quieto();
        assert!(b.m().automatico.danada.is_some() && !ruta.exists());
        assert_eq!(avisos(&mut b), 0, "acá lo dice la pantalla");
        b.apagar();
    }
    b.arrancar();
    b.hasta("que se sepa", |m| m.automatico.danada.is_some());
    b.m().mantener_ordenada(&d);
    b.hasta("que ande", |m| m.automatico.en_marcha);
    assert!(b.m().automatico.danada.is_none());
    b.arrancar();
    b.hasta("que se lea", |m| prendidas(m).len() == 1);
    assert_eq!(avisos(&mut b), 0);
    let aparte = fs::read_to_string(datos.join("automatico (dañado).json")).unwrap();
    assert_eq!(aparte, "{ cortado por la mit");

    fs::write(&ruta, "otra vez").unwrap();
    b.sistema.tomar();
    b.arrancar();
    b.hasta("que se sepa", |m| m.automatico.danada.is_some());
    // Por si el que las cuida todavía sabe qué decía.
    let pedidos = b.sistema.tomar();
    assert!(
        pedidos.contains(&"avisar Configuracion".to_string()),
        "{pedidos:?}"
    );
    b.m().empezar_sin_carpetas();
    b.hasta("que se guarde", |m| !m.automatico.cambiando);
    assert_eq!(avisos(&mut b), 0, "ya no viene al caso");
    b.arrancar();
    b.hasta("mirar", |m| m.automatico.arranque.is_some());
    assert!(b.m().automatico.danada.is_none() && avisos(&mut b) == 0);
}

/// Con la pantalla abierta la cuenta se pone al día sola, y si no se la mira no se cuenta.
#[test]
fn lo_que_hay_en_cada_carpeta_se_cuenta_solo() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg", "b.jpg"]);
    b.arrancar();
    b.m().mantener_ordenada(&d);
    let sueltos = |m: &Modelo| m.automatico().situacion(&d).map(|s| s.sueltos);
    b.hasta("contarlos", |m| sueltos(m) == Some(2));
    let turno = b.m().automatico().situacion(&d).unwrap().turno.unwrap();
    let un_dia = chrono::Utc::now().timestamp() + 24 * 3600;
    assert!((un_dia - 60..=un_dia).contains(&turno.primero), "{turno:?}");
    b.m().ir_a(Seccion::Automatico);
    // Lo de recién cambiado se vuelve a mirar enseguida; después, cada tanto.
    b.hasta("que haya pasado", |m| {
        let falta = m.revisar_automatico_a;
        falta.is_some_and(|t| t > Instant::now() + Duration::from_secs(10))
    });
    fs::write(d.join("c.jpg"), "llegó con la pantalla abierta").unwrap();
    let mas_tarde = |b: &mut Banco, s| b.m().tick(Instant::now() + Duration::from_secs(s));
    let despierta = mas_tarde(&mut b, 1).expect("se vuelve a mirar sin que nadie toque nada");
    assert!(despierta <= CONTAR_CADA, "{despierta:?}");
    assert_eq!(sueltos(b.m()), Some(2));
    mas_tarde(&mut b, 60);
    b.hasta("contarlo", |m| sueltos(m) == Some(3));
    b.m().ir_a(Seccion::Historial);
    mas_tarde(&mut b, 120);
    b.quieto();
    std::thread::sleep(Duration::from_millis(100));
    b.quieto();
    assert!(
        b.m().revisar_automatico_a.is_none(),
        "nadie lo está mirando"
    );
}

/// En la pantalla del automático se puede deshacer: lo que se ve ahí cambia en el momento.
#[test]
fn al_deshacer_se_cuenta_de_nuevo_lo_que_hay() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg", "b.jpg"]);
    b.arrancar();
    b.m().mantener_ordenada(&d);
    b.abrir(&d);
    b.m().ordenar(false);
    b.quieto();
    let ids = b.m().pestanas()[0].hecho.clone().unwrap().ids;
    b.m().ir_a(Seccion::Automatico);
    let cuantos = |m: &Modelo, devueltos| {
        let s = m.automatico().situacion(&d);
        s.is_some_and(|s| (s.sueltos, s.devueltos) == (0, devueltos))
    };
    // Lo de recién cambiado ya se volvió a mirar: la próxima falta.
    b.hasta("contar", |m| {
        let falta = m.revisar_automatico_a;
        cuantos(m, 0) && falta.is_some_and(|t| t > Instant::now() + Duration::from_secs(10))
    });
    b.m().pedir_deshacer(ids);
    let antes = Instant::now();
    b.hasta("contar lo devuelto", |m| cuantos(m, 2));
    assert!(antes.elapsed() < CONTAR_CADA / 2, "no espera a la próxima");
}

/// Un disco lleno no hace perder lo que se cambió: se intenta de nuevo al cerrar.
#[test]
fn guardar_los_ajustes_cuando_no_se_puede() {
    let mut b = Banco::nuevo();
    b.arrancar();
    b.quieto();
    b.hasta("guardar", |m| m.guardar_a.is_none());
    let datos = core_historial::directorio_base().unwrap();
    let ruta = Ajustes::ruta(&datos);
    b.apagar();
    b.arrancar();
    b.hasta("guardar", |m| m.guardar_a.is_none());
    // Con una carpeta en su lugar, no se puede escribir.
    let _ = fs::remove_file(&ruta);
    fs::create_dir_all(ruta.join("x")).unwrap();
    b.m().cambiar_ajustes(|a| {
        a.agregar_regla(Regla {
            extension: Some(".xml".into()),
            contiene: None,
            accion: AccionDeRegla::NoMover,
        })
    });
    b.hasta("contarlo", |m| {
        m.carteles().iter().any(|c| c.texto.contains("guardar"))
    });
    fs::remove_dir_all(&ruta).unwrap();
    b.apagar();
    assert_eq!(Ajustes::leer(&datos).ajustes.reglas.len(), 1);
}

/// Si no quiere que le avisen, no se le avisa tampoco de la que ya se sabía.
#[test]
fn no_avisar_de_versiones() {
    let mut b = Banco::nuevo();
    b.arrancar();
    b.m()
        .cambiar_ajustes(|a| a.version_nueva = Some("99.0.0".into()));
    assert_eq!(b.m().version_nueva(), Some("99.0.0"));
    b.m().cambiar_ajustes(|a| a.avisar_versiones = false);
    assert_eq!(b.m().version_nueva(), None);
}

/// Entrar a la pantalla justo después de cambiar algo no muestra lo de antes.
#[test]
fn mirar_lo_automatico_mientras_se_guarda() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg"]);
    b.arrancar();
    b.hasta("mirar", |m| m.automatico.arranque.is_some());
    // Lo que se escribe en el disco viene demorado.
    b.m()
        .fila
        .agregar(|| std::thread::sleep(Duration::from_millis(300)));
    b.m().mantener_ordenada(&d);
    b.m().ir_a(Seccion::Automatico);
    let limite = Instant::now() + Duration::from_millis(900);
    while Instant::now() < limite {
        b.m().tick(Instant::now());
        assert!(b.m().automatico().cuida(&d), "se vio lo de antes");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// La persona mira la vista previa, cambia cosas por otro lado y aprieta «Ordenar» antes de
/// que la ventana se entere.
#[test]
fn ordenar_con_la_vista_previa_vieja() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["borrado.jpg", "cambiado.jpg", "igual.jpg"]);
    b.arrancar();
    b.abrir(&d);
    fs::remove_file(d.join("borrado.jpg")).unwrap();
    fs::write(d.join("cambiado.jpg"), "ahora dice algo mucho más largo").unwrap();
    fs::write(d.join("nuevo.jpg"), "recién llegado").unwrap();
    b.m().ordenar(false);
    b.quieto();
    // Solo se mueve lo que se mostró y sigue igual. Lo demás se cuenta y se vuelve a mostrar.
    assert!(hay(&d, "Imágenes/igual.jpg") && hay(&d, "nuevo.jpg") && hay(&d, "cambiado.jpg"));
    let p = b.m().pestana().unwrap();
    let h = p.hecho.as_ref().unwrap();
    assert_eq!(h.titulo(), "Se ordenó 1 archivo y 1 quedó sin mover");
    let problemas = h.lista_de_problemas();
    assert!(problemas.contains("cambiado.jpg"), "{h:?}");
    // El que borró la persona se cuenta aparte: no es algo que haya fallado.
    assert!(!problemas.contains("borrado.jpg"), "{h:?}");
    assert_eq!(h.ya_no_estaban, 1);
    assert_eq!(p.cuenta().total(), 2);
}

#[test]
fn si_uno_ya_no_estaba_salio_todo_bien() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg", "b.jpg", "c.pdf"]);
    b.arrancar();
    b.abrir(&d);
    fs::remove_file(d.join("b.jpg")).unwrap();
    b.m().ordenar(false);
    b.quieto();
    let h = b.m().pestana().unwrap().hecho.clone().unwrap();
    let t = crate::textos::hecho(&h, "d");
    assert_eq!(t.titulo, "Listo, 2 archivos ordenados");
    assert_eq!(
        t.bajada,
        "Quedaron en 2 carpetas dentro de d. 1 archivo ya no estaba cuando fui a moverlo."
    );
    assert!(h.completo() && h.problemas.is_empty());
    let filas = b.m().historial().filas.clone().unwrap();
    assert_eq!((filas[0].total, filas[0].fallos), (2, 0));
}

/// Varias carpetas de un disco de red que no contesta no demoran a la que se quiere ver.
#[test]
fn las_que_no_contestan_no_frenan_a_la_que_se_mira() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg"]);
    b.arrancar();
    for n in 0..4 {
        let r = b.carpeta(&format!("red {n}"), &[]);
        b.m().abrir(&r);
        // Como si todavía se estuviera esperando al disco.
        let p = b.m().pestana_mut().unwrap();
        p.dejar_de_analizar();
        (p.pendiente, p.empezo) = (None, Some(Instant::now()));
    }
    b.m().abrir(&d);
    b.hasta("verla", |m| m.pestana().unwrap().cuenta().total() == 1);
}

/// Un disco externo que se conecta con el programa abierto.
#[test]
fn una_carpeta_conocida_que_vuelve() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg"]);
    let e = b.carpeta("e", &["b.jpg"]);
    b.conocida("Descargas", &d);
    b.conocida("Escritorio", &e);
    let otro = d.with_file_name("desconectado");
    fs::rename(&d, &otro).unwrap();
    b.arrancar();
    b.quieto();
    assert_eq!(b.m().conocidas().len(), 1);
    fs::rename(&otro, &d).unwrap();
    b.m().actualizar();
    b.quieto();
    let nombres: Vec<_> = b.m().conocidas().iter().map(|c| c.lugar.nombre).collect();
    assert_eq!(
        nombres,
        ["Descargas", "Escritorio"],
        "en el orden de siempre"
    );
}

/// Lo que se le puede pasar al programa que no es una carpeta cualquiera.
#[test]
fn abrir_lugares_raros() {
    let mut b = Banco::nuevo();
    b.arrancar();
    let protegidas = if cfg!(windows) {
        ["C:\\", r"C:\Windows\System32", r"C:\Program Files"]
    } else {
        ["/", "/usr/bin", "/etc"]
    };
    for r in protegidas {
        b.abrir(Path::new(r));
        let e = b.m().pestana().unwrap().estado.clone();
        assert!(matches!(e, Estado::Rechazada(_)), "{r}: {e:?}");
        assert!(!b.m().pestana().unwrap().se_puede_ordenar());
    }
}

/// Si la de afuera se llevó todo lo que había en la de adentro, nadie detuvo nada.
#[test]
fn a_la_de_adentro_no_le_quedo_nada() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["a.jpg", "sub/b.jpg", "sub/c.pdf"]);
    b.arrancar();
    b.abrir(&d);
    b.m().cambiar_preferencias(|p| p.recursivo = true);
    b.quieto();
    b.abrir(&d.join("sub"));
    b.m().ordenar(true);
    b.quieto();
    assert!(hay(&d, "Imágenes/b.jpg") && hay(&d, "PDF/c.pdf"));
    let h = b.m().pestanas()[0].hecho.clone().unwrap();
    assert_eq!((h.archivos, h.otras.len()), (3, 1));
    assert_eq!(crate::textos::sin_llegar(&h.otras), None);
    assert_eq!(crate::textos::otras_ordenadas(Some(&h), &h.otras), None);
    // Desde la de adentro se cuenta en un aviso.
    let c = b.m().carteles().last().unwrap();
    assert_eq!(c.texto, "Se ordenó d: 3 archivos en total.");
    assert!(c.detalles.is_empty(), "{c:?}");
}

/// Lo que se sacó de la lista y lo que se dejó a propósito también se quedó.
#[test]
fn las_cuentas_cierran_con_algunos_afuera() {
    let mut b = Banco::nuevo();
    let d = b.carpeta(
        "d",
        &["a.jpg", "b.jpg", "c.pdf", "juego.lnk", "Mapa/.git/HEAD"],
    );
    b.arrancar();
    b.abrir(&d);
    b.m().cambiar_preferencias(|p| p.juntar_carpetas = true);
    b.quieto();
    let a = indice(b.m(), "a.jpg");
    b.m().pestana_mut().unwrap().alternar(a);
    b.m().ordenar(false);
    b.quieto();
    let h = b.m().pestana().unwrap().hecho.clone().unwrap();
    let t = crate::textos::hecho(&h, "d");
    assert_eq!(t.titulo, "Listo, 2 archivos ordenados");
    assert_eq!(
        t.bajada,
        "Quedaron en 2 carpetas dentro de d. 1 que sacaste de la lista sigue donde estaba."
    );
    assert_eq!(
        crate::textos::se_quedaron(&h.quietos, h.sacados),
        "1 archivo y 1 carpeta también se quedaron donde estaban"
    );
    assert_eq!(
        crate::textos::se_quedaron(&h.quietos[..1], 0),
        "1 carpeta se quedó donde estaba"
    );
}

/// Las carpetas que se movieron enteras vuelven como carpetas, no como archivos.
#[test]
fn deshacer_cuenta_las_carpetas_enteras() {
    let mut b = Banco::nuevo();
    let d = b.carpeta("d", &["Viaje/b.jpg", "Tesis/c.pdf", "a.jpg"]);
    b.arrancar();
    b.abrir(&d);
    b.m().cambiar_preferencias(|p| p.juntar_carpetas = true);
    b.quieto();
    b.m().ordenar(false);
    b.quieto();
    let ids = b.m().pestana().unwrap().hecho.clone().unwrap().ids;
    fs::write(d.join("a.jpg"), "otro").unwrap();
    b.m().pedir_deshacer(ids.clone());
    b.hasta("preguntar", |m| m.dialogo().is_some());
    let t = crate::textos::dialogo(b.m().dialogo().unwrap(), None);
    assert_eq!(t.parrafos[0], "Vuelven 2 carpetas a donde estaban.");
    b.m().confirmar_deshacer(false);
    b.quieto();
    let c = b.m().carteles().last().unwrap().clone();
    assert_eq!(c.texto, "2 carpetas volvieron a donde estaban");
    // Lo que faltaba, que es un archivo.
    b.m().hacer(c.botones[0].1.clone());
    b.quieto();
    let c = b.m().carteles().last().unwrap();
    assert_eq!(c.texto, "1 archivo volvió a donde estaba");
    assert!(hay(&d, "Viaje/b.jpg") && hay(&d, "a (1).jpg") && !hay(&d, "Carpetas"));
}
