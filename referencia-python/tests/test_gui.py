import pytest

tk = pytest.importorskip("tkinter")

from tkinter import messagebox  # noqa: E402


@pytest.fixture
def app(monkeypatch):
    try:
        root = tk.Tk()
    except tk.TclError as e:
        pytest.skip(f"sin entorno gráfico: {e}")
    root.withdraw()
    from organizador.gui import App
    a = App(root)
    avisos = []
    monkeypatch.setattr(messagebox, "askyesno", lambda *a_, **k: True)
    monkeypatch.setattr(messagebox, "showinfo", lambda *a_, **k: avisos.append(a_))
    monkeypatch.setattr(messagebox, "showerror", lambda *a_, **k: avisos.append(("error",) + a_))
    a.avisos_popup = avisos
    yield a
    root.destroy()


def _estado(boton):
    return str(boton.cget("state"))


def test_flujo_completo(app, tmp_path, mk):
    c = tmp_path / "carpeta"
    mk(c / "foto.jpg")
    mk(c / "informe.pdf")
    assert _estado(app.btn_ordenar) == "disabled"
    assert app.agregar_carpeta(str(c))
    assert not app.agregar_carpeta(str(c))  # repetida
    app.vista_previa()
    app.esperar()
    assert _estado(app.btn_ordenar) == "normal"
    raiz = app.arbol.get_children()[0]
    grupos = app.arbol.get_children(raiz)
    assert len(grupos) == 2
    hoja = app.arbol.get_children(grupos[0])[0]
    assert app.arbol.set(hoja, "destino").endswith(("Imágenes/foto.jpg", "PDF/informe.pdf"))

    app.ordenar()
    app.esperar()
    assert (c / "Imágenes" / "foto.jpg").exists()
    assert (c / "PDF" / "informe.pdf").exists() and not (c / "foto.jpg").exists()
    assert _estado(app.btn_ordenar) == "disabled"  # la vista previa se invalidó
    assert "2 archivos" in app.var_estado.get()

    app.deshacer_ultimo()
    app.esperar()
    assert (c / "foto.jpg").exists() and (c / "informe.pdf").exists()
    assert "restauraron 2" in app.texto_mensajes()


def test_cambiar_opciones_invalida_vista_previa(app, tmp_path, mk):
    c = tmp_path / "c"
    mk(c / "a.jpg")
    app.agregar_carpeta(str(c))
    app.vista_previa()
    app.esperar()
    assert _estado(app.btn_ordenar) == "normal"
    app.var_modo.set("fecha")
    assert _estado(app.btn_ordenar) == "disabled"
    assert not app.arbol.get_children()
    app.vista_previa()
    app.esperar()
    app.var_recursivo.set(True)
    assert _estado(app.btn_ordenar) == "disabled"


def test_ordenar_cancelado_no_mueve(app, tmp_path, mk, monkeypatch):
    c = tmp_path / "c"
    mk(c / "a.jpg")
    app.agregar_carpeta(str(c))
    app.vista_previa()
    app.esperar()
    monkeypatch.setattr(messagebox, "askyesno", lambda *a, **k: False)
    app.ordenar()
    assert not app.ocupado and (c / "a.jpg").exists()


def test_carpeta_invalida_y_avisos_van_a_mensajes(app, tmp_path):
    app.agregar_carpeta(str(tmp_path / "noexiste"))
    app.vista_previa()
    app.esperar()
    assert "no existe" in app.texto_mensajes()
    assert _estado(app.btn_ordenar) == "disabled"
    assert app.avisos_popup == []


def test_quitar_carpeta(app, tmp_path):
    c = tmp_path / "c"
    c.mkdir()
    app.agregar_carpeta(str(c))
    app.lista.selection_set(0)
    app.quitar_seleccionadas()
    assert app.carpetas == [] and _estado(app.btn_previa) == "disabled"


def test_error_inesperado_muestra_showerror(app, tmp_path, monkeypatch):
    from organizador import controlador
    c = tmp_path / "c"
    c.mkdir()
    app.agregar_carpeta(str(c))

    def boom(*a, **k):
        raise RuntimeError("falla simulada")
    monkeypatch.setattr(controlador, "planificar_carpetas", boom)
    app.vista_previa()
    app.esperar()
    assert app.avisos_popup and app.avisos_popup[0][0] == "error"
    assert not app.ocupado


def test_historial_y_deshacer_seleccionada(app, tmp_path, mk):
    from organizador.gui import VentanaHistorial
    c = tmp_path / "c"
    mk(c / "a.jpg")
    app.agregar_carpeta(str(c))
    app.vista_previa()
    app.esperar()
    app.ordenar()
    app.esperar()
    app.abrir_historial()
    vh = app._ventana_historial
    assert isinstance(vh, VentanaHistorial)
    filas = vh.tabla.get_children()
    assert len(filas) == 1 and vh.tabla.set(filas[0], "estado") == "Aplicada"
    vh.tabla.selection_set(filas[0])
    vh.deshacer_seleccionada()
    app.esperar()
    assert (c / "a.jpg").exists()
    assert vh.tabla.set(vh.tabla.get_children()[0], "estado") == "Deshecha"
    vh.top.destroy()
