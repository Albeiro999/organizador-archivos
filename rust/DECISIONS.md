# Decisiones del port a Rust

## ADR-001: Port completo, con el original como referencia
Status: accepted (2026-12-02)
Context: El pedido fue pasar todo el programa a Rust. El original eran unas 1300 líneas de Python sin dependencias.
Decision: Se reescriben el núcleo, el comando de terminal y la interfaz. El Python queda en `referencia-python/`, sin publicarse.
Consequences: Los ejecutables ya no incluyen un intérprete de Python. Borrar la referencia es decisión del dueño del repositorio.

## ADR-002: Equivalencia byte a byte para el comando de terminal
Status: accepted (2026-12-02)
Context: El programa mueve archivos de otras personas; un cambio de comportamiento silencioso es un riesgo.
Decision: El comportamiento del original se grabó con `rust-anything app record` en 32 casos (argumentos, salida, errores, código de salida y archivos resultantes). `ordenar` en Rust debe reproducirlos todos; `crates/ordenar/tests/casos.rs` lo comprueba en cada `cargo test`.
Consequences: Los textos de ayuda y error se mantienen idénticos, incluidos los comportamientos discutibles del original (ver ADR-005). Los identificadores de operación se normalizan porque dependen de la hora.

## ADR-003: Sin puerta de entrada con recaída al original
Status: accepted (2026-12-02)
Context: El flujo de rust-anything para aplicaciones completas propone un binario Rust que delega en el original lo que falta portar.
Decision: No se usa. El programa se distribuye como un `.exe` único y era lo bastante chico para portarlo de una vez, verificado contra los casos grabados y contra los tests del original portados a Rust.
Consequences: No hay unidades con bindings ni `gate` por unidad; la prueba es la repetición de los casos y la suite de tests.

## ADR-004: Interfaz nueva con egui, no una traducción de tkinter
Status: accepted (2026-12-02)
Context: La interfaz original era tkinter. El pedido incluía mejorarla todo lo posible.
Decision: Se rediseña con eframe/egui: vista previa en vivo, arrastrar carpetas, resumen por categoría, tema claro y oscuro, y configuración recordada. La lógica que mueve archivos vive solo en `organizador-core`.
Consequences: La interfaz no tiene equivalencia con la original; se prueba con tests de su modelo y con capturas.

## ADR-005: Los defectos del original se portan tal cual
Status: accepted (2026-12-02)
Context: Un port que además corrige no se distingue de una regresión.
Decision: Se conservan, entre otros: dos archivos que difieren solo en mayúsculas (`a.pdf`, `A.PDF`) se tratan como colisión; dos carpetas que difieren solo en mayúsculas se deduplican; una opción seguida de otra carpeta (`d --aplicar e`) da error de uso.
Consequences: Corregirlos es un cambio aparte, con su caso grabado actualizado y su motivo.

## ADR-006: Formato del historial compatible
Status: accepted (2026-12-02)
Context: Quien usó la versión en Python tiene operaciones guardadas en `~/.organizador/historial/`.
Decision: Mismo directorio, mismas claves y mismo formato de identificador. Verificado en ambos sentidos.
Consequences: Una operación hecha con la versión anterior se puede deshacer con la nueva.

## Diferencias conocidas con el original
- Los errores que en Python terminaban en una traza salen como `Error: ...` con código 1.
- Ctrl-C termina el proceso sin el mensaje "Interrumpido".
- La ayuda se imprime a 80 columnas fijas.
- Los nombres de archivo que no son UTF-8 válido se muestran con caracteres de reemplazo.
