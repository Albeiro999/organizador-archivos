// Abre la página ya armada en un navegador de verdad y usa el programa. Se corre antes de publicar.
//
//   npm install --no-save playwright-core
//   NAVEGADOR=chrome node web/probar.mjs _site

import assert from 'node:assert/strict';
import { chromium } from 'playwright-core';
import { servir } from './servir.mjs';

const { url, cerrar } = await servir(process.argv[2]);
// Sin placa de video, WebGL lo hace el procesador.
const navegador = await chromium.launch({ channel: process.env.NAVEGADOR, args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
const errores = [];

async function abrir(opciones) {
  const contexto = await navegador.newContext({ locale: 'es-AR', reducedMotion: 'reduce', ...opciones });
  const p = await contexto.newPage();
  p.on('pageerror', e => errores.push(e.message));
  p.on('console', m => m.type() === 'error' && errores.push(m.text()));
  p.on('response', r => r.status() >= 400 && errores.push(`${r.status()} ${r.url()}`));
  await p.goto(url);
  return p;
}
const resumen = (p, dice) => p.waitForFunction(dice => document.querySelector('.explorador .resumen').textContent === dice, dice);

/** Aprieta el botón amarillo del programa, abajo a la derecha. */
async function ordenar(p, tocar) {
  const lienzo = p.locator('.programa canvas'), { width, height } = await lienzo.boundingBox();
  const position = { x: width - 90, y: height - 42 };
  await (tocar ? lienzo.tap({ position }) : lienzo.click({ position }));
}

async function computadora() {
  // Con la ventana angosta espera a que lo pidan. Al agrandarla, se abre solo.
  const p = await abrir({ viewport: { width: 600, height: 900 } });
  await p.locator('#compu').scrollIntoViewIfNeeded();
  await p.waitForSelector('.portal img');
  await p.setViewportSize({ width: 1440, height: 900 });
  await p.waitForSelector('.andando');
  await resumen(p, '415 archivos y 2 carpetas');
  await ordenar(p);
  await resumen(p, '1 archivo y 14 carpetas');
  await p.click('.bajar');
  await resumen(p, '2 archivos y 14 carpetas');
  await p.click('[data-hacer=empezar]');
  await resumen(p, '415 archivos y 2 carpetas');
}

async function telefono() {
  const ancho = 390;
  const p = await abrir({ viewport: { width: ancho, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true });
  assert.equal(await p.evaluate(() => document.documentElement.scrollWidth), ancho, 'la página se sale a lo ancho');
  await p.tap('.abrir-programa');
  await p.waitForSelector('.andando');
  await ordenar(p, true);
  await resumen(p, '1 archivo y 14 carpetas');
  await p.tap('.salir');
  await p.waitForSelector('.completa', { state: 'detached' });
  await p.tap('[data-ver=historial]');
  await p.waitForSelector('.completa .programa canvas');
}

await Promise.all([computadora(), telefono()]);
await navegador.close();
cerrar();
assert.deepEqual(errores, []);
console.log('La página anda.');
