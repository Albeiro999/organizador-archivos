//! El registro de Windows, siempre dentro de la parte de esta persona
//! (`HKEY_CURRENT_USER`): no hace falta ser administrador.

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::ptr;

use windows_sys::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS,
    ERROR_UNSUPPORTED_TYPE, WIN32_ERROR,
};
#[cfg(test)]
use windows_sys::Win32::System::Registry::REG_BINARY;
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER,
    REG_ROUTINE_FLAGS, REG_SZ, REG_VALUE_TYPE, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
};

use super::win::ancho;

/// Un texto guardado en `clave`. Con `valor` vacío, el predeterminado de la clave. `None` si
/// no está.
pub fn leer_texto(clave: &str, valor: &str) -> io::Result<Option<OsString>> {
    Ok(leer(clave, valor, RRF_RT_REG_SZ)?.map(|datos| {
        let letras: Vec<u16> = datos
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .take_while(|&c| c != 0)
            .collect();
        OsString::from_wide(&letras)
    }))
}

/// Datos binarios guardados en `clave`. `None` si no están.
pub fn leer_bytes(clave: &str, valor: &str) -> io::Result<Option<Vec<u8>>> {
    leer(clave, valor, RRF_RT_REG_BINARY)
}

fn leer(clave: &str, valor: &str, tipo: REG_ROUTINE_FLAGS) -> io::Result<Option<Vec<u8>>> {
    let (clave, valor) = (ancho(ubicar(clave)), ancho(valor));
    let mut datos = vec![0u8; 1024];
    loop {
        let mut largo = datos.len() as u32;
        // SAFETY: los nombres terminan en cero y `largo` es lo que entra en `datos`.
        let r = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                clave.as_ptr(),
                valor.as_ptr(),
                tipo,
                ptr::null_mut(),
                datos.as_mut_ptr().cast(),
                &mut largo,
            )
        };
        match r {
            ERROR_SUCCESS => {
                datos.truncate(largo as usize);
                return Ok(Some(datos));
            }
            // Puede crecer entre una lectura y la otra: se vuelve a probar con más lugar.
            ERROR_MORE_DATA => datos = vec![0; (largo as usize).max(datos.len() * 2)],
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND | ERROR_UNSUPPORTED_TYPE => {
                return Ok(None)
            }
            e => return Err(io::Error::from_raw_os_error(e as i32)),
        }
    }
}

/// Guarda un texto. Crea la clave si hace falta.
pub fn escribir_texto(clave: &str, valor: &str, texto: impl AsRef<OsStr>) -> io::Result<()> {
    // El largo tiene que incluir el cero final.
    let datos: Vec<u8> = ancho(texto)
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    escribir(clave, valor, REG_SZ, &datos)
}

/// Guarda datos binarios. El programa no lo necesita, pero las pruebas sí.
#[cfg(test)]
pub fn escribir_bytes(clave: &str, valor: &str, datos: &[u8]) -> io::Result<()> {
    escribir(clave, valor, REG_BINARY, datos)
}

fn escribir(clave: &str, valor: &str, tipo: REG_VALUE_TYPE, datos: &[u8]) -> io::Result<()> {
    let (clave, valor) = (ancho(ubicar(clave)), ancho(valor));
    // SAFETY: los nombres terminan en cero y el largo es el de `datos`.
    listo(unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            clave.as_ptr(),
            valor.as_ptr(),
            tipo,
            datos.as_ptr().cast(),
            datos.len() as u32,
        )
    })
}

/// Quita un valor. Si no estaba, está bien.
pub fn borrar_valor(clave: &str, valor: &str) -> io::Result<()> {
    let (clave, valor) = (ancho(ubicar(clave)), ancho(valor));
    // SAFETY: los dos nombres terminan en cero.
    ausente(unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, clave.as_ptr(), valor.as_ptr()) })
}

/// Quita una clave con todo lo que tiene. Si no estaba, está bien.
pub fn borrar_clave(clave: &str) -> io::Result<()> {
    // Con un nombre vacío se borraría la raíz entera.
    assert!(!clave.is_empty());
    borrar_rama(ubicar(clave))
}

fn borrar_rama(clave: impl AsRef<OsStr>) -> io::Result<()> {
    let clave = ancho(clave);
    // SAFETY: el nombre termina en cero.
    ausente(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, clave.as_ptr()) })
}

fn listo(r: WIN32_ERROR) -> io::Result<()> {
    if r == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(r as i32))
    }
}

fn ausente(r: WIN32_ERROR) -> io::Result<()> {
    match r {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(()),
        r => listo(r),
    }
}

#[cfg(not(test))]
fn ubicar(clave: &str) -> &str {
    clave
}

/// Cada prueba trabaja en su propia clave: la configuración de la persona no se toca.
#[cfg(test)]
fn ubicar(clave: &str) -> String {
    format!(r"{}\{clave}", de_prueba())
}

#[cfg(test)]
fn de_prueba() -> String {
    format!(
        r"Software\OrganizadorDeArchivos-pruebas-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )
}

/// Borra al terminar lo que haya escrito la prueba en el registro.
#[cfg(test)]
pub struct Limpieza;

#[cfg(test)]
impl Drop for Limpieza {
    fn drop(&mut self) {
        let _ = borrar_rama(de_prueba());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarda_lee_y_borra() {
        let _l = Limpieza;
        let clave = r"Software\Prueba\Con espacios";
        assert_eq!(leer_texto(clave, "a").unwrap(), None);
        escribir_texto(clave, "a", "uno").unwrap();
        escribir_texto(clave, "", "ñandú 📁").unwrap();
        assert_eq!(leer_texto(clave, "a").unwrap().unwrap(), "uno");
        assert_eq!(leer_texto(clave, "").unwrap().unwrap(), "ñandú 📁");
        assert_eq!(leer_bytes(clave, "a").unwrap(), None, "no es binario");

        borrar_valor(clave, "a").unwrap();
        borrar_valor(clave, "a").unwrap();
        assert_eq!(leer_texto(clave, "a").unwrap(), None);
        borrar_clave(r"Software\Prueba").unwrap();
        borrar_clave(r"Software\Prueba").unwrap();
        assert_eq!(leer_texto(clave, "").unwrap(), None);
    }

    #[test]
    fn textos_largos_y_vacios() {
        let _l = Limpieza;
        for largo in [0, 1, 511, 512, 513, 5000] {
            let texto = "x".repeat(largo);
            escribir_texto("Software", "v", &texto).unwrap();
            assert_eq!(
                leer_texto("Software", "v").unwrap().unwrap(),
                *texto,
                "{largo}"
            );
        }
    }
}
