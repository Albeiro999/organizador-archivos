<div align="center">

<img src="crates/organizador-gui/assets/icono-256.png" alt="" width="104">

# Organizador de archivos

Ordena los archivos sueltos de tus carpetas. Te muestra cómo va a quedar<br>
antes de mover nada, y siempre lo podés deshacer.

<a href="https://github.com/Albeiro999/organizador-archivos/releases/latest/download/Organizador-Setup.exe"><img src="docs/descargar.png" alt="Descargar para Windows" height="60"></a>

Para Windows 10 y 11 de 64 bits. Gratis, sin cuenta y sin publicidad.

**[Probalo en tu navegador](https://albeiro999.github.io/organizador-archivos/)**, con una carpeta inventada o con una tuya. Es el programa de verdad y no hay que instalar nada.

[![Pruebas](https://github.com/Albeiro999/organizador-archivos/actions/workflows/tests.yml/badge.svg?branch=main&event=push)](https://github.com/Albeiro999/organizador-archivos/actions/workflows/tests.yml)
[![Última versión](https://img.shields.io/github/v/release/Albeiro999/organizador-archivos?label=versi%C3%B3n&color=ffc531)](https://github.com/Albeiro999/organizador-archivos/releases/latest)
[![Licencia MIT](https://img.shields.io/badge/licencia-MIT-5c6b80)](LICENSE)

<p><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/demo-oscuro.gif">
  <img src="docs/demo-claro.gif" alt="Una carpeta con archivos sueltos se ordena: cada cuadradito es un archivo y vuela a su carpeta" width="860">
</picture></p>

</div>

## Instalarlo

1. Bajá [**Organizador-Setup.exe**](https://github.com/Albeiro999/organizador-archivos/releases/latest/download/Organizador-Setup.exe) y abrilo.
2. Windows te va a decir «Windows protegió su PC». Lo dice con cualquier programa
   que no paga una firma digital, y este no la tiene. Elegí **Más información** y
   después **Ejecutar de todas formas**.
3. Apretá **Instalar**. No hace falta ser administrador.

Queda en el menú Inicio: apretá la tecla de Windows y escribí «Organizador». También
podés hacer clic derecho en cualquier carpeta y elegir **Ordenar con Organizador**
(en Windows 11 está adentro de «Mostrar más opciones»).

**Sin instalar nada:** bajá [Organizador-portable.zip](https://github.com/Albeiro999/organizador-archivos/releases/latest/download/Organizador-portable.zip),
descomprimilo en una carpeta que no vayas a borrar y abrí `organizador.exe`.

**Si tenías la versión 1:** podés borrar el `Organizador.exe` suelto. La nueva usa el
mismo historial, así que lo que ordenaste con la anterior también se puede deshacer.

## Lo que hace

### Primero te muestra, después mueve

Elegís una carpeta y ves cuántos archivos van a cada lugar. Podés buscar uno, sacar
los que no quieras mover o mandarlos a otra carpeta. Se ordena por tipo, por fecha o
por tipo y año. Para Imágenes propone por fecha. Si abrís varias carpetas, se ordenan
todas con un botón y se deshacen con otro.

<p><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/ordenar-oscuro.png">
  <img src="docs/ordenar-claro.png" alt="La vista previa de una carpeta de descargas, con los archivos agrupados por carpeta de destino" width="860">
</picture></p>

No se guía solo por el final del nombre. Reconoce por dentro un archivo sin extensión,
usa la fecha en que se sacó cada foto y te la muestra, y mantiene juntas las cosas que
van juntas, como una película y sus subtítulos.

### Mantiene la carpeta ordenada

Elegí Descargas, o la que quieras, y se ocupa aunque la ventana esté cerrada. Vos
decidís si ordena cada archivo al momento, después de unos días, o si solo te avisa
cuando se juntaron varios. Siempre dice cuándo le toca a lo que está suelto, y si son
muchos pregunta antes. Si devolvés algo que ordenó, no lo vuelve a tocar.

<p><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/automatico-oscuro.png">
  <img src="docs/automatico-claro.png" alt="Tres carpetas que se mantienen ordenadas solas y la lista de lo que se ordenó" width="860">
</picture></p>

### Encuentra lo que está repetido

Compara los archivos por dentro, no por el nombre. Las copias de más van a una carpeta
aparte para que las mires, y desde ahí las mandás a la Papelera cuando quieras. Nunca
aparta la última, ni lo que pediste que no se mueva.

<p><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/copias-oscuro.png">
  <img src="docs/copias-claro.png" alt="Archivos repetidos, con la copia que se queda y las que se apartan" width="860">
</picture></p>

### Se acuerda de todo

¿Dónde quedó aquella factura? Escribí el nombre en Historial y te dice adónde fue. Si la
querías donde estaba, la devolvés sola, sin tocar lo demás. Y todo lo que se haya
ordenado se puede deshacer, aunque hayan pasado meses.

<p><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/historial-oscuro.png">
  <img src="docs/historial-claro.png" alt="El historial, con un buscador y un botón para deshacer cada operación" width="860">
</picture></p>

### Hace lo que vos digas

Si querés que los `.xml` vayan a Facturas, o que un archivo no se toque nunca, lo
decís una vez y vale siempre. Mientras lo escribís te muestra a qué archivos alcanza.

## Lo que no hace

- **No borra archivos.** Los cambia de carpeta y nada más. A la Papelera van solamente
  las copias repetidas que vos le digas, y antes de mandar cada una comprueba que la
  otra siga estando. También quita las carpetas que quedaron vacías, si le pediste
  ordenar lo que hay en las subcarpetas.
- **No pisa nada.** Si en el destino ya hay uno con ese nombre, guarda el otro como
  `nombre (1)`.
- **No desarma programas ni proyectos.** Si una carpeta parece uno, te avisa antes. Las
  de Windows y las de tus programas no se pueden elegir.
- **No mueve lo que conviene dejar donde está:** accesos directos, descargas sin
  terminar, archivos ocultos y temporales.
- **No envía tus archivos ni sus nombres a ningún lado.** La única consulta que hace
  por internet es si hay una versión nueva, una vez por semana, y se puede apagar.

Si se corta la luz a la mitad, al volver a abrirlo sabe qué alcanzó a mover y lo podés
deshacer igual.

## Preguntas

<details>
<summary><b>Windows 11 lo bloquea y no aparece «Ejecutar de todas formas»</b></summary>
<br>

Algunas computadoras tienen prendido el **Control inteligente de aplicaciones**, que no
deja abrir programas sin firma digital ni hacer una excepción con uno solo. Está en
Seguridad de Windows, en «Control de aplicaciones y navegador». Si lo apagás, deja de
cuidarte también con los demás programas, así que pensalo bien. Microsoft cuenta
[cómo funciona](https://support.microsoft.com/es-es/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions).

</details>

<details>
<summary><b>¿Adónde van los archivos?</b></summary>
<br>

Quedan adentro de la misma carpeta que ordenaste, en subcarpetas: si ordenás Descargas,
las fotos van a `Descargas\Imágenes`. Las tuyas que ya estaban no se tocan, salvo que
lo pidas en «Más opciones para esta carpeta».

Si la carpeta ya es la de un tipo, como Imágenes o Documentos, los archivos de ese tipo
se quedan donde están: no aparece otra igual adentro.

| Carpeta | Por ejemplo |
|---|---|
| Imágenes | fotos, capturas, dibujos |
| Videos | películas, videos y sus subtítulos |
| Música | canciones, audios, listas |
| PDF | `.pdf` |
| Documentos | Word, textos, páginas guardadas |
| Hojas de cálculo | Excel, `.csv` |
| Presentaciones | PowerPoint |
| Libros electrónicos | `.epub`, `.mobi`, historietas |
| Comprimidos | `.zip`, `.rar`, `.7z` |
| Programas e instaladores | `.exe`, `.msi`, `.iso` |
| Diseño | Photoshop, Illustrator, planos, impresión 3D |
| Proyectos de edición | Premiere, FL Studio, Audacity |
| Juegos | mapas, mods, partidas |
| Código, Fuentes, Correo y contactos, Datos y copias de seguridad, Certificados y claves, Enlaces y torrents | |
| Otros | lo que no se reconoce |

En Ajustes podés elegir «Simples», que usa menos carpetas.

</details>

<details>
<summary><b>Se movió algo que no quería, ¿cómo lo devuelvo?</b></summary>
<br>

Apenas termina de ordenar aparece **Deshacer**. Más tarde, en **Historial**, está todo
lo que se ordenó: podés deshacer una operación entera o buscar un archivo puntual y
devolver solo ese.

</details>

<details>
<summary><b>¿Por qué hay archivos que no movió?</b></summary>
<br>

La ventana te dice cuáles son y por qué. Lo más común es que sean accesos directos,
descargas sin terminar o archivos que otro programa tiene abiertos. En «Más opciones
para esta carpeta» podés pedir que mueva también algunos de esos.

</details>

<details>
<summary><b>¿Cómo hago para que no arranque con la computadora?</b></summary>
<br>

Solo arranca si le pediste que cuide alguna carpeta. Se apaga en **Ajustes** o en
**Automático**, donde dice «Arrancar al iniciar Windows». Mientras espera ocupa unos 25 MB
de memoria y casi no usa el procesador.

</details>

<details>
<summary><b>¿Cómo lo desinstalo?</b></summary>
<br>

Como cualquier programa: Configuración de Windows, Aplicaciones, Organizador de
archivos, Desinstalar. Tus archivos quedan donde están. Te pregunta si querés borrar
también el historial; si lo borrás, ya no vas a poder deshacer lo que ordenaste.

</details>

<details>
<summary><b>¿Qué guarda en mi computadora?</b></summary>
<br>

El historial y tus ajustes, en `C:\Users\tu usuario\.organizador`. El historial tiene
los nombres y las carpetas de lo que se movió, porque sin eso no se podría deshacer, y
lo podés vaciar desde la ventana. Si cuida una carpeta, anota también cómo se llama lo
que hay suelto ahí y lo que ya guardó. Eso no se va al vaciar el historial: se borra al
desinstalar, si le decís que sí. Todo queda en tu computadora.

</details>

<details>
<summary><b>¿Anda en Mac o en Linux?</b></summary>
<br>

La ventana y el comando se prueban en los tres sistemas, pero solo hay instalador para
Windows. En los otros hay que compilarlo (más abajo) y falta lo que es propio de Windows:
el modo automático, el clic derecho y mandar las copias a la Papelera.

</details>

¿Otra duda, o algo que no anduvo? [Contalo acá](https://github.com/Albeiro999/organizador-archivos/issues).

## Desde la terminal

`ordenar` viene con el programa y usa el mismo motor y el mismo historial que la ventana.

```bash
ordenar ~/Descargas                       # muestra qué haría, sin mover nada
ordenar ~/Descargas --aplicar             # ordena por tipo
ordenar ~/Fotos --por fecha --aplicar     # ordena en 2026/03-Marzo
ordenar historial                         # lista lo que se hizo
ordenar deshacer                          # revierte lo último
```

Si lo instalaste en Windows, hay que llamarlo con la ruta entera. Y la carpeta Descargas se
escribe `Downloads`, aunque el Explorador la muestre en español:

```powershell
& "$env:LOCALAPPDATA\Programs\Organizador de archivos\ordenar.exe" "$HOME\Downloads"
```

`ordenar --help` muestra el resto. Los códigos de salida son `0` si salió todo bien, `1`
si hubo un error de uso y `2` si algún archivo no se pudo mover.

## Para programar

Hace falta [Rust](https://rustup.rs) estable.

```bash
git clone https://github.com/Albeiro999/organizador-archivos.git
cd organizador-archivos
cargo run --release -p organizador-gui
```

| Carpeta | Qué hay |
|---|---|
| `crates/organizador-core` | El motor: qué va adónde, mover, historial, deshacer, copias, automático |
| `crates/organizador-sistema` | Lo propio de cada sistema: archivos, avisos, arranque, menú del Explorador |
| `crates/organizador-gui` | La ventana, con [egui](https://github.com/emilk/egui) |
| `crates/ordenar` | El comando de la terminal |
| `empaquetado` | El instalador, el ícono y sus imágenes |
| `web` | La página, con el programa andando adentro |

En [`docs/DECISIONES.md`](docs/DECISIONES.md) está por qué se hizo así, y en
[CONTRIBUTING.md](CONTRIBUTING.md) cómo colaborar.

## Licencia

[MIT](LICENSE). Las letras de la ventana son [Atkinson Hyperlegible Next](https://www.brailleinstitute.org/freefont/)
y [Gabarito](https://github.com/naipefoundry/gabarito), con licencia OFL.
