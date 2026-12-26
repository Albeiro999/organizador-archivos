//! Lo que comparten los módulos que hablan con Windows.

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::path::{Component, Path, PathBuf, Prefix};

use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;

/// Texto terminado en cero, como lo pide Windows.
pub fn ancho(texto: impl AsRef<OsStr>) -> Vec<u16> {
    texto.as_ref().encode_wide().chain([0]).collect()
}

/// La ruta sin el prefijo `\\?\`, que el Explorador no entiende.
pub fn sin_prefijo(ruta: &Path) -> PathBuf {
    let mut partes = ruta.components();
    let Some(Component::Prefix(prefijo)) = partes.next() else {
        return ruta.to_path_buf();
    };
    let mut salida = match prefijo.kind() {
        Prefix::VerbatimDisk(letra) => OsString::from(format!("{}:", char::from(letra))),
        Prefix::VerbatimUNC(servidor, recurso) => {
            let mut s = OsString::from(r"\\");
            s.push(servidor);
            s.push(r"\");
            s.push(recurso);
            s
        }
        _ => return ruta.to_path_buf(),
    };
    salida.push(partes.as_path());
    salida.into()
}

/// `Ok` si el `HRESULT` es de éxito.
pub fn comprobar(hr: i32) -> io::Result<()> {
    if hr >= 0 {
        return Ok(());
    }
    // 0x8007xxxx envuelve un código común de Windows, que `io::Error` sabe clasificar.
    let comun = (hr as u32) >> 16 == 0x8007;
    let codigo = if comun { hr & 0xffff } else { hr };
    Err(io::Error::from_raw_os_error(codigo))
}

/// Se hace cargo de un objeto recién creado. Nulo significa que falló.
pub fn propio(objeto: HANDLE) -> io::Result<OwnedHandle> {
    if objeto.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: no es nulo, lo acaba de crear quien llama y nadie más lo va a cerrar.
    Ok(unsafe { OwnedHandle::from_raw_handle(objeto) })
}

/// COM iniciado en este hilo, como lo necesita lo que habla con el Explorador.
pub struct Com;

impl Com {
    pub fn iniciar() -> Option<Com> {
        let modo = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
        // SAFETY: se inicia y se suelta en el mismo hilo, porque `Com` no sale de la función
        // que lo pide.
        let hr = unsafe { CoInitializeEx(std::ptr::null(), modo as u32) };
        (hr >= 0).then_some(Com)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: corresponde a un CoInitializeEx que salió bien en este mismo hilo.
        unsafe { CoUninitialize() };
    }
}

/// Si es Windows 11 o posterior.
pub fn es_windows_11() -> bool {
    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: `version` tiene puesto su tamaño. Siempre sale bien.
    unsafe { RtlGetVersion(&mut version) };
    version.dwBuildNumber >= 22000
}

/// Si no es Windows de verdad: a Wine le faltan los avisos, y sin pantalla también las
/// ventanas.
#[cfg(test)]
pub fn es_wine() -> bool {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    // SAFETY: los dos nombres terminan en cero, y `ntdll` está siempre cargada.
    unsafe {
        let ntdll = GetModuleHandleW(ancho("ntdll.dll").as_ptr());
        GetProcAddress(ntdll, c"wine_get_version".as_ptr().cast()).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quita_el_prefijo_extendido() {
        let f = |s: &str| sin_prefijo(Path::new(s)).to_string_lossy().into_owned();
        assert_eq!(f(r"\\?\C:\a b\ñ&,.txt"), r"C:\a b\ñ&,.txt");
        assert_eq!(f(r"\\?\C:\"), r"C:\");
        assert_eq!(f(r"\\?\UNC\nas\fotos\a.jpg"), r"\\nas\fotos\a.jpg");
        assert_eq!(f(r"C:\a"), r"C:\a");
        assert_eq!(f(r"\\nas\fotos"), r"\\nas\fotos");
        assert_eq!(f("a"), "a");
    }

    #[test]
    fn traduce_los_errores() {
        assert!(comprobar(0).is_ok());
        assert!(comprobar(1).is_ok(), "S_FALSE no es una falla");
        let e = comprobar(0x8007_0002_u32 as i32).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::NotFound);
        assert!(comprobar(0x8000_4005_u32 as i32).is_err());
    }
}
