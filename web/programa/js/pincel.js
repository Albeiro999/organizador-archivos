// Pinta los triángulos que manda el programa. El mismo resultado que en Windows: los colores ya
// vienen multiplicados por su transparencia y se mezclan tal cual.

const VERTICES = `#version 300 es
uniform vec2 medida;
in vec2 lugar; in vec2 recorte; in vec4 tinte;
out vec2 v_recorte; out vec4 v_tinte;
void main() {
  gl_Position = vec4(2.0 * lugar.x / medida.x - 1.0, 1.0 - 2.0 * lugar.y / medida.y, 0.0, 1.0);
  v_recorte = recorte; v_tinte = tinte;
}`;
const COLORES = `#version 300 es
precision mediump float;
uniform sampler2D imagen;
in vec2 v_recorte; in vec4 v_tinte;
out vec4 color;
void main() { color = v_tinte * texture(imagen, v_recorte); }`;

const [EMPIEZA, TEXTURA, TRIANGULOS, SOLTAR, TERMINA] = [1, 2, 3, 4, 5];

export function pincel(lienzo) {
  const gl = lienzo.getContext('webgl2', { alpha: false, antialias: false, depth: false, stencil: false, premultipliedAlpha: true, preserveDrawingBuffer: false });
  if (!gl) return null;
  const parte = (tipo, codigo) => {
    const s = gl.createShader(tipo);
    gl.shaderSource(s, codigo);
    gl.compileShader(s);
    return s;
  };
  const p = gl.createProgram();
  gl.attachShader(p, parte(gl.VERTEX_SHADER, VERTICES));
  gl.attachShader(p, parte(gl.FRAGMENT_SHADER, COLORES));
  ['lugar', 'recorte', 'tinte'].forEach((n, i) => gl.bindAttribLocation(p, i, n));
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) return null;
  const medida = gl.getUniformLocation(p, 'medida');
  const [vertices, indices] = [gl.createBuffer(), gl.createBuffer()];
  gl.bindVertexArray(gl.createVertexArray());
  gl.bindBuffer(gl.ARRAY_BUFFER, vertices);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indices);
  gl.enableVertexAttribArray(0);
  gl.enableVertexAttribArray(1);
  gl.enableVertexAttribArray(2);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 20, 0);
  gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 20, 8);
  gl.vertexAttribPointer(2, 4, gl.UNSIGNED_BYTE, true, 20, 16);

  const texturas = new Map();
  let falta = [], sueltas = [];

  const imagen = (mem, d, h) => {
    const [, n, x, y, ancho, alto, suave] = h, puntos = new Uint8Array(mem, d, ancho * alto * 4);
    let t = texturas.get(n);
    if (!t) texturas.set(n, (t = gl.createTexture()));
    gl.bindTexture(gl.TEXTURE_2D, t);
    if (x === 0xffffffff) {
      const filtro = suave ? gl.LINEAR : gl.NEAREST;
      for (const [q, v] of [[gl.TEXTURE_MIN_FILTER, filtro], [gl.TEXTURE_MAG_FILTER, filtro], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, q, v);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, ancho, alto, 0, gl.RGBA, gl.UNSIGNED_BYTE, puntos);
    } else gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, ancho, alto, gl.RGBA, gl.UNSIGNED_BYTE, puntos);
  };

  /** Recibe lo que el programa escribe en `/dev/pantalla`: un encabezado y, si hace falta, sus datos. */
  const recibir = (mem, donde, largo) => {
    if (falta.length) return falta.shift()(mem, donde, largo);
    const h = Array.from(new Uint32Array(mem, donde, largo >> 2));
    switch (h[0]) {
      case EMPIEZA: {
        const escala = new Float32Array(mem, donde, 2)[1];
        gl.viewport(0, 0, lienzo.width, lienzo.height);
        gl.disable(gl.SCISSOR_TEST);
        gl.clear(gl.COLOR_BUFFER_BIT);
        gl.useProgram(p);
        gl.uniform2f(medida, lienzo.width / escala, lienzo.height / escala);
        gl.enable(gl.BLEND);
        gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
        gl.enable(gl.SCISSOR_TEST);
        break;
      }
      case TEXTURA:
        falta = [(m, d) => imagen(m, d, h)];
        break;
      case TRIANGULOS: {
        const [, n, x0, y0, x1, y1, cuantos] = h;
        falta = [
          (m, d, l) => gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint8Array(m, d, l), gl.STREAM_DRAW),
          (m, d, l) => {
            gl.bufferData(gl.ARRAY_BUFFER, new Uint8Array(m, d, l), gl.STREAM_DRAW);
            gl.scissor(x0, lienzo.height - y1, Math.max(0, x1 - x0), Math.max(0, y1 - y0));
            gl.bindTexture(gl.TEXTURE_2D, texturas.get(n) ?? null);
            gl.drawElements(gl.TRIANGLES, cuantos, gl.UNSIGNED_INT, 0);
          },
        ];
        break;
      }
      case SOLTAR:
        sueltas.push(h[1]);
        break;
      case TERMINA:
        for (const n of sueltas) {
          gl.deleteTexture(texturas.get(n));
          texturas.delete(n);
        }
        sueltas = [];
    }
  };
  /** Se olvida de todo: va a dibujar otro programa. */
  const limpiar = () => {
    for (const t of texturas.values()) gl.deleteTexture(t);
    texturas.clear();
    falta = [];
    sueltas = [];
  };
  return { recibir, limpiar, lado: gl.getParameter(gl.MAX_TEXTURE_SIZE) };
}
