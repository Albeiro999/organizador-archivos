"""Interfaz de línea de comandos (comando ``ordenar``)."""

from __future__ import annotations

import argparse
import os
import sys
from collections import OrderedDict
from pathlib import Path
from typing import Any, Dict, List, Optional

from . import __version__, categorias, historial, nucleo

_TRADUCCIONES = (
    ("the following arguments are required:", "faltan argumentos obligatorios:"),
    ("unrecognized arguments:", "argumentos no reconocidos:"),
    ("expected one argument", "se esperaba un valor"),
    ("invalid choice:", "valor inválido:"),
    ("choose from", "opciones válidas:"),
    ("not allowed with argument", "no se puede usar junto con"),
    ("ambiguous option:", "opción ambigua:"),
    ("argument ", "argumento "),
)


class _Formato(argparse.RawDescriptionHelpFormatter):
    def add_usage(self, usage, actions, groups, prefix=None):
        if prefix is None:
            prefix = "uso: "
        return super().add_usage(usage, actions, groups, prefix)


class _Parser(argparse.ArgumentParser):
    """ArgumentParser en español que sale con código 1 ante errores de uso."""

    def __init__(self, *args: Any, **kwargs: Any) -> None:
        kwargs.setdefault("formatter_class", _Formato)
        kwargs["add_help"] = False
        super().__init__(*args, **kwargs)
        self._positionals.title = "argumentos"
        self._optionals.title = "opciones"
        self.add_argument("-h", "--help", action="help", default=argparse.SUPPRESS,
                          help="Muestra esta ayuda y termina.")

    def error(self, message: str) -> None:  # type: ignore[override]
        for en, es in _TRADUCCIONES:
            message = message.replace(en, es)
        self.print_usage(sys.stderr)
        self.exit(1, f"{self.prog}: error: {message}\n")


EPILOGO = """\
otros comandos:
  ordenar deshacer [--ultimo | ID]   revierte la última operación (o la indicada)
  ordenar historial                  lista las operaciones aplicadas
  ordenar gui                        abre la interfaz con ventanas

ejemplos:
  ordenar ~/Descargas                      vista previa (no mueve nada)
  ordenar ~/Descargas --aplicar            ordena por tipo
  ordenar ~/Descargas --por fecha --aplicar
  ordenar ~/Descargas --recursivo --excluir "*.tmp" --aplicar

Si tu carpeta se llama 'deshacer', 'historial' o 'gui', escribila como ./NOMBRE.
"""


def _parser_ordenar() -> _Parser:
    p = _Parser(
        prog="ordenar",
        description=("Ordena los archivos de una o más carpetas moviéndolos a subcarpetas "
                     "por categoría. Por defecto solo muestra una vista previa."),
        epilog=EPILOGO,
    )
    p.add_argument("carpetas", nargs="*", metavar="CARPETA", help="Carpeta(s) a ordenar.")
    p.add_argument("--aplicar", action="store_true",
                   help="Ejecuta los movimientos (sin esto solo hay vista previa).")
    p.add_argument("--por", choices=nucleo.MODOS, default="tipo",
                   help="Criterio: tipo (Categoría), fecha (AAAA/MM-NombreMes) o "
                        "tipo-fecha (Categoría/AAAA). Por defecto: tipo.")
    p.add_argument("--recursivo", action="store_true",
                   help="También toma archivos de las subcarpetas y borra las que queden vacías.")
    p.add_argument("--incluir-ocultos", action="store_true",
                   help="Incluye archivos y carpetas que empiezan con '.'.")
    p.add_argument("--excluir", action="append", default=[], metavar="PATRON",
                   help="Ignora nombres que coincidan con el patrón (fnmatch). Se puede repetir.")
    p.add_argument("--version", action="version", version=f"ordenar {__version__}",
                   help="Muestra la versión.")
    return p


def _parser_deshacer() -> _Parser:
    p = _Parser(prog="ordenar deshacer",
                description="Revierte una operación aplicada, devolviendo cada archivo a su lugar original.")
    g = p.add_mutually_exclusive_group()
    g.add_argument("--ultimo", action="store_true", help="Revierte la última operación (por defecto).")
    g.add_argument("id", nargs="?", metavar="ID", help="ID (o prefijo único) de la operación.")
    return p


def _parser_historial() -> _Parser:
    return _Parser(prog="ordenar historial", description="Lista las operaciones aplicadas.")


def _cmd_gui() -> int:
    try:
        from . import gui
    except ImportError:
        _err("Error: esta instalación de Python no incluye tkinter, así que no se puede "
             "abrir la interfaz con ventanas. Usá la versión de terminal (ordenar --help).")
        return 1
    return gui.main()


def _configurar_salida() -> None:
    for flujo in (sys.stdout, sys.stderr):
        try:
            flujo.reconfigure(errors="backslashreplace")  # nombres de archivo raros
        except (AttributeError, ValueError):
            pass


def _err(texto: str) -> None:
    print(texto, file=sys.stderr)


def _relativo(ruta: Path, base: Optional[Path]) -> str:
    try:
        return str(ruta.relative_to(base)) if base else str(ruta)
    except ValueError:
        return str(ruta)


def _plural(n: int, singular: str, plural: str) -> str:
    return f"{n} {singular if n == 1 else plural}"


def _mostrar_vista_previa(plan: nucleo.Plan) -> None:
    print(f"Carpeta: {plan.raiz}")
    if not plan:
        print("  No hay archivos para mover.")
    grupos: "OrderedDict[str, List[nucleo.Movimiento]]" = OrderedDict(
        (c, []) for c in categorias.nombres_de_categorias())
    for m in plan:
        grupos.setdefault(m.categoria, []).append(m)
    for cat, movs in grupos.items():
        if not movs:
            continue
        print(f"  {cat} ({_plural(len(movs), 'archivo', 'archivos')})")
        for m in movs:
            print(f"    {_relativo(m.origen, plan.raiz)}  ->  {_relativo(m.destino, plan.raiz)}")
    if plan:
        print(f"  Total: {_plural(len(plan), 'archivo', 'archivos')} para mover.")


def _mostrar_avisos(avisos: List[str]) -> None:
    for a in avisos:
        print(f"  Aviso: {a}")


def _mostrar_registro(registro: Dict[str, Any], raiz: Optional[Path]) -> None:
    n = len(registro["movimientos"])
    print(f"Carpeta: {raiz}")
    print(f"  Se movieron {_plural(n, 'archivo', 'archivos')}.")
    if registro["carpetas_borradas"]:
        print(f"  Se borraron {_plural(len(registro['carpetas_borradas']), 'carpeta vacía', 'carpetas vacías')}.")
    if registro["fallos"]:
        print(f"  No se pudieron mover {_plural(len(registro['fallos']), 'archivo', 'archivos')}:")
        for f in registro["fallos"]:
            print(f"    {f['origen']}: {f['error']}")
    if registro["id"]:
        print(f"  ID de la operación: {registro['id']}  (para revertir: ordenar deshacer {registro['id']})")


def _cmd_ordenar(args: argparse.Namespace) -> int:
    if not args.carpetas:
        _err("ordenar: error: indicá al menos una CARPETA (usá --help para ver la ayuda).")
        return 1
    opciones = nucleo.Opciones(recursivo=args.recursivo, incluir_ocultos=args.incluir_ocultos,
                               excluir=args.excluir)
    codigo = 0
    hubo_fallos = False
    vistas = set()
    for carpeta in args.carpetas:
        try:
            plan = nucleo.planificar(carpeta, args.por, opciones)
        except nucleo.CarpetaInvalida as e:
            _err(f"Error: {e}")
            codigo = 1
            continue
        clave = str(plan.raiz).casefold()
        if clave in vistas:
            continue
        vistas.add(clave)
        if args.aplicar:
            registro = nucleo.aplicar(plan)
            _mostrar_registro(registro, plan.raiz)
            _mostrar_avisos(plan.avisos)
            hubo_fallos = hubo_fallos or bool(registro["fallos"])
        else:
            _mostrar_vista_previa(plan)
            _mostrar_avisos(plan.avisos)
    if not args.aplicar and codigo == 0:
        print("\nEsto fue solo una vista previa: no se movió ningún archivo.")
        print("Usá --aplicar para ejecutar los movimientos.")
    if codigo:
        return codigo
    return 2 if hubo_fallos else 0


def _cmd_deshacer(argv: List[str]) -> int:
    args = _parser_deshacer().parse_args(argv)
    try:
        if args.id:
            registro = historial.cargar(args.id)
            if registro.get("deshecha"):
                _err(f"Error: la operación {registro['id']} ya fue deshecha.")
                return 1
        else:
            registro = historial.ultimo()
            if registro is None:
                print("No hay operaciones para deshacer.")
                return 0
    except historial.HistorialError as e:
        _err(f"Error: {e}")
        return 1

    resultado = nucleo.deshacer(registro)
    historial.marcar_deshecho(registro, resultado)
    print(f"Operación {registro['id']}: se restauraron "
          f"{_plural(len(resultado['restaurados']), 'archivo', 'archivos')}.")
    if resultado["carpetas_recreadas"]:
        print(f"  Se recrearon {_plural(len(resultado['carpetas_recreadas']), 'carpeta', 'carpetas')}.")
    if resultado["carpetas_borradas"]:
        print(f"  Se borraron {_plural(len(resultado['carpetas_borradas']), 'carpeta vacía', 'carpetas vacías')}.")
    for s in resultado["saltados"]:
        print(f"  Aviso: se saltó '{s['origen']}' ({s['motivo']}).")
    for f in resultado["fallos"]:
        print(f"  Error: {f['origen']}: {f['error']}")
    return 2 if resultado["fallos"] else 0


def _cmd_historial(argv: List[str]) -> int:
    _parser_historial().parse_args(argv)
    registros = historial.listar()
    if not registros:
        print("El historial está vacío.")
        return 0
    for r in registros:
        estado = "deshecha" if r.get("deshecha") else "aplicada"
        n = len(r.get("movimientos", []))
        print(f"{r['id']}  {r.get('fecha', '')}  {estado:<8}  "
              f"{_plural(n, 'archivo', 'archivos'):<12}  {r.get('raiz') or ''}")
    return 0


def _modo_interactivo() -> int:
    """Asistente paso a paso: se usa al abrir el programa sin argumentos (doble clic)."""
    print("Organizador de archivos")
    print("Ordena una carpeta moviendo cada archivo a una subcarpeta según su tipo.")
    print("Primero vas a ver una vista previa; no se mueve nada sin tu confirmación.\n")
    codigo = 0
    try:
        while True:
            texto = input("Carpeta a ordenar (podés arrastrarla acá; Enter para salir): ")
            texto = texto.strip().strip('"').strip("'")
            if not texto:
                break
            if texto.lower() == "deshacer":
                codigo = main(["deshacer"])
                print()
                continue
            carpeta = os.path.expanduser(texto)
            codigo = main([carpeta])
            if codigo == 0:
                plan = nucleo.planificar(Path(carpeta), "tipo")
                if len(plan) and input("\n¿Mover estos archivos? (s/n): ").strip().lower() in ("s", "si", "sí"):
                    codigo = main([carpeta, "--aplicar"])
                    print("Si te arrepentís, escribí 'deshacer' como carpeta.")
            print()
    except (EOFError, KeyboardInterrupt):
        print()
    return codigo


def main(argv: Optional[List[str]] = None) -> int:
    """Punto de entrada. Códigos: 0 ok, 1 error de uso/carpeta inválida, 2 fallos al mover."""
    interactivo = argv is None and len(sys.argv) <= 1 and sys.stdin is not None and sys.stdin.isatty()
    argv = list(sys.argv[1:] if argv is None else argv)
    _configurar_salida()
    if interactivo:
        return _modo_interactivo()
    try:
        if argv and argv[0] == "deshacer":
            return _cmd_deshacer(argv[1:])
        if argv and argv[0] == "gui" and len(argv) == 1:
            return _cmd_gui()
        if argv and argv[0] == "historial":
            return _cmd_historial(argv[1:])
        return _cmd_ordenar(_parser_ordenar().parse_args(argv))
    except SystemExit as e:  # argparse (--help, errores de uso)
        return e.code if isinstance(e.code, int) else (0 if e.code is None else 1)
    except KeyboardInterrupt:
        _err("\nInterrumpido. Lo ya movido quedó registrado en el historial.")
        return 1


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
