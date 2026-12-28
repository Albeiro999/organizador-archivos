# Decisiones

Por qué el programa se hizo así. Cada decisión queda escrita aunque después otra la
reemplace. Las seis primeras son del port de Python a Rust (1.0.0); el resto, de la 2.0.0.

## ADR-001: Port completo, con el original como referencia
Status: accepted (2026-12-02), menos la carpeta de referencia: ver ADR-018
Context: El pedido fue pasar todo el programa a Rust. El original eran unas 1300 líneas de Python sin dependencias.
Decision: Se reescriben el núcleo, el comando de terminal y la interfaz. El Python queda en `referencia-python/`, sin publicarse.
Consequences: Los ejecutables ya no incluyen un intérprete de Python.

## ADR-002: Equivalencia byte a byte para el comando de terminal
Status: superseded by ADR-007
Context: El programa mueve archivos de otras personas; un cambio de comportamiento silencioso es un riesgo.
Decision: El comportamiento del original se grabó en 32 casos (argumentos, salida, errores, código de salida y archivos resultantes). `ordenar` en Rust debe reproducirlos todos; `crates/ordenar/tests/casos.rs` lo comprueba en cada `cargo test`.
Consequences: Los textos de ayuda y error se mantienen idénticos, incluidos los comportamientos discutibles del original (ver ADR-005). Los identificadores de operación se normalizan porque dependen de la hora.

## ADR-003: Sin puerta de entrada con recaída al original
Status: accepted (2026-12-02)
Context: Una forma de portar de a poco es un binario en Rust que delega en el original lo que falta.
Decision: No se usa. El programa se distribuye como un `.exe` único y era lo bastante chico para portarlo de una vez, verificado contra los casos grabados y contra los tests del original portados a Rust.
Consequences: No hay versiones a mitad de camino; la prueba es la repetición de los casos y los tests.

## ADR-004: Interfaz nueva con egui, no una traducción de tkinter
Status: accepted (2026-12-02)
Context: La interfaz original era tkinter. El pedido incluía mejorarla todo lo posible.
Decision: Se rediseña con eframe/egui: vista previa en vivo, arrastrar carpetas, resumen por categoría, tema claro y oscuro, y configuración recordada. La lógica que mueve archivos vive solo en `organizador-core`.
Consequences: La interfaz no tiene equivalencia con la original; se prueba con tests de su modelo y con capturas.

## ADR-005: Los defectos del original se portan tal cual
Status: superseded by ADR-007
Context: Un port que además corrige no se distingue de una regresión.
Decision: Se conservan, entre otros: dos archivos que difieren solo en mayúsculas (`a.pdf`, `A.PDF`) se tratan como colisión; dos carpetas que difieren solo en mayúsculas se deduplican; una opción seguida de otra carpeta (`d --aplicar e`) da error de uso.
Consequences: Corregirlos es un cambio aparte, con su caso grabado actualizado y su motivo.

## ADR-006: Formato del historial compatible
Status: accepted (2026-12-02)
Context: Quien usó la versión en Python tiene operaciones guardadas en `~/.organizador/historial/`.
Decision: Mismo directorio, mismas claves y mismo formato de identificador. Verificado en ambos sentidos.
Consequences: Una operación hecha con la versión anterior se puede deshacer con la nueva.

## ADR-007: El original en Python deja de ser la vara
Status: accepted (2026-12-25)
Context: Una auditoría de la 1.0.0 encontró que varios comportamientos copiados del original hacían daño: duplicaba archivos abiertos, desarmaba programas al entrar en subcarpetas, movía descargas a medias.
Decision: Lo correcto manda sobre lo equivalente. Los casos de `crates/ordenar/tests/casos/` siguen siendo la prueba del comando, pero registran lo que hace la 2.0. Se regeneran con `TRYCMD=overwrite` y se revisa cada diferencia.
Consequences: `ordenar` conserva las opciones y los códigos de salida de siempre, pero la misma carpeta puede quedar ordenada de otra forma que con la 1.0.0.

## ADR-008: Un diario antes de mover el primer archivo
Status: accepted (2026-12-25)
Context: La 1.0.0 guardaba el historial al terminar. Si se cortaba a la mitad, lo movido no se podía deshacer.
Decision: Antes de mover se escribe `<id>.encurso` con todo lo que se va a hacer, y se espera a que esté en el disco. Si no se puede escribir, no se mueve nada. Al abrir después de un corte, comparando el diario con el disco se sabe qué se hizo.
Consequences: Ordenar necesita poder escribir en la carpeta de datos. El formato del historial suma campos opcionales: la 2.0 lee el de la 1.0 y al revés.

## ADR-009: Mover es renombrar; copiar, solo entre discos
Status: accepted (2026-12-25)
Context: La 1.0.0 copiaba y borraba cada vez que renombrar fallaba. Con un archivo abierto en Windows, la copia quedaba y el original no se podía borrar.
Decision: Se renombra sin permitir pisar el destino. Se copia únicamente si está en otro disco: a un nombre temporal, comprobando el tamaño, y el original se borra al final.
Consequences: Un archivo en uso se queda donde está y se informa.

## ADR-010: `unsafe` en un solo lugar
Status: accepted (2026-12-25)
Context: Instalarse de verdad en Windows (ícono junto al reloj, avisos, menú del Explorador, renombrar sin pisar) exige llamar al sistema.
Decision: Todo eso vive en `organizador-sistema`. Los demás crates tienen `#![forbid(unsafe_code)]`.
Consequences: Lo que hay que revisar con lupa está junto. En Linux y macOS ese crate ofrece lo mismo con lo que haya, o avisa que no se puede.

## ADR-011: El modo automático es otro proceso del mismo programa
Status: accepted (2026-12-25)
Context: Tiene que ordenar con la ventana cerrada. Un servicio de Windows pide permisos de administrador; una tarea programada no puede mostrar avisos con botones ni un ícono.
Decision: `organizador --segundo-plano` corre sin ventana, arranca con la sesión solo si hay alguna carpeta a su cuidado y termina solo cuando no queda ninguna. Se habla con la ventana por archivos en la carpeta de datos.
Consequences: Usa el mismo motor, el mismo historial y los mismos bloqueos, así que lo que hace se deshace igual que lo demás.

## ADR-012: Las copias se apartan, no se borran
Status: accepted (2026-12-25)
Context: Un buscador de repetidos que borra puede equivocarse una sola vez.
Decision: Compara el contenido entero, vuelve a comprobar antes de mover y lleva las que sobran a «Copias para revisar». Desde ahí, si la persona lo pide, van a la Papelera de Windows: antes de mandar cada una se la compara otra vez con la que se conserva, que queda abierta para que nadie la cambie ni la mueva hasta que la otra se fue. Si una no entra en la Papelera, Windows lo pregunta; si se le dice que no, queda donde está.
Consequences: No libera espacio por sí solo, y la ventana lo dice. El motor no sabe borrar: recibe la función que manda a la Papelera, así que la decisión de qué sobra se prueba sin Windows.

## ADR-013: Instalador por persona y sin firma digital
Status: accepted (2026-12-25)
Context: Una firma se paga todos los años. Sin ella, Windows muestra un aviso la primera vez.
Decision: Inno Setup, sin permisos de administrador, y el aviso explicado donde se baja. Cada archivo publicado tiene su suma y una constancia de GitHub de en qué corrida se armó.
Consequences: Si algún día hay firma, solo cambia `empaquetado/`.

## ADR-014: Publicar es subir el número de versión
Status: accepted (2026-12-25)
Context: Publicar a mano permite subir algo sin probar.
Decision: Cuando llega a `main` una versión que no está publicada, GitHub corre las pruebas en Linux y Windows, arma el instalador, lo prueba en un Windows limpio (instala, ordena, deshace, actualiza y desinstala) y recién entonces publica.
Consequences: Por ese camino no se publica nada que no haya pasado las pruebas en Linux y Windows, y la del instalador. En macOS se prueba en las propuestas de cambio y a pedido, porque para ahí no se publica y GitHub no siempre tiene una Mac libre.

## ADR-015: Una carpeta que ya es de un tipo no se repite adentro
Status: accepted (2026-12-26)
Context: Al ordenar Imágenes por tipo proponía crear `Imágenes/Imágenes`. Fue lo que más desconfianza dio a quien lo probó por primera vez.
Decision: Si la carpeta ya es la de un tipo, por su nombre conocido o por el que tiene en el disco, los archivos de ese tipo se quedan donde están y los demás van a su subcarpeta. Una regla que manda a la carpeta en la que ya se está se cumple sin mover nada. Imágenes se propone por fecha.
Consequences: Lo que una versión anterior dejó en `Imágenes/Imágenes` no se toca: ante la duda, no se mueve.

## ADR-016: Qué fecha vale para ordenar
Status: accepted (2026-12-26)
Context: Lo que sale de un `.zip` que no guardó las fechas dice 1980, y una foto copiada de un disco a otro dice el día en que se copió.
Decision: Para fotos y videos, la que guardó la cámara; si no está, la del nombre. Para todo lo demás, la de modificación. Si es imposible, la de creación, y como último recurso la del último cambio que anota el disco. La ventana dice cuál se usó.
Consequences: Mover un archivo también cambia esa última: lo que ya se ordenó por ella se queda en el mes en que está.

## ADR-017: La hora de una operación nunca va para atrás
Status: accepted (2026-12-26)
Context: El historial se ordena por la hora local. Con un viaje, el cambio de hora o un reloj que se corrige, lo último que se hizo figuraba como anterior, y «deshacer la última» elegía la que no era.
Decision: Si el reloj marca menos que la última operación, la nueva lleva la hora de esa más una milésima de segundo. Si la diferencia es de un día o más, el que estaba mal era el reloj de antes: vale el de ahora.
Consequences: Hasta que el reloj la alcance, el historial puede mostrar una hora algo adelantada.

## ADR-018: El original en Python sale del repositorio
Status: accepted (2026-12-26)
Context: `referencia-python/` había quedado para comparar durante el port (ADR-001). Desde la 2.0.0 ya no es la vara (ADR-007) y ninguna prueba la usa.
Decision: Se borra la carpeta. El código sigue en la etiqueta `v0.3.0`, la última versión publicada en Python.
Consequences: En el repositorio queda un solo programa. Las pruebas que abren historiales guardados por la versión en Python siguen, porque leen archivos de `crates/organizador-core/tests/fixtures/`.

## ADR-019: La página lleva el programa de verdad
Status: accepted (2026-12-28)
Context: La página tenía que mostrar el programa. Un video o una imitación envejecen y no se pueden probar, y nadie quiere instalar algo sin firma para ver si le sirve.
Decision: Se compilan los mismos crates para WASI y la página le hace de computadora: un disco en memoria, la pantalla, el teclado y el reloj (`web/programa`). `eframe` queda afuera: lo que dibuja la ventana lo pinta la página con WebGL. El Explorador y la Papelera se resuelven en `web/programa/src/sistema.rs`, y los avisos en `cuidado.rs`; los hilos y mover archivos, en pocas líneas con `cfg(target_family = "wasm")` adentro de los crates.
Consequences: En la página se prueba el mismo motor y las mismas pantallas que se instalan. Se arma con lo que hay en `main`: entre una versión y otra puede ir un poco adelante del instalador. La carpeta que alguien suelta se lee en su navegador y no sale de ahí. Un cambio en la ventana tiene que seguir entrando en 480 píxeles de ancho, que es como se ve en un teléfono.
