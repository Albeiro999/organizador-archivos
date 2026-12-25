<div align="center">

# 🗂️ Organizador de archivos

**Ordena tus carpetas en segundos: cada archivo a su lugar, sin perder nada.**

[![Tests](https://github.com/Albeiro999/organizador-archivos/actions/workflows/tests.yml/badge.svg)](https://github.com/Albeiro999/organizador-archivos/actions/workflows/tests.yml)
![Rust](https://img.shields.io/badge/hecho%20en-Rust-orange)
![Plataformas](https://img.shields.io/badge/plataformas-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-yellow.svg)](LICENSE)

<img src="docs/captura-claro.png" alt="Ventana principal en tema claro" width="49%">
<img src="docs/captura-oscuro.png" alt="Ventana principal en tema oscuro" width="49%">

</div>

Elegís una carpeta (Descargas, Escritorio, la que sea) y el programa mueve cada
archivo a una subcarpeta según lo que es: Imágenes, Documentos, PDF, Videos,
Música y más.

Como mueve archivos reales, está pensado para que no puedas arrepentirte:

- **Primero te muestra, después mueve.** La vista previa se actualiza sola y
  nada se mueve hasta que confirmás.
- **Nunca sobrescribe ni borra** un archivo.
- **Todo se puede deshacer**, incluso días después, desde el historial.

## Descargar (Windows)

Bajá **`Organizador.exe`** desde la
[última versión](https://github.com/Albeiro999/organizador-archivos/releases/latest)
y hacé doble clic. Es un solo archivo: no hay que instalar nada.

Windows puede mostrar "Windows protegió su PC" porque el ejecutable no está
firmado. Elegí **Más información → Ejecutar de todas formas**.

Para tenerlo a mano, guardalo en una carpeta fija (no en Descargas) y hacé clic
derecho → **Anclar a Inicio**.

## Cómo se usa

1. **Agregá carpetas**: arrastralas a la ventana, usá el botón "Elegir" o los
   accesos rápidos a Descargas, Escritorio, Documentos e Imágenes. También
   podés soltar una carpeta sobre el ícono de `Organizador.exe`.
2. **Elegí cómo ordenar**: por tipo, por fecha o por tipo y año. Opcionalmente
   incluí subcarpetas, archivos ocultos o excluí patrones como `*.tmp`.
3. **Revisá la vista previa**: cuántos archivos se mueven, a qué categorías y a
   dónde va cada uno. Hay buscador y filtro por categoría.
4. **Ordená**: el botón pide confirmación y muestra el progreso.
5. **Si te arrepentís**: "Deshacer" en el aviso de éxito, "Deshacer último" o
   cualquier operación del historial.

El programa recuerda tus carpetas, opciones y tema para la próxima vez. No
ordena solo ni corre en segundo plano: ordena cuando vos lo abrís y confirmás.

## Categorías

| Carpeta | Ejemplos |
|---|---|
| Imágenes | `.jpg` `.png` `.gif` `.webp` `.svg` `.heic` |
| Documentos | `.docx` `.odt` `.txt` `.rtf` `.md` |
| Hojas de cálculo | `.xlsx` `.ods` `.csv` |
| Presentaciones | `.pptx` `.odp` `.key` |
| PDF | `.pdf` |
| Videos | `.mp4` `.mkv` `.mov` `.avi` |
| Música | `.mp3` `.flac` `.wav` `.ogg` |
| Comprimidos | `.zip` `.rar` `.7z` `.tar.gz` |
| Programas e instaladores | `.exe` `.msi` `.dmg` `.deb` `.iso` |
| Código | `.py` `.js` `.ts` `.html` `.json` |
| Fuentes | `.ttf` `.otf` `.woff2` |
| Libros electrónicos | `.epub` `.mobi` |
| Diseño | `.psd` `.ai` `.fig` |
| Otros | todo lo que no encaja en las anteriores |

La lista completa está en
[`crates/organizador-core/src/categorias.rs`](crates/organizador-core/src/categorias.rs).

## Garantías de seguridad

- **No pisa archivos.** Si el destino ya existe, guarda el archivo como
  `nombre (1).ext`, `nombre (2).ext`...
- **No borra archivos.** Solo los mueve.
- **Es idempotente.** Ordenar dos veces no cambia nada la segunda vez: solo se
  mueven los archivos nuevos que estén sueltos.
- **Protege el sistema.** Se niega a ordenar la raíz del disco, las carpetas
  del sistema y tu carpeta personal entera: hay que indicarle una subcarpeta.
- **Respeta tus proyectos.** Al incluir subcarpetas no entra en las que
  contengan `.git` o `node_modules`, y avisa que las salteó.
- **Ignora enlaces simbólicos y archivos ocultos** (estos últimos, salvo que
  lo actives).
- **Tolera fallos.** Si un archivo no se puede mover, sigue con el resto, lo
  informa al final y registra solo lo que realmente movió.
- **Deshacer es exacto.** Cada archivo vuelve a su ruta original; si esa ruta
  fue ocupada mientras tanto, no la pisa: la saltea y avisa.

## Desde la terminal

La misma lógica está disponible como comando, `ordenar` (`ordenar.exe` en la
página de descargas):

| Quiero... | Comando |
|---|---|
| Ver qué haría, sin mover nada | `ordenar ~/Descargas` |
| Ordenar por tipo de archivo | `ordenar ~/Descargas --aplicar` |
| Ordenar varias carpetas a la vez | `ordenar ~/Descargas ~/Escritorio --aplicar` |
| Ordenar por fecha (`2024/03-Marzo/`) | `ordenar ~/Fotos --por fecha --aplicar` |
| Ordenar por tipo y año (`PDF/2024/`) | `ordenar ~/Descargas --por tipo-fecha --aplicar` |
| Incluir también las subcarpetas | `ordenar ~/Descargas --recursivo --aplicar` |
| Dejar afuera algunos archivos | `ordenar ~/Descargas --excluir "*.tmp" --aplicar` |
| Incluir archivos ocultos | `ordenar ~/Descargas --incluir-ocultos --aplicar` |
| Ver las operaciones hechas | `ordenar historial` |
| Revertir la última operación | `ordenar deshacer` |

Códigos de salida: `0` todo correcto, `1` error de uso o carpeta inválida,
`2` terminó pero algunos archivos no se pudieron mover.

El historial y la configuración se guardan en `~/.organizador/`. La ubicación
se cambia con la variable de entorno `ORGANIZADOR_HOME`.

## Limitaciones conocidas

- Al incluir subcarpetas, una carpeta tuya que se llame igual que una categoría
  (por ejemplo `Documentos`) se considera ya ordenada y no se revisa por dentro.
- Una operación sobre varias carpetas se guarda como una entrada del historial
  por carpeta; "Deshacer último" revierte solo la más reciente.
- Los ejecutables de Windows no están firmados digitalmente.

## Compilar desde el código

Hace falta [Rust](https://rustup.rs) estable.

```bash
git clone https://github.com/Albeiro999/organizador-archivos.git
cd organizador-archivos
cargo build --release
```

Los ejecutables quedan en `target/release/`: `organizador` (ventanas) y
`ordenar` (terminal).

## Cómo está hecho

| Carpeta | Contenido |
|---|---|
| `crates/organizador-core` | La lógica: categorías, planificación, movimiento, historial y deshacer |
| `crates/organizador-gui` | La aplicación de ventanas (egui) |
| `crates/ordenar` | El comando de terminal |
| `crates/ordenar/tests/casos` | Casos grabados del programa original, que los tests comparan byte a byte |
| `referencia-python` | La versión original en Python, solo como referencia |

El programa nació en Python y se portó a Rust con
[rust-anything](https://github.com/erkamyaman/rust-anything): el comportamiento
del original se grabó en 32 casos (salida, código de salida y archivos
resultantes) y la versión en Rust los reproduce todos. Las decisiones del port
están en [`docs/DECISIONES.md`](docs/DECISIONES.md).

Las contribuciones son bienvenidas: mirá [CONTRIBUTING.md](CONTRIBUTING.md).

## Licencia

[MIT](LICENSE)
