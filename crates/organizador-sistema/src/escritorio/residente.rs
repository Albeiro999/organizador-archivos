//! El proceso en segundo plano: ícono junto al reloj, avisos y un bucle que duerme hasta que
//! pasa algo.
//!
//! El ícono vive en otro hilo, así responde aunque el programa esté ocupado ordenando. Lo que
//! le pasa llega por un canal al hilo que llamó a [`correr`], y ese hilo duerme esperándolo:
//! no hay nada que se despierte cada tanto a mirar.

use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::instancia::Instancia;
use super::Identidad;

#[cfg_attr(windows, path = "residente/avisos_windows.rs")]
#[cfg_attr(not(windows), path = "residente/avisos_unix.rs")]
mod avisos;
#[cfg(windows)]
mod bandeja;

/// Un renglón del menú del ícono.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Renglon {
    /// Se puede elegir: llega como [`Evento::Menu`] con `id`.
    Opcion {
        /// Identificador.
        id: String,
        /// Lo que se lee.
        texto: String,
        /// Si se puede elegir.
        activa: bool,
    },
    /// Una línea que separa.
    Linea,
}

/// Un aviso del sistema.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Aviso {
    /// Primera línea.
    pub titulo: String,
    /// El resto.
    pub texto: String,
    /// Acción al tocar el aviso; llega como [`Evento::Aviso`]. Un aviso nuevo con la misma
    /// acción que otro lo reemplaza.
    pub accion: String,
    /// Botones: texto y acción. Windows muestra cinco como mucho.
    pub botones: Vec<(String, String)>,
}

/// Lo que puede pasar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evento {
    /// Pasó el tiempo pedido.
    Tiempo,
    /// Doble clic (o clic) en el ícono.
    Icono,
    /// Se eligió una opción del menú.
    Menu(String),
    /// Se tocó un aviso o uno de sus botones.
    Aviso(String),
    /// Llegó un mensaje de otro proceso del programa.
    Mensaje(String),
    /// La sesión se cierra: hay que terminar ya. Es el último evento.
    Terminar,
}

/// Qué hacer después de un evento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Siguiente {
    /// Dormir como mucho este tiempo.
    Esperar(Duration),
    /// Terminar el proceso.
    Salir,
}

/// Lo que llega al bucle. Fuera de Windows solo hay buzón.
#[cfg_attr(not(windows), allow(dead_code))]
enum Novedad {
    /// Algo para contarle al programa.
    Evento(Evento),
    /// Hay mensajes en el buzón.
    Buzon,
    /// El equipo estuvo suspendido: hay que volver a mirar la hora.
    Reloj,
}

/// Lo que se puede hacer mientras corre.
#[derive(Debug)]
pub struct Residente {
    terminando: Arc<AtomicBool>,
    avisos: avisos::Avisos,
    #[cfg(windows)]
    bandeja: Option<bandeja::Bandeja>,
}

impl Residente {
    /// Texto al pasar el mouse por el ícono.
    pub fn estado(&mut self, texto: &str) {
        #[cfg(windows)]
        if let Some(b) = &self.bandeja {
            b.estado(texto);
        }
        let _ = texto;
    }

    /// Cambia el menú del ícono.
    pub fn menu(&mut self, renglones: &[Renglon]) {
        #[cfg(windows)]
        if let Some(b) = &self.bandeja {
            b.menu(renglones);
        }
        let _ = renglones;
    }

    /// Muestra un aviso. En Linux y macOS, sin botones y sin respuesta al tocarlo.
    ///
    /// Falla con [`io::ErrorKind::PermissionDenied`] si la persona apagó los avisos del
    /// programa.
    pub fn avisar(&mut self, aviso: &Aviso) -> io::Result<()> {
        self.avisos.mostrar(aviso)
    }

    /// Si la sesión se está cerrando. Es para que una tarea larga pueda dejar todo en orden y
    /// volver: [`Evento::Terminar`] recién llega cuando termina la llamada en curso, y Windows
    /// no espera más que unos segundos.
    pub fn terminando(&self) -> bool {
        self.terminando.load(Ordering::Relaxed)
    }
}

/// Si este sistema puede mostrar un ícono junto al reloj.
pub fn disponible() -> bool {
    cfg!(windows)
}

/// Muestra el ícono y llama a `al` con cada evento hasta que devuelva [`Siguiente::Salir`].
/// El primer evento es [`Evento::Tiempo`], apenas arranca.
///
/// `al` se llama siempre desde este hilo y de a un evento por vez. Usa el
/// [`Instancia::al_llegar`] de `instancia`. Donde no hay ícono hace todo lo demás igual.
pub fn correr(
    identidad: &Identidad,
    datos: &Path,
    instancia: &Instancia,
    al: &mut dyn FnMut(&mut Residente, Evento) -> Siguiente,
) -> io::Result<()> {
    // Ni quedarse sin nombre en los avisos ni quedarse sin ícono son motivo para no cuidar
    // las carpetas.
    let _ = identidad.registrar(datos);
    let (salida, entrada) = mpsc::channel();
    let terminando = Arc::new(AtomicBool::new(false));
    let mut residente = Residente {
        avisos: avisos::Avisos::nuevo(identidad, datos, salida.clone()),
        #[cfg(windows)]
        bandeja: bandeja::Bandeja::abrir(identidad, salida.clone(), terminando.clone()).ok(),
        terminando,
    };
    instancia.al_llegar(move || {
        let _ = salida.send(Novedad::Buzon);
    });
    bucle(&mut residente, instancia, &entrada, al);
    // Los avisos que quedan ya no tienen quién les conteste.
    if !residente.terminando() {
        residente.avisos.limpiar();
    }
    Ok(())
}

fn bucle(
    residente: &mut Residente,
    instancia: &Instancia,
    entrada: &Receiver<Novedad>,
    al: &mut dyn FnMut(&mut Residente, Evento) -> Siguiente,
) {
    let mut pendientes = VecDeque::from([Evento::Tiempo]);
    let mut desde = Instant::now();
    let mut espera = Duration::ZERO;
    loop {
        // Con la sesión cerrándose, lo que quedaba por contar ya no importa.
        if residente.terminando() {
            al(residente, Evento::Terminar);
            return;
        }
        let evento = match pendientes.pop_front() {
            Some(evento) => evento,
            None => match entrada.recv_timeout(espera.saturating_sub(desde.elapsed())) {
                Ok(Novedad::Evento(evento)) => evento,
                Ok(Novedad::Buzon) => {
                    pendientes.extend(instancia.recibir().into_iter().map(Evento::Mensaje));
                    continue;
                }
                Ok(Novedad::Reloj) => continue,
                // `Disconnected` no pasa: el residente tiene la otra punta del canal.
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => Evento::Tiempo,
            },
        };
        let ultimo = evento == Evento::Terminar;
        match al(residente, evento) {
            Siguiente::Esperar(_) if ultimo => return,
            Siguiente::Esperar(cuanto) => {
                desde = Instant::now();
                espera = cuanto;
            }
            Siguiente::Salir => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::escritorio::instancia::{self, Papel};

    const YO: Identidad = Identidad {
        id: "Organizador.Pruebas",
        nombre: "Organizador de prueba",
        icono_png: b"",
    };
    const MUCHO: Siguiente = Siguiente::Esperar(Duration::from_secs(600));

    /// Corre con una carpeta de datos propia. `al` recibe también esa carpeta.
    fn probar(mut al: impl FnMut(&mut Residente, Evento, &Path) -> Siguiente) {
        #[cfg(windows)]
        let _l = crate::escritorio::registro::Limpieza;
        let t = tempfile::tempdir().unwrap();
        let yo = instancia::tomar(t.path(), Papel::SegundoPlano)
            .unwrap()
            .unwrap();
        correr(&YO, t.path(), &yo, &mut |r, e| al(r, e, t.path())).unwrap();
    }

    #[test]
    fn arranca_enseguida_y_respeta_los_plazos() {
        let mut veces = Vec::new();
        probar(|r, evento, _| {
            assert_eq!(evento, Evento::Tiempo);
            assert!(!r.terminando());
            // Donde no hay ícono esto no hace nada, pero tampoco falla.
            r.estado("Todo ordenado");
            r.menu(&[
                Renglon::Opcion {
                    id: "abrir".into(),
                    texto: "Abrir & mirar".into(),
                    activa: true,
                },
                Renglon::Linea,
            ]);
            veces.push(Instant::now());
            if veces.len() == 4 {
                Siguiente::Salir
            } else {
                Siguiente::Esperar(Duration::from_millis(80))
            }
        });
        for par in veces.windows(2) {
            let paso = par[1] - par[0];
            assert!(paso >= Duration::from_millis(80), "{paso:?}");
            assert!(paso < Duration::from_secs(5), "{paso:?}");
        }
    }

    #[test]
    fn los_mensajes_lo_despiertan_en_orden() {
        let mut eventos = Vec::new();
        let antes = Instant::now();
        probar(|_, evento, datos| {
            if evento == Evento::Tiempo {
                let datos = datos.to_path_buf();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(100));
                    for m in ["uno", "dos", "salir"] {
                        instancia::enviar(&datos, Papel::SegundoPlano, m).unwrap();
                    }
                });
            }
            let salir = evento == Evento::Mensaje("salir".into());
            eventos.push(evento);
            if salir {
                Siguiente::Salir
            } else {
                MUCHO
            }
        });
        assert_eq!(
            eventos,
            [
                Evento::Tiempo,
                Evento::Mensaje("uno".into()),
                Evento::Mensaje("dos".into()),
                Evento::Mensaje("salir".into()),
            ]
        );
        assert!(antes.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn un_mensaje_de_antes_de_arrancar_tambien_llega() {
        let t = tempfile::tempdir().unwrap();
        instancia::enviar(t.path(), Papel::SegundoPlano, "hola").unwrap();
        let yo = instancia::tomar(t.path(), Papel::SegundoPlano)
            .unwrap()
            .unwrap();
        #[cfg(windows)]
        let _l = crate::escritorio::registro::Limpieza;
        let mut eventos = Vec::new();
        correr(&YO, t.path(), &yo, &mut |_, evento| {
            eventos.push(evento);
            if eventos.len() == 2 {
                Siguiente::Salir
            } else {
                MUCHO
            }
        })
        .unwrap();
        assert_eq!(eventos, [Evento::Tiempo, Evento::Mensaje("hola".into())]);
    }

    /// Lo que hace Windows al cerrar la sesión, y lo que hacen los instaladores.
    #[cfg(windows)]
    mod al_cerrar_la_sesion {
        use super::*;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            PostMessageW, SendMessageW, WM_CLOSE, WM_ENDSESSION, WM_QUERYENDSESSION,
        };

        fn mandar(ventana: isize, mensaje: u32, w: usize) -> isize {
            // SAFETY: estos mensajes no llevan memoria.
            unsafe { SendMessageW(ventana as _, mensaje, w, 0) }
        }

        /// Comprueba que pasen dos cosas: arrancar y terminar. `al` recibe además la ventana.
        /// Siempre pide seguir: igual se tiene que terminar.
        fn arranca_y_termina(mut al: impl FnMut(&Residente, &Evento, isize, &Path)) {
            let mut eventos = Vec::new();
            let mut hay_ventana = false;
            probar(|r, evento, datos| {
                let Some(ventana) = r.bandeja.as_ref().map(|b| b.ventana) else {
                    return Siguiente::Salir;
                };
                hay_ventana = true;
                al(r, &evento, ventana, datos);
                eventos.push(evento);
                MUCHO
            });
            if hay_ventana {
                assert_eq!(eventos, [Evento::Tiempo, Evento::Terminar]);
            } else {
                assert!(crate::escritorio::win::es_wine(), "tiene que haber ventana");
            }
        }

        #[test]
        fn windows_espera_a_que_se_guarde_todo() {
            let guardado = Arc::new(AtomicBool::new(false));
            let mut windows = None;
            arranca_y_termina(|_, evento, ventana, _| {
                if *evento == Evento::Terminar {
                    std::thread::sleep(Duration::from_millis(300));
                    guardado.store(true, Ordering::SeqCst);
                    return;
                }
                let guardado = guardado.clone();
                windows = Some(std::thread::spawn(move || {
                    assert_eq!(mandar(ventana, WM_QUERYENDSESSION, 0), 1);
                    // Al final no se cerró.
                    mandar(ventana, WM_ENDSESSION, 0);
                    assert_eq!(mandar(ventana, WM_QUERYENDSESSION, 0), 1);
                    mandar(ventana, WM_ENDSESSION, 1);
                    assert!(guardado.load(Ordering::SeqCst), "no esperó");
                }));
            });
            if let Some(w) = windows {
                w.join().unwrap();
            }
        }

        #[test]
        fn una_tarea_larga_se_puede_enterar() {
            arranca_y_termina(|r, evento, ventana, datos| {
                if *evento == Evento::Terminar {
                    return;
                }
                instancia::enviar(datos, Papel::SegundoPlano, "ya no interesa").unwrap();
                // Con el programa ocupado, la ventana contesta igual.
                std::thread::spawn(move || mandar(ventana, WM_ENDSESSION, 1));
                let limite = Instant::now() + Duration::from_secs(10);
                while !r.terminando() {
                    assert!(Instant::now() < limite, "no se enteró");
                    std::thread::sleep(Duration::from_millis(5));
                }
            });
        }

        #[test]
        fn otro_programa_puede_pedir_que_termine() {
            arranca_y_termina(|_, evento, ventana, _| {
                if *evento == Evento::Tiempo {
                    // SAFETY: este mensaje no lleva memoria.
                    unsafe { PostMessageW(ventana as _, WM_CLOSE, 0, 0) };
                }
            });
        }
    }
}
