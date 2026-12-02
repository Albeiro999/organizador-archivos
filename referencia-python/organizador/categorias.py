"""Categorías de archivos y sus extensiones.

Las extensiones se escriben en minúsculas y con el punto inicial. La
comparación es siempre insensible a mayúsculas. Se soportan extensiones
dobles como ``.tar.gz``.
"""

from __future__ import annotations

import os
from typing import Dict, List, Tuple

OTROS = "Otros"

CATEGORIAS: Dict[str, List[str]] = {
    "Imágenes": [
        ".jpg", ".jpeg", ".jpe", ".jfif", ".png", ".apng", ".gif", ".bmp", ".tif",
        ".tiff", ".webp", ".heic", ".heif", ".avif", ".svg", ".ico", ".icns", ".tga",
        ".jxl", ".raw", ".cr2", ".cr3", ".nef", ".arw", ".dng", ".orf", ".rw2", ".raf",
    ],
    "Documentos": [
        ".doc", ".docx", ".docm", ".dot", ".dotx", ".odt", ".ott", ".rtf", ".txt",
        ".md", ".markdown", ".rst", ".tex", ".pages", ".wps", ".wpd", ".log",
    ],
    "Hojas de cálculo": [
        ".xls", ".xlsx", ".xlsm", ".xlsb", ".xlt", ".xltx", ".ods", ".csv", ".tsv",
        ".numbers",
    ],
    "Presentaciones": [
        ".ppt", ".pptx", ".pptm", ".pps", ".ppsx", ".pot", ".potx", ".odp", ".key",
    ],
    "PDF": [".pdf"],
    "Videos": [
        ".mp4", ".mkv", ".avi", ".mov", ".wmv", ".flv", ".webm", ".m4v", ".mpg",
        ".mpeg", ".3gp", ".ogv", ".mts", ".m2ts", ".vob", ".divx",
    ],
    "Música": [
        ".mp3", ".wav", ".flac", ".aac", ".ogg", ".oga", ".m4a", ".wma", ".opus",
        ".aiff", ".aif", ".mid", ".midi", ".amr", ".ape", ".mka",
    ],
    "Comprimidos": [
        ".zip", ".rar", ".7z", ".tar", ".gz", ".bz2", ".xz", ".zst", ".tgz", ".tbz2",
        ".txz", ".lz", ".lzma", ".cab", ".z", ".arj",
        ".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst", ".tar.lz", ".tar.lzma", ".tar.z",
    ],
    "Programas e instaladores": [
        ".exe", ".msi", ".msix", ".appx", ".dmg", ".pkg", ".deb", ".rpm", ".apk",
        ".ipa", ".appimage", ".iso", ".img", ".run", ".snap", ".flatpak", ".jar",
    ],
    "Código": [
        ".py", ".pyw", ".ipynb", ".js", ".mjs", ".cjs", ".jsx", ".ts", ".tsx", ".java",
        ".c", ".h", ".cpp", ".cc", ".cxx", ".hpp", ".cs", ".go", ".rs", ".rb", ".php",
        ".swift", ".kt", ".kts", ".scala", ".sh", ".bash", ".zsh", ".ps1", ".bat",
        ".cmd", ".sql", ".html", ".htm", ".css", ".scss", ".sass", ".less", ".json",
        ".xml", ".yml", ".yaml", ".toml", ".ini", ".cfg", ".conf", ".lua", ".pl", ".r",
        ".dart", ".vue", ".svelte", ".asm", ".gradle",
    ],
    "Fuentes": [".ttf", ".otf", ".woff", ".woff2", ".eot", ".fon", ".fnt", ".pfb"],
    "Libros electrónicos": [
        ".epub", ".mobi", ".azw", ".azw3", ".fb2", ".djvu", ".cbz", ".cbr", ".lit",
    ],
    "Diseño": [
        ".psd", ".psb", ".ai", ".eps", ".indd", ".idml", ".xd", ".fig", ".sketch",
        ".afdesign", ".afphoto", ".cdr", ".xcf", ".kra", ".blend", ".fbx", ".obj",
        ".stl", ".3ds", ".dwg", ".dxf", ".skp",
    ],
    OTROS: [],
}

# extensión -> categoría
_INDICE: Dict[str, str] = {}
for _cat, _exts in CATEGORIAS.items():
    for _ext in _exts:
        if _ext in _INDICE:  # pragma: no cover - protección contra errores de edición
            raise ValueError(f"Extensión duplicada en categorías: {_ext}")
        _INDICE[_ext] = _cat

# Extensiones dobles, de la más larga a la más corta.
_COMPUESTAS: Tuple[str, ...] = tuple(
    sorted((e for e in _INDICE if e.count(".") > 1), key=len, reverse=True)
)


def separar_extension(nombre: str) -> Tuple[str, str]:
    """Separa ``nombre`` en (base, extensión) respetando extensiones dobles.

    ``"a.tar.gz"`` -> ``("a", ".tar.gz")``; ``"foto.JPG"`` -> ``("foto", ".JPG")``.
    La extensión conserva sus mayúsculas originales.
    """
    bajo = nombre.lower()
    for ext in _COMPUESTAS:
        if bajo.endswith(ext) and len(nombre) > len(ext):
            return nombre[: -len(ext)], nombre[-len(ext):]
    return os.path.splitext(nombre)


def categoria_de(nombre: str) -> str:
    """Devuelve la categoría de un archivo según su nombre (``Otros`` si no se conoce)."""
    _, ext = separar_extension(nombre)
    return _INDICE.get(ext.lower(), OTROS)


def nombres_de_categorias() -> List[str]:
    """Lista de los nombres de todas las categorías."""
    return list(CATEGORIAS)
