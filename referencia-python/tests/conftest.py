import os
import time

import pytest


@pytest.fixture(autouse=True)
def historial_aislado(tmp_path_factory, monkeypatch):
    """Cada test usa su propio historial; nunca toca ~/.organizador."""
    destino = tmp_path_factory.mktemp("org_home")
    monkeypatch.setenv("ORGANIZADOR_HOME", str(destino))
    return destino


@pytest.fixture
def carpeta(tmp_path):
    c = tmp_path / "trabajo"
    c.mkdir()
    return c


def crear(ruta, contenido="x", mtime=None):
    ruta.parent.mkdir(parents=True, exist_ok=True)
    ruta.write_text(contenido, encoding="utf-8")
    if mtime is not None:
        os.utime(ruta, (mtime, mtime))
    return ruta


def ts(anio, mes, dia=15):
    return time.mktime((anio, mes, dia, 12, 0, 0, 0, 0, -1))


@pytest.fixture
def mk():
    return crear
