# Cómo contribuir

Gracias por querer mejorar el organizador.

## Preparar el entorno

Hace falta [Rust](https://rustup.rs) estable.

```bash
git clone https://github.com/Albeiro999/organizador-archivos.git
cd organizador-archivos
cargo test --workspace
cargo run -p organizador-gui
```

En Linux no hace falta instalar nada para compilar. Para abrir la ventana alcanza con lo
que trae cualquier escritorio; en uno mínimo puede faltar `libxkbcommon-x11-0`.

Para no tocar tus carpetas mientras probás, `ORGANIZADOR_HOME` cambia dónde se guardan
el historial y los ajustes. Todas las piezas de la ventana, juntas y en cada estado, se
ven con `cargo run -p organizador-gui --example galeria`.

## Antes de enviar cambios

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Armar el instalador

En Windows, con [Inno Setup](https://jrsoftware.org/isinfo.php) 6.7 y
[cargo-about](https://github.com/EmbarkStudios/cargo-about):

```powershell
empaquetado\empaquetar.ps1 -Salida dist
```

`empaquetado\probar-instalador.ps1` lo prueba entero: instala, abre, ordena,
actualiza y desinstala. Es para una máquina virtual o una PC de pruebas. GitHub lo hace
antes de publicar y en cada pull request que toque el empaquetado, y deja capturas de
cada pantalla.

El ícono y las imágenes salen de `empaquetado/arte`; no se editan a mano.

Una versión nueva se publica sola cuando llega a `main` con otro número en
`Cargo.toml` y sus notas en `empaquetado/notas_version.md`, si pasan todas las
pruebas.

## La página

`web/` es la página del programa, y lleva adentro el programa de verdad compilado para el
navegador. Para verla:

```bash
rustup target add wasm32-wasip1
web/construir.sh _site
node web/servir.mjs _site
```

GitHub la publica cuando cambia algo de `web/` y cuando sale una versión, si antes pasa
`web/probar.mjs`. La primera vez hay que elegir «GitHub Actions» en Settings, Pages, Source, y
después correr a mano el trabajo «Página», en Actions. Si cambia la ventana del programa,
`web/imagenes.mjs` vuelve a hacer las capturas que se ven mientras se abre.

## Reglas del proyecto

- **La seguridad va primero.** Este programa mueve archivos de otras personas:
  nunca debe sobrescribir ni borrar un archivo, y todo cambio debe poder
  deshacerse. Cada regla de seguridad tiene su test; si agregás una, agregá
  el test.
- **La lógica vive en `organizador-core`.** La interfaz y el comando solo la
  llaman.
- **Los casos de la terminal no se editan a mano.** Si un cambio altera a propósito lo
  que hace `ordenar`, regeneralos con `TRYCMD=overwrite cargo test -p ordenar --test casos`
  y revisá cada diferencia.
- **Los tests no tocan archivos reales.** Usan carpetas temporales y un
  `ORGANIZADOR_HOME` temporal.
- **Los textos van en español**, claros para alguien que no sabe de computadoras: qué
  pasó y qué puede hacer.
- **`unsafe`, solo en `organizador-sistema`**, y con su `SAFETY:`.

## Agregar una extensión o categoría

Editá `crates/organizador-core/src/categorias.rs` y sumá un test.
