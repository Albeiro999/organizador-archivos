//! La única consulta que el programa hace por internet: si hay una versión nueva.

use std::io;
use std::sync::mpsc;
use std::time::Duration;

/// Cómo se presenta ante el servidor. No dice qué programa es ni en qué equipo está.
const AGENTE: &str = "Mozilla/5.0 (compatible)";

/// Lee `https://{servidor}{ruta}` con la configuración de red del sistema (proxy incluido).
/// No manda ningún dato aparte del pedido. Falla si la respuesta no es 200 o pasa de `maximo`
/// bytes.
///
/// Espera a lo sumo `espera` en total, así que no hay que llamarla desde el hilo de la
/// ventana.
pub fn leer(servidor: &str, ruta: &str, maximo: usize, espera: Duration) -> io::Result<String> {
    if !es_direccion(servidor, ruta) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "la dirección no es válida",
        ));
    }
    let (servidor, ruta) = (servidor.to_string(), ruta.to_string());
    let (listo, resultado) = mpsc::channel();
    // En otro hilo porque el sistema solo limita cada paso por separado: buscar el servidor,
    // conectarse, cada lectura. El que se pasa termina solo un rato después.
    std::thread::Builder::new()
        .name("red".into())
        .spawn(move || {
            let _ = listo.send(interno::leer(&servidor, &ruta, maximo, espera));
        })?;
    let datos = match resultado.recv_timeout(espera) {
        Ok(r) => r?,
        Err(mpsc::RecvTimeoutError::Timeout) => return Err(tarde()),
        Err(mpsc::RecvTimeoutError::Disconnected) => return Err(sin_conexion()),
    };
    String::from_utf8(datos).map_err(|_| raro("la respuesta no es texto"))
}

fn es_direccion(servidor: &str, ruta: &str) -> bool {
    let de_nombre = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
    servidor.starts_with(|c: char| c.is_ascii_alphanumeric())
        && servidor.chars().all(de_nombre)
        && ruta.starts_with('/')
        && ruta.chars().all(|c| c.is_ascii_graphic())
}

fn tarde() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "internet está tardando demasiado")
}

fn sin_conexion() -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, "no hay conexión a internet")
}

fn no_confiable() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "no se pudo comprobar que el sitio sea el verdadero",
    )
}

fn raro(que: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, que)
}

fn respuesta(codigo: u32) -> io::Result<()> {
    if codigo == 200 {
        Ok(())
    } else {
        Err(raro(&format!("el sitio respondió con el código {codigo}")))
    }
}

/// WinHTTP: usa el proxy y los certificados de Windows.
#[cfg(windows)]
mod interno {
    use super::super::win::ancho;
    use super::{io, no_confiable, raro, respuesta, sin_conexion, tarde, Duration, AGENTE};
    use std::ffi::c_void;
    use std::ptr;
    use std::time::Instant;
    use windows_sys::Win32::Networking::WinHttp::*;

    pub fn leer(
        servidor: &str,
        ruta: &str,
        maximo: usize,
        espera: Duration,
    ) -> io::Result<Vec<u8>> {
        let (agente, servidor, ruta) = (ancho(AGENTE), ancho(servidor), ancho(ruta));
        let ms = i32::try_from(espera.as_millis()).unwrap_or(i32::MAX).max(1);

        // SAFETY: el texto termina en cero.
        let sesion = Manija::nueva(unsafe {
            WinHttpOpen(
                agente.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                ptr::null(),
                ptr::null(),
                0,
            )
        })?;
        // SAFETY: la sesión está abierta.
        comprobar(unsafe { WinHttpSetTimeouts(sesion.0, ms, ms, ms, ms) })?;
        // Windows 10 no conoce TLS 1.3, y las versiones viejas no hacen falta.
        sesion
            .opcion(
                WINHTTP_OPTION_SECURE_PROTOCOLS,
                WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
            )
            .or_else(|_| {
                sesion.opcion(
                    WINHTTP_OPTION_SECURE_PROTOCOLS,
                    WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2,
                )
            })?;

        // SAFETY: la sesión está abierta y el nombre termina en cero.
        let conexion = Manija::nueva(unsafe {
            WinHttpConnect(sesion.0, servidor.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0)
        })?;
        let metodo = ancho("GET");
        // SAFETY: la conexión está abierta y los textos terminan en cero.
        let pedido = Manija::nueva(unsafe {
            WinHttpOpenRequest(
                conexion.0,
                metodo.as_ptr(),
                ruta.as_ptr(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                WINHTTP_FLAG_SECURE,
            )
        })?;
        pedido.opcion(WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_COOKIES)?;

        // SAFETY: el pedido está abierto y va sin encabezados ni contenido.
        comprobar(unsafe { WinHttpSendRequest(pedido.0, ptr::null(), 0, ptr::null(), 0, 0, 0) })?;
        // SAFETY: el pedido ya se mandó.
        comprobar(unsafe { WinHttpReceiveResponse(pedido.0, ptr::null_mut()) })?;
        respuesta(pedido.codigo()?)?;

        let limite = Instant::now() + espera;
        let mut datos = Vec::new();
        // Con menos de 8 KB por vez una lectura puede fallar.
        let mut tramo = [0u8; 16 * 1024];
        loop {
            let mut leidos = 0;
            // SAFETY: escribe a lo sumo `tramo.len()` bytes en `tramo`.
            comprobar(unsafe {
                WinHttpReadData(
                    pedido.0,
                    tramo.as_mut_ptr().cast(),
                    tramo.len() as u32,
                    &mut leidos,
                )
            })?;
            if leidos == 0 {
                return Ok(datos);
            }
            datos.extend_from_slice(&tramo[..leidos as usize]);
            if datos.len() > maximo {
                return Err(raro("la respuesta es demasiado larga"));
            }
            // Nadie espera ya: que un servidor que contesta de a poco no retenga este hilo.
            if Instant::now() > limite {
                return Err(tarde());
            }
        }
    }

    /// Algo abierto de WinHTTP. Se cierra solo, en orden contrario al que se abrió.
    struct Manija(*mut c_void);

    impl Manija {
        fn nueva(h: *mut c_void) -> io::Result<Manija> {
            if h.is_null() {
                Err(error())
            } else {
                Ok(Manija(h))
            }
        }

        fn opcion(&self, cual: u32, valor: u32) -> io::Result<()> {
            // SAFETY: está abierta, y las opciones que se usan son números de 4 bytes.
            comprobar(unsafe { WinHttpSetOption(self.0, cual, ptr::from_ref(&valor).cast(), 4) })
        }

        fn codigo(&self) -> io::Result<u32> {
            let (mut codigo, mut largo) = (0u32, 4u32);
            // SAFETY: con esta opción el código se escribe como un número de 4 bytes.
            comprobar(unsafe {
                WinHttpQueryHeaders(
                    self.0,
                    WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                    ptr::null(),
                    ptr::from_mut(&mut codigo).cast(),
                    &mut largo,
                    ptr::null_mut(),
                )
            })?;
            Ok(codigo)
        }
    }

    impl Drop for Manija {
        fn drop(&mut self) {
            // SAFETY: está abierta, y en este hilo no hay ninguna llamada en curso con ella.
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    fn comprobar(ok: i32) -> io::Result<()> {
        if ok == 0 {
            Err(error())
        } else {
            Ok(())
        }
    }

    /// Los códigos de WinHTTP no los conoce `io::Error`.
    fn error() -> io::Error {
        let e = io::Error::last_os_error();
        match e.raw_os_error().unwrap_or_default() as u32 {
            ERROR_WINHTTP_TIMEOUT => tarde(),
            ERROR_WINHTTP_NAME_NOT_RESOLVED
            | ERROR_WINHTTP_CANNOT_CONNECT
            | ERROR_WINHTTP_CONNECTION_ERROR => sin_conexion(),
            ERROR_WINHTTP_SECURE_FAILURE | ERROR_WINHTTP_CLIENT_AUTH_CERT_NEEDED => no_confiable(),
            codigo @ 12000..=12199 => io::Error::other(format!("error de red {codigo}")),
            _ => e,
        }
    }
}

/// El `curl` que ya trae el sistema.
#[cfg(not(windows))]
mod interno {
    use super::{io, no_confiable, raro, respuesta, sin_conexion, tarde, Duration, AGENTE};
    use std::ffi::OsStr;
    use std::io::Read;
    use std::process::{Command, Stdio};

    pub fn leer(
        servidor: &str,
        ruta: &str,
        maximo: usize,
        espera: Duration,
    ) -> io::Result<Vec<u8>> {
        leer_con("curl".as_ref(), &[], servidor, ruta, maximo, espera)
    }

    pub fn leer_con(
        programa: &OsStr,
        antes: &[&OsStr],
        servidor: &str,
        ruta: &str,
        maximo: usize,
        espera: Duration,
    ) -> io::Result<Vec<u8>> {
        let mut proceso = Command::new(programa)
            .args(antes)
            // Primero de todo: sin la configuración de la persona, que podría agregar datos
            // al pedido o dejar de comprobar certificados.
            .arg("--disable")
            .args(["--silent", "--globoff", "--location", "--max-redirs", "5"])
            .args(["--proto", "=https", "--proto-redir", "=https", "--tlsv1.2"])
            .args(["--user-agent", AGENTE])
            .args(["--max-time", &format!("{:.3}", espera.as_secs_f64())])
            // Al final de lo leído, el código de la respuesta.
            .args(["--write-out", "\n%{http_code}"])
            .args(["--url", &format!("https://{servidor}{ruta}")])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                if e.kind() == io::ErrorKind::NotFound {
                    io::Error::new(io::ErrorKind::Unsupported, "falta el programa «curl»")
                } else {
                    e
                }
            })?;
        let mut datos = Vec::new();
        let tope = maximo as u64 + "\n200".len() as u64;
        let leido = match proceso.stdout.take() {
            Some(s) => s.take(tope + 1).read_to_end(&mut datos),
            None => Ok(0),
        };
        if leido.is_err() || datos.len() as u64 > tope {
            let _ = proceso.kill();
            let _ = proceso.wait();
            leido?;
            return Err(raro("la respuesta es demasiado larga"));
        }
        match proceso.wait()?.code() {
            Some(0) => {}
            Some(28) => return Err(tarde()),
            Some(35 | 51 | 58 | 60 | 77 | 83 | 90 | 91) => return Err(no_confiable()),
            _ => return Err(sin_conexion()),
        }
        let corte = datos.iter().rposition(|&b| b == b'\n').unwrap_or_default();
        let codigo = datos.split_off(corte);
        respuesta(
            std::str::from_utf8(&codigo)
                .ok()
                .and_then(|c| c.trim().parse().ok())
                .unwrap_or_default(),
        )?;
        Ok(datos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_pide_direcciones_raras() {
        for (servidor, ruta) in [
            ("", "/"),
            ("-opcion.com", "/"),
            ("ejemplo.com/otra", "/"),
            ("usuario@ejemplo.com", "/"),
            ("ejemplo.com:80", "/"),
            ("ejemplo.com", ""),
            ("ejemplo.com", "sin-barra"),
            ("ejemplo.com", "/con espacio"),
            ("ejemplo.com", "/a\r\nX-Otro: 1"),
        ] {
            let e = leer(servidor, ruta, 10, Duration::from_secs(1)).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::InvalidInput, "{servidor}{ruta}");
        }
    }

    /// Un `curl` falso, para probar lo que hace el programa con cada respuesta.
    #[cfg(unix)]
    mod con_curl_falso {
        use super::super::interno::leer_con;
        use super::*;
        use std::path::Path;

        fn pedir(t: &Path, guion: &str, maximo: usize) -> io::Result<Vec<u8>> {
            let ruta = t.join("curl.sh");
            std::fs::write(&ruta, guion).unwrap();
            leer_con(
                "sh".as_ref(),
                &[ruta.as_os_str()],
                "ejemplo.com",
                "/v?a=[1]",
                maximo,
                Duration::from_millis(1500),
            )
        }

        #[test]
        fn respuestas() {
            let t = tempfile::tempdir().unwrap();
            let p = |guion, maximo| pedir(t.path(), guion, maximo);
            assert_eq!(
                p("printf 'hola\\nchau\\n\\n200'", 10).unwrap(),
                b"hola\nchau\n"
            );
            assert_eq!(p("printf '\\n200'", 0).unwrap(), b"");
            assert_eq!(p("printf '0123456789\\n200'", 10).unwrap(), b"0123456789");
            let error = |guion, maximo| p(guion, maximo).unwrap_err().kind();
            assert_eq!(
                error("printf '0123456789\\n200'", 9),
                io::ErrorKind::InvalidData
            );
            // Una respuesta que no termina nunca no puede llenar la memoria.
            assert_eq!(error("exec yes", 100), io::ErrorKind::InvalidData);
            assert_eq!(error("printf 'no\\n404'", 10), io::ErrorKind::InvalidData);
            assert_eq!(error("printf '\\n204'", 10), io::ErrorKind::InvalidData);
            assert_eq!(error("exit 6", 10), io::ErrorKind::NotConnected);
            assert_eq!(error("exit 28", 10), io::ErrorKind::TimedOut);
            assert_eq!(error("exit 60", 10), io::ErrorKind::PermissionDenied);
        }

        #[test]
        fn el_pedido_no_dice_nada_de_mas() {
            let t = tempfile::tempdir().unwrap();
            let salida = pedir(
                t.path(),
                "for a in \"$@\"; do echo \"$a\"; done; printf '\\n200'",
                10_000,
            )
            .unwrap();
            let salida = String::from_utf8(salida).unwrap();
            let args: Vec<&str> = salida.lines().collect();
            assert_eq!(args[0], "--disable", "tiene que ir primero");
            assert!(args.contains(&"https://ejemplo.com/v?a=[1]"));
            assert!(args.contains(&"1.500"));
            let agente = args.iter().position(|a| *a == "--user-agent").unwrap();
            assert_eq!(args[agente + 1], AGENTE);
            for no in [
                "--insecure",
                "-k",
                "--header",
                "-H",
                "--cookie",
                "--referer",
            ] {
                assert!(!args.contains(&no), "{no}");
            }
        }
    }

    /// Necesitan internet: `cargo test -- --ignored de_verdad`.
    mod de_verdad {
        use super::*;

        const ESPERA: Duration = Duration::from_secs(20);

        #[test]
        #[ignore = "necesita internet"]
        fn lee_una_pagina() {
            let texto = leer("example.com", "/", 100_000, ESPERA).unwrap();
            assert!(texto.contains("Example Domain"), "{texto}");
            let e = leer("example.com", "/", 10, ESPERA).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::InvalidData, "{e}");
            let e = leer("example.com", "/no-existe", 100_000, ESPERA).unwrap_err();
            assert!(e.to_string().contains("404"), "{e}");
        }

        #[test]
        #[ignore = "necesita internet"]
        fn falla_bien() {
            let e = leer("no-existe.invalid", "/", 100, ESPERA).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::NotConnected, "{e}");
            for malo in ["expired.badssl.com", "self-signed.badssl.com"] {
                let e = leer(malo, "/", 100_000, ESPERA).unwrap_err();
                assert_eq!(e.kind(), io::ErrorKind::PermissionDenied, "{malo}: {e}");
            }
        }

        #[test]
        #[ignore = "necesita internet"]
        fn respeta_el_tiempo_total() {
            let antes = std::time::Instant::now();
            let espera = Duration::from_millis(1);
            let e = leer("example.com", "/", 100_000, espera).unwrap_err();
            assert_eq!(e.kind(), io::ErrorKind::TimedOut, "{e}");
            assert!(antes.elapsed() < Duration::from_secs(1));
        }
    }
}
