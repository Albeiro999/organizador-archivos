// La portada: un montón de archivos sueltos que se guardan con un clic y vuelven con otro.

import { Mundo, caja, choque } from './fisica.js';

// El guion escondido parte la palabra solo donde no entra.
const CARPETAS = [
  ['Imágenes', 'imagenes'], ['PDF', 'pdf'], ['Documentos', 'documentos'], ['Videos', 'videos'],
  ['Música', 'musica'], ['Comprimidos', 'comprimidos'], ['Hojas de cálculo', 'planillas'], ['Programas e instala\u00ADdores', 'programas'],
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
// Van uno de cada uno. Con los doce primeros alcanza para que ninguna carpeta quede vacía.
const SOLAS = ['imagenes', 'musica', 'videos', 'comprimidos', 'planillas', 'imagenes', 'pdf', 'imagenes', 'documentos', 'pdf', 'imagenes', 'documentos', 'programas', 'imagenes', 'pdf', 'videos', 'imagenes', 'documentos', 'imagenes', 'musica', 'pdf', 'imagenes', 'comprimidos', 'imagenes'];

const PASO = 1 / 120;
const BORDE = 12;
const SALTOS = 5;
const entre = (a, b) => a + Math.random() * (b - a);
const suave = t => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2);
const icono = c => `<i class="c-${c}"><svg viewBox="0 0 20 20"><use href="#i-${c}"/></svg></i>`;
const cuantos = n => `${n}<span> ${n === 1 ? 'archivo' : 'archivos'}</span>`;

export function monton(zona, texto, boton, dice) {
  const calmo = matchMedia('(prefers-reduced-motion: reduce)');
  const rotulo = boton.querySelector('span');
  let mundo, paredes, fichas = [], ancho = 0, alto = 0;
  let modo = 'suelto', agarrada = null, andando = false, aLaVista = true, anterior = 0, sobra = 0, turno = 0, saltos = 0, otroTamano = false;

  // ---------------------------------------------------------------- armar
  zona.innerHTML = ['atras', 'frente'].map(capa => `<div class="carpetas ${capa}">${CARPETAS.map(([nombre, c], n) => `<div data-c="${c}" style="--n:${n}">${capa === 'frente' ? `<div class="solapa"><strong>${nombre}</strong><small></small></div>` : '<i class="fondo"></i><i class="papel"></i>'}</div>`).join('')}</div>`).join('');
  const deAtras = {}, deFrente = {};
  for (const d of zona.querySelectorAll('.atras > div')) deAtras[d.dataset.c] = d;
  for (const d of zona.querySelectorAll('.frente > div')) deFrente[d.dataset.c] = d;

  function armar() {
    agarrada = null;
    turno++;
    otroTamano = false;
    if (zona.classList.contains('volviendo')) volvieron();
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
    saltos = SALTOS;
    contar();
    pintar();
  }

  /** Si alguno quedó encima del texto, salta para otro lado. Devuelve si hubo alguno. */
  function despejar() {
    if (!saltos) return false;
    const z = zona.getBoundingClientRect(), rango = document.createRange();
    const letras = [...texto.querySelectorAll('h1, p, .acciones > *')].map(n => {
      rango.selectNodeContents(n);
      const r = (n.matches('.boton') ? n : rango).getBoundingClientRect();
      return caja(r.width, r.height, { x: r.left + r.width / 2 - z.left, y: r.top + r.height / 2 - z.top });
    });
    const tapan = fichas.filter(f => letras.some(l => choque(f.caja, l)));
    if (!tapan.length) return false;
    saltos--;
    mundo.despertar(tapan.map(f => f.caja));
    for (const { caja: b } of tapan) Object.assign(b, { vx: (b.x < ancho / 2 ? 1 : -1) * entre(300, 700), vy: -entre(700, 1000), vg: entre(-5, 5) });
    return true;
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
    if (andando || !aLaVista || !mundo || calmo.matches) return;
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
      sigue = !mundo.quieto || agarrada || despejar();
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
    ocupar(true);
    agarrada = null;
    zona.classList.add('ordenado');
    const llegaron = {};
    for (const [, c] of CARPETAS) {
      llegaron[c] = 0;
      deFrente[c].querySelector('small').innerHTML = cuantos(0);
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
          deFrente[f.c].querySelector('small').innerHTML = cuantos(n);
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
    ocupar(false);
    rotulo.textContent = 'Deshacer';
    dice.textContent = `Listo, ${fichas.length} archivos ordenados. Quedaron en ${CARPETAS.length} carpetas.`;
  }

  function soltar() {
    modo = 'suelto';
    sobra = 0;
    Object.values(deAtras).forEach(d => d.classList.remove('con'));
    zona.classList.remove('ordenado');
    // Cambió el tamaño mientras estaban guardados: en vez de volver los mismos, caen los que entran.
    if (otroTamano) {
      armar();
      volvieron();
      caer();
      return;
    }
    ocupar(true);
    medir();
    zona.classList.add('volviendo');
    mundo.cajas = [...paredes];
    mundo.despertar();
    const este = ++turno;
    [...fichas].sort(() => Math.random() - 0.5).forEach((f, i) => setTimeout(() => {
      if (este !== turno) return; // Cambió el tamaño y ya cayeron de nuevo.
      const [x, y] = boca(f.c), chico = ancho < 720;
      f.escala = 1;
      Object.assign(f.caja, { x: Math.max(f.w / 2 + BORDE, Math.min(ancho - f.w / 2 - BORDE, x)), y: y - 30, giro: entre(-0.5, 0.5), vx: entre(-420, 420) + (ancho * 0.58 - x) * 0.7, vy: -entre(chico ? 500 : 800, chico ? 900 : 1500), vg: entre(-7, 7) });
      f.nodo.style.visibility = 'visible';
      mundo.cajas.push(f.caja);
      mundo.despertar();
      andar();
      if (i === fichas.length - 1) {
        volvieron();
        saltos = SALTOS;
        contar();
      }
    }, i * 13));
  }

  function volvieron() {
    zona.classList.remove('volviendo');
    dice.textContent = 'Volvieron a donde estaban.';
  }

  // Apagado del todo perdería el foco, y con el teclado hay que poder apretarlo otra vez.
  const ocupar = si => boton.setAttribute('aria-disabled', String(si));

  function contar() {
    boton.disabled = false;
    ocupar(false);
    rotulo.textContent = `Ordenar ${fichas.length} archivos`;
  }

  /** Para quien pidió menos movimiento: todo pasa sin viaje. */
  function deUna() {
    if (modo === 'suelto') {
      zona.classList.add('ordenado');
      for (const [, c] of CARPETAS) deFrente[c].querySelector('small').innerHTML = cuantos(fichas.filter(f => f.c === c).length);
      fichas.forEach(f => (f.nodo.style.visibility = 'hidden'));
      terminar();
    } else if (otroTamano) soltar();
    else {
      zona.classList.remove('ordenado');
      fichas.forEach(f => (f.nodo.style.visibility = 'visible'));
      modo = 'suelto';
      contar();
      volvieron();
    }
  }

  // ---------------------------------------------------------------- agarrar
  function llevar() {
    if (!agarrada) return;
    const { f, x, y } = agarrada, b = f.caja;
    mundo.edad = 0;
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
    saltos = 0; // Desde ahora, cada uno queda donde lo dejen.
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
    if (boton.getAttribute('aria-disabled') === 'true') return;
    if (calmo.matches) deUna();
    else if (modo === 'suelto') ordenar();
    else if (modo === 'ordenado') soltar();
  });

  new IntersectionObserver(([e]) => {
    aLaVista = e.isIntersecting;
    if (aLaVista) andar();
  }).observe(zona);

  // Si cambia mucho el tamaño, caen de nuevo los que entren. Si es poco, se mueven el piso y las
  // paredes con lo que haya adentro.
  let espera;
  new ResizeObserver(() => {
    if (!mundo || (zona.clientWidth === ancho && zona.clientHeight === alto)) return;
    clearTimeout(espera);
    espera = setTimeout(() => {
      const subio = zona.clientHeight - alto, mucho = Math.abs(zona.clientWidth - ancho) > 30 || Math.abs(subio) > 60;
      if (mucho && modo === 'suelto') armar();
      else {
        otroTamano ||= mucho;
        medir();
        for (const f of fichas) {
          f.caja.x = Math.max(f.w / 2 + BORDE, Math.min(ancho - f.w / 2 - BORDE, f.caja.x));
          if (subio < 0) f.caja.y += subio;
        }
        saltos = SALTOS;
        mundo.despertar();
      }
      caer();
    }, 160);
  }).observe(zona);

  const caer = () => (calmo.matches ? asentar() : andar());

  /** Deja el montón como quedaría, sin mostrar la caída. De a ratitos, para no trabar la página. */
  async function asentar() {
    const este = ++turno;
    while (!mundo.quieto || despejar()) {
      for (const fin = performance.now() + 8; performance.now() < fin && !mundo.quieto;) mundo.paso(PASO);
      await new Promise(r => setTimeout(r));
      if (este !== turno) return; // Cambió el tamaño y empezó otra vez.
    }
    pintar();
  }

  document.fonts.ready.then(() => {
    armar();
    caer();
  });
}
