# Versión original en Python (solo referencia)

Esta carpeta guarda la versión 0.3 del programa, escrita en Python. Ya no se
publica ni se mantiene: el programa actual está en Rust (carpeta `crates/`).

Se conserva porque es la referencia contra la que se verificó la versión en
Rust: los primeros casos de `crates/ordenar/tests/casos/` se grabaron ejecutando este
código. Desde la 2.0.0 el programa ya no tiene que hacer lo mismo.

Para ejecutarla:

```bash
pip install -e referencia-python
ordenar --help
```
