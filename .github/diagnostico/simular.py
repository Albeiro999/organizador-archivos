# El modo automático todavía no está en esta rama: uno de mentira que cuida una carpeta y
# avisa que hay muchos archivos, y al decirle que sí avisa que quedan sueltos.
p = 'crates/organizador-core/src/automatico.rs'
s = open(p, encoding='utf-8').read()
def cambiar(a, b):
    global s
    assert s.count(a) == 1, a
    s = s.replace(a, b)
cambiar('''        Configuracion::default()
    }

    /// Guarda''', '''        let Some(ruta) = std::env::var_os("DIAG_CARPETA") else { return Configuracion::default() };
        Configuracion {
            carpetas: vec![Vigilada {
                ruta: ruta.into(),
                activa: true,
                cuidado: Cuidado::Ordenar,
                espera: Espera::UnDia,
                cada: Cada::Semana,
            }],
            pausado_hasta: None,
        }
    }

    /// Guarda''')
cambiar('pub struct Vigilante {}', 'pub struct Vigilante { visto: bool, permitido: bool }')
cambiar('''        _config: &Configuracion,
        _ahora: SystemTime,
        _como: &dyn Fn(&Path) -> (Modo, Opciones),
    ) -> Vec<Novedad> {
        Vec::new()''', '''        config: &Configuracion,
        _ahora: SystemTime,
        _como: &dyn Fn(&Path) -> (Modo, Opciones),
    ) -> Vec<Novedad> {
        let carpeta = config.carpetas[0].ruta.clone();
        if std::mem::take(&mut self.permitido) {
            return vec![Novedad::Sueltos { carpeta, cantidad: 7 }];
        }
        if !std::mem::replace(&mut self.visto, true) {
            return vec![Novedad::Demasiados { carpeta, cantidad: 40 }];
        }
        Vec::new()''')
cambiar('pub fn permitir(&mut self, _carpeta: &Path) {}', 'pub fn permitir(&mut self, _carpeta: &Path) { self.permitido = true; }')
open(p, 'w', encoding='utf-8', newline='\n').write(s)
