//! Mini emulación de `argparse` (Python 3.13) con lo justo para reproducir, byte a
//! byte, los textos de uso y de error del comando original.
//!
//! Sigue el mismo algoritmo: clasifica cada argumento como opción (`O`) o
//! posicional (`A`), consume posicionales y opciones en el mismo orden, acepta
//! abreviaturas de opciones largas (`--apl`), `--opcion=valor`, `--` y
//! un posicional `?` o `*`, y soporta grupos mutuamente excluyentes.

use std::collections::{HashMap, HashSet};

use organizador_core::nucleo::repr_str;

/// Cuántos valores toma un argumento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nargs {
    /// Ninguno (banderas, ayuda, versión).
    Cero,
    /// Exactamente uno.
    Uno,
    /// Cero o uno (`?`).
    Opcional,
    /// Cualquier cantidad (`*`).
    Cualquiera,
}

/// Qué hace una opción al encontrarla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accion {
    /// Guarda el valor (el último gana).
    Guardar,
    /// Agrega el valor a una lista (`action="append"`).
    Anexar,
    /// Bandera booleana (`store_true`).
    Bandera,
    /// Muestra la ayuda y termina.
    Ayuda,
    /// Muestra la versión y termina.
    Version,
}

/// Una opción (`-h`, `--por`, ...).
#[derive(Debug, Clone)]
pub struct Opcion {
    /// Nombres, en orden (`["-h", "--help"]`).
    pub nombres: &'static [&'static str],
    /// Acción.
    pub accion: Accion,
    /// Clave con la que se guarda en el resultado.
    pub dest: &'static str,
    /// Valores permitidos (vacío = cualquiera).
    pub validas: &'static [&'static str],
}

impl Opcion {
    fn nargs(&self) -> Nargs {
        match self.accion {
            Accion::Guardar | Accion::Anexar => Nargs::Uno,
            _ => Nargs::Cero,
        }
    }
}

/// El argumento posicional (como mucho uno).
#[derive(Debug, Clone)]
pub struct Posicional {
    /// Clave del resultado.
    pub dest: &'static str,
    /// Nombre mostrado en los errores.
    pub metavar: &'static str,
    /// `Opcional` o `Cualquiera`.
    pub nargs: Nargs,
}

/// Identifica un argumento dentro de un grupo excluyente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Id {
    /// Opción por índice.
    Opt(usize),
    /// El posicional.
    Pos,
}

/// Definición de un analizador.
#[derive(Debug, Clone)]
pub struct Parser {
    /// Nombre del programa (`ordenar deshacer`).
    pub prog: &'static str,
    /// Línea(s) de uso, con salto final.
    pub uso: &'static str,
    /// Ayuda completa, con salto final.
    pub ayuda: &'static str,
    /// Texto de `--version`.
    pub version: String,
    /// Opciones.
    pub opciones: Vec<Opcion>,
    /// Posicional.
    pub posicional: Option<Posicional>,
    /// Grupos mutuamente excluyentes.
    pub excluyentes: Vec<Vec<Id>>,
}

/// Argumentos reconocidos.
#[derive(Debug, Default, Clone)]
pub struct Parseado {
    /// Banderas presentes.
    pub banderas: HashSet<&'static str>,
    /// Valores de las opciones con valor.
    pub valores: HashMap<&'static str, Vec<String>>,
    /// Valores del posicional.
    pub posicionales: Vec<String>,
}

/// Salida anticipada (ayuda, versión o error de uso).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Salida {
    /// Código de salida.
    pub codigo: i32,
    /// Texto para stdout.
    pub stdout: String,
    /// Texto para stderr.
    pub stderr: String,
}

const TRADUCCIONES: [(&str, &str); 10] = [
    (
        "the following arguments are required:",
        "faltan argumentos obligatorios:",
    ),
    ("unrecognized arguments:", "argumentos no reconocidos:"),
    ("expected one argument", "se esperaba un valor"),
    ("invalid choice:", "valor inválido:"),
    ("choose from", "opciones válidas:"),
    ("not allowed with argument", "no se puede usar junto con"),
    ("ambiguous option:", "opción ambigua:"),
    (" could match ", " puede ser "),
    ("ignored explicit argument", "no lleva ningún valor, y dice"),
    ("argument ", "argumento "),
];

/// Una interpretación posible de un argumento que parece opción.
#[derive(Debug, Clone)]
struct Tupla {
    opcion: Option<usize>,
    texto: String,
    explicito: Option<String>,
    /// El argumento explícito venía separado con `=`.
    sep: bool,
}

#[derive(PartialEq, Clone, Copy)]
enum Marca {
    A,
    O,
    Guion,
}

enum Interno {
    Salida(Salida),
}

impl Parser {
    fn error(&self, mensaje: &str) -> Interno {
        let mut m = mensaje.to_string();
        for (en, es) in TRADUCCIONES {
            m = m.replace(en, es);
        }
        Interno::Salida(Salida {
            codigo: 1,
            stdout: String::new(),
            stderr: format!("{}{}: error: {}\n", self.uso, self.prog, m),
        })
    }

    fn nombre(&self, id: Id) -> String {
        match id {
            Id::Opt(i) => self.opciones[i].nombres.join("/"),
            Id::Pos => self
                .posicional
                .as_ref()
                .map(|p| p.metavar.to_string())
                .unwrap_or_default(),
        }
    }

    fn error_arg(&self, id: Id, mensaje: &str) -> Interno {
        self.error(&format!("argument {}: {}", self.nombre(id), mensaje))
    }

    fn mapa_opciones(&self) -> Vec<(&'static str, usize)> {
        let mut v = Vec::new();
        for (i, o) in self.opciones.iter().enumerate() {
            for n in o.nombres {
                v.push((*n, i));
            }
        }
        v
    }

    /// `_parse_optional`: `None` = posicional.
    fn clasificar(&self, arg: &str) -> Option<Vec<Tupla>> {
        let mapa = self.mapa_opciones();
        let buscar = |s: &str| mapa.iter().find(|(n, _)| *n == s).map(|(_, i)| *i);
        if arg.is_empty() || !arg.starts_with('-') {
            return None;
        }
        if let Some(i) = buscar(arg) {
            return Some(vec![Tupla {
                opcion: Some(i),
                texto: arg.to_string(),
                explicito: None,
                sep: false,
            }]);
        }
        if arg.chars().count() == 1 {
            return None;
        }
        if let Some((antes, despues)) = arg.split_once('=') {
            if let Some(i) = buscar(antes) {
                return Some(vec![Tupla {
                    opcion: Some(i),
                    texto: antes.to_string(),
                    explicito: Some(despues.to_string()),
                    sep: true,
                }]);
            }
        }
        let tuplas = self.tuplas_de_prefijo(arg, &mapa);
        if !tuplas.is_empty() {
            return Some(tuplas);
        }
        // ¿Parece un número negativo?
        let t = &arg[1..];
        let es_numero = (!t.is_empty() && t.chars().all(|c| c.is_ascii_digit()))
            || t.split_once('.').is_some_and(|(a, b)| {
                a.chars().all(|c| c.is_ascii_digit())
                    && !b.is_empty()
                    && b.chars().all(|c| c.is_ascii_digit())
            });
        if es_numero {
            return None;
        }
        if arg.contains(' ') {
            return None;
        }
        Some(vec![Tupla {
            opcion: None,
            texto: arg.to_string(),
            explicito: None,
            sep: false,
        }])
    }

    /// `_get_option_tuples`.
    fn tuplas_de_prefijo(&self, arg: &str, mapa: &[(&'static str, usize)]) -> Vec<Tupla> {
        let mut r = Vec::new();
        let c: Vec<char> = arg.chars().collect();
        if c.len() >= 2 && c[0] == '-' && c[1] == '-' {
            let (prefijo, sep) = match arg.split_once('=') {
                Some((a, _)) => (a, true),
                None => (arg, false),
            };
            let explicito = arg.split_once('=').map(|(_, b)| b.to_string());
            for (n, i) in mapa {
                if n.starts_with(prefijo) {
                    r.push(Tupla {
                        opcion: Some(*i),
                        texto: n.to_string(),
                        explicito: if sep { explicito.clone() } else { None },
                        sep,
                    });
                }
            }
        } else if c.len() >= 2 && c[0] == '-' {
            let corto: String = c[..2].iter().collect();
            let resto: String = c[2..].iter().collect();
            for (n, i) in mapa {
                if *n == corto {
                    r.push(Tupla {
                        opcion: Some(*i),
                        texto: n.to_string(),
                        explicito: Some(resto.clone()),
                        sep: false,
                    });
                } else if n.starts_with(arg) {
                    r.push(Tupla {
                        opcion: Some(*i),
                        texto: n.to_string(),
                        explicito: None,
                        sep: false,
                    });
                }
            }
        }
        r
    }

    /// Analiza `args` (sin el nombre del programa).
    pub fn analizar(&self, args: &[String]) -> Result<Parseado, Salida> {
        match self.analizar_interno(args) {
            Ok(p) => Ok(p),
            Err(Interno::Salida(s)) => Err(s),
        }
    }

    fn analizar_interno(&self, args: &[String]) -> Result<Parseado, Interno> {
        // 1) Patrón de argumentos.
        let mut patron: Vec<Marca> = Vec::new();
        let mut opts: HashMap<usize, Vec<Tupla>> = HashMap::new();
        let mut i = 0;
        while i < args.len() {
            if args[i] == "--" {
                patron.push(Marca::Guion);
                for _ in (i + 1)..args.len() {
                    patron.push(Marca::A);
                }
                break;
            }
            match self.clasificar(&args[i]) {
                None => patron.push(Marca::A),
                Some(t) => {
                    opts.insert(i, t);
                    patron.push(Marca::O);
                }
            }
            i += 1;
        }

        let mut res = Parseado::default();
        let mut extras: Vec<String> = Vec::new();
        let mut vistas_no_default: Vec<Id> = Vec::new();
        let mut posicional_pendiente = self.posicional.is_some();

        let max_opt = opts.keys().copied().max();

        // take_action
        let tomar = |res: &mut Parseado,
                     vistas: &mut Vec<Id>,
                     id: Id,
                     valores: Vec<String>,
                     texto_opcion: &str|
         -> Result<(), Interno> {
            // _get_values (+ _check_value)
            let no_default = match id {
                Id::Opt(_) => true,
                Id::Pos => {
                    !valores.is_empty()
                        || self
                            .posicional
                            .as_ref()
                            .is_some_and(|p| p.nargs == Nargs::Cualquiera)
                }
            };
            if let Id::Opt(k) = id {
                let o = &self.opciones[k];
                if !o.validas.is_empty() {
                    for v in &valores {
                        if !o.validas.contains(&v.as_str()) {
                            let lista = o
                                .validas
                                .iter()
                                .map(|x| repr_str(x))
                                .collect::<Vec<_>>()
                                .join(", ");
                            return Err(self.error_arg(
                                id,
                                &format!("invalid choice: {} (choose from {})", repr_str(v), lista),
                            ));
                        }
                    }
                }
            }
            if no_default {
                vistas.push(id);
                for grupo in &self.excluyentes {
                    if grupo.contains(&id) {
                        for otro in grupo {
                            if *otro != id && vistas.contains(otro) {
                                return Err(self.error_arg(
                                    id,
                                    &format!("not allowed with argument {}", self.nombre(*otro)),
                                ));
                            }
                        }
                    }
                }
            }
            match id {
                Id::Opt(k) => {
                    let o = &self.opciones[k];
                    match o.accion {
                        Accion::Ayuda => {
                            return Err(Interno::Salida(Salida {
                                codigo: 0,
                                stdout: self.ayuda.to_string(),
                                stderr: String::new(),
                            }))
                        }
                        Accion::Version => {
                            return Err(Interno::Salida(Salida {
                                codigo: 0,
                                stdout: format!("{}\n", self.version),
                                stderr: String::new(),
                            }))
                        }
                        Accion::Bandera => {
                            res.banderas.insert(o.dest);
                        }
                        Accion::Guardar => {
                            res.valores.insert(o.dest, valores);
                        }
                        Accion::Anexar => {
                            res.valores.entry(o.dest).or_default().extend(valores);
                        }
                    }
                }
                Id::Pos => res.posicionales = valores,
            }
            let _ = texto_opcion;
            Ok(())
        };

        // consume_positionals
        let consumir_pos = |res: &mut Parseado,
                            vistas: &mut Vec<Id>,
                            pendiente: &mut bool,
                            inicio: usize|
         -> Result<usize, Interno> {
            let Some(pos) = self.posicional.as_ref() else {
                return Ok(inicio);
            };
            if !*pendiente {
                return Ok(inicio);
            }
            let resto = &patron[inicio..];
            let cuenta = match pos.nargs {
                Nargs::Cualquiera => resto
                    .iter()
                    .take_while(|m| matches!(m, Marca::A | Marca::Guion))
                    .count(),
                _ => {
                    // -*A?-*
                    let mut n = resto.iter().take_while(|m| **m == Marca::Guion).count();
                    if resto.get(n) == Some(&Marca::A) {
                        n += 1;
                    }
                    n + resto[n..]
                        .iter()
                        .take_while(|m| **m == Marca::Guion)
                        .count()
                }
            };
            let mut valores: Vec<String> = args[inicio..inicio + cuenta].to_vec();
            if patron[inicio..inicio + cuenta].contains(&Marca::Guion) {
                if let Some(p) = valores.iter().position(|v| v == "--") {
                    valores.remove(p);
                }
            }
            *pendiente = false;
            tomar(res, vistas, Id::Pos, valores, "")?;
            Ok(inicio + cuenta)
        };

        // consume_optional
        let consumir_opt = |res: &mut Parseado,
                            vistas: &mut Vec<Id>,
                            extras: &mut Vec<String>,
                            inicio: usize|
         -> Result<usize, Interno> {
            let tuplas = &opts[&inicio];
            if tuplas.len() > 1 {
                let lista = tuplas
                    .iter()
                    .map(|t| t.texto.clone())
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(self.error(&format!(
                    "ambiguous option: {} could match {}",
                    args[inicio], lista
                )));
            }
            let t = &tuplas[0];
            let mut opcion = t.opcion;
            let mut texto = t.texto.clone();
            let mut explicito = t.explicito.clone();
            let mut sep = t.sep;
            let mut acciones: Vec<(usize, Vec<String>, String)> = Vec::new();
            let parada: usize;
            loop {
                let Some(k) = opcion else {
                    extras.push(args[inicio].clone());
                    return Ok(inicio + 1);
                };
                let nargs = self.opciones[k].nargs();
                if let Some(exp) = explicito.clone() {
                    let cuenta = usize::from(nargs == Nargs::Uno);
                    let segundo = texto.chars().nth(1);
                    if cuenta == 0 && segundo != Some('-') && !exp.is_empty() {
                        if sep || exp.starts_with('-') {
                            return Err(self.error_arg(
                                Id::Opt(k),
                                &format!("ignored explicit argument {}", repr_str(&exp)),
                            ));
                        }
                        acciones.push((k, Vec::new(), texto.clone()));
                        let primero = exp.chars().next().unwrap_or('-');
                        let nuevo = format!("-{primero}");
                        let mapa = self.mapa_opciones();
                        match mapa.iter().find(|(n, _)| *n == nuevo) {
                            Some((_, k2)) => {
                                opcion = Some(*k2);
                                texto = nuevo;
                                let resto: String = exp.chars().skip(1).collect();
                                if resto.is_empty() {
                                    sep = false;
                                    explicito = None;
                                } else if let Some(r) = resto.strip_prefix('=') {
                                    sep = true;
                                    explicito = Some(r.to_string());
                                } else {
                                    sep = false;
                                    explicito = Some(resto);
                                }
                                continue;
                            }
                            None => {
                                extras.push(format!("-{exp}"));
                                parada = inicio + 1;
                                break;
                            }
                        }
                    } else if cuenta == 1 {
                        parada = inicio + 1;
                        acciones.push((k, vec![exp], texto.clone()));
                        break;
                    }
                    return Err(self.error_arg(
                        Id::Opt(k),
                        &format!("ignored explicit argument {}", repr_str(&exp)),
                    ));
                }
                let desde = inicio + 1;
                let cuenta = match nargs {
                    Nargs::Uno => {
                        if patron.get(desde) == Some(&Marca::A) {
                            1
                        } else {
                            return Err(self.error_arg(Id::Opt(k), "expected one argument"));
                        }
                    }
                    _ => 0,
                };
                parada = desde + cuenta;
                acciones.push((k, args[desde..desde + cuenta].to_vec(), texto.clone()));
                break;
            }
            for (k, vals, txt) in acciones {
                tomar(res, vistas, Id::Opt(k), vals, &txt)?;
            }
            Ok(parada)
        };

        let mut inicio = 0usize;
        if let Some(max) = max_opt {
            while inicio <= max {
                let mut siguiente = inicio;
                while siguiente <= max {
                    if opts.contains_key(&siguiente) {
                        break;
                    }
                    siguiente += 1;
                }
                if inicio != siguiente {
                    let fin = consumir_pos(
                        &mut res,
                        &mut vistas_no_default,
                        &mut posicional_pendiente,
                        inicio,
                    )?;
                    if fin > inicio {
                        inicio = fin;
                        continue;
                    }
                    inicio = fin;
                }
                if !opts.contains_key(&inicio) {
                    extras.extend(args[inicio..siguiente].iter().cloned());
                    inicio = siguiente;
                }
                inicio = consumir_opt(&mut res, &mut vistas_no_default, &mut extras, inicio)?;
            }
        }
        let fin = consumir_pos(
            &mut res,
            &mut vistas_no_default,
            &mut posicional_pendiente,
            inicio,
        )?;
        extras.extend(args[fin..].iter().cloned());
        if !extras.is_empty() {
            return Err(self.error(&format!("unrecognized arguments: {}", extras.join(" "))));
        }
        Ok(res)
    }
}
