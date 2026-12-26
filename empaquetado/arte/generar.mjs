// Genera el ícono del programa y las imágenes del instalador a partir de `dibujos.js`.
//
//   npm install --no-save playwright && npx playwright install chromium
//   node empaquetado/arte/generar.mjs                 escribe todos los archivos
//   node empaquetado/arte/generar.mjs --muestra x.png  además, todo junto y ampliado para revisar

import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const aca = dirname(fileURLToPath(import.meta.url));
const ventana = join(aca, '../../crates/organizador-gui/assets');
const imagenes = join(aca, '../imagenes');

// Los tamaños que usa Inno Setup 6.6+ con la pantalla al 100, 125, 150, 175, 200, 225 y 250 %.
const GRANDES = [[202, 386], [269, 515], [336, 643], [403, 772], [430, 824], [498, 953], [534, 1022]];
const CHICAS = [58, 77, 97, 116, 124, 143, 159];

const navegador = await chromium.launch();
const pagina = await navegador.newPage();
await pagina.addScriptTag({ path: join(aca, 'dibujos.js') });

// Dibuja y devuelve el PNG o, con `crudo`, los píxeles.
async function dibujar(nombre, ancho, alto, argumentos = [], crudo = false) {
  const resultado = await pagina.evaluate(
    ([nombre, ancho, alto, argumentos, crudo]) => {
      const lienzo = document.createElement('canvas');
      [lienzo.width, lienzo.height] = [ancho, alto];
      const c = lienzo.getContext('2d');
      window.dibujos[nombre](c, ...argumentos);
      return crudo
        ? Array.from(c.getImageData(0, 0, ancho, alto).data)
        : lienzo.toDataURL('image/png').split(',')[1];
    },
    [nombre, ancho, alto, argumentos, crudo],
  );
  return crudo ? resultado : Buffer.from(resultado, 'base64');
}

// Una imagen de un .ico como la espera Windows: cabecera, filas de abajo hacia arriba en BGRA y
// una máscara que ya no se usa pero que tiene que estar.
function dib(rgba, lado) {
  const mascara = Math.ceil(lado / 32) * 4 * lado;
  const salida = Buffer.alloc(40 + lado * lado * 4 + mascara);
  salida.writeUInt32LE(40, 0);
  salida.writeInt32LE(lado, 4);
  salida.writeInt32LE(lado * 2, 8);
  salida.writeUInt16LE(1, 12);
  salida.writeUInt16LE(32, 14);
  salida.writeUInt32LE(lado * lado * 4 + mascara, 20);
  for (let y = 0; y < lado; y++) {
    for (let x = 0; x < lado; x++) {
      const [r, g, b, a] = rgba.slice((y * lado + x) * 4, (y * lado + x) * 4 + 4);
      salida.set([b, g, r, a], 40 + ((lado - 1 - y) * lado + x) * 4);
    }
  }
  return salida;
}

function ico(imagenes) {
  const cabecera = Buffer.alloc(6 + 16 * imagenes.length);
  cabecera.writeUInt16LE(1, 2);
  cabecera.writeUInt16LE(imagenes.length, 4);
  let desde = cabecera.length;
  imagenes.forEach(({ lado, datos }, i) => {
    const e = 6 + 16 * i;
    cabecera.set([lado % 256, lado % 256], e);
    cabecera.writeUInt16LE(1, e + 4);
    cabecera.writeUInt16LE(32, e + 6);
    cabecera.writeUInt32LE(datos.length, e + 8);
    cabecera.writeUInt32LE(desde, e + 12);
    desde += datos.length;
  });
  return Buffer.concat([cabecera, ...imagenes.map((i) => i.datos)]);
}

mkdirSync(imagenes, { recursive: true });
const lados = await pagina.evaluate(() => Object.keys(window.dibujos.ICONOS).map(Number));
const partes = [];
for (const lado of lados) {
  // El de 256 va como PNG, que pesa mucho menos; los demás, como los entiende cualquier programa.
  const datos = lado === 256
    ? await dibujar('icono', lado, lado)
    : dib(await dibujar('icono', lado, lado, [], true), lado);
  partes.push({ lado, datos });
}
writeFileSync(join(ventana, 'icono.ico'), ico(partes));
writeFileSync(join(ventana, 'icono-256.png'), partes.at(-1).datos);

for (const tema of ['claro', 'oscuro']) {
  for (const [ancho, alto] of GRANDES) {
    for (const [nombre, listo] of [['inicio', false], ['final', true]]) {
      const png = await dibujar('asistente', ancho, alto, [tema, listo]);
      writeFileSync(join(imagenes, `${nombre}-${tema}-${ancho}.png`), png);
    }
  }
}
for (const lado of CHICAS) {
  writeFileSync(join(imagenes, `chica-${lado}.png`), await dibujar('chica', lado, lado));
}

const muestra = process.argv.indexOf('--muestra');
if (muestra > 0) {
  await pagina.setViewportSize({ width: 1500, height: 900 });
  await pagina.evaluate(() => window.dibujos.muestra(document.body));
  await pagina.screenshot({ path: process.argv[muestra + 1], fullPage: true });
}
await navegador.close();
