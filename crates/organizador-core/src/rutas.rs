//! Rutas "puras" (solo texto, sin tocar el disco), con la semántica de
//! `PurePosixPath` y `PureWindowsPath` de Python.
//!
//! Sirven para decidir si una carpeta es peligrosa tanto con rutas POSIX como
//! con rutas de Windows, desde cualquier sistema operativo.

/// Estilo de ruta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstiloRuta {
    /// Rutas con `/` (Linux, macOS).
    Posix,
    /// Rutas de Windows (`C:\...`, `\\servidor\recurso\...`); acepta `/` y `\`.
    Windows,
}

impl EstiloRuta {
    /// Estilo del sistema operativo en el que corre el programa.
    pub fn host() -> Self {
        if cfg!(windows) {
            EstiloRuta::Windows
        } else {
            EstiloRuta::Posix
        }
    }
}

/// Ruta analizada: ancla (unidad + raíz) y componentes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RutaPura {
    estilo: EstiloRuta,
    unidad: String,
    raiz: String,
    componentes: Vec<String>,
}

impl RutaPura {
    /// Analiza `texto` según `estilo`, normalizando separadores y componentes `.`.
    pub fn nueva(texto: &str, estilo: EstiloRuta) -> Self {
        match estilo {
            EstiloRuta::Posix => Self::posix(texto),
            EstiloRuta::Windows => Self::windows(texto),
        }
    }

    fn posix(texto: &str) -> Self {
        let raiz = if texto.starts_with("//") && !texto.starts_with("///") {
            "//"
        } else if texto.starts_with('/') {
            "/"
        } else {
            ""
        };
        RutaPura {
            estilo: EstiloRuta::Posix,
            unidad: String::new(),
            raiz: raiz.to_string(),
            componentes: partir(texto, '/'),
        }
    }

    fn windows(texto: &str) -> Self {
        let p: Vec<char> = texto.replace('/', "\\").chars().collect();
        let (unidad, raiz, resto): (String, String, String);
        let desde = |i: usize| p[i.min(p.len())..].iter().collect::<String>();
        let hasta = |i: usize| p[..i.min(p.len())].iter().collect::<String>();
        if p.first() == Some(&'\\') {
            if p.get(1) == Some(&'\\') {
                // UNC: \\servidor\recurso  o  \\?\UNC\servidor\recurso
                let cabecera: String = p.iter().take(8).collect::<String>().to_uppercase();
                let inicio = if cabecera == "\\\\?\\UNC\\" { 8 } else { 2 };
                let idx = (inicio..p.len()).find(|&i| p[i] == '\\');
                let idx2 = idx.and_then(|i| ((i + 1)..p.len()).find(|&j| p[j] == '\\'));
                match (idx, idx2) {
                    (Some(_), Some(i2)) => {
                        unidad = hasta(i2);
                        raiz = "\\".to_string();
                        resto = desde(i2 + 1);
                    }
                    _ => {
                        unidad = p.iter().collect();
                        raiz = String::new();
                        resto = String::new();
                    }
                }
            } else {
                unidad = String::new();
                raiz = "\\".to_string();
                resto = desde(1);
            }
        } else if p.get(1) == Some(&':') {
            unidad = hasta(2);
            if p.get(2) == Some(&'\\') {
                raiz = "\\".to_string();
                resto = desde(3);
            } else {
                raiz = String::new();
                resto = desde(2);
            }
        } else {
            unidad = String::new();
            raiz = String::new();
            resto = p.iter().collect();
        }
        RutaPura {
            estilo: EstiloRuta::Windows,
            unidad,
            raiz,
            componentes: partir(&resto, '\\'),
        }
    }

    /// `true` si la ruta es el ancla sola (raíz, unidad) o está vacía (`parent == self`).
    pub fn es_raiz(&self) -> bool {
        self.componentes.is_empty()
    }

    /// Partes como `PurePath.parts`: el ancla (si hay) y luego cada componente.
    pub fn partes(&self) -> Vec<String> {
        let mut v = Vec::new();
        let ancla = format!("{}{}", self.unidad, self.raiz);
        if !ancla.is_empty() {
            v.push(ancla);
        }
        v.extend(self.componentes.iter().cloned());
        v
    }

    /// Forma normalizada, como `str(PurePath)`.
    pub fn a_cadena(&self) -> String {
        let sep = match self.estilo {
            EstiloRuta::Posix => "/",
            EstiloRuta::Windows => "\\",
        };
        let s = format!(
            "{}{}{}",
            self.unidad,
            self.raiz,
            self.componentes.join(sep)
        );
        if s.is_empty() {
            ".".to_string()
        } else {
            s
        }
    }
}

fn partir(texto: &str, sep: char) -> Vec<String> {
    texto
        .split(sep)
        .filter(|c| !c.is_empty() && *c != ".")
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posix() {
        let r = RutaPura::nueva("/usr//local/./bin/", EstiloRuta::Posix);
        assert_eq!(r.a_cadena(), "/usr/local/bin");
        assert_eq!(r.partes(), ["/", "usr", "local", "bin"]);
        assert!(RutaPura::nueva("/", EstiloRuta::Posix).es_raiz());
        assert_eq!(RutaPura::nueva("//x", EstiloRuta::Posix).a_cadena(), "//x");
        assert_eq!(RutaPura::nueva("///x", EstiloRuta::Posix).a_cadena(), "/x");
        assert_eq!(RutaPura::nueva("", EstiloRuta::Posix).a_cadena(), ".");
    }

    #[test]
    fn windows() {
        let r = RutaPura::nueva("c:/windows\\System32", EstiloRuta::Windows);
        assert_eq!(r.a_cadena(), "c:\\windows\\System32");
        assert_eq!(r.partes(), ["c:\\", "windows", "System32"]);
        assert!(RutaPura::nueva("C:\\", EstiloRuta::Windows).es_raiz());
        assert!(RutaPura::nueva("c:/", EstiloRuta::Windows).es_raiz());
        assert!(RutaPura::nueva("C:", EstiloRuta::Windows).es_raiz());
        let u = RutaPura::nueva("\\\\srv\\share\\dir", EstiloRuta::Windows);
        assert_eq!(u.partes(), ["\\\\srv\\share\\", "dir"]);
        assert_eq!(
            RutaPura::nueva("\\Windows", EstiloRuta::Windows).partes(),
            ["\\", "Windows"]
        );
    }
}
