<div align="center">

# 🗂️ Organizador de archivos

**Ordena tus carpetas en segundos: cada archivo a su lugar, sin perder nada.**

[![Tests](https://github.com/Albeiro999/organizador-archivos/actions/workflows/tests.yml/badge.svg)](https://github.com/Albeiro999/organizador-archivos/actions/workflows/tests.yml)
![Python](https://img.shields.io/badge/python-3.9%2B-blue)
![Dependencias](https://img.shields.io/badge/dependencias-ninguna-brightgreen)
![Plataformas](https://img.shields.io/badge/plataformas-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-yellow.svg)](LICENSE)

</div>

`ordenar` es un programa de consola que toma las carpetas que le indiques
(Descargas, Escritorio, la que sea) y mueve cada archivo a una subcarpeta según
lo que es: Imágenes, Documentos, PDF, Videos, Música y más.

Como mueve archivos reales, está pensado para que no puedas arrepentirte:

- **Primero te muestra, después mueve.** Sin `--aplicar` solo hay vista previa.
- **Nunca sobrescribe ni borra** un archivo.
- **Todo se puede deshacer** con un comando.

## Así se ve

```console
$ ordenar ~/Descargas
Carpeta: /home/ana/Descargas
  Imágenes (1 archivo)
    foto.JPG  ->  Imágenes/foto.JPG
  Documentos (1 archivo)
    notas.docx  ->  Documentos/notas.docx
  PDF (1 archivo)
    informe.pdf  ->  PDF/informe (1).pdf
  Videos (1 archivo)
    peli.mkv  ->  Videos/peli.mkv
  Música (1 archivo)
    cancion.mp3  ->  Música/cancion.mp3
  Total: 5 archivos para mover.

Esto fue solo una vista previa: no se movió ningún archivo.
Usá --aplicar para ejecutar los movimientos.

$ ordenar ~/Descargas --aplicar
Carpeta: /home/ana/Descargas
  Se movieron 5 archivos.
  ID de la operación: 20261201-212040-325  (para revertir: ordenar deshacer 20261201-212040-325)

$ ordenar deshacer
Operación 20261201-212040-325: se restauraron 5 archivos.
```

## Instalación

### Windows: descargar el `.exe`

Bajá **`Organizador.exe`** desde la
[última versión](https://github.com/Albeiro999/organizador-archivos/releases/latest)
y hacé doble clic. No hace falta instalar nada ni tener Python: se abre una
ventana donde agregás las carpetas, mirás la vista previa y confirmás antes de
mover. También podés deshacer la última operación o abrir el historial.

Si preferís la terminal, bajá **`ordenar.exe`** (el programa de consola).

Windows puede mostrar "Windows protegió su PC" porque el ejecutable no está
firmado. Elegí **Más información → Ejecutar de todas formas**.

### Con Python (Windows, macOS y Linux)

Necesitás Python 3.9 o superior. No tiene dependencias externas.

```bash
pip install git+https://github.com/Albeiro999/organizador-archivos.git
```

O, sin instalar nada, cloná el repositorio y ejecutalo como módulo:

```bash
git clone https://github.com/Albeiro999/organizador-archivos.git
cd organizador-archivos
python -m organizador --help
```

## Interfaz con ventanas

Con Python instalado (necesita tkinter, que viene incluido en Windows y macOS),
abrila con:

```bash
ordenar gui          # o: python -m organizador gui
```

Elegís las carpetas, el criterio y las opciones, tocás **Vista previa** y, si
te gusta, **Ordenar ahora**. **Deshacer último** e **Historial…** revierten
operaciones anteriores. Es la misma lógica y las mismas garantías que la
terminal.

## Uso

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
| Abrir la interfaz con ventanas | `ordenar gui` |
| Revertir la última operación | `ordenar deshacer` |
| Revertir una operación puntual | `ordenar deshacer 20261201-212040-325` |

Sin `--recursivo` solo se ordenan los archivos sueltos de la carpeta; las
subcarpetas no se tocan.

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

La lista completa está en [`organizador/categorias.py`](organizador/categorias.py).

## Garantías de seguridad

- **No pisa archivos.** Si el destino ya existe, guarda el archivo como
  `nombre (1).ext`, `nombre (2).ext`...
- **No borra archivos.** Solo los mueve.
- **Es idempotente.** Ejecutarlo dos veces no cambia nada la segunda vez.
- **Protege el sistema.** Se niega a ordenar la raíz del disco, las carpetas
  del sistema y tu carpeta personal entera: hay que indicarle una subcarpeta.
- **Respeta tus proyectos.** Con `--recursivo` no entra en carpetas que
  contengan `.git` o `node_modules`, y avisa que las salteó.
- **Ignora enlaces simbólicos y archivos ocultos** (estos últimos, salvo que
  uses `--incluir-ocultos`).
- **Tolera fallos.** Si un archivo no se puede mover, sigue con el resto, lo
  informa al final y registra solo lo que realmente movió.
- **Deshacer es exacto.** Cada archivo vuelve a su ruta original; si esa ruta
  fue ocupada mientras tanto, no la pisa: la saltea y avisa.

## Limitaciones conocidas

- Con `--recursivo`, una carpeta tuya que se llame igual que una categoría
  (por ejemplo `Documentos`) se considera ya ordenada y no se revisa por dentro.
- La vista previa lista todos los archivos uno por uno; en carpetas con miles
  de archivos la salida es larga.
- Si tu carpeta se llama `deshacer`, `historial` o `gui`, escribila como `./NOMBRE`.

## Detalles técnicos

**Historial.** Cada operación aplicada se guarda como un JSON en
`~/.organizador/historial/`. Podés cambiar la ubicación con la variable de
entorno `ORGANIZADOR_HOME`.

**Códigos de salida.**

| Código | Significado |
|---|---|
| `0` | Todo correcto |
| `1` | Error de uso o carpeta inválida |
| `2` | Terminó, pero algunos archivos no se pudieron mover |

## Desarrollo

```bash
git clone https://github.com/Albeiro999/organizador-archivos.git
cd organizador-archivos
pip install -e . pytest
python -m pytest -q
```

Las contribuciones son bienvenidas: mirá [CONTRIBUTING.md](CONTRIBUTING.md).

## Licencia

[MIT](LICENSE)
