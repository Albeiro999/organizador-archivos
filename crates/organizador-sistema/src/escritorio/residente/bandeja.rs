//! El ícono junto al reloj, y lo que Windows solo les cuenta a las ventanas: que se cierra la
//! sesión, que el equipo despertó, que se reinició el Explorador.
//!
//! Todo eso necesita una ventana (acá, una que no se ve) y un hilo que atienda sus mensajes.

use std::cell::{Cell, OnceCell, RefCell};
use std::io;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForWindow, GetSystemMetricsForDpi, SetThreadDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::{Evento, Novedad, Renglon};
use crate::escritorio::win::{ancho, es_windows_11};
use crate::escritorio::Identidad;

/// Hay órdenes esperando en el canal.
const WM_ORDENES: u32 = WM_APP;
/// Hay que cerrar, aunque el menú esté abierto.
const WM_SALIR: u32 = WM_APP + 1;
/// Puede faltar el ícono, o haber cambiado de tamaño.
const WM_REVISAR: u32 = WM_APP + 2;

/// Cuánto se demora el cierre de la sesión para terminar lo que se esté haciendo. A los cinco
/// segundos Windows corta por su cuenta.
const PRORROGA: Duration = Duration::from_millis(4500);

/// Largo máximo del texto del ícono, en letras de Windows y sin contar el cero final.
const MAXIMO_TEXTO: usize = 127;

enum Orden {
    Estado(String),
    Menu(Vec<Renglon>),
}

/// La punta que queda del lado del programa. Al soltarla se va el ícono.
#[derive(Debug)]
pub struct Bandeja {
    pub(super) ventana: isize,
    ordenes: Sender<Orden>,
    /// Mientras exista, el programa todavía no terminó.
    vivo: Option<Sender<()>>,
    hilo: Option<JoinHandle<()>>,
}

impl Bandeja {
    pub fn abrir(
        identidad: &Identidad,
        salida: Sender<Novedad>,
        terminando: Arc<AtomicBool>,
    ) -> io::Result<Bandeja> {
        let identidad = *identidad;
        let (ordenes, recibidas) = mpsc::channel();
        let (vivo, fin) = mpsc::channel();
        let (listo, resultado) = mpsc::channel();
        let hilo = std::thread::Builder::new()
            .name("bandeja".into())
            .spawn(move || {
                let cierre = Cierre {
                    salida: salida.clone(),
                    terminando,
                    fin,
                };
                match Ventana::crear(cierre) {
                    Ok(ventana) => {
                        let _ = listo.send(Ok(ventana.0 as isize));
                        atender(&ventana, identidad, &recibidas, &salida);
                    }
                    Err(e) => {
                        let _ = listo.send(Err(e));
                    }
                }
            })?;
        let ventana = resultado
            .recv()
            .unwrap_or_else(|_| Err(io::Error::other("no se pudo mostrar el ícono")))?;
        Ok(Bandeja {
            ventana,
            ordenes,
            vivo: Some(vivo),
            hilo: Some(hilo),
        })
    }

    pub fn estado(&self, texto: &str) {
        self.mandar(Orden::Estado(texto.to_string()));
    }

    pub fn menu(&self, renglones: &[Renglon]) {
        self.mandar(Orden::Menu(renglones.to_vec()));
    }

    fn mandar(&self, orden: Orden) {
        if self.ordenes.send(orden).is_ok() {
            self.tocar(WM_ORDENES);
        }
    }

    fn tocar(&self, mensaje: u32) -> bool {
        // SAFETY: no pasa memoria. Si la ventana ya no está, falla y nada más.
        unsafe { PostMessageW(self.ventana as HWND, mensaje, 0, 0) != 0 }
    }
}

impl Drop for Bandeja {
    fn drop(&mut self) {
        // Primero esto: si la sesión se está cerrando, el hilo está esperando que terminemos.
        self.vivo = None;
        let avisado = self.tocar(WM_SALIR);
        if let Some(hilo) = self.hilo.take() {
            if avisado {
                let _ = hilo.join();
            }
        }
    }
}

/// Lo que hace falta cuando se cierra la sesión.
struct Cierre {
    salida: Sender<Novedad>,
    terminando: Arc<AtomicBool>,
    /// Se corta cuando el programa terminó.
    fin: Receiver<()>,
}

impl Cierre {
    fn pedir(&self) {
        self.terminando.store(true, Ordering::Relaxed);
        let _ = self.salida.send(Novedad::Evento(Evento::Terminar));
    }
}

/// Lo que `procedimiento` deja anotado para [`atender`]. No puede hacerlo él mismo: mientras
/// el menú está abierto Windows reparte mensajes desde adentro, y cambiar el menú o el ícono
/// en ese momento los rompería.
#[derive(Default)]
struct Notas {
    salir: Cell<bool>,
    /// Puede faltar el ícono, o haber cambiado de tamaño.
    revisar: Cell<bool>,
    cierre: OnceCell<Cierre>,
}

thread_local! {
    static NOTAS: Notas = Notas::default();
    /// El mensaje con el que el Explorador avisa que hay una barra de tareas nueva.
    static BARRA_NUEVA: u32 = {
        let nombre = ancho("TaskbarCreated");
        // SAFETY: el nombre termina en cero.
        unsafe { RegisterWindowMessageW(nombre.as_ptr()) }
    };
}

/// Una ventana que nunca se muestra. Es común y no de las «solo para mensajes», porque a esas
/// Windows no les avisa del cierre de sesión ni de la barra nueva.
struct Ventana(HWND);

impl Ventana {
    fn crear(cierre: Cierre) -> io::Result<Ventana> {
        NOTAS.with(|n| n.cierre.set(cierre).ok());
        BARRA_NUEVA.with(|_| ());
        let clase = ancho("OrganizadorDeArchivos.Residente");
        // SAFETY: llamadas comunes con textos terminados en cero. Registrar la clase otra vez
        // falla y no importa. El contexto de escala es solo de este hilo: hace que el ícono
        // salga nítido.
        let ventana = unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let programa = GetModuleHandleW(ptr::null());
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(procedimiento),
                hInstance: programa,
                lpszClassName: clase.as_ptr(),
                ..std::mem::zeroed()
            });
            CreateWindowExW(
                0,
                clase.as_ptr(),
                clase.as_ptr(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                programa,
                ptr::null(),
            )
        };
        if ventana.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Ventana(ventana))
    }

    /// Pide revisar el ícono dentro de un rato.
    fn despertar_en(&self, cuanto: Duration) {
        // SAFETY: la ventana es de este hilo. Repetir el número cambia el plazo.
        unsafe { SetTimer(self.0, 1, cuanto.as_millis() as u32, None) };
    }

    fn no_despertar(&self) {
        // SAFETY: igual que arriba. Si no había nada pedido, falla y nada más.
        unsafe { KillTimer(self.0, 1) };
    }

    /// Lado del ícono para la escala de la pantalla de la barra de tareas.
    fn lado_del_icono(&self) -> u32 {
        // SAFETY: solo consulta.
        let lado = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(self.0)) };
        u32::try_from(lado).unwrap_or_default().max(16)
    }
}

impl Drop for Ventana {
    fn drop(&mut self) {
        // SAFETY: la creó este mismo hilo.
        unsafe { DestroyWindow(self.0) };
    }
}

unsafe extern "system" fn procedimiento(
    ventana: HWND,
    mensaje: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    // Un pánico acá cerraría el programa: nada de lo que sigue puede tener uno.
    let con_notas = |f: &dyn Fn(&Notas)| {
        let _ = NOTAS.try_with(f);
    };
    match mensaje {
        // Por nosotros, que se cierre. Lo pendiente se termina con el mensaje que sigue.
        WM_QUERYENDSESSION => 1,
        // El proceso puede morir apenas se vuelve de acá.
        WM_ENDSESSION if w != 0 => {
            con_notas(&|n| {
                if let Some(c) = n.cierre.get() {
                    c.pedir();
                    let _ = c.fin.recv_timeout(PRORROGA);
                }
            });
            0
        }
        // Se lo pide otro programa: `taskkill`, o un instalador que necesita cerrarlo.
        WM_CLOSE => {
            con_notas(&|n| n.cierre.get().into_iter().for_each(Cierre::pedir));
            0
        }
        WM_POWERBROADCAST => {
            if w as u32 == PBT_APMRESUMEAUTOMATIC {
                con_notas(&|n| {
                    if let Some(c) = n.cierre.get() {
                        let _ = c.salida.send(Novedad::Reloj);
                    }
                });
            }
            1
        }
        WM_SALIR => {
            con_notas(&|n| n.salir.set(true));
            // SAFETY: cierra el menú de este hilo, si está abierto.
            unsafe { EndMenu() };
            0
        }
        WM_ORDENES => 0,
        WM_TIMER | WM_REVISAR => {
            con_notas(&|n| n.revisar.set(true));
            0
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => revisar_despues(ventana),
        m if m != 0 && BARRA_NUEVA.try_with(|b| *b == m).unwrap_or(false) => {
            revisar_despues(ventana)
        }
        // SAFETY: son los mismos parámetros que mandó Windows.
        _ => unsafe { DefWindowProcW(ventana, mensaje, w, l) },
    }
}

/// Estos avisos llegan sin que [`atender`] se despierte: hay que dejarle un mensaje.
fn revisar_despues(ventana: HWND) -> LRESULT {
    // SAFETY: no pasa memoria.
    unsafe { PostMessageW(ventana, WM_REVISAR, 0, 0) };
    0
}

/// Atiende los mensajes hasta que haya que salir. Entre uno y otro, el hilo duerme.
fn atender(
    ventana: &Ventana,
    identidad: Identidad,
    ordenes: &Receiver<Orden>,
    salida: &Sender<Novedad>,
) {
    let mut icono = Icono::nuevo(ventana, identidad);
    let mut ultimo_clic: Option<Instant> = None;
    // SAFETY: es una estructura de C de números y punteros que Windows rellena.
    let mut mensaje: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: `mensaje` es de este hilo y vale durante las tres llamadas. Cero es salir y
    // menos uno, una falla.
    while unsafe { GetMessageW(&mut mensaje, ptr::null_mut(), 0, 0) } > 0 {
        // SAFETY: igual que arriba.
        unsafe {
            TranslateMessage(&mensaje);
            DispatchMessageW(&mensaje);
        }
        let (salir, revisar) = NOTAS.with(|n| (n.salir.get(), n.revisar.take()));
        if salir {
            return;
        }
        if revisar {
            icono.revisar();
        }
        for orden in ordenes.try_iter() {
            icono.cambiar(orden);
        }
        let contar = |evento| {
            let _ = salida.send(Novedad::Evento(evento));
        };
        while let Ok(evento) = TrayIconEvent::receiver().try_recv() {
            if !es_clic(&evento) {
                continue;
            }
            // Un doble clic son dos clics seguidos: vale por uno.
            // SAFETY: solo consulta.
            let doble = Duration::from_millis(unsafe { GetDoubleClickTime() }.into());
            if ultimo_clic.is_none_or(|t| t.elapsed() > doble) {
                ultimo_clic = Some(Instant::now());
                contar(Evento::Icono);
            }
        }
        while let Ok(evento) = MenuEvent::receiver().try_recv() {
            contar(Evento::Menu(evento.id.0));
        }
    }
}

fn es_clic(evento: &TrayIconEvent) -> bool {
    matches!(
        evento,
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }
    )
}

/// El ícono y lo que se necesita para volver a ponerlo si desaparece.
struct Icono<'a> {
    ventana: &'a Ventana,
    identidad: Identidad,
    texto: String,
    renglones: Vec<Renglon>,
    lado: u32,
    puesto: RefCell<Option<TrayIcon>>,
    intentos: u32,
}

impl<'a> Icono<'a> {
    fn nuevo(ventana: &'a Ventana, identidad: Identidad) -> Icono<'a> {
        let mut icono = Icono {
            ventana,
            identidad,
            texto: texto_del_icono(identidad.nombre, es_windows_11()),
            renglones: Vec::new(),
            lado: 0,
            puesto: RefCell::default(),
            intentos: 0,
        };
        icono.revisar();
        icono
    }

    fn cambiar(&mut self, orden: Orden) {
        match orden {
            Orden::Estado(texto) => {
                let texto = texto_del_icono(&texto, es_windows_11());
                if texto != self.texto {
                    self.texto = texto;
                    self.revisar();
                }
            }
            Orden::Menu(renglones) => {
                if renglones != self.renglones {
                    self.renglones = renglones;
                    if let Some(i) = self.puesto.get_mut() {
                        i.set_menu(Some(Box::new(armar_menu(&self.renglones))));
                    }
                }
            }
        }
    }

    /// Se fija si el ícono está, y si no lo vuelve a poner. Al iniciar la sesión, o justo
    /// cuando se reinicia, el Explorador puede no estar listo: se insiste cada vez más
    /// espaciado, y si no hay caso se espera a que avise.
    fn revisar(&mut self) {
        let lado = self.ventana.lado_del_icono();
        if lado != self.lado || !self.esta() {
            // Primero se va el anterior.
            *self.puesto.get_mut() = None;
            *self.puesto.get_mut() = self.poner(lado).ok();
            self.lado = lado;
        }
        if self.esta() {
            self.intentos = 0;
            self.ventana.no_despertar();
        } else if self.intentos < 8 {
            self.ventana
                .despertar_en(Duration::from_millis(500 << self.intentos));
            self.intentos += 1;
        } else {
            self.intentos = 0;
            self.ventana.no_despertar();
        }
    }

    /// Pone el texto. Falla si Windows no tiene el ícono.
    fn esta(&self) -> bool {
        self.puesto
            .borrow()
            .as_ref()
            .is_some_and(|i| i.set_tooltip(Some(&self.texto)).is_ok())
    }

    fn poner(&self, lado: u32) -> tray_icon::Result<TrayIcon> {
        let mut nuevo = TrayIconBuilder::new()
            .with_tooltip(&self.texto)
            .with_menu(Box::new(armar_menu(&self.renglones)))
            // El clic común abre el programa; el menú es del botón derecho.
            .with_menu_on_left_click(false);
        if let Some(dibujo) = dibujo(&self.identidad, lado) {
            nuevo = nuevo.with_icon(dibujo);
        }
        nuevo.build()
    }
}

/// El ícono del programa al tamaño justo: el del `.exe`, que está dibujado para cada tamaño, o
/// si no hay, el PNG achicado.
fn dibujo(identidad: &Identidad, lado: u32) -> Option<Icon> {
    if let Ok(icono) = Icon::from_resource(1, Some((lado, lado))) {
        return Some(icono);
    }
    let png = identidad.icono_png;
    // Le importa el comienzo, no el largo que se le dice: con menos leería de más.
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") || png.len() < 40 {
        return None;
    }
    // Windows lo pide alineado a 4 bytes.
    let mut datos = vec![0u32; png.len().div_ceil(4)];
    for (i, b) in png.iter().enumerate() {
        datos[i / 4] |= u32::from(*b) << (8 * (i % 4));
    }
    const VERSION: u32 = 0x0003_0000;
    // SAFETY: `datos` tiene al menos `png.len()` bytes, alineados. Desde Windows Vista el
    // contenido de un ícono puede ser un PNG entero.
    let icono = unsafe {
        CreateIconFromResourceEx(
            datos.as_ptr().cast(),
            png.len() as u32,
            1,
            VERSION,
            lado as i32,
            lado as i32,
            LR_DEFAULTCOLOR,
        )
    };
    (!icono.is_null()).then(|| Icon::from_handle(icono as isize))
}

fn armar_menu(renglones: &[Renglon]) -> Menu {
    let menu = Menu::new();
    for renglon in renglones {
        // Solo falla si no hay memoria: se vería un menú con un renglón menos.
        let _ = match renglon {
            Renglon::Linea => menu.append(&PredefinedMenuItem::separator()),
            Renglon::Opcion { id, texto, activa } => {
                // Un `&` suelto subraya la letra que sigue.
                let texto = texto.replace('&', "&&");
                menu.append(&MenuItem::with_id(id, texto, *activa, None))
            }
        };
    }
    menu
}

/// El texto como lo quiere Windows, sin cortar una letra por la mitad. Hasta Windows 10 un `&`
/// suelto no se ve: hacen falta tres.
fn texto_del_icono(texto: &str, windows_11: bool) -> String {
    let texto = texto.replace('&', if windows_11 { "&" } else { "&&&" });
    let mut largo = 0;
    texto
        .chars()
        .take_while(|c| {
            largo += c.len_utf16();
            largo <= MAXIMO_TEXTO
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_texto_entra_en_el_icono() {
        assert_eq!(texto_del_icono("Uno & dos", true), "Uno & dos");
        assert_eq!(texto_del_icono("Uno & dos", false), "Uno &&& dos");
        assert_eq!(texto_del_icono(&"a".repeat(300), true).len(), 127);
        assert_eq!(texto_del_icono(&"&".repeat(300), false).len(), 127);
        let r = texto_del_icono(&"📁".repeat(100), true);
        assert_eq!(r.encode_utf16().count(), 126, "no corta un par a la mitad");
    }
}
