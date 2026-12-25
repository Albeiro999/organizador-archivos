//! Avisos de Windows, con botones.
//!
//! Los clics solo le llegan a este proceso, y mientras viva: por eso al arrancar y al salir se
//! quitan los que hayan quedado en el centro de notificaciones.

use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::sync::mpsc::Sender;

use windows::core::{h, IInspectable, Interface, Ref, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{
    NotificationSetting, ToastActivatedEventArgs, ToastNotification, ToastNotificationManager,
};

use super::{Aviso, Evento, Novedad};
use crate::escritorio::{huella, Identidad};

/// Lo que se le avisa a Windows que se eligió cuando se toca el aviso y no un botón. Los
/// botones van con su número.
const CUERPO: &str = "aviso";

/// Windows no muestra más.
const MAXIMO_BOTONES: usize = 5;

/// Cuántos avisos ya mostrados pueden seguir contestando desde el centro de notificaciones.
const MAXIMO_VIVOS: usize = 20;

#[derive(Debug)]
pub struct Avisos {
    id: HSTRING,
    salida: Sender<Novedad>,
    /// Si se sueltan, tocarlos deja de hacer efecto.
    vivos: VecDeque<ToastNotification>,
}

impl Avisos {
    pub fn nuevo(identidad: &Identidad, _datos: &Path, salida: Sender<Novedad>) -> Avisos {
        let avisos = Avisos {
            id: identidad.id.into(),
            salida,
            vivos: VecDeque::new(),
        };
        avisos.limpiar();
        avisos
    }

    /// Quita los avisos del programa que estén a la vista.
    pub fn limpiar(&self) {
        let _ = ToastNotificationManager::History().and_then(|h| h.ClearWithId(&self.id));
    }

    pub fn mostrar(&mut self, aviso: &Aviso) -> io::Result<()> {
        let notificador = ToastNotificationManager::CreateToastNotifierWithId(&self.id)?;
        // Si no se puede saber, se intenta igual: la primera vez Windows no lo tiene anotado.
        if notificador
            .Setting()
            .is_ok_and(|s| s != NotificationSetting::Enabled)
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "los avisos están apagados en la configuración de Windows",
            ));
        }
        let toast = self.preparar(aviso)?;
        notificador.Show(&toast)?;
        self.vivos.push_back(toast);
        if self.vivos.len() > MAXIMO_VIVOS {
            self.vivos.pop_front();
        }
        Ok(())
    }

    fn preparar(&self, aviso: &Aviso) -> windows::core::Result<ToastNotification> {
        let documento = XmlDocument::new()?;
        documento.LoadXml(&HSTRING::from(xml(aviso)))?;
        let toast = ToastNotification::CreateToastNotification(&documento)?;
        // Con la misma etiqueta Windows reemplaza al anterior.
        toast.SetTag(&HSTRING::from(format!("{:016x}", huella(&aviso.accion))))?;
        toast.SetGroup(h!("avisos"))?;
        // Después de reiniciar ya no contesta nadie. Windows 10 lo sabe hacer desde 2019.
        let _ = toast.SetExpiresOnReboot(true);

        let (salida, aviso) = (self.salida.clone(), aviso.clone());
        toast.Activated(&TypedEventHandler::new(
            move |_, datos: Ref<IInspectable>| {
                let elegido = datos.ok()?.cast::<ToastActivatedEventArgs>()?.Arguments()?;
                if let Some(accion) = accion_de(&aviso, &elegido.to_string_lossy()) {
                    let _ = salida.send(Novedad::Evento(Evento::Aviso(accion)));
                }
                Ok(())
            },
        ))?;
        Ok(toast)
    }
}

fn accion_de(aviso: &Aviso, elegido: &str) -> Option<String> {
    let accion = if elegido == CUERPO {
        &aviso.accion
    } else {
        &aviso.botones.get(elegido.parse::<usize>().ok()?)?.1
    };
    (!accion.is_empty()).then(|| accion.clone())
}

fn xml(aviso: &Aviso) -> String {
    let botones: String = aviso
        .botones
        .iter()
        .take(MAXIMO_BOTONES)
        .enumerate()
        .map(|(i, (texto, _))| {
            format!(
                r#"<action content="{}" arguments="{i}"/>"#,
                escapar(texto, 40)
            )
        })
        .collect();
    // Sin sonido: son cosas que pueden esperar.
    format!(
        r#"<toast launch="{CUERPO}"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual><audio silent="true"/><actions>{botones}</actions></toast>"#,
        escapar(&aviso.titulo, 100),
        escapar(&aviso.texto, 300),
    )
}

/// Texto que se puede meter en un XML, cortado si es larguísimo: Windows rechaza los avisos de
/// más de 5 KB.
fn escapar(texto: &str, maximo: usize) -> String {
    let mut s = String::new();
    for (i, c) in texto.chars().enumerate() {
        if i == maximo {
            s.push('…');
            break;
        }
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            '\n' => s.push_str("&#10;"),
            // Un XML no los admite de ninguna forma.
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => s.push(' '),
            c => s.push(c),
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aviso() -> Aviso {
        Aviso {
            titulo: "Se guardaron 12 \"archivos\" & <más>".into(),
            texto: "En Descargas\nde C:\\Año\u{1}\u{ffff} 📁".into(),
            accion: "ver:C:\\Año & \"cosas\"".into(),
            botones: vec![
                ("Deshacer".into(), "deshacer:1".into()),
                ("Sin acción".into(), String::new()),
            ],
        }
    }

    #[test]
    fn el_xml_es_valido_con_cualquier_texto() {
        if crate::escritorio::win::es_wine() {
            return;
        }
        let documento = XmlDocument::new().unwrap();
        documento.LoadXml(&HSTRING::from(xml(&aviso()))).unwrap();
        let textos = documento.GetElementsByTagName(h!("text")).unwrap();
        assert_eq!(textos.Length().unwrap(), 2);
        assert_eq!(
            textos.Item(0).unwrap().InnerText().unwrap().to_string(),
            aviso().titulo
        );
        assert_eq!(
            textos.Item(1).unwrap().InnerText().unwrap().to_string(),
            "En Descargas\nde C:\\Año   📁"
        );
        let botones = documento.GetElementsByTagName(h!("action")).unwrap();
        assert_eq!(botones.Length().unwrap(), 2);
    }

    #[test]
    fn entra_en_lo_que_admite_windows() {
        let largo = Aviso {
            titulo: "&".repeat(5000),
            texto: "\"".repeat(5000),
            accion: "x".repeat(50_000),
            botones: vec![("\"".repeat(500), "x".repeat(50_000)); 20],
        };
        assert!(xml(&largo).len() < 5 * 1024, "{}", xml(&largo).len());
        assert_eq!(xml(&largo).matches("<action ").count(), MAXIMO_BOTONES);
    }

    #[test]
    fn cada_cosa_que_se_toca_da_su_accion() {
        let a = aviso();
        assert_eq!(accion_de(&a, CUERPO), Some(a.accion.clone()));
        assert_eq!(accion_de(&a, "0").as_deref(), Some("deshacer:1"));
        assert_eq!(accion_de(&a, "1"), None, "no tiene acción");
        assert_eq!(accion_de(&a, "2"), None);
        assert_eq!(accion_de(&a, ""), None);
    }
}
