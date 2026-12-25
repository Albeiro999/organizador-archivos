//! El modelo entero, con archivos de verdad en una carpeta temporal.

use std::fs;
use std::sync::MutexGuard;
use std::time::UNIX_EPOCH;

use tempfile::TempDir;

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
        (Tono::Bien, "Volvieron 3 archivos a su lugar")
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
