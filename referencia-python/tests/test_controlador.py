from organizador import controlador, historial, nucleo


def test_planificar_varias_con_errores_y_repetidas(tmp_path, mk):
    a = tmp_path / "a"
    b = tmp_path / "b"
    mk(a / "foto.jpg")
    mk(b / "doc.pdf")
    res = controlador.planificar_carpetas([a, b, a, tmp_path / "noexiste"])
    assert [p.raiz.name for p in res.planes] == ["a", "b"]
    assert res.total == 2
    assert len(res.errores) == 1 and "no existe" in res.errores[0]


def test_avisos_se_juntan(tmp_path, mk):
    c = tmp_path / "c"
    mk(c / "proy" / ".git" / "x")
    mk(c / "foto.jpg")
    res = controlador.planificar_carpetas([c], "tipo", nucleo.Opciones(recursivo=True))
    assert any("proyecto" in a for a in res.avisos)


def test_arbol_agrupa_por_destino_con_conteo(tmp_path, mk):
    c = tmp_path / "c"
    mk(c / "a.jpg")
    mk(c / "b.png")
    mk(c / "i.pdf")
    arbol = controlador.construir_arbol(controlador.planificar_carpetas([c]).planes)
    assert len(arbol) == 1 and arbol[0].tipo == "raiz"
    grupos = {g.texto: g for g in arbol[0].hijos}
    assert "Imágenes  (2 archivos)" in grupos
    assert "PDF  (1 archivo)" in grupos
    arch = grupos["Imágenes  (2 archivos)"].hijos
    assert [(n.texto, n.destino) for n in arch] == [("a.jpg", "Imágenes/a.jpg"),
                                                     ("b.png", "Imágenes/b.png")]


def test_arbol_modo_fecha(tmp_path, mk):
    from conftest import ts
    c = tmp_path / "c"
    mk(c / "a.jpg", mtime=ts(2024, 3))
    arbol = controlador.construir_arbol(controlador.planificar_carpetas([c], "fecha").planes)
    assert arbol[0].hijos[0].texto.startswith("2024/03-Marzo")
    assert arbol[0].hijos[0].hijos[0].destino == "2024/03-Marzo/a.jpg"


def test_aplicar_y_deshacer_ultimo(tmp_path, mk):
    c = tmp_path / "c"
    mk(c / "a.jpg")
    planes, resumen = controlador.planificar_y_aplicar([c], "tipo")
    assert resumen.movidos == 1 and "1 archivo." in resumen.mensaje()
    assert (c / "Imágenes" / "a.jpg").exists()
    res = controlador.deshacer_ultimo()
    assert res.restaurados == 1 and (c / "a.jpg").exists()
    assert controlador.deshacer_ultimo() is None


def test_aplicar_plan_vacio_no_registra(tmp_path):
    c = tmp_path / "c"
    c.mkdir()
    _, resumen = controlador.planificar_y_aplicar([c], "tipo")
    assert resumen.movidos == 0 and historial.listar() == []


def test_deshacer_saltea_si_ruta_ocupada(tmp_path, mk):
    c = tmp_path / "c"
    mk(c / "a.jpg", "uno")
    controlador.planificar_y_aplicar([c], "tipo")
    mk(c / "a.jpg", "nuevo")
    res = controlador.deshacer_ultimo()
    assert res.restaurados == 0 and len(res.saltados) == 1
    assert "salte" in res.mensaje() and res.detalles()


def test_deshacer_por_id_y_ya_deshecha(tmp_path, mk):
    c = tmp_path / "c"
    mk(c / "a.jpg")
    _, resumen = controlador.planificar_y_aplicar([c], "tipo")
    ident = resumen.registros[0]["id"]
    assert controlador.deshacer_por_id(ident).restaurados == 1
    try:
        controlador.deshacer_por_id(ident)
    except controlador.OperacionInvalida:
        pass
    else:
        raise AssertionError("debía fallar")
    try:
        controlador.deshacer_por_id("nada")
    except controlador.OperacionInvalida:
        pass
    else:
        raise AssertionError("debía fallar")


def test_filas_historial_nueva_primero(tmp_path, mk):
    c = tmp_path / "c"
    mk(c / "a.jpg")
    controlador.planificar_y_aplicar([c], "tipo")
    mk(c / "b.pdf")
    controlador.planificar_y_aplicar([c], "tipo")
    controlador.deshacer_ultimo()
    filas = controlador.filas_historial()
    assert [f.estado for f in filas] == ["Deshecha", "Aplicada"]
    assert filas[1].cantidad == 1 and filas[1].carpeta == str(c.resolve())
