// El disco de la computadora inventada: carpetas y archivos en la memoria del navegador.
// Le contesta al programa lo que le contestaría un sistema operativo (WASI, snapshot preview 1).

const DIR = 3, ARCHIVO = 4, ESPECIAL = 2;

const BIEN = 0, ERR = { acceso: 2, cerrado: 8, existe: 20, invalido: 28, lectura: 29, esCarpeta: 31, noEsta: 44, sinHacer: 52, noEsCarpeta: 54, noVacia: 55, soloLectura: 69 };

const texto = new TextDecoder(), bytes = new TextEncoder();
let numeros = 1;

/** La hora de esa computadora. Se puede adelantar. */
export const reloj = {
  adelanto: 0,
  ahora() { return Date.now() + this.adelanto; },
};

/** Sube cada vez que algo aparece, desaparece o cambia de lugar. */
export const cambios = { n: 0 };
const cambio = c => {
  c.fecha = reloj.ahora();
  cambios.n++;
};

// El programa no sabe en qué país está: se le dice la hora local como si fuera la universal.
const diferencia = ms => new Date(ms).getTimezoneOffset() * 60000;
const alPrograma = ms => BigInt(Math.max(0, Math.round(ms - diferencia(ms)))) * 1000000n;
const delPrograma = nanos => {
  const ms = Number(nanos / 1000000n);
  return ms + diferencia(ms + diferencia(ms));
};

/** Un archivo pesa `peso`, pero solo guarda el principio: lo que falta se lee como ceros. */
export class Archivo {
  constructor({ peso = 0, fecha = 0, datos = null, blob = null } = {}) {
    Object.assign(this, { n: numeros++, tipo: ARCHIVO, peso, fecha, datos: datos ?? new Uint8Array(0), blob, propio: false });
  }
  leer(desde, destino) {
    const hay = Math.max(0, Math.min(destino.length, this.peso - desde));
    if (!hay) return 0;
    if (this.blob) {
      destino.set(new Uint8Array(new FileReaderSync().readAsArrayBuffer(this.blob.slice(desde, desde + hay))));
      return hay;
    }
    const parte = this.datos.subarray(desde, desde + hay);
    destino.set(parte);
    destino.fill(0, parte.length, hay);
    return hay;
  }
  escribir(desde, origen) {
    const fin = desde + origen.length;
    if (!this.propio || fin > this.datos.length) {
      const nuevo = new Uint8Array(Math.max(fin, this.datos.length, 256) * 2);
      nuevo.set(this.datos);
      this.datos = nuevo;
      this.propio = true;
    }
    this.datos.set(origen, desde);
    this.peso = Math.max(this.peso, fin);
    this.fecha = reloj.ahora();
  }
  cortar(peso) {
    this.peso = peso;
    if (this.datos.length > peso) this.datos = this.datos.slice(0, peso);
    this.fecha = reloj.ahora();
  }
}

export class Carpeta {
  constructor(fecha = reloj.ahora()) {
    Object.assign(this, { n: numeros++, tipo: DIR, fecha, hijos: new Map() });
  }
  /** La carpeta de esa ruta; si falta alguna, la crea. */
  crear(ruta) {
    let c = this;
    for (const p of ruta.split('/').filter(Boolean)) {
      if (!c.hijos.has(p)) c.hijos.set(p, new Carpeta());
      c = c.hijos.get(p);
    }
    return c;
  }
  poner(ruta, que) {
    const i = ruta.lastIndexOf('/');
    this.crear(ruta.slice(0, i)).hijos.set(ruta.slice(i + 1), que);
    return que;
  }
  buscar(ruta) {
    let c = this;
    for (const p of ruta.split('/').filter(Boolean)) {
      c = c.hijos?.get(p);
      if (!c) return null;
    }
    return c;
  }
}

/** Un archivo que en realidad es la pantalla o el teclado. */
export class Aparato {
  constructor({ leer = () => new Uint8Array(0), escribir = () => {} }) {
    Object.assign(this, { n: numeros++, tipo: ESPECIAL, peso: 0, fecha: 0, alLeer: leer, alEscribir: escribir });
  }
}

/** Las funciones que el programa espera encontrar. `memoria()` es la suya. */
export function sistema(raiz, memoria, entorno = {}) {
  const variables = Object.entries(entorno).map(([k, v]) => bytes.encode(`${k}=${v}\0`));
  const abiertos = new Map([[3, { que: raiz, lugar: 0, ruta: '/' }]]);
  let proximo = 4;
  const vista = () => new DataView(memoria().buffer);
  const trozo = (p, n) => new Uint8Array(memoria().buffer, p, n);
  const leerTexto = (p, n) => texto.decode(trozo(p, n));
  const poner64 = (p, v) => vista().setBigUint64(p, BigInt(Math.max(0, Math.round(v))), true);

  // Una ruta, a partir de una carpeta abierta: la carpeta donde está y el nombre que tiene ahí.
  const ubicar = (fd, p, n) => {
    const a = abiertos.get(fd);
    if (!a) return { error: ERR.cerrado };
    const partes = [];
    for (const x of leerTexto(p, n).split('/')) {
      if (x === '..') partes.pop();
      else if (x && x !== '.') partes.push(x);
    }
    const nombre = partes.pop();
    let c = a.que;
    for (const x of partes) {
      c = c.hijos?.get(x);
      if (!c) return { error: ERR.noEsta };
      if (c.tipo !== DIR) return { error: ERR.noEsCarpeta };
    }
    return nombre === undefined ? { que: a.que } : { madre: c, nombre, que: c.hijos?.get(nombre) };
  };

  const ficha = (p, q) => {
    const v = vista();
    v.setBigUint64(p, 1n, true);
    v.setBigUint64(p + 8, BigInt(q.n), true);
    v.setUint8(p + 16, q.tipo);
    v.setBigUint64(p + 24, 1n, true);
    v.setBigUint64(p + 32, BigInt(q.peso ?? 0), true);
    for (const d of [40, 48, 56]) v.setBigUint64(p + d, alPrograma(q.fecha), true);
  };

  const recorrer = (iovs, n, f) => {
    let total = 0;
    for (let i = 0; i < n; i++) {
      const v = vista(), p = v.getUint32(iovs + i * 8, true), l = v.getUint32(iovs + i * 8 + 4, true);
      if (!l) continue;
      const hecho = f(p, l);
      total += hecho;
      if (hecho < l) break;
    }
    return total;
  };

  const leer = (fd, iovs, n, desde, salida) => {
    const a = abiertos.get(fd);
    if (!a) return ERR.cerrado;
    if (a.que.tipo === DIR) return ERR.esCarpeta;
    let lugar = desde ?? a.lugar;
    if (a.que.tipo === ESPECIAL) a.datos ??= a.que.alLeer();
    let total;
    try {
      total = recorrer(iovs, n, (p, l) => {
        let hecho;
        if (a.datos) {
          const parte = a.datos.subarray(lugar, lugar + l);
          trozo(p, l).set(parte);
          hecho = parte.length;
        } else hecho = a.que.leer(lugar, trozo(p, l));
        lugar += hecho;
        return hecho;
      });
    } catch (e) {
      // Un archivo de quien mira la página puede cambiar o borrarse mientras tanto.
      if (e instanceof DOMException) return ERR.lectura;
      throw e;
    }
    if (desde === undefined) a.lugar = lugar;
    vista().setUint32(salida, total, true);
    return BIEN;
  };

  const escribir = (fd, iovs, n, desde, salida) => {
    const a = abiertos.get(fd);
    if (!a) {
      if (fd !== 1 && fd !== 2) return ERR.cerrado;
      const total = recorrer(iovs, n, (p, l) => (console.warn(leerTexto(p, l).trimEnd()), l));
      vista().setUint32(salida, total, true);
      return BIEN;
    }
    if (a.que.tipo === DIR) return ERR.esCarpeta;
    let lugar = desde ?? (a.alFinal ? a.que.peso : a.lugar);
    const total = recorrer(iovs, n, (p, l) => {
      if (a.que.tipo === ESPECIAL) a.que.alEscribir(memoria().buffer, p, l);
      else a.que.escribir(lugar, trozo(p, l));
      lugar += l;
      return l;
    });
    if (desde === undefined) a.lugar = lugar;
    vista().setUint32(salida, total, true);
    return BIEN;
  };

  const ponerFechas = (q, mtim, cuales) => {
    if (cuales & 4) q.fecha = delPrograma(mtim);
    else if (cuales & 8) q.fecha = reloj.ahora();
    return BIEN;
  };

  const hechas = {
    args_get: () => BIEN,
    args_sizes_get: (a, b) => (vista().setUint32(a, 0, true), vista().setUint32(b, 0, true), BIEN),
    environ_get: (donde, p) => {
      variables.forEach((v, i) => {
        vista().setUint32(donde + i * 4, p, true);
        trozo(p, v.length).set(v);
        p += v.length;
      });
      return BIEN;
    },
    environ_sizes_get: (a, b) => {
      vista().setUint32(a, variables.length, true);
      vista().setUint32(b, variables.reduce((n, v) => n + v.length, 0), true);
      return BIEN;
    },
    clock_res_get: (_, p) => (vista().setBigUint64(p, 1000000n, true), BIEN),
    clock_time_get: (cual, _, p) => {
      vista().setBigUint64(p, cual === 0 ? alPrograma(reloj.ahora()) : BigInt(Math.round(performance.now() * 1e6)), true);
      return BIEN;
    },
    random_get: (p, n) => {
      for (let i = 0; i < n; i += 65536) crypto.getRandomValues(trozo(p + i, Math.min(65536, n - i)));
      return BIEN;
    },
    sched_yield: () => BIEN,
    // Nadie más usa este disco: no hay nada que esperar.
    poll_oneoff: (_, salida, n, p) => (trozo(salida, n * 32).fill(0), vista().setUint32(p, n, true), BIEN),
    proc_exit: n => { throw new Error(`el programa terminó (${n})`); },

    fd_prestat_get: (fd, p) => {
      if (fd !== 3) return ERR.cerrado;
      vista().setUint32(p, 0, true);
      vista().setUint32(p + 4, 1, true);
      return BIEN;
    },
    fd_prestat_dir_name: (fd, p, n) => (fd !== 3 ? ERR.cerrado : (trozo(p, n).set(bytes.encode('/').subarray(0, n)), BIEN)),
    fd_fdstat_get: (fd, p) => {
      const a = abiertos.get(fd);
      if (!a && fd > 2) return ERR.cerrado;
      trozo(p, 24).fill(0);
      vista().setUint8(p, a ? a.que.tipo : ESPECIAL);
      vista().setUint16(p + 2, a?.alFinal ? 1 : 0, true);
      vista().setBigUint64(p + 8, 0x1fffffffn, true);
      vista().setBigUint64(p + 16, 0x1fffffffn, true);
      return BIEN;
    },
    fd_fdstat_set_flags: () => BIEN,
    fd_close: fd => (abiertos.delete(fd) ? BIEN : ERR.cerrado),
    fd_sync: () => BIEN,
    fd_datasync: () => BIEN,
    fd_advise: () => BIEN,
    fd_allocate: () => BIEN,
    fd_filestat_get: (fd, p) => {
      const a = abiertos.get(fd);
      if (!a) return ERR.cerrado;
      ficha(p, a.que);
      return BIEN;
    },
    fd_filestat_set_size: (fd, n) => (abiertos.get(fd)?.que.cortar(Number(n)), BIEN),
    fd_filestat_set_times: (fd, _, mtim, cuales) => ponerFechas(abiertos.get(fd).que, mtim, cuales),
    fd_read: (fd, iovs, n, p) => leer(fd, iovs, n, undefined, p),
    fd_pread: (fd, iovs, n, desde, p) => leer(fd, iovs, n, Number(desde), p),
    fd_write: (fd, iovs, n, p) => escribir(fd, iovs, n, undefined, p),
    fd_pwrite: (fd, iovs, n, desde, p) => escribir(fd, iovs, n, Number(desde), p),
    fd_tell: (fd, p) => (poner64(p, abiertos.get(fd).lugar), BIEN),
    fd_seek: (fd, cuanto, desde, p) => {
      const a = abiertos.get(fd);
      if (!a) return ERR.cerrado;
      const base = desde === 0 ? 0 : desde === 1 ? a.lugar : a.que.peso ?? 0;
      if (base + Number(cuanto) < 0) return ERR.invalido;
      a.lugar = base + Number(cuanto);
      poner64(p, a.lugar);
      return BIEN;
    },
    fd_readdir: (fd, p, n, desde, usado) => {
      const a = abiertos.get(fd);
      if (!a) return ERR.cerrado;
      if (a.que.tipo !== DIR) return ERR.noEsCarpeta;
      // La lista se toma al empezar, como hace cualquier disco: mientras se lee puede cambiar.
      if (desde === 0n || !a.lista) a.lista = [...a.que.hijos];
      let escrito = 0;
      for (let i = Number(desde); i < a.lista.length && escrito < n; i++) {
        const [nombre, q] = a.lista[i], cuerpo = bytes.encode(nombre), uno = new Uint8Array(24 + cuerpo.length), v = new DataView(uno.buffer);
        v.setBigUint64(0, BigInt(i + 1), true);
        v.setBigUint64(8, BigInt(q.n), true);
        v.setUint32(16, cuerpo.length, true);
        v.setUint8(20, q.tipo);
        uno.set(cuerpo, 24);
        const entra = uno.subarray(0, n - escrito);
        trozo(p + escrito, entra.length).set(entra);
        escrito += entra.length;
      }
      vista().setUint32(usado, escrito, true);
      return BIEN;
    },

    path_filestat_get: (fd, _, p, n, salida) => {
      const u = ubicar(fd, p, n);
      if (u.error) return u.error;
      if (!u.que) return ERR.noEsta;
      ficha(salida, u.que);
      return BIEN;
    },
    path_filestat_set_times: (fd, _, p, n, atim, mtim, cuales) => {
      const u = ubicar(fd, p, n);
      return u.que ? ponerFechas(u.que, mtim, cuales) : u.error ?? ERR.noEsta;
    },
    path_open: (fd, _, p, n, como, derechos, __, marcas, salida) => {
      const u = ubicar(fd, p, n);
      if (u.error) return u.error;
      const crear = como & 1, carpeta = como & 2, exclusivo = como & 4, vaciar = como & 8;
      let q = u.que;
      if (q && crear && exclusivo) return ERR.existe;
      if (!q) {
        if (!crear) return ERR.noEsta;
        q = new Archivo({ fecha: reloj.ahora() });
        u.madre.hijos.set(u.nombre, q);
        cambio(u.madre);
      }
      if (carpeta && q.tipo !== DIR) return ERR.noEsCarpeta;
      if (q.tipo === DIR && derechos & 64n) return ERR.esCarpeta;
      if (vaciar && q.tipo === ARCHIVO) q.cortar(0);
      abiertos.set(proximo, { que: q, lugar: 0, alFinal: Boolean(marcas & 1) });
      vista().setUint32(salida, proximo++, true);
      return BIEN;
    },
    path_create_directory: (fd, p, n) => {
      const u = ubicar(fd, p, n);
      if (u.error) return u.error;
      if (u.que) return ERR.existe;
      u.madre.hijos.set(u.nombre, new Carpeta());
      cambio(u.madre);
      return BIEN;
    },
    path_rename: (fd, p, n, fd2, p2, n2) => {
      const a = ubicar(fd, p, n), b = ubicar(fd2, p2, n2);
      if (a.error || b.error) return a.error || b.error;
      if (!a.que) return ERR.noEsta;
      if (b.que && b.que !== a.que && b.que.tipo === DIR && b.que.hijos.size) return ERR.noVacia;
      a.madre.hijos.delete(a.nombre);
      b.madre.hijos.set(b.nombre, a.que);
      cambio(a.madre);
      cambio(b.madre);
      return BIEN;
    },
    // No hay accesos directos en este disco: nada es un enlace.
    path_readlink: (fd, p, n) => {
      const u = ubicar(fd, p, n);
      return u.error ?? (u.que ? ERR.invalido : ERR.noEsta);
    },
    path_unlink_file: (fd, p, n) => {
      const u = ubicar(fd, p, n);
      if (!u.que) return u.error ?? ERR.noEsta;
      if (u.que.tipo === DIR) return ERR.esCarpeta;
      u.madre.hijos.delete(u.nombre);
      cambio(u.madre);
      return BIEN;
    },
    path_remove_directory: (fd, p, n) => {
      const u = ubicar(fd, p, n);
      if (!u.que) return u.error ?? ERR.noEsta;
      if (u.que.tipo !== DIR) return ERR.noEsCarpeta;
      if (u.que.hijos.size) return ERR.noVacia;
      u.madre.hijos.delete(u.nombre);
      cambio(u.madre);
      return BIEN;
    },
  };
  // Lo que no hace falta contesta que no se puede.
  return new Proxy(hechas, { get: (h, k) => h[k] ?? (() => ERR.sinHacer), has: () => true });
}
