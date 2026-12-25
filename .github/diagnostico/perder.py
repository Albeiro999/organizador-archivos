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
    ('            let app = App::nueva(', '''            {
                static YA: AtomicBool = AtomicBool::new(false);
                if !YA.swap(true, Ordering::Relaxed) {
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
            let app = App::nueva('''))
cambiar('crates/organizador-gui/src/app.rs',
    ('    if let Some(w) = &cc.wgpu_render_state {\n        let (perdida', '    if let Some(w) = cc.wgpu_render_state.as_ref().filter(|_| std::env::var_os("DIAG_SIN_ARREGLO").is_none()) {\n        let (perdida'))
