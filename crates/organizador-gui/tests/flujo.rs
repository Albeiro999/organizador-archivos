//! Flujo del modelo sin ventana: agregar -> vista previa -> ordenar -> deshacer.
//!
//! Usa un `ORGANIZADOR_HOME` temporal. Es una sola prueba porque la variable de
//! entorno es global del proceso.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use organizador_gui::config::{Config, PrefTema};
use organizador_gui::modelo::{Fase, Modelo, TipoAviso};

fn esperar(m: &mut Modelo) {
    let limite = Instant::now() + Duration::from_secs(30);
    loop {
        m.tick();
        if m.inactivo() {
            return;
        }
        assert!(Instant::now() < limite, "el modelo no terminó a tiempo");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn crear(dir: &Path, nombres: &[&str]) {
    for n in nombres {
        fs::write(dir.join(n), format!("contenido de {n}")).unwrap();
    }
}

fn nuevo_modelo(config: Config, ruta: &Path) -> Modelo {
    let mut m = Modelo::nuevo(config, Some(ruta.to_path_buf()), Arc::new(|| {}));
    m.espera = Duration::ZERO;
    m
}

#[test]
fn flujo_completo() {
    let base = tempfile::tempdir().unwrap();
    let home = base.path().join("org");
    std::env::set_var("ORGANIZADOR_HOME", &home);
    let ruta_config = home.join("config.json");
    let carpeta = base.path().join("Descargas");
    fs::create_dir_all(&carpeta).unwrap();
    crear(
        &carpeta,
        &["foto.jpg", "informe.pdf", "cancion.mp3", "basura.tmp"],
    );

    let mut m = nuevo_modelo(Config::default(), &ruta_config);
    m.pedir_historial();
    esperar(&mut m);
    assert_eq!(m.historial.as_ref().map(Vec::len), Some(0));
    assert!(m.ultima_deshacible().is_none());

    // Agregar: carpeta válida, repetida y archivo suelto.
    m.agregar_carpeta(carpeta.clone()).unwrap();
    assert!(m.agregar_carpeta(carpeta.clone()).is_err());
    assert!(m.agregar_carpeta(carpeta.join("foto.jpg")).is_err());
    assert_eq!(m.carpetas.len(), 1);

    // Vista previa en vivo, con patrón de exclusión.
    m.excluir = "*.tmp".into();
    m.cambio();
    esperar(&mut m);
    let vista = m.vista.clone().expect("hay vista previa");
    assert_eq!(vista.archivos, 3);
    assert_eq!(m.carpetas[0].archivos, Some(3));
    assert_eq!(m.carpetas[0].error, None);
    assert_eq!(vista.categorias.len(), 3);
    assert!(vista.bytes > 0);
    assert!(m.puede_ordenar());

    // La configuración quedó guardada.
    let guardada = Config::cargar(&ruta_config);
    assert_eq!(guardada.carpetas, vec![carpeta.clone()]);
    assert_eq!(guardada.excluir, "*.tmp");

    // Cambia algo DESPUÉS de la vista previa: ordenar re-planifica (no usa el plan viejo).
    crear(&carpeta, &["nuevo.png"]);
    assert_eq!(m.archivos_a_mover(), 3);
    m.ordenar();
    assert!(matches!(m.fase, Fase::Aplicando { .. }));
    esperar(&mut m);
    assert_eq!(m.fase, Fase::Libre);
    let aviso = m.aviso.clone().expect("hay aviso");
    assert_eq!(aviso.tipo, TipoAviso::Exito, "{aviso:?}");
    assert_eq!(aviso.titulo, "Se movieron 4 archivos.");
    assert_eq!(aviso.deshacer.len(), 1);
    assert!(carpeta.join("Imágenes").join("nuevo.png").is_file());
    assert!(carpeta.join("Imágenes").join("foto.jpg").is_file());
    assert!(carpeta.join("PDF").join("informe.pdf").is_file());
    assert!(
        carpeta.join("basura.tmp").is_file(),
        "lo excluido no se toca"
    );
    // Con todo ordenado, la nueva vista previa queda vacía y el historial se actualizó.
    assert_eq!(m.archivos_a_mover(), 0);
    assert_eq!(m.historial.as_ref().map(Vec::len), Some(1));
    let ultima = m.ultima_deshacible().expect("se puede deshacer");
    assert_eq!(ultima.cantidad, 4);
    assert_eq!(ultima.estado, "Aplicada");

    // Deshacer desde el aviso.
    m.deshacer_ids(aviso.deshacer.clone());
    esperar(&mut m);
    assert_eq!(
        m.aviso.as_ref().unwrap().titulo,
        "Se restauraron 4 archivos."
    );
    assert!(carpeta.join("foto.jpg").is_file());
    assert!(carpeta.join("nuevo.png").is_file());
    assert!(!carpeta.join("Imágenes").exists());
    assert_eq!(m.historial.as_ref().unwrap()[0].estado, "Deshecha");
    assert!(m.ultima_deshacible().is_none());
    assert_eq!(m.archivos_a_mover(), 4, "vuelve a haber cosas para ordenar");

    // "Deshacer último" sin nada vigente: error en el aviso, sin panic.
    m.deshacer_ultimo();
    esperar(&mut m);
    assert_eq!(m.aviso.as_ref().unwrap().tipo, TipoAviso::Error);

    // Cambiar el modo recalcula sola la vista previa.
    m.modo = organizador_core::nucleo::Modo::TipoFecha;
    m.cambio();
    esperar(&mut m);
    let v = m.vista.clone().unwrap();
    assert!(
        v.grupos.iter().all(|g| g.destino.contains('/')),
        "Categoría/Año"
    );

    // Recordar: tema + carpetas; una carpeta que ya no existe se marca, no rompe.
    m.set_tema(PrefTema::Oscuro);
    m.tick();
    let cfg = Config::cargar(&ruta_config);
    assert_eq!(cfg.tema, PrefTema::Oscuro);
    assert_eq!(cfg.modo, "tipo-fecha");
    fs::remove_dir_all(&carpeta).unwrap();
    let mut m2 = nuevo_modelo(cfg, &ruta_config);
    assert_eq!(m2.tema, PrefTema::Oscuro);
    assert_eq!(m2.carpetas.len(), 1);
    assert!(!m2.carpetas[0].existe);
    esperar(&mut m2);
    assert!(m2.carpetas[0].error.is_some());
    assert!(!m2.puede_ordenar());
    m2.ordenar(); // no hace nada, no entra en pánico
    assert_eq!(m2.fase, Fase::Libre);
    m2.quitar_carpeta(0);
    assert!(m2.carpetas.is_empty());
    assert!(m2.vista.is_none());
}
