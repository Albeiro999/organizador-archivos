# Cómo contribuir

Gracias por querer mejorar el organizador.

## Preparar el entorno

Hace falta [Rust](https://rustup.rs) estable.

```bash
git clone https://github.com/Albeiro999/organizador-archivos.git
cd organizador-archivos
cargo test --workspace
```

## Antes de enviar cambios

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Reglas del proyecto

- **La seguridad va primero.** Este programa mueve archivos de otras personas:
  nunca debe sobrescribir ni borrar un archivo, y todo cambio debe poder
  deshacerse. Cada regla de seguridad tiene su test; si agregás una, agregá
  el test.
- **La lógica vive en `organizador-core`.** La interfaz y el comando solo la
  llaman.
- **Los casos grabados no se editan a mano.** `crates/ordenar/tests/casos/` es el
  comportamiento del programa original. Si un cambio lo altera a propósito,
  explicá por qué en `docs/DECISIONES.md`.
- **Los tests no tocan archivos reales.** Usan carpetas temporales y un
  `ORGANIZADOR_HOME` temporal.
- **Mensajes en español.** Sin `unsafe`.

## Agregar una extensión o categoría

Editá `crates/organizador-core/src/categorias.rs` y sumá un test.
