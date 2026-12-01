# Cambios

## 0.3.0

- Interfaz con ventanas: `Organizador.exe` en Windows, o `ordenar gui` /
  `python -m organizador gui` en cualquier sistema con tkinter. Permite elegir
  varias carpetas, ver la vista previa en un árbol, ordenar, deshacer y
  consultar el historial.
- `ordenar.exe` sigue disponible para usar desde la terminal.

## 0.2.0

- Ejecutable `ordenar.exe` para Windows, sin necesidad de instalar Python.
- Modo interactivo al abrir el programa sin argumentos (doble clic): pide la
  carpeta, muestra la vista previa y pregunta antes de mover.

## 0.1.0

Primera versión.

- Ordena carpetas por tipo, por fecha o por tipo y año.
- Vista previa por defecto; `--aplicar` para mover.
- `historial` y `deshacer`.
- Modo `--recursivo`, `--excluir` e `--incluir-ocultos`.
