// La computadora inventada: la ventana del programa y lo que hay alrededor (la carpeta, la barra
// de tareas, los avisos). El programa es el de verdad; esto le hace de Windows.

import { abrir } from '../programa/js/ventana.js';
import { leerEntradas, leerLista, TOPE } from './traer.js';

const CASA = '/Usuarios/Juli', DESCARGAS = `${CASA}/Descargas`, PAPELERA = '/Papelera';
const REPO = 'https://github.com/Albeiro999/organizador-archivos';
const calmo = matchMedia('(prefers-reduced-motion: reduce)');
const $ = (s, d = document) => d.querySelector(s);

const dibujo = i => {
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), u = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  s.setAttribute('aria-hidden', 'true');
  u.setAttribute('href', `#i-${i}`);
  s.append(u);
  return s;
};
/** Un elemento con su clase y lo que lleva adentro. */
const nodo = (etiqueta, clase, ...adentro) => {
  const n = document.createElement(etiqueta);
  if (clase) n.className = clase;
  if (etiqueta === 'button') n.type = 'button';
  n.append(...adentro.filter(x => x !== null && x !== undefined));
  return n;
};

const numero = new Intl.NumberFormat('es-AR', { maximumFractionDigits: 1 });
const contar = (n, uno, varios) => `${numero.format(n)} ${n === 1 ? uno : varios}`;
const peso = b => (b < 1024 ? contar(b, 'byte', 'bytes') : b < 1048576 ? `${numero.format(Math.round(b / 1024))} KB` : b < 1073741824 ? `${numero.format(b / 1048576)} MB` : `${numero.format(b / 1073741824)} GB`);

const TIPOS = {
  imagenes: 'jpg jpeg png gif webp svg heic bmp tif tiff ico', videos: 'mp4 mov mkv avi webm wmv m4v', musica: 'mp3 opus wav flac ogg m4a aac wma',
  pdf: 'pdf', documentos: 'doc docx txt odt rtf md html htm', planillas: 'xls xlsx csv ods', presentaciones: 'ppt pptx odp', libros: 'epub mobi azw3 cbr cbz',
  comprimidos: 'zip rar 7z tar gz', programas: 'exe msi iso apk', datos: 'json xml sql bak dat db',
};
const POR_EXTENSION = new Map(Object.entries(TIPOS).flatMap(([c, v]) => v.split(' ').map(e => [e, c])));
const tipo = nombre => POR_EXTENSION.get(nombre.split('.').at(-1).toLowerCase()) ?? 'otros';

export function compu(raiz) {
  const de = s => $(s, raiz);
  const vPrograma = de('.programa'), cuerpo = de('.programa .cuerpo'), escriba = de('.escriba'), avance = de('.cargando progress');
  const vCarpeta = de('.explorador'), lista = de('.archivos'), migas = de('.migas'), resumen = de('.explorador .resumen'), atras = de('.explorador .atras');
  const reloj = de('.reloj'), bandeja = de('.bandeja'), menu = de('.menu-bandeja'), avisos = de('.avisos');
  const dialogo = de('.elegir'), visor = de('.visor'), selector = de('.traer-carpeta');
  const novedad = de('.novedad');
  let programa = null, listo = false, base = 0, desde = 0, mirando = DESCARGAS, resaltar = null, pendientes = [];
  const enviar = (...m) => {
    if (listo) return programa.enviar(...m);
    pendientes.push(m);
    arrancar();
  };

  // ---------------------------------------------------------------- lo que cuenta el programa
  const oir = {
    bajando(k) {
      avance.value = k;
    },
    listo(ahora) {
      listo = true;
      base = ahora;
      desde = performance.now();
      ponerHora();
      raiz.classList.replace('abriendo', 'andando');
      for (const m of pendientes.splice(0)) programa.enviar(...m);
    },
    'no anda'() {
      if (listo) return oir.roto();
      // La página queda como en los navegadores que ya se sabía que no pueden.
      document.documentElement.classList.add('sin-programa');
      if (!completa()) return;
      history.back();
      addEventListener('popstate', () => requestAnimationFrame(() => $('#titulo-probalo').focus()), { once: true });
    },
    'no llega': () => fallo('No se pudo bajar el programa.', 'Fijate si hay internet y volvé a probar.', 'Volver a probar', desdeCero),
    roto: () => fallo('El programa se cerró.', 'Se puede volver a abrir: empieza de nuevo, con la carpeta desordenada.', 'Abrirlo de nuevo', desdeCero),
    empezando,
    carpeta: mostrarCarpeta,
    sueltos: contarSueltos,
    bajado(nombre) {
      resaltar = nombre;
      mirar(DESCARGAS);
      if (vCarpeta.classList.contains('guardada')) avisar({ titulo: 'Se bajó un archivo', texto: `${nombre} está en Descargas.`, botones: [['Ver la carpeta', () => alFrente(vCarpeta)]], dura: 6000, clave: 'bajado' });
    },
    hora: adelantarReloj,
    estado(e) {
      if (e.copias) lograr('copias');
      raiz.dataset.cuida = e.cuidadas.includes(DESCARGAS) ? 'si' : '';
      pintarNota();
    },
    aviso: mostrarAviso,
    cuidado(texto) {
      if (!texto && [bandeja, ...menu.children].includes(document.activeElement)) enfocar(vPrograma);
      bandeja.hidden = !texto;
      bandeja.title = texto ?? '';
      bandeja.setAttribute('aria-label', texto ? `${texto}. Abrir el menú` : '');
      if (!texto) menu.hidden = true;
    },
    menu(renglones) {
      menu.replaceChildren(...renglones.map(r => {
        if (!r) return nodo('hr');
        const [id, texto, activa] = r, b = nodo('button', '', texto);
        b.disabled = !activa;
        b.onclick = () => {
          bandeja.focus();
          menu.hidden = true;
          enviar('menu', id);
        };
        return b;
      }));
    },
    abrir: ruta => enviar('ver', ruta),
    abierta: () => alFrente(vCarpeta),
    mostrar(ruta) {
      const corte = ruta.lastIndexOf('/');
      resaltar = ruta.slice(corte + 1);
      mirar(ruta.slice(0, corte));
      alFrente(vCarpeta);
    },
    visto: mostrarArchivo,
    elegir: pedirCarpeta,
    enlace(url) {
      if (!url.startsWith(REPO)) return;
      const otra = open(url, '_blank');
      if (otra) otra.opener = null;
      else avisar({ titulo: 'Se abre en otra pestaña', texto: 'Tu navegador no la dejó abrir sola.', enlace: ['Abrir en GitHub', url] });
    },
    'al frente': () => alFrente(vPrograma),
  };

  function arrancar() {
    if (programa) return;
    levantar();
    raiz.classList.add('abriendo');
    const lienzo = nodo('canvas');
    lienzo.setAttribute('aria-hidden', 'true');
    cuerpo.prepend(lienzo);
    programa = abrir({ lienzo, escriba, programa: 'programa.wasm.gz', comprimido: true, alDecir: (que, ...datos) => oir[que]?.(...datos) });
  }

  function fallo(que, como, boton, hacer) {
    raiz.classList.remove('abriendo');
    raiz.classList.add('cayo');
    const p = de('.fallo');
    p.replaceChildren(nodo('strong', '', que), nodo('p', '', como));
    if (!boton) return;
    const b = nodo('button', 'boton amarillo chico', boton);
    b.onclick = () => {
      enfocar(vPrograma);
      hacer();
    };
    p.append(b);
  }
  function levantar() {
    raiz.classList.remove('cayo');
    de('.fallo').replaceChildren();
  }
  /** Con el navegador ahorrando datos, no se baja nada sin que lo pidan. */
  function preguntar(pesa) {
    if (!programa && !raiz.classList.contains('cayo')) fallo('Tu navegador está ahorrando datos.', `Abrir el programa baja ${pesa}.`, 'Abrir el programa', arrancar);
  }

  function empezando() {
    raiz.classList.replace('andando', 'abriendo');
    levantar();
    listo = false;
    avisos.replaceChildren();
    if (bandeja === document.activeElement) enfocar(vPrograma);
    bandeja.hidden = menu.hidden = true;
    empezados.clear();
  }
  /** Con otro lienzo y otro obrero: el que se rompió no sirve más. */
  function desdeCero() {
    programa.cerrar();
    programa = null;
    pendientes = [];
    empezando();
    mirando = DESCARGAS;
    arrancar();
  }
  function reiniciar() {
    if (!programa) return arrancar();
    if (raiz.classList.contains('abriendo')) return;
    if (raiz.classList.contains('cayo')) desdeCero();
    else enviar('reiniciar');
    mirando = DESCARGAS;
    acomodar();
    alFrente(vPrograma);
  }

  // ---------------------------------------------------------------- la carpeta
  function mirar(ruta) {
    mirando = ruta;
    enviar('mirando', ruta);
  }

  function mostrarCarpeta(ruta, hijos) {
    const antes = new Set([...lista.children].map(n => n.dataset.nombre)), misma = ruta === mirando && antes.size > 0 && lista.dataset.ruta === ruta;
    mirando = ruta;
    lista.dataset.ruta = ruta;
    const partes = ruta.replace(CASA, '').split('/').filter(Boolean);
    migas.replaceChildren(...(partes.length ? partes : ['Juli']).flatMap((p, i) => (i ? [dibujo('derecha'), nodo('span', '', p)] : [nodo('span', '', p)])));
    const arriba = ruta === CASA || ruta === PAPELERA || ruta.split('/').length < 3;
    if (arriba && atras === document.activeElement) lista.focus({ preventScroll: true });
    atras.disabled = arriba;
    const vacia = que => {
      const li = nodo('li', 'vacia', que);
      li.setAttribute('role', 'option');
      li.setAttribute('aria-disabled', 'true');
      return li;
    };
    if (!hijos) {
      lista.replaceChildren(vacia('Esta carpeta ya no está.'));
      resumen.textContent = '';
      return;
    }
    // Windows tampoco los muestra.
    hijos = hijos.filter(h => h[0] !== 'desktop.ini');
    const comparar = new Intl.Collator('es', { numeric: true }).compare;
    hijos.sort((a, b) => b[2] - a[2] || comparar(a[0], b[0]));
    const filas = hijos.map(([nombre, cuanto, esCarpeta], i) => {
      const li = nodo('li', '', esCarpeta ? nodo('i', 'carpetita') : nodo('i', `c-${tipo(nombre)}`, dibujo(tipo(nombre))), nodo('span', '', nombre), nodo('small', '', esCarpeta ? contar(cuanto, 'elemento', 'elementos') : peso(cuanto)));
      li.dataset.nombre = nombre;
      li.dataset.carpeta = esCarpeta;
      li.id = `fila-${i}`;
      li.setAttribute('role', 'option');
      if (misma && !antes.has(nombre) && !calmo.matches) li.classList.add('nueva');
      return li;
    });
    lista.replaceChildren(...(filas.length ? filas : [vacia('No hay nada acá.')]));
    lista.removeAttribute('aria-activedescendant');
    const carpetas = hijos.filter(h => h[2]).length, archivos = hijos.length - carpetas;
    resumen.textContent = [archivos && contar(archivos, 'archivo', 'archivos'), carpetas && contar(carpetas, 'carpeta', 'carpetas')].filter(Boolean).join(' y ') || 'Vacía';
    // Aparte, para que un lector de pantalla lo diga aunque el Explorador esté guardado.
    novedad.textContent = `${partes.at(-1) ?? 'Juli'}: ${resumen.textContent}`;
    const elegida = resaltar && filas.find(f => f.dataset.nombre === resaltar);
    if (elegida) {
      marcar(elegida);
      resaltar = null;
    } else if (!misma) lista.scrollTop = 0;
  }

  function marcar(fila) {
    lista.querySelector('[aria-selected=true]')?.removeAttribute('aria-selected');
    fila.setAttribute('aria-selected', 'true');
    lista.setAttribute('aria-activedescendant', fila.id);
    const { top, bottom } = fila.getBoundingClientRect(), r = lista.getBoundingClientRect();
    if (top < r.top) lista.scrollTop -= r.top - top + 8;
    else if (bottom > r.bottom) lista.scrollTop += bottom - r.bottom + 8;
  }
  const abrirFila = f => f?.dataset.nombre && enviar('ver', `${mirando}/${f.dataset.nombre}`);

  lista.addEventListener('click', e => {
    const f = e.target.closest('li[data-nombre]');
    // Un clic alcanza. Quien hace doble clic, como en Windows, no abre también lo que aparece abajo.
    if (!f || e.detail > 1) return;
    marcar(f);
    abrirFila(f);
  });
  lista.addEventListener('keydown', e => {
    const actual = lista.querySelector('[aria-selected=true]'), filas = [...lista.querySelectorAll('li[data-nombre]')];
    const i = filas.indexOf(actual), ir = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: filas.length - 1, PageDown: i + 10, PageUp: i - 10 }[e.key];
    if (ir !== undefined && filas.length) marcar(filas[Math.max(0, Math.min(filas.length - 1, ir))]);
    else if (e.key === 'Enter') abrirFila(actual);
    else if (e.key === 'Backspace' && !atras.disabled) atras.click();
    else return;
    e.preventDefault();
  });
  atras.onclick = () => {
    resaltar = mirando.split('/').at(-1);
    mirar(mirando.slice(0, mirando.lastIndexOf('/')) || CASA);
  };
  de('.bajar').onclick = () => enviar('bajar');

  function mostrarArchivo(ruta, blob) {
    const nombre = ruta.split('/').at(-1);
    if (!blob || tipo(nombre) !== 'imagenes' || blob.size < 500) {
      avisar({ titulo: nombre, texto: 'En esta computadora inventada no hay con qué abrirlo. Las fotos sí se pueden ver.' });
      return;
    }
    const url = URL.createObjectURL(blob), foto = visor.querySelector('img');
    foto.onerror = () => {
      visor.close();
      avisar({ titulo: nombre, texto: 'Tu navegador no sabe mostrar este tipo de imagen.' });
    };
    foto.src = url;
    foto.alt = nombre;
    visor.querySelector('.titulo span').textContent = nombre;
    visor.showModal();
    visor.onclose = () => {
      foto.onerror = null;
      foto.removeAttribute('src');
      URL.revokeObjectURL(url);
    };
  }

  // ---------------------------------------------------------------- el reloj
  const hora = new Intl.DateTimeFormat('es-AR', { hour: '2-digit', minute: '2-digit', hour12: false }), fecha = new Intl.DateTimeFormat('es-AR', { day: 'numeric', month: 'short' });
  const ahora = () => base + performance.now() - desde;
  function ponerHora(ms = ahora()) {
    reloj.replaceChildren(nodo('span', '', hora.format(ms)), nodo('span', '', fecha.format(ms).replace('.', '')));
  }
  setInterval(() => listo && ponerHora(), 10000);

  async function adelantarReloj(nueva) {
    const vieja = ahora(), t0 = performance.now();
    base = nueva;
    desde = t0;
    if (!calmo.matches) {
      for (let k = 0; k < 1; k = (performance.now() - t0) / 700) {
        ponerHora(vieja + (nueva - vieja) * k * k * (3 - 2 * k));
        await new Promise(requestAnimationFrame);
      }
    }
    ponerHora();
    novedad.textContent = `Ahora es ${fecha.format(ahora())}, ${hora.format(ahora())}`;
  }
  const adelantar = () => enviar('adelantar');
  de('.adelantar').onclick = adelantar;

  // ---------------------------------------------------------------- los avisos
  function avisar({ titulo, texto, botones = [], accion, enlace, dura = 14000, clave }) {
    const cerrar = nodo('button', 'cerrar', dibujo('cerrar'));
    cerrar.setAttribute('aria-label', 'Cerrar el aviso');
    const fila = nodo('div', 'botones', ...botones.map(([t, que]) => {
      const b = nodo('button', '', t);
      b.onclick = () => {
        sacar();
        typeof que === 'function' ? que() : enviar('aviso', que);
      };
      return b;
    }));
    if (enlace) {
      const a = nodo('a', '', enlace[0]);
      a.href = enlace[1];
      if (enlace[1].startsWith('http')) a.target = '_blank';
      a.rel = 'noopener';
      fila.append(a);
    }
    const a = nodo('div', 'aviso', dibujo('logo'), nodo('div', 'dice', nodo('strong', '', titulo), nodo('p', '', texto)), cerrar, fila.childElementCount ? fila : null);
    if (clave) a.dataset.clave = clave;
    if (accion) {
      const dice = a.querySelector('.dice');
      dice.classList.add('tocable');
      dice.onclick = () => {
        sacar();
        enviar('aviso', accion);
      };
    }
    let reloj = setTimeout(() => sacar(), dura), venia = null;
    a.onpointerenter = () => clearTimeout(reloj);
    a.addEventListener('focusin', e => {
      clearTimeout(reloj);
      if (!a.contains(e.relatedTarget)) venia = e.relatedTarget;
    });
    a.onpointerleave = () => (reloj = setTimeout(sacar, 5000));
    function sacar() {
      clearTimeout(reloj);
      const tenia = a.contains(document.activeElement);
      a.remove();
      // El foco vuelve a donde estaba antes de entrar al aviso.
      if (!tenia) return;
      if (venia?.offsetParent && getComputedStyle(venia).visibility === 'visible') venia.focus({ preventScroll: true });
      else enfocar(vPrograma);
    }
    cerrar.onclick = sacar;
    if (clave) avisos.querySelector(`[data-clave="${CSS.escape(clave)}"]`)?.remove();
    avisos.append(a);
    while (avisos.childElementCount > 2) avisos.firstElementChild.remove();
  }

  function mostrarAviso(a) {
    avisar({ ...a, clave: a.accion || a.titulo });
    if (a.botones.some(b => b[1].startsWith('deshacer'))) lograr('automatico');
  }

  // ---------------------------------------------------------------- elegir una carpeta
  function pedirCarpeta() {
    dialogo.returnValue = '';
    dialogo.showModal();
  }
  dialogo.addEventListener('close', () => {
    if (dialogo.returnValue === 'mia') {
      programa.enviar('elegidas');
      traerMia();
    } else enviar('elegidas', ...(dialogo.returnValue ? [dialogo.returnValue] : []));
  });
  for (const d of [dialogo, visor]) d.addEventListener('click', e => e.target === d && e.detail < 2 && d.close());

  // ---------------------------------------------------------------- una carpeta de quien mira
  // Con `showDirectoryPicker`, Chrome no deja elegir Descargas, el Escritorio ni Documentos.
  const traerMia = () => selector.click();
  selector.onchange = () => {
    const v = [...selector.files];
    if (v.length) traer(v[0].webkitRelativePath.split('/')[0] || 'Mi carpeta', leerLista(v));
    selector.value = '';
  };
  async function traer(nombre, leyendo) {
    const cartel = de('.leyendo');
    cartel.hidden = false;
    try {
      const archivos = await leyendo;
      if (!archivos.length) return avisar({ titulo: nombre, texto: 'Esa carpeta está vacía.' });
      alFrente(vPrograma);
      // Traída otra vez, se cuenta desde cero.
      empezados.delete(`/Tu computadora/${nombre}`);
      enviar('traida', nombre, archivos);
      lograr('traer');
      if (archivos.length >= TOPE) avisar({ titulo: nombre, texto: `Es muy grande: acá se prueba con los primeros ${numero.format(TOPE)}. Instalado, el programa toma todos.` });
    } catch {
      avisar({ titulo: nombre, texto: 'El navegador no la dejó leer. Probá con otra carpeta.' });
    } finally {
      cartel.hidden = true;
    }
  }

  let encima = 0;
  const trae = e => e.dataTransfer?.types.includes('Files');
  raiz.addEventListener('dragenter', e => {
    if (!trae(e)) return;
    e.preventDefault();
    if (!encima++) enviar('encima', 1);
  });
  raiz.addEventListener('dragover', e => {
    if (!trae(e)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
  });
  raiz.addEventListener('dragleave', e => {
    if (trae(e) && !--encima) enviar('encima', 0);
  });
  raiz.addEventListener('drop', e => {
    if (!trae(e)) return;
    e.preventDefault();
    encima = 0;
    enviar('encima', 0);
    const entradas = [...e.dataTransfer.items].map(i => i.webkitGetAsEntry?.()).filter(Boolean);
    traerVarias(entradas.filter(x => x.isDirectory), entradas.filter(x => !x.isDirectory));
  });
  /** Cada carpeta en su pestaña, y juntos los archivos que vinieron solos. */
  async function traerVarias(carpetas, sueltos) {
    for (const c of carpetas) await traer(c.name, leerEntradas([c], true));
    if (sueltos.length) await traer('Lo que soltaste', leerEntradas(sueltos));
  }

  // ---------------------------------------------------------------- las ventanas
  let arriba = 2;
  const nota = de('.nota'), completa = () => raiz.classList.contains('completa');
  const cuales = { programa: vPrograma, carpeta: vCarpeta, nota };
  const tareas = [...raiz.querySelectorAll('.tarea')].map(b => [b, cuales[b.dataset.ventana]]);
  function alFrente(v) {
    v.classList.remove('guardada');
    // A pantalla completa se ve una sola.
    if (completa()) for (const [, otra] of tareas) if (otra !== v) guardar(otra, v);
    // Ya se está viendo lo que ese aviso ofrecía mostrar.
    if (v === vCarpeta) avisos.querySelector('[data-clave=bajado]')?.remove();
    v.style.zIndex = ++arriba;
    pintarBarra();
  }
  /** El foco, en el botón que tiene en la barra: adentro del programa abriría el teclado del
      teléfono. Con el teclado hay que ver dónde quedó; con el ratón, la página no se mueve. */
  const enfocar = v => tareas.find(([, otra]) => otra === v)[0].focus({ preventScroll: !document.documentElement.classList.contains('con-teclado') });
  /** La esconde. Si tenía el foco, lo toma el botón de `otra`: escondido se perdería. */
  function guardar(v, otra = v) {
    const tenia = v.contains(document.activeElement);
    v.classList.add('guardada');
    pintarBarra();
    if (tenia) enfocar(otra);
  }
  function pintarBarra() {
    for (const [b, v] of tareas) b.setAttribute('aria-pressed', String(!v.classList.contains('guardada')));
  }
  for (const [b, v] of tareas) {
    b.onclick = () => {
      if (completa() || v.classList.contains('guardada')) alFrente(v);
      else guardar(v);
    };
    if (v === nota) continue;
    v.addEventListener('pointerdown', () => alFrente(v), true);
    for (const m of v.querySelectorAll('.minimizar, .cerrar-ventana')) m.onclick = () => guardar(v);
    agarrable(v);
  }
  de('.agrandar').onclick = () => {
    raiz.classList.toggle('grande');
    acomodar();
  };
  /** Cada ventana en su lugar. */
  function acomodar() {
    for (const [, v] of tareas) v.style.translate = '';
  }

  // En un teléfono el programa se abre a pantalla completa, y se sale también con «Atrás».
  const portal = de('.abrir-programa'), tapado = [];
  let volver = portal;
  /** Lo que queda atrás no se recorre con el teclado ni lo lee un lector de pantalla. */
  function tapar() {
    for (let n = raiz; n !== document.body; n = n.parentElement) tapado.push(...[...n.parentElement.children].filter(x => x !== n));
    for (const x of tapado) x.inert = true;
  }
  function completar() {
    if (completa()) return;
    volver = document.activeElement.closest('a, button') ?? portal;
    raiz.classList.add('completa');
    document.documentElement.classList.add('con-completa');
    tapar();
    history.pushState({ programa: true }, '');
    acomodar();
    alFrente(vPrograma);
    arrancar();
    de('.salir').focus({ preventScroll: true });
  }
  function salir() {
    if (!completa()) return;
    raiz.classList.remove('completa');
    document.documentElement.classList.remove('con-completa');
    for (const x of tapado.splice(0)) x.inert = false;
    for (const [, v] of tareas) v.classList.remove('guardada');
    pintarBarra();
    if (angosta.matches) return volver.focus({ preventScroll: true });
    // Ahora entra en la página: se sigue viendo el programa, no el botón que lo abrió.
    enfocar(vPrograma);
    requestAnimationFrame(() => vPrograma.scrollIntoView({ block: 'center', behavior: 'instant' }));
  }
  portal.onclick = de('.portal picture').onclick = completar;
  de('.salir').onclick = () => history.back();
  addEventListener('popstate', salir);
  // Si se da vuelta o se agranda y ya entra en la página, vuelve a su lugar.
  const angosta = matchMedia('(max-width: 767.98px), (max-height: 539.98px)');
  angosta.addEventListener('change', () => !angosta.matches && completa() && history.back());
  raiz.addEventListener('click', e => {
    // Un enlace a otra parte de la página, desde adentro.
    if (completa() && e.target.closest('a[href^="#"]')) salir();
  });

  function agarrable(v) {
    const barra = $('.titulo', v);
    let x = 0, y = 0;
    barra.addEventListener('pointerdown', e => {
      if (e.target.closest('button') || e.button || matchMedia('(max-width: 1239px)').matches) return;
      const r = v.getBoundingClientRect(), h = raiz.getBoundingClientRect();
      [x, y] = (v.style.translate || '0 0').split(' ').map(parseFloat);
      y ||= 0;
      const tope = { izq: h.left - r.right + 120, der: h.right - r.left - 120, arr: h.top - r.top + 8, aba: h.bottom - r.top - 96 };
      const mover = m => {
        const dx = Math.max(tope.izq, Math.min(tope.der, m.clientX - e.clientX)), dy = Math.max(tope.arr, Math.min(tope.aba, m.clientY - e.clientY));
        v.style.translate = `${x + dx}px ${y + dy}px`;
      };
      const largar = () => barra.removeEventListener('pointermove', mover);
      barra.setPointerCapture(e.pointerId);
      barra.addEventListener('pointermove', mover);
      barra.addEventListener('pointerup', largar, { once: true });
      barra.addEventListener('pointercancel', largar, { once: true });
    });
  }

  bandeja.onclick = () => {
    menu.hidden = !menu.hidden;
    if (!menu.hidden) menu.querySelector('button:not(:disabled)')?.focus();
  };
  document.addEventListener('pointerdown', e => {
    if (!menu.contains(e.target) && !bandeja.contains(e.target)) menu.hidden = true;
  });
  menu.addEventListener('focusout', e => {
    if (e.relatedTarget && !menu.contains(e.relatedTarget)) menu.hidden = true;
  });
  menu.addEventListener('keydown', e => {
    const v = [...menu.querySelectorAll('button:not(:disabled)')], i = v.indexOf(document.activeElement);
    if (e.key === 'Escape') {
      menu.hidden = true;
      bandeja.focus();
    } else if (e.key === 'ArrowDown') v[(i + 1) % v.length].focus();
    else if (e.key === 'ArrowUp') v.at(i - 1).focus();
    else return;
    e.preventDefault();
  });

  // ---------------------------------------------------------------- lo que hay para probar
  const pasos = [...nota.querySelectorAll('[data-paso]')], hechos = new Set(), empezados = new Map();
  let abierto = pasos[0].dataset.paso;

  function lograr(paso) {
    if (hechos.has(paso)) return;
    hechos.add(paso);
    const i = pasos.findIndex(p => p.dataset.paso === paso);
    // Después de uno, se abre el siguiente que falte.
    if (i >= 0) abierto = [...pasos.slice(i + 1), ...pasos].find(p => !hechos.has(p.dataset.paso))?.dataset.paso;
    pintarNota();
  }
  function pintarNota() {
    for (const p of pasos) {
      const hecho = hechos.has(p.dataset.paso), este = p.dataset.paso === abierto;
      // Se va a cerrar con el foco adentro: pasa al que se abre.
      if (!este && p.querySelector('.detalle').contains(document.activeElement)) (pasos.find(x => x.dataset.paso === abierto) ?? p).querySelector('.paso').focus({ preventScroll: true });
      p.classList.toggle('hecho', hecho);
      p.classList.toggle('abierto', este);
      p.querySelector('.paso').setAttribute('aria-expanded', String(este));
      p.querySelector('.vh').textContent = hecho ? ' (hecho)' : '';
    }
    nota.classList.toggle('terminada', pasos.every(p => hechos.has(p.dataset.paso)));
  }
  for (const p of pasos) p.querySelector('.paso').onclick = () => {
    abierto = abierto === p.dataset.paso ? null : p.dataset.paso;
    pintarNota();
  };
  const hacer = {
    bajar: () => enviar('bajar'), adelantar, traer: traerMia,
    empezar() {
      hechos.clear();
      abierto = pasos[0].dataset.paso;
      pintarNota();
      reiniciar();
    },
  };
  raiz.addEventListener('click', e => {
    const b = e.target.closest('[data-hacer], [data-ir]');
    if (!b) return;
    if (b.dataset.ir) ir(b.dataset.ir);
    else hacer[b.dataset.hacer]();
  });

  function contarSueltos(ruta, n) {
    const antes = empezados.get(ruta);
    if (antes === undefined || n > antes) empezados.set(ruta, n);
    if (antes === undefined) return;
    if (ruta === DESCARGAS) {
      if (n < antes / 4) lograr('ordenar');
      else if (hechos.has('ordenar') && n > antes * 0.9) lograr('deshacer');
    } else if (n < antes) {
      empezados.set(ruta, n);
      avisar({ titulo: 'Así quedaría tu carpeta', texto: 'En tu computadora no se movió nada: esto es una prueba. Para ordenarla de verdad hay que instalarlo.', enlace: ['Instalarlo', '#instalarlo'], dura: 30000, clave: 'asi' });
    }
  }

  /** Muestra una parte del programa. Devuelve si lo abrió a pantalla completa. */
  function ir(pantalla) {
    const entera = Boolean(portal.offsetParent);
    if (entera) completar();
    alFrente(vPrograma);
    enviar('ir', pantalla);
    return entera;
  }

  pintarNota();
  pintarBarra();
  return { arrancar, ir, preguntar };
}
