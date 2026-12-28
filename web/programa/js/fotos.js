// Las fotos de Juli. Se dibujan en el momento, así que no hay ninguna para bajar.

const ANCHO = 320, ALTO = 240;
const CIELOS = [['#5a86c4', '#c9c3bf'], ['#e06a5a', '#f6bd84'], ['#4d88bf', '#a8cbe4'], ['#66478c', '#c77f93'], ['#7eada6', '#d3e2d3'], ['#ee9b57', '#f9d08d'], ['#234063', '#6f9cb4'], ['#b4687f', '#e9b9b0']];
const TIERRAS = [['#5b8f55', '#40704c', '#2b4a3e'], ['#7d5673', '#5b4160', '#3a2b48'], ['#5480a8', '#345a80', '#25374f']];

const lienzo = () => {
  const c = new OffscreenCanvas(ANCHO, ALTO), x = c.getContext('2d');
  return [c, x];
};
const cielo = (x, [a, b]) => {
  const g = x.createLinearGradient(0, 0, 0, ALTO * 0.8);
  g.addColorStop(0, a);
  g.addColorStop(1, b);
  x.fillStyle = g;
  x.fillRect(0, 0, ANCHO, ALTO);
};
const redondo = (x, cx, cy, radio, color) => {
  x.fillStyle = color;
  x.beginPath();
  x.arc(cx, cy, radio, 0, 7);
  x.fill();
};

const PAISAJES = [
  // Sierras.
  (x, r) => {
    cielo(x, r.una(CIELOS));
    redondo(x, r.entre(50, 270), r.entre(40, 95), r.entre(11, 21), '#fff3d6');
    r.una(TIERRAS).forEach((color, i) => {
      x.fillStyle = color;
      x.beginPath();
      x.moveTo(0, ALTO);
      for (let k = 0; k <= 7; k++) x.lineTo((k * ANCHO) / 7, 118 + i * 34 + r.entre(-24, 22));
      x.lineTo(ANCHO, ALTO);
      x.fill();
    });
  },
  // El mar.
  (x, r) => {
    const [arriba, abajo] = r.una(CIELOS), sol = r.entre(80, 240);
    cielo(x, [arriba, abajo]);
    redondo(x, sol, 128, 26, '#fff3d6');
    x.fillStyle = r.una(['#2c5d7c', '#1f4a63', '#3a6f7f']);
    x.fillRect(0, 138, ANCHO, 72);
    x.fillStyle = 'rgba(255,243,214,.55)';
    for (let k = 0; k < 9; k++) x.fillRect(sol - 26 + r.entre(-8, 8) + k * 2, 143 + k * 7, 52 - k * 4, 3);
    x.fillStyle = '#e3c794';
    x.beginPath();
    x.moveTo(0, 214);
    x.quadraticCurveTo(170, r.entre(188, 206), ANCHO, 208);
    x.lineTo(ANCHO, ALTO);
    x.lineTo(0, ALTO);
    x.fill();
  },
  // La ciudad de noche.
  (x, r) => {
    cielo(x, r.una([CIELOS[6], CIELOS[3], ['#1b2740', '#495f86']]));
    redondo(x, r.entre(40, 280), r.entre(30, 60), 13, '#fff3d6');
    for (const [color, base] of [['#33476a', 92], ['#1c2a42', 128]]) {
      for (let k = -6; k < ANCHO;) {
        const w = r.entre(26, 48), y = base + r.entre(-26, 34);
        x.fillStyle = color;
        x.fillRect(k, y, w, ALTO);
        x.fillStyle = '#ffd778';
        for (let a = k + 6; a < k + w - 7; a += 9) for (let b = y + 9; b < ALTO; b += 13) if (r() < 0.34) x.fillRect(a, b, 4, 6);
        k += w + 2;
      }
    }
  },
  // Un cumpleaños.
  (x, r) => {
    x.fillStyle = r.una(['#f3dcc6', '#dbe7ea', '#f1d5d8']);
    x.fillRect(0, 0, ANCHO, ALTO);
    for (let k = 0; k < 7; k++) {
      const a = 24 + k * 45 + r.entre(-10, 10), b = r.entre(36, 110), color = r.una(['#e2574c', '#f2b134', '#2f9c95', '#4d7fc4', '#d96f9a', '#8a62b8']);
      x.strokeStyle = 'rgba(60,50,50,.35)';
      x.beginPath();
      x.moveTo(a, b);
      x.quadraticCurveTo(a + 10, 160, ANCHO / 2, 210);
      x.stroke();
      x.fillStyle = color;
      x.beginPath();
      x.ellipse(a, b, 21, 26, 0, 0, 7);
      x.fill();
      redondo(x, a - 7, b - 9, 5, 'rgba(255,255,255,.45)');
    }
    x.fillStyle = '#7a4a34';
    x.fillRect(104, 186, 112, 40);
    x.fillStyle = '#fff6ea';
    x.fillRect(104, 178, 112, 16);
    for (const a of [130, 160, 190]) {
      x.fillStyle = '#4d7fc4';
      x.fillRect(a - 2, 158, 4, 20);
      redondo(x, a, 154, 4, '#f2b134');
    }
  },
];

const captura = (x, r) => {
  const oscura = r() < 0.4, color = r.una(['#2f7fd1', '#1f9c8a', '#d1572f', '#7a52c7', '#d19a1f']);
  x.fillStyle = oscura ? '#232a35' : '#f4f6f8';
  x.fillRect(0, 0, ANCHO, ALTO);
  x.fillStyle = color;
  x.fillRect(0, 0, ANCHO, 26);
  x.fillStyle = oscura ? '#2f3846' : '#e2e7ec';
  x.fillRect(0, 26, 74, ALTO);
  for (let k = 0; k < 7; k++) {
    x.fillStyle = oscura ? '#4b5668' : '#c3ccd5';
    x.fillRect(12, 42 + k * 22, r.entre(28, 52), 7);
    x.fillRect(92, 44 + k * 24, r.entre(90, 210), 7);
  }
  x.fillStyle = color;
  x.fillRect(92, 204, 62, 20);
};

const guardar = async (dibujo, r, como) => {
  const [c, x] = lienzo();
  dibujo(x, r);
  return new Uint8Array(await (await c.convertToBlob(como)).arrayBuffer());
};

export async function retratar(r, cuantas, cuantasCapturas) {
  const fotos = [], capturas = [];
  // De a una: así la suerte sale siempre en el mismo orden.
  for (let i = 0; i < cuantas; i++) fotos.push(guardar(PAISAJES[i === 0 || i === 2 ? 3 : i % PAISAJES.length], r, { type: 'image/jpeg', quality: 0.82 }));
  for (let i = 0; i < cuantasCapturas; i++) capturas.push(guardar(captura, r, { type: 'image/png' }));
  return { fotos: await Promise.all(fotos), capturas: await Promise.all(capturas) };
}
