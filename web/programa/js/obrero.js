// Le hace de computadora al programa: le da un disco, una pantalla y un teclado, y lo llama
// cuando pasa algo. Corre aparte para que la página nunca se trabe.

import { Aparato, Archivo, Carpeta, cambios, reloj, sistema } from './disco.js';
import { pincel } from './pincel.js';
import { armar, bajar, CASA, DATOS, suerte } from './casa.js';

const texto = new TextDecoder(), bytes = new TextEncoder();
const decir = (...m) => postMessage(m);

let lienzo, pantalla, codigo, programa, raiz;
let medida = { ancho: 980, alto: 640, escala: 1, oscuro: false }, calmo = false;
let entrada = [], pedido = 0, alarma = 0;
let mirando = `${CASA}/Descargas`, visto = '';
const azar = suerte(Date.now() | 0);

// ------------------------------------------------------------------ cargar

/** Baja el programa y va contando cuánto falta. */
async function traer(url, comprimido) {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`no se pudo bajar el programa (${r.status})`);
  const total = Number(r.headers.get('content-length')) || 0;
  let van = 0;
  const cuenta = new TransformStream({
    transform(t, salida) {
      van += t.length;
      if (total) decir('bajando', Math.min(1, van / total));
      salida.enqueue(t);
    },
  });
  let cuerpo = r.body.pipeThrough(cuenta);
  if (comprimido) cuerpo = cuerpo.pipeThrough(new DecompressionStream('gzip'));
  return WebAssembly.compileStreaming(new Response(cuerpo, { headers: { 'content-type': 'application/wasm' } }));
}

/** Prende la computadora: disco nuevo, programa recién abierto. */
async function prender() {
  clearTimeout(alarma);
  programa = null;
  reloj.adelanto = 0;
  entrada = [];
  raiz = new Carpeta();
  await armar(raiz);
  raiz.crear('/Papelera');
  raiz.poner('/dev/entrada', new Aparato({
    leer: () => {
      const v = entrada;
      entrada = [];
      return bytes.encode(v.map(x => JSON.stringify(x)).join('\n'));
    },
  }));
  raiz.poner('/dev/pantalla', new Aparato({ escribir: pantalla.recibir }));
  raiz.poner('/dev/mensajes', new Aparato({ escribir: (m, p, n) => decir(...JSON.parse(texto.decode(new Uint8Array(m, p, n)))) }));
  pantalla.limpiar();
  const wasi = sistema(raiz, () => exports.memory, { HOME: CASA, ORGANIZADOR_HOME: DATOS, ...(calmo ? { SIN_ANIMACIONES: '1' } : {}) });
  const { exports } = await WebAssembly.instantiate(codigo, { wasi_snapshot_preview1: wasi });
  exports._initialize?.();
  exports.abrir();
  programa = exports;
  entrada.push(['abrir', `${CASA}/Descargas`]);
  mirando = `${CASA}/Descargas`;
  visto = '';
  ultimos = -1;
  vigiladas = new Map([[mirando, -1]]);
  dibujar();
}

// ------------------------------------------------------------------ dibujar

const pronto = () => {
  if (!pedido && programa) pedido = requestAnimationFrame(dibujar);
};

function dibujar() {
  pedido = 0;
  clearTimeout(alarma);
  if (!programa) return;
  const { ancho, alto, escala, oscuro } = medida;
  entrada.unshift(['ventana', performance.now() / 1000, ancho, alto, escala, Number(oscuro), pantalla.lado]);
  let falta;
  try {
    falta = programa.cuadro();
  } catch (e) {
    programa = null;
    console.error(e);
    decir('roto');
    return;
  }
  mirar();
  if (falta < 12) pronto();
  else if (falta < 2 ** 31) alarma = setTimeout(pronto, falta);
}

function medir(m) {
  medida = m;
  const w = Math.round(m.ancho * m.escala), h = Math.round(m.alto * m.escala);
  if (lienzo.width !== w || lienzo.height !== h) {
    lienzo.width = w;
    lienzo.height = h;
    dibujar();
  } else pronto();
}

// ------------------------------------------------------------------ el disco, visto desde afuera

let ultimos = -1, vigiladas = new Map();

/** Si cambió algo en la carpeta que se está mirando, lo cuenta. */
function mirar() {
  if (cambios.n === ultimos) return;
  ultimos = cambios.n;
  for (const [ruta, habia] of vigiladas) {
    const n = [...raiz.buscar(ruta)?.hijos.values() ?? []].filter(q => !q.hijos).length;
    if (n === habia) continue;
    vigiladas.set(ruta, n);
    decir('sueltos', ruta, n);
  }
  const c = raiz.buscar(mirando);
  const hijos = c?.hijos ? [...c.hijos].map(([nombre, q]) => (q.hijos ? [nombre, q.hijos.size, 1] : [nombre, q.peso, 0])) : null;
  const nuevo = JSON.stringify([mirando, hijos]);
  if (nuevo === visto) return;
  visto = nuevo;
  decir('carpeta', mirando, hijos);
}

const hacer = {
  medir,
  mirando(ruta) {
    mirando = ruta;
    ultimos = -1;
    mirar();
  },
  async bajar() {
    const nombre = await bajar(raiz, azar);
    cambios.n++;
    entrada.push(['mirar']);
    decir('bajado', nombre);
    pronto();
  },
  /** Pasa un día en un momento: sirve para ver trabajar al que cuida las carpetas. */
  adelantar() {
    // Revisa cada quince minutos y espera un día desde que vio cada archivo: que primero lo vea.
    for (const paso of [16 * 60000, 24 * 3600000]) {
      reloj.adelanto += paso;
      entrada.push(['mirar']);
      dibujar();
    }
    decir('hora', reloj.ahora());
  },
  /** Una carpeta de quien está mirando la página. Los archivos no se copian ni salen de acá. */
  traida(nombre, archivos) {
    const ruta = `/Tu computadora/${nombre}`;
    // Traída otra vez, empieza de nuevo: no se mezcla con lo que quedó de la anterior.
    raiz.crear('/Tu computadora').hijos.delete(nombre);
    raiz.crear(ruta);
    for (const [donde, a] of archivos) {
      if (a) raiz.poner(`${ruta}/${donde}`, new Archivo({ peso: a.size, fecha: a.lastModified, blob: a }));
      else raiz.crear(`${ruta}/${donde}`);
    }
    vigiladas.set(ruta, -1);
    entrada.push(['traer', ruta]);
    hacer.mirando(ruta);
    pronto();
  },
  /** Abre una carpeta, o manda el contenido de un archivo para mostrarlo. */
  ver(ruta) {
    const a = raiz.buscar(ruta);
    if (a?.hijos) {
      hacer.mirando(ruta);
      decir('abierta', ruta);
    } else decir('visto', ruta, a?.blob ?? (a?.datos ? new Blob([a.datos]) : null));
  },
  async reiniciar() {
    decir('empezando');
    await prender();
    decir('listo', reloj.ahora());
  },
};

onmessage = async ({ data }) => {
  if (data.lienzo) {
    try {
      ({ lienzo } = data);
      ({ medida, calmo } = data);
      lienzo.width = Math.round(medida.ancho * medida.escala);
      lienzo.height = Math.round(medida.alto * medida.escala);
      pantalla = pincel(lienzo);
      if (!pantalla) throw new Error('este navegador no tiene WebGL 2');
      // Pasa si se reinicia la placa de video, o si el teléfono se la saca a la página.
      lienzo.addEventListener('webglcontextlost', () => {
        programa = null;
        decir('roto');
      });
      codigo = await traer(data.programa, data.comprimido).catch(e => {
        // Compilarlo puede fallar por el navegador; lo demás es que no llegó entero.
        if (!(e instanceof WebAssembly.CompileError)) decir('no llega');
        throw e;
      });
      await prender();
      decir('listo', reloj.ahora());
    } catch (e) {
      console.error(e);
      if (codigo || !pantalla || e instanceof WebAssembly.CompileError) decir('no anda');
    }
    return;
  }
  const [que, ...datos] = data;
  if (Object.hasOwn(hacer, que)) return hacer[que](...datos);
  entrada.push(data);
  pronto();
};
