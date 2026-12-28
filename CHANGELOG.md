# Cambios

## Sin publicar

- Con la letra «Más grande» en una ventana chica, los botones del Historial y las opciones
  de Ajustes van debajo del texto en vez de apretarlo.
- En «Copias», si no entra todo el renglón se corta el nombre y no la fecha: «21 de junio»
  podía leerse «1 de junio».

## 2.0.0

La primera versión oficial. Cambió casi todo: el motor, la ventana y la forma de
instalarlo.

### Nuevo

- **Instalador.** Queda en el menú Inicio, se actualiza encima y se desinstala como
  cualquier programa. Sin permisos de administrador.
- **Modo automático.** Mantiene ordenadas las carpetas que elijas aunque la ventana esté
  cerrada: al momento, después de unos días, o solo avisando. Dice cuándo le toca a lo que
  está suelto, y si son muchos pregunta antes.
- **Copias repetidas.** Encuentra archivos idénticos por dentro y aparta los que sobran
  para que los revises. Después se pueden mandar a la Papelera desde ahí mismo.
- **Buscador.** Escribís el nombre de un archivo y te dice a qué carpeta fue. Se puede
  devolver uno solo, sin deshacer lo demás.
- **Varias carpetas juntas.** Descargas, Escritorio y las que abras se ordenan con un solo
  botón, y se deshacen con otro.
- **Historial con detalle.** Al tocar una operación se ve cada archivo que movió.
- **Reglas propias.** Por extensión o por lo que diga el nombre: a qué carpeta va, o que
  no se mueva. Mientras la escribís te dice qué archivos entran y dónde van a quedar.
- **Clic derecho** en una carpeta para ordenarla desde el Explorador.
- **Ventana nueva**, con tema claro y oscuro, letra más grande si hace falta y manejo
  completo con el teclado. Antes de ordenar se puede cambiar el destino de cada archivo.
- **Reconoce más cosas:** seis categorías nuevas, muchas más extensiones, archivos sin
  extensión por su contenido y la fecha en que se sacó cada foto.
- **Las fotos, por fecha.** Es lo que propone para Imágenes, y al lado de cada archivo dice
  qué fecha usó y de dónde salió.
- **Mantiene juntas las cosas que van juntas:** una película y sus subtítulos, un
  instalador en partes, una página guardada y su carpeta.

### Más seguro

- Anota cada movimiento antes de hacerlo. Si se corta la luz o se cierra a la mitad, se
  puede deshacer igual.
- Un archivo abierto en otro programa se queda donde está. En la versión 1 podía quedar
  repetido en los dos lugares.
- No desarma programas, juegos ni proyectos, y no deja elegir carpetas de Windows ni de
  otros usuarios.
- No mueve descargas sin terminar. Tampoco accesos directos, archivos ocultos ni temporales,
  salvo que lo pidas.
- Deshacer avisa si algo cambió, sigue con lo demás y se puede volver a intentar.
- Dos programas abiertos a la vez ya no se pisan.
- Si cambia la hora de la computadora, el historial no se confunde de orden.

### Arreglado

- La ventana abre en computadoras y máquinas virtuales sin una placa de video moderna.
- Ya no necesita que estén instaladas las bibliotecas de Visual C++.
- Entra en pantallas chicas.
- Al ordenar Imágenes o Documentos no aparece otra carpeta igual adentro.
- Lo que sale de un `.zip` sin fechas va al mes en que llegó, y no a 1980.

### Cambió

- Las descargas sin terminar ya no se mueven. Los accesos directos y los archivos ocultos de
  Windows, solo si lo pedís.
- El historial de la versión 1 sigue sirviendo.

## 1.0.0

Reescritura completa en Rust.

- Interfaz nueva: vista previa en vivo, arrastrar carpetas a la ventana,
  resumen por categoría con colores, buscador, tema claro y oscuro.
- Recuerda carpetas, opciones y tema entre usos.
- Accesos rápidos a Descargas, Escritorio, Documentos e Imágenes.
- Barra de progreso real al ordenar y botón Deshacer en el aviso de éxito.
- Ejecutables mucho más chicos y sin intérprete de Python incluido.
- El comando `ordenar` se comporta igual que antes y el historial anterior
  sigue sirviendo.

## 0.3.0

- Interfaz gráfica con ventanas (tkinter) y `Organizador.exe`.

## 0.2.0

- Ejecutable `ordenar.exe` para Windows y modo interactivo.

## 0.1.0

- Primera versión: ordenar por tipo, fecha o tipo y año; vista previa,
  historial y deshacer.
