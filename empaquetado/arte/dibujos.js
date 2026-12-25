// Los dibujos del programa: el ícono y las imágenes del instalador.
// Corre dentro del navegador, sobre un canvas; lo llama `generar.mjs`.

const AMARILLO = '#ffc531';
const TINTA = '#16202e';

// ----- Ícono -----

// Una versión por tamaño, con las medidas en píxeles enteros para que los bordes queden
// nítidos. En los chicos los cuadraditos son más grandes, y el que está cayendo no va girado:
// con tres, cuatro o cinco píxeles de lado, girado es una mancha.
//
// carpeta: [x, y, ancho, alto, radio], pestana: [ancho, alto, caída, radio]
// lado y radio de los cuadraditos; fila: [x de cada uno, y]; arriba: [x, y]; cae: [x, y, giro]
const ICONOS = {
  16: {
    carpeta: [0, 1, 15, 13, 2], pestana: [5, 2, 2, 0], lado: 3, radio: 0,
    fila: [[2, 6, 10], 9], arriba: [2, 5], cae: [8, 4, 0],
  },
  20: {
    carpeta: [1, 2, 18, 16, 2.5], pestana: [6, 2, 2, 0], lado: 4, radio: 0.6,
    fila: [[3, 8, 13], 12], arriba: [3, 7], cae: [10, 6, 0],
  },
  24: {
    carpeta: [0, 3, 23, 19, 3], pestana: [8, 2, 2, 1], lado: 5, radio: 1,
    fila: [[3, 9, 15], 14], arriba: [3, 8], cae: [11, 6, 0],
  },
  32: {
    carpeta: [1, 4, 30, 24, 4], pestana: [12, 3, 3, 2], lado: 6, radio: 1.5,
    fila: [[5, 13, 21], 19], arriba: [5, 11], cae: [14.4, 9.4, 18],
  },
  40: {
    carpeta: [1, 4, 38, 31, 5], pestana: [15, 4, 3.5, 3], lado: 8, radio: 2,
    fila: [[6, 16, 26], 24], arriba: [6, 14], cae: [18, 11.6, 18],
  },
  48: {
    carpeta: [2, 6, 45, 36, 5.5], pestana: [18, 4, 4, 4], lado: 9, radio: 2.3,
    fila: [[9, 20, 31], 28], arriba: [9, 17], cae: [22, 14.2, 18],
  },
  64: {
    carpeta: [2, 8, 60, 48, 7.5], pestana: [24, 6, 6, 6], lado: 12, radio: 3,
    fila: [[12, 26, 40], 36], arriba: [12, 22], cae: [28.4, 18.4, 18],
  },
  128: {
    carpeta: [4, 16, 120, 96, 15], pestana: [48, 12, 12, 12], lado: 22, radio: 5.6,
    fila: [[27, 53, 79], 73], arriba: [27, 47], cae: [58, 40, 18],
  },
  256: {
    carpeta: [8, 32, 240, 192, 30], pestana: [97, 24, 23, 24], lado: 42, radio: 10.8,
    fila: [[56, 107, 158], 146], arriba: [56, 95], cae: [116, 81, 18],
  },
};

function cuadradito(c, x, y, lado, radio, giro, color) {
  c.save();
  c.translate(x + lado / 2, y + lado / 2);
  c.rotate((giro * Math.PI) / 180);
  c.beginPath();
  c.roundRect(-lado / 2, -lado / 2, lado, lado, radio);
  c.fillStyle = color;
  c.fill();
  c.restore();
}

function icono(c, tamano = c.canvas.width) {
  const { carpeta, pestana, lado, radio, fila, arriba, cae } = ICONOS[tamano];
  const [x, y, ancho, alto, r] = carpeta;
  const [pAncho, pAlto, caida, pRadio] = pestana;
  const [derecha, abajo] = [x + ancho, y + alto];
  c.beginPath();
  c.moveTo(x, y + r);
  c.arcTo(x, y, x + r, y, r);
  c.arcTo(x + pAncho, y, x + pAncho + caida, y + pAlto, pRadio);
  c.lineTo(x + pAncho + caida, y + pAlto);
  c.arcTo(derecha, y + pAlto, derecha, abajo, r);
  c.arcTo(derecha, abajo, x, abajo, r);
  c.arcTo(x, abajo, x, y, r);
  c.closePath();
  c.fillStyle = AMARILLO;
  c.fill();
  for (const fx of fila[0]) cuadradito(c, fx, fila[1], lado, radio, 0, TINTA);
  cuadradito(c, ...arriba, lado, radio, 0, TINTA);
  cuadradito(c, cae[0], cae[1], lado, radio, cae[2], TINTA);
}

// ----- Asistente -----

// Los colores de cada categoría son los mismos que usa la ventana.
const TEMAS = {
  claro: {
    fondo: '#e6ebf0',
    colores: ['#09a37f', '#c40132', '#5275eb', '#6d30a6', '#cf6c0c', '#db6abe', '#35630a', '#a3aebb'],
  },
  oscuro: {
    fondo: '#101924',
    colores: ['#147f64', '#ca3a3a', '#4a6de5', '#b07ef6', '#d08d06', '#c245a5', '#1db870', '#5f6f82'],
  },
};

// Cuántos archivos hay de cada categoría, en el orden en que se apilan, y cuántos de ellos
// todavía están en el aire en la imagen del principio aunque su fila ya esté armada.
const CANTIDADES = [24, 17, 14, 9, 8, 6, 10, 3];
const DEMORADOS = [0, 0, 0, 0, 2, 2, 3, 0];
const POR_FILA = 10;
const SEMILLA = 7;

function azar(semilla) {
  let s = semilla;
  return () => (s = (s * 16807) % 2147483647) / 2147483647;
}

// La imagen alta que va a la izquierda. `listo` es la del final, con cada archivo en su fila. La
// del principio es la misma escena a mitad de camino: cuanto más arriba está el lugar de un
// archivo, más le falta para llegar.
function asistente(c, tema, listo) {
  const { width: ancho, height: alto } = c.canvas;
  const { fondo, colores } = TEMAS[tema];
  c.fillStyle = fondo;
  c.fillRect(0, 0, ancho, alto);

  const escala = ancho / 202;
  const lado = Math.round(12 * escala);
  const paso = lado + Math.round(3 * escala);
  const separacion = Math.round(10 * escala);
  const margen = Math.round((ancho - (POR_FILA * paso - (paso - lado))) / 2);

  const archivos = [];
  let y = 0;
  CANTIDADES.forEach((cantidad, categoria) => {
    for (let i = 0; i < cantidad; i++) {
      archivos.push({
        categoria,
        x: (i % POR_FILA) * paso,
        y: y + Math.floor(i / POR_FILA) * paso,
        demorado: i >= cantidad - DEMORADOS[categoria],
      });
    }
    y += Math.ceil(cantidad / POR_FILA) * paso + separacion;
  });
  const abajo = alto - margen - lado;
  const primera = abajo - Math.max(...archivos.map((a) => a.y));

  const al = azar(SEMILLA);
  const puestos = [];
  for (const a of archivos.reverse()) {
    a.x += margen;
    a.y += primera;
    const llego = a.demorado ? 0 : suave((a.y - primera) / (abajo - primera), 0.42, 0.74);
    if (!listo && llego < 1) Object.assign(a, enElAire(a, 1 - llego));
    cuadradito(c, a.x, a.y, lado, lado * 0.26, a.giro ?? 0, colores[a.categoria]);
    puestos.push(a);
  }

  // Un lugar entre el azar y el destino; algunos todavía no entraron por arriba. De varios
  // intentos queda el más separado de los demás: amontonados parecen una mancha.
  function enElAire(a, falta) {
    let mejor = { distancia: -1 };
    for (let i = 0; i < 30; i++) {
      const x = a.x + (margen * 0.4 + al() * (ancho - margen * 0.8 - lado) - a.x) * falta;
      const y = a.y + ((al() * 0.95 - 0.4) * alto - a.y) * falta;
      const distancia = Math.min(lado * 2.4, ...puestos.map((p) => Math.hypot(p.x - x, p.y - y)));
      if (distancia > mejor.distancia) mejor = { x, y, distancia };
    }
    return { x: mejor.x, y: mejor.y, giro: (al() * 90 - 45) * Math.min(1, falta * 1.6) };
  }
}

function suave(x, desde, hasta) {
  const t = Math.min(1, Math.max(0, (x - desde) / (hasta - desde)));
  return t * t * (3 - 2 * t);
}

// La chica, arriba a la derecha en las páginas de adentro: el ícono con aire alrededor. Solo se
// agranda al doble, para que los bordes sigan cayendo en píxeles enteros.
function chica(c) {
  const lugar = c.canvas.width * 0.7;
  let [lado, veces] = [16, 1];
  for (const t of Object.keys(ICONOS).map(Number)) {
    for (const v of [2, 1]) {
      if (t * v <= lugar && t * v >= lado * veces) [lado, veces] = [t, v];
    }
  }
  const margen = Math.round((c.canvas.width - lado * veces) / 2);
  c.translate(margen, margen);
  c.scale(veces, veces);
  icono(c, lado);
}

// Todo junto, a tamaño real y ampliado, para mirarlo antes de darlo por bueno.
function muestra(donde) {
  const lienzo = (nombre, ancho, alto, ...argumentos) => {
    const l = document.createElement('canvas');
    [l.width, l.height] = [ancho, alto];
    globalThis.dibujos[nombre](l.getContext('2d'), ...argumentos);
    return l.toDataURL();
  };
  const imagen = (url, ancho, fondo) =>
    `<img src="${url}" width="${ancho}" style="background:${fondo};padding:8px;image-rendering:pixelated">`;
  donde.style.cssText = 'margin:0;background:#8a8a8a;font:13px sans-serif';
  donde.innerHTML = Object.keys(ICONOS)
    .map(Number)
    .map((t) => {
      const url = lienzo('icono', t, t);
      const ampliado = t * Math.max(1, Math.floor(256 / t));
      return `<div>${t}<br>${['#fff', '#f3f3f3', '#202020', '#0078d4'].map((f) => imagen(url, t, f)).join('')}
        ${['#fff', '#202020'].map((f) => (t < 256 ? imagen(url, ampliado, f) : '')).join('')}</div>`;
    })
    .concat(
      [['claro', '#fff'], ['oscuro', '#202020']].map(([tema, fondo]) =>
        [false, true]
          .map((listo) => imagen(lienzo('asistente', 202, 386, tema, listo), 202, fondo))
          .concat(imagen(lienzo('asistente', 534, 1022, tema, false), 534, fondo))
          .concat([58, 77, 97, 116, 143, 159].map((t) => imagen(lienzo('chica', t, t), t, fondo)))
          .join(''),
      ),
    )
    .join('');
}

globalThis.dibujos = { ICONOS, icono, asistente, chica, muestra };
