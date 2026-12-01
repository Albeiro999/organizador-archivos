import json

import pytest

from organizador import historial
from organizador.cli import main
from conftest import ts


def archivos(carpeta):
    return sorted(p.relative_to(carpeta).as_posix() for p in carpeta.rglob("*") if p.is_file())


def test_historial_directorio_por_variable(historial_aislado):
    assert historial.directorio_historial() == historial_aislado / "historial"


def test_historial_directorio_por_defecto(monkeypatch, tmp_path):
    monkeypatch.delenv("ORGANIZADOR_HOME", raising=False)
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.setenv("USERPROFILE", str(tmp_path))
    assert historial.directorio_historial() == tmp_path / ".organizador" / "historial"


def test_guardar_cargar_ultimo_prefijo():
    a = {"fecha": "2026-01-01T10:00:00", "movimientos": []}
    b = {"fecha": "2026-01-01T11:00:00", "movimientos": []}
    ia, ib = historial.guardar(a), historial.guardar(b)
    assert ia != ib
    assert historial.ultimo()["id"] == ib
    assert historial.cargar(ia)["id"] == ia
    # Prefijo más corto de ib que ia no comparte (los IDs pueden nacer en el mismo instante).
    prefijo = next(ib[:n] for n in range(1, len(ib) + 1) if not ia.startswith(ib[:n]))
    assert historial.cargar(prefijo)["id"] == ib  # prefijo único
    assert historial.cargar(ia)["fecha"] == a["fecha"]
    with pytest.raises(historial.HistorialError):
        historial.cargar("inexistente")


def test_historial_ignora_json_corrupto(historial_aislado):
    historial.guardar({"fecha": "x", "movimientos": []})
    (historial_aislado / "historial" / "roto.json").write_text("{no es json", encoding="utf-8")
    assert len(historial.listar()) == 1


def test_historial_es_json_valido(carpeta, mk, capsys):
    mk(carpeta / "a.jpg")
    assert main([str(carpeta), "--aplicar"]) == 0
    archivos_json = list(historial.directorio_historial().glob("*.json"))
    assert len(archivos_json) == 1
    dato = json.loads(archivos_json[0].read_text(encoding="utf-8"))
    assert dato["movimientos"][0]["origen"].endswith("a.jpg")


# ---------------------------------------------------------------------- CLI

def test_cli_vista_previa_por_defecto(carpeta, mk, capsys):
    mk(carpeta / "a.jpg")
    mk(carpeta / "b.jpg")
    mk(carpeta / "c.pdf")
    assert main([str(carpeta)]) == 0
    salida = capsys.readouterr().out
    assert "Imágenes (2 archivos)" in salida and "PDF (1 archivo)" in salida
    assert "--aplicar" in salida
    assert archivos(carpeta) == ["a.jpg", "b.jpg", "c.pdf"]
    assert historial.listar() == []


def test_cli_aplicar_y_deshacer_ultimo(carpeta, mk, capsys):
    mk(carpeta / "a.jpg")
    assert main([str(carpeta), "--aplicar"]) == 0
    assert archivos(carpeta) == ["Imágenes/a.jpg"]
    assert main(["historial"]) == 0
    assert "aplicada" in capsys.readouterr().out
    assert main(["deshacer", "--ultimo"]) == 0
    assert archivos(carpeta) == ["a.jpg"]
    assert not (carpeta / "Imágenes").exists()
    # Una segunda vez no hace nada más: la operación ya está deshecha.
    assert main(["deshacer"]) == 0
    assert "No hay operaciones" in capsys.readouterr().out.splitlines()[-1]
    assert main(["historial"]) == 0
    assert "deshecha" in capsys.readouterr().out


def test_cli_deshacer_por_id_elige_la_operacion(carpeta, mk, capsys):
    mk(carpeta / "a.jpg")
    main([str(carpeta), "--aplicar"])
    mk(carpeta / "b.pdf")
    main([str(carpeta), "--aplicar"])
    primero = historial.listar()[0]["id"]
    assert main(["deshacer", primero]) == 0
    assert archivos(carpeta) == ["PDF/b.pdf", "a.jpg"]
    assert main(["deshacer", primero]) == 1  # ya deshecha


def test_cli_deshacer_id_inexistente(capsys):
    assert main(["deshacer", "nope"]) == 1
    assert "Error" in capsys.readouterr().err


def test_cli_deshacer_parcial_permite_reintentar(carpeta, mk, capsys):
    mk(carpeta / "a.jpg", "orig")
    main([str(carpeta), "--aplicar"])
    mk(carpeta / "a.jpg", "ocupante")
    main(["deshacer"])
    assert "ocupada" in capsys.readouterr().out
    (carpeta / "a.jpg").rename(carpeta / "movido.txt")
    main(["deshacer"])
    assert (carpeta / "a.jpg").read_text() == "orig"
    assert not (carpeta / "Imágenes").exists()


def test_cli_carpeta_invalida_codigo_1(tmp_path, capsys):
    assert main([str(tmp_path / "no_existe")]) == 1
    assert "no existe" in capsys.readouterr().err


def test_cli_sin_argumentos_codigo_1(capsys):
    assert main([]) == 1


def test_cli_opcion_invalida_codigo_1(capsys):
    assert main(["--por", "color", "x"]) == 1


def test_cli_ayuda_codigo_0(capsys):
    assert main(["--help"]) == 0
    assert "--aplicar" in capsys.readouterr().out


def test_cli_varias_carpetas_y_una_invalida(carpeta, mk, tmp_path, capsys):
    mk(carpeta / "a.jpg")
    assert main([str(carpeta), str(tmp_path / "nada"), "--aplicar"]) == 1
    assert archivos(carpeta) == ["Imágenes/a.jpg"]


def test_cli_opciones_combinadas(carpeta, mk, capsys):
    mk(carpeta / "a.txt", mtime=ts(2020, 2))
    mk(carpeta / "s" / "b.txt", mtime=ts(2020, 2))
    mk(carpeta / "s" / "c.tmp", mtime=ts(2020, 2))
    mk(carpeta / ".h.txt")
    code = main([str(carpeta), "--recursivo", "--por", "fecha", "--excluir", "*.tmp", "--aplicar"])
    assert code == 0
    assert archivos(carpeta) == [".h.txt", "2020/02-Febrero/a.txt", "2020/02-Febrero/b.txt", "s/c.tmp"]


def test_cli_fallo_devuelve_2(carpeta, mk, monkeypatch, capsys):
    from organizador import nucleo
    mk(carpeta / "a.jpg")

    def falla(*a, **k):
        raise PermissionError(13, "Permiso denegado")

    monkeypatch.setattr(nucleo.shutil, "move", falla)
    assert main([str(carpeta), "--aplicar"]) == 2
    assert "Permiso denegado" in capsys.readouterr().out


def test_cli_avisa_proyectos_saltados(carpeta, mk, capsys):
    mk(carpeta / "p" / ".git" / "HEAD")
    mk(carpeta / "a.jpg")
    assert main([str(carpeta), "--recursivo"]) == 0
    assert "salte" in capsys.readouterr().out.lower()


def test_python_m_organizador_help():
    import subprocess
    import sys
    r = subprocess.run([sys.executable, "-m", "organizador", "--help"], capture_output=True, text=True)
    assert r.returncode == 0 and "ordenar" in r.stdout


def _interactivo(monkeypatch, respuestas):
    import sys

    from organizador import cli

    entradas = iter(respuestas)
    monkeypatch.setattr(sys, "argv", ["ordenar"])
    monkeypatch.setattr(sys.stdin, "isatty", lambda: True, raising=False)
    monkeypatch.setattr("builtins.input", lambda _="": next(entradas))
    return cli.main()


def test_interactivo_confirma_mueve_y_deshace(carpeta, mk, monkeypatch):
    mk(carpeta / "a.jpg")
    assert _interactivo(monkeypatch, [f'"{carpeta}"', "s", ""]) == 0
    assert (carpeta / "Imágenes" / "a.jpg").exists()
    assert _interactivo(monkeypatch, ["deshacer", ""]) == 0
    assert (carpeta / "a.jpg").exists()


def test_interactivo_sin_confirmar_no_mueve(carpeta, mk, monkeypatch):
    mk(carpeta / "a.jpg")
    assert _interactivo(monkeypatch, [str(carpeta), "n", ""]) == 0
    assert (carpeta / "a.jpg").exists()
    assert not (carpeta / "Imágenes").exists()
