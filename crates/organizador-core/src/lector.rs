//! Leer pedacitos sueltos de un archivo sin pasarse de un tope.
//!
//! Para saber qué es una foto o de cuándo es un video de 10 GB alcanza con unos pocos KB, y
//! un archivo dañado no tiene que poder hacer que se lea entero.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

/// Cuánto se trae del disco cada vez, como mínimo: lo que sigue suele hacer falta también.
const BLOQUE: usize = 4096;

/// En qué orden vienen los bytes de un número. Los nombres son los de TIFF (`II` y `MM`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Orden {
    /// Primero el que menos vale.
    Intel,
    /// Primero el que más vale.
    Motorola,
}

impl Orden {
    /// Número de 16 bits que empieza en `b[i]`, o `None` si no entra.
    pub fn u16(self, b: &[u8], i: usize) -> Option<u16> {
        let n = *b.get(i..)?.first_chunk()?;
        Some(match self {
            Orden::Intel => u16::from_le_bytes(n),
            Orden::Motorola => u16::from_be_bytes(n),
        })
    }

    /// Lo mismo, de 32 bits.
    pub fn u32(self, b: &[u8], i: usize) -> Option<u32> {
        let n = *b.get(i..)?.first_chunk()?;
        Some(match self {
            Orden::Intel => u32::from_le_bytes(n),
            Orden::Motorola => u32::from_be_bytes(n),
        })
    }
}

/// Un archivo que se hace el terminado cuando ya se leyó todo lo permitido.
pub(crate) struct Tope<R> {
    r: R,
    quedan: usize,
}

impl<R: Read> Read for Tope<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min(self.quedan);
        let n = self.r.read(&mut buf[..n])?;
        self.quedan -= n;
        Ok(n)
    }
}

impl<R: Seek> Seek for Tope<R> {
    fn seek(&mut self, a: SeekFrom) -> io::Result<u64> {
        self.r.seek(a)
    }
}

/// Acceso por posición a un archivo. Guarda lo último que leyó, así pedir de a pocos bytes
/// seguidos no cuesta nada.
pub(crate) struct Lector<R> {
    r: Tope<R>,
    ventana: Vec<u8>,
    desde: u64,
}

impl Lector<File> {
    /// Abre `ruta` para leer, en total, `tope` bytes como mucho.
    pub fn abrir(ruta: &Path, tope: usize) -> io::Result<Self> {
        Ok(Lector::nuevo(File::open(ruta)?, tope))
    }
}

impl<R: Read + Seek> Lector<R> {
    /// Lo mismo con algo que ya está abierto.
    pub fn nuevo(r: R, tope: usize) -> Self {
        Lector {
            r: Tope { r, quedan: tope },
            ventana: Vec::new(),
            desde: 0,
        }
    }

    /// Hasta `n` bytes desde `pos`: menos si el archivo termina antes, no se puede leer o ya
    /// se leyó todo lo permitido.
    pub fn hasta(&mut self, pos: u64, n: usize) -> &[u8] {
        let guardado = |l: &Self| {
            let i = usize::try_from(pos.checked_sub(l.desde)?).ok()?;
            (l.ventana.len() >= i.checked_add(n)?).then_some(i)
        };
        let i = match guardado(self) {
            Some(i) => i,
            None => {
                self.ventana.clear();
                self.desde = pos;
                if self.r.seek(SeekFrom::Start(pos)).is_ok() {
                    // Si falla a la mitad, sirve lo que se llegó a leer.
                    let _ = (&mut self.r)
                        .take(n.max(BLOQUE) as u64)
                        .read_to_end(&mut self.ventana);
                }
                0
            }
        };
        let fin = self.ventana.len().min(i + n);
        &self.ventana[i..fin]
    }

    /// Exactamente `N` bytes desde `pos`, o `None` si no están.
    pub fn pedir<const N: usize>(&mut self, pos: u64) -> Option<[u8; N]> {
        self.hasta(pos, N).try_into().ok()
    }

    /// Dónde termina el archivo.
    pub fn largo(&mut self) -> Option<u64> {
        self.r.seek(SeekFrom::End(0)).ok()
    }

    /// El archivo, para dárselo a quien lo lee a su manera. El tope sigue valiendo.
    pub fn entero(&mut self) -> &mut Tope<R> {
        &mut self.r
    }
}

/// Para las pruebas: un archivo enorme que no ocupa nada y cuenta cuánto se leyó de él.
#[cfg(test)]
pub(crate) struct Enorme {
    /// Lo que tiene escrito y dónde. El resto son ceros.
    pub partes: Vec<(u64, Vec<u8>)>,
    pub largo: u64,
    pub pos: u64,
    pub leido: usize,
}

#[cfg(test)]
impl Enorme {
    pub fn nuevo(largo: u64, partes: Vec<(u64, Vec<u8>)>) -> Self {
        Enorme {
            partes,
            largo,
            pos: 0,
            leido: 0,
        }
    }
}

#[cfg(test)]
impl Read for Enorme {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.largo.saturating_sub(self.pos).min(buf.len() as u64) as usize;
        for (i, b) in buf[..n].iter_mut().enumerate() {
            let p = self.pos + i as u64;
            *b = self
                .partes
                .iter()
                .find_map(|(d, que)| que.get(usize::try_from(p.checked_sub(*d)?).ok()?))
                .copied()
                .unwrap_or(0);
        }
        self.pos += n as u64;
        self.leido += n;
        Ok(n)
    }
}

#[cfg(test)]
impl Seek for Enorme {
    fn seek(&mut self, a: SeekFrom) -> io::Result<u64> {
        self.pos = match a {
            SeekFrom::Start(p) => p,
            SeekFrom::End(d) => self.largo.saturating_add_signed(d),
            SeekFrom::Current(d) => self.pos.saturating_add_signed(d),
        };
        Ok(self.pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn lee_por_posicion_y_hasta_el_final() {
        let datos: Vec<u8> = (0..20_000u32).map(|i| (i % 251) as u8).collect();
        let mut l = Lector::nuevo(Cursor::new(&datos), 1 << 20);
        assert_eq!(l.hasta(0, 4), &datos[..4]);
        assert_eq!(l.pedir::<8>(100).unwrap(), datos[100..108]);
        assert_eq!(l.pedir::<8>(4092).unwrap(), datos[4092..4100]);
        assert_eq!(l.hasta(19_990, 100), &datos[19_990..]);
        assert_eq!(l.pedir::<8>(19_995), None);
        assert_eq!(l.hasta(50_000, 10), b"");
        assert_eq!(l.hasta(u64::MAX, 10), b"");
        assert_eq!(l.largo(), Some(20_000));
        assert_eq!(l.hasta(0, 9000), &datos[..9000]);
    }

    #[test]
    fn numeros() {
        let b = [1, 2, 3, 4, 5];
        assert_eq!(Orden::Intel.u16(&b, 0), Some(0x0201));
        assert_eq!(Orden::Motorola.u16(&b, 3), Some(0x0405));
        assert_eq!(Orden::Intel.u32(&b, 1), Some(0x0504_0302));
        assert_eq!(Orden::Motorola.u32(&b, 1), Some(0x0203_0405));
        assert_eq!(Orden::Motorola.u32(&b, 2), None);
        assert_eq!(Orden::Intel.u16(&b, usize::MAX), None);
    }

    #[test]
    fn no_pasa_del_tope() {
        let datos = vec![7u8; 1 << 20];
        let mut l = Lector::nuevo(Cursor::new(&datos), 10_000);
        assert_eq!(l.hasta(0, 9_000).len(), 9_000);
        assert_eq!(l.hasta(500_000, 9_000).len(), 1_000);
        assert_eq!(l.pedir::<1>(600_000), None);
    }
}
