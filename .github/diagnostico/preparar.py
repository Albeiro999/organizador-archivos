"""Archivos de prueba: imágenes que explotan la memoria y un ZIP sin fechas."""
import os, struct, sys, zipfile, zlib

def png(ruta, w, h, tipo=2, canales=3, truncar=None):
    c = zlib.compressobj(9)
    fila = b"\0" + b"\x40" * (w * canales)
    datos = b"".join(c.compress(fila) for _ in range(h)) + c.flush()
    def trozo(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    todo = (b"\x89PNG\r\n\x1a\n" + trozo(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, tipo, 0, 0, 0))
            + trozo(b"IDAT", datos) + trozo(b"IEND", b""))
    open(ruta, "wb").write(todo[:truncar])

que, donde = sys.argv[1:3]
os.makedirs(donde, exist_ok=True)
if que == "bombas":
    png(f"{donde}/a bomba 1.png", 22000, 22000)
    for i in range(2, 7):
        open(f"{donde}/a bomba {i}.png", "wb").write(open(f"{donde}/a bomba 1.png", "rb").read())
    png(f"{donde}/b cortada.png", 5000, 5000, truncar=3000)
    open(f"{donde}/b mentira.jpg", "wb").write(b"MZ" + os.urandom(5000))
    open(f"{donde}/b pdf.png", "wb").write(b"%PDF-1.4\n" + os.urandom(5000))
    for i in range(30):
        png(f"{donde}/c foto {i:03}.png", 1500 + i, 1000)
    for i in range(3000):
        png(f"{donde}/d foto {i:04}.png", 40 + i % 50, 40)
else:
    for nombre, fecha in [("sin fechas.zip", (1980, 1, 1, 0, 0, 0)), ("con fechas.zip", (2019, 5, 20, 10, 0, 0))]:
        with zipfile.ZipFile(f"{donde}/{nombre}", "w") as z:
            for n in ("foto suelta.jpg", "apunte.txt", "cancion.mp3"):
                z.writestr(zipfile.ZipInfo(("sf " if "sin" in nombre else "cf ") + n, fecha), b"contenido " + n.encode())
    # Con el campo de fecha en cero, como lo escriben algunas páginas web.
    p = f"{donde}/sin fechas.zip"
    b = open(p, "rb").read().replace(struct.pack("<HH", 0, 33), struct.pack("<HH", 0, 0))
    open(f"{donde}/fecha cero.zip", "wb").write(b.replace(b"sf ", b"cc "))
