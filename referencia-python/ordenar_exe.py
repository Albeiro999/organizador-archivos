"""Lanzador usado por PyInstaller para generar ordenar.exe."""

import sys

from organizador.cli import main

if __name__ == "__main__":
    sys.exit(main())
