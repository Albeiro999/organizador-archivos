# Organizador de archivos

Programa de consola (`ordenar`) que ordena los archivos de las carpetas que indiques,
moviéndolos a subcarpetas por categoría (Imágenes, Documentos, PDF, Videos, Música, etc.).
Solo usa la librería estándar de Python 3.9 o superior y funciona en Windows, Mac y Linux.

Mueve archivos reales, así que **por defecto solo muestra una vista previa**: no toca nada
hasta que agregues `--aplicar`. Nunca sobrescribe ni borra archivos y todo se puede deshacer.

## Instalación

```bash
pip install .          # instala el comando `ordenar`
# o, sin instalar:
python -m organizador --help
```

## Uso

```bash
ordenar ~/Descargas                       # vista previa, no mueve nada
ordenar ~/Descargas --aplicar             # ordena por tipo: Descargas/Imágenes/foto.jpg
ordenar ~/Descargas --por fecha --aplicar # Descargas/2024/03-Marzo/archivo.txt
ordenar ~/Descargas --por tipo-fecha --aplicar   # Descargas/PDF/2024/informe.pdf
ordenar ~/Fotos ~/Descargas --aplicar     # varias carpetas a la vez
ordenar ~/Descargas --recursivo --aplicar # incluye subcarpetas (borra las que queden vacías)
ordenar ~/Descargas --excluir "*.tmp" --excluir "backup*" --aplicar
ordenar ~/Descargas --incluir-ocultos --aplicar

ordenar historial                         # lista las operaciones aplicadas
ordenar deshacer                          # revierte la última operación
ordenar deshacer 20261201-211500-123      # revierte una operación por ID (alcanza un prefijo único)
```

Opciones: `--aplicar`, `--por {tipo,fecha,tipo-fecha}`, `--recursivo`, `--incluir-ocultos`,
`--excluir PATRON` (repetible, estilo `fnmatch` sobre el nombre).

## Garantías de seguridad

- Nunca pisa archivos: si el destino existe usa `nombre (1).ext`, `nombre (2).ext`...
- Ignora los enlaces simbólicos y los archivos/carpetas ocultos (salvo `--incluir-ocultos`).
- Es idempotente: ejecutarlo dos veces no cambia nada la segunda vez.
- Rechaza carpetas inexistentes, la raíz del sistema, tu carpeta personal (directamente) y carpetas del sistema.
  Con `--recursivo` no entra a carpetas que contengan `.git` o `node_modules` (y avisa).
- Si un movimiento falla, sigue con el resto y los muestra al final; solo se registra lo movido.
- `deshacer` devuelve cada archivo a su ruta original; si esa ruta fue ocupada mientras tanto, lo salta y avisa.

## Códigos de salida

`0` correcto, `1` error de uso o carpeta inválida, `2` terminó pero algunos archivos no se pudieron mover.

## Historial

Se guarda en `~/.organizador/historial/` (un JSON por operación). Se puede cambiar con la variable
de entorno `ORGANIZADOR_HOME` (el historial queda en `$ORGANIZADOR_HOME/historial/`).

## Tests

```bash
python -m pytest -q
```
