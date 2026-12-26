//! Avisos en Linux y macOS, con el programa que ya trae cada uno.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

use super::{Aviso, Novedad};
use crate::escritorio::Identidad;

#[derive(Debug)]
pub struct Avisos {
    nombre: &'static str,
    icono: PathBuf,
}

impl Avisos {
    pub fn nuevo(identidad: &Identidad, datos: &Path, _salida: Sender<Novedad>) -> Avisos {
        Avisos {
            nombre: identidad.nombre,
            icono: datos.join("icono.png"),
        }
    }

    pub fn limpiar(&self) {}

    pub fn mostrar(&mut self, aviso: &Aviso) -> io::Result<()> {
        let mut orden = self.orden(aviso);
        let mut proceso = orden
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                if e.kind() == io::ErrorKind::NotFound {
                    io::Error::new(
                        io::ErrorKind::Unsupported,
                        "no hay con qué mostrar avisos en este equipo",
                    )
                } else {
                    e
                }
            })?;
        // Alguien tiene que esperarlo para que el sistema lo dé por terminado.
        std::thread::Builder::new()
            .name("aviso".into())
            .spawn(move || proceso.wait())?;
        Ok(())
    }

    #[cfg(not(target_os = "macos"))]
    fn orden(&self, aviso: &Aviso) -> Command {
        // El texto admite un poco de HTML, así que hay que escaparlo; el título no.
        let texto = aviso
            .texto
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let mut c = Command::new("notify-send");
        c.arg("--app-name").arg(self.nombre);
        c.arg("--icon").arg(&self.icono);
        c.arg("--").arg(&aviso.titulo).arg(texto);
        c
    }

    #[cfg(target_os = "macos")]
    fn orden(&self, aviso: &Aviso) -> Command {
        let _ = &self.icono;
        let mut c = Command::new("osascript");
        // Los textos van como argumentos, no dentro del guion: así no hay nada que escapar.
        c.args(["-e", "on run argv"]);
        c.args([
            "-e",
            "display notification (item 3 of argv) with title (item 1 of argv) \
             subtitle (item 2 of argv)",
        ]);
        c.args(["-e", "end run", "--", self.nombre]);
        c.arg(&aviso.titulo).arg(&aviso.texto);
        c
    }
}

#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn la_orden_no_confunde_textos_con_opciones() {
        let avisos = Avisos {
            nombre: "Organizador",
            icono: "/datos/icono.png".into(),
        };
        let orden = avisos.orden(&Aviso {
            titulo: "--help".into(),
            texto: "Fotos & <b>videos</b>".into(),
            ..Aviso::default()
        });
        let args: Vec<_> = orden.get_args().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(
            args,
            [
                "--app-name",
                "Organizador",
                "--icon",
                "/datos/icono.png",
                "--",
                "--help",
                "Fotos &amp; &lt;b&gt;videos&lt;/b&gt;"
            ]
        );
    }
}
