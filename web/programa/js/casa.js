// La computadora de Juli, que no existe: 418 archivos sueltos en Descargas y algo de pasado.

import { Archivo, reloj } from './disco.js';
import { retratar } from './fotos.js';

export const CASA = '/Usuarios/Juli';
export const DATOS = '/Datos';
const KB = 1024, MB = KB * KB, DIA = 86400000;
const bytes = new TextEncoder();

/** Siempre la misma suerte: así todos ven la misma computadora. */
export function suerte(semilla) {
  let a = semilla;
  const r = () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  r.entre = (x, y) => Math.floor(x + r() * (y - x));
  r.una = v => v[Math.floor(r() * v.length)];
  return r;
}

const dos = n => String(n).padStart(2, '0');
const dia = ms => {
  const d = new Date(ms);
  return `${d.getFullYear()}${dos(d.getMonth() + 1)}${dos(d.getDate())}`;
};
const hora = ms => {
  const d = new Date(ms);
  return `${dos(d.getHours())}${dos(d.getMinutes())}${dos(d.getSeconds())}`;
};
const iso = ms => {
  const d = new Date(ms);
  return `${d.getFullYear()}-${dos(d.getMonth() + 1)}-${dos(d.getDate())}T${dos(d.getHours())}:${dos(d.getMinutes())}:${dos(d.getSeconds())}`;
};

const MESES = ['enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio', 'julio', 'agosto', 'septiembre', 'octubre'];

// Cuántos hay de cada clase, cómo se llaman y cuánto pesan.
const CLASES = r => {
  const fecha = () => dia(reloj.ahora() - r.entre(1, 700) * DIA);
  const wa = () => `WA${String(r.entre(0, 60)).padStart(4, '0')}`;
  return [
    [148, 0.9 * MB, 4 * MB, () => r.una([`IMG-${fecha()}-${wa()}.jpg`, `IMG_${fecha()}_${r.entre(10, 23)}${r.entre(10, 59)}${r.entre(10, 59)}.jpg`, `Captura de pantalla ${r.entre(1, 400)}.png`, `foto${r.entre(1, 400)}.jpg`, 'vacaciones.jpg', 'perro.jpeg', 'fondo de pantalla.png', 'logo.png'])],
    [73, 60 * KB, 6 * MB, () => r.una([`factura_${r.entre(1000, 99999)}.pdf`, `comprobante ${r.entre(1, 99)}.pdf`, 'Contrato de alquiler.pdf', `resumen-tarjeta-${r.una(MESES)}.pdf`, 'CV actualizado.pdf', 'entradas recital.pdf', `Boleta ${r.entre(100, 999)}.pdf`])],
    [48, 8 * KB, 900 * KB, () => r.una(['carta.docx', 'apuntes.docx', 'resumen historia.docx', 'notas.txt', `trabajo practico ${r.entre(1, 40)}.docx`, 'receta torta.docx', 'lista de compras.txt', 'leeme.txt', `monografia v${r.entre(1, 30)}.docx`])],
    [31, 6 * MB, 190 * MB, () => r.una([`VID-${fecha()}-${wa()}.mp4`, `VID_${fecha()}.mp4`, `video${r.entre(1, 90)}.mov`, 'cumple abuela.mp4'])],
    [29, MB, 14 * MB, () => r.una([`Track ${dos(r.entre(1, 40))}.mp3`, `AUD-${fecha()}-${wa()}.opus`, 'Cancion preferida.mp3', `podcast ${r.entre(1, 60)}.mp3`])],
    [23, MB, 120 * MB, () => r.una([`fotos-${r.entre(1, 50)}.zip`, 'juego.rar', `entrega_${r.entre(1, 40)}.zip`, 'fuentes.7z', `drive-download-${fecha()}-001.zip`])],
    [19, 2 * MB, 140 * MB, () => r.una(['ChromeSetup.exe', 'Instalar_WhatsApp.exe', 'SteamSetup.exe', `driver-impresora-${r.entre(1, 20)}.exe`, 'zoom.msi', 'vlc-3.0.20-win64.exe', 'OfficeSetup.exe'])],
    [16, 9 * KB, 700 * KB, () => r.una(['gastos.xlsx', 'presupuesto 2026.xlsx', `planilla${r.entre(1, 40)}.xlsx`, 'notas alumnos.csv', 'horarios.ods'])],
    [9, 700 * KB, 18 * MB, () => r.una(['presentacion final.pptx', `clase ${r.entre(1, 30)}.pptx`, 'charla.odp'])],
    [5, 200 * KB, 3 * MB, () => r.una(['el principito.epub', 'cuentos.epub', 'novela.mobi', `libro${r.entre(1, 30)}.epub`])],
    [6, KB, 400 * KB, () => r.una([`archivo${r.entre(1, 90)}.dat`, 'datos.xyz', 'backup.bak', 'config.cfgx', `nota${r.entre(1, 20)}.zzz`])],
  ];
};

/** Llena el disco. Las fotos se dibujan acá: no hay que bajarlas. */
export async function armar(raiz) {
  const r = suerte(7), ahora = reloj.ahora();
  const { fotos, capturas } = await retratar(suerte(11), 26, 10);
  const D = `${CASA}/Descargas`, E = `${CASA}/Escritorio`, DOC = `${CASA}/Documentos`, IMA = `${CASA}/Imágenes`;
  for (const n of ['Descargas', 'Escritorio', 'Documentos', 'Imágenes', 'Videos', 'Música']) raiz.crear(`${CASA}/${n}`);

  // Cada archivo es distinto de los demás, salvo los que se copian a propósito.
  let cuenta = 0;
  const firma = (cuerpo, texto) => {
    const cola = bytes.encode(`${texto}#${cuenta++}`), b = new Uint8Array((cuerpo?.length ?? 0) + cola.length);
    if (cuerpo) b.set(cuerpo);
    b.set(cola, b.length - cola.length);
    return b;
  };
  const poner = (ruta, peso, dias, cuerpo) => {
    const datos = firma(cuerpo, ruta);
    return raiz.poner(ruta, new Archivo({ peso: Math.max(Math.round(peso), datos.length), fecha: ahora - dias * DIA - r.entre(0, 36000) * 1000, datos }));
  };
  const imagen = n => (/^Captura|^fondo|^logo|^captura/.test(n) ? r.una(capturas) : /\.jpe?g$/.test(n) ? r.una(fotos) : null);

  for (const [cuantos, menos, mas, nombre] of CLASES(r)) {
    for (let hechos = 0; hechos < cuantos;) {
      let n = nombre();
      if (raiz.buscar(`${D}/${n}`)) n = n.replace('.', ` (${r.entre(1, 9)}).`);
      if (raiz.buscar(`${D}/${n}`)) continue;
      poner(`${D}/${n}`, r.entre(menos, mas), r.entre(1, 700), imagen(n));
      hechos++;
    }
  }
  // Lo que no hay que tocar: algo a medio bajar y carpetas que ya estaban armadas.
  poner(`${D}/desktop.ini`, 282, 300);
  poner(`${D}/pelicula.mkv.crdownload`, 40 * MB, 0);
  poner(`${D}/Mi juego/juego.exe`, 9 * MB, 200);
  poner(`${D}/Mi juego/datos/niveles.pak`, 9 * MB, 200);
  for (const n of [1, 2, 3]) poner(`${D}/Fotos del viaje/IMG_${n}.jpg`, MB, 90, fotos[n]);

  for (const n of ['notas.txt', 'captura.png', 'presupuesto.xlsx', 'CV actualizado.pdf', 'factura luz.pdf', 'logo nuevo.png', 'reunion.docx', 'musica para correr.mp3']) poner(`${E}/${n}`, r.entre(20 * KB, 3 * MB), r.entre(0, 20), imagen(n));
  poner(`${E}/Chrome.lnk`, 2000, 400);
  poner(`${E}/Word.lnk`, 2000, 400);
  for (const n of ['Contrato de alquiler.docx', 'Declaracion jurada.pdf', 'Plan de estudio.xlsx']) poner(`${DOC}/${n}`, r.entre(20 * KB, 3 * MB), r.entre(30, 300));
  fotos.slice(8).forEach((f, i) => poner(`${IMA}/DSC_0${500 + i}.jpg`, r.entre(2 * MB, 4 * MB), 200 + i, f));

  // El mismo archivo, con otro nombre, en varios lugares.
  const igual = (peso, cuerpo, ...sitios) => {
    const datos = firma(cuerpo, 'copia');
    for (const [ruta, dias] of sitios) raiz.poner(`${CASA}/${ruta}`, new Archivo({ peso: Math.max(Math.round(peso), datos.length), fecha: ahora - dias * DIA, datos }));
  };
  igual(3.8 * MB, fotos[0], ['Imágenes/Cumple de Juli/DSC_0412.jpg', 340], ['Descargas/IMG-20260114-WA0007.jpg', 30], ['Descargas/Copia de DSC_0412.jpg', 8]);
  igual(2.6 * MB, fotos[1], ['Imágenes/Vacaciones/atardecer.jpg', 310], ['Escritorio/atardecer (1).jpg', 12]);
  igual(3.1 * MB, fotos[2], ['Imágenes/Cumple de Juli/torta.jpg', 338], ['Descargas/torta (1).jpg', 30]);
  igual(12 * MB, null, ['Documentos/Trabajo/entrega final.zip', 45], ['Descargas/entrega final (2).zip', 44], ['Escritorio/entregar.zip', 21]);
  igual(24 * MB, null, ['Documentos/Familia/primeros pasos.mp4', 188], ['Descargas/VID-20260614-WA0003.mp4', 190]);
  igual(7.4 * MB, null, ['Documentos/Casa/Manual lavarropas.pdf', 400], ['Descargas/Manual lavarropas.pdf', 62]);
  igual(1.8 * MB, null, ['Documentos/Casa/Contrato firmado.pdf', 90], ['Descargas/Contrato firmado.pdf', 88]);

  pasado(raiz, ahora, poner, fotos, capturas);
}

/** Lo que Juli ya ordenó antes. Se puede deshacer: los archivos están donde dice. */
function pasado(raiz, ahora, poner, fotos, capturas) {
  const uno = (carpeta, dias, archivos) => {
    const cuando = ahora - dias * DIA, base = `${CASA}/${carpeta}`, creadas = new Set();
    const movimientos = archivos.map(([nombre, categoria], i) => {
      const destino = `${base}/${categoria}/${nombre}`;
      if (!raiz.buscar(`${base}/${categoria}`)) creadas.add(`${base}/${categoria}`);
      const cuerpo = /\.jpg$/.test(nombre) ? fotos[i % fotos.length] : /\.png$/.test(nombre) ? capturas[i % capturas.length] : null;
      const a = poner(destino, 90 * KB + i * 71 * KB, dias + 3 + i, cuerpo);
      return { origen: `${base}/${nombre}`, destino, tamano: a.peso, mtime_ms: Math.round(a.fecha - new Date(a.fecha).getTimezoneOffset() * 60000), categoria };
    });
    const id = `${dia(cuando)}-${hora(cuando)}-000`;
    const registro = { id, fecha: iso(cuando), raiz: base, modo: 'tipo', recursivo: false, movimientos, carpetas_creadas: [...creadas], carpetas_borradas: [], fallos: [], avisos: [], deshecha: false, version: '2.0.0' };
    const datos = bytes.encode(JSON.stringify(registro));
    raiz.poner(`${DATOS}/historial/${id}.json`, new Archivo({ peso: datos.length, fecha: cuando, datos }));
  };
  const serie = (n, f, categoria) => Array.from({ length: n }, (_, i) => [f(i + 1), categoria]);
  uno('Escritorio', 33.2, [...serie(12, i => `Captura ${i}.png`, 'Imágenes'), ['trabajo.docx', 'Documentos'], ['datos.csv', 'Hojas de cálculo']]);
  uno('Documentos', 9.4, [...serie(5, i => `recibo ${i}.pdf`, 'PDF'), ['carta banco.docx', 'Documentos'], ['cuentas.xlsx', 'Hojas de cálculo']]);
  uno('Escritorio', 0.12, [['plano cocina.pdf', 'PDF'], ['menu.docx', 'Documentos'], ['patio.jpg', 'Imágenes'], ['tema nuevo.mp3', 'Música']]);
}

/** Algo que se acaba de bajar. */
export async function bajar(raiz, r) {
  const ahora = reloj.ahora(), n = r.entre(100, 999);
  const [nombre, peso] = r.una([
    [`comprobante de pago ${n}.pdf`, 240 * KB], [`IMG-${dia(ahora)}-WA0${n}.jpg`, 2.2 * MB], [`presupuesto pintura ${n}.xlsx`, 38 * KB],
    [`audio ${n}.mp3`, 3.1 * MB], [`apuntes clase ${n}.docx`, 120 * KB], [`fotos cumple ${n}.zip`, 48 * MB],
  ]);
  const cuerpo = /\.jpg$/.test(nombre) ? (await retratar(r, 1, 0)).fotos[0] : null;
  const cola = bytes.encode(`${nombre}${ahora}`), datos = new Uint8Array((cuerpo?.length ?? 0) + cola.length);
  if (cuerpo) datos.set(cuerpo);
  datos.set(cola, datos.length - cola.length);
  raiz.poner(`${CASA}/Descargas/${nombre}`, new Archivo({ peso: Math.max(Math.round(peso), datos.length), fecha: ahora, datos }));
  return nombre;
}
