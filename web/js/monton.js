// La portada: un montón de archivos sueltos que se guardan con un clic y vuelven con otro.

import { Mundo, caja } from './fisica.js';

const CARPETAS = [
  ['Imágenes', 'imagenes'], ['PDF', 'pdf'], ['Documentos', 'documentos'], ['Videos', 'videos'],
  ['Música', 'musica'], ['Comprimidos', 'comprimidos'], ['Hojas de cálculo', 'planillas'], ['Programas', 'programas'],
];

// Los que se leen. Cualquiera tiene alguno de estos.
const CON_NOMBRE = [
  ['documentos', 'final FINAL ahora sí.docx'], ['pdf', 'factura_8841.pdf'], ['imagenes', 'Captura de pantalla 143.png'], ['programas', 'SteamSetup (1).exe'],
  ['imagenes', 'IMG-20260114-WA0007.jpg'], ['pdf', 'descarga (17).pdf'], ['videos', 'cumple abuela.mp4'], ['documentos', 'Sin título 1.docx'],
  ['planillas', 'gastos.xlsx'], ['imagenes', 'perro.jpeg'], ['comprimidos', 'fotos-12.zip'], ['musica', 'Track 07.mp3'],
  ['pdf', 'Manual lavarropas.pdf'], ['documentos', 'asdasd.txt'], ['imagenes', 'vacaciones (8).jpg'], ['pdf', 'CV actualizado (3).pdf'],
  ['programas', 'driver-impresora.exe'], ['planillas', 'presupuesto 2026.xlsx'], ['musica', 'audio de Marce.opus'], ['videos', 'VID-20260614-WA0003.mp4'],
  ['imagenes', 'meme.png'], ['comprimidos', 'juego.rar'], ['documentos', 'receta torta.docx'], ['pdf', 'Boleta 392.pdf'],
];
const SOLAS = ['imagenes', 'pdf', 'imagenes', 'documentos', 'videos', 'imagenes', 'musica', 'pdf', 'imagenes', 'comprimidos', 'imagenes', 'documentos', 'programas', 'imagenes', 'pdf', 'videos', 'imagenes', 'planillas', 'documentos', 'imagenes', 'musica', 'pdf', 'imagenes', 'comprimidos', 'imagenes', 'documentos', 'imagenes', 'videos', 'pdf', 'imagenes'];

const PASO = 1 / 120;
const BORDE = 12;
const entre = (a, b) => a + Math.random() * (b - a);
const suave = t => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2);
const icono = c => `<i class="c-${c}"><svg viewBox="0 0 20 20"><use href="#i-${c}"/></svg></i>`;

export function monton(zona, texto, boton, dice) {
  const calmo = matchMedia('(prefers-reduced-motion: reduce)');
  const rotulo = boton.querySelector('span');
  let mundo, paredes, fichas = [], ancho = 0, alto = 0;
  let modo = 'suelto', agarrada = null, andando = false, aLaVista = true, anterior = 0, sobra = 0;

  // ---------------------------------------------------------------- armar
  zona.innerHTML = ['atras', 'frente'].map(capa => `<div class="carpetas ${capa}">${CARPETAS.map(([nombre, c], n) => `<div data-c="${c}" style="--n:${n}">${capa === 'frente' ? `<div class="solapa"><strong>${nombre}</strong><small></small></div>` : '<i class="fondo"></i><i class="papel"></i>'}</div>`).join('')}</div>`).join('');
  const deAtras = {}, deFrente = {};
  for (const d of zona.querySelectorAll('.atras > div')) deAtras[d.dataset.c] = d;
  for (const d of zona.querySelectorAll('.frente > div')) deFrente[d.dataset.c] = d;

  function armar() {
    fichas.forEach(f => f.nodo.remove());
    ancho = zona.clientWidth;
    alto = zona.clientHeight;
    const chico = ancho < 720;
    const todas = CON_NOMBRE.flatMap((f, i) => [f, ...(SOLAS[i] ? [[SOLAS[i]]] : [])]).map(([c, nombre]) => {
      const nodo = document.createElement('div');
      nodo.className = nombre ? 'ficha' : 'ficha sola';
      nodo.innerHTML = icono(c) + (nombre ?? '');
      zona.append(nodo);
      return { nodo, c, nombre };
    });
    // Tantos como para llenar el lugar que deja el texto, sin taparlo.
    let lugar = lugarLibre() * 0.6;
    fichas = todas.filter((f, i) => {
      f.w = f.nodo.offsetWidth;
      f.h = f.nodo.offsetHeight;
      const entra = i < 12 || lugar > 0;
      lugar -= f.w * f.h;
      if (!entra) f.nodo.remove();
      return entra;
    });
    fichas.sort(() => Math.random() - 0.5);
    mundo = new Mundo();
    paredes = [caja(9000, 400, { fija: true }), caja(400, 20000, { fija: true }), caja(400, 20000, { fija: true })];
    medir();
    fichas.forEach((f, i) => {
      const { w, h } = f;
      // Más hacia la derecha: a la izquierda está el texto.
      const x = Math.random() < 0.74 && !chico ? entre(ancho * 0.42, ancho - w / 2 - BORDE) : entre(w / 2 + BORDE, ancho - w / 2 - BORDE);
      f.caja = caja(w, h, { x, y: -h - i * (chico ? 30 : 34), giro: entre(-0.6, 0.6) });
      f.caja.vy = 500;
      // Los que tienen nombre caen buscando quedar derechos, así se leen.
      f.caja.endereza = f.nombre ? 26 : 0;
      f.nodo.style.visibility = 'visible';
    });
    mundo.cajas = [...paredes, ...fichas.map(f => f.caja)];
    mundo.despertar();
    contar();
  }

  /** Los píxeles que quedan libres abajo del texto, y un poco del costado. */
  function lugarLibre() {
    const z = zona.getBoundingClientRect(), t = texto.getBoundingClientRect();
    const abajo = z.bottom - BORDE - t.bottom - 20, costado = Math.max(0, z.right - BORDE - t.right);
    return Math.max(0, abajo) * (ancho - 2 * BORDE) + costado * t.height * 0.16;
  }

  function medir() {
    ancho = zona.clientWidth;
    alto = zona.clientHeight;
    Object.assign(paredes[0], { x: ancho / 2, y: alto - BORDE + 200 });
    Object.assign(paredes[1], { x: BORDE - 200, y: alto / 2 });
    Object.assign(paredes[2], { x: ancho - BORDE + 200, y: alto / 2 });
  }

  // ---------------------------------------------------------------- dibujar
  function pintar() {
    for (const f of fichas) {
      const { x, y, giro } = f.caja;
      f.nodo.style.transform = `translate3d(${(x - f.w / 2).toFixed(1)}px,${(y - f.h / 2).toFixed(1)}px,0) rotate(${giro.toFixed(3)}rad)${f.escala && f.escala !== 1 ? ` scale(${f.escala.toFixed(3)})` : ''}`;
    }
  }

  function andar() {
    if (andando || !aLaVista || !mundo) return;
    andando = true;
    anterior = performance.now();
    requestAnimationFrame(cuadro);
  }

  function cuadro(t) {
    const dt = Math.min(0.05, Math.max(0, (t - anterior) / 1000));
    anterior = t;
    let sigue = false;
    if (modo === 'suelto') {
      for (sobra += dt; sobra >= PASO; sobra -= PASO) {
        llevar();
        mundo.paso(PASO);
      }
      sigue = !mundo.quieto || agarrada;
    } else sigue = volar(t);
    pintar();
    andando = Boolean(sigue) && aLaVista;
    if (andando) requestAnimationFrame(cuadro);
  }

  // ---------------------------------------------------------------- guardar y devolver
  const boca = c => {
    const d = deFrente[c], fila = d.parentElement;
    return [fila.offsetLeft + d.offsetLeft + d.offsetWidth / 2, fila.offsetTop + d.offsetTop + d.offsetHeight * 0.22, d.offsetWidth];
  };

  function ordenar() {
    modo = 'ordenando';
    boton.disabled = true;
    agarrada = null;
    zona.classList.add('ordenado');
    const llegaron = {};
    for (const [, c] of CARPETAS) {
      llegaron[c] = 0;
      deFrente[c].querySelector('small').textContent = '0 archivos';
    }
    const ya = performance.now(), van = {};
    [...fichas].sort((a, b) => a.caja.y - b.caja.y).forEach((f, i) => {
      const [x, y, w] = boca(f.c), b = f.caja, vueltas = Math.round(b.giro / Math.PI) * Math.PI;
      van[f.c] = (van[f.c] ?? 0) + 1;
      f.vuelo = {
        desde: ya + 190 + i * (fichas.length > 40 ? 19 : 30), dura: entre(480, 640), x0: b.x, y0: b.y, g0: b.giro, g1: vueltas,
        x1: x + entre(-0.22, 0.22) * w, y1: y, escala: Math.min(0.72, (w * 0.62) / f.w),
        llega() {
          const n = ++llegaron[f.c];
          deFrente[f.c].querySelector('small').textContent = n === 1 ? '1 archivo' : `${n} archivos`;
          deAtras[f.c].classList.add('con');
          if (n === van[f.c]) deFrente[f.c].classList.remove('abierta');
        },
      };
    });
    andar();
  }

  /** Mueve lo que está en el aire. Devuelve si queda algo. */
  function volar(t) {
    let quedan = 0;
    for (const f of fichas) {
      const v = f.vuelo;
      if (!v) continue;
      quedan++;
      const k = Math.min(1, (t - v.desde) / v.dura);
      if (k < 0) continue;
      const ida = suave(Math.min(1, k / 0.8)), adentro = Math.max(0, (k - 0.8) / 0.2);
      if (k > 0.35) deFrente[f.c].classList.toggle('abierta', true);
      const cima = Math.min(v.y0, v.y1) - 90;
      f.caja.x = v.x0 + (v.x1 - v.x0) * ida;
      f.caja.y = (1 - ida) ** 2 * v.y0 + 2 * ida * (1 - ida) * cima + ida ** 2 * (v.y1 - 26) + adentro * 74;
      f.caja.giro = v.g0 + (v.g1 - v.g0) * ida;
      f.escala = 1 + (v.escala - 1) * ida;
      if (k === 1) {
        f.vuelo = null;
        f.nodo.style.visibility = 'hidden';
        quedan--;
        v.llega();
      }
    }
    if (quedan) return true;
    if (modo === 'ordenando') terminar();
    return false;
  }

  function terminar() {
    modo = 'ordenado';
    boton.disabled = false;
    rotulo.textContent = 'Deshacer';
    dice.textContent = `Listo, ${fichas.length} archivos ordenados. Quedaron en ${CARPETAS.length} carpetas.`;
  }

  function soltar() {
    boton.disabled = true;
    modo = 'suelto';
    sobra = 0;
    medir();
    Object.values(deAtras).forEach(d => d.classList.remove('con'));
    zona.classList.add('volviendo');
    zona.classList.remove('ordenado');
    mundo.cajas = [...paredes];
    mundo.despertar();
    [...fichas].sort(() => Math.random() - 0.5).forEach((f, i) => setTimeout(() => {
      const [x, y] = boca(f.c), chico = ancho < 720;
      f.escala = 1;
      Object.assign(f.caja, { x: Math.max(f.w / 2 + BORDE, Math.min(ancho - f.w / 2 - BORDE, x)), y: y - 30, giro: entre(-0.5, 0.5), vx: entre(-420, 420) + (ancho * 0.58 - x) * 0.7, vy: -entre(chico ? 500 : 800, chico ? 900 : 1500), vg: entre(-7, 7) });
      f.nodo.style.visibility = 'visible';
      mundo.cajas.push(f.caja);
      mundo.despertar();
      andar();
      if (i === fichas.length - 1) {
        boton.disabled = false;
        zona.classList.remove('volviendo');
        contar();
        dice.textContent = 'Volvieron a donde estaban.';
      }
    }, i * 13));
  }

  function contar() {
    boton.disabled = false;
    rotulo.textContent = `Ordenar ${fichas.length} archivos`;
  }

  /** Para quien pidió menos movimiento: todo pasa sin viaje. */
  function deUna() {
    if (modo === 'suelto') {
      zona.classList.add('ordenado');
      for (const [, c] of CARPETAS) deFrente[c].querySelector('small').textContent = `${fichas.filter(f => f.c === c).length} archivos`;
      fichas.forEach(f => (f.nodo.style.visibility = 'hidden'));
      terminar();
    } else {
      zona.classList.remove('ordenado');
      fichas.forEach(f => (f.nodo.style.visibility = 'visible'));
      modo = 'suelto';
      contar();
      dice.textContent = 'Volvieron a donde estaban.';
    }
  }

  // ---------------------------------------------------------------- agarrar
  function llevar() {
    if (!agarrada) return;
    const { f, x, y } = agarrada, b = f.caja;
    b.vx = (x - b.x) * 16;
    b.vy = (y - b.y) * 16;
    b.vg *= 0.9;
  }
  zona.addEventListener('pointerdown', e => {
    const f = fichas.find(f => f.nodo === e.target.closest('.ficha'));
    if (!f || modo !== 'suelto' || calmo.matches) return;
    const r = zona.getBoundingClientRect(), dx = f.caja.x - (e.clientX - r.left), dy = f.caja.y - (e.clientY - r.top);
    const seguir = e => {
      const r = zona.getBoundingClientRect();
      agarrada = { f, x: e.clientX - r.left + dx, y: Math.min(alto - BORDE - f.h / 2, e.clientY - r.top + dy) };
    };
    const largar = () => {
      agarrada = null;
      f.nodo.removeEventListener('pointermove', seguir);
    };
    f.nodo.setPointerCapture(e.pointerId);
    f.nodo.addEventListener('pointermove', seguir);
    f.nodo.addEventListener('pointerup', largar, { once: true });
    f.nodo.addEventListener('pointercancel', largar, { once: true });
    seguir(e);
    mundo.despertar();
    andar();
    if (e.pointerType === 'mouse') e.preventDefault();
  });

  boton.addEventListener('click', () => {
    if (calmo.matches) deUna();
    else if (modo === 'suelto') ordenar();
    else if (modo === 'ordenado') soltar();
  });

  new IntersectionObserver(([e]) => {
    aLaVista = e.isIntersecting;
    if (aLaVista) andar();
  }).observe(zona);

  // Si cambia el tamaño, el piso y las paredes se mueven con lo que haya adentro.
  let espera;
  new ResizeObserver(() => {
    if (!mundo || (zona.clientWidth === ancho && zona.clientHeight === alto)) return;
    clearTimeout(espera);
    espera = setTimeout(() => {
      const cruzo = zona.clientWidth < 720 !== ancho < 720;
      if (cruzo && modo === 'suelto') {
        armar();
        if (calmo.matches) asentar();
      } else {
        const subio = zona.clientHeight - alto;
        medir();
        for (const f of fichas) {
          f.caja.x = Math.max(f.w / 2 + BORDE, Math.min(ancho - f.w / 2 - BORDE, f.caja.x));
          if (subio < 0) f.caja.y += subio;
        }
        mundo.despertar();
        if (calmo.matches) asentar();
      }
      andar();
    }, 160);
  }).observe(zona);

  /** Deja el montón como quedaría, sin mostrar la caída. */
  function asentar() {
    for (let i = 0; i < 1400 && !mundo.quieto; i++) mundo.paso(PASO);
    pintar();
  }

  document.fonts.ready.then(() => {
    armar();
    if (calmo.matches) asentar();
    andar();
  });
}
