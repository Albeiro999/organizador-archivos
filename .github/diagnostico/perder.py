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

p = 'crates/organizador-gui/src/main.rs'
s = open(p, encoding='utf-8').read()
s = s.replace('fn main() -> ExitCode {\n', 'fn main() -> ExitCode {\n    vigilar::poner();\n', 1)
assert 'vigilar::poner' in s
s += '''
mod vigilar {
    use std::ffi::c_void;
    #[repr(C)]
    struct Registro { codigo: u32, marcas: u32, otro: *mut c_void, lugar: *mut c_void, cuantos: u32, info: [usize; 15] }
    #[repr(C)]
    struct Punteros { registro: *mut Registro, contexto: *mut c_void }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AddVectoredExceptionHandler(primero: u32, f: unsafe extern "system" fn(*mut Punteros) -> i32) -> *mut c_void;
        fn GetModuleHandleExW(marcas: u32, lugar: *const c_void, m: *mut *mut c_void) -> i32;
        fn GetModuleFileNameW(m: *mut c_void, donde: *mut u16, n: u32) -> u32;
        fn RtlCaptureStackBackTrace(saltar: u32, n: u32, v: *mut *mut c_void, h: *mut u32) -> u16;
    }
    fn modulo(l: *mut c_void) -> String {
        let mut m = std::ptr::null_mut(); let mut b = [0u16; 300];
        let n = unsafe { GetModuleHandleExW(6, l, &mut m); GetModuleFileNameW(m, b.as_mut_ptr(), 300) };
        let t = String::from_utf16_lossy(&b[..n as usize]);
        format!("{}+{:x}", t.rsplit(std::path::MAIN_SEPARATOR).next().unwrap_or(""), (l as usize).wrapping_sub(m as usize))
    }
    unsafe extern "system" fn ver(p: *mut Punteros) -> i32 {
        let r = unsafe { &*(*p).registro };
        if r.codigo == 0xC0000005 {
            eprintln!("FALLA en {} hilo {:?} info {:x?}", modulo(r.lugar), std::thread::current().name(), &r.info[..2]);
            let mut v = [std::ptr::null_mut(); 60];
            let n = unsafe { RtlCaptureStackBackTrace(0, 60, v.as_mut_ptr(), std::ptr::null_mut()) };
            for l in &v[..n as usize] { eprintln!("   FALLA {}", modulo(*l)); }
        }
        0
    }
    pub fn poner() { unsafe { AddVectoredExceptionHandler(1, ver); } }
}
'''
open(p, 'w', encoding='utf-8', newline='\n').write(s)
