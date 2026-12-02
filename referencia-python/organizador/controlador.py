"""Capa de lógica de la interfaz gráfica (sin tkinter, así se puede testear sin pantalla).

Reutiliza ``nucleo`` e ``historial``: acá solo se arman estructuras de datos y
textos listos para mostrar.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence

from . import historial, nucleo

ETIQUETAS_MODO = (
    ("Tipo", "tipo"),
    ("Fecha", "fecha"),
    ("Tipo y año", "tipo-fecha"),
)


def plural(n: int, singular: str, plural_: str) -> str:
    return f"{n} {singular if n == 1 else plural_}"


class OperacionInvalida(Exception):
    """No se puede hacer lo pedido (por ejemplo, deshacer algo ya deshecho)."""


# ------------------------------------------------------------- planificación

@dataclass
class ResultadoPlanes:
    """Planes calculados para varias carpetas, más lo que salió mal."""

    planes: List[nucleo.Plan] = field(default_factory=list)
    errores: List[str] = field(default_factory=list)

    @property
    def total(self) -> int:
        return sum(len(p) for p in self.planes)

    @property
    def avisos(self) -> List[str]:
        return [a for p in self.planes for a in p.avisos]


def planificar_carpetas(carpetas: Sequence[Any], modo: str = "tipo",
                        opciones: Optional[nucleo.Opciones] = None) -> ResultadoPlanes:
    """Planifica cada carpeta. Las inválidas van a ``errores``; las repetidas se ignoran."""
    res = ResultadoPlanes()
    vistas = set()
    for carpeta in carpetas:
        try:
            plan = nucleo.planificar(carpeta, modo, opciones)
        except nucleo.CarpetaInvalida as e:
            res.errores.append(str(e))
            continue
        clave = str(plan.raiz).casefold()
        if clave in vistas:
            continue
        vistas.add(clave)
        res.planes.append(plan)
    return res


# --------------------------------------------------------- árbol de vista previa

@dataclass
class Nodo:
    """Nodo del árbol de vista previa. ``tipo``: raiz, grupo o archivo."""

    tipo: str
    texto: str
    destino: str = ""
    hijos: List["Nodo"] = field(default_factory=list)


def _rel(ruta: Path, base: Optional[Path]) -> str:
    try:
        return ruta.relative_to(base).as_posix() if base else ruta.as_posix()
    except ValueError:
        return ruta.as_posix()


def construir_arbol(planes: Sequence[nucleo.Plan]) -> List[Nodo]:
    """Carpeta raíz -> carpeta de destino (con conteo) -> archivo (origen -> destino)."""
    arbol: List[Nodo] = []
    for plan in planes:
        raiz = Nodo("raiz", f"{plan.raiz}  ({plural(len(plan), 'archivo', 'archivos')})")
        grupos: Dict[str, Nodo] = {}
        for m in plan:
            destino_rel = _rel(Path(m.destino), plan.raiz)
            clave = _rel(Path(m.destino).parent, plan.raiz)
            grupo = grupos.get(clave)
            if grupo is None:
                grupo = grupos[clave] = Nodo("grupo", clave)
            grupo.hijos.append(Nodo("archivo", _rel(Path(m.origen), plan.raiz), destino_rel))
        for clave in sorted(grupos, key=str.casefold):
            g = grupos[clave]
            g.texto = f"{g.texto}  ({plural(len(g.hijos), 'archivo', 'archivos')})"
            raiz.hijos.append(g)
        arbol.append(raiz)
    return arbol


# ----------------------------------------------------------------- aplicación

@dataclass
class ResumenAplicacion:
    registros: List[Dict[str, Any]] = field(default_factory=list)
    errores: List[str] = field(default_factory=list)

    @property
    def movidos(self) -> int:
        return sum(len(r["movimientos"]) for r in self.registros)

    @property
    def fallos(self) -> List[Dict[str, Any]]:
        return [f for r in self.registros for f in r["fallos"]]

    def mensaje(self) -> str:
        texto = f"Se movieron {plural(self.movidos, 'archivo', 'archivos')}."
        if self.fallos:
            texto += f" No se pudieron mover {plural(len(self.fallos), 'archivo', 'archivos')}."
        return texto

    def detalles(self) -> List[str]:
        lineas = [f"No se pudo mover '{f['origen']}': {f['error']}" for f in self.fallos]
        lineas += self.errores
        return lineas


def aplicar_planes(planes: Sequence[nucleo.Plan]) -> ResumenAplicacion:
    """Aplica cada plan no vacío (quedan guardados en el historial)."""
    res = ResumenAplicacion()
    for plan in planes:
        if not len(plan):
            continue
        try:
            res.registros.append(nucleo.aplicar(plan))
        except OSError as e:
            res.errores.append(f"No se pudo ordenar '{plan.raiz}': {e.strerror or e}")
    return res


def planificar_y_aplicar(carpetas: Sequence[Any], modo: str,
                         opciones: Optional[nucleo.Opciones] = None):
    """Re-planifica en el momento y aplica: nunca se ejecuta un plan viejo."""
    planes = planificar_carpetas(carpetas, modo, opciones)
    return planes, aplicar_planes(planes.planes)


# -------------------------------------------------------------------- deshacer

@dataclass
class ResultadoDeshacer:
    id: str
    restaurados: int
    saltados: List[Dict[str, Any]]
    fallos: List[Dict[str, Any]]

    def mensaje(self) -> str:
        texto = f"Se restauraron {plural(self.restaurados, 'archivo', 'archivos')}"
        if self.saltados:
            texto += f"; se saltearon {len(self.saltados)}"
        if self.fallos:
            texto += f"; fallaron {len(self.fallos)}"
        return texto + "."

    def detalles(self) -> List[str]:
        lineas = [f"Se salteó '{s['origen']}' ({s['motivo']})." for s in self.saltados]
        lineas += [f"Error en '{f['origen']}': {f['error']}" for f in self.fallos]
        return lineas


def deshacer_registro(registro: Dict[str, Any]) -> ResultadoDeshacer:
    if registro.get("deshecha"):
        raise OperacionInvalida(f"La operación {registro['id']} ya fue deshecha.")
    resultado = nucleo.deshacer(registro)
    historial.marcar_deshecho(registro, resultado)
    return ResultadoDeshacer(registro["id"], len(resultado["restaurados"]),
                             resultado["saltados"], resultado["fallos"])


def deshacer_ultimo() -> Optional[ResultadoDeshacer]:
    """Revierte la última operación no deshecha; ``None`` si no hay ninguna."""
    registro = historial.ultimo()
    return deshacer_registro(registro) if registro else None


def deshacer_por_id(ident: str) -> ResultadoDeshacer:
    try:
        registro = historial.cargar(ident)
    except historial.HistorialError as e:
        raise OperacionInvalida(str(e))
    return deshacer_registro(registro)


# ------------------------------------------------------------------ historial

@dataclass
class FilaHistorial:
    id: str
    fecha: str
    carpeta: str
    cantidad: int
    estado: str


def _fecha_legible(iso: str) -> str:
    try:
        return datetime.fromisoformat(iso).strftime("%d/%m/%Y %H:%M")
    except (TypeError, ValueError):
        return iso or ""


def filas_historial() -> List[FilaHistorial]:
    """Operaciones del historial, la más nueva primero."""
    filas = []
    for r in reversed(historial.listar()):
        filas.append(FilaHistorial(
            id=r["id"],
            fecha=_fecha_legible(r.get("fecha", "")),
            carpeta=r.get("raiz") or "",
            cantidad=len(r.get("movimientos", [])),
            estado="Deshecha" if r.get("deshecha") else "Aplicada",
        ))
    return filas
