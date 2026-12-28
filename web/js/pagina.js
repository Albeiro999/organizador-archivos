import { monton } from './monton.js';
import { compu } from './compu.js';
import { sePuede } from '../programa/js/ventana.js';

const $ = (s, d = document) => d.querySelector(s);
const $$ = (s, d = document) => [...d.querySelectorAll(s)];
const raiz = document.documentElement;

monton($('#monton'), $('.portada .texto'), $('#monton-boton'), $('#monton-dice'));

// ------------------------------------------------------------------ el programa
const puede = sePuede();
raiz.classList.toggle('sin-programa', !puede);
if (puede) {
  const pc = compu($('#compu'));
  // Si hay lugar, se abre solo al acercarse. En un teléfono, cuando lo pidan.
  const lugar = matchMedia('(min-width: 768px) and (min-height: 540px)');
  new IntersectionObserver(([e], o) => {
    if (!e.isIntersecting || !lugar.matches || navigator.connection?.saveData) return;
    o.disconnect();
    pc.arrancar();
  }, { rootMargin: '600px' }).observe($('#compu'));
  for (const a of $$('[data-ver]')) a.addEventListener('click', () => pc.ir(a.dataset.ver));
}

// ------------------------------------------------------------------ las pestañas
// La pestaña prendida es la de la hoja que está tocando la barra, y toma su color.
const barra = $('.pestanas'), nav = $('nav', barra), hojas = $$('main > section');
const pestanas = new Map($$('a', nav).map(a => [a.dataset.hoja, a]));
let prendida = null, pendiente = false;
function mirarHoja() {
  pendiente = false;
  const y = barra.getBoundingClientRect().bottom + 1;
  const hoja = hojas.find(h => h.getBoundingClientRect().bottom > y) ?? hojas.at(-1);
  if (hoja === prendida) return;
  prendida = hoja;
  const a = pestanas.get(hoja.dataset.hoja), papel = $('.hoja', hoja);
  for (const p of pestanas.values()) p.removeAttribute('aria-current');
  a.setAttribute('aria-current', 'true');
  barra.style.setProperty('--papel-prendido', getComputedStyle(papel).backgroundColor);
  barra.style.setProperty('--tinta-prendida', getComputedStyle(papel).color);
  nav.scrollTo({ left: a.offsetLeft - 60 });
}
const mirarPronto = () => {
  if (!pendiente) requestAnimationFrame(mirarHoja);
  pendiente = true;
};
addEventListener('scroll', mirarPronto, { passive: true });
addEventListener('resize', mirarPronto);
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {
  prendida = null;
  mirarPronto();
});
mirarHoja();

// Los bordes del teclado se muestran solo a quien lo está usando.
addEventListener('keydown', e => e.key === 'Tab' && raiz.classList.add('con-teclado'), true);
addEventListener('pointerdown', () => raiz.classList.remove('con-teclado'), true);

// ------------------------------------------------------------------ bajarlo
// Al empezar la descarga, la página muestra lo que sigue.
for (const a of $$('[data-bajar]')) a.addEventListener('click', () => setTimeout(() => {
  const cartel = $('.bajando');
  cartel.hidden = false;
  $('#instalarlo').scrollIntoView();
}, 400));

// En un teléfono no hay qué instalar: sirve más mandárselo a la computadora.
const movil = navigator.userAgentData?.mobile ?? /Android|iPhone|iPad|iPod/.test(navigator.userAgent);
if (movil) {
  raiz.classList.add('movil');
  for (const b of $$('[data-compartir]')) {
    b.hidden = false;
    b.addEventListener('click', async () => {
      const datos = { title: 'Organizador de archivos', text: 'Para bajarlo desde la computadora:', url: $('link[rel=canonical]').href };
      try {
        if (navigator.share) return await navigator.share(datos);
        await navigator.clipboard.writeText(datos.url);
        $('span', b).textContent = 'Enlace copiado';
      } catch { /* Se arrepintió. */ }
    });
  }
}

// ------------------------------------------------------------------ los ejemplos
const plural = (n, uno, varios) => `${n} ${n === 1 ? uno : varios}`;
const sinTildes = t => t.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

const previa = $('.previa');
previa.addEventListener('change', () => {
  const n = $$(':checked', previa).length;
  previa.nextElementSibling.textContent = n ? `Se ${n === 1 ? 'movería' : 'moverían'} ${plural(n, 'archivo', 'archivos')}` : 'No se movería ninguno';
});

const buscador = $('.buscador'), renglones = $$('li', buscador).map(li => [li, $('strong', li), $('strong', li).textContent]);
function buscar() {
  const q = sinTildes($('input', buscador).value.trim());
  let hay = 0;
  for (const [li, donde, nombre] of renglones) {
    const i = sinTildes(nombre).indexOf(q);
    li.hidden = i < 0;
    if (i < 0) continue;
    hay++;
    const m = document.createElement('mark');
    m.textContent = nombre.slice(i, i + q.length);
    donde.replaceChildren(...(q ? [nombre.slice(0, i), m, nombre.slice(i + q.length)] : [nombre]));
  }
  $('.nada', buscador).hidden = hay > 0;
}
$('input', buscador).addEventListener('input', buscar);
buscar();

// Con las mismas condiciones que en el programa: sin mirar mayúsculas ni tildes, y la terminación
// cuenta solo si se escribió un punto.
const regla = $('.regla'), alcanza = $$('.alcanza li', regla);
function probarRegla() {
  const q = sinTildes($('input', regla).value.trim());
  let n = 0;
  for (const li of alcanza) {
    const nombre = li.textContent.trim(), si = Boolean(q) && sinTildes(q.includes('.') ? nombre : nombre.replace(/\.[^.]+$/, '')).includes(q);
    li.classList.toggle('fuera', !si);
    n += si;
  }
  $('.cuenta', regla).textContent = n ? `Alcanza a ${n} de estos ${alcanza.length}` : 'No alcanza a ninguno de estos';
}
$('input', regla).addEventListener('input', probarRegla);
probarRegla();

// El aviso de Windows, para practicar.
const azul = $('.azul'), mas = $('.mas-info', azul), ejecutar = $('.ejecutar', azul);
mas.addEventListener('click', () => {
  mas.hidden = true;
  $('.datos', azul).hidden = ejecutar.hidden = false;
  ejecutar.classList.add('apurate');
  if (raiz.classList.contains('con-teclado')) ejecutar.focus();
});
ejecutar.addEventListener('click', () => {
  ejecutar.classList.remove('apurate');
  $('.eso', azul).textContent = 'Eso es todo. Ahí se abre el instalador.';
});
