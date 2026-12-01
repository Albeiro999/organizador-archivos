# Cómo contribuir

Gracias por querer mejorar el organizador.

## Preparar el entorno

```bash
git clone https://github.com/Albeiro999/organizador-archivos.git
cd organizador-archivos
pip install -e . pytest
python -m pytest -q
```

## Reglas del proyecto

- **Sin dependencias externas.** Solo la librería estándar de Python 3.9+.
- **La seguridad va primero.** Este programa mueve archivos de otras personas:
  nunca debe sobrescribir ni borrar un archivo, y todo cambio debe poder
  deshacerse. Cada regla de seguridad tiene su test; si agregás una, agregá
  el test.
- **Los tests no tocan archivos reales.** Usan `tmp_path` y un
  `ORGANIZADOR_HOME` temporal.
- **Mensajes en español.**

## Agregar una extensión o categoría

Editá `organizador/categorias.py` y sumá un caso en `tests/`.

## Enviar cambios

1. Creá una rama desde `main`.
2. Asegurate de que `python -m pytest -q` pase.
3. Abrí un pull request explicando qué cambia y por qué.
