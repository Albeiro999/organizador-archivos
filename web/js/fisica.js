// Cajas que caen, chocan y se quedan quietas unas arriba de otras. El método es el de
// Box2D Lite, de Erin Catto: impulsos que se repiten hasta que todo cierra, empezando por los
// del paso anterior. Las medidas son píxeles y segundos.

const GRAVEDAD = 2600;
const VUELTAS = 9;
/** Cuánto se pueden pisar dos cajas sin que se corrija: evita que tiemblen. */
const HOLGURA = 0.6;
const CORRECCION = 0.2;

export function caja(ancho, alto, { x = 0, y = 0, giro = 0, fija = false, roce = 0.55 } = {}) {
  const masa = ancho * alto, inercia = (masa * (ancho * ancho + alto * alto)) / 12;
  return {
    x, y, giro, vx: 0, vy: 0, vg: 0, ax: ancho / 2, ay: alto / 2, roce, radio: Math.hypot(ancho, alto) / 2, c: 1, s: 0,
    fija, masa, inercia, im: fija ? 0 : 1 / masa, ii: fija ? 0 : 1 / inercia, siestas: 0,
  };
}

// Un montón nunca deja de acomodarse del todo. La que casi no se movió en un rato se duerme:
// queda clavada hasta que algo la golpea.
const RATO = 0.25;
/** Y si en este tiempo no se aquietó sola, se duerme entera: alguna pila temblaría para siempre. */
const TOPE = 7;
const dormir = (c, vecinas) => Object.assign(c, { im: 0, ii: 0, vx: 0, vy: 0, vg: 0, apoyos: vecinas.map(v => [v, v.x, v.y]) });
// Si se corrió algo de lo que la sostenía, no puede seguir durmiendo en el aire.
const sinApoyo = c => c.apoyos.some(([v, x, y]) => Math.abs(v.x - x) + Math.abs(v.y - y) > 4);
const despertar = c => {
  c.siestas = 0;
  if (!c.im && !c.fija) Object.assign(c, { im: 1 / c.masa, ii: 1 / c.inercia });
};
const rapidez = c => Math.abs(c.vx) + Math.abs(c.vy) + Math.abs(c.vg) * c.radio;

// Dónde se tocan dos cajas: hasta dos puntos, con cuánto se pisan y hacia dónde empujar.
export function choque(a, b) {
  const dx = b.x - a.x, dy = b.y - a.y;
  if (dx * dx + dy * dy > (a.radio + b.radio) ** 2) return null;
  // El centro de cada una visto desde la otra, y los ejes de `b` vistos desde `a`.
  const dax = a.c * dx + a.s * dy, day = -a.s * dx + a.c * dy;
  const dbx = b.c * dx + b.s * dy, dby = -b.s * dx + b.c * dy;
  const c = a.c * b.c + a.s * b.s, s = a.c * b.s - a.s * b.c, ac = Math.abs(c), as = Math.abs(s);
  const caras = [
    Math.abs(dax) - a.ax - ac * b.ax - as * b.ay,
    Math.abs(day) - a.ay - as * b.ax - ac * b.ay,
    Math.abs(dbx) - b.ax - ac * a.ax - as * a.ay,
    Math.abs(dby) - b.ay - as * a.ax - ac * a.ay,
  ];
  if (Math.max(...caras) > 0) return null;
  // La cara que menos se pisa. Con un empate, se sigue con la primera: que no cambie a cada rato.
  let cara = 0;
  const lados = [a.ax, a.ay, b.ax, b.ay];
  for (let i = 1; i < 4; i++) if (caras[i] > 0.95 * caras[cara] + 0.01 * lados[i]) cara = i;
  const [r, o] = cara < 2 ? [a, b] : [b, a];
  const signo = ([dax, day, -dbx, -dby][cara] > 0 ? 1 : -1);
  const [nx, ny] = cara % 2 ? [-r.s * signo, r.c * signo] : [r.c * signo, r.s * signo];
  const [tx, ty, frente, costado] = cara % 2 ? [r.c, r.s, r.ay, r.ax] : [-r.s, r.c, r.ax, r.ay];

  // El borde de la otra caja que mira para acá.
  const mx = -(o.c * nx + o.s * ny), my = -(-o.s * nx + o.c * ny);
  let p;
  if (Math.abs(mx) > Math.abs(my)) p = mx > 0 ? [[o.ax, -o.ay, 1], [o.ax, o.ay, 2]] : [[-o.ax, o.ay, 3], [-o.ax, -o.ay, 4]];
  else p = my > 0 ? [[o.ax, o.ay, 5], [-o.ax, o.ay, 6]] : [[-o.ax, -o.ay, 7], [o.ax, -o.ay, 8]];
  p = p.map(([x, y, id]) => [o.x + o.c * x - o.s * y, o.y + o.s * x + o.c * y, id + cara * 100]);
  // Se recorta a lo ancho de la cara.
  const medio = r.x * tx + r.y * ty;
  for (const [lado, marca] of [[-1, 10], [1, 20]]) {
    const d = p.map(([x, y]) => lado * (x * tx + y * ty - medio) - costado);
    if (d[0] > 0 && d[1] > 0) return null;
    if (d[0] * d[1] < 0) {
      const k = d[0] / (d[0] - d[1]), i = d[0] > 0 ? 0 : 1;
      p[i] = [p[0][0] + k * (p[1][0] - p[0][0]), p[0][1] + k * (p[1][1] - p[0][1]), p[i][2] + marca];
    }
  }
  const tope = r.x * nx + r.y * ny + frente, puntos = [];
  for (const [x, y, id] of p) {
    const hueco = x * nx + y * ny - tope;
    if (hueco <= 0) puntos.push({ id, hueco, x: x - hueco * nx, y: y - hueco * ny, pn: 0, pt: 0 });
  }
  const dir = cara < 2 ? 1 : -1;
  return puntos.length ? { a, b, nx: nx * dir, ny: ny * dir, puntos } : null;
}

export class Mundo {
  constructor() {
    this.cajas = [];
    this.choques = new Map();
    this.despertar();
  }

  /** Las que la están tocando. */
  vecinas(c) {
    const v = [...(this.choques.get(c)?.keys() ?? [])];
    for (const [a, otras] of this.choques) if (otras.has(c)) v.push(a);
    return v;
  }

  /** Algo va a cambiar: de nuevo en movimiento, todas o las que se digan. */
  despertar(cuales = this.cajas) {
    this.quieto = false;
    this.tiempo = this.edad = 0;
    for (const c of cuales) {
      despertar(c);
      c.antes = [c.x, c.y, c.giro];
    }
  }

  /** Avanza `dt` segundos. */
  paso(dt) {
    const { cajas } = this, antes = this.choques, ahora = new Map();
    for (const c of cajas) {
      c.c = Math.cos(c.giro);
      c.s = Math.sin(c.giro);
    }
    for (let i = 0; i < cajas.length; i++) {
      for (let j = i + 1; j < cajas.length; j++) {
        const a = cajas[i], b = cajas[j];
        if (!a.im && !b.im) continue;
        const q = choque(a, b);
        if (!q) continue;
        if (!a.im && rapidez(b) > 170) despertar(a);
        if (!b.im && rapidez(a) > 170) despertar(b);
        // Los puntos que ya estaban arrancan con la fuerza que tenían.
        const viejo = antes.get(a)?.get(b);
        if (viejo) for (const p of q.puntos) {
          const v = viejo.puntos.find(v => v.id === p.id);
          if (v) [p.pn, p.pt] = [v.pn, v.pt];
        }
        if (!ahora.has(a)) ahora.set(a, new Map());
        ahora.get(a).set(b, q);
      }
    }
    this.choques = ahora;
    for (const c of cajas) if (c.im) c.vy += GRAVEDAD * dt;

    const todos = [];
    for (const m of ahora.values()) for (const q of m.values()) todos.push(q);
    for (const { a, b, nx, ny, puntos } of todos) {
      for (const p of puntos) {
        p.rax = p.x - a.x; p.ray = p.y - a.y;
        p.rbx = p.x - b.x; p.rby = p.y - b.y;
        const an = p.rax * ny - p.ray * nx, bn = p.rbx * ny - p.rby * nx;
        const at = p.rax * nx + p.ray * ny, bt = p.rbx * nx + p.rby * ny;
        p.mn = 1 / (a.im + b.im + a.ii * an * an + b.ii * bn * bn);
        p.mt = 1 / (a.im + b.im + a.ii * at * at + b.ii * bt * bt);
        const vn = (b.vx - b.vg * p.rby - a.vx + a.vg * p.ray) * nx + (b.vy + b.vg * p.rbx - a.vy - a.vg * p.rax) * ny;
        p.meta = Math.min((-CORRECCION / dt) * Math.min(0, p.hueco + HOLGURA), 260);
        if (vn < -260) p.meta = Math.max(p.meta, -0.22 * vn); // un poco de rebote
        empujar(a, b, p, p.pn * nx + p.pt * ny, p.pn * ny - p.pt * nx);
      }
    }
    for (let k = 0; k < VUELTAS; k++) {
      for (const { a, b, nx, ny, puntos } of todos) {
        const roce = Math.sqrt(a.roce * b.roce);
        for (const p of puntos) {
          let vx = b.vx - b.vg * p.rby - a.vx + a.vg * p.ray, vy = b.vy + b.vg * p.rbx - a.vy - a.vg * p.rax;
          const n = Math.max(0, p.pn + p.mn * (p.meta - vx * nx - vy * ny)), dn = n - p.pn;
          p.pn = n;
          empujar(a, b, p, dn * nx, dn * ny);
          vx = b.vx - b.vg * p.rby - a.vx + a.vg * p.ray;
          vy = b.vy + b.vg * p.rbx - a.vy - a.vg * p.rax;
          const tope = roce * p.pn, t = Math.max(-tope, Math.min(tope, p.pt - p.mt * (vx * ny - vy * nx))), dt2 = t - p.pt;
          p.pt = t;
          empujar(a, b, p, dt2 * ny, -dt2 * nx);
        }
      }
    }
    for (const c of cajas) {
      if (!c.im) continue;
      c.vg *= 0.996;
      if (c.endereza && c.im) c.vg -= Math.sin(c.giro) * c.endereza * dt;
      c.x += c.vx * dt;
      c.y += c.vy * dt;
      c.giro += c.vg * dt;
    }
    this.tiempo += dt;
    this.edad += dt;
    if (this.tiempo < RATO) return;
    this.tiempo = 0;
    this.quieto = true;
    if (this.edad > TOPE) {
      for (const c of cajas) if (c.im) dormir(c, this.vecinas(c));
      return;
    }
    for (const c of cajas) {
      if (!c.im) {
        if (c.fija || !sinApoyo(c)) continue;
        despertar(c);
      }
      this.quieto = false;
      const [x, y, giro] = c.antes ?? [];
      const movida = Math.abs(c.x - x) + Math.abs(c.y - y) + Math.abs(c.giro - giro) * c.radio;
      c.siestas = movida < 3.5 ? c.siestas + 1 : 0;
      c.antes = [c.x, c.y, c.giro];
      if (c.siestas > 1) dormir(c, this.vecinas(c));
    }
  }
}

function empujar(a, b, p, x, y) {
  a.vx -= a.im * x;
  a.vy -= a.im * y;
  a.vg -= a.ii * (p.rax * y - p.ray * x);
  b.vx += b.im * x;
  b.vy += b.im * y;
  b.vg += b.ii * (p.rbx * y - p.rby * x);
}
