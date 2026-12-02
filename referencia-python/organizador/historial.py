"""Historial de operaciones aplicadas, guardado como archivos JSON.

Por defecto se guarda en ``~/.organizador/historial/``. Si existe la variable
de entorno ``ORGANIZADOR_HOME``, el historial va en
``$ORGANIZADOR_HOME/historial/``.
"""

from __future__ import annotations

import json
import os
import uuid
from datetime import datetime
from pathlib import Path
from typing import Any, Dict, List, Optional

Registro = Dict[str, Any]


class HistorialError(Exception):
    """Error al buscar o leer operaciones del historial."""


def directorio_historial() -> Path:
    """Directorio donde se guardan las operaciones."""
    base = os.environ.get("ORGANIZADOR_HOME")
    raiz = Path(base) if base else Path.home() / ".organizador"
    return raiz / "historial"


def _nuevo_id() -> str:
    ahora = datetime.now().strftime("%Y%m%d-%H%M%S-%f")[:-3]
    return ahora


def _escribir(registro: Registro) -> None:
    directorio = directorio_historial()
    directorio.mkdir(parents=True, exist_ok=True)
    destino = directorio / f"{registro['id']}.json"
    temporal = directorio / f".{registro['id']}.{uuid.uuid4().hex[:6]}.tmp"
    with open(temporal, "w", encoding="utf-8") as f:
        json.dump(registro, f, indent=2)
    os.replace(temporal, destino)


def guardar(registro: Registro) -> str:
    """Guarda una operación nueva y devuelve su ID (también lo escribe en el registro)."""
    directorio = directorio_historial()
    directorio.mkdir(parents=True, exist_ok=True)
    nuevo = _nuevo_id()
    n = 1
    ident = nuevo
    while (directorio / f"{ident}.json").exists():
        n += 1
        ident = f"{nuevo}-{n}"
    registro["id"] = ident
    registro.setdefault("deshecha", False)
    _escribir(registro)
    return ident


def actualizar(registro: Registro) -> None:
    """Reescribe una operación ya guardada."""
    if not registro.get("id"):
        raise HistorialError("El registro no tiene ID.")
    _escribir(registro)


def listar() -> List[Registro]:
    """Todas las operaciones, de la más vieja a la más nueva. Ignora archivos corruptos."""
    directorio = directorio_historial()
    if not directorio.is_dir():
        return []
    registros: List[Registro] = []
    for archivo in directorio.glob("*.json"):
        try:
            with open(archivo, "r", encoding="utf-8") as f:
                dato = json.load(f)
            if isinstance(dato, dict) and dato.get("id"):
                registros.append(dato)
        except (OSError, ValueError):
            continue
    registros.sort(key=lambda r: (r.get("fecha", ""), r["id"]))
    return registros


def cargar(ident: str) -> Registro:
    """Busca una operación por ID exacto o por prefijo único."""
    todos = listar()
    for r in todos:
        if r["id"] == ident:
            return r
    candidatos = [r for r in todos if r["id"].startswith(ident)]
    if len(candidatos) == 1:
        return candidatos[0]
    if len(candidatos) > 1:
        raise HistorialError(f"El ID '{ident}' es ambiguo ({len(candidatos)} coincidencias).")
    raise HistorialError(f"No existe ninguna operación con ID '{ident}'.")


def ultimo() -> Optional[Registro]:
    """La última operación que todavía no se deshizo (o ``None``)."""
    for r in reversed(listar()):
        if not r.get("deshecha"):
            return r
    return None


def marcar_deshecho(registro: Registro, resultado: Dict[str, Any]) -> None:
    """Actualiza el historial según el resultado de ``nucleo.deshacer``.

    Deja en el registro solo lo que quedó sin revertir (ruta original ocupada o
    errores), para poder reintentar. Si no queda nada, la operación se marca como
    deshecha.
    """
    pendientes = resultado.get("pendientes", [])
    registro["movimientos"] = pendientes
    registro["carpetas_creadas"] = resultado.get("carpetas_creadas_pendientes", [])
    if not pendientes:
        registro["deshecha"] = True
        registro["carpetas_borradas"] = []
        registro["fecha_deshecha"] = datetime.now().isoformat(timespec="seconds")
    actualizar(registro)
