// La ventana del programa: pasa el ratón y el teclado al programa, y hace lo que él le pide al
// navegador.

const CURSORES = { PointingHand: 'pointer', Text: 'text', Grab: 'grab', Grabbing: 'grabbing', Move: 'move', NotAllowed: 'not-allowed', NoDrop: 'no-drop', Wait: 'wait', Progress: 'progress', Help: 'help', ResizeHorizontal: 'ew-resize', ResizeVertical: 'ns-resize', ResizeColumn: 'col-resize', ResizeRow: 'row-resize', None: 'none' };

// Más angosta o más baja que esto no se entiende: en un teléfono se achica todo.
const MINIMO = { ancho: 480, alto: 520 };

const teclas = e => (e.altKey ? 1 : 0) | (e.ctrlKey ? 2 : 0) | (e.shiftKey ? 4 : 0) | (e.metaKey ? 8 : 0);

/** Si este navegador puede con todo lo que hace falta. */
export function sePuede() {
  return Boolean(globalThis.WebAssembly?.compileStreaming && globalThis.DecompressionStream && HTMLCanvasElement.prototype.transferControlToOffscreen && globalThis.OffscreenCanvas?.prototype.convertToBlob);
}

/**
 * Pone a andar el programa en `lienzo`. `escriba` es el campo escondido que recibe el teclado.
 * `alDecir(que, ...datos)`: lo que cuenta el programa. Devuelve cómo hablarle.
 */
export function abrir({ lienzo, escriba, programa, comprimido, alDecir }) {
  const obrero = new Worker(new URL('./obrero.js', import.meta.url), { type: 'module' });
  const enviar = (...m) => obrero.postMessage(m);
  const fin = new AbortController();
  const al = (donde, evento, f, mas) => donde.addEventListener(evento, f, { ...mas, signal: fin.signal });
  const oscuro = matchMedia('(prefers-color-scheme: dark)');
  const achique = () => Math.min(1, lienzo.clientWidth / MINIMO.ancho, lienzo.clientHeight / MINIMO.alto);
  const medida = () => {
    const k = achique();
    return { ancho: lienzo.clientWidth / k, alto: lienzo.clientHeight / k, escala: Math.max(1, devicePixelRatio || 1) * k, oscuro: oscuro.matches };
  };
  let cursor = '', conDedo = false;

  obrero.onmessage = ({ data: [que, ...datos] }) => {
    if (que === 'cursor') lienzo.style.cursor = CURSORES[(cursor = datos[0])] ?? 'default';
    else if (que === 'escribe') conDedo && escribir(datos[0]);
    else if (que === 'copiar') navigator.clipboard?.writeText(datos[0]).catch(() => {});
    else alDecir(que, ...datos);
  };
  obrero.onerror = () => alDecir('no anda');
  const fuera = lienzo.transferControlToOffscreen();
  obrero.postMessage({ lienzo: fuera, medida: medida(), calmo: matchMedia('(prefers-reduced-motion: reduce)').matches, programa: new URL(programa, document.baseURI).href, comprimido }, [fuera]);

  const medir = () => {
    if (lienzo.clientWidth && lienzo.clientHeight) enviar('medir', medida());
  };
  new ResizeObserver(medir).observe(lienzo);
  al(oscuro, 'change', medir);

  // ---------------------------------------------------------------- el ratón
  const donde = e => {
    const r = lienzo.getBoundingClientRect(), k = achique();
    return [(e.clientX - r.left) / k, (e.clientY - r.top) / k];
  };
  // La rueda y el dedo mueven la página hasta que se toca adentro; al salir, de nuevo la página.
  let adentro = false;
  const entrar = si => {
    adentro = si;
    lienzo.style.touchAction = si ? 'none' : 'pan-y';
  };
  entrar(false);
  al(document, 'pointerdown', e => {
    if (adentro && e.pointerType === 'touch' && e.target !== lienzo) entrar(false);
  });
  const dedo = (e, fase) => {
    if (e.pointerType === 'touch') enviar('dedo', e.pointerId, fase, ...donde(e));
  };
  lienzo.addEventListener('pointermove', e => {
    enviar('mover', ...donde(e));
    dedo(e, 1);
  });
  lienzo.addEventListener('pointerleave', e => {
    if (e.pointerType === 'mouse') entrar(false);
    if (!e.buttons) enviar('salir');
  });
  /** Muestra o esconde el teclado de la pantalla. */
  function escribir(si) {
    if (si) return escriba.focus({ preventScroll: true });
    if (document.activeElement !== escriba) return;
    escriba.blur();
    enviar('foco', 1);
  }
  lienzo.addEventListener('pointerdown', e => {
    conDedo = e.pointerType === 'touch';
    if (e.pointerType === 'mouse') entrar(true);
    lienzo.setPointerCapture(e.pointerId);
    enviar('mover', ...donde(e));
    enviar('boton', ...donde(e), e.button, 1, teclas(e));
    dedo(e, 0);
    if (e.pointerType === 'touch') enviar('foco', 1);
    else {
      escriba.focus({ preventScroll: true });
      e.preventDefault();
    }
  });
  const soltar = e => {
    enviar('boton', ...donde(e), e.button, 0, teclas(e));
    dedo(e, e.type === 'pointerup' ? 2 : 3);
    if (e.pointerType === 'mouse') return;
    enviar('salir');
    if (e.type !== 'pointerup' || e.pointerType !== 'touch') return;
    entrar(true);
    // Hay teléfonos que muestran el teclado solo si se lo piden en el momento del toque.
    if (cursor === 'Text') escribir(true);
  };
  lienzo.addEventListener('pointerup', soltar);
  lienzo.addEventListener('pointercancel', soltar);
  lienzo.addEventListener('contextmenu', e => e.preventDefault());
  lienzo.addEventListener('wheel', e => {
    if (!adentro || e.ctrlKey) return;
    e.preventDefault();
    const k = e.deltaMode === 1 ? 24 : e.deltaMode === 2 ? lienzo.clientHeight : 1;
    enviar('rueda', -e.deltaX * k, -e.deltaY * k, teclas(e));
  }, { passive: false });

  // ---------------------------------------------------------------- el teclado
  let suelto = false;
  const deLaPagina = e => {
    const comando = e.ctrlKey || e.metaKey;
    // Con Escape y después Tab se sale de la ventana.
    if (e.key === 'Tab') return suelto || comando || e.altKey;
    // Copiar, cortar y pegar llegan por otro lado. Lo demás del navegador sigue siendo suyo.
    if (comando) return !/^([afoyz0-5+=\-]|Arrow\w+|Home|End|Backspace|Delete)$/i.test(e.key);
    return /^F([1-46-9]|1[0-2])$/.test(e.key);
  };
  al(escriba, 'keydown', e => {
    if (deLaPagina(e)) return;
    suelto = e.key === 'Escape';
    enviar('tecla', e.key, 1, Number(e.repeat), teclas(e));
    if (e.key.length > 1 && e.key !== 'Dead' && e.key !== 'Process' || e.ctrlKey || e.metaKey) e.preventDefault();
  });
  al(escriba, 'keyup', e => {
    if (!deLaPagina(e)) enviar('tecla', e.key, 0, 0, teclas(e));
  });
  // Siempre tiene un espacio, para enterarse cuando un teclado táctil borra.
  const vaciar = () => {
    escriba.value = ' ';
    escriba.setSelectionRange(1, 1);
  };
  al(escriba, 'input', e => {
    if (e.isComposing) return;
    // Si estaba todo seleccionado, lo que se escribió pisó también el espacio.
    const texto = escriba.value.replace(/^ /, '');
    if (!escriba.value) for (const apretada of [1, 0]) enviar('tecla', 'Backspace', apretada, 0, 0);
    else if (e.data === null && e.inputType === 'insertLineBreak') for (const apretada of [1, 0]) enviar('tecla', 'Enter', apretada, 0, 0);
    else if (texto) enviar('texto', texto);
    vaciar();
  });
  al(escriba, 'compositionupdate', e => enviar('componiendo', e.data));
  al(escriba, 'compositionend', e => {
    enviar('compuesto', e.data);
    vaciar();
  });
  for (const [evento, que] of [['copy', 'copiar'], ['cut', 'cortar']]) al(escriba, evento, e => {
    e.preventDefault();
    enviar(que);
  });
  al(escriba, 'paste', e => {
    e.preventDefault();
    enviar('pegar', e.clipboardData.getData('text'));
  });
  al(escriba, 'focus', () => {
    suelto = false;
    vaciar();
    enviar('foco', 1);
  });
  al(escriba, 'blur', () => enviar('foco', 0));

  return {
    enviar,
    cerrar() {
      fin.abort();
      obrero.terminate();
      lienzo.remove();
    },
  };
}
