import pytest

from organizador import categorias
from organizador.categorias import CATEGORIAS, categoria_de, separar_extension


def test_categorias_requeridas():
    esperadas = {
        "Imágenes", "Documentos", "Hojas de cálculo", "Presentaciones", "PDF", "Videos",
        "Música", "Comprimidos", "Programas e instaladores", "Código", "Fuentes",
        "Libros electrónicos", "Diseño", "Otros",
    }
    assert set(CATEGORIAS) == esperadas


@pytest.mark.parametrize("nombre,esperada", [
    ("foto.jpg", "Imágenes"), ("FOTO.JPG", "Imágenes"), ("a.PnG", "Imágenes"),
    ("informe.docx", "Documentos"), ("notas.txt", "Documentos"),
    ("datos.xlsx", "Hojas de cálculo"), ("datos.csv", "Hojas de cálculo"),
    ("charla.pptx", "Presentaciones"), ("libro.pdf", "PDF"), ("LIBRO.PDF", "PDF"),
    ("peli.mkv", "Videos"), ("tema.mp3", "Música"), ("a.zip", "Comprimidos"),
    ("setup.exe", "Programas e instaladores"), ("script.py", "Código"),
    ("letra.ttf", "Fuentes"), ("novela.epub", "Libros electrónicos"),
    ("logo.psd", "Diseño"), ("raro.xyz", "Otros"), ("sinextension", "Otros"),
    (".bashrc", "Otros"), ("termina.", "Otros"),
])
def test_categoria_de(nombre, esperada):
    assert categoria_de(nombre) == esperada


@pytest.mark.parametrize("nombre", ["backup.tar.gz", "BACKUP.TAR.GZ", "x.tar.bz2", "x.tar.xz", "v1.2.3.tar.zst"])
def test_extensiones_dobles(nombre):
    assert categoria_de(nombre) == "Comprimidos"


def test_separar_extension():
    assert separar_extension("a.tar.gz") == ("a", ".tar.gz")
    assert separar_extension("Foto.JPG") == ("Foto", ".JPG")
    assert separar_extension("README") == ("README", "")
    assert separar_extension("v1.2.zip") == ("v1.2", ".zip")


def test_sin_extensiones_duplicadas():
    todas = [e for exts in CATEGORIAS.values() for e in exts]
    assert len(todas) == len(set(todas))
    assert all(e == e.lower() and e.startswith(".") for e in todas)
