//! La Papelera de Windows.

use std::io;
use std::path::Path;

/// Si hay una Papelera que el programa sepa usar.
pub fn disponible() -> bool {
    cfg!(windows)
}

/// Manda un archivo a la Papelera. Donde no hay (un pendrive, la red, o si la persona la
/// desactivó) falla con [`io::ErrorKind::Unsupported`] y lo deja en su lugar. Si es más grande
/// que la Papelera, Windows pregunta si lo borra: con un «No», también queda en su lugar; con
/// un «Sí», lo borra y esto devuelve `false`.
pub fn mandar(ruta: &Path) -> io::Result<bool> {
    interno::mandar(ruta)
}

#[cfg(windows)]
mod interno {
    use std::cell::Cell;
    use std::io;
    use std::path::Path;
    use std::rc::Rc;

    use windows::core::{implement, Ref, Result, HRESULT, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, E_ABORT};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    use windows::Win32::UI::Shell::{
        FileOperation, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl,
        IShellItem, SHCreateItemFromParsingName, COPYENGINE_E_ACCESS_DENIED_SRC,
        COPYENGINE_E_CANCELLED, COPYENGINE_E_SHARING_VIOLATION_SRC, COPYENGINE_E_USER_CANCELLED,
        FILEOPERATION_FLAGS, FOFX_ADDUNDORECORD, FOFX_RECYCLEONDELETE, FOF_NO_CONNECTED_ELEMENTS,
        FOF_NO_UI, FOF_WANTNUKEWARNING, TSF_DELETE_RECYCLE_IF_POSSIBLE,
    };

    use super::super::win::{comprobar, sin_prefijo, Com};

    /// Sin ventanas, salvo una. Un archivo que no entra en la Papelera, sin
    /// `FOF_WANTNUKEWARNING`, Windows lo borra para siempre y dice que salió bien. Y sin
    /// `FOF_NO_CONNECTED_ELEMENTS`, con `nota.htm` se lleva también la carpeta `nota_archivos`.
    const OPCIONES: FILEOPERATION_FLAGS = FILEOPERATION_FLAGS(
        FOF_NO_UI.0
            | FOF_WANTNUKEWARNING.0
            | FOF_NO_CONNECTED_ELEMENTS.0
            | FOFX_ADDUNDORECORD.0
            | FOFX_RECYCLEONDELETE.0,
    );

    /// La persona contestó que no.
    const DIJO_QUE_NO: [i32; 2] = [COPYENGINE_E_USER_CANCELLED.0, COPYENGINE_E_CANCELLED.0];

    /// Lo que se fue sabiendo mientras Windows trabajaba.
    #[derive(Default)]
    struct Novedades {
        /// Lo iba a borrar para siempre.
        sin_papelera: Cell<bool>,
        /// Cómo le fue con el archivo.
        resultado: Cell<Option<HRESULT>>,
        /// Quedó en la Papelera.
        guardado: Cell<bool>,
    }

    pub fn mandar(ruta: &Path) -> io::Result<bool> {
        let _com = Com::iniciar();
        let ruta = sin_prefijo(&std::path::absolute(ruta)?);
        // Sin el prefijo, Windows le saca a un nombre el punto o el espacio del final: se iría
        // otro archivo.
        if std::path::absolute(&ruta)? != ruta {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let novedades = Rc::new(Novedades::default());
        let hecho = pedir(&ruta, &novedades);
        // Para lo más común, el Explorador tiene códigos propios.
        let resultado = match novedades.resultado.get().unwrap_or_default() {
            COPYENGINE_E_SHARING_VIOLATION_SRC => ERROR_SHARING_VIOLATION.to_hresult().0,
            COPYENGINE_E_ACCESS_DENIED_SRC => ERROR_ACCESS_DENIED.to_hresult().0,
            r => r.0,
        };
        if novedades.sin_papelera.get() || DIJO_QUE_NO.contains(&resultado) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "no entra en la Papelera, o ahí no hay",
            ));
        }
        comprobar(resultado)?;
        hecho.map_err(|e| comprobar(e.code().0).err().unwrap_or_else(|| e.into()))?;
        // Dice que terminó bien aunque no haya hecho nada: por ejemplo, si algo lo frenó.
        if ruta.symlink_metadata().is_ok() {
            return Err(io::Error::other("Windows no lo movió"));
        }
        Ok(novedades.guardado.get())
    }

    fn pedir(ruta: &Path, novedades: &Rc<Novedades>) -> Result<()> {
        let nombre = HSTRING::from(ruta.as_os_str());
        let freno: IFileOperationProgressSink = Freno(novedades.clone()).into();
        // SAFETY: son llamadas a COM, ya iniciado en este hilo, con objetos que viven hasta el
        // final de la función.
        unsafe {
            let o: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            o.SetOperationFlags(OPCIONES)?;
            let que: IShellItem = SHCreateItemFromParsingName(&nombre, None)?;
            o.DeleteItem(&que, &freno)?;
            o.PerformOperations()
        }
    }

    /// Windows avisa antes de cada archivo si va a la Papelera o si lo va a borrar: en ese
    /// caso, se le dice que no.
    #[implement(IFileOperationProgressSink)]
    struct Freno(Rc<Novedades>);

    #[allow(non_snake_case)]
    impl IFileOperationProgressSink_Impl for Freno_Impl {
        fn PreDeleteItem(&self, dwflags: u32, _: Ref<IShellItem>) -> Result<()> {
            if dwflags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
                self.0.sin_papelera.set(true);
                return Err(E_ABORT.into());
            }
            Ok(())
        }
        fn PostDeleteItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            hrdelete: HRESULT,
            en_la_papelera: Ref<IShellItem>,
        ) -> Result<()> {
            self.0.resultado.set(Some(hrdelete));
            self.0.guardado.set(en_la_papelera.is_some());
            Ok(())
        }

        // Lo demás no hace falta.
        fn StartOperations(&self) -> Result<()> {
            Ok(())
        }
        fn FinishOperations(&self, _: HRESULT) -> Result<()> {
            Ok(())
        }
        fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
            Ok(())
        }
        fn PostRenameItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: &PCWSTR,
            _: HRESULT,
            _: Ref<IShellItem>,
        ) -> Result<()> {
            Ok(())
        }
        fn PreMoveItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: Ref<IShellItem>,
            _: &PCWSTR,
        ) -> Result<()> {
            Ok(())
        }
        fn PostMoveItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: Ref<IShellItem>,
            _: &PCWSTR,
            _: HRESULT,
            _: Ref<IShellItem>,
        ) -> Result<()> {
            Ok(())
        }
        fn PreCopyItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: Ref<IShellItem>,
            _: &PCWSTR,
        ) -> Result<()> {
            Ok(())
        }
        fn PostCopyItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: Ref<IShellItem>,
            _: &PCWSTR,
            _: HRESULT,
            _: Ref<IShellItem>,
        ) -> Result<()> {
            Ok(())
        }
        fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
            Ok(())
        }
        fn PostNewItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: &PCWSTR,
            _: &PCWSTR,
            _: u32,
            _: HRESULT,
            _: Ref<IShellItem>,
        ) -> Result<()> {
            Ok(())
        }
        fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
            Ok(())
        }
        fn ResetTimer(&self) -> Result<()> {
            Ok(())
        }
        fn PauseTimer(&self) -> Result<()> {
            Ok(())
        }
        fn ResumeTimer(&self) -> Result<()> {
            Ok(())
        }
    }
}

#[cfg(not(windows))]
mod interno {
    use std::io;
    use std::path::Path;

    pub fn mandar(_: &Path) -> io::Result<bool> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::archivos::en_uso;
    use crate::escritorio::win::es_wine;
    use std::fs;
    use std::path::PathBuf;

    /// Todo lo que hay en la Papelera de esta persona, en el disco de `ruta`: el contenido de
    /// cada archivo.
    fn en_la_papelera(ruta: &Path) -> Vec<Vec<u8>> {
        let disco = ruta.ancestors().last().unwrap();
        let mut v = Vec::new();
        for persona in fs::read_dir(disco.join("$Recycle.Bin"))
            .into_iter()
            .flatten()
        {
            // Las de otras personas no se pueden abrir.
            for e in fs::read_dir(persona.unwrap().path()).into_iter().flatten() {
                v.extend(fs::read(e.unwrap().path()));
            }
        }
        v
    }

    #[test]
    fn va_a_la_papelera_y_no_se_borra() {
        if es_wine() {
            return; // no la tiene
        }
        let t = tempfile::tempdir().unwrap();
        let ruta = t.path().join("a, b & ñandú (1).txt");
        let contenido = format!("prueba de la Papelera {}", t.path().display());
        fs::write(&ruta, &contenido).unwrap();
        assert!(mandar(&ruta).unwrap());
        assert!(!ruta.exists());
        assert!(en_la_papelera(&ruta)
            .iter()
            .any(|c| c == contenido.as_bytes()));
    }

    /// La red no tiene Papelera: ahí Windows borraría el archivo para siempre.
    #[test]
    fn donde_no_hay_papelera_lo_deja() {
        let t = tempfile::tempdir().unwrap();
        let local = t.path().join("en la red.txt");
        fs::write(&local, "única").unwrap();
        let ruta = local.to_str().unwrap().replacen(":", "$", 1);
        let ruta = Path::new(r"\\localhost").join(ruta);
        if es_wine() || !ruta.exists() {
            eprintln!("sin probar: no hay red");
            return;
        }
        let e = mandar(&ruta).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::Unsupported, "{e}");
        assert_eq!(fs::read(&local).unwrap(), "única".as_bytes());
    }

    /// Para el Explorador, una página guardada y su carpeta son una sola cosa.
    #[test]
    fn va_solo_lo_que_se_pidio() {
        if es_wine() {
            return;
        }
        let t = tempfile::tempdir().unwrap();
        for carpeta in ["nota_archivos", "nota_files"] {
            let (pagina, foto) = (
                t.path().join("nota.htm"),
                t.path().join(carpeta).join("a.jpg"),
            );
            fs::create_dir(t.path().join(carpeta)).unwrap();
            fs::write(&pagina, "<html></html>").unwrap();
            fs::write(&foto, "la única").unwrap();
            assert!(mandar(&pagina).unwrap());
            assert!(!pagina.exists());
            assert_eq!(fs::read(&foto).unwrap(), "la única".as_bytes());
        }
    }

    #[test]
    fn no_confunde_un_nombre_con_otro() {
        let t = tempfile::tempdir().unwrap();
        let sin = t.path().join("informe");
        fs::write(&sin, "sin punto").unwrap();
        for final_ in [".", " "] {
            let con = PathBuf::from(format!(r"\\?\{}{final_}", sin.display()));
            fs::write(&con, "con punto").unwrap();
            assert!(mandar(&con).is_err());
            assert_eq!(fs::read(&con).unwrap(), b"con punto");
            fs::remove_file(&con).unwrap();
        }
        assert_eq!(fs::read(&sin).unwrap(), b"sin punto");
    }

    #[test]
    fn si_no_puede_lo_deja_y_lo_dice() {
        if es_wine() {
            return;
        }
        let t = tempfile::tempdir().unwrap();
        let e = mandar(&t.path().join("no está.txt")).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::NotFound, "{e}");

        let ruta = t.path().join("en uso.txt");
        fs::write(&ruta, "abierto").unwrap();
        use std::os::windows::fs::OpenOptionsExt;
        let abierto = fs::OpenOptions::new()
            .read(true)
            .share_mode(1) // los demás solo lo pueden leer
            .open(&ruta)
            .unwrap();
        let e = mandar(&ruta).unwrap_err();
        assert!(en_uso(&e), "{e}");
        assert_eq!(fs::read(&ruta).unwrap(), b"abierto");
        drop(abierto);
        mandar(&ruta).unwrap();
    }
}
