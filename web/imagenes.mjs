// Vuelve a hacer las imágenes de la página: las del programa (que se ven mientras se abre), la
// que aparece al compartir el enlace, la foto de ejemplo y los íconos. `instalador.webp` es una
// captura del instalador en Windows.
//
//   npm install --no-save playwright && npx playwright install chromium
//   web/construir.sh _site
//   node web/imagenes.mjs _site

import { writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';
import { servir } from './servir.mjs';

const aca = dirname(fileURLToPath(import.meta.url));
const { url, cerrar } = await servir(process.argv[2]);
// Sin placa de video, WebGL lo hace el procesador.
const navegador = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
const guardar = (nombre, datos) => writeFile(join(aca, 'imagenes', nombre), datos);

async function abrir(medidas, estilo = '') {
  const contexto = await navegador.newContext({ locale: 'es-AR', timezoneId: 'America/Argentina/Buenos_Aires', ...medidas });
  const p = await contexto.newPage();
  await p.goto(url);
  if (estilo) await p.addStyleTag({ content: estilo });
  return p;
}

/** Pasa un PNG a WebP: lo hace el navegador. */
async function aWebp(p, png) {
  const texto = await p.evaluate(async png => {
    const imagen = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
    const lienzo = new OffscreenCanvas(imagen.width, imagen.height);
    lienzo.getContext('2d').drawImage(imagen, 0, 0);
    const bytes = new Uint8Array(await (await lienzo.convertToBlob({ type: 'image/webp', quality: 0.78 })).arrayBuffer());
    return btoa(Array.from(bytes, b => String.fromCharCode(b)).join(''));
  }, png.toString('base64'));
  return Buffer.from(texto, 'base64');
}

async function programa(nombre, ancho, alto, tema) {
  const p = await abrir({ viewport: { width: 1440, height: 1000 }, deviceScaleFactor: 2, colorScheme: tema === 'claro' ? 'light' : 'dark', reducedMotion: 'reduce', bypassCSP: true }, `.programa .cuerpo { flex: none; width: ${ancho}px; height: ${alto}px; min-height: 0; border-radius: 0; } .pestanas { display: none; }`);
  await p.locator('.programa').scrollIntoViewIfNeeded();
  await p.waitForSelector('.andando');
  // Las miniaturas se hacen de a una.
  await p.waitForTimeout(2500);
  await guardar(`${nombre}-${tema}.webp`, await aWebp(p, await p.locator('.programa canvas').screenshot()));
}

/** La portada sola. Mide 1200 por 630, con todo agrandado para que se lea en chico. */
async function compartir() {
  const p = await abrir({ viewport: { width: 900, height: 473 }, deviceScaleFactor: 4 / 3 }, `
    .pestanas > .boton, .pestana:not(.marca), .bajada, .acciones, .portada .chico, .pie-de-hoja { display: none !important; }
    .portada { min-height: 0 !important; height: 413px; } .portada h1 { font-size: 70px; } .presentacion { padding: 24px 36px 0; }`);
  await p.waitForTimeout(12000);
  await guardar('compartir.png', await p.screenshot({ clip: { x: 0, y: 0, width: 900, height: 472.5 } }));
}

/** La misma foto que hay repetida en la carpeta de ejemplo, tres veces más grande. */
async function foto() {
  const p = await abrir({ bypassCSP: true });
  const png = await p.evaluate(async () => {
    const { retratar } = await import('/programa/js/fotos.js'), { suerte } = await import('/programa/js/casa.js');
    const DeSiempre = OffscreenCanvas;
    globalThis.OffscreenCanvas = class extends DeSiempre {
      constructor(ancho, alto) {
        super(ancho * 3, alto * 3);
      }
      getContext(...que) {
        const c = super.getContext(...que);
        c.setTransform(3, 0, 0, 3, 0, 0);
        return c;
      }
      convertToBlob() {
        return super.convertToBlob({ type: 'image/png' });
      }
    };
    const { fotos } = await retratar(suerte(11), 1, 0);
    globalThis.OffscreenCanvas = DeSiempre;
    return btoa(Array.from(new Uint8Array(await new Blob([fotos[0]]).arrayBuffer()), b => String.fromCharCode(b)).join(''));
  });
  await guardar('foto.webp', await aWebp(p, Buffer.from(png, 'base64')));
}

async function iconos() {
  const p = await abrir({ viewport: { width: 200, height: 200 } }, 'body { margin: 0; background: none; } body > :not(.dibujos, .icono) { display: none; } .icono { position: fixed; inset: 0 auto auto 0; }');
  for (const [nombre, lado, dibujo, fondo] of [['icono.png', 64, 60, 'transparent'], ['icono-180.png', 180, 132, '#e6ebf0']]) {
    await p.evaluate(([lado, dibujo, fondo]) => {
      document.querySelector('.icono')?.remove();
      document.body.insertAdjacentHTML('beforeend', `<div class="icono" style="display: grid; place-items: center; width: ${lado}px; height: ${lado}px; background: ${fondo}"><svg viewBox="0 0 44 38" width="${dibujo}" height="${dibujo * 38 / 44}"><use href="#i-logo"/></svg></div>`);
    }, [lado, dibujo, fondo]);
    await guardar(nombre, await p.locator('.icono').screenshot({ omitBackground: true }));
  }
}

const que = process.argv.slice(3);
const tareas = {
  programa: () => Promise.all(['claro', 'oscuro'].flatMap(tema => [programa('programa', 936, 650, tema), programa('programa-chico', 480, 540, tema)])),
  compartir, foto, iconos,
};
await Promise.all(Object.entries(tareas).filter(([n]) => !que.length || que.includes(n)).map(([, hacer]) => hacer()));
await navegador.close();
cerrar();
