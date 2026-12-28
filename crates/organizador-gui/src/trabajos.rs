//! Trabajo en otros hilos. La ventana nunca toca el disco: pide algo y sigue dibujando.

#[cfg(target_family = "wasm")]
use std::cell::RefCell;
use std::io;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::{Builder, JoinHandle};

/// Le avisa a la ventana que hay novedades.
pub type Despertar = Arc<dyn Fn() + Send + Sync>;

#[cfg(target_family = "wasm")]
thread_local! {
    static PENDIENTES: RefCell<Vec<Box<dyn FnOnce()>>> = const { RefCell::new(Vec::new()) };
}

/// En la página del programa no hay otros hilos: lo que se lanzó desde la última vez lo hace
/// quien dibuja, después de mostrar que empezó.
#[cfg(target_family = "wasm")]
pub fn pendientes() -> Vec<Box<dyn FnOnce()>> {
    PENDIENTES.take()
}

/// Lanza trabajos y entrega sus mensajes.
pub struct Trabajos<M> {
    tx: Sender<M>,
    despertar: Despertar,
}

impl<M> Clone for Trabajos<M> {
    fn clone(&self) -> Self {
        Trabajos {
            tx: self.tx.clone(),
            despertar: self.despertar.clone(),
        }
    }
}

impl<M: Send + 'static> Trabajos<M> {
    /// `despertar` se llama desde los otros hilos cada vez que llega un mensaje.
    pub fn nuevos(despertar: Despertar) -> (Self, Receiver<M>) {
        let (tx, rx) = channel();
        (Trabajos { tx, despertar }, rx)
    }

    /// Lo deja para después (ver [`pendientes`]).
    #[cfg(target_family = "wasm")]
    pub fn lanzar(
        &self,
        _nombre: &str,
        _si_falla: impl FnOnce() -> M + Send + 'static,
        f: impl FnOnce(&Trabajos<M>) -> M + Send + 'static,
    ) {
        let yo = self.clone();
        PENDIENTES.with_borrow_mut(|p| p.push(Box::new(move || yo.enviar(f(&yo)))));
        (self.despertar)();
    }

    /// Corre `f` en otro hilo y entrega lo que devuelva. Si se rompe, entrega `si_falla`: la
    /// ventana no puede quedarse esperando para siempre.
    #[cfg(not(target_family = "wasm"))]
    pub fn lanzar(
        &self,
        nombre: &str,
        si_falla: impl FnOnce() -> M + Send + 'static,
        f: impl FnOnce(&Trabajos<M>) -> M + Send + 'static,
    ) {
        let yo = self.clone();
        // Se comparte para poder usarla también si el hilo no arranca.
        let si_falla = Arc::new(std::sync::Mutex::new(Some(si_falla)));
        let respaldo = si_falla.clone();
        let fallo =
            move |s: &Arc<std::sync::Mutex<Option<_>>>| s.lock().ok().and_then(|mut s| s.take());
        let r = Builder::new().name(nombre.to_string()).spawn(move || {
            match catch_unwind(AssertUnwindSafe(|| f(&yo))) {
                Ok(m) => yo.enviar(m),
                Err(_) => {
                    if let Some(s) = fallo(&si_falla) {
                        yo.enviar(s());
                    }
                }
            }
        });
        if r.is_err() {
            if let Some(s) = respaldo.lock().ok().and_then(|mut s| s.take()) {
                self.enviar(s());
            }
        }
    }

    /// Entrega un mensaje.
    pub fn enviar(&self, m: M) {
        // Si la ventana ya se cerró, no hay a quién avisarle.
        if self.tx.send(m).is_ok() {
            (self.despertar)();
        }
    }
}

/// Hace `f` en otro hilo.
#[cfg(not(target_family = "wasm"))]
pub fn aparte(nombre: &str, f: impl FnOnce() + Send + 'static) -> io::Result<()> {
    Builder::new().name(nombre.into()).spawn(f).map(drop)
}

/// En la página del programa no hay otros hilos: se hace acá mismo.
#[cfg(target_family = "wasm")]
pub fn aparte(_nombre: &str, f: impl FnOnce() + Send + 'static) -> io::Result<()> {
    f();
    Ok(())
}

/// Suelta algo que puede ser enorme. Con cien mil archivos, liberar la memoria tarda lo
/// suficiente como para que la ventana dé un salto.
pub fn soltar<T: Send + 'static>(x: T) {
    // Si el hilo no arranca, se suelta acá mismo.
    let _ = Builder::new().name("soltar".into()).spawn(move || drop(x));
}

type Tarea = Box<dyn FnOnce() + Send>;

/// Hace tareas en otro hilo, de a una y en orden.
pub struct Fila {
    tx: Option<Sender<Tarea>>,
    hilo: Option<JoinHandle<()>>,
}

impl Default for Fila {
    fn default() -> Self {
        let (tx, rx) = channel::<Tarea>();
        let hilo = Builder::new()
            .name("fila".into())
            .spawn(move || {
                while let Ok(f) = rx.recv() {
                    // Si una se rompe, las demás igual se hacen.
                    let _ = catch_unwind(AssertUnwindSafe(f));
                }
            })
            .ok();
        Fila { tx: Some(tx), hilo }
    }
}

impl Fila {
    /// Deja una tarea para cuando terminen las anteriores.
    pub fn agregar(&self, f: impl FnOnce() + Send + 'static) {
        if self.hilo.is_none() {
            // Sin otro hilo (en la página no hay), se hace ahora.
            return f();
        }
        if let Some(tx) = &self.tx {
            let _ = tx.send(Box::new(f));
        }
    }
}

impl Drop for Fila {
    /// Espera a que se haga lo pendiente.
    fn drop(&mut self) {
        self.tx = None;
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[test]
    fn entrega_el_resultado_o_el_fallo() {
        let veces = Arc::new(AtomicUsize::new(0));
        let v = veces.clone();
        let (t, rx) = Trabajos::nuevos(Arc::new(move || {
            v.fetch_add(1, Ordering::SeqCst);
        }));
        t.lanzar(
            "bien",
            || 0,
            |t| {
                t.enviar(1);
                2
            },
        );
        let espera = Duration::from_secs(10);
        assert_eq!(rx.recv_timeout(espera), Ok(1));
        assert_eq!(rx.recv_timeout(espera), Ok(2));
        t.lanzar("mal", || 7, |_| panic!("a propósito"));
        assert_eq!(rx.recv_timeout(espera), Ok(7));
        while veces.load(Ordering::SeqCst) < 3 {
            std::thread::yield_now();
        }
        drop(rx);
        t.enviar(9); // sin nadie escuchando no pasa nada
    }

    #[test]
    fn la_fila_respeta_el_orden_y_no_se_corta() {
        let hecho = Arc::new(std::sync::Mutex::new(Vec::new()));
        let f = Fila::default();
        for n in 0..5 {
            let h = hecho.clone();
            f.agregar(move || {
                assert!(n != 2, "a propósito");
                h.lock().unwrap().push(n);
            });
        }
        drop(f);
        assert_eq!(*hecho.lock().unwrap(), [0, 1, 3, 4]);
    }
}
