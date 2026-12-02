"""Lanzador usado por PyInstaller para generar Organizador.exe (interfaz con ventanas)."""

import sys

from organizador.gui import main

if __name__ == "__main__":
    sys.exit(main())
