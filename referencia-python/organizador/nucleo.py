"""Lógica pura del organizador: planificar, aplicar y deshacer.

Este módulo no imprime nada: devuelve estructuras de datos para que la
interfaz (``cli``) decida cómo mostrarlas.
"""

from __future__ import annotations

import fnmatch
import os
import re
import shutil
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path, PurePath, PureWindowsPath
from typing import Any, Dict, Iterable, List, Optional, Sequence, Set

from . import categorias, historial

MODOS = ("tipo", "fecha", "tipo-fecha")

MESES = (
    "Enero", "Febrero", "Marzo", "Abril", "Mayo", "Junio", "Julio", "Agosto",
    "Septiembre", "Octubre", "Noviembre", "Diciembre",
)

MARCAS_DE_PROYECTO = (".git", "node_modules")

_DIRS_SISTEMA_POSIX = (
    "/etc", "/usr", "/bin", "/sbin", "/lib", "/lib32", "/lib64", "/libx32", "/boot",
    "/dev", "/proc", "/sys", "/run", "/System", "/Library", "/Applications",
    "/private/etc", "/var/lib", "/var/log", "/var/run",
)
_DIRS_SISTEMA_WINDOWS = (
    "windows", "program files", "program files (x86)", "programdata",
    "$recycle.bin", "system volume information",
)


class CarpetaInvalida(ValueError):
    """La carpeta indicada no se puede organizar (con el motivo en el mensaje)."""


@dataclass
class Movimiento:
    """Un movimiento planificado de ``origen`` a ``destino``."""

    origen: Path
    destino: Path
    categoria: str = ""


@dataclass
class Opciones:
    """Opciones de planificación."""

    recursivo: bool = False
    incluir_ocultos: bool = False
    excluir: Sequence[str] = field(default_factory=tuple)


class Plan(list):
    """Lista de ``Movimiento`` con información adicional (raíz, modo, avisos)."""

    def __init__(self, iterable: Iterable[Movimiento] = (), raiz: Optional[Path] = None,
                 modo: str = "tipo", recursivo: bool = False) -> None:
        super().__init__(iterable)
        self.raiz = raiz
        self.modo = modo
        self.recursivo = recursivo
        self.avisos: List[str] = []


# ---------------------------------------------------------------- validación

def _norm(ruta: Any) -> str:
    return os.path.normcase(str(ruta)).casefold()


def motivo_rechazo(ruta: PurePath, home: Optional[PurePath] = None) -> Optional[str]:
    """Devuelve el motivo por el que ``ruta`` no se debe organizar, o ``None``.

    Función pura (no toca el disco): sirve tanto para rutas POSIX como Windows.
    """
    if ruta.parent == ruta:
        return f"'{ruta}' es la raíz del sistema; no se puede organizar."
    if home is not None and _norm(ruta) == _norm(home):
        return (f"'{ruta}' es tu carpeta personal; indicá una subcarpeta "
                "(por ejemplo Descargas o Documentos).")
    if isinstance(ruta, PureWindowsPath):
        partes = [p.casefold() for p in ruta.parts]
        if len(partes) >= 2 and partes[1] in _DIRS_SISTEMA_WINDOWS:
            return f"'{ruta}' es una carpeta del sistema; no se puede organizar."
    else:
        cf = str(ruta).casefold()
        for d in _DIRS_SISTEMA_POSIX:
            dcf = d.casefold()
            if cf == dcf or cf.startswith(dcf + "/"):
                return f"'{ruta}' es una carpeta del sistema; no se puede organizar."
    return None


def validar_carpeta(carpeta: Any) -> Path:
    """Valida y devuelve la ruta absoluta (resuelta) de la carpeta a organizar."""
    ruta = Path(os.path.expanduser(str(carpeta)))
    if not os.path.lexists(ruta):
        raise CarpetaInvalida(f"La carpeta '{carpeta}' no existe.")
    try:
        resuelta = ruta.resolve()
    except (OSError, RuntimeError) as e:
        raise CarpetaInvalida(f"No se pudo resolver la carpeta '{carpeta}': {e}")
    if not resuelta.is_dir():
        raise CarpetaInvalida(f"'{carpeta}' no es una carpeta.")
    try:
        home: Optional[Path] = Path.home().resolve()
    except (OSError, RuntimeError):
        home = None
    motivo = motivo_rechazo(resuelta, home)
    if motivo:
        raise CarpetaInvalida(motivo)
    return resuelta


# ------------------------------------------------------------- planificación

def _es_proyecto(directorio: str) -> bool:
    return any(os.path.lexists(os.path.join(directorio, m)) for m in MARCAS_DE_PROYECTO)


def _subruta(categoria: str, mtime: float, modo: str) -> Path:
    f = datetime.fromtimestamp(mtime)
    if modo == "tipo":
        return Path(categoria)
    if modo == "fecha":
        return Path(f"{f.year:04d}") / f"{f.month:02d}-{MESES[f.month - 1]}"
    if modo == "tipo-fecha":
        return Path(categoria) / f"{f.year:04d}"
    raise ValueError(f"Modo desconocido: {modo!r}")


def _nombre_libre(directorio: Path, nombre: str, reservados: Set[str]) -> Path:
    """Primer ``nombre``, ``nombre (1).ext``, ... que no exista ni esté reservado."""
    base, ext = categorias.separar_extension(nombre)
    candidato = directorio / nombre
    n = 0
    while os.path.lexists(candidato) or _norm(candidato) in reservados:
        n += 1
        candidato = directorio / f"{base} ({n}){ext}"
    return candidato


def _recolectar(raiz: Path, modo: str, opciones: Opciones, plan: Plan) -> List[Path]:
    """Archivos regulares candidatos (sin symlinks), en orden determinista."""
    omitir_raiz: Set[str] = set(categorias.nombres_de_categorias())
    archivos: List[Path] = []
    patrones = list(opciones.excluir or ())

    def excluido(nombre: str) -> bool:
        return any(fnmatch.fnmatch(nombre, p) for p in patrones)

    def visitar(directorio: str, es_raiz: bool) -> None:
        try:
            with os.scandir(directorio) as it:
                entradas = sorted(it, key=lambda e: e.name)
        except OSError as e:
            plan.avisos.append(f"No se pudo leer '{directorio}': {e.strerror or e}")
            return
        for e in entradas:
            nombre = e.name
            if nombre.startswith(".") and not opciones.incluir_ocultos:
                continue
            if excluido(nombre):
                continue
            try:
                if e.is_symlink():
                    continue
                if e.is_file(follow_symlinks=False):
                    archivos.append(Path(e.path))
                    continue
                if not (opciones.recursivo and e.is_dir(follow_symlinks=False)):
                    continue
            except OSError:
                continue
            # Subcarpeta, solo en modo recursivo.
            if es_raiz and (nombre in omitir_raiz
                            or (modo == "fecha" and re.fullmatch(r"\d{4}", nombre))):
                continue  # ya es una carpeta de destino de esta raíz
            if nombre in MARCAS_DE_PROYECTO or _es_proyecto(e.path):
                plan.avisos.append(
                    f"Se salteó '{e.path}': parece un proyecto "
                    f"(contiene {' o '.join(MARCAS_DE_PROYECTO)}).")
                continue
            visitar(e.path, False)

    visitar(str(raiz), True)
    return archivos


def planificar(carpeta: Any, modo: str = "tipo", opciones: Optional[Opciones] = None) -> Plan:
    """Calcula (sin tocar nada) los movimientos necesarios para ordenar ``carpeta``.

    Lanza ``CarpetaInvalida`` si la carpeta no es válida o no es segura.
    """
    if modo not in MODOS:
        raise ValueError(f"Modo desconocido: {modo!r} (opciones: {', '.join(MODOS)})")
    opciones = opciones or Opciones()
    raiz = validar_carpeta(carpeta)
    if opciones.recursivo and _es_proyecto(str(raiz)):
        raise CarpetaInvalida(
            f"'{raiz}' parece un proyecto (contiene {' o '.join(MARCAS_DE_PROYECTO)}); "
            "no se organiza con --recursivo.")

    plan = Plan(raiz=raiz, modo=modo, recursivo=opciones.recursivo)
    reservados: Set[str] = set()
    for archivo in _recolectar(raiz, modo, opciones, plan):
        try:
            mtime = archivo.lstat().st_mtime
        except OSError as e:
            plan.avisos.append(f"No se pudo leer '{archivo}': {e.strerror or e}")
            continue
        cat = categorias.categoria_de(archivo.name)
        carpeta_destino = raiz / _subruta(cat, mtime, modo)
        if _norm(archivo.parent) == _norm(carpeta_destino):
            continue  # ya está donde corresponde (idempotencia)
        destino = _nombre_libre(carpeta_destino, archivo.name, reservados)
        reservados.add(_norm(destino))
        plan.append(Movimiento(archivo, destino, cat))
    return plan


# ----------------------------------------------------------------- aplicación

def _crear_dirs(directorio: Path, creadas: List[str]) -> None:
    """Crea ``directorio`` y anota en ``creadas`` cada carpeta realmente creada."""
    faltantes: List[Path] = []
    actual = directorio
    while not os.path.lexists(actual) and actual.parent != actual:
        faltantes.append(actual)
        actual = actual.parent
    for d in reversed(faltantes):
        os.mkdir(d)
        creadas.append(str(d))


def _quitar_vacias(rutas: Iterable[str]) -> List[str]:
    """Intenta ``rmdir`` (solo funciona si está vacía), de la más profunda a la más alta.

    Devuelve las que se eliminaron. Nunca borra archivos.
    """
    quitadas: List[str] = []
    for r in sorted(set(rutas), key=lambda x: len(Path(x).parts), reverse=True):
        try:
            if os.path.islink(r) or not os.path.isdir(r):
                continue
            os.rmdir(r)
            quitadas.append(r)
        except OSError:
            continue
    return quitadas


def aplicar(plan: Sequence[Movimiento], guardar: bool = True) -> Dict[str, Any]:
    """Ejecuta el plan y devuelve el registro de la operación.

    - Nunca sobrescribe: si el destino apareció mientras tanto, usa ``nombre (n).ext``.
    - Si un movimiento falla, sigue con el resto y lo anota en ``fallos``.
    - Solo lo realmente movido queda en ``movimientos`` (y en el historial).
    """
    raiz = getattr(plan, "raiz", None)
    registro: Dict[str, Any] = {
        "id": None,
        "fecha": datetime.now().isoformat(timespec="seconds"),
        "raiz": str(raiz) if raiz else None,
        "modo": getattr(plan, "modo", None),
        "recursivo": bool(getattr(plan, "recursivo", False)),
        "movimientos": [],
        "carpetas_creadas": [],
        "carpetas_borradas": [],
        "fallos": [],
        "avisos": list(getattr(plan, "avisos", [])),
        "deshecha": False,
    }
    try:
        for m in plan:
            _mover(m, registro)
        # Carpetas de destino creadas que quedaron vacías (por movimientos fallidos).
        quitadas = set(_quitar_vacias(registro["carpetas_creadas"]))
        registro["carpetas_creadas"] = [c for c in registro["carpetas_creadas"] if c not in quitadas]
        if registro["recursivo"] and raiz is not None:
            _limpiar_subcarpetas(Path(raiz), registro)
    finally:
        if guardar and registro["movimientos"]:
            historial.guardar(registro)
    return registro


def _mover(m: Movimiento, registro: Dict[str, Any]) -> None:
    origen, destino = Path(m.origen), Path(m.destino)
    try:
        if os.path.islink(origen) or not os.path.isfile(origen):
            raise OSError("el archivo ya no existe o no es un archivo regular")
        _crear_dirs(destino.parent, registro["carpetas_creadas"])
        if os.path.lexists(destino):  # apareció algo en el destino: no pisar
            destino = _nombre_libre(destino.parent, origen.name, set())
        shutil.move(str(origen), str(destino))
        registro["movimientos"].append({"origen": str(origen), "destino": str(destino)})
    except (OSError, shutil.Error) as e:
        registro["fallos"].append({"origen": str(origen), "error": str(getattr(e, "strerror", None) or e)})


def _limpiar_subcarpetas(raiz: Path, registro: Dict[str, Any]) -> None:
    """Borra (``rmdir``) las subcarpetas de origen que quedaron vacías tras mover."""
    candidatas: Set[str] = set()
    for mov in registro["movimientos"]:
        padre = Path(mov["origen"]).parent
        while padre != raiz and raiz in padre.parents:
            candidatas.add(str(padre))
            padre = padre.parent
    registro["carpetas_borradas"] = _quitar_vacias(candidatas)


# -------------------------------------------------------------------- deshacer

def deshacer(registro: Dict[str, Any]) -> Dict[str, Any]:
    """Revierte una operación: cada archivo vuelve a su ruta original exacta.

    Si la ruta original está ocupada no se pisa nada: se salta y se informa.
    Devuelve un dict con ``restaurados``, ``saltados``, ``fallos``,
    ``carpetas_recreadas``, ``carpetas_borradas``, ``pendientes`` (movimientos
    que se pueden reintentar) y ``carpetas_creadas_pendientes``.
    """
    res: Dict[str, Any] = {
        "restaurados": [], "saltados": [], "fallos": [], "carpetas_recreadas": [],
        "carpetas_borradas": [], "pendientes": [], "carpetas_creadas_pendientes": [],
    }
    # Recrear subcarpetas que se habían eliminado (la más alta primero).
    for d in sorted(registro.get("carpetas_borradas", []), key=lambda x: len(Path(x).parts)):
        try:
            _crear_dirs(Path(d), res["carpetas_recreadas"])
        except OSError as e:
            res["fallos"].append({"origen": d, "destino": d,
                                  "error": f"no se pudo recrear la carpeta: {e.strerror or e}"})

    for mov in reversed(registro.get("movimientos", [])):
        origen, destino = Path(mov["origen"]), Path(mov["destino"])
        if not os.path.lexists(destino):
            res["saltados"].append({**mov, "motivo": "el archivo ya no está en la carpeta de destino"})
            continue
        if os.path.islink(destino) or not os.path.isfile(destino):
            res["saltados"].append({**mov, "motivo": "el destino ya no es un archivo regular"})
            continue
        if os.path.lexists(origen):
            res["saltados"].append({**mov, "motivo": "la ruta original está ocupada"})
            res["pendientes"].append(mov)
            continue
        try:
            _crear_dirs(origen.parent, res["carpetas_recreadas"])
            shutil.move(str(destino), str(origen))
            res["restaurados"].append(mov)
        except (OSError, shutil.Error) as e:
            res["fallos"].append({**mov, "error": str(getattr(e, "strerror", None) or e)})
            res["pendientes"].append(mov)
    res["pendientes"].reverse()

    creadas = list(registro.get("carpetas_creadas", []))
    quitadas = _quitar_vacias(creadas)
    res["carpetas_borradas"] = quitadas
    res["carpetas_creadas_pendientes"] = [c for c in creadas if c not in set(quitadas)]
    return res
