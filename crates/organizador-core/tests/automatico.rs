//! El modo automático: guarda solo lo que tiene que guardar, cuando tiene que hacerlo. El
//! tiempo se le dice, así que acá los días pasan sin dormir.

mod common;

use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use common::*;
use organizador_core::automatico::{
    Cada, Configuracion, Cuidado, Espera, Leida, Novedad, Situacion, Vigilada, Vigilante,
};
use organizador_core::controlador as ctl;
use organizador_core::disco::Bloqueo;
use organizador_core::historial::{self, TipoOperacion};
use organizador_core::nucleo::{
    planificar, validar_carpeta, Modo, Opciones, OpcionesDeshacer, Seguimiento,
};

const MIN: i64 = 60;
const HORA: i64 = 60 * MIN;
const DIA: i64 = 24 * HORA;

fn deshacer(ids: &[String]) -> ctl::Devolucion {
    ctl::deshacer_ids(
        ids,
        OpcionesDeshacer::default(),
        &mut Seguimiento {
            avance: &mut |_, _| {},
            detener: &|| false,
        },
    )
    .unwrap()
}

fn agregar(ruta: &Path, texto: &str) {
    let mut f = OpenOptions::new().append(true).open(ruta).unwrap();
    f.write_all(texto.as_bytes()).unwrap();
}

/// Un archivo que se creó ahora. Hay que decirlo: en Windows, uno nuevo con el nombre de otro
/// que estaba ahí hace menos de quince segundos se queda con la fecha de creación del viejo, y
/// acá los días pasan en un instante.
fn recien_creado(ruta: &Path, texto: &str) -> PathBuf {
    let p = crear(ruta, texto, None);
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileTimesExt;
        let ahora = fs::FileTimes::new().set_created(SystemTime::now());
        let f = OpenOptions::new().write(true).open(&p).unwrap();
        f.set_times(ahora).unwrap();
    }
    p
}

/// Una carpeta que se cuida y el paso del tiempo.
struct Caso {
    env: Entorno,
    c: PathBuf,
    config: Configuracion,
    v: Vigilante,
    reloj: i64,
    modo: Modo,
    opciones: Opciones,
}

impl Caso {
    fn nuevo(espera: Espera) -> Caso {
        let env = Entorno::nuevo();
        let c = env.carpeta();
        let config = Configuracion {
            carpetas: vec![Vigilada {
                espera,
                ..Vigilada::nueva(&c)
            }],
            ..Configuracion::default()
        };
        Caso {
            v: Vigilante::abrir().unwrap(),
            env,
            c,
            config,
            reloj: 1_800_000_000,
            modo: Modo::Tipo,
            opciones: Opciones::default(),
        }
    }

    fn ahora(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(self.reloj as u64)
    }

    fn revisar(&mut self) -> Vec<Novedad> {
        let (config, ahora) = (self.config.clone(), self.ahora());
        let (modo, o) = (self.modo, self.opciones.clone());
        self.v.revisar(&config, ahora, &|_| (modo, o.clone()))
    }

    /// Deja pasar `segundos` y revisa.
    fn pasan(&mut self, segundos: i64) -> Vec<Novedad> {
        self.reloj += segundos;
        self.revisar()
    }

    /// Pasan esos días, revisando cada seis horas.
    fn dias(&mut self, n: i64) -> Vec<Novedad> {
        (0..4 * n).flat_map(|_| self.pasan(6 * HORA)).collect()
    }

    /// Como si se hubiera reiniciado la computadora.
    fn reiniciar(&mut self) {
        self.v = Vigilante::abrir().unwrap();
    }

    fn mk(&self, nombre: &str) -> PathBuf {
        crear(&self.c.join(nombre), &format!("esto es {nombre}"), None)
    }

    fn archivos(&self) -> Vec<String> {
        archivos(&self.c)
    }

    fn hay(&self, r: &str) -> bool {
        self.c.join(r).is_file()
    }

    fn situacion(&self) -> Situacion {
        let como = |_: &Path| (self.modo, self.opciones.clone());
        let s = self
            .v
            .situacion(&self.config, self.ahora(), &como)
            .remove(0);
        // La ventana es otro proceso: lo averigua con lo que quedó en el disco.
        if let Ok(v) = Vigilante::abrir() {
            let otra = v.situacion(&self.config, self.ahora(), &como).remove(0);
            assert_eq!(s, otra);
        }
        s
    }

    fn proxima(&self) -> i64 {
        self.v.proxima(&self.config, self.ahora()).as_secs() as i64
    }

    fn estado(&self) -> PathBuf {
        self.env.home_org.path().join("automatico-visto.json")
    }
}

/// Cuántos se guardaron, y la operación. Falla si pasó otra cosa.
#[track_caller]
fn guardados(n: &[Novedad]) -> (usize, String) {
    match n {
        [Novedad::Guardados { movidos, id, .. }] => (*movidos, id.clone()),
        otra => panic!("se esperaba que guardara: {otra:?}"),
    }
}

#[track_caller]
fn problema(n: &[Novedad]) -> String {
    match n {
        [Novedad::Problema { error, .. }] => error.clone(),
        otra => panic!("se esperaba un problema: {otra:?}"),
    }
}

// ------------------------------------------------------------ cuándo

#[test]
fn espera_un_dia_y_guarda() {
    let mut t = Caso::nuevo(Espera::UnDia);
    t.mk("viejo.pdf"); // ya estaba al encenderla: cuenta desde ahora
    assert!(t.revisar().is_empty());
    t.mk("nuevo.jpg");
    assert!(t.pasan(HORA).is_empty());
    assert!(t.pasan(22 * HORA).is_empty());
    assert_eq!(t.archivos(), ["nuevo.jpg", "viejo.pdf"]);
    let (n, id) = guardados(&t.pasan(HORA));
    assert_eq!(n, 1);
    assert_eq!(t.archivos(), ["PDF/viejo.pdf", "nuevo.jpg"]);
    assert_eq!(guardados(&t.pasan(HORA)).0, 1);
    assert!(t.hay("Imágenes/nuevo.jpg"));
    assert!(t.dias(3).is_empty());
    let r = historial::cargar_exacto(&id).unwrap();
    assert_eq!(r.tipo, TipoOperacion::Automatico);
    assert_eq!(
        r.raiz,
        validar_carpeta(&t.c).unwrap().to_str().map(Into::into)
    );
}

/// En Documentos, un Word que llega ya está en su lugar: no se mueve ni se lo cuenta.
#[test]
fn lo_que_ya_esta_en_la_carpeta_de_su_tipo() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    t.c = t.c.join("Documentos");
    fs::create_dir(&t.c).unwrap();
    t.config.carpetas[0].ruta = t.c.clone();
    assert!(t.revisar().is_empty());
    t.mk("carta.docx");
    assert_eq!(t.situacion().sueltos, 0);
    assert!(t.pasan(MIN).is_empty() && t.pasan(MIN).is_empty());
    t.mk("factura.pdf");
    assert_eq!(t.situacion().sueltos, 1);
    assert!(t.pasan(MIN).is_empty());
    assert_eq!(guardados(&t.pasan(MIN)).0, 1);
    assert_eq!(t.archivos(), ["PDF/factura.pdf", "carta.docx"]);
    // Si la persona la pone por fecha, le toca como a cualquiera.
    t.modo = Modo::Fecha;
    assert_eq!(t.situacion().sueltos, 1);
    assert!(t.pasan(MIN).is_empty());
    assert_eq!(guardados(&t.pasan(MIN)).0, 1);
    assert!(!t.hay("carta.docx") && t.pasan(MIN).is_empty());
}

#[test]
fn al_momento_espera_a_que_termine_de_llegar() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    assert!(t.revisar().is_empty());
    let a = t.mk("video.mp4");
    for _ in 0..5 {
        assert!(t.pasan(MIN).is_empty());
        agregar(&a, "un poco más");
    }
    assert!(t.pasan(MIN).is_empty(), "recién creció");
    // Dos revisiones pegadas no dicen nada: puede ser una pausa de la descarga.
    assert!(t.pasan(1).is_empty() && t.pasan(1).is_empty());
    assert_eq!(guardados(&t.pasan(MIN)).0, 1);
    assert!(t.hay("Videos/video.mp4"));
    // Mientras se baja con otro nombre ni se lo mira.
    t.mk("disco.iso.crdownload");
    assert!(t.pasan(MIN).is_empty() && t.pasan(MIN).is_empty());
    fs::rename(t.c.join("disco.iso.crdownload"), t.c.join("disco.iso")).unwrap();
    assert!(t.pasan(MIN).is_empty());
    assert_eq!(guardados(&t.pasan(MIN)).0, 1);
}

/// Una descarga directa o una copia grande: el programa que escribe no cierra el archivo, y
/// Windows sigue mostrando en la lista de la carpeta el tamaño que tenía al principio.
#[test]
fn lo_que_se_esta_escribiendo_se_espera() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    let p = t.c.join("copia grande.mkv");
    let mut f = fs::File::create(&p).unwrap();
    t.revisar();
    for i in 0..60 {
        f.write_all(&[b'x'; 10_000]).unwrap();
        let n = t.pasan(MIN);
        assert!(n.is_empty() && p.exists(), "a los {i} minutos: {n:?}");
        std::thread::sleep(Duration::from_millis(3));
    }
    drop(f);
    assert_eq!(guardados(&t.dias(2)).0, 1);
    let guardado = fs::metadata(t.c.join("Videos/copia grande.mkv")).unwrap();
    assert_eq!(guardado.len(), 600_000);
}

/// Un documento abierto no se deja mover: se vuelve a probar sin molestar a nadie.
#[cfg(windows)]
#[test]
fn lo_que_esta_abierto_en_otro_programa_espera() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut t = Caso::nuevo(Espera::UnDia);
    let p = t.mk("informe.docx");
    t.mk("~$informe.docx");
    t.mk("otro.pdf");
    let solo_leer = 1; // FILE_SHARE_READ, como Word
    let abrir = |p: &Path| {
        let mut o = OpenOptions::new();
        o.read(true).write(true).share_mode(solo_leer).open(p)
    };
    let f = abrir(&p).unwrap();
    t.revisar();
    assert_eq!(guardados(&t.dias(2)).0, 1, "los demás no lo esperan");
    assert!(t.dias(3).is_empty() && p.exists());
    drop(f);
    assert_eq!(guardados(&t.dias(1)).0, 1);
    assert_eq!(t.archivos()[0], "Documentos/informe.docx");
}

#[test]
fn lo_que_se_esta_usando_cuenta_de_nuevo() {
    let mut t = Caso::nuevo(Espera::UnDia);
    let gastos = t.mk("gastos.xlsx");
    t.revisar();
    // Todos los días le agrega algo: no se lo sacan de ahí.
    for _ in 0..5 {
        assert!(t.pasan(20 * HORA).is_empty());
        agregar(&gastos, "otro gasto");
        assert!(t.pasan(HORA).is_empty());
    }
    assert!(gastos.exists());
    assert_eq!(guardados(&t.pasan(DIA)).0, 1);
    // Borrar uno y bajar otro con el mismo nombre tampoco lo apura.
    let a = t.mk("boleta.pdf");
    t.revisar();
    t.pasan(23 * HORA);
    fs::remove_file(&a).unwrap();
    crear(&a, "otra boleta, de otro mes", None);
    assert!(t.pasan(2 * HORA).is_empty());
    assert_eq!(guardados(&t.pasan(DIA)).0, 1);
}

#[test]
fn si_estuvo_apagada_cuenta_igual() {
    let mut t = Caso::nuevo(Espera::TresDias);
    t.mk("a.pdf");
    t.revisar();
    t.reiniciar();
    assert!(t.pasan(2 * DIA).is_empty());
    t.reiniciar();
    assert_eq!(guardados(&t.pasan(5 * DIA)).0, 1);
}

#[test]
fn que_cambie_la_hora_no_apura_ni_traba() {
    let mut t = Caso::nuevo(Espera::UnaSemana);
    t.mk("a.pdf");
    let mut encendida = 100;
    let mut revisar = |t: &mut Caso, pasa: i64, salto: i64| {
        encendida += pasa;
        t.v.encendida_hace(Some(Duration::from_secs(encendida as u64)));
        t.pasan(pasa + salto)
    };
    // Mientras está andando sabe cuánto pasó de verdad.
    assert!(revisar(&mut t, 0, 0).is_empty());
    for salto in [10 * DIA, 400 * DIA, -900 * DIA, 8 * DIA, 0] {
        assert!(revisar(&mut t, DIA, salto).is_empty(), "salto de {salto}");
    }
    assert!(revisar(&mut t, DIA, 0).is_empty(), "van seis días");
    assert_eq!(guardados(&revisar(&mut t, DIA, 0)).0, 1);
    drop(t);

    // Recién arrancado solo tiene el reloj: los saltos imposibles no cuentan.
    let mut t = Caso::nuevo(Espera::UnDia);
    t.mk("a.pdf");
    t.revisar();
    for salto in [-4000 * DIA, 4000 * DIA, 300 * DIA, -300 * DIA] {
        t.reiniciar();
        assert!(t.pasan(salto).is_empty(), "salto de {salto}");
    }
    t.pasan(23 * HORA);
    assert_eq!(guardados(&t.pasan(HORA)).0, 1, "no quedó trabado");
}

#[test]
fn en_pausa_no_toca_nada() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    t.mk("a.pdf");
    t.revisar();
    t.config.pausado_hasta = Some(t.reloj + DIA);
    assert!(t.pasan(HORA).is_empty() && t.pasan(HORA).is_empty());
    assert!(t.hay("a.pdf") && t.config.en_pausa(t.ahora()));
    assert_eq!(guardados(&t.pasan(22 * HORA)).0, 1);
    // Una pausa de años es que cambió la hora: no puede dejarlo parado para siempre.
    t.config.pausado_hasta = Some(t.reloj + 900 * DIA);
    assert!(!t.config.en_pausa(t.ahora()));
}

// ------------------------------------------------- respetar a la persona

#[test]
fn lo_que_se_devuelve_no_se_vuelve_a_tocar() {
    let mut t = Caso::nuevo(Espera::UnDia);
    t.mk("a.pdf");
    t.mk("b.jpg");
    t.revisar();
    let (n, id) = guardados(&t.pasan(DIA));
    assert_eq!(n, 2);
    assert_eq!(deshacer(&[id]).restaurados, 2);
    assert!(t.dias(3).is_empty());
    t.reiniciar();
    assert!(t.dias(3).is_empty());
    // Ni aunque lo cambien, le pongan otro nombre o apaguen y enciendan la carpeta.
    agregar(&t.c.join("a.pdf"), "una firma");
    fs::rename(t.c.join("b.jpg"), t.c.join("otro.jpg")).unwrap();
    fs::rename(t.c.join("otro.jpg"), t.c.join("B.jpg")).unwrap();
    assert!(t.dias(3).is_empty());
    t.config.carpetas[0].activa = false;
    t.revisar();
    t.config.carpetas[0].activa = true;
    assert!(t.dias(3).is_empty());
    assert_eq!(t.archivos(), ["B.jpg", "a.pdf"]);
    // Lo demás se sigue guardando, y también otro con el mismo nombre si el que se devolvió
    // ya no está.
    t.mk("c.pdf");
    fs::remove_file(t.c.join("a.pdf")).unwrap();
    assert_eq!(guardados(&t.dias(2)).0, 1);
    recien_creado(&t.c.join("a.pdf"), "uno que no tiene nada que ver");
    assert_eq!(guardados(&t.dias(2)).0, 1);
    assert_eq!(t.archivos(), ["B.jpg", "PDF/a.pdf", "PDF/c.pdf"]);
}

#[test]
fn lo_que_se_saca_a_mano_tampoco() {
    let mut t = Caso::nuevo(Espera::UnDia);
    for n in ["igual.pdf", "editado.pdf", "renombrado.pdf", "quieto.pdf"] {
        t.mk(n);
    }
    t.revisar();
    assert_eq!(guardados(&t.pasan(DIA)).0, 4);
    std::thread::sleep(Duration::from_millis(30));
    let (de, a) = (|n: &str| t.c.join("PDF").join(n), |n: &str| t.c.join(n));
    fs::rename(de("igual.pdf"), a("igual.pdf")).unwrap();
    // Al que se edita se lo reconoce por cuándo se creó. Wine no lo sabe: dice la hora del
    // último cambio.
    let creado = || fs::metadata(de("editado.pdf")).unwrap().created().ok();
    let antes = creado();
    agregar(&de("editado.pdf"), "con una nota");
    if creado() == antes {
        fs::rename(de("editado.pdf"), a("editado.pdf")).unwrap();
    }
    fs::rename(de("renombrado.pdf"), a("Contrato final.pdf")).unwrap();
    t.reiniciar();
    let antes = t.archivos();
    assert!(t.dias(4).is_empty());
    assert_eq!(t.archivos(), antes);
    assert!(t.hay("Contrato final.pdf") && t.hay("PDF/quieto.pdf") && t.hay("igual.pdf"));
}

/// La factura de todos los meses se llama siempre igual y la persona la va archivando.
#[test]
fn otro_archivo_con_el_mismo_nombre_no_es_el_que_volvio() {
    let mut t = Caso::nuevo(Espera::UnDia);
    t.mk("factura.pdf");
    t.revisar();
    guardados(&t.pasan(DIA));
    // La guardó en otro lado y bajó la siguiente.
    fs::create_dir(t.c.join("Luz")).unwrap();
    fs::rename(t.c.join("PDF/factura.pdf"), t.c.join("Luz/enero.pdf")).unwrap();
    std::thread::sleep(Duration::from_millis(30));
    recien_creado(&t.c.join("factura.pdf"), "la de febrero");
    assert_eq!(guardados(&t.dias(2)).0, 1);
    // Y si la anterior sigue ahí, van las dos.
    std::thread::sleep(Duration::from_millis(30));
    recien_creado(&t.c.join("factura.pdf"), "la de marzo, con aumento");
    assert_eq!(guardados(&t.dias(2)).0, 1);
    assert_eq!(
        t.archivos(),
        ["Luz/enero.pdf", "PDF/factura (1).pdf", "PDF/factura.pdf"]
    );
}

/// También lo que ordenó la persona y después deshizo, o sacó de donde lo había puesto.
#[test]
fn lo_que_ordena_la_persona_tambien_se_respeta() {
    let mut t = Caso::nuevo(Espera::UnDia);
    t.config.guardar().unwrap();
    t.config = Configuracion::cargar();
    t.mk("a.pdf");
    let plan = planificar(&t.c, Modo::Tipo, &Opciones::default()).unwrap();
    let r = ctl::aplicar_planes(&[plan], TipoOperacion::Orden, None);
    t.mk("otro.pdf");
    t.revisar();
    deshacer(&r.ids());
    assert_eq!(guardados(&t.dias(3)).0, 1);
    assert_eq!(t.archivos(), ["PDF/otro.pdf", "a.pdf"]);
    let plan = planificar(&t.c, Modo::Tipo, &Opciones::default()).unwrap();
    assert_eq!(
        ctl::aplicar_planes(&[plan], TipoOperacion::Orden, None).movidos(),
        1
    );
    t.pasan(HORA);
    fs::rename(t.c.join("PDF/a.pdf"), t.c.join("a.pdf")).unwrap();
    assert!(t.dias(3).is_empty());
}

/// Todo entre una revisión y la siguiente: sin enterarse de que pasó, parecería que nunca se
/// movió de ahí.
#[test]
fn lo_que_ordena_y_saca_antes_de_la_proxima_revision() {
    let mut t = Caso::nuevo(Espera::UnDia);
    t.config.guardar().unwrap();
    t.config = Configuracion::cargar();
    t.mk("a.pdf");
    t.revisar();
    let plan = planificar(&t.c, Modo::Tipo, &Opciones::default()).unwrap();
    ctl::aplicar_planes(&[plan], TipoOperacion::Orden, None);
    fs::rename(t.c.join("PDF/a.pdf"), t.c.join("a.pdf")).unwrap();
    assert!(t.dias(3).is_empty());
    assert!(t.hay("a.pdf"));
}

/// Por un acceso directo del sistema se llega a la misma carpeta con otro nombre.
#[cfg(unix)]
#[test]
fn la_misma_carpeta_escrita_de_dos_maneras() {
    let mut t = Caso::nuevo(Espera::UnDia);
    let otra = t.c.with_file_name("la misma");
    std::os::unix::fs::symlink(&t.c, &otra).unwrap();
    t.config.carpetas.push(Vigilada::nueva(&otra));
    t.mk("a.pdf");
    t.revisar();
    assert_eq!(t.proxima(), 15 * MIN);
    assert_eq!(guardados(&t.dias(2)).0, 1);
    fs::rename(t.c.join("PDF/a.pdf"), t.c.join("a.pdf")).unwrap();
    assert!(t.dias(3).is_empty());
    // Si se apaga la primera, sigue la otra.
    t.config.carpetas[0].activa = false;
    t.mk("b.pdf");
    assert_eq!(guardados(&t.dias(2)).0, 1);
    assert_eq!(t.archivos(), ["PDF/b.pdf", "a.pdf"]);
}

/// Si se pierde lo que recordaba, queda el historial.
#[test]
fn sin_memoria_todavia_reconoce_lo_devuelto() {
    let mut t = Caso::nuevo(Espera::UnDia);
    t.mk("a.pdf");
    t.mk("b.pdf");
    t.revisar();
    let (_, id) = guardados(&t.pasan(DIA));
    deshacer(&[id]);
    fs::write(t.estado(), "{ esto no se entiende").unwrap();
    t.reiniciar();
    t.mk("c.pdf");
    assert_eq!(guardados(&t.dias(3)).0, 1);
    assert_eq!(t.archivos(), ["PDF/c.pdf", "a.pdf", "b.pdf"]);
    let aparte = t.env.home_org.path().join("automatico-visto (dañado).json");
    assert_eq!(leer(&aparte), "{ esto no se entiende");
}

#[test]
fn al_apagar_y_encender_se_empieza_de_nuevo() {
    let mut t = Caso::nuevo(Espera::UnDia);
    t.mk("a.pdf");
    t.config.guardar().unwrap();
    t.config = Configuracion::cargar();
    t.revisar();
    t.pasan(23 * HORA);
    // Con el programa cerrado: nadie revisó mientras estuvo apagada.
    let encendida = t.config.carpetas[0].desde.expect("anota cuándo");
    t.config.carpetas[0].activa = false;
    t.config.guardar().unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    let mut c = Configuracion::cargar();
    assert!(!c.carpetas[0].activa);
    c.carpetas[0].activa = true;
    c.guardar().unwrap();
    t.config = Configuracion::cargar();
    assert!(t.config.carpetas[0].desde.unwrap() > encendida);
    assert!(t.pasan(5 * DIA).is_empty());
    assert!(t.pasan(23 * HORA).is_empty());
    assert_eq!(guardados(&t.pasan(HORA)).0, 1);
    // Guardar otra cosa no es encenderla.
    let antes = t.config.clone();
    antes.guardar().unwrap();
    assert_eq!(Configuracion::cargar(), antes);
}

// ------------------------------------------------------------ demasiados

#[test]
fn si_son_demasiados_pregunta_una_vez() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    t.revisar();
    for i in 0..201 {
        t.mk(&format!("f{i}.jpg"));
    }
    t.pasan(MIN);
    let n = t.pasan(MIN);
    assert_eq!(
        n,
        [Novedad::Demasiados {
            carpeta: t.c.clone(),
            cantidad: 201
        }]
    );
    assert_eq!(t.situacion().en_espera, Some(201));
    // No insiste, tampoco después de reiniciar, y mientras tanto no mueve ninguno.
    assert!(t.dias(2).is_empty());
    t.reiniciar();
    assert!(t.dias(2).is_empty());
    assert_eq!(nombres(&t.c).len(), 201);
    // Una vez por semana lo recuerda: mientras tanto no se guarda nada.
    assert_eq!(t.dias(6).len(), 1);
    assert_eq!(nombres(&t.c).len(), 201);
    // Salvo que ya sean muchos más.
    for i in 201..450 {
        t.mk(&format!("f{i}.jpg"));
    }
    t.pasan(MIN);
    assert!(matches!(
        t.pasan(MIN)[..],
        [Novedad::Demasiados { cantidad: 450, .. }]
    ));
    let c = t.c.clone();
    t.v.permitir(&c);
    let (n, id) = guardados(&t.pasan(MIN));
    assert_eq!(n, 450);
    assert_eq!(t.situacion().en_espera, None);
    // El permiso era para esos.
    for i in 0..300 {
        t.mk(&format!("g{i}.jpg"));
    }
    t.pasan(MIN);
    assert!(matches!(t.pasan(MIN)[..], [Novedad::Demasiados { .. }]));
    // Si la persona se ocupa de algunos y dejan de ser tantos, sigue solo.
    for i in 0..150 {
        fs::remove_file(t.c.join(format!("g{i}.jpg"))).unwrap();
    }
    assert_eq!(guardados(&t.pasan(MIN)).0, 150);
    assert_eq!(deshacer(&[id]).restaurados, 450);
    assert!(t.dias(1).is_empty(), "devueltos: ni los mueve ni pregunta");
}

#[test]
fn si_los_ordena_la_persona_ya_no_espera_nada() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    for i in 0..201 {
        t.mk(&format!("f{i}.jpg"));
    }
    t.revisar();
    assert_eq!(t.pasan(MIN).len(), 1);
    assert_eq!(t.situacion().en_espera, Some(201));
    let plan = planificar(&t.c, Modo::Tipo, &Opciones::default()).unwrap();
    ctl::aplicar_planes(&[plan], TipoOperacion::Orden, None);
    assert_eq!(
        t.situacion().en_espera,
        None,
        "la pantalla no espera a la revisión"
    );
}

#[test]
fn permitir_algo_que_ya_paso_no_deja_la_puerta_abierta() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    let c = t.c.clone();
    t.v.permitir(&c);
    t.revisar();
    for i in 0..250 {
        t.mk(&format!("f{i}.jpg"));
    }
    t.pasan(MIN);
    assert!(matches!(t.pasan(MIN)[..], [Novedad::Demasiados { .. }]));
}

// ------------------------------------------------------------ solo avisar

#[test]
fn avisar_sin_mover() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    t.config.carpetas[0].cuidado = Cuidado::Avisar;
    for i in 0..9 {
        t.mk(&format!("f{i}.jpg"));
    }
    t.mk("acceso.lnk");
    assert!(t.revisar().is_empty() && t.dias(1).is_empty(), "son pocos");
    t.mk("f9.jpg");
    let aviso = [Novedad::Sueltos {
        carpeta: t.c.clone(),
        cantidad: 10,
    }];
    assert_eq!(t.pasan(MIN), aviso);
    // Una vez por semana, también si se reinicia.
    t.reiniciar();
    assert!(t.dias(6).is_empty());
    assert_eq!(t.dias(7), aviso);
    t.config.carpetas[0].cada = Cada::Dia;
    assert_eq!(t.dias(3).len(), 3);
    assert_eq!(nombres(&t.c).len(), 11, "no movió nada");
    // Al pasar a «ordenar sola», los que había cuentan desde ahora.
    t.config.carpetas[0].cuidado = Cuidado::Ordenar;
    t.config.carpetas[0].espera = Espera::UnDia;
    assert!(t.pasan(MIN).is_empty() && t.pasan(23 * HORA).is_empty());
    assert_eq!(guardados(&t.pasan(HORA)).0, 10);
}

// ------------------------------------------------------------ cuando no se puede

#[test]
fn desconectada_no_olvida_nada() {
    let mut t = Caso::nuevo(Espera::TresDias);
    t.mk("a.pdf");
    t.revisar();
    let (n, id) = guardados(&t.pasan(3 * DIA));
    assert_eq!(n, 1);
    deshacer(&[id]);
    t.mk("b.pdf");
    t.revisar();
    let lejos = t.c.with_file_name("en otro lado");
    fs::rename(&t.c, &lejos).unwrap();
    assert!(!t.situacion().disponible);
    assert!(t.dias(2).is_empty());
    fs::rename(&lejos, &t.c).unwrap();
    assert!(t.situacion().disponible);
    // Los días que no estuvo también pasaron, y lo devuelto se sigue respetando.
    assert_eq!(guardados(&t.pasan(DIA)).0, 1);
    assert!(t.dias(5).is_empty());
    assert_eq!(t.archivos(), ["PDF/b.pdf", "a.pdf"]);
}

#[test]
fn si_hay_otra_operacion_espera_callado() {
    let mut t = Caso::nuevo(Espera::UnDia);
    t.mk("a.pdf");
    t.revisar();
    let bloqueo = Bloqueo::intentar(t.env.home_org.path()).unwrap().unwrap();
    assert!(t.pasan(DIA).is_empty());
    assert!(t.hay("a.pdf"));
    assert_eq!(t.proxima(), MIN, "vuelve a probar pronto");
    drop(bloqueo);
    assert_eq!(guardados(&t.pasan(MIN)).0, 1);
}

#[test]
fn sin_historial_no_mueve_y_avisa_una_vez() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    t.mk("a.pdf");
    t.revisar();
    let estorbo = t.env.home_org.path().join("historial");
    fs::write(&estorbo, "x").unwrap();
    assert!(problema(&t.pasan(MIN)).starts_with("No se movió ningún archivo"));
    assert!(t.dias(3).is_empty());
    assert_eq!(t.archivos(), ["a.pdf"]);
    fs::remove_file(&estorbo).unwrap();
    assert_eq!(guardados(&t.dias(1)).0, 1);
}

/// Si no puede recordar lo que hace, no lo hace.
#[test]
fn sin_poder_recordar_no_mueve() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    t.mk("a.pdf");
    // Una carpeta con cosas ocupa el lugar del archivo.
    fs::create_dir_all(t.estado().join("x")).unwrap();
    assert!(Vigilante::abrir().is_err());
    assert!(t.revisar().is_empty());
    assert!(problema(&t.pasan(MIN)).starts_with("No se movió ningún archivo"));
    assert!(t.dias(1).is_empty() && t.hay("a.pdf"));
}

#[test]
fn un_programa_o_un_proyecto_no_se_tocan() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    for n in ["juego.exe", "motor.dll", "leeme.txt"] {
        t.mk(n);
    }
    assert!(problema(&t.revisar()).starts_with("Parece un programa"));
    assert!(t.dias(2).is_empty());
    assert_eq!(nombres(&t.c).len(), 3);
    // Deja de parecerlo, y después parece otra cosa.
    fs::remove_file(t.c.join("motor.dll")).unwrap();
    assert_eq!(guardados(&t.dias(1)).0, 2);
    t.mk("package.json");
    assert!(problema(&t.revisar()).starts_with("Parece un proyecto"));
}

#[test]
fn una_carpeta_que_no_se_puede_ordenar() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    t.config.carpetas[0].ruta = PathBuf::from(if cfg!(windows) { r"C:\Windows" } else { "/etc" });
    assert!(problema(&t.revisar()).contains("carpeta del sistema"));
    assert!(t.dias(1).is_empty());
}

/// Los que no se dejan mover no frenan a los demás ni generan una operación tras otra.
#[cfg(unix)]
#[test]
fn si_un_destino_no_se_puede_escribir() {
    use std::os::unix::fs::PermissionsExt;
    let mut t = Caso::nuevo(Espera::AlMomento);
    t.mk("PDF/ya estaba.pdf");
    t.mk("a.pdf");
    let destino = t.c.join("PDF");
    let permisos = |m| fs::set_permissions(&destino, fs::Permissions::from_mode(m)).unwrap();
    permisos(0o555);
    if fs::write(destino.join("prueba"), "x").is_ok() {
        return; // el administrador puede escribir en cualquier lado
    }
    t.revisar();
    assert!(problema(&t.pasan(MIN)).contains("no se puede mover"));
    assert!(t.dias(1).is_empty());
    assert!(historial::listar().unwrap().is_empty());
    permisos(0o755);
    assert_eq!(guardados(&t.dias(1)).0, 1);
}

// ------------------------------------------------------------ qué se mueve

#[test]
fn solo_los_sueltos_y_como_pide_la_persona() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    t.modo = Modo::Fecha;
    // Aunque las opciones lo digan, solo nunca entra en las carpetas ni las mueve.
    t.opciones.recursivo = true;
    t.opciones.juntar_carpetas = true;
    t.opciones.excluir = vec!["mío*".into()];
    crear(&t.c.join("a.pdf"), "a", Some(ts(2023, 5, 10)));
    t.mk("Viaje/foto.jpg");
    t.mk("mío.txt");
    t.mk(".oculto");
    t.mk("acceso.lnk");
    t.revisar();
    assert_eq!(guardados(&t.pasan(MIN)).0, 1);
    assert_eq!(
        t.archivos(),
        [
            ".oculto",
            "2023/05-Mayo/a.pdf",
            "Viaje/foto.jpg",
            "acceso.lnk",
            "mío.txt"
        ]
    );
}

/// Un archivo suelto que se llama como la carpeta de destino y que no toca mover todavía.
#[test]
fn un_archivo_que_ocupa_el_nombre_de_la_carpeta() {
    let mut t = Caso::nuevo(Espera::UnDia);
    crear(&t.c.join("PDF"), "%PDF-1.7 sin extensión", None);
    t.revisar();
    let (_, id) = guardados(&t.pasan(DIA));
    deshacer(&[id]);
    assert!(t.hay("PDF"));
    t.mk("a.pdf");
    assert_eq!(guardados(&t.dias(2)).0, 1);
    assert!(t.hay("PDF") && t.hay("PDF (archivos)/a.pdf"));
}

/// Una película y sus subtítulos van juntos o no van.
#[test]
fn los_que_van_juntos_se_esperan() {
    let mut t = Caso::nuevo(Espera::UnDia);
    t.mk("Peli.mkv");
    t.mk("suelto.pdf");
    t.revisar();
    let sub = t.mk("Peli.es.srt");
    let plan = planificar(&t.c, Modo::Tipo, &Opciones::default()).unwrap();
    if plan.iter().all(|m| m.grupo.is_none()) {
        return; // todavía no se reconocen los grupos: lo prueba `memoria.rs`
    }
    t.pasan(12 * HORA);
    assert_eq!(guardados(&t.pasan(12 * HORA)).0, 1);
    assert!(t.hay("Peli.mkv") && sub.exists());
    assert_eq!(guardados(&t.pasan(12 * HORA)).0, 2);
    let juntos = |t: &Caso| t.hay("Videos/Peli.mkv") && t.hay("Videos/Peli.es.srt");
    assert!(juntos(&t));
    // Si la persona sacó uno de los dos, el que vuelve a bajar no se va solo.
    for n in ["Peli.mkv", "Peli.es.srt"] {
        fs::rename(t.c.join("Videos").join(n), t.c.join(n)).unwrap();
    }
    t.revisar();
    agregar(&sub, "otra versión");
    assert!(t.dias(3).is_empty());
}

// ------------------------------------------------------------ pantalla y ritmo

#[test]
fn cada_cuanto_revisa() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    assert_eq!(t.proxima(), MIN, "todavía no miró");
    t.revisar();
    assert_eq!(t.proxima(), MIN);
    t.config.carpetas[0].espera = Espera::UnDia;
    assert_eq!(t.proxima(), 15 * MIN);
    t.mk("a.pdf");
    t.revisar();
    t.pasan(DIA - 7 * MIN);
    assert_eq!(t.proxima(), 7 * MIN);
    t.pasan(6 * MIN + 50);
    assert_eq!(t.proxima(), MIN);
    // Algo que ya se tendría que haber guardado y no se puede no es para mirar a cada minuto.
    guardados(&t.pasan(MIN));
    t.mk("juego.exe");
    t.mk("motor.dll");
    t.mk("leeme.txt");
    problema(&t.revisar());
    assert!(t.dias(2).is_empty());
    assert_eq!(t.proxima(), 15 * MIN);
    // El aviso no es urgente, y lo apagado menos.
    t.config.carpetas[0].cuidado = Cuidado::Avisar;
    assert_eq!(t.proxima(), 15 * MIN);
    t.config.carpetas[0].activa = false;
    assert_eq!(t.proxima(), 15 * MIN);
}

#[test]
fn lo_que_muestra_la_pantalla() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    let otra = t.env.tmp.path().join("no está");
    t.config.carpetas.push(Vigilada::nueva(&otra));
    t.mk("a.pdf");
    t.mk("b.jpg");
    t.mk("acceso.lnk");
    t.revisar();
    let s = t.situacion();
    assert!(s.disponible && s.ruta == t.c);
    assert_eq!((s.sueltos, s.guardados_en_la_semana), (2, 0));
    assert_eq!((s.ultima_vez, s.en_espera), (None, None));
    let (_, id) = guardados(&t.pasan(MIN));
    let s = t.situacion();
    assert_eq!((s.sueltos, s.guardados_en_la_semana), (0, 2));
    assert!(s.ultima_vez.is_some());
    // Lo que se devolvió no cuenta, y lo que ordenó la persona tampoco.
    deshacer(&[id]);
    let plan = planificar(&t.c, Modo::Tipo, &Opciones::default()).unwrap();
    ctl::aplicar_planes(&[plan], TipoOperacion::Orden, None);
    assert_eq!(t.situacion().guardados_en_la_semana, 0);
    let como = |_: &Path| (Modo::Tipo, Opciones::default());
    let todas = t.v.situacion(&t.config, t.ahora(), &como);
    assert_eq!(todas.len(), 2);
    assert!(todas[1].ruta == otra && !todas[1].disponible);
}

/// Lo que se promete en la pantalla es lo que después pasa.
#[test]
fn dice_cuando_les_toca() {
    let mut t = Caso::nuevo(Espera::UnDia);
    let t0 = t.reloj;
    assert_eq!(t.situacion().turno, None);
    for n in ["a.pdf", "b.jpg", "c.txt"] {
        t.mk(n);
    }
    // Todavía no revisó: cuentan desde ahora.
    let s = t.situacion();
    let turno = s.turno.unwrap();
    assert_eq!((s.sueltos, turno.primero), (3, t0 + DIA));
    assert!(turno.cuantos == 3 && !turno.pregunta);
    t.revisar();
    // No se corre a medida que pasa el tiempo, tampoco si llega otro después.
    t.pasan(HORA);
    t.mk("tarde.mp3");
    let s = t.situacion();
    let turno = s.turno.unwrap();
    assert_eq!(
        (s.sueltos, turno.primero, turno.cuantos),
        (4, t0 + DIA, 3),
        "el último se guarda más tarde"
    );
    assert!(t.pasan(23 * HORA - 1).is_empty());
    assert_eq!(guardados(&t.pasan(1)).0, 3);
    // Mirar no es revisar: al que llegó después recién lo vio en esta.
    let turno = t.situacion().turno.unwrap();
    assert_eq!((turno.primero, turno.cuantos), (t0 + 2 * DIA - 1, 1));
    // Al cambiar la espera se sigue contando desde que está ahí.
    t.config.carpetas[0].espera = Espera::AlMomento;
    assert!(t.situacion().turno.unwrap().primero < t.reloj + MIN);
    t.config.carpetas[0].espera = Espera::UnaSemana;
    let primero = t.situacion().turno.unwrap().primero;
    assert_eq!(primero, t0 + 8 * DIA - 1);
    // Con otro reloj, la hora que se dice es la del reloj nuevo.
    let encendida = |t: &mut Caso, s| t.v.encendida_hace(Some(Duration::from_secs(s)));
    encendida(&mut t, 100);
    t.pasan(MIN);
    encendida(&mut t, 160);
    t.pasan(MIN + 3 * HORA);
    assert_eq!(t.situacion().turno.unwrap().primero, primero + 3 * HORA);
    // Apagada, o si solo avisa, no hay nada que prometer.
    t.config.carpetas[0].cuidado = Cuidado::Avisar;
    assert_eq!((t.situacion().sueltos, t.situacion().turno), (1, None));
    t.config.carpetas[0].activa = false;
    assert_eq!((t.situacion().sueltos, t.situacion().turno), (0, None));
}

#[test]
fn dice_si_va_a_preguntar() {
    let mut t = Caso::nuevo(Espera::UnDia);
    for i in 0..5 {
        t.mk(&format!("antes{i}.pdf"));
    }
    t.revisar();
    t.pasan(HORA);
    for i in 0..230 {
        t.mk(&format!("f{i}.jpg"));
    }
    t.revisar();
    // Primero van cinco: por esos no pregunta.
    let s = t.situacion();
    assert!(s.sueltos == 235 && !s.turno.unwrap().pregunta);
    assert_eq!(guardados(&t.pasan(23 * HORA)).0, 5);
    let s = t.situacion();
    let turno = s.turno.unwrap();
    assert!(turno.pregunta && turno.cuantos == 230 && s.en_espera.is_none());
    assert_eq!(turno.primero, t.reloj + HORA);
    assert!(matches!(t.pasan(HORA)[..], [Novedad::Demasiados { .. }]));
    let s = t.situacion();
    assert_eq!((s.en_espera, s.turno), (Some(230), None));
    // Los que llegaron después no son de los que se preguntó, y los que se van no se cuentan.
    t.mk("nuevo.pdf");
    fs::remove_file(t.c.join("f0.jpg")).unwrap();
    let s = t.situacion();
    assert_eq!((s.en_espera, s.sueltos), (Some(229), 230));
    // Con la mitad ya no son demasiados: van en la próxima.
    for i in 1..100 {
        fs::remove_file(t.c.join(format!("f{i}.jpg"))).unwrap();
    }
    let s = t.situacion();
    let turno = s.turno.unwrap();
    assert!(s.en_espera.is_none() && !turno.pregunta && turno.primero <= t.reloj);
    assert_eq!(guardados(&t.pasan(MIN)).0, 130);
}

#[test]
fn lo_devuelto_no_esta_pendiente() {
    let mut t = Caso::nuevo(Espera::UnDia);
    t.mk("a.pdf");
    t.mk("b.jpg");
    t.revisar();
    let (_, id) = guardados(&t.pasan(DIA));
    deshacer(&[id]);
    let s = t.situacion();
    assert_eq!((s.sueltos, s.devueltos, s.turno), (0, 2, None));
    t.mk("c.pdf");
    let s = t.situacion();
    assert_eq!((s.sueltos, s.devueltos), (1, 2));
    assert_eq!(guardados(&t.dias(2)).0, 1);
    // Con «solo avisar» tampoco se cuentan: no se avisa por ellos.
    t.config.carpetas[0].cuidado = Cuidado::Avisar;
    let s = t.situacion();
    assert_eq!((s.sueltos, s.devueltos), (0, 2));
}

/// El aviso sale una vez; en la pantalla se sigue viendo mientras dure.
#[test]
fn el_problema_se_ve_mientras_dure() {
    let mut t = Caso::nuevo(Espera::AlMomento);
    for n in ["juego.exe", "motor.dll", "leeme.txt"] {
        t.mk(n);
    }
    let texto = |t: &Caso| {
        let s = t.situacion();
        assert!(s.problema.is_none() || (s.turno.is_none() && s.en_espera.is_none()));
        s.problema.filter(|p| p.a_todos).map(|p| p.texto)
    };
    let parece = "Parece un programa: si se separan sus archivos, deja de abrir.";
    assert_eq!(texto(&t).as_deref(), Some(parece), "antes de revisar");
    assert!(problema(&t.revisar()).starts_with(parece));
    assert!(t.dias(3).is_empty());
    t.reiniciar();
    assert_eq!(texto(&t).as_deref(), Some(parece));
    fs::remove_file(t.c.join("motor.dll")).unwrap();
    assert_eq!(texto(&t), None);
    assert_eq!(guardados(&t.dias(1)).0, 2);

    // Uno que solo se sabe al querer mover.
    t.mk("a.pdf");
    t.revisar();
    let historial = t.env.home_org.path().join("historial");
    let lejos = historial.with_file_name("en otro lado");
    fs::rename(&historial, &lejos).unwrap();
    fs::write(&historial, "x").unwrap();
    let error = problema(&t.pasan(MIN));
    assert!(error.starts_with("No se movió ningún archivo"));
    assert!(t.dias(3).is_empty());
    t.reiniciar();
    assert_eq!(texto(&t), Some(error));
    fs::remove_file(&historial).unwrap();
    fs::rename(&lejos, &historial).unwrap();
    assert_eq!(guardados(&t.dias(1)).0, 1);
    assert_eq!(texto(&t), None);

    // Y una que no se puede ordenar nunca.
    t.config.carpetas[0].ruta = PathBuf::from(if cfg!(windows) { r"C:\Windows" } else { "/etc" });
    assert!(texto(&t).unwrap().contains("carpeta del sistema"));
}

// ------------------------------------------------------------ el disco

#[test]
fn la_configuracion_va_y_vuelve() {
    let _env = Entorno::nuevo();
    assert_eq!(Configuracion::cargar(), Configuracion::default());
    let mut c = Configuracion {
        carpetas: vec![Vigilada {
            cuidado: Cuidado::Avisar,
            cada: Cada::Dia,
            ..Vigilada::nueva("/casa/Descargas")
        }],
        pausado_hasta: Some(5),
    };
    c.guardar().unwrap();
    c.carpetas[0].desde = Configuracion::cargar().carpetas[0].desde;
    assert_eq!(Configuracion::cargar(), c);
    assert!(c.hay_algo_que_hacer());
}

#[test]
fn una_configuracion_danada_o_del_futuro() {
    let env = Entorno::nuevo();
    let p = env.home_org.path().join("automatico.json");
    fs::write(&p, "[1, 2").unwrap();
    assert_eq!(Configuracion::cargar(), Configuracion::default());
    let aparte = env.home_org.path().join("automatico (dañado).json");
    assert_eq!(leer(&aparte), "[1, 2");
    // Se sabe hasta que se guarde otra, aunque la haya apartado otro proceso.
    assert_eq!(Configuracion::leer(), Leida::Danada(aparte));
    assert_eq!(Configuracion::consultar(), None);
    Configuracion::editar(|_| {}).unwrap();
    assert!(matches!(Configuracion::leer(), Leida::Danada(_)));
    fs::write(&p, "{ otra vez").unwrap();
    let segunda = env.home_org.path().join("automatico (dañado 2).json");
    assert_eq!(Configuracion::consultar(), None);
    assert!(p.exists(), "consultar no toca nada");
    assert_eq!(Configuracion::leer(), Leida::Danada(segunda));
    let c = Configuracion::editar(|c| c.carpetas.push(Vigilada::nueva("/d"))).unwrap();
    assert!(c.carpetas[0].desde.is_some());
    assert_eq!(Configuracion::leer(), Leida::Bien(c));
    fs::write(
        &p,
        r#"{"version": 9, "carpetas": [{"ruta": "/d", "activa": true, "cuidado": "borrar",
            "espera": "un-mes", "cada": "hora", "color": 3}]}"#,
    )
    .unwrap();
    let c = Configuracion::cargar();
    let v = &c.carpetas[0];
    // Lo que no se entiende se toma por lo que menos toca.
    assert_eq!(
        (v.cuidado, v.espera, v.cada),
        (Cuidado::Avisar, Espera::UnaSemana, Cada::Semana)
    );
}

/// Un antivirus o una copia de seguridad la tienen tomada: no es que no haya nada elegido.
#[test]
fn una_configuracion_que_no_se_puede_leer_no_se_pisa() {
    let env = Entorno::nuevo();
    let p = env.home_org.path().join("automatico.json");
    let mut c = Configuracion::default();
    c.carpetas.push(Vigilada::nueva("/casa/Descargas"));
    c.guardar().unwrap();
    let guardada = fs::read(&p).unwrap();
    fs::remove_file(&p).unwrap();
    fs::create_dir(&p).unwrap(); // una carpeta no se puede leer
    assert!(matches!(Configuracion::leer(), Leida::SinLeer(_)));
    assert_eq!(Configuracion::consultar(), None);
    let agregar = |c: &mut Configuracion| c.carpetas.push(Vigilada::nueva("/casa/Escritorio"));
    let e = Configuracion::editar(agregar).unwrap_err().to_string();
    assert!(
        e.starts_with("Ahora no se puede leer la lista de carpetas"),
        "{e}"
    );
    assert!(Configuracion::default().guardar().is_err());
    assert!(p.is_dir() && fs::read_dir(env.home_org.path()).unwrap().count() == 1);
    fs::remove_dir(&p).unwrap();
    fs::write(&p, guardada).unwrap();
    let c = Configuracion::editar(agregar).unwrap();
    assert_eq!(c.carpetas.len(), 2);
    assert_eq!(Configuracion::cargar(), c);
}

#[test]
fn lo_que_recordaba_una_version_del_futuro() {
    let mut t = Caso::nuevo(Espera::UnDia);
    t.mk("a.pdf");
    t.revisar();
    let mut j: serde_json::Value = serde_json::from_str(&leer(&t.estado())).unwrap();
    j["version"] = 7.into();
    j["carpetas"][0]["humor"] = "bueno".into();
    j["carpetas"][0]["vistos"]["a.pdf"]["color"] = "rojo".into();
    fs::write(t.estado(), j.to_string()).unwrap();
    t.reiniciar();
    assert_eq!(guardados(&t.pasan(DIA)).0, 1, "siguió contando");
    let j: serde_json::Value = serde_json::from_str(&leer(&t.estado())).unwrap();
    assert_eq!(j["version"], 7);
    assert_eq!(j["carpetas"][0]["humor"], "bueno");
}

/// Sin novedades no escribe: un disco externo o una notebook pueden dormir.
#[test]
fn si_no_pasa_nada_no_escribe() {
    let mut t = Caso::nuevo(Espera::UnDia);
    t.mk("a.pdf");
    t.revisar();
    let antes = fs::metadata(t.estado()).unwrap().modified().unwrap();
    std::thread::sleep(Duration::from_millis(20));
    for _ in 0..20 {
        t.pasan(15 * MIN);
    }
    let despues = fs::metadata(t.estado()).unwrap().modified().unwrap();
    assert_eq!(antes, despues);
}

// ------------------------------------------------------------ varios procesos

#[test]
fn dos_a_la_vez_guardan_una_sola_vez() {
    let mut t = Caso::nuevo(Espera::UnDia);
    for i in 0..100 {
        t.mk(&format!("f{i}.jpg"));
    }
    t.revisar();
    t.reloj += DIA;
    let (config, ahora) = (t.config.clone(), t.ahora());
    let una = || {
        let mut v = Vigilante::abrir().unwrap();
        v.revisar(&config, ahora, &|_| (Modo::Tipo, Opciones::default()))
    };
    let todas: Vec<Novedad> = std::thread::scope(|s| {
        let hilos: Vec<_> = (0..4).map(|_| s.spawn(una)).collect();
        hilos.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let (n, id) = guardados(&todas);
    assert_eq!(n, 100);
    assert_eq!(deshacer(&[id]).restaurados, 100);
    // El que venía de antes se entera de lo que hicieron los otros.
    assert!(t.dias(3).is_empty());
}

/// Lo matan justo mientras mueve: después se sabe qué movió, y lo que se saca a mano se
/// respeta aunque nunca haya llegado a anotar cómo terminó.
#[test]
fn matarlo_mientras_mueve() {
    const HIJO: &str = "ORGANIZADOR_PRUEBA_AUTOMATICO";
    const TOTAL: usize = 190;
    let revisar = |c: &Path, ahora: u64| {
        let config = Configuracion {
            carpetas: vec![Vigilada::nueva(c)],
            ..Configuracion::default()
        };
        let ahora = UNIX_EPOCH + Duration::from_secs(ahora);
        Vigilante::abrir()
            .unwrap()
            .revisar(&config, ahora, &|_| (Modo::Tipo, Opciones::default()))
    };
    const T0: u64 = 1_800_000_000;
    if let Some(c) = std::env::var_os(HIJO) {
        revisar(Path::new(&c), T0 + DIA as u64);
        return;
    }
    let env = Entorno::nuevo();
    let c = env.carpeta();
    for i in 0..TOTAL {
        crear(&c.join(format!("f{i}.jpg")), &i.to_string(), None);
    }
    assert!(revisar(&c, T0).is_empty());
    let mut hijo = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "matarlo_mientras_mueve"])
        .env(HIJO, &c)
        .env("ORGANIZADOR_HOME", env.home_org.path())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let movidos = || fs::read_dir(c.join("Imágenes")).map_or(0, Iterator::count);
    let limite = Instant::now() + Duration::from_secs(30);
    while movidos() == 0 && Instant::now() < limite {
        std::hint::spin_loop();
    }
    hijo.kill().unwrap();
    hijo.wait().unwrap();
    let n = movidos();
    assert!(n > 0);
    // Si lo mataron a la mitad, el historial se completa; si llegó al final, ya estaba.
    historial::recuperar().unwrap();
    let r = historial::ultimo().unwrap().unwrap();
    assert_eq!(
        (r.movimientos.len(), r.tipo),
        (n, TipoOperacion::Automatico)
    );
    // La persona saca uno de los que alcanzó a mover.
    let sacado = nombres(&c.join("Imágenes")).remove(0);
    fs::rename(c.join("Imágenes").join(&sacado), c.join(&sacado)).unwrap();
    for d in 2..6 {
        revisar(&c, T0 + d * DIA as u64);
    }
    assert!(c.join(&sacado).is_file());
    assert_eq!(movidos(), TOTAL - 1, "los demás se guardaron");
}

// ------------------------------------------------------------ al azar

/// Números al azar que son siempre los mismos.
struct Azar(u64);

impl Azar {
    fn hasta(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn uno<'a, T>(&mut self, v: &'a [T]) -> Option<&'a T> {
        (!v.is_empty()).then(|| &v[self.hasta(v.len())])
    }
}

/// Lo que se sabe de un archivo suelto, por afuera del programa.
struct Suelto {
    /// Desde cuándo está ahí sin cambios, en tiempo de verdad.
    desde: i64,
    /// La persona lo devolvió.
    devuelto: bool,
    /// Lo editó o le cambió el nombre después de la última revisión.
    editado: bool,
    renombrado: bool,
}

/// Meses de uso en unos segundos: archivos que llegan, crecen, se borran, se devuelven y se
/// sacan a mano, relojes que saltan, reinicios, discos que se desconectan. Pase lo que pase:
/// ningún contenido desaparece, nada se mueve antes de tiempo, lo devuelto no se vuelve a
/// mover solo, lo demás se termina guardando y todo se puede deshacer.
#[test]
fn meses_de_uso_al_azar() {
    let espera = [Espera::AlMomento, Espera::UnDia, Espera::TresDias];
    let segundos = [0, DIA, 3 * DIA];
    let env = Entorno::nuevo();
    let base = validar_carpeta(env.tmp.path()).unwrap();
    let carpetas: Vec<PathBuf> = ["uno", "dos", "tres"].map(|n| base.join(n)).into();
    let mut config = Configuracion::default();
    for (c, espera) in carpetas.iter().zip(espera) {
        fs::create_dir(c).unwrap();
        config.carpetas.push(Vigilada {
            espera,
            ..Vigilada::nueva(c)
        });
    }
    config.guardar().unwrap();
    let config = Configuracion::cargar();
    let como = |_: &Path| (Modo::Tipo, Opciones::default());
    let sueltos_en = |c: &Path| -> Vec<PathBuf> {
        let de_archivos = |e: fs::DirEntry| e.path().is_file().then(|| e.path());
        let v = fs::read_dir(c).into_iter().flatten().flatten();
        v.filter_map(de_archivos).collect()
    };
    // Cada archivo empieza con un número que no se repite: así se lo reconoce siempre.
    let quien = |p: &Path| -> String { leer(p).split(' ').next().unwrap().to_string() };

    // Para buscar otros casos: `SEMILLA=123 PASOS=3000 cargo test meses_de_uso`.
    let de_afuera = |n: &str| std::env::var(n).ok().and_then(|x| x.parse::<u64>().ok());
    let mut azar = Azar(de_afuera("SEMILLA").unwrap_or(0x5EED_CAFE_F00D));
    let pasos = de_afuera("PASOS").unwrap_or(300);
    let mut v = Vigilante::abrir().unwrap();
    let mut otro = Vigilante::abrir().unwrap();
    let (mut real, mut desvio, mut encendida) = (1_800_000_000i64, 0i64, 0i64);
    let mut sueltos: HashMap<String, Suelto> = HashMap::new();
    let mut hubo_devuelto: HashSet<PathBuf> = HashSet::new();
    // Si cambia la hora entre que arranca y la primera revisión, no hay cómo saberlo.
    let mut ya_miro = false;
    let mut vivos = 0usize;
    let (mut guardadas, mut devueltas, mut creados, mut prometidas) = (0, 0, 0, 0);
    for paso in 0..pasos + 60 {
        // Al final ya no pasa nada más: lo que quedaba pendiente se tiene que guardar.
        let tranquilo = paso >= pasos;
        let c = carpetas[azar.hasta(3)].clone();
        let hay = sueltos_en(&c);
        let mut cambio_la_hora = false;
        match if tranquilo { 99 } else { azar.hasta(20) } {
            // Llega un archivo, a veces con un nombre que ya se usó.
            0..=6 => {
                let ext = *azar
                    .uno(&["pdf", "jpg", "txt", "zip", "raro", "mkv"])
                    .unwrap();
                let p = c.join(format!("{}.{ext}", azar.hasta(60)));
                // Donde hubo uno devuelto, el que aparece enseguida se toma por el mismo.
                if !p.exists() && !hubo_devuelto.contains(&p) {
                    // La fecha de creación que da el disco puede venir atrasada unos milisegundos.
                    std::thread::sleep(Duration::from_millis(5));
                    creados += 1;
                    vivos += 1;
                    recien_creado(&p, &format!("n{creados} {}", "x".repeat(azar.hasta(9))));
                    let f = OpenOptions::new().write(true).open(&p).unwrap();
                    let fecha = UNIX_EPOCH + Duration::from_secs(real as u64);
                    f.set_modified(fecha).unwrap();
                    let s = Suelto {
                        desde: real,
                        devuelto: false,
                        editado: false,
                        renombrado: false,
                    };
                    sueltos.insert(format!("n{creados}"), s);
                }
            }
            // Uno crece, y otro lo borra la persona.
            7 => {
                if let Some(p) = azar.uno(&hay) {
                    agregar(p, " y sigue");
                    let s = sueltos.get_mut(&quien(p)).unwrap();
                    s.desde = real;
                    s.editado = true;
                }
            }
            8 => {
                if let Some(p) = azar.uno(&hay) {
                    sueltos.remove(&quien(p));
                    fs::remove_file(p).unwrap();
                    vivos -= 1;
                }
            }
            // Saca a mano uno que ya estaba guardado.
            9 => {
                let guardados = archivos(&c);
                let guardados: Vec<&String> =
                    guardados.iter().filter(|a| a.contains('/')).collect();
                if let Some(a) = azar.uno(&guardados) {
                    let p = c.join(a);
                    let destino = c.join(p.file_name().unwrap());
                    if !destino.exists() {
                        fs::rename(&p, &destino).unwrap();
                        let s = Suelto {
                            desde: real,
                            devuelto: true,
                            editado: false,
                            renombrado: false,
                        };
                        sueltos.insert(quien(&destino), s);
                    }
                }
            }
            // Deshace una operación cualquiera, a veces con otro nombre si está ocupado.
            10 => {
                let filas = historial::resumenes().unwrap().filas;
                let filas: Vec<_> = filas.iter().filter(|f| f.quedan > 0).collect();
                if let Some(f) = azar.uno(&filas) {
                    let id = f.id.clone();
                    let mut ids = ctl::dependientes(&id).unwrap();
                    ids.push(id);
                    let opciones = OpcionesDeshacer {
                        con_otro_nombre: azar.hasta(2) == 0,
                    };
                    let mut seguimiento = Seguimiento {
                        avance: &mut |_, _| {},
                        detener: &|| false,
                    };
                    let d = ctl::deshacer_ids(&ids, opciones, &mut seguimiento).unwrap();
                    assert!(d.errores.is_empty(), "{:?}", d.errores);
                    devueltas += d.restaurados;
                }
            }
            // Ordena la carpeta desde la ventana.
            11 if azar.hasta(4) == 0 => {
                let plan = planificar(&c, Modo::Tipo, &Opciones::default()).unwrap();
                ctl::aplicar_planes(&[plan], TipoOperacion::Orden, None);
            }
            // Cambia la hora, se reinicia, hay dos andando o se desconecta el disco un rato.
            12 if ya_miro => {
                desvio += (azar.hasta(4000) as i64 - 2000) * DIA / 4;
                cambio_la_hora = true;
            }
            13 => {
                v = Vigilante::abrir().unwrap();
                ya_miro = false;
            }
            14 => {
                std::mem::swap(&mut v, &mut otro);
                ya_miro = false;
            }
            15 => {
                let lejos = c.with_extension("lejos");
                fs::rename(&c, &lejos).unwrap();
                real += HORA;
                encendida += HORA;
                v.encendida_hace(Some(Duration::from_secs(encendida as u64)));
                let ahora = UNIX_EPOCH + Duration::from_secs((real + desvio) as u64);
                v.revisar(&config, ahora, &como);
                fs::rename(&lejos, &c).unwrap();
            }
            // Le cambia el nombre a uno suelto: si no lo había devuelto, empieza a contar.
            16 => {
                if let Some(p) = azar.uno(&hay) {
                    let otro = c.join(format!("{}.pdf", 100 + azar.hasta(60)));
                    if !otro.exists() {
                        fs::rename(p, &otro).unwrap();
                        let s = sueltos.get_mut(&quien(&otro)).unwrap();
                        s.desde = real;
                        s.renombrado = true;
                    }
                }
            }
            _ => {}
        }
        // Lo que apareció suelto sin que lo trajera nadie más, volvió.
        let ahora_sueltos: HashMap<String, PathBuf> = carpetas
            .iter()
            .flat_map(|c| sueltos_en(c))
            .map(|p| (quien(&p), p))
            .collect();
        sueltos.retain(|q, _| ahora_sueltos.contains_key(q));
        for q in ahora_sueltos.keys() {
            sueltos.entry(q.clone()).or_insert(Suelto {
                desde: real,
                devuelto: true,
                editado: false,
                renombrado: false,
            });
        }
        let devueltos = ahora_sueltos.iter().filter(|(q, _)| sueltos[*q].devuelto);
        hubo_devuelto.extend(devueltos.map(|(_, p)| p.clone()));

        // Con otro nombre y otro contenido no hay cómo reconocerlo: pasa por uno nuevo.
        for s in sueltos.values_mut() {
            s.devuelto &= !(s.editado && s.renombrado);
        }
        // A veces la persona hace varias cosas seguidas antes de la próxima revisión.
        if !tranquilo && !cambio_la_hora && azar.hasta(3) == 0 {
            real += 5;
            encendida += 5;
            continue;
        }
        let pasa = if tranquilo {
            DIA / 4
        } else {
            [MIN, MIN, 10 * MIN, HORA, 5 * HORA, DIA][azar.hasta(6)]
        };
        real += pasa;
        encendida += pasa;
        ya_miro = true;
        for s in sueltos.values_mut() {
            (s.editado, s.renombrado) = (false, false);
        }
        v.encendida_hace(Some(Duration::from_secs(encendida as u64)));
        let ahora = UNIX_EPOCH + Duration::from_secs((real + desvio) as u64);
        // Lo que diría la ventana en ese momento.
        let dicho = Vigilante::abrir().unwrap();
        let dicho = dicho.situacion(&config, ahora, &como);
        let mut van = [0; 3];
        for n in v.revisar(&config, ahora, &como) {
            let Novedad::Guardados {
                carpeta,
                id,
                movidos,
            } = n
            else {
                panic!("paso {paso}: {n:?}");
            };
            let i = carpetas.iter().position(|c| *c == carpeta).unwrap();
            van[i] = movidos;
            let r = historial::cargar_exacto(&id).unwrap();
            assert_eq!(r.movimientos.len(), movidos);
            guardadas += movidos;
            for m in &r.movimientos {
                let q = quien(Path::new(&m.destino));
                let s = sueltos.remove(&q).expect("estaba suelto");
                assert!(!s.devuelto, "paso {paso}: volvió a mover {q}, {m:?}");
                let espero = real - s.desde;
                assert!(espero >= segundos[i], "paso {paso}: {q} esperó {espero}");
            }
        }
        let total: usize = carpetas.iter().map(|c| archivos(c).len()).sum();
        assert_eq!(total, vivos, "paso {paso}: se perdió o se duplicó algo");
        for (s, van) in dicho.iter().zip(van) {
            let toca = s.turno.filter(|t| t.primero <= real + desvio);
            // Los que llegan al minuto siguiente se cuentan con los de ahora.
            let bien = toca.map_or(van == 0, |t| (1..=t.cuantos).contains(&van));
            assert!(
                bien || cambio_la_hora,
                "paso {paso}: dijo {s:?} y guardó {van}"
            );
            prometidas += usize::from(toca.is_some());
        }
    }
    assert!(prometidas > 10, "{prometidas}");
    assert!(guardadas > 30 && devueltas > 5, "{guardadas} {devueltas}");
    // No queda nada sin guardar, salvo lo devuelto y lo que lo acompaña (`peli.mkv`, `peli.jpg`).
    let quedan: Vec<PathBuf> = carpetas.iter().flat_map(|c| sueltos_en(c)).collect();
    let devuelto = |p: &PathBuf| sueltos[&quien(p)].devuelto;
    for p in &quedan {
        let mut juntos = quedan
            .iter()
            .filter(|x| x.with_extension("") == p.with_extension(""));
        assert!(juntos.any(devuelto), "quedó sin guardar: {p:?}");
    }

    // Todo lo que sigue guardado por una operación se puede devolver.
    let ids: Vec<String> = historial::listar()
        .unwrap()
        .into_iter()
        .filter(|r| !r.deshecha)
        .filter_map(|r| r.id)
        .collect();
    let mut seguimiento = Seguimiento {
        avance: &mut |_, _| {},
        detener: &|| false,
    };
    let opciones = OpcionesDeshacer {
        con_otro_nombre: true,
    };
    let d = ctl::deshacer_ids(&ids, opciones, &mut seguimiento).unwrap();
    assert!(d.completa(), "{d:?}");
    let total: usize = carpetas.iter().map(|c| archivos(c).len()).sum();
    assert_eq!(total, vivos);
}
