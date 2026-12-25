//! Comparar textos como los ve una persona.

use std::borrow::Cow;

use unicode_normalization::UnicodeNormalization;

use crate::unicode_datos::{CASEFOLD_EXTRA, DECIMAL_INICIOS};

/// Para comparar sin distinguir mayúsculas (como `str.casefold()` de Python) ni cómo está
/// guardada la tilde: las carpetas que vienen de una Mac escriben «á» como «a» más «´».
pub fn casefold(s: &str) -> String {
    // El caso de casi todos los nombres, y se llama varias veces por archivo.
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    let s = componer(s);
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii() {
            out.push(c.to_ascii_lowercase());
        } else if let Ok(i) = CASEFOLD_EXTRA.binary_search_by_key(&c, |&(k, _)| k) {
            out.push_str(CASEFOLD_EXTRA[i].1);
        } else {
            out.extend(c.to_lowercase());
        }
    }
    out
}

fn componer(s: &str) -> Cow<'_, str> {
    if s.chars().any(|c| ('\u{300}'..='\u{36f}').contains(&c)) {
        Cow::Owned(s.nfc().collect())
    } else {
        Cow::Borrowed(s)
    }
}

/// Equivalente a `str.lower()` de Python (incluye la sigma final contextual).
pub fn lower(s: &str) -> String {
    s.to_lowercase()
}

/// `true` si `c` es un dígito decimal Unicode (categoría Nd), como `\d` en `re` de Python.
pub fn es_digito_decimal(c: char) -> bool {
    let c = c as u32;
    if c < 0x80 {
        return (0x30..=0x39).contains(&c);
    }
    match DECIMAL_INICIOS.binary_search(&c) {
        Ok(_) => true,
        Err(0) => false,
        Err(i) => c < DECIMAL_INICIOS[i - 1] + 10,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn casefold_especiales() {
        assert_eq!(casefold("Straße"), "strasse");
        assert_eq!(casefold("ΣΑΣ"), "σασ");
        assert_eq!(casefold("FOTO.JPG"), "foto.jpg");
        let ascii: String = (0u8..128).map(char::from).collect();
        let uno_por_uno: String = ascii.chars().map(|c| casefold(&format!("{c}é"))).collect();
        assert_eq!(casefold(&ascii), uno_por_uno.replace('é', ""));
        assert_eq!(casefold("Ima\u{301}genes"), casefold("IMÁGENES"));
    }

    #[test]
    fn digitos() {
        assert!(es_digito_decimal('7'));
        assert!(es_digito_decimal('٢')); // arábigo-índico
        assert!(es_digito_decimal('９')); // ancho completo
        assert!(!es_digito_decimal('²')); // No, no Nd
        assert!(!es_digito_decimal('a'));
    }
}
