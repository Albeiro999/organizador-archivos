"""Una variante de la ventana que a los 12 segundos pierde la placa de video (una sola vez)."""
def cambiar(p, *pares):
    s = open(p, encoding='utf-8').read()
    for a, b in pares:
        assert s.count(a) == 1, a
        s = s.replace(a, b)
    open(p, 'w', encoding='utf-8', newline='\n').write(s)

cambiar('crates/organizador-gui/Cargo.toml', ("[target.'cfg(windows)'.dependencies]\n", "[target.'cfg(windows)'.dependencies]\nwindows = { version = \"0.62\", features = [\"Win32_Graphics_Direct3D12\"] }\n"))
cambiar('crates/organizador-gui/src/main.rs',
    ('#![forbid(unsafe_code)]\n', ''),
    ('                Ok(Ok(())) => return', '                Ok(Ok(())) => { eprintln!("salió bien"); return'),
    ('ExitCode::SUCCESS,\n                Ok(Err(e)) => {', 'ExitCode::SUCCESS }\n                Ok(Err(e)) => {'),
    ('            match catch_unwind(AssertUnwindSafe(abrir)) {', '            let r = catch_unwind(AssertUnwindSafe(abrir)); eprintln!("volvió: {:?} {:?}", r.is_err(), inicio.elapsed());\n            match r {'),
    ('            Ok(Box::new(App::nueva(', '''            {
                static YA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                if !YA.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    let w = cc.wgpu_render_state.clone().expect("wgpu");
                    std::thread::spawn(move || {
                        use windows::core::Interface;
                        std::thread::sleep(Duration::from_secs(12));
                        let d = unsafe { w.device.as_hal::<eframe::wgpu::hal::api::Dx12>() }.expect("dx12");
                        let d: windows::Win32::Graphics::Direct3D12::ID3D12Device5 = d.raw_device().cast().expect("device5");
                        unsafe { d.RemoveDevice() };
                        eprintln!("placa sacada");
                    });
                }
            }
            Ok(Box::new(App::nueva('''))
