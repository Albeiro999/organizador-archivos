import os
import sys
from pathlib import Path, PurePosixPath, PureWindowsPath

import pytest

from organizador import historial, nucleo
from organizador.nucleo import CarpetaInvalida, Opciones, aplicar, deshacer, planificar
from conftest import ts

necesita_symlink = pytest.mark.skipif(not hasattr(os, "symlink"), reason="sin symlinks")


def archivos(carpeta):
    return sorted(p.relative_to(carpeta).as_posix() for p in carpeta.rglob("*") if p.is_file())


# ------------------------------------------------------------------ básico

def test_vista_previa_no_toca_nada(carpeta, mk):
    mk(carpeta / "a.jpg")
    mk(carpeta / "b.pdf")
    antes = archivos(carpeta)
    plan = planificar(carpeta)
    assert len(plan) == 2
    assert archivos(carpeta) == antes
    assert historial.listar() == []


def test_modo_tipo(carpeta, mk):
    mk(carpeta / "a.jpg")
    mk(carpeta / "b.pdf")
    mk(carpeta / "c.zzz")
    aplicar(planificar(carpeta))
    assert archivos(carpeta) == ["Imágenes/a.jpg", "Otros/c.zzz", "PDF/b.pdf"]


def test_modo_fecha(carpeta, mk):
    mk(carpeta / "a.txt", mtime=ts(2023, 3))
    mk(carpeta / "b.txt", mtime=ts(2024, 12))
    aplicar(planificar(carpeta, "fecha"))
    assert archivos(carpeta) == ["2023/03-Marzo/a.txt", "2024/12-Diciembre/b.txt"]


def test_modo_tipo_fecha(carpeta, mk):
    mk(carpeta / "a.pdf", mtime=ts(2022, 1))
    mk(carpeta / "b.jpg", mtime=ts(2021, 6))
    aplicar(planificar(carpeta, "tipo-fecha"))
    assert archivos(carpeta) == ["Imágenes/2021/b.jpg", "PDF/2022/a.pdf"]


def test_modo_invalido(carpeta):
    with pytest.raises(ValueError):
        planificar(carpeta, "inexistente")


def test_no_recursivo_ignora_subcarpetas(carpeta, mk):
    mk(carpeta / "a.jpg")
    mk(carpeta / "sub" / "b.jpg")
    aplicar(planificar(carpeta))
    assert archivos(carpeta) == ["Imágenes/a.jpg", "sub/b.jpg"]


def test_recursivo_y_borra_vacias(carpeta, mk):
    mk(carpeta / "a.jpg")
    mk(carpeta / "sub" / "hondo" / "b.jpg")
    mk(carpeta / "sub" / "c.pdf")
    reg = aplicar(planificar(carpeta, opciones=Opciones(recursivo=True)))
    assert archivos(carpeta) == ["Imágenes/a.jpg", "Imágenes/b.jpg", "PDF/c.pdf"]
    assert not (carpeta / "sub").exists()
    assert len(reg["carpetas_borradas"]) == 2


def test_recursivo_no_borra_subcarpeta_con_contenido_no_movido(carpeta, mk):
    mk(carpeta / "sub" / "b.jpg")
    mk(carpeta / "sub" / ".oculto")
    aplicar(planificar(carpeta, opciones=Opciones(recursivo=True)))
    assert (carpeta / "sub" / ".oculto").exists()


def test_ocultos_ignorados_por_defecto(carpeta, mk):
    mk(carpeta / ".secreto.jpg")
    mk(carpeta / ".carpeta" / "x.jpg")
    mk(carpeta / "a.jpg")
    plan = planificar(carpeta, opciones=Opciones(recursivo=True))
    assert [m.origen.name for m in plan] == ["a.jpg"]


def test_incluir_ocultos(carpeta, mk):
    mk(carpeta / ".secreto.jpg")
    plan = planificar(carpeta, opciones=Opciones(incluir_ocultos=True))
    assert [m.origen.name for m in plan] == [".secreto.jpg"]


def test_excluir_patrones(carpeta, mk):
    mk(carpeta / "a.jpg")
    mk(carpeta / "b.tmp")
    mk(carpeta / "borrador_1.txt")
    plan = planificar(carpeta, opciones=Opciones(excluir=["*.tmp", "borrador*"]))
    assert [m.origen.name for m in plan] == ["a.jpg"]


def test_excluir_carpeta_en_recursivo(carpeta, mk):
    mk(carpeta / "dejar" / "a.jpg")
    mk(carpeta / "otra" / "b.jpg")
    plan = planificar(carpeta, opciones=Opciones(recursivo=True, excluir=["dejar"]))
    assert [m.origen.name for m in plan] == ["b.jpg"]


# ------------------------------------------- regla 1: nunca sobrescribir

def test_no_sobrescribe_destino_existente(carpeta, mk):
    mk(carpeta / "Imágenes" / "a.jpg", "viejo")
    mk(carpeta / "a.jpg", "nuevo")
    aplicar(planificar(carpeta))
    assert (carpeta / "Imágenes" / "a.jpg").read_text() == "viejo"
    assert (carpeta / "Imágenes" / "a (1).jpg").read_text() == "nuevo"


def test_colisiones_dentro_del_mismo_plan(carpeta, mk):
    mk(carpeta / "a.jpg", "0")
    mk(carpeta / "s1" / "a.jpg", "1")
    mk(carpeta / "s2" / "a.jpg", "2")
    plan = planificar(carpeta, opciones=Opciones(recursivo=True))
    destinos = [m.destino for m in plan]
    assert len(set(destinos)) == 3
    aplicar(plan)
    assert sorted(p.read_text() for p in (carpeta / "Imágenes").iterdir()) == ["0", "1", "2"]
    assert {p.name for p in (carpeta / "Imágenes").iterdir()} == {"a.jpg", "a (1).jpg", "a (2).jpg"}


def test_colision_extension_doble(carpeta, mk):
    mk(carpeta / "Comprimidos" / "b.tar.gz")
    mk(carpeta / "b.tar.gz")
    plan = planificar(carpeta)
    assert plan[0].destino.name == "b (1).tar.gz"


def test_colision_salta_numeros_ocupados(carpeta, mk):
    mk(carpeta / "PDF" / "x.pdf")
    mk(carpeta / "PDF" / "x (1).pdf")
    mk(carpeta / "x.pdf")
    assert planificar(carpeta)[0].destino.name == "x (2).pdf"


def test_aplicar_no_pisa_archivo_que_aparecio_tras_planificar(carpeta, mk):
    mk(carpeta / "a.jpg", "nuevo")
    plan = planificar(carpeta)
    mk(carpeta / "Imágenes" / "a.jpg", "intruso")
    reg = aplicar(plan)
    assert (carpeta / "Imágenes" / "a.jpg").read_text() == "intruso"
    assert (carpeta / "Imágenes" / "a (1).jpg").read_text() == "nuevo"
    assert reg["movimientos"][0]["destino"].endswith("a (1).jpg")


# ------------------------------------------------- regla 2: symlinks

@necesita_symlink
def test_ignora_symlinks(carpeta, mk, tmp_path):
    real = mk(tmp_path / "fuera" / "real.jpg")
    mk(carpeta / "a.jpg")
    try:
        os.symlink(real, carpeta / "enlace.jpg")
        os.symlink(tmp_path / "fuera", carpeta / "enlace_dir", target_is_directory=True)
    except OSError:
        pytest.skip("no se pueden crear symlinks")
    plan = planificar(carpeta, opciones=Opciones(recursivo=True))
    assert [m.origen.name for m in plan] == ["a.jpg"]
    aplicar(plan)
    assert (carpeta / "enlace.jpg").is_symlink()
    assert real.exists() and (tmp_path / "fuera" / "real.jpg").exists()


@necesita_symlink
def test_aplicar_no_mueve_symlink_aparecido_tras_planificar(carpeta, mk, tmp_path):
    a = mk(carpeta / "a.jpg")
    real = mk(tmp_path / "otro.jpg")
    plan = planificar(carpeta)
    a.unlink()
    try:
        os.symlink(real, a)
    except OSError:
        pytest.skip("no se pueden crear symlinks")
    reg = aplicar(plan)
    assert reg["movimientos"] == [] and len(reg["fallos"]) == 1
    assert a.is_symlink()


# ----------------------------------------------- regla 3: idempotencia

@pytest.mark.parametrize("modo", ["tipo", "fecha", "tipo-fecha"])
@pytest.mark.parametrize("recursivo", [False, True])
def test_idempotente(carpeta, mk, modo, recursivo):
    mk(carpeta / "a.jpg", mtime=ts(2020, 5))
    mk(carpeta / "b.pdf", mtime=ts(2021, 7))
    mk(carpeta / "c.zzz", mtime=ts(2021, 7))
    mk(carpeta / "sub" / "d.txt", mtime=ts(2019, 1))
    opciones = Opciones(recursivo=recursivo)
    aplicar(planificar(carpeta, modo, opciones))
    despues = archivos(carpeta)
    assert planificar(carpeta, modo, opciones) == []
    reg = aplicar(planificar(carpeta, modo, opciones))
    assert reg["movimientos"] == []
    assert archivos(carpeta) == despues


def test_archivo_ya_en_destino_no_se_mueve(carpeta, mk):
    mk(carpeta / "Imágenes" / "a.jpg")
    assert planificar(carpeta) == []


def test_recursivo_no_reprocesa_carpetas_de_categoria(carpeta, mk):
    mk(carpeta / "PDF" / "mal_ubicado.jpg")  # dentro de una carpeta de categoría: se respeta
    mk(carpeta / "x.jpg")
    plan = planificar(carpeta, opciones=Opciones(recursivo=True))
    assert [m.origen.name for m in plan] == ["x.jpg"]


# ---------------------------------------- regla 4: carpetas rechazadas

def test_rechaza_inexistente(tmp_path):
    with pytest.raises(CarpetaInvalida, match="no existe"):
        planificar(tmp_path / "nada")


def test_rechaza_archivo(carpeta, mk):
    f = mk(carpeta / "a.txt")
    with pytest.raises(CarpetaInvalida, match="no es una carpeta"):
        planificar(f)


def test_rechaza_raiz_posix():
    assert motivo("/") and "raíz" in motivo("/")


def motivo(ruta, home=None):
    p = PureWindowsPath(ruta) if ("\\" in ruta or ":" in ruta) else PurePosixPath(ruta)
    return nucleo.motivo_rechazo(p, home)


@pytest.mark.parametrize("ruta", ["C:\\", "c:/"])
def test_rechaza_raiz_windows(ruta):
    assert "raíz" in motivo(ruta)


@pytest.mark.parametrize("ruta", ["/etc", "/etc/ssl", "/usr", "/usr/local/bin", "/bin", "/System/Library", "/sbin"])
def test_rechaza_sistema_posix(ruta):
    assert "sistema" in motivo(ruta)


@pytest.mark.parametrize("ruta", [
    "C:\\Windows", "c:\\windows\\System32", "C:\\Program Files", "C:\\Program Files (x86)\\App",
])
def test_rechaza_sistema_windows(ruta):
    assert "sistema" in motivo(ruta)


@pytest.mark.parametrize("ruta", ["/home/ana/Descargas", "/tmp/x", "/usrdata", "C:\\Users\\ana\\Descargas", "D:\\Fotos"])
def test_acepta_rutas_normales(ruta):
    assert motivo(ruta) is None


def test_rechaza_raiz_real():
    with pytest.raises(CarpetaInvalida, match="raíz"):
        planificar(Path(Path.cwd().anchor))


@pytest.mark.skipif(sys.platform == "win32", reason="rutas POSIX")
def test_rechaza_etc_real():
    if not os.path.isdir("/etc"):
        pytest.skip("sin /etc")
    with pytest.raises(CarpetaInvalida, match="sistema"):
        planificar("/etc")


def test_rechaza_home_directo_pero_no_subcarpetas(tmp_path, monkeypatch, mk):
    home = tmp_path / "casa"
    (home / "Descargas").mkdir(parents=True)
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))
    with pytest.raises(CarpetaInvalida, match="personal"):
        planificar(home)
    mk(home / "Descargas" / "a.jpg")
    assert len(planificar(home / "Descargas")) == 1


@necesita_symlink
def test_rechaza_symlink_a_carpeta_prohibida(tmp_path, monkeypatch):
    home = tmp_path / "casa"
    home.mkdir()
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))
    try:
        os.symlink(home, tmp_path / "atajo", target_is_directory=True)
    except OSError:
        pytest.skip("no se pueden crear symlinks")
    with pytest.raises(CarpetaInvalida):
        planificar(tmp_path / "atajo")


def test_recursivo_saltea_proyectos_y_avisa(carpeta, mk):
    mk(carpeta / "a.jpg")
    mk(carpeta / "proyecto" / ".git" / "config")
    mk(carpeta / "proyecto" / "foto.jpg")
    mk(carpeta / "web" / "node_modules" / "x.js")
    mk(carpeta / "web" / "logo.png")
    mk(carpeta / "vendor" / "node_modules" / "y.js")
    plan = planificar(carpeta, opciones=Opciones(recursivo=True, incluir_ocultos=True))
    assert [m.origen.name for m in plan] == ["a.jpg"]
    assert len(plan.avisos) == 3
    assert any("proyecto" in a for a in plan.avisos)


def test_no_recursivo_no_mira_proyectos(carpeta, mk):
    mk(carpeta / "proyecto" / ".git" / "config")
    mk(carpeta / "a.jpg")
    plan = planificar(carpeta)
    assert len(plan) == 1 and plan.avisos == []


def test_recursivo_rechaza_raiz_que_es_proyecto(carpeta, mk):
    mk(carpeta / ".git" / "config")
    mk(carpeta / "a.jpg")
    with pytest.raises(CarpetaInvalida, match="proyecto"):
        planificar(carpeta, opciones=Opciones(recursivo=True))


# ---------------------------------------- regla 5: fallos a mitad

def test_fallo_a_mitad_sigue_y_registra_solo_lo_movido(carpeta, mk, monkeypatch):
    mk(carpeta / "a.jpg")
    mk(carpeta / "b.jpg")
    mk(carpeta / "c.jpg")
    plan = planificar(carpeta)
    real = nucleo.shutil.move

    def falla_con_b(src, dst, *a, **k):
        if os.path.basename(src) == "b.jpg":
            raise PermissionError(13, "Permiso denegado")
        return real(src, dst, *a, **k)

    monkeypatch.setattr(nucleo.shutil, "move", falla_con_b)
    reg = aplicar(plan)
    assert [os.path.basename(m["origen"]) for m in reg["movimientos"]] == ["a.jpg", "c.jpg"]
    assert len(reg["fallos"]) == 1 and reg["fallos"][0]["origen"].endswith("b.jpg")
    assert (carpeta / "b.jpg").exists()
    guardado = historial.cargar(reg["id"])
    assert len(guardado["movimientos"]) == 2
    assert all("b.jpg" not in m["origen"] for m in guardado["movimientos"])


def test_si_todo_falla_no_se_guarda_historial_ni_quedan_carpetas(carpeta, mk, monkeypatch):
    mk(carpeta / "a.jpg")
    plan = planificar(carpeta)

    def siempre_falla(*a, **k):
        raise OSError("archivo en uso")

    monkeypatch.setattr(nucleo.shutil, "move", siempre_falla)
    reg = aplicar(plan)
    assert reg["movimientos"] == [] and len(reg["fallos"]) == 1
    assert historial.listar() == []
    assert not (carpeta / "Imágenes").exists()


def test_origen_desaparecido_es_fallo(carpeta, mk):
    a = mk(carpeta / "a.jpg")
    mk(carpeta / "b.jpg")
    plan = planificar(carpeta)
    a.unlink()
    reg = aplicar(plan)
    assert len(reg["movimientos"]) == 1 and len(reg["fallos"]) == 1


# ------------------------------------------------ regla 6: deshacer

def test_deshacer_restaura_y_limpia(carpeta, mk):
    mk(carpeta / "a.jpg", "A")
    mk(carpeta / "sub" / "b.pdf", "B")
    mk(carpeta / "sub" / "hondo" / "c.txt", "C")
    antes = archivos(carpeta)
    reg = aplicar(planificar(carpeta, "tipo-fecha", Opciones(recursivo=True)))
    assert archivos(carpeta) != antes and not (carpeta / "sub").exists()
    res = deshacer(historial.cargar(reg["id"]))
    assert archivos(carpeta) == antes
    assert (carpeta / "sub" / "hondo").is_dir()  # subcarpetas recreadas
    assert not (carpeta / "Imágenes").exists() and not (carpeta / "PDF").exists()
    assert not (carpeta / "Documentos").exists()
    assert len(res["restaurados"]) == 3 and res["saltados"] == [] and res["fallos"] == []
    assert (carpeta / "sub" / "b.pdf").read_text() == "B"


def test_deshacer_recrea_carpeta_vacia_original(carpeta, mk):
    mk(carpeta / "sub" / "a.jpg")
    reg = aplicar(planificar(carpeta, opciones=Opciones(recursivo=True)))
    assert not (carpeta / "sub").exists()
    deshacer(reg)
    assert (carpeta / "sub" / "a.jpg").exists()


def test_deshacer_no_pisa_ruta_original_ocupada(carpeta, mk):
    mk(carpeta / "a.jpg", "original")
    reg = aplicar(planificar(carpeta))
    mk(carpeta / "a.jpg", "ocupante")
    res = deshacer(reg)
    assert (carpeta / "a.jpg").read_text() == "ocupante"
    assert (carpeta / "Imágenes" / "a.jpg").read_text() == "original"
    assert len(res["saltados"]) == 1 and "ocupada" in res["saltados"][0]["motivo"]
    assert len(res["pendientes"]) == 1
    assert (carpeta / "Imágenes").is_dir()  # no vacía: no se borra


def test_deshacer_archivo_ya_no_esta(carpeta, mk):
    mk(carpeta / "a.jpg")
    mk(carpeta / "b.jpg")
    reg = aplicar(planificar(carpeta))
    (carpeta / "Imágenes" / "a.jpg").unlink()
    res = deshacer(reg)
    assert len(res["restaurados"]) == 1 and len(res["saltados"]) == 1
    assert res["pendientes"] == []


def test_deshacer_con_nombres_renombrados_por_colision(carpeta, mk):
    mk(carpeta / "Imágenes" / "a.jpg", "previo")
    mk(carpeta / "a.jpg", "nuevo")
    reg = aplicar(planificar(carpeta))
    deshacer(reg)
    assert (carpeta / "a.jpg").read_text() == "nuevo"
    assert (carpeta / "Imágenes" / "a.jpg").read_text() == "previo"
    assert (carpeta / "Imágenes").is_dir()  # preexistente y no vacía


def test_deshacer_no_borra_carpeta_preexistente_vacia(carpeta, mk):
    (carpeta / "Imágenes").mkdir()
    mk(carpeta / "a.jpg")
    reg = aplicar(planificar(carpeta))
    deshacer(reg)
    assert (carpeta / "Imágenes").is_dir()


# ------------------------------------------------ regla 7: no borrar

def test_nunca_borra_archivos(carpeta, mk):
    mk(carpeta / "a.jpg", "1")
    mk(carpeta / "s" / "a.jpg", "2")
    mk(carpeta / "s" / ".oculto", "3")
    mk(carpeta / "b.pdf", "4")
    contenido_antes = sorted(p.read_text() for p in carpeta.rglob("*") if p.is_file())
    reg = aplicar(planificar(carpeta, opciones=Opciones(recursivo=True)))
    assert sorted(p.read_text() for p in carpeta.rglob("*") if p.is_file()) == contenido_antes
    deshacer(reg)
    assert sorted(p.read_text() for p in carpeta.rglob("*") if p.is_file()) == contenido_antes


def test_usa_shutil_move(carpeta, mk, monkeypatch):
    mk(carpeta / "a.jpg")
    llamadas = []
    real = nucleo.shutil.move
    monkeypatch.setattr(nucleo.shutil, "move", lambda s, d, *a, **k: (llamadas.append((s, d)), real(s, d, *a, **k))[1])
    aplicar(planificar(carpeta))
    assert len(llamadas) == 1
