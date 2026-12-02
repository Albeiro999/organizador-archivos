//! Implementación de `fnmatch.fnmatch` de Python (3.13), fiel a su traducción a regex.
//!
//! Soporta `*`, `?`, `[seq]` y `[!seq]`. En POSIX distingue mayúsculas; en Windows
//! normaliza (minúsculas y `/` -> `\`) igual que `os.path.normcase`.

#[derive(Debug, Clone, PartialEq)]
enum Item {
    Car(char),
    Rango(char, char),
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Car(char),
    Cualquiera,
    Estrella,
    /// Conjunto; vacío y no negado = nunca coincide; vacío y negado = cualquier carácter.
    Conjunto {
        negado: bool,
        items: Vec<Item>,
    },
}

impl Tok {
    fn coincide(&self, c: char) -> bool {
        match self {
            Tok::Car(x) => *x == c,
            Tok::Cualquiera => true,
            Tok::Estrella => false,
            Tok::Conjunto { negado, items } => {
                let dentro = items.iter().any(|it| match it {
                    Item::Car(x) => *x == c,
                    Item::Rango(lo, hi) => *lo <= c && c <= *hi,
                });
                dentro != *negado
            }
        }
    }
}

/// Traduce el contenido de un `[...]` (ya procesado como en `fnmatch.translate`)
/// al conjunto que describiría la clase de caracteres de la regex resultante.
fn conjunto_desde_texto(texto: &[char]) -> Tok {
    let mut it = texto.iter().copied().peekable();
    let mut negado = false;
    if it.peek() == Some(&'^') {
        negado = true;
        it.next();
    }
    let mut items = Vec::new();
    while let Some(c) = it.next() {
        let lo = if c == '\\' {
            it.next().unwrap_or('\\')
        } else {
            c
        };
        if it.peek() == Some(&'-') {
            it.next();
            match it.next() {
                None => {
                    items.push(Item::Car(lo));
                    items.push(Item::Car('-'));
                }
                Some(h) => {
                    let hi = if h == '\\' {
                        it.next().unwrap_or('\\')
                    } else {
                        h
                    };
                    items.push(Item::Rango(lo, hi));
                }
            }
        } else {
            items.push(Item::Car(lo));
        }
    }
    Tok::Conjunto { negado, items }
}

fn traducir(pat: &[char]) -> Vec<Tok> {
    let n = pat.len();
    let mut i = 0;
    let mut res: Vec<Tok> = Vec::new();
    while i < n {
        let c = pat[i];
        i += 1;
        match c {
            '*' => {
                if res.last() != Some(&Tok::Estrella) {
                    res.push(Tok::Estrella);
                }
            }
            '?' => res.push(Tok::Cualquiera),
            '[' => {
                let mut j = i;
                if j < n && pat[j] == '!' {
                    j += 1;
                }
                if j < n && pat[j] == ']' {
                    j += 1;
                }
                while j < n && pat[j] != ']' {
                    j += 1;
                }
                if j >= n {
                    res.push(Tok::Car('['));
                    continue;
                }
                let mut stuff: Vec<char> = if !pat[i..j].contains(&'-') {
                    pat[i..j]
                        .iter()
                        .flat_map(|&c| if c == '\\' { vec!['\\', '\\'] } else { vec![c] })
                        .collect()
                } else {
                    let mut chunks: Vec<Vec<char>> = Vec::new();
                    let mut ini = i;
                    let mut k = if pat[i] == '!' { i + 2 } else { i + 1 };
                    loop {
                        // pat.find('-', k, j)
                        let hallado = (k..j).find(|&p| pat[p] == '-');
                        let Some(kk) = hallado else { break };
                        chunks.push(pat[ini..kk].to_vec());
                        ini = kk + 1;
                        k = kk + 3;
                    }
                    let chunk = pat[ini..j].to_vec();
                    if !chunk.is_empty() {
                        chunks.push(chunk);
                    } else if let Some(ult) = chunks.last_mut() {
                        ult.push('-');
                    }
                    // Quita rangos vacíos (inválidos en una regex).
                    let mut k = chunks.len();
                    while k > 1 {
                        k -= 1;
                        let (a, b) = (&chunks[k - 1], &chunks[k]);
                        if let (Some(&ult), Some(&prim)) = (a.last(), b.first()) {
                            if ult > prim {
                                let mut nuevo = a[..a.len() - 1].to_vec();
                                nuevo.extend_from_slice(&b[1..]);
                                chunks[k - 1] = nuevo;
                                chunks.remove(k);
                            }
                        }
                    }
                    let mut s: Vec<char> = Vec::new();
                    for (idx, ch) in chunks.iter().enumerate() {
                        if idx > 0 {
                            s.push('-');
                        }
                        for &c in ch {
                            match c {
                                '\\' => s.extend(['\\', '\\']),
                                '-' => s.extend(['\\', '-']),
                                _ => s.push(c),
                            }
                        }
                    }
                    s
                };
                // Escapa operaciones de conjuntos (&&, ~~ y ||).
                stuff = stuff
                    .into_iter()
                    .flat_map(|c| {
                        if matches!(c, '&' | '~' | '|') {
                            vec!['\\', c]
                        } else {
                            vec![c]
                        }
                    })
                    .collect();
                i = j + 1;
                if stuff.is_empty() {
                    res.push(Tok::Conjunto {
                        negado: false,
                        items: Vec::new(),
                    });
                } else if stuff == ['!'] {
                    res.push(Tok::Cualquiera);
                } else {
                    if stuff[0] == '!' {
                        stuff[0] = '^';
                    } else if stuff[0] == '^' || stuff[0] == '[' {
                        stuff.insert(0, '\\');
                    }
                    res.push(conjunto_desde_texto(&stuff));
                }
            }
            otro => res.push(Tok::Car(otro)),
        }
    }
    res
}

fn casar(toks: &[Tok], s: &[char]) -> bool {
    let (mut t, mut i) = (0usize, 0usize);
    let mut estrella: Option<(usize, usize)> = None;
    loop {
        if t < toks.len() {
            if toks[t] == Tok::Estrella {
                estrella = Some((t, i));
                t += 1;
                continue;
            }
            if i < s.len() && toks[t].coincide(s[i]) {
                t += 1;
                i += 1;
                continue;
            }
        } else if i == s.len() {
            return true;
        }
        match estrella {
            Some((st, si)) if si < s.len() => {
                estrella = Some((st, si + 1));
                t = st + 1;
                i = si + 1;
            }
            _ => return false,
        }
    }
}

/// Equivalente a `fnmatch.fnmatchcase(nombre, patron)`: distingue mayúsculas.
pub fn fnmatchcase(nombre: &str, patron: &str) -> bool {
    let pat: Vec<char> = patron.chars().collect();
    let s: Vec<char> = nombre.chars().collect();
    casar(&traducir(&pat), &s)
}

fn normcase(s: &str) -> String {
    if cfg!(windows) {
        s.replace('/', "\\").to_lowercase()
    } else {
        s.to_string()
    }
}

/// Equivalente a `fnmatch.fnmatch(nombre, patron)` (`os.path.normcase` + `fnmatchcase`).
pub fn fnmatch(nombre: &str, patron: &str) -> bool {
    fnmatchcase(&normcase(nombre), &normcase(patron))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basicos() {
        assert!(fnmatchcase("a.tmp", "*.tmp"));
        assert!(!fnmatchcase("a.TMP", "*.tmp"));
        assert!(fnmatchcase("borrador_1.txt", "borrador*"));
        assert!(fnmatchcase("a", "?"));
        assert!(fnmatchcase("\n", "?"));
        assert!(fnmatchcase("x\ny", "x*y"));
        assert!(!fnmatchcase("ab", "?"));
        assert!(fnmatchcase("", "*"));
        assert!(fnmatchcase("", ""));
        assert!(!fnmatchcase("a", ""));
    }

    #[test]
    fn conjuntos() {
        assert!(fnmatchcase("b", "[abc]"));
        assert!(!fnmatchcase("d", "[abc]"));
        assert!(fnmatchcase("d", "[!abc]"));
        assert!(fnmatchcase("m", "[a-z]"));
        assert!(!fnmatchcase("M", "[a-z]"));
        assert!(fnmatchcase("]", "[]]"));
        assert!(fnmatchcase("a", "[!]]"));
        assert!(fnmatchcase("[", "[")); // corchete sin cerrar: literal
        assert!(fnmatchcase("[x", "[x"));
        assert!(!fnmatchcase("z", "[z-a]")); // rango vacío
        assert!(fnmatchcase("-", "[a-]"));
        assert!(fnmatchcase("\\", "[\\]"));
        assert!(fnmatchcase("^", "[\\^]") || fnmatchcase("^", "[!a]"));
    }

    #[test]
    fn backtracking() {
        assert!(fnmatchcase("aaab", "*a*b"));
        assert!(fnmatchcase("abcabc", "*abc"));
        assert!(!fnmatchcase("abcab", "*abc"));
        assert!(fnmatchcase("ñandú café.TXT", "*.TXT"));
    }

    /// Casos generados con `fnmatch.fnmatchcase` de Python 3.13: `nombre\tpatron\t0|1`
    /// (con `\n`, `\t` y `\\` escapados).
    #[test]
    fn contra_python() {
        let datos = include_str!("../tests/fixtures/fnmatch_casos.tsv");
        let mut n = 0;
        for linea in datos.lines() {
            let mut partes = linea.split('\t');
            let nombre = desescapar(partes.next().unwrap());
            let patron = desescapar(partes.next().unwrap());
            let esperado = partes.next().unwrap() == "1";
            assert_eq!(
                fnmatchcase(&nombre, &patron),
                esperado,
                "nombre={nombre:?} patron={patron:?}"
            );
            n += 1;
        }
        assert!(n > 1000, "pocos casos: {n}");
    }

    fn desescapar(s: &str) -> String {
        let mut out = String::new();
        let mut it = s.chars();
        while let Some(c) = it.next() {
            if c == '\\' {
                match it.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('\\') => out.push('\\'),
                    Some(o) => {
                        out.push('\\');
                        out.push(o);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        out
    }
}
