// Lee una carpeta de quien está mirando la página. Los archivos no se copian ni salen del
// navegador: el programa lee de cada uno lo que necesita.

// De arriba hacia abajo y hasta acá: lo que se ordena es lo que está suelto, no lo más hondo.
const TOPE = 6000;

/** Recorre por capas. `hijos(x)` da los de una carpeta: `[nombre, carpeta o null, archivo]`. */
async function recorrer(raices, hijos) {
  const todo = [];
  let capa = raices;
  while (capa.length && todo.length < TOPE) {
    const siguiente = [];
    for (const [ruta, carpeta] of capa) {
      let v;
      try {
        v = await hijos(carpeta);
      } catch {
        continue; // Una carpeta sin permiso no arruina las demás.
      }
      for (const [nombre, sub, archivo] of v) {
        const donde = ruta ? `${ruta}/${nombre}` : nombre;
        todo.push([donde, archivo]);
        if (sub) siguiente.push([donde, sub]);
        if (todo.length >= TOPE) return todo;
      }
    }
    capa = siguiente;
  }
  return todo;
}

/** Lo que se soltó encima. `sola`: es una carpeta y se abre esa. */
export function leerEntradas(entradas, sola) {
  const archivo = e => new Promise(r => e.file(r, () => r(null)));
  const armar = v => Promise.all(v.map(async e => [e.name, e.isDirectory ? e : null, e.isDirectory ? null : await archivo(e)])).then(v => v.filter(x => x[1] || x[2]));
  const hijos = async carpeta => {
    if (Array.isArray(carpeta)) return armar(carpeta);
    const lector = carpeta.createReader(), todos = [];
    // Los da de a tandas, hasta una vacía.
    for (let v; (v = await new Promise((si, no) => lector.readEntries(si, no))).length;) todos.push(...v);
    return armar(todos);
  };
  return recorrer([['', sola ? entradas[0] : entradas]], hijos);
}

/** La que se eligió con `showDirectoryPicker`. */
export function leerManejador(manejador) {
  return recorrer([['', manejador]], async carpeta => {
    const v = [];
    for await (const [nombre, m] of carpeta.entries()) {
      if (m.kind === 'directory') v.push([nombre, m, null]);
      else v.push([nombre, null, await m.getFile().catch(() => null)]);
      if (v.length >= TOPE) break;
    }
    return v.filter(x => x[1] || x[2]);
  });
}

/** La que se eligió con un `<input>`: viene toda junta. */
export async function leerLista(archivos) {
  return archivos.map(a => [a.webkitRelativePath.split('/').slice(1).join('/') || a.name, a]).sort((a, b) => a[0].split('/').length - b[0].split('/').length).slice(0, TOPE);
}
