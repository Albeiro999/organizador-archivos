"""Permite ejecutar el programa con ``python -m organizador``."""

import sys

from .cli import main

if __name__ == "__main__":
    sys.exit(main())
