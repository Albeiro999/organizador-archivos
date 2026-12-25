//! Una sola ventana y un solo proceso en segundo plano, y cómo se hablan entre ellos.
//!
//! Quién está primero lo decide un archivo bloqueado en la carpeta de datos: el sistema lo
//! suelta solo si el proceso muere, y dos personas de la misma PC tienen cada una el suyo.
//! En Windows además hay un mutex con nombre (`OrganizadorDeArchivos.Ventana` y
//! `OrganizadorDeArchivos.SegundoPlano`), para que el instalador sepa si está abierto.
//!
//! Los mensajes son archivos en `buzon/<papel>/`. Se escriben con otro nombre y recién al
//! final se les pone el definitivo, así nunca se lee uno a medias.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Un mensaje que nadie leyó en este tiempo ya no interesa: abrir el programa a la tarde no
/// tiene que hacer lo que se pidió a la mañana.
const VIGENCIA: Duration = Duration::from_secs(5 * 60);

/// Los mensajes son órdenes cortas y rutas. Algo más grande no es nuestro.
const MAXIMO: usize = 64 * 1024;

/// Cuánto insistir con algo que otro proceso está usando por un instante.
const INSISTIR: Duration = Duration::from_millis(100);

/// Qué proceso es.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Papel {
    /// La ventana.
    Ventana,
    /// El que cuida las carpetas sin ventana.
    SegundoPlano,
}

impl Papel {
    fn nombre(self) -> &'static str {
        match self {
            Papel::Ventana => "ventana",
            Papel::SegundoPlano => "segundo-plano",
        }
    }

    fn bloqueo(self, datos: &Path) -> PathBuf {
        datos.join(format!("{}.lock", self.nombre()))
    }
}

/// Mientras exista, este proceso es el único con su papel.
#[derive(Debug)]
pub struct Instancia {
    buzon: Buzon,
    /// Mensajes ya leídos que no se dejaron borrar, para no leerlos otra vez.
    leidos: Mutex<HashSet<OsString>>,
    escucha: Mutex<Option<interno::Escucha>>,
    timbre: interno::Timbre,
    _bloqueo: File,
}

/// Toma el lugar. `None` si ya hay otro proceso con ese papel. `datos`: la carpeta de datos
/// del programa.
pub fn tomar(datos: &Path, papel: Papel) -> io::Result<Option<Instancia>> {
    fs::create_dir_all(datos)?;
    let archivo = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(papel.bloqueo(datos))?;
    let limite = Instant::now() + INSISTIR;
    loop {
        match archivo.try_lock() {
            Ok(()) => break,
            // Puede ser alguien que solo está mirando con `hay`, y eso dura un instante.
            Err(TryLockError::WouldBlock) if Instant::now() < limite => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(TryLockError::WouldBlock) => return Ok(None),
            // Hay discos de red que no saben bloquear.
            Err(TryLockError::Error(_)) if interno::hay_mutex(papel) => return Ok(None),
            Err(TryLockError::Error(_)) => break,
        }
    }
    let buzon = Buzon::abrir(datos, papel)?;
    Ok(Some(Instancia {
        timbre: interno::Timbre::nuevo(&buzon, papel)?,
        buzon,
        leidos: Mutex::default(),
        escucha: Mutex::default(),
        _bloqueo: archivo,
    }))
}

/// Si hay un proceso con ese papel.
pub fn hay(datos: &Path, papel: Papel) -> bool {
    let Ok(archivo) = OpenOptions::new().write(true).open(papel.bloqueo(datos)) else {
        return false;
    };
    match archivo.try_lock_shared() {
        Ok(()) => {
            let _ = archivo.unlock();
            false
        }
        Err(TryLockError::WouldBlock) => true,
        Err(TryLockError::Error(_)) => interno::hay_mutex(papel),
    }
}

/// Le deja un mensaje al proceso con ese papel y le permite pasar al frente.
///
/// No falla si no hay ninguno: lo lee el próximo que tome ese papel, si es enseguida.
pub fn enviar(datos: &Path, papel: Papel, mensaje: &str) -> io::Result<()> {
    mandar(datos, papel, mensaje).map(|_| ())
}

/// Como [`enviar`], pero espera a que lo lean. `false` si no: el otro se estaba cerrando, o
/// pasó `espera` y no contesta. En ese caso retira el mensaje.
pub fn enviar_y_esperar(
    datos: &Path,
    papel: Papel,
    mensaje: &str,
    espera: Duration,
) -> io::Result<bool> {
    let ruta = mandar(datos, papel, mensaje)?;
    let limite = Instant::now() + espera;
    // Primero se fija si está y después si lo leyó: pudo leerlo justo antes de irse.
    while hay(datos, papel) && ruta.exists() && Instant::now() < limite {
        std::thread::sleep(Duration::from_millis(15));
    }
    // Leer un mensaje lo borra: si todavía se puede borrar, nadie lo leyó.
    Ok(insistir(|| fs::remove_file(&ruta)).is_err())
}

fn mandar(datos: &Path, papel: Papel, mensaje: &str) -> io::Result<PathBuf> {
    if mensaje.len() > MAXIMO {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "el mensaje es demasiado largo",
        ));
    }
    let buzon = Buzon::abrir(datos, papel)?;
    // Antes de dejarlo: el otro puede leerlo y querer pasar al frente al instante.
    interno::permitir_frente();
    let ruta = buzon.dejar(mensaje)?;
    interno::tocar_timbre(&buzon);
    Ok(ruta)
}

impl Instancia {
    /// Mensajes que llegaron, en orden. Se leen una sola vez.
    pub fn recibir(&self) -> Vec<String> {
        let mut leidos = asegurar(&self.leidos);
        let mut mensajes = Vec::new();
        for ruta in self.buzon.vigentes() {
            let nombre = ruta.file_name().unwrap_or_default().to_os_string();
            if !leidos.contains(&nombre) {
                match insistir(|| leer_corto(&ruta)) {
                    Ok(texto) => mensajes.extend(texto),
                    // No se pudo ni abrir: queda para la próxima vez.
                    Err(_) => continue,
                }
            }
            if insistir(|| fs::remove_file(&ruta)).is_ok() {
                leidos.remove(&nombre);
            } else {
                leidos.insert(nombre);
            }
        }
        mensajes
    }

    /// Llama a `avisar` (desde otro hilo) cada vez que llega un mensaje, y también enseguida
    /// si ya había alguno. Otra llamada reemplaza a la anterior. Deja de llamarla cuando la
    /// instancia se suelta.
    pub fn al_llegar(&self, avisar: impl Fn() + Send + 'static) {
        let mut escucha = asegurar(&self.escucha);
        // Primero se va la anterior, para que no se quede con el aviso de la nueva.
        *escucha = None;
        *escucha = self.timbre.escuchar(self.buzon.clone(), Box::new(avisar));
    }
}

/// El contenido de un mensaje; `None` si no es uno nuestro.
fn leer_corto(ruta: &Path) -> io::Result<Option<String>> {
    let mut datos = Vec::new();
    File::open(ruta)?
        .take(MAXIMO as u64 + 1)
        .read_to_end(&mut datos)?;
    if datos.len() > MAXIMO {
        return Ok(None);
    }
    Ok(String::from_utf8(datos).ok())
}

/// Repite `f` un rato corto: recién creado, el antivirus puede tener abierto el archivo.
fn insistir<T>(f: impl Fn() -> io::Result<T>) -> io::Result<T> {
    let limite = Instant::now() + INSISTIR;
    loop {
        match f() {
            Err(e) if e.kind() != io::ErrorKind::NotFound && Instant::now() < limite => {
                std::thread::sleep(Duration::from_millis(10));
            }
            r => return r,
        }
    }
}

/// Un hilo que entró en pánico no deja nada a medias en lo que se guarda acá.
fn asegurar<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// La carpeta donde se dejan los mensajes para un papel.
#[derive(Debug, Clone)]
struct Buzon {
    carpeta: PathBuf,
}

impl Buzon {
    fn abrir(datos: &Path, papel: Papel) -> io::Result<Buzon> {
        let carpeta = datos.join("buzon").join(papel.nombre());
        fs::create_dir_all(&carpeta)?;
        Ok(Buzon { carpeta })
    }

    fn dejar(&self, mensaje: &str) -> io::Result<PathBuf> {
        static NUMERO: AtomicU64 = AtomicU64::new(0);
        // De paso se van los que nadie leyó.
        self.vigentes();
        // Ordenados por nombre quedan en el orden en que se mandaron.
        let nombre = format!(
            "{:020}-{:010}-{:010}",
            ahora().as_micros(),
            std::process::id(),
            NUMERO.fetch_add(1, Ordering::Relaxed)
        );
        let temporal = self.carpeta.join(format!("{nombre}.tmp"));
        let ruta = self.carpeta.join(format!("{nombre}.msj"));
        let r = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporal)
            .and_then(|mut f| f.write_all(mensaje.as_bytes()))
            .and_then(|()| insistir(|| fs::rename(&temporal, &ruta)));
        if r.is_err() {
            let _ = fs::remove_file(&temporal);
        }
        r.map(|()| ruta)
    }

    /// Los mensajes que todavía interesan, del más viejo al más nuevo. Borra los vencidos.
    fn vigentes(&self) -> Vec<PathBuf> {
        let ahora = ahora();
        let mut rutas: Vec<PathBuf> = fs::read_dir(&self.carpeta)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|ruta| {
                let Some(cuando) = fecha(ruta) else {
                    return false; // no es nuestro
                };
                // Con el reloj atrasado un mensaje puede parecer del futuro.
                if ahora.abs_diff(cuando) > VIGENCIA {
                    let _ = fs::remove_file(ruta);
                    return false;
                }
                ruta.extension().is_some_and(|x| x == "msj")
            })
            .collect();
        rutas.sort_unstable();
        rutas
    }
}

fn ahora() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

/// Cuándo se mandó, según el nombre.
fn fecha(ruta: &Path) -> Option<Duration> {
    let micros = ruta.file_name()?.to_str()?.split_once('-')?.0;
    Some(Duration::from_micros(micros.parse().ok()?))
}

/// En los demás sistemas se mira la carpeta cada tanto: es chica y casi siempre está vacía.
#[cfg(not(windows))]
mod interno {
    use super::{Buzon, Duration, Papel};
    use std::io;
    use std::sync::mpsc::{self, RecvTimeoutError, TryRecvError};

    const CADA: Duration = Duration::from_millis(500);

    #[derive(Debug)]
    pub struct Timbre;

    /// Al soltarla se corta el canal y el hilo termina.
    #[derive(Debug)]
    pub struct Escucha {
        _parar: mpsc::Sender<()>,
    }

    impl Timbre {
        pub fn nuevo(_buzon: &Buzon, _papel: Papel) -> io::Result<Timbre> {
            Ok(Timbre)
        }

        pub fn escuchar(&self, buzon: Buzon, avisar: Box<dyn Fn() + Send>) -> Option<Escucha> {
            let (parar, parado) = mpsc::channel();
            let hilo = move || {
                let mut avisados = Vec::new();
                loop {
                    let hay = buzon.vigentes();
                    if hay.iter().any(|m| !avisados.contains(m)) {
                        // Pudo llegar después de que reemplazaran a esta escucha.
                        if parado.try_recv() == Err(TryRecvError::Disconnected) {
                            return;
                        }
                        avisar();
                    }
                    avisados = hay;
                    if parado.recv_timeout(CADA) != Err(RecvTimeoutError::Timeout) {
                        return;
                    }
                }
            };
            let nuevo = std::thread::Builder::new().name("buzon".into()).spawn(hilo);
            nuevo.ok().map(|_| Escucha { _parar: parar })
        }
    }

    pub fn hay_mutex(_papel: Papel) -> bool {
        false
    }

    pub fn permitir_frente() {}

    pub fn tocar_timbre(_buzon: &Buzon) {}
}

#[cfg(windows)]
mod interno {
    use super::super::win::{ancho, propio};
    use super::{fs, io, Buzon, Papel};
    use std::os::windows::io::{AsRawHandle, OwnedHandle};
    use std::ptr;
    use std::sync::Arc;
    use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
    use windows_sys::Win32::Storage::FileSystem::{
        FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
        FILE_NOTIFY_CHANGE_FILE_NAME,
    };
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, OpenEventW, OpenMutexW, SetEvent, WaitForMultipleObjects,
        WaitForSingleObject, EVENT_MODIFY_STATE, INFINITE, SYNCHRONIZATION_SYNCHRONIZE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};

    /// Lo que hace sonar quien deja un mensaje.
    #[derive(Debug)]
    pub struct Timbre {
        evento: Arc<OwnedHandle>,
        /// Nadie lo espera: alcanza con que exista mientras el programa está abierto.
        _mutex: Option<OwnedHandle>,
    }

    /// Al soltarla, su hilo termina.
    #[derive(Debug)]
    pub struct Escucha {
        parar: Arc<OwnedHandle>,
    }

    impl Drop for Escucha {
        fn drop(&mut self) {
            // SAFETY: es un evento propio y sigue abierto.
            unsafe { SetEvent(self.parar.as_raw_handle()) };
        }
    }

    impl Timbre {
        pub fn nuevo(buzon: &Buzon, papel: Papel) -> io::Result<Timbre> {
            let nombre = ancho(nombre_mutex(papel));
            // SAFETY: el nombre termina en cero; sin atributos, los permisos son los comunes.
            let mutex = unsafe { CreateMutexW(ptr::null(), 0, nombre.as_ptr()) };
            Ok(Timbre {
                evento: Arc::new(evento(false, Some(&nombre_evento(buzon)))?),
                // Falla si lo tiene uno abierto como administrador. No es grave: ya existe.
                _mutex: propio(mutex).ok(),
            })
        }

        pub fn escuchar(&self, buzon: Buzon, avisar: Box<dyn Fn() + Send>) -> Option<Escucha> {
            let parar = Arc::new(evento(true, None).ok()?);
            let (timbre, fin) = (self.evento.clone(), parar.clone());
            let hilo = move || {
                let cambios = Cambios::en(&buzon);
                let mut esperas = vec![fin.as_raw_handle(), timbre.as_raw_handle()];
                esperas.extend(cambios.as_ref().map(|c| c.0));
                loop {
                    if !buzon.vigentes().is_empty() {
                        // Pudo llegar después de que reemplazaran a esta escucha.
                        // SAFETY: es un evento propio y sigue abierto.
                        if unsafe { WaitForSingleObject(fin.as_raw_handle(), 0) } == WAIT_OBJECT_0 {
                            return;
                        }
                        avisar();
                    }
                    // SAFETY: son objetos propios, abiertos hasta que termine este hilo.
                    let r = unsafe {
                        WaitForMultipleObjects(esperas.len() as u32, esperas.as_ptr(), 0, INFINITE)
                    };
                    match r.wrapping_sub(WAIT_OBJECT_0) {
                        1 => {}
                        // Si borraron la carpeta quedaría avisando sin parar.
                        2 if !cambios.as_ref().is_some_and(Cambios::seguir) => esperas.truncate(2),
                        2 => {}
                        _ => return,
                    }
                }
            };
            let nuevo = std::thread::Builder::new().name("buzon".into()).spawn(hilo);
            nuevo.ok().map(|_| Escucha { parar })
        }
    }

    /// Avisa cuando cambia la carpeta del buzón. Cubre lo que el evento no alcanza: un
    /// proceso abierto como administrador no deja que uno común toque su evento, y otra
    /// sesión de la misma persona ni siquiera lo ve.
    struct Cambios(HANDLE);

    impl Cambios {
        fn en(buzon: &Buzon) -> Option<Cambios> {
            let carpeta = ancho(crate::archivos::ruta_extendida(&buzon.carpeta));
            // SAFETY: la ruta termina en cero.
            let h = unsafe {
                FindFirstChangeNotificationW(carpeta.as_ptr(), 0, FILE_NOTIFY_CHANGE_FILE_NAME)
            };
            (h != INVALID_HANDLE_VALUE).then_some(Cambios(h))
        }

        /// `false` si ya no va a avisar más.
        fn seguir(&self) -> bool {
            // SAFETY: lo abrió `en` y se cierra recién al soltarlo.
            unsafe { FindNextChangeNotification(self.0) != 0 }
        }
    }

    impl Drop for Cambios {
        fn drop(&mut self) {
            // SAFETY: lo abrió `en` y nadie más lo cierra.
            unsafe { FindCloseChangeNotification(self.0) };
        }
    }

    fn evento(manual: bool, nombre: Option<&str>) -> io::Result<OwnedHandle> {
        let nombre = nombre.map(ancho);
        let puntero = nombre.as_ref().map_or(ptr::null(), |n| n.as_ptr());
        // SAFETY: el nombre es nulo o termina en cero.
        propio(unsafe { CreateEventW(ptr::null(), manual.into(), 0, puntero) })
    }

    /// Estos nombres también los usa el instalador: no se cambian.
    fn nombre_mutex(papel: Papel) -> &'static str {
        match papel {
            Papel::Ventana => "OrganizadorDeArchivos.Ventana",
            Papel::SegundoPlano => "OrganizadorDeArchivos.SegundoPlano",
        }
    }

    /// Cada buzón tiene su evento: con otra carpeta de datos es otro programa.
    fn nombre_evento(buzon: &Buzon) -> String {
        let ruta = fs::canonicalize(&buzon.carpeta).unwrap_or_else(|_| buzon.carpeta.clone());
        let ruta = ruta.to_string_lossy().to_lowercase();
        format!("OrganizadorDeArchivos.{:016x}", super::super::huella(&ruta))
    }

    /// Si algún proceso de esta sesión tiene ese papel.
    pub fn hay_mutex(papel: Papel) -> bool {
        let nombre = ancho(nombre_mutex(papel));
        // SAFETY: el nombre termina en cero.
        propio(unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, nombre.as_ptr()) }).is_ok()
    }

    /// Windows solo deja pasar al frente a quien se lo permita el programa que la persona
    /// está usando: ahora es este.
    pub fn permitir_frente() {
        // SAFETY: no toca memoria.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    }

    pub fn tocar_timbre(buzon: &Buzon) {
        let nombre = ancho(nombre_evento(buzon));
        // SAFETY: el nombre termina en cero.
        if let Ok(e) = propio(unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, nombre.as_ptr()) }) {
            // SAFETY: es un evento abierto con permiso para esto.
            unsafe { SetEvent(e.as_raw_handle()) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    const ESPERA: Duration = Duration::from_secs(10);

    #[test]
    fn hay_uno_solo_por_papel() {
        let t = tempfile::tempdir().unwrap();
        let datos = t.path().join("todavía no existe");
        assert!(!hay(&datos, Papel::Ventana));
        assert!(!datos.exists(), "preguntar no crea nada");

        let ventana = tomar(&datos, Papel::Ventana).unwrap().expect("libre");
        assert!(hay(&datos, Papel::Ventana));
        assert!(tomar(&datos, Papel::Ventana).unwrap().is_none());

        assert!(!hay(&datos, Papel::SegundoPlano), "es otro papel");
        let fondo = tomar(&datos, Papel::SegundoPlano).unwrap().expect("libre");

        // Otra persona, con otra carpeta de datos, no se entera.
        let otra = t.path().join("otra");
        assert!(tomar(&otra, Papel::Ventana).unwrap().is_some());

        drop(ventana);
        assert!(!hay(&datos, Papel::Ventana));
        assert!(tomar(&datos, Papel::Ventana).unwrap().is_some());
        drop(fondo);
    }

    /// `hay` toma el bloqueo por un instante: no puede hacer que `tomar` se rinda.
    #[test]
    fn preguntar_no_molesta_a_quien_quiere_el_lugar() {
        let t = tempfile::tempdir().unwrap();
        drop(tomar(t.path(), Papel::Ventana).unwrap());
        let fin = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|s| {
            for _ in 0..2 {
                s.spawn(|| {
                    while !fin.load(Ordering::Relaxed) {
                        hay(t.path(), Papel::Ventana);
                        std::thread::sleep(Duration::from_micros(200));
                    }
                });
            }
            let tomados = (0..40)
                .filter(|_| tomar(t.path(), Papel::Ventana).unwrap().is_some())
                .count();
            fin.store(true, Ordering::Relaxed);
            assert_eq!(tomados, 40);
        });
    }

    #[test]
    fn los_mensajes_llegan_enteros_en_orden_y_una_vez() {
        let t = tempfile::tempdir().unwrap();
        let yo = tomar(t.path(), Papel::Ventana).unwrap().unwrap();
        assert!(yo.recibir().is_empty());
        let enviados: Vec<String> = (0..60)
            .map(|i| format!("carpeta {i}\nC:\\Año 2024\\ñ & \"comillas\" 📁"))
            .chain([String::new(), "x".repeat(MAXIMO)])
            .collect();
        for m in &enviados {
            enviar(t.path(), Papel::Ventana, m).unwrap();
        }
        enviar(t.path(), Papel::SegundoPlano, "para el otro").unwrap();
        assert_eq!(yo.recibir(), enviados);
        assert!(yo.recibir().is_empty());

        let e = enviar(t.path(), Papel::Ventana, &"x".repeat(MAXIMO + 1)).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
        assert!(yo.recibir().is_empty());

        let otro = tomar(t.path(), Papel::SegundoPlano).unwrap().unwrap();
        assert_eq!(
            otro.recibir(),
            ["para el otro"],
            "lo lee el que llega después"
        );
    }

    /// Quien abre el programa justo cuando la ventana se está cerrando no puede quedarse sin
    /// ninguna.
    #[test]
    fn se_sabe_si_lo_leyeron() {
        let t = tempfile::tempdir().unwrap();
        let mandar = |espera| enviar_y_esperar(t.path(), Papel::Ventana, "hola", espera).unwrap();
        let yo = tomar(t.path(), Papel::Ventana).unwrap().unwrap();
        std::thread::scope(|s| {
            let r = s.spawn(|| mandar(ESPERA));
            while yo.recibir().is_empty() {}
            assert!(r.join().unwrap());

            // No contesta.
            assert!(!mandar(Duration::from_millis(50)));
            assert!(yo.recibir().is_empty(), "se lo llevó");

            // Se va sin leerlo.
            let antes = Instant::now();
            let r = s.spawn(|| mandar(ESPERA));
            while yo.buzon.vigentes().is_empty() {}
            drop(yo);
            assert!(!r.join().unwrap());
            assert!(antes.elapsed() < ESPERA);
        });
        let yo = tomar(t.path(), Papel::Ventana).unwrap().unwrap();
        assert!(yo.recibir().is_empty());
    }

    #[test]
    fn los_viejos_y_los_ajenos_no_cuentan() {
        let t = tempfile::tempdir().unwrap();
        let yo = tomar(t.path(), Papel::Ventana).unwrap().unwrap();
        let carpeta = &yo.buzon.carpeta;
        let poner = |hace: i64, ext: &str| {
            let micros = ahora().as_micros() as i64 - hace * 1_000_000;
            let ruta = carpeta.join(format!("{micros:020}-{:010}-{hace:010}.{ext}", 1));
            fs::write(&ruta, format!("hace {hace}")).unwrap();
            ruta
        };
        let viejo = poner(6 * 60, "msj");
        let futuro = poner(-3600, "msj");
        let abandonado = poner(3600, "tmp");
        let a_medias = poner(1, "tmp");
        let reciente = poner(4 * 60, "msj");
        let ajeno = carpeta.join("notas.txt");
        fs::write(&ajeno, "no es un mensaje").unwrap();
        let binario = carpeta.join(format!("{:020}-1-1.msj", ahora().as_micros()));
        fs::write(&binario, [0xff, 0xfe, 0x00]).unwrap();

        assert_eq!(yo.recibir(), ["hace 240"]);
        for r in [&viejo, &futuro, &abandonado, &reciente, &binario] {
            assert!(!r.exists(), "{r:?}");
        }
        assert!(a_medias.exists() && ajeno.exists());
    }

    /// Mientras hay mensajes para leer se avisa; después, silencio.
    #[test]
    fn avisa_al_llegar() {
        let t = tempfile::tempdir().unwrap();
        enviar(t.path(), Papel::Ventana, "de antes").unwrap();
        let yo = tomar(t.path(), Papel::Ventana).unwrap().unwrap();
        let (tx, rx) = mpsc::channel();
        yo.al_llegar(move || tx.send(()).unwrap());
        rx.recv_timeout(ESPERA).expect("ya había uno");
        assert_eq!(yo.recibir(), ["de antes"]);

        for i in 0..3 {
            // Puede quedar un aviso de más del mensaje anterior.
            while rx.try_recv().is_ok() {}
            enviar(t.path(), Papel::Ventana, &format!("{i}")).unwrap();
            let mut llegaron = Vec::new();
            while llegaron.is_empty() {
                rx.recv_timeout(ESPERA).expect("tiene que avisar");
                llegaron = yo.recibir();
            }
            assert_eq!(llegaron, [format!("{i}")]);
        }

        // Al soltar la instancia el hilo termina y suelta lo suyo.
        drop(yo);
        let limite = Instant::now() + ESPERA;
        while rx.try_recv() != Err(mpsc::TryRecvError::Disconnected) {
            assert!(Instant::now() < limite, "el hilo sigue vivo");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn otra_escucha_reemplaza_a_la_anterior() {
        let t = tempfile::tempdir().unwrap();
        let yo = tomar(t.path(), Papel::Ventana).unwrap().unwrap();
        let (tx1, rx1) = mpsc::channel::<()>();
        yo.al_llegar(move || tx1.send(()).unwrap());
        let (tx2, rx2) = mpsc::channel();
        yo.al_llegar(move || tx2.send(()).unwrap());
        enviar(t.path(), Papel::Ventana, "hola").unwrap();
        rx2.recv_timeout(ESPERA).expect("la nueva escucha");
        assert_eq!(
            rx1.recv_timeout(ESPERA),
            Err(mpsc::RecvTimeoutError::Disconnected),
            "la vieja ya no"
        );
    }

    /// En Windows no hay que esperar a la próxima mirada: el aviso es inmediato.
    #[cfg(windows)]
    #[test]
    fn el_aviso_es_inmediato() {
        let t = tempfile::tempdir().unwrap();
        let yo = tomar(t.path(), Papel::Ventana).unwrap().unwrap();
        let (tx, rx) = mpsc::channel();
        yo.al_llegar(move || tx.send(Instant::now()).unwrap());
        std::thread::sleep(Duration::from_millis(200));
        let antes = Instant::now();
        enviar(t.path(), Papel::Ventana, "hola").unwrap();
        let demora = rx.recv_timeout(ESPERA).unwrap().duration_since(antes);
        assert!(demora < Duration::from_millis(400), "{demora:?}");
    }

    #[cfg(windows)]
    #[test]
    fn el_instalador_puede_ver_si_esta_abierto() {
        let t = tempfile::tempdir().unwrap();
        let yo = tomar(t.path(), Papel::SegundoPlano).unwrap();
        assert!(interno::hay_mutex(Papel::SegundoPlano));
        drop(yo);
    }

    /// Si se pierde la carpeta del buzón, el próximo mensaje la vuelve a crear y llega igual.
    #[test]
    fn sobrevive_a_que_borren_el_buzon() {
        // Wine no deja borrar una carpeta que alguien está mirando.
        #[cfg(windows)]
        if crate::escritorio::win::es_wine() {
            return;
        }
        let t = tempfile::tempdir().unwrap();
        let yo = tomar(t.path(), Papel::Ventana).unwrap().unwrap();
        let (tx, rx) = mpsc::channel();
        yo.al_llegar(move || tx.send(()).unwrap());
        std::thread::sleep(Duration::from_millis(100));
        fs::remove_dir_all(t.path().join("buzon")).unwrap();
        assert!(yo.recibir().is_empty());
        std::thread::sleep(Duration::from_millis(100));
        enviar(t.path(), Papel::Ventana, "hola").unwrap();
        rx.recv_timeout(ESPERA).expect("tiene que avisar");
        assert_eq!(yo.recibir(), ["hola"]);
    }

    /// Con otro proceso de verdad: se hablan, y si lo matan deja libre el lugar.
    #[test]
    fn otro_proceso_tiene_el_lugar_y_lo_matan() {
        const DATOS: &str = "ORGANIZADOR_PRUEBA_OTRO_PROCESO";
        if let Some(datos) = std::env::var_os(DATOS) {
            // Este es el otro: contesta lo que le digan hasta que lo maten.
            let datos = PathBuf::from(datos);
            let yo = tomar(&datos, Papel::SegundoPlano).unwrap().unwrap();
            let (tx, rx) = mpsc::channel();
            yo.al_llegar(move || tx.send(()).unwrap());
            enviar(&datos, Papel::Ventana, "listo").unwrap();
            while rx.recv_timeout(ESPERA).is_ok() {
                for m in yo.recibir() {
                    enviar(&datos, Papel::Ventana, &format!("eco: {m}")).unwrap();
                }
            }
            return;
        }
        let t = tempfile::tempdir().unwrap();
        let yo = tomar(t.path(), Papel::Ventana).unwrap().unwrap();
        let (tx, rx) = mpsc::channel();
        yo.al_llegar(move || tx.send(()).unwrap());
        let esperar = || {
            let limite = Instant::now() + ESPERA;
            loop {
                let _ = rx.recv_timeout(ESPERA);
                let v = yo.recibir();
                if !v.is_empty() || Instant::now() > limite {
                    return v;
                }
            }
        };
        let mut otro = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "escritorio::instancia::tests::otro_proceso_tiene_el_lugar_y_lo_matan",
            ])
            .env(DATOS, t.path())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        assert_eq!(esperar(), ["listo"]);
        assert!(hay(t.path(), Papel::SegundoPlano));
        assert!(tomar(t.path(), Papel::SegundoPlano).unwrap().is_none());
        enviar(t.path(), Papel::SegundoPlano, "ñandú").unwrap();
        assert_eq!(esperar(), ["eco: ñandú"]);

        otro.kill().unwrap();
        otro.wait().unwrap();
        assert!(!hay(t.path(), Papel::SegundoPlano));
        assert!(tomar(t.path(), Papel::SegundoPlano).unwrap().is_some());
    }
}
