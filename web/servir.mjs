// Sirve una carpeta para verla en esta computadora: node web/servir.mjs _site [puerto]

import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, normalize } from 'node:path';
import { pathToFileURL } from 'node:url';

const TIPOS = { '.html': 'text/html; charset=utf-8', '.css': 'text/css', '.js': 'text/javascript', '.woff2': 'font/woff2', '.webp': 'image/webp', '.png': 'image/png' };

/** Devuelve la dirección y cómo cerrarlo. */
export async function servir(carpeta, puerto = 0) {
  const servidor = createServer(async (pedido, respuesta) => {
    const ruta = normalize(decodeURIComponent(new URL(pedido.url, 'http://x').pathname));
    const archivo = join(carpeta, ruta.endsWith('/') ? `${ruta}index.html` : ruta);
    try {
      const datos = await readFile(archivo);
      respuesta.writeHead(200, { 'content-type': TIPOS[extname(archivo)] ?? 'application/octet-stream', 'content-length': datos.length });
      respuesta.end(datos);
    } catch {
      respuesta.writeHead(404).end();
    }
  });
  await new Promise(listo => servidor.listen(puerto, '127.0.0.1', listo));
  return { url: `http://127.0.0.1:${servidor.address().port}/`, cerrar: () => servidor.close() };
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { url } = await servir(process.argv[2] ?? '_site', Number(process.argv[3]) || 8000);
  console.log(url);
}
