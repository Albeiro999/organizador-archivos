import { monton } from './monton.js';
import { compu } from './compu.js';
import { sePuede } from '../programa/js/ventana.js';

const $ = (s, d = document) => d.querySelector(s);
const $$ = (s, d = document) => [...d.querySelectorAll(s)];
const raiz = document.documentElement;

monton($('#monton'), $('.portada .texto'), $('#monton-boton'), $('#monton-dice'));

// ------------------------------------------------------------------ el programa
const puede = sePuede();
raiz.classList.add('con-js');
raiz.classList.toggle('sin-programa', !puede);
if (puede) {
  const pc = compu($('#compu'));
  // Si hay lugar, se abre solo al llegar. En un teléfono, cuando lo pidan.
  const lugar = matchMedia('(min-width: 768px) and (min-height: 540px)');
  let llego = false;
  const siEntra = () => {
    if (!llego || !lugar.matches) return;
    if (navigator.connection?.saveData) pc.preguntar($('[data-peso-programa]').textContent);
    else pc.arrancar();
  };
  new IntersectionObserver(v => {
    llego = v.at(-1).isIntersecting;
    siEntra();
  }).observe($('#compu'));
  lugar.addEventListener('change', siEntra);
  // En un teléfono se abre encima de la página: si además fuera hasta ahí, se cerraría.
  for (const a of $$('[data-ver]')) a.addEventListener('click', e => pc.ir(a.dataset.ver) && e.preventDefault());
}

// ------------------------------------------------------------------ las pestañas
// La pestaña prendida es la de la hoja que está tocando la barra, y toma su color.
const barra = $('.pestanas'), nav = $('nav', barra), hojas = $$('main > section');
const pestanas = new Map($$('a', nav).map(a => [a.dataset.hoja, a]));
let prendida = null, pendiente = false;
function mirarHoja() {
  pendiente = false;
  // Al final de la página es la última, aunque en una pantalla alta no llegue hasta la barra.
  const y = barra.getBoundingClientRect().bottom + 1, final = scrollY + innerHeight > raiz.scrollHeight - 2;
  const hoja = (!final && hojas.find(h => h.getBoundingClientRect().bottom > y)) || hojas.at(-1);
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

const previa = $('.previa'), modo = $('.modo select');
previa.addEventListener('change', () => {
  const n = $$(':checked', previa).length;
  $('.cabeza .cuenta').textContent = n ? `Se ${n === 1 ? 'movería' : 'moverían'} ${plural(n, 'archivo', 'archivos')}` : 'No se movería ninguno';
});
const destinos = $$('.va', previa).map(va => [va, { ...va.dataset, tipo: $('b', va).textContent }]);
modo.addEventListener('change', () => destinos.forEach(([va, a], i) => {
  const b = document.createElement('b');
  b.textContent = a[modo.value];
  b.className = 'llega';
  b.style.animationDelay = `${i * 45}ms`;
  $('b', va).replaceWith(b);
}));

const buscador = $('.buscador'), renglones = $$('li', buscador).map(li => [li, $('strong', li), $('strong', li).textContent]);
// Como en el programa: tienen que estar todas las palabras, en cualquier orden.
function buscar() {
  const palabras = sinTildes($('input', buscador).value).split(/\s+/).filter(Boolean);
  const alguna = new RegExp(`(${palabras.map(p => p.replace(/\W/g, '\\$&')).join('|')})`, 'i');
  let hay = 0;
  for (const [li, donde, nombre] of renglones) {
    const estan = palabras.every(p => nombre.toLowerCase().includes(p));
    li.hidden = !estan;
    if (!estan) continue;
    hay++;
    donde.replaceChildren(...(palabras.length ? nombre.split(alguna) : [nombre]).map((parte, i) => {
      if (i % 2 === 0) return parte;
      const m = document.createElement('mark');
      m.textContent = parte;
      return m;
    }));
  }
  $('.nada', buscador).textContent = hay ? '' : 'No hay ninguno con ese nombre en este ejemplo.';
}
$('input', buscador).addEventListener('input', buscar);
buscar();

// Con las mismas condiciones que en el programa: sin mirar mayúsculas ni tildes, y la terminación
// cuenta solo si se escribió un punto.
const regla = $('.regla'), alcanza = $$('.alcanza li', regla).map(li => [li, li.textContent.trim(), li.appendChild(Object.assign(document.createElement('span'), { className: 'vh' }))]);
function probarRegla() {
  const q = sinTildes($('input', regla).value.trim());
  let n = 0;
  for (const [li, nombre, dicho] of alcanza) {
    const si = Boolean(q) && sinTildes(q.includes('.') ? nombre : nombre.replace(/\.[^.]+$/, '')).includes(q);
    li.classList.toggle('fuera', !si);
    dicho.textContent = si ? ': va a esa carpeta' : ': no lo toca';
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
