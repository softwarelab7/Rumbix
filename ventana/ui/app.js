'use strict';
const pedir = window.DEMO ?? window.__TAURI__.core.invoke;
const $ = s => document.querySelector(s);
const orden = (que, a = {}) => pedir('orden', { que, a }).then(tic, e => console.error(que, e));
const calma = matchMedia('(prefers-reduced-motion: reduce)');
const TINTA = '#1c1436', COLOR = [[255, 184, 41], [25, 184, 166]];
const SALE = 'cubic-bezier(.23,1,.32,1)', MUEVE = 'cubic-bezier(.77,0,.175,1)';
const I = {
  play: '<path d="M7 4.5v15l12-7.5z" fill="currentColor"/>', pausa: '<path d="M8 5v14M16 5v14" stroke-width="4"/>',
  fuego: '<path d="M12 3c1 4 6 6 6 11a6 6 0 0 1-12 0c0-2 1-3.500 2-4.500.500 1.500 1.500 2 2 2C10 8 10.500 5.500 12 3z"/>',
  nieve: '<path d="M12 3v18M4.200 7.500l15.600 9M19.800 7.500l-15.600 9M9.500 4.500 12 7l2.500-2.500M9.500 19.500 12 17l2.500 2.500"/>',
  sube: '<path d="m6 14 6-6 6 6"/>', baja: '<path d="m6 10 6 6 6-6"/>', quita: '<path d="M7 7l10 10M17 7 7 17"/>',
  listo: '<path d="m5 12.5 4.500 4.500L19 7.500" stroke-width="3"/>',
  mira: '<circle cx="12" cy="12" r="6"/><path d="M12 2v4M12 18v4M2 12h4M18 12h4"/>',
  lado: '<path d="m14 6-6 6 6 6"/>',
  mas: '<path d="M12 5.500v.01M12 12v.01M12 18.500v.01" stroke-width="3.500"/>',
};
const icono = n => `<svg viewBox="0 0 24 24" aria-hidden="true">${I[n]}</svg>`;
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const reloj = s => `${Math.floor(Math.max(0, s) / 60)}:${String(Math.floor(Math.max(0, s) % 60)).padStart(2, '0')}`;
const llano = s => s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
// El color del tono dice una sola cosa: pega (turquesa) o no con la que está sonando.
const pega = c => { const a = E && porRuta.get(E.sonando); if (!a || a === c) return false; const d = Math.min((a.num - c.num + 12) % 12, (c.num - a.num + 12) % 12); return !d || d === 1 && a.menor === c.menor; };
const tono = c => { const p = pega(c); return `<span class="tono${p ? ' pega' : ''}" title="${esc(c.tono)}${p ? ': su tono pega con la que suena' : ''}">${esc(c.camelot)}</span>`; };
// Escribe solo si cambió: evita trabajo y no corta animaciones ni el foco.
const pon = (el, html) => { if (el._h !== html) { el._h = html; el.innerHTML = html; return true; } };

let seguroLoca = {}, E = null, rev = -1, canciones = [], porRuta = new Map(), locaAntes = null, origen = null;
const D = [0, 1].map(() => ({ ruta: undefined, onda: null, seg: 0, vel: 1 }));

/* ---------- Carátulas: se piden solo las que se ven ---------- */
const caras = new Map(), pidiendoCara = new Set(); let urgentes = [], visibles = [], espera = 0;
const cara = ruta => { const u = caras.get(ruta); return u ? `<img src="${u}" alt="">` : `<b>${esc((porRuta.get(ruta)?.titulo ?? '').trim()[0]?.toUpperCase() ?? '')}</b>`; };
function pedirCaras() { clearTimeout(espera); espera = setTimeout(traerCaras, 90); }
async function traerCaras() {
  while (pidiendoCara.size < 3) {
    const r = [...urgentes, ...visibles].find(x => !caras.has(x) && !pidiendoCara.has(x)); if (!r) return;
    pidiendoCara.add(r);
    pedir('caratula', { ruta: r }).then(b => caras.set(r, b?.byteLength ? URL.createObjectURL(new Blob([b], { type: b.tipo ?? 'image/jpeg' })) : ''), () => caras.set(r, '')).finally(() => {
      pidiendoCara.delete(r);
      // Se guardan las últimas; las demás se vuelven a pedir si hacen falta.
      for (const k of caras.keys()) { if (caras.size <= 500) break; if (urgentes.includes(k) || visibles.includes(k)) continue; if (caras.get(k)) URL.revokeObjectURL(caras.get(k)); caras.delete(k); }
      if (E) pintar(); traerCaras();
    });
  }
}

/* ---------- Pedir el estado ---------- */
let pidiendo = false;
async function tic() {
  if (pidiendo) return;
  pidiendo = true;
  try {
    const antes = performance.now(), n = await pedir('estado');
    n.t = (antes + performance.now()) / 2;
    if (n.rev !== rev) { const b = await pedir('biblioteca'); rev = b.rev; canciones = b.canciones; porRuta = new Map(canciones.map(c => [c.ruta, c])); filtrar(); }
    E = n; pintar();
  } catch (e) { console.error(e); } finally { pidiendo = false; }
}
setInterval(tic, 100);

/* ---------- Tablero ---------- */
const lienzo = $('#lienzo'), g = lienzo.getContext('2d');
let W = 0, H = 0, cruce = 0, anillos = [], miniZona = null;
new ResizeObserver(() => {
  const r = lienzo.getBoundingClientRect(), k = Math.min(devicePixelRatio || 1, 2);
  W = r.width; H = r.height; lienzo.width = W * k; lienzo.height = H * k; g.setTransform(k, 0, 0, k, 0, 0);
}).observe(lienzo);
const mezcla = (a, b, t) => a.map((x, i) => Math.round(x + (b[i] - x) * t));
const rgb = c => `rgb(${c})`;

function mover(d, i, dt) {
  const m = E.decks[i];
  if (m.ruta !== d.ruta) return;
  const meta = m.seg + (m.sonando && !E.pausado ? (performance.now() - E.t) / 1000 * m.vel : 0);
  d.seg += m.sonando && !E.pausado ? dt * m.vel : 0;
  const e = meta - d.seg;
  // Se corrige de a poquitos para que la onda no tiemble; un salto de verdad se aplica de una.
  d.seg = Math.abs(e) > .35 ? meta : d.seg + e * Math.min(1, dt * 5);
}

function cuadro(ahora) {
  requestAnimationFrame(cuadro);
  const dt = Math.min(.1, (ahora - (cuadro.t ?? ahora)) / 1000); cuadro.t = ahora; medir(dt);
  if (!E || !W) return;
  const quieto = !E.decks.some(d => d.ruta);
  cruce += (E.cruce - cruce) * Math.min(1, dt * (E.mezclando ? 9 : 5));
  D.forEach((d, i) => mover(d, i, dt));
  // Cada canción tiene toda la altura; al mezclar, la que entra va corriendo a la que sale.
  const flaco = 0, gordo = H, costura = gordo * (1 - cruce), izq = -40, aguja = W * .24;
  const vivo = [1 - cruce, cruce];

  const gl3 = ESCENA.modo, oscura = !!gl3; document.body.classList.toggle('oscura', !!oscura);
  g.clearRect(0, 0, W, H);
  anillos = anillos.filter(a => ahora - a.t < 700); miniZona = null;
  if (gl3) return ondas(ahora, W * .24, vivo, quieto, dt);
  // Sin gráfica: barras sencillas, una canción a la vez.
  const fondo = COLOR.map((c, i) => rgb(mezcla(mezcla(c, [28, 20, 54], .34), c, quieto ? 1 : vivo[i])));
  g.fillStyle = fondo[0]; g.fillRect(0, 0, W, H);
  // La costura es pintura fresca: solo se mueve mientras los colores se están mezclando.
  const ola = calma.matches ? 0 : Math.sin(Math.PI * cruce) * 13;
  const borde = x => costura + ola * (Math.sin(x * .011 + ahora * .0016) * .65 + Math.sin(x * .027 - ahora * .0023) * .35);
  g.beginPath(); g.moveTo(0, H); g.lineTo(0, borde(0));
  if (ola > .3) for (let x = 0; x <= W + 12; x += 12) g.lineTo(x, borde(x)); else g.lineTo(W, costura);
  g.lineTo(W, H); g.fillStyle = fondo[1]; g.fill();

  D.forEach((d, i) => {
    const y0 = i ? costura : 0, alto = i ? H - costura : costura, grande = (alto - flaco) / (gordo - flaco || 1);
    const o = d.onda;
    if (!o || o.ruta !== d.ruta || alto < 24) return;
    g.save(); g.beginPath(); g.rect(izq, y0, W - izq, alto); g.clip();
    const conMini = Math.max(0, (grande - .5) * 2), base = alto - 30 * conMini, cy = y0 + base / 2, amp = Math.max(1, base / 2 - 9), pps = W < 700 ? 74 : 104;
    // Frases: dónde empieza cada bloque.
    const trazo = TINTA; g.fillStyle = trazo; const x = t => aguja + (t - d.seg) / d.vel * pps;
    for (const [t, f] of o.frases) { const px = x(t); if (px > izq - 4 && px < W + 4) { g.globalAlpha = .14 + .3 * f; g.fillRect(px - 1, y0, 2, base); } }
    const paso = Math.max(1, Math.round(o.hz / 33)), dx = paso / o.hz / d.vel * pps, k0 = Math.floor((d.seg - (aguja - izq) / pps * d.vel) * o.hz / paso) - 1, n = Math.ceil((W - izq) / dx) + 3;
    for (const [datos, alfa, ancho] of [[o.voces, .42, .66], [o.bajos, 1, .66]]) for (const pasado of [1, 0]) {
      g.beginPath(); g.globalAlpha = alfa * (pasado ? .5 : 1);
      for (let k = k0; k < k0 + n; k++) {
        const j = k * paso; if (j < 0 || j >= datos.length) continue;
        const px = x(j / o.hz); if ((px < aguja) !== !!pasado) continue;
        const h = Math.max(1, Math.max(datos[j], datos[j + (paso >> 1)] || 0) / 255 * amp);
        g.rect(px, cy - h, dx * ancho, h * 2);
      }
      g.fill();
    }
    g.globalAlpha = 1;
    // Aguja, con un latido en cada golpe.
    const G = o.golpes; let lo = 0, hi = G.length; while (lo < hi) { const q = (lo + hi) >> 1; G[q] <= d.seg ? lo = q + 1 : hi = q; }
    const fase = lo && lo < G.length ? (d.seg - G[lo - 1]) / (G[lo] - G[lo - 1]) : 1, late = E.decks[i].sonando && !E.pausado ? Math.pow(1 - fase, 3) : 0;
    g.fillStyle = '#fff1db'; g.fillRect(aguja - 1.5, y0, 3, base);
    g.beginPath(); g.arc(aguja, y0 + 9, 5 + (calma.matches ? 0 : 5 * late), 0, 7); g.fill();
    if (E.cita && i === E.activo) {
      const px = x(E.cita.en), nx = porRuta.get(E.siguiente);
      if (px < W + 200) {
        g.fillStyle = rgb(COLOR[1 - i]); g.fillRect(px - 2, y0, 4, base);
        const t = `Entra ${nx ? nx.titulo : ''}`; g.font = `700 14px ${getComputedStyle(document.body).fontFamily}`;
        const w = Math.min(g.measureText(t).width + 20, 260); g.beginPath(); g.roundRect(px - 2, y0 + 8, w, 26, [0, 7, 7, 0]); g.fill();
        g.fillStyle = TINTA; g.fillText(t, px + 8, y0 + 26, 240);
      }
    }
    if (conMini > .02) {
      const my = y0 + alto - 17, mw = W - izq - 40, av = d.seg / o.duracion; g.fillStyle = trazo;
      for (const pasado of [1, 0]) {
        g.globalAlpha = conMini * (pasado ? .95 : .34); g.beginPath();
        for (let k = 0; k < mw / 3; k++) { const q = k * 3 / mw; if ((q < av) !== !!pasado) continue; const h = Math.max(1, o.mini[Math.floor(q * o.mini.length)] / 255 * 11); g.rect(izq + 40 + k * 3, my - h, 2, h * 2); }
        g.fill();
      }
      g.globalAlpha = 1; if (conMini > .9) miniZona = { deck: i, x: izq + 40, w: mw, y: y0 + alto - 32, dur: o.duracion };
    }
    g.restore();
  });
  // Prendió / Enfrió: una onda que sale de la aguja.
  for (const a of anillos) {
    const p = (ahora - a.t) / 700, e = 1 - Math.pow(1 - p, 4), cy = cruce > .5 ? costura + (H - costura) / 2 : costura / 2;
    g.globalAlpha = (1 - p) * .8; g.strokeStyle = a.color; g.lineWidth = 26 * (1 - p) + 2; g.beginPath(); g.arc(aguja, cy, 20 + e * W * .5, 0, 7); g.stroke(); g.globalAlpha = 1;
  }
}
/* ---------- La onda: la que suena y, siempre a la vista, la que viene en camino ---------- */
/** Sin música, la cinta descansa. */
const REPOSO = { ruta: null, hz: 200, bajos: new Uint8Array(4), voces: new Uint8Array(4), brillos: new Uint8Array(4) };
const LEJOS = 1e5, puestas = [{}, {}];
/** Segundos que faltan para que entre la otra. */
function faltaPara() {
  const c = porRuta.get(E.sonando), m = E.decks[E.activo];
  return E.cita ? E.cita.falta : c ? Math.max(0, (c.duracion - m.seg) / (m.vel || 1) - E.ajustes.mezcla) : LEJOS;
}
/** La onda de la que sigue se pide apenas se sabe cuál es, sin esperar a que se cargue para mezclar. */
let proxima = { ruta: null, onda: null };
function pedirProxima() {
  const r = E.siguiente; if (!r || E.mezclando) return;
  if (proxima.ruta !== r) { proxima = { ruta: r, onda: null, t: performance.now() }; return; }
  // Un momento de espera, por si la persona está cambiando de canción.
  if (proxima.pedida || performance.now() - proxima.t < 700) return;
  const p = proxima; p.pedida = true; pedir('onda_de', { ruta: r }).then(o => { if (o) p.onda = abrirOnda(o); }, () => {});
}
const abrirOnda = o => { for (const k of ['bajos', 'voces', 'brillos']) if (typeof o[k] === 'string') o[k] = Uint8Array.from(atob(o[k]), c => c.charCodeAt(0)); return o; };

function ondas(ahora, aguja, vivo, reposo, dt) {
  // Todo se encoge junto: con menos alto, la cinta es más baja y también más corta, y cabe más canción.
  const k = Math.max(.42, Math.min(1.25, H / 276)), pps = 92 * Math.pow(k, .8), B = Math.round(Math.max(26, 58 * k)), A = H - B, act = E.activo, otra = 1 - act;
  const px = Math.min(aguja + faltaPara() * pps, W * .6), an = anillos.at(-1), color = [E.loca != null ? '#ff3f7f' : rgb(COLOR[0]), rgb(COLOR[1])];
  const decks = D.map((d, i) => {
    const m = E.decks[i], espera = i === otra && !E.mezclando, ruta = espera ? E.siguiente : d.ruta, sale = i === otra && E.mezclando;
    const o = d.onda && d.onda.ruta === ruta ? d.onda : espera && proxima.ruta === ruta ? proxima.onda : null, s = puestas[i];
    if (s.ruta !== ruta) { s.ruta = ruta; s.w = 0; }
    s.w += ((!o ? 0 : espera ? .92 : E.mezclando ? Math.sqrt(vivo[i]) : 1) - s.w) * Math.min(1, dt * 6); s.onda = o;
    const entra = espera ? E.cita?.cue ?? 0 : 0, seg = espera ? entra - (px - aguja) / pps : d.seg, vel = espera ? 1 : d.vel || 1, G = o?.golpes ?? [];
    const ini = espera ? px : -LEJOS, M = [ini - 6, ini + 40, LEJOS, LEJOS + 1];
    // La que sale se apaga justo donde termina la mezcla.
    if (sale) { const f = aguja + vivo[i] * E.ajustes.mezcla * pps; M[2] = f - 60; M[3] = f + 90; }
    let golpe = 0, bps = 2;
    if (G.length > 1) { let lo = 0, hi = G.length; while (lo < hi) { const q = (lo + hi) >> 1; G[q] <= seg ? lo = q + 1 : hi = q; } const n = Math.max(1, Math.min(G.length - 1, lo)); bps = 1 / (G[n] - G[n - 1]); golpe = n - 1 + (seg - G[n - 1]) * bps; }
    const f = golpe - Math.floor(golpe), quieto = espera || !m.sonando || E.pausado || calma.matches || !G.length;
    if (reposo) return { onda: i ? null : REPOSO, seg: 0, vel: 1, pps, presente: 1 - i, late: 0, golpe: 0, golpesPx: .012, carril: [B, A], mascara: [-9, -8, LEJOS, LEJOS + 1] };
    return { onda: o, seg, vel, pps, presente: s.w, late: quieto ? 0 : Math.exp(-f * 4.5) * Math.min(1, f * 14), golpe, golpesPx: bps * vel / pps, carril: [i ? B : B + A * .2, A * .8], mascara: M };
  });
  ESCENA.pintar({ W, H, aguja, baja: B, t: calma.matches ? 0 : ahora / 1000, fondo: E.loca != null ? '#1d0410' : TINTA, anillo: an && { color: an.color, p: Math.min(1, (ahora - an.t) / 700) }, decks });

  // Encima: la aguja, por dónde entra la otra, y las dos canciones enteras.
  const d = D[act], o = d.onda, crema = '#fff1db'; if (reposo || !o || o.ruta !== d.ruta) return;
  const G = o.golpes; let lo = 0, hi = G.length; while (lo < hi) { const q = (lo + hi) >> 1; G[q] <= d.seg ? lo = q + 1 : hi = q; }
  const fase = lo && lo < G.length ? (d.seg - G[lo - 1]) / (G[lo] - G[lo - 1]) : 1, late = !E.decks[act].sonando || E.pausado || calma.matches ? 0 : Math.pow(1 - fase, 3);
  g.fillStyle = crema; g.fillRect(aguja - 1, 0, 2, A); g.beginPath(); g.arc(aguja, 9, 5 + 5 * late, 0, 7); g.fill();
  const n = !E.mezclando ? puestas[otra].onda : null;
  if (n) { g.globalAlpha = .75; g.fillStyle = color[otra]; g.fillRect(px - 1, 0, 2, A); g.globalAlpha = 1; }
  const x0 = 14, ancho = W - 28, cruza = E.ajustes.mezcla, total = o.duracion + (n ? Math.max(0, n.duracion - cruza) : 0), my = H - B / 2 + 2, amp = B / 2 - 6;
  const entera = (q, t0, c, alfa) => {
    const w = q.duracion / total * ancho, x = x0 + t0 / total * ancho; g.fillStyle = c;
    for (let j = 0; j < w / 4; j++) { const r = j * 4 / w, h = Math.max(1.5, q.mini[Math.min(q.mini.length - 1, Math.floor(r * q.mini.length))] / 255 * amp); g.globalAlpha = alfa(r); g.fillRect(x + j * 4, my - h, 2.5, h * 2); }
  };
  entera(o, 0, color[act], r => r < d.seg / o.duracion ? .35 : 1); if (n) entera(n, Math.max(0, o.duracion - cruza), color[otra], () => .9);
  g.globalAlpha = 1; g.fillStyle = crema; g.fillRect(x0 + d.seg / total * ancho - 1.5, my - amp - 4, 3, amp * 2 + 8);
  miniZona = { deck: act, x: x0, w: o.duracion / total * ancho, y: H - B, alto: B, dur: o.duracion };
}
requestAnimationFrame(cuadro);
lienzo.onclick = e => { const r = lienzo.getBoundingClientRect(), x = e.clientX - r.left, z = miniZona; if (z && e.clientY - r.top > z.y && e.clientY - r.top < z.y + (z.alto ?? 34) && x >= z.x) orden('saltar', { deck: z.deck, seg: Math.min(1, (x - z.x) / z.w) * z.dur }); };

/* ---------- Pintar lo demás ---------- */
const seOye = () => E.decks[E.cruce > .5 ? 1 : 0].ruta;
function pintar() {
  const a = E.ajustes, vacia = !canciones.length, arrancada = !!E.sonando;
  E.decks.forEach((m, i) => {
    const d = D[i]; d.vel = m.vel;
    if (m.ruta === d.ruta) return;
    d.ruta = m.ruta; d.seg = m.seg; d.onda = null;
    if (m.ruta && proxima.ruta === m.ruta && proxima.onda) d.onda = proxima.onda;
    else if (m.ruta) pedir('onda', { deck: i }).then(o => { if (o?.ruta === d.ruta) d.onda = abrirOnda(o); });
  });
  const m = E.decks[E.activo], c = porRuta.get(E.sonando), cam = (m.vel - 1) * 100, nombre = $('#titulo');
  // Cada canción conserva su color de cuando «sigue» a cuando «suena».
  document.body.dataset.activo = E.activo;
  if (nombre.textContent !== (c?.titulo ?? '')) { nombre.textContent = c?.titulo ?? ''; nombre.classList.toggle('largo', nombre.textContent.length > 26); nombre.classList.remove('entra'); void nombre.offsetWidth; nombre.classList.add('entra'); }
  pon($('#datos'), c ? `<span class="quien">${esc([c.artista, c.genero].filter(Boolean).join(' · ')) || '&nbsp;'}</span><br><b>${(c.bpm * m.vel).toFixed(0)}</b> BPM${Math.abs(cam) > .05 ? ` (${cam > 0 ? '+' : ''}${cam.toFixed(1)} %)` : ''} · ${esc(c.camelot)} · <b>−${reloj(c.duracion - m.seg)}</b>` : '');
  pon($('#caraAhora'), c ? cara(c.ruta) : '');
  pon($('#irSuena'), icono('mira') + 'La que suena'); $('#irSuena').disabled = !arrancada;
  const v = $('#vacio'); v.style.opacity = E.decks.some(d => d.ruta) || E.retomar ? 0 : 1; ofrecer();
  v.textContent = vacia ? (E.progreso[1] ? 'Escuchando tu música…' : 'Arrastra aquí tu carpeta de música') : 'Todo listo. Dale Empezar.';

  const play = $('#play'); play.disabled = vacia;
  pon(play, E.cerrada ? icono('play') + 'Una más' : !arrancada ? icono('play') + 'Empezar' : E.pausado ? icono('play') + 'Seguir' : icono('pausa') + 'Pausar');
  const mz = $('#mezclar'), ped = E.mezclarYa && E.cita?.pedida;
  mz.disabled = !arrancada || E.mezclando || E.pausado || (E.mezclarYa && !ped) || E.ultimaPuesta === E.sonando && !E.siguiente;
  mz.classList.toggle('espera', !!ped);
  mz.title = 'Espera el comienzo de la próxima frase. Toca otra vez para que entre de inmediato.';
  if (ped) { mz.total = Math.max(mz.total || 0, E.cita.falta); mz.firstChild.style.transform = `scaleX(${1 - E.cita.falta / (mz.total || 1)})`; } else mz.total = 0;
  mz.lastChild.textContent = E.mezclando ? 'Mezclando…' : ped ? `Entra en ${Math.ceil(E.cita.falta)} s` : 'Mezclar ya';
  const mio = E.voto && E.voto[0] === seOye() ? E.voto[1] : null;
  for (const [id, si, n, t] of [['#prendio', true, 'fuego', 'Prendió'], ['#enfrio', false, 'nieve', 'Enfrió']]) { const b = $(id); b.disabled = !arrancada; pon(b, icono(n) + t); b.classList.toggle('si', mio === si); b.setAttribute('aria-pressed', mio === si); }

  for (const id of ['volumen', 'mezcla']) { const s = $('#' + id); if (document.activeElement !== s || !s.moviendo) s.value = a[id]; s.style.setProperty('--p', (s.value - s.min) / (s.max - s.min) * 100 + '%'); }
  $('#mezclaTxt').textContent = `${$('#mezcla').value} s`;
  $('#automatico').checked = a.automatico; $('#programada').checked = a.programada;
  const iR = ['Comida', 'Calmar', 'Mantener', 'Subir'].indexOf(a.rumbo); $('#rumbo i').style.transform = `translateX(${iR * 100}%)`;
  document.querySelectorAll('#rumbo button').forEach((b, i) => { b.classList.toggle('si', i === iR); b.setAttribute('aria-pressed', i === iR); });

  const av = $('#aviso'), [he, to] = E.progreso;
  av.textContent = E.sinParlantes ? 'Se perdió el sonido. Estoy buscando los parlantes…' : to ? `Analizando ${Math.min(he + 1, to)} de ${to}` : E.avisos.length ? E.avisos.at(-1) + (E.avisos.length > 1 ? `  (+${E.avisos.length - 1})` : '') : '';
  av.title = to ? '' : E.avisos.join('\n');
  const f = E.proximaLoca;
  $('#cuenta').textContent = E.cerrada ? 'Se acabó la fiesta' : E.ultimaPuesta && E.ultimaPuesta === E.sonando ? 'Esta es la última' : E.loca == null && E.cierre != null && E.cierre < 2400 ? `Se acaba en ${enPalabras(Math.max(0, E.cierre))}` : E.loca != null ? `Hora loca: quedan ${Math.ceil(E.loca / 60)} min` : f != null ? `Hora loca en ${f >= 3600 ? `${Math.floor(f / 3600)} h ${Math.floor(f % 3600 / 60)} min` : reloj(f)}` : '';
  $('#reloj').textContent = new Date().toLocaleTimeString('es-CO', { hour: 'numeric', minute: '2-digit' });

  urgentes = [E.sonando, ...E.viene, ...E.sugerencias.map(s => s.ruta), ...E.antes].filter(r => porRuta.has(r)); noche();
  document.body.style.setProperty('--arriba', $('main').offsetTop + 'px');
  sigue(); pedirProxima(); sugerencias(); loca(a); filas(); extras(); if (urgentes.some(r => !caras.has(r))) pedirCaras();
}

/** La tarjeta de la que sigue. */
const tarjeta = $('#sigue');
function sigue() {
  const c = porRuta.get(E.siguiente), [r, k, t, p] = tarjeta.children; document.body.classList.toggle('quieta', !E.sonando && !E.decks.some(d => d.ruta)); tarjeta.classList.toggle('nadie', !c);
  r.textContent = !c ? (E.ultimaPuesta && E.ultimaPuesta === E.sonando ? 'Después de esta se acaba' : 'Escogiendo la que sigue') : E.mezclando ? 'Después' : !E.ajustes.automatico && !E.cita ? 'Sigue, cuando mezcles' : rotulo?.e ?? 'Sigue';
  pon(k, c ? cara(c.ruta) : ''); if (t.textContent !== (c?.titulo ?? '')) t.textContent = c?.titulo ?? ''; p.textContent = c ? [rotulo?.mia && 'La pusiste tú', c.artista, c.genero].filter(Boolean).join(' · ') : '';
}
tarjeta.onclick = e => { if (e.target.closest('label') || !E?.siguiente || arrastra?.va) return; const k = tarjeta.getBoundingClientRect(); abrirMenu(E.siguiente, k.left + 12, k.top + 44, tarjeta); };

function sugerencias() {
  const v = E.sugerencias.filter(s => s.ruta !== E.siguiente).slice(0, 3).map(s => [s, porRuta.get(s.ruta)]).filter(x => x[1]);
  pon($('#sugerencias'), v.map(([s, c]) => `<button class="sug" data-r="${esc(s.ruta)}" title="${esc(s.motivo)}. Clic para que sea la siguiente"><span class="car">${cara(s.ruta)}</span><span class="dos"><strong>${esc(c.titulo)}</strong><small>${esc(c.genero || c.artista || `${Math.round(c.bpm)} BPM`)}</small></span><span class="pts" title="Qué tan bien combina, de 0 a 100">${Math.round(s.puntos)}%</span></button>`).join(''));
  $('#pegan').classList.toggle('sola', !v.length);
}

/* ---------- La noche: cada canción es un bloque; más alto, más movida ---------- */
const linea = $('#linea'); let arrastra = null;
const hora = ms => new Date(ms).toLocaleTimeString('es-CO', { hour: 'numeric', minute: '2-digit' }).replace(/\s?[ap]\.?\s?m\.?/i, '');
let rotulo = null;
function noche() {
  rotulo = null;
  if (arrastra?.va) return;
  const on = E.loca != null, act = porRuta.get(E.sonando), m = E.decks[E.activo], corte = on ? E.ajustes.corte || Infinity : Infinity;
  const cita = E.cita?.falta, resta = act ? Math.max(0, cita ?? (act.duracion - m.seg) / (m.vel || 1) - E.ajustes.mezcla) : 0;
  let t = Date.now() + resta * 1000; const tope = !on && E.proximaLoca != null ? Date.now() + E.proximaLoca * 1000 : Infinity, manual = new Set(E.fila), v = [];
  E.viene.forEach((r, i) => {
    const c = porRuta.get(r); if (!c || t > tope || i > (on ? 5 : 4)) return;
    const mia = manual.has(r) || !i && E.manual;
    v.push({ r, t, k: i ? 'viene' : 'sigue', mia, w: i ? 1.15 : 1.7, e: i ? hora(t) : cita != null ? `Entra en ${reloj(cita)}` : `Sigue en ${reloj(resta)}`, tip: mia ? 'La pusiste tú' : 'La escogió Rumbix' });
    t += Math.min(corte, c.duracion - E.ajustes.mezcla) * 1000;
  });
  // La despedida: la última de la fila, cuando con ella ya se llega a la hora.
  const u = v.at(-1); if (!on && u && /sigue|viene/.test(u.k) && (u.r === E.ultimaPuesta || E.cierre != null && u.r === E.viene.at(-1) && Date.now() + E.cierre * 1000 - u.t < 1700 * porRuta.get(u.r).duracion)) { u.e = u.k === 'viene' ? `Última · ${u.e}` : 'La última'; u.tip = 'Con esta se acaba la fiesta'; }
  if (v[0]?.k === 'sigue') rotulo = v.shift();
  const antes = new Map([...linea.children].map(b => [b.dataset.r, b.offsetLeft]));
  const nueva = pon(linea, v.map(x => { const c = porRuta.get(x.r); if (!c) return ''; return `<button class="bloque ${x.k}${x.mia ? ' mia' : ''}" data-r="${esc(x.r)}" style="--w:${x.w};--h:${Math.round(56 + Math.max(0, Math.min(10, c.energia) - 2) * 5.5)}%" title="${esc([c.titulo, c.artista, `${Math.round(c.bpm)} BPM`, x.tip].filter(Boolean).join(' · '))}"><span class="e"></span><span class="car">${cara(x.r)}</span><strong>${esc(c.titulo)}</strong></button>`; }).join(''));
  [...linea.querySelectorAll('.e')].forEach((e, i) => { const n = v.filter(x => porRuta.has(x.r))[i]?.e ?? ''; if (e.textContent !== n) e.textContent = n; });
  if (nueva && antes.size && !calma.matches) for (const b of linea.children) {
    const x = antes.get(b.dataset.r);
    if (x == null) b.animate([{ opacity: 0, transform: 'translateY(14px)' }, { opacity: 1, transform: 'none' }], { duration: 260, easing: SALE });
    else if (Math.abs(x - b.offsetLeft) > 2) b.animate([{ transform: `translateX(${x - b.offsetLeft}px)` }, { transform: 'none' }], { duration: 420, easing: SALE });
  }
  const q = $('#verLista'), mas = (E.quedanLoca ?? 0) - 6; q.hidden = !on; if (on) q.textContent = mas > 0 ? `Y ${mas} más` : 'Cambiar la lista';
}
linea.onclick = e => { const b = e.target.closest('.bloque'); if (b && !arrastra?.va && !b.classList.contains('suena')) { const k = b.getBoundingClientRect(); abrirMenu(b.dataset.r, k.left + 12, k.top + 44, b); } };
linea.oncontextmenu = e => { e.preventDefault(); const b = e.target.closest('.bloque'); if (b) abrirMenu(b.dataset.r, e.clientX, e.clientY, b); };

/* Arrastrar una canción de la lista, o un bloque, al puesto que uno quiera. */
addEventListener('pointerdown', e => {
  const b = e.target.closest?.('.bloque.sigue,.bloque.viene,.can:not(.suena),.sug'); if (!b || e.button || e.pointerType === 'touch' || eligiendo || e.target.closest('.acc') || !E?.sonando) return;
  arrastra = { r: b.dataset.r, x: e.clientX, y: e.clientY, va: false };
});
addEventListener('pointermove', e => {
  const a = arrastra; if (!a) return;
  if (!a.va) {
    if (Math.hypot(e.clientX - a.x, e.clientY - a.y) < 8) return;
    const c = porRuta.get(a.r); if (!c) return void (arrastra = null);
    a.va = true; a.el = document.createElement('div'); a.el.className = 'vuela'; a.el.innerHTML = `<span class="car">${cara(a.r)}</span>${esc(c.titulo)}`; document.body.append(a.el); document.body.classList.add('arrastrando');
    linea.querySelector(`[data-r="${CSS.escape(a.r)}"]:not(.paso)`)?.classList.add('sale');
  }
  a.el.style.transform = `translate(${e.clientX + 12}px,${e.clientY + 8}px)`;
  const z = $('#noche').getBoundingClientRect(), dentro = e.clientY < z.bottom + 12 && e.clientY > z.top - 12;
  const v = [...linea.querySelectorAll('.sigue,.viene')].filter(b => b.dataset.r !== a.r); a.en = -1;
  if (dentro) { a.en = v.findIndex(b => { const k = b.getBoundingClientRect(); return e.clientX < k.left + k.width / 2; }); if (a.en < 0) a.en = v.length; }
  v.forEach((b, i) => { b.classList.toggle('abre', i === a.en); b.classList.toggle('cierra', a.en === v.length && i === v.length - 1); });
});
function soltar(si) {
  const a = arrastra; if (!a?.va) { arrastra = null; return; }
  a.el.remove(); document.body.classList.remove('arrastrando'); linea._h = null;
  // Un instante más tarde, para que soltar no cuente también como un clic.
  setTimeout(() => { arrastra = null; pintar(); }, 0);
  if (!si || a.en < 0) return;
  const v = E.viene.filter(r => r !== a.r); orden('fila', { rutas: [...v.slice(0, a.en), a.r, ...v.slice(a.en).filter(r => E.fila.includes(r) || r === E.siguiente && E.manual)] });
}
addEventListener('dragstart', e => e.preventDefault());
addEventListener('pointerup', () => soltar(true)); addEventListener('pointercancel', () => soltar(false));

/** La canción elegida viaja hasta el bloque de la que sigue. */
function volar(ruta, desde) {
  const c = porRuta.get(ruta), z = tarjeta; if (!c || !z || calma.matches || !E.sonando) return;
  const r = desde.getBoundingClientRect(), k = z.getBoundingClientRect(), s = document.createElement('div');
  s.className = 'vuela'; s.innerHTML = `<span class="car">${cara(ruta)}</span>${esc(c.titulo)}`; document.body.append(s);
  s.animate([{ transform: `translate(${r.left}px,${r.top}px)`, opacity: 1 }, { opacity: 1, offset: .75 }, { transform: `translate(${k.left + 8}px,${k.top + 30}px) scale(.9)`, opacity: 0 }], { duration: 420, easing: MUEVE }).onfinish = () => s.remove();
}

function enPalabras(s) { const m = Math.max(1, Math.round(s / 60)); return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h${m % 60 ? ` ${m % 60} min` : ''}`; }
const HORAS = Array.from({ length: 12 }, (_, i) => [(i + 1) % 12, i + 1]), MINUTOS = Array.from({ length: 12 }, (_, i) => [i * 5, String(i * 5).padStart(2, '0')]);
const DURA = [[0, 'lo que dure la lista'], ...[15, 30, 45, 60, 90, 120, 180, 240].map(x => [x, enPalabras(x * 60)])], CORTE = [[0, 'completa'], ...[45, 60, 90, 120, 180].map(x => [x, x < 120 ? `${x} s` : `${x / 60} min`])];
const elige = (el, v, texto) => { el.value = v; pon(el, `${esc(texto)}${el.id === 'ap' ? '' : icono('baja')}`); };

/** Cuánto alcanza a sonar la lista. El motor hace la misma cuenta en `dura_lista`. */
function duraLista(a) { return a.lista.reduce((s, r) => { const c = porRuta.get(r); return c ? s + Math.max(10, Math.min(c.duracion - 4, a.corte || Infinity)) : s; }, 0); }

/* ---------- La hora loca en vivo: efectos, voces y lo que viene ---------- */
const FX = [['subida', 'Subida', 'Sube la tensión y revienta'], ['repetir', 'Repetir', 'Repite el golpe cada vez más rápido'], ['eco', 'Eco', 'La música se va en eco y vuelve'], ['freno', 'Freno', 'Frena el disco y lo suelta'], ['bajos', 'Sin bajos', 'Quita los bajos hasta que lo vuelvas a tocar'],
  ['corneta', 'Corneta', ''], ['sirena', 'Sirena', ''], ['bombazo', 'Bombazo', ''], ['redoble', 'Redoble', ''], ['laser', 'Láser', ''], ['aplausos', 'Aplausos', '']];
$('#padFx').innerHTML = FX.map(([k, n, t], i) => `<button data-fx="${k}" class="${i < 5 ? 'fx' : 'son'}" title="${t || n}${i < 10 ? ` (tecla ${(i + 1) % 10})` : ''}"><i></i><span>${n}</span>${i < 10 ? `<kbd>${(i + 1) % 10}</kbd>` : ''}</button>`).join('');
function lanzar(k) {
  if (!E?.sonando || E.pausado) return;
  orden('efecto', { nombre: k });
  const b = $(`[data-fx="${k}"]`); if (b && !calma.matches) b.animate([{ transform: 'scale(.93)' }, { transform: 'none' }], { duration: 260, easing: SALE });
}
$('#padFx').onpointerdown = e => { const b = e.target.closest('[data-fx]'); if (b && e.button === 0) lanzar(b.dataset.fx); };
$('#padFx').onclick = e => { if (!e.detail) { const b = e.target.closest('[data-fx]'); if (b) lanzar(b.dataset.fx); } };
$('#padVoz').onclick = e => { const b = e.target.closest('button'); if (!b) return; if (b.dataset.voz) orden('voz', { cual: +b.dataset.voz }); else pedir('agregar_voz').then(tic, console.error); };
$('#padVoz').oncontextmenu = e => { e.preventDefault(); const b = e.target.closest('[data-voz]'); if (b) llenarMenu([['Quitar este sonido', 'voz_quitar', { cual: +b.dataset.voz }]], e.clientX, e.clientY); };
$('#anima').onchange = e => orden('ajuste', { clave: 'anima', valor: e.target.checked });
function vivo(a) {
  const on = E.loca != null; $('#pads').hidden = $('#cartel').hidden = !on; if (!on) return;
  $('#quedaLoca').textContent = reloj(E.loca); $('#anima').checked = a.anima;
  document.querySelectorAll('[data-fx]').forEach(b => {
    const k = b.dataset.fx, si = k === 'bajos' ? E.sinBajos : E.fx?.[0] === k;
    b.classList.toggle('si', !!si); if (k === 'bajos') b.setAttribute('aria-pressed', !!si); b.disabled = !E.sonando || E.pausado;
    b.style.setProperty('--va', si && k !== 'bajos' ? E.fx[1] : si ? 1 : 0);
  });
  pon($('#padVoz'), (E.voces ?? []).map((n, i) => `<button class="voz" data-voz="${i}" title="Tu sonido. Clic derecho para quitarlo"><span>${esc(n)}</span></button>`).join('') + ((E.voces?.length ?? 0) < 8 ? '<button class="mas voz" title="Una nota de voz, un saludo, un grito: mp3, m4a o wav"><span>Agregar tu voz</span></button>' : ''));
}

function loca(a) {
  vivo(a);
  elige($('#h'), a.hora % 12, a.hora % 12 || 12); elige($('#m'), a.minuto, String(a.minuto).padStart(2, '0')); elige($('#ap'), a.hora >= 12 ? 12 : 0, a.hora >= 12 ? 'p. m.' : 'a. m.');
  elige($('#dura'), a.dura, a.dura ? enPalabras(a.dura * 60) : 'lo que dure la lista'); elige($('#corte'), a.corte, CORTE.find(x => x[0] === a.corte)?.[1] ?? `${a.corte} s`);
  const alcanza = duraLista(a);
  $('#cuenta2').textContent = !a.lista.length ? '' : `Con ${a.lista.length === 1 ? 'tu canción' : `tus ${a.lista.length} canciones`} alcanza para unos ${enPalabras(alcanza)}.` + (a.dura && alcanza < a.dura * 60 - 90 ? ` Los otros ${enPalabras(a.dura * 60 - alcanza)} Rumbix los llena con lo más movido de tu música.` : a.dura && alcanza > a.dura * 60 + 90 ? ` No van a sonar todas: sobran unos ${enPalabras(alcanza - a.dura * 60)}.` : '');
  const on = E.loca != null; for (const b of [$('#locaYa'), $('#locaYa3')]) { const s = seguroLoca.b === b; b.disabled = !canciones.length; b.classList.toggle('seguro', s); pon(b, s ? (on ? '¿Terminarla? Toca otra vez' : '¿Seguro? Toca otra vez') : on ? 'Terminar' : '¡Arrancar ya!'); }
  const n = a.lista.length, hora = `${a.hora % 12 || 12}:${String(a.minuto).padStart(2, '0')} ${a.hora >= 12 ? 'p. m.' : 'a. m.'}`;
  $('#locaResumen').textContent = [a.programada && hora, n ? `${n} ${n === 1 ? 'canción' : 'canciones'}, unos ${enPalabras(alcanza)}` : 'Sin lista todavía'].filter(Boolean).join(' · ');
  pon($('#locaCurva'), a.lista.map(r => { const c = porRuta.get(r); return `<i style="--e:${c ? c.energia * 10 : 0}%"></i>`; }).join('')); $('#locaCurva').hidden = n < 2;
  $('#locaCarpeta').hidden = !a.carpeta; $('#locaCarpeta span').textContent = `Carpeta: ${a.carpeta ?? ''}`; pon($('#sinCarpeta'), icono('quita')); $('#carpetaLoca').textContent = a.carpeta ? 'Cambiar carpeta' : 'Elegir carpeta';
  $('#elegirLoca').disabled = !canciones.length; $('#ordenar').hidden = a.lista.length < 2; $('#prendidas').hidden = !E.hayPrendidas; $('#locaVacia').hidden = !!a.lista.length;
  document.querySelectorAll('#ordenar,#prendidas').forEach(b => b.style.display = b.hidden ? 'none' : '');
  pon($('#locaLista'), a.lista.map((r, i) => { const c = porRuta.get(r); return `<li data-r="${esc(r)}"><span class="dos"><strong>${c ? esc(c.titulo) : 'Ya no está en la biblioteca'}</strong><small>${c ? esc(c.artista) : ''}</small></span><em>${c ? Math.round(c.bpm) : ''}</em><div><button data-m="-1" aria-label="Subir" ${i ? '' : 'disabled'}>${icono('sube')}</button><button data-m="1" aria-label="Bajar" ${i < a.lista.length - 1 ? '' : 'disabled'}>${icono('baja')}</button><button data-m="0" aria-label="Quitar">${icono('quita')}</button></div></li>`; }).join(''));
  if (locaAntes === null) document.body.classList.toggle('fiesta', on); else if (locaAntes !== on) on ? estallar() : apagar();
  locaAntes = on;
}

/* ---------- El momento: arranca la hora loca ---------- */
async function estallar() {
  const t = $('#telon'), b = t.firstChild, x = origen?.[0] ?? innerWidth / 2, y = origen?.[1] ?? innerHeight / 2; origen = null;
  if (calma.matches) { document.body.classList.add('fiesta'); return; }
  const R = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  t.style.visibility = 'visible';
  b.animate([{ transform: 'scale(.9)', opacity: 0 }, { transform: 'none', opacity: 1 }], { duration: 420, delay: 160, easing: SALE, fill: 'backwards' });
  await t.animate([{ clipPath: `circle(0px at ${x}px ${y}px)` }, { clipPath: `circle(${R}px at ${x}px ${y}px)` }], { duration: 560, easing: MUEVE }).finished;
  document.body.classList.toggle('fiesta', E.loca != null); papelillo();
  await new Promise(s => setTimeout(s, 560));
  await t.animate([{ clipPath: 'inset(0 0 0 0)' }, { clipPath: 'inset(0 0 100% 0)' }], { duration: 460, easing: MUEVE }).finished;
  t.style.visibility = 'hidden';
}
function apagar() { document.body.classList.remove('fiesta'); if (!calma.matches) document.body.animate([{ opacity: .6 }, { opacity: 1 }], { duration: 300, easing: SALE }); }
function papelillo() {
  const c = $('#papel'), q = c.getContext('2d'), w = c.width = innerWidth, h = c.height = innerHeight, col = ['#ffb829', '#19b8a6', '#fff1db', '#ff3f7f', '#1c1436'];
  c.style.display = 'block';
  const P = Array.from({ length: 170 }, (_, i) => { const l = i % 2, a = -Math.PI / 2 + (l ? -1 : 1) * (.12 + Math.random() * .62), v = h * (.9 + Math.random() * .9); return { x: l ? w : 0, y: h, vx: Math.cos(a) * v, vy: Math.sin(a) * v, g: Math.random() * 7, r: 3 + Math.random() * 7, s: 7 + Math.random() * 9, c: col[i % 5] }; });
  let t0 = performance.now(), ini = t0;
  (function paso(t) {
    const dt = Math.min(.05, Math.max(0, t - t0) / 1000); t0 = t; q.clearRect(0, 0, w, h);
    for (const p of P) { p.vx *= 1 - 1.5 * dt; p.vy = (p.vy + h * 1.5 * dt) * (1 - 1.3 * dt); p.x += p.vx * dt; p.y += p.vy * dt; p.g += p.r * dt; q.save(); q.translate(p.x, p.y); q.rotate(p.g * .6); q.scale(1, Math.cos(p.g)); q.fillStyle = p.c; q.fillRect(-p.s / 2, -p.s / 3, p.s, p.s * .66); q.restore(); }
    if (t - ini < 3800) requestAnimationFrame(paso); else c.style.display = 'none';
  })(t0);
}

/* ---------- Biblioteca: solo se crean las filas que se ven ---------- */
const lista = $('#lista'), alto = $('#alto'), FILA = 56;
let brilla = null, vista = [], por = 'bpm', reves = false, eligiendo = false;
try { [por, reves] = JSON.parse(localStorage.orden); } catch { /* primera vez, o sin almacenamiento */ }
function filtrar() {
  const b = llano($('#buscar').value.trim());
  vista = canciones.filter(c => !b || llano(`${c.artista} ${c.titulo} ${c.genero ?? ''}`).includes(b));
  vista.sort((x, y) => por === 'titulo' ? x.titulo.localeCompare(y.titulo, 'es') : por === 'genero' ? !x.genero - !y.genero || (x.genero ?? '').localeCompare(y.genero ?? '', 'es') || x.bpm - y.bpm : por === 'energia' ? y.energia - x.energia : por === 'num' ? x.num - y.num || y.menor - x.menor || x.bpm - y.bpm : x.bpm - y.bpm || x.num - y.num);
  if (reves) vista.reverse();
  document.querySelectorAll('#cab [data-o]').forEach(x => {
    const si = x.dataset.o === por; x.classList.toggle('si', si); x.setAttribute('aria-pressed', si);
    pon(x.querySelector('i'), si ? icono(reves !== (por === 'energia') ? 'baja' : 'sube') : '');
  });
  if (E) filas();
}
function filas() {
  const suelta = getComputedStyle(lista).overflowY === 'visible';
  const top = suelta ? Math.max(0, -lista.getBoundingClientRect().top) : lista.scrollTop, ver = suelta ? innerHeight : lista.clientHeight;
  $('#cuantas').textContent = eligiendo ? E.ajustes.lista.length : canciones.length || '';
  const i0 = Math.max(0, Math.floor(top / FILA) - 3), i1 = Math.min(vista.length, Math.ceil((top + ver) / FILA) + 3), sono = new Set(E.yaSonaron), enL = new Set(E.ajustes.lista);
  alto.style.height = Math.max(vista.length * FILA, 60) + 'px';
  visibles = vista.slice(i0, i1).map(c => c.ruta); if (visibles.some(r => !caras.has(r))) pedirCaras();
  const yas = canciones.filter(c => sono.has(c.ruta) && c.ruta !== E.sonando).length; $('#sonaron').hidden = eligiendo || !yas;
  pon($('#sonaron'), olvidar ? '¿Que puedan volver a sonar?' : `${yas} ya ${yas === 1 ? 'sonó' : 'sonaron'}`);
  pon(alto, vista.slice(i0, i1).map((c, k) => {
    const s = c.ruta === E.sonando, y = sono.has(c.ruta) && !s, l = enL.has(c.ruta);
    const sub = [c.artista, c.genero, c.prende && `prendió ${c.prende}`, c.enfria && `enfrió ${c.enfria}`].filter(Boolean).map(esc).concat(c.falla ? `<b class="mala" title="${esc(c.falla)}">Archivo dañado</b>` : []).concat(y ? '<b class="ya">Ya sonó</b>' : []).concat(l && !eligiendo ? '<b class="marca">hora loca</b>' : []).join(' · ');
    return `<div class="can${s ? ' suena' : ''}${brilla?.ruta === c.ruta && performance.now() < brilla.hasta ? ' brilla' : ''}${y ? ' sono' : ''}" data-r="${esc(c.ruta)}" style="transform:translateY(${(i0 + k) * FILA}px)"><button class="car" data-q="ya" title="Ponerla ya" aria-label="Poner ya: ${esc(c.titulo)}" ${s ? 'disabled' : ''}>${cara(c.ruta)}<i>${icono('play')}</i></button><span class="dos"><strong>${esc(c.titulo)}</strong><small>${sub}</small></span><span class="bpm">${Math.round(c.bpm)}</span>${tono(c)}<span class="ene" title="Energía ${c.energia.toFixed(0)} de 10" style="--e:${c.energia * 10}%"></span><span class="dur tenue">${reloj(c.duracion)}</span><span class="acc">${eligiendo ? `<button class="toca${l ? ' si' : ''}" data-q="loca" aria-pressed="${l}" aria-label="${l ? 'Quitar de' : 'Agregar a'} la hora loca: ${esc(c.titulo)}">${l ? icono('listo') : ''}</button>` : pideYa === c.ruta ? '<button class="seguro" data-q="ya">¿Ponerla ya?</button>' : `<button class="sig" data-q="sig">Siguiente</button><button class="mas" data-q="mas" aria-label="Más opciones">${icono('mas')}</button>`}</span></div>`;
  }).join('') || (canciones.length ? '<p class="nada">Ninguna canción coincide con la búsqueda.</p>' : '<p class="nada">Tu música va a aparecer aquí.</p>'));
}
let olvidar = 0;
$('#sonaron').title = 'Estas no vuelven a salir en Qué sigue. Toca para empezar de nuevo.';
$('#sonaron').onclick = () => {
  clearTimeout(olvidar); if (olvidar) { olvidar = 0; orden('olvidar_sonadas'); return; }
  olvidar = setTimeout(() => { olvidar = 0; filas(); }, 5000); filas();
};
/** Lleva la lista hasta la canción que está sonando. */
function irASuena() {
  if (!E?.sonando) return;
  if (!vista.some(c => c.ruta === E.sonando)) { $('#buscar').value = ''; filtrar(); }
  const i = vista.findIndex(c => c.ruta === E.sonando); if (i < 0) return;
  const suelta = getComputedStyle(lista).overflowY === 'visible', caja = suelta ? document.scrollingElement : lista, ver = suelta ? innerHeight : lista.clientHeight;
  const meta = Math.max(0, i * FILA - (ver - FILA) / 2 + (suelta ? lista.getBoundingClientRect().top + scrollY : 0)), falta = meta - caja.scrollTop;
  // Si está lejísimos, salta cerca y solo desliza el último tramo.
  if (Math.abs(falta) > ver * 3) caja.scrollTop = meta - Math.sign(falta) * ver * 1.5;
  caja.scrollTo({ top: meta, behavior: calma.matches ? 'auto' : 'smooth' });
  brilla = { ruta: E.sonando, hasta: performance.now() + 1600 }; filas();
}
$('#irSuena').onclick = irASuena;
lista.addEventListener('scroll', () => E && filas(), { passive: true }); addEventListener('scroll', () => E && filas(), { passive: true });

/* ---------- Órdenes ---------- */
const menu = $('#menu'), GENEROS = ['Vallenato', 'Salsa', 'Merengue', 'Reguetón', 'Champeta', 'Cumbia', 'Bachata', 'Guaracha', 'Popular', 'Ranchera', 'Electrónica', 'Pop', 'Rock', 'Balada'];
/** Poner una canción ya. Si hay música sonando pide un segundo toque, para que un dedo mal puesto no corte la fiesta. */
let pideYa = null, relojYa = 0;
function ponerYa(ruta) {
  clearTimeout(relojYa);
  if (ruta === E.sonando) return;
  if (E.sonando && !E.pausado && pideYa !== ruta) { pideYa = ruta; relojYa = setTimeout(() => { pideYa = null; filas(); }, 5000); filas(); return; }
  pideYa = null; orden('elegir', { ruta, ya: true }); filas();
}
function abrirMenu(ruta, x, y, bloque) {
  const c = porRuta.get(ruta), ops = [['Poner ya', 'elegir', { ruta, ya: true }], ['Que sea la siguiente', 'elegir', { ruta, ya: false }], ['Poner en la cola', 'a_la_cola', { ruta }], [E.ajustes.lista.includes(ruta) ? 'Quitar de la hora loca' : 'Agregar a la hora loca', 'loca_poner', { ruta }], ruta === E.sonando && E.ultima !== ruta ? null : E.ultima === ruta ? ['Que ya no sea la última', 'ultima', { ruta: null }] : ['Que sea la última de la noche', () => { menu.hidden = true; orden('ultima', { ruta }); if (E.cierre == null) panel('fiesta'); }]].filter(Boolean);
  if (bloque?.matches('.sigue,.viene')) ops.splice(0, 9, ['Poner ya', 'elegir', { ruta, ya: true }], ...(bloque.matches('.viene') ? [ops[1]] : []), [bloque.matches('.mia') || E.loca != null ? 'Quitar de la noche' : 'Que escoja otra', 'fila_quitar', { ruta }]);
  if (E.audifonos) ops.splice(1, 0, ['Escuchar en mis audífonos', () => { menu.hidden = true; oir(ruta); }]);
  if (bloque?.matches('.sigue,.viene')) return llenarMenu(ops, x, y);
  if (c.bpm * 2 <= 240) ops.push([`El ritmo real es el doble (${Math.round(c.bpm * 2)})`, 'bpm', { ruta, doble: true }]);
  if (c.bpm / 2 >= 40) ops.push([`El ritmo real es la mitad (${Math.round(c.bpm / 2)})`, 'bpm', { ruta, doble: false }]);
  if (E.yaSonaron.includes(ruta) && ruta !== E.sonando) ops.push(['Que pueda volver a sonar', 'olvidar_sonadas', { ruta }]);
  ops.push([c.genero ? `Género: ${c.genero}` : 'Poner género', () => llenarMenu([[c.artista ? `Para todo ${c.artista}` : 'Género'], ...GENEROS.map(g => [g, 'genero', { ruta, genero: g }]), ['Lo que diga el archivo', 'genero', { ruta, genero: '' }]], x, y)]);
  ops.push(['Quitar de la biblioteca', 'quitar', { ruta }]);
  llenarMenu(ops, x, y);
}
function llenarMenu(ops, x, y, cols = ops.length > 10 ? 2 : 1, de = null) {
  menu.de = de; menu.style.setProperty('--cols', cols); menu.className = cols > 2 ? 'cuadro' : '';
  menu.replaceChildren(...ops.map(([t, q, a, si]) => { const b = document.createElement(q ? 'button' : 'p'); b.textContent = t; if (si) b.setAttribute('aria-current', 'true'); if (q) b.onclick = () => { if (typeof q === 'function') return q(); menu.hidden = true; orden(q, a); }; return b; }));
  menu.hidden = false; const w = menu.offsetWidth, h = menu.offsetHeight, px = Math.max(8, Math.min(x, innerWidth - w - 8)), py = Math.max(8, Math.min(y, innerHeight - h - 8));
  menu.style.cssText = `left:${px}px;top:${py}px;--cols:${cols};--ox:${x - px}px;--oy:${y - py}px`; (menu.querySelector('[aria-current]') ?? menu.querySelector('button')).focus({ focusVisible: false });
}
addEventListener('pointerdown', e => { if (!menu.contains(e.target) && !menu.de?.contains(e.target)) menu.hidden = true; });
menu.onkeydown = e => { const v = [...menu.querySelectorAll('button')], c = +menu.style.getPropertyValue('--cols') || 1, d = { ArrowDown: c, ArrowUp: -c, ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (d) { e.preventDefault(); v[Math.max(0, Math.min(v.length - 1, v.indexOf(document.activeElement) + d))].focus(); } };
/* ---------- La hora loca se despliega donde está la lista ---------- */
function cajon(si) {
  document.body.classList.toggle('abierto', si); $('#cajon').inert = !si; $('#abrirLoca').setAttribute('aria-expanded', si);
  if (!si && eligiendo) elegirLoca(false);
}
pon($('#abrirLoca i'), icono('baja')); $('#abrirLoca').onclick = () => cajon(!document.body.classList.contains('abierto'));
// Elegir para la hora loca es un modo aparte: fuera de él, ningún toque en la lista la cambia.
function elegirLoca(si) {
  eligiendo = si; document.body.classList.toggle('eligiendo', si);
  $('#listo').hidden = !si; $('#tituloLista').textContent = si ? 'Elige para la hora loca' : 'Tu música';
  $('#elegirLoca').textContent = si ? 'Terminar de elegir' : 'Elegir canciones';
  filas();
}

/* ---------- La barra que cambia el alto de la onda y las carátulas ---------- */
const asa = $('#asa'), zona = $('#cara'), altoNormal = () => Math.max(190, Math.min(310, innerHeight * .36));
function ponerAlto(px) {
  if (px != null) gusto.alto = Math.round(px);
  const v = Math.max(108, Math.min(innerHeight * .56, gusto.alto ?? altoNormal())); zona.style.setProperty('--ac', v + 'px'); zona.classList.toggle('chata', v < 214);
  asa.setAttribute('aria-valuenow', Math.round(v)); asa.setAttribute('aria-valuemin', 108); asa.setAttribute('aria-valuemax', Math.round(innerHeight * .56));
}
asa.onpointerdown = e => { if (e.button) return; e.preventDefault(); asa.setPointerCapture(e.pointerId); asa.va = { y: e.clientY, h: zona.offsetHeight }; document.body.classList.add('estirando'); };
asa.onpointermove = e => { if (asa.va) ponerAlto(asa.va.h + e.clientY - asa.va.y); };
asa.onpointerup = asa.onpointercancel = () => { if (!asa.va) return; asa.va = null; document.body.classList.remove('estirando'); gusto.alto = zona.offsetHeight; guardarGusto(); };
asa.ondblclick = () => { delete gusto.alto; ponerAlto(); guardarGusto(); };
asa.onkeydown = e => { const d = { ArrowUp: -16, ArrowDown: 16 }[e.key]; if (d) { e.preventDefault(); ponerAlto(zona.offsetHeight + d); guardarGusto(); } };
addEventListener('resize', () => ponerAlto());
$('#elegirLoca').onclick = () => elegirLoca(!eligiendo); $('#listo').onclick = () => elegirLoca(false);
alto.onclick = e => {
  if (eligiendo) { const ruta = e.target.closest('.can')?.dataset.r; if (ruta) orden('loca_poner', { ruta }); return; }
  const b = e.target.closest('button'), r = e.target.closest('.can')?.dataset.r; if (!b || !r) return;
  if (b.dataset.q === 'ya') { if (e.detail < 2) ponerYa(r); }
  else if (b.dataset.q === 'sig') { volar(r, b.closest('.can')); orden('elegir', { ruta: r, ya: false }); }
  else { const k = b.getBoundingClientRect(); abrirMenu(r, k.right, k.bottom); }
};
alto.ondblclick = e => { const r = e.target.closest('.can')?.dataset.r; if (r && !eligiendo && !e.target.closest('.acc') && pideYa !== r) ponerYa(r); };
alto.oncontextmenu = e => { const r = e.target.closest('.can')?.dataset.r; e.preventDefault(); if (r && !eligiendo) abrirMenu(r, e.clientX, e.clientY); };
$('#sugerencias').onclick = e => { const b = e.target.closest('.sug'); if (b && !arrastra?.va) { volar(b.dataset.r, b); orden('elegir', { ruta: b.dataset.r, ya: false }); } };
$('#locaLista').onclick = e => { const b = e.target.closest('button'), ruta = e.target.closest('li')?.dataset.r; if (b) +b.dataset.m ? orden('loca_mover', { ruta, hacia: +b.dataset.m }) : orden('loca_poner', { ruta }); };
$('#play').onclick = () => orden('alternar'); $('#mezclar').onclick = () => orden('mezclar');
function votar(prendio, conOnda) {
  const ruta = E && seOye(); if (!ruta || !E.sonando) return;
  const quita = E.voto && E.voto[0] === ruta && E.voto[1] === prendio;
  if (conOnda && !quita && !calma.matches) anillos.push({ t: performance.now(), color: prendio ? '#ff3f7f' : '#8cc6ff' });
  orden('votar', { ruta, prendio });
}
$('#prendio').onclick = () => votar(true, true); $('#enfrio').onclick = () => votar(false, true);
$('#aviso').onclick = () => orden('avisos');
// Arrancar o terminar la hora loca por error daña la fiesta: hay que tocar dos veces, y un doble toque rápido no cuenta.
$('#verLista').onclick = () => cajon(true);
$('#locaYa').onclick = $('#locaYa3').onclick = e => {
  const b = e.currentTarget, t = performance.now();
  if (seguroLoca.b !== b) { seguroLoca = { b, t }; pintar(); setTimeout(() => { if (seguroLoca.b === b && seguroLoca.t === t) { seguroLoca = {}; pintar(); } }, 5000); return; }
  if (t - seguroLoca.t < 600) return;
  seguroLoca = {}; const r = e.currentTarget.getBoundingClientRect(); origen = [r.left + r.width / 2, r.top + r.height / 2]; orden(E.loca != null ? 'loca_fin' : 'loca_ya');
};
$('#carpetaLoca').onclick = () => pedir('carpeta_loca').then(tic, console.error); $('#sinCarpeta').onclick = () => orden('loca_sin_carpeta');
$('#ordenar').onclick = () => orden('loca_ordenar'); $('#prendidas').onclick = () => orden('loca_prendidas');
$('#agregar').onclick = e => { const k = e.currentTarget.getBoundingClientRect(), f = carpeta => () => { menu.hidden = true; pedir('agregar', { carpeta }).then(tic, console.error); }; if (!menu.hidden && menu.de === e.currentTarget) return void (menu.hidden = true); llenarMenu([['Una carpeta completa', f(true)], ['Canciones sueltas', f(false)]], k.left, k.bottom + 4, 1, e.currentTarget); };
const ajuste = (clave, valor) => orden('ajuste', { clave, valor });
for (const id of ['volumen', 'mezcla']) { const s = $('#' + id); s.oninput = () => { s.moviendo = true; ajuste(id, +s.value); }; s.onchange = () => s.moviendo = false; }
for (const id of ['automatico', 'programada']) $('#' + id).onchange = e => ajuste(id, e.target.checked);
const abrirSel = (id, v, cols, f) => $('#' + id).onclick = e => { const b = e.currentTarget, k = b.getBoundingClientRect(); if (!menu.hidden && menu.de === b) { menu.hidden = true; return; } llenarMenu(v.map(([x, t]) => [String(t), () => { menu.hidden = true; b.value = x; f(x); b.focus({ focusVisible: false }); }, null, x === b.value]), k.left, k.bottom + 4, cols, b); };
abrirSel('dura', DURA, 1, x => ajuste('dura', x)); abrirSel('corte', CORTE, 1, x => ajuste('corte', x));
abrirSel('m', MINUTOS, 4, x => ajuste('minuto', x)); abrirSel('h', HORAS, 4, x => ajuste('hora', x + $('#ap').value));
$('#ap').onclick = e => { const b = e.currentTarget; b.value = 12 - b.value; ajuste('hora', $('#h').value + b.value); };
$('#rumbo').onclick = e => { const b = e.target.closest('button'); if (b) ajuste('rumbo', b.dataset.v); };
$('#cab').onclick = e => { const o = e.target.closest('button')?.dataset.o; if (o) { reves = por === o && !reves; por = o; try { localStorage.orden = JSON.stringify([por, reves]); } catch { /* sin almacenamiento */ } lista.scrollTop = 0; filtrar(); } };
$('#buscar').oninput = () => { lista.scrollTop = 0; filtrar(); };
addEventListener('keydown', e => {
  if (e.key === 'Escape') { if (!menu.hidden) menu.hidden = true; else if (!$('#cartelQr').hidden) $('#cartelQr').hidden = true; else if (PANELES.some(([id]) => !$('#' + id).hidden)) panel(null); else if (!$('#tele').hidden) $('#tele').hidden = true; else if (!$('#aspecto').hidden) aspecto(false); else if (eligiendo) elegirLoca(false); else if (document.body.classList.contains('abierto')) cajon(false); return; }
  if (e.target.matches('input:not([type=range]):not([type=checkbox])') || e.ctrlKey || e.metaKey || e.altKey || e.repeat) return;
  const k = e.key.toLowerCase();
  if (k === ' ' && !e.target.matches('button,input')) { e.preventDefault(); orden('alternar'); }
  else if (/^[0-9]$/.test(k) && E?.loca != null) lanzar(FX[(+k + 9) % 10][0]);
  else if (k === 'p') votar(true); else if (k === 'e') votar(false); else if (k === 's') irASuena(); else if (k === 'o') { const v = ['seda', 'aurora', 'perlas']; gusto.onda = v[(v.indexOf(gusto.onda) + 1) % 3]; vestir(); guardarGusto(); }
  else if (k === 'f') $('#fps').hidden = !$('#fps').hidden;
});

/* ---------- Apariencia ---------- */
const gusto = { letra: 'cartel', onda: 'seda' };
try { Object.assign(gusto, JSON.parse(localStorage.gusto3 ?? '{}')); } catch { /* primera vez, o sin almacenamiento */ }
function guardarGusto() { try { localStorage.gusto3 = JSON.stringify(gusto); } catch { /* sin almacenamiento */ } }
function vestir() {
  document.body.dataset.letra = gusto.letra;
  gusto.onda = ESCENA.vestir(gusto.onda);
  for (const [id, v] of [['#aOnda', gusto.onda], ['#aLetra', gusto.letra]]) document.querySelectorAll(id + ' button').forEach(b => b.setAttribute('aria-pressed', b.dataset.v === v));
}
function aspecto(si) { $('#aspecto').hidden = !si; }
addEventListener('pointerdown', e => { if (!e.target.closest('#aspecto')) aspecto(false); });
$('#aLetra').onclick = e => {
  const b = e.target.closest('button'); if (!b) return;
  gusto.letra = b.dataset.v; vestir(); guardarGusto();
};
$('#aOnda').onclick = e => { const b = e.target.closest('button'); if (b) { gusto.onda = b.dataset.v; vestir(); guardarGusto(); } };
ESCENA.poner($('#gl')); vestir(); ponerAlto();

/* ---------- Versión nueva: un toque actualiza, cierra y vuelve a abrir ---------- */
const nueva = { v: null, estado: '', vista: 0 };
function pintarNueva() {
  const b = $('#nueva'), { v, estado } = nueva; b.hidden = !v; if (!v) return;
  b.disabled = estado === 'va' || estado === 'abre';
  b.textContent = { va: 'Actualizando…', abre: 'Abriendo la nueva…', seguro: 'La música se va a parar. ¿Seguir?', falla: 'No se pudo. Intentar otra vez' }[estado] ?? (v.lista ? `Abrir la versión ${v.version}` : `Actualizar a ${v.version}`);
}
async function buscarNueva() {
  if (nueva.estado || nueva.vista && performance.now() - nueva.vista < 3e5) return;
  nueva.vista = performance.now();
  try { nueva.v = await pedir('version_nueva') ?? nueva.v; } catch (e) { console.error(e); }
  pintarNueva();
}
$('#nueva').onclick = async () => {
  // En plena fiesta un toque por error no debe callar la música: se confirma.
  if (E?.sonando && !E.pausado && nueva.estado !== 'seguro') {
    nueva.estado = 'seguro'; pintarNueva();
    setTimeout(() => { if (nueva.estado === 'seguro') { nueva.estado = ''; pintarNueva(); } }, 6000);
    return;
  }
  try {
    if (!nueva.v.lista) { nueva.estado = 'va'; pintarNueva(); await pedir('actualizar'); }
    nueva.estado = 'abre'; pintarNueva(); await pedir('reabrir');
  } catch (e) { console.error(e); nueva.estado = 'falla'; pintarNueva(); }
};
buscarNueva(); setInterval(buscarNueva, 12e5); addEventListener('focus', buscarNueva);

/* ---------- Medidor de fluidez (tecla F) ---------- */
const tiempos = [];
function medir(dt) {
  tiempos.push(dt * 1000); if (tiempos.length > 300) tiempos.shift();
  if ($('#fps').hidden || (medir.n = (medir.n || 0) + 1) % 20) return;
  const o = [...tiempos].sort((a, b) => a - b), m = o.reduce((a, b) => a + b, 0) / o.length;
  $('#fps').textContent = `${(1000 / m).toFixed(0)} cuadros por segundo · el peor 1 %: ${o[Math.floor(o.length * .99)].toFixed(0)} ms`;
}
tic();

/* ---------- Control desde el teléfono ---------- */
async function tele(poner) {
  let d; try { d = await pedir('telefono', { poner: poner ?? null }); } catch (e) { $('#teleTxt').textContent = e; return; }
  $('#telePoner').textContent = d.prendido ? 'Apagar y desconectar teléfonos' : 'Prender';
  $('#telePoner').onclick = () => tele(!d.prendido);
  $('#teleTxt').textContent = !d.prendido ? 'Maneja la música desde el celular, sin instalar nada. El teléfono y este computador deben estar en la misma red.'
    : !d.red ? 'Este computador no está en ninguna red. Conéctalo a un wifi, o a los datos compartidos del teléfono.' : 'Apunta la cámara del teléfono al código. Solo entra quien lo escanee.';
  $('#teleUrl').textContent = d.red ? d.url : '';
  if (!d.red) { $('#teleQr').innerHTML = ''; return; }
  $('#teleQr').innerHTML = qr(d);
}
addEventListener('pointerdown', e => { if (!e.target.closest('#tele')) $('#tele').hidden = true; });
$('#mas').onclick = e => { const b = e.currentTarget, k = b.getBoundingClientRect(); if (!menu.hidden && menu.de === b) return void (menu.hidden = true);
  llenarMenu([['Control desde el teléfono', () => { menu.hidden = true; panel(null); $('#tele').hidden = false; tele(); }], ['Apariencia', () => { menu.hidden = true; panel(null); aspecto(true); }]], k.left, k.bottom + 4, 1, b); };

/* ---------- Paneles de arriba: Pedidos y Fiesta ---------- */
const PANELES = [['pedidos', 'verPedidos'], ['fiesta', 'verFiesta']];
function panel(cual) { for (const [id, b] of PANELES) { const si = id === cual; $('#' + id).hidden = !si; $('#' + b).setAttribute('aria-expanded', si); if (si) $('#' + id).style.left = Math.max(8, Math.min($('#' + b).getBoundingClientRect().left, innerWidth - $('#' + id).offsetWidth - 8)) + 'px'; } if (cual) { aspecto(false); $('#tele').hidden = true; extras(); } }
for (const [id, b] of PANELES) $('#' + b).onclick = () => panel($('#' + id).hidden ? id : null);
$('#grabando').onclick = () => panel($('#fiesta').hidden ? 'fiesta' : null);
addEventListener('pointerdown', e => { if (!e.target.closest('.panel,#verPedidos,#verFiesta,#grabando,#menu')) panel(null); });

const ruta2 = r => r.split('/').filter(Boolean).at(-1) ?? r;
let tarjetas = [], grabado = '', seguroBorrar = null;
/** Lo que cambia mientras corre la fiesta: pedidos, grabación, audífonos. */
function extras() {
  const P = [...(E.pedidos ?? [])].sort((a, b) => b.votos - a.votos || a.id - b.id), n = $('#nPedidos');
  n.hidden = !P.length; if (n.textContent !== String(P.length)) { n.textContent = P.length; if (P.length && !calma.matches) n.animate([{ transform: 'scale(1.5)' }, { transform: 'none' }], { duration: 300, easing: SALE }); }
  const g = $('#grabando'); g.hidden = E.graba == null; if (E.graba != null) pon(g, `<i></i>${reloj(E.graba)}`);
  if (!$('#pedidos').hidden) {
    pon($('#listaPedidos'), P.map(p => { const c = porRuta.get(p.ruta); return c ? `<div class="ped" data-id="${p.id}"><span class="car">${cara(p.ruta)}</span><span class="dos"><strong>${esc(c.titulo)}</strong><small>${esc([p.quien && `la pide ${p.quien}`, p.votos > 1 && `la quieren ${p.votos}`, c.artista].filter(Boolean).join(' · '))}</small></span><span class="donde"><button data-si="sigue">Que siga</button><button data-si="cola">A la cola</button></span><button data-si="0" aria-label="No ponerla: ${esc(c.titulo)}">${icono('quita')}</button></div>` : ''; }).join('') || '<p class="tenue">Todavía nadie ha pedido. Cuando pidan, tú escoges si sigue de una o si va a la cola.</p>');
    const Q = E.enCola ?? [];
    $('#tituloCola').hidden = !Q.length; $('#tituloCola small').textContent = Q.length;
    pon($('#laCola'), Q.map((r, i) => { const c = porRuta.get(r); return c ? `<li data-r="${esc(r)}"><b>${i + 1}</b><span class="dos"><strong>${esc(c.titulo)}</strong><small>${esc(c.artista)}</small></span><button data-m="-1" aria-label="Subir" ${i ? '' : 'disabled'}>${icono('sube')}</button><button data-m="1" aria-label="Bajar" ${i < Q.length - 1 ? '' : 'disabled'}>${icono('baja')}</button><button data-m="0" aria-label="Quitar de la cola: ${esc(c.titulo)}">${icono('quita')}</button></li>` : ''; }).join(''));
    if (P.some(p => !caras.has(p.ruta))) { urgentes.push(...P.map(p => p.ruta)); pedirCaras(); }
  }
  if (!$('#fiesta').hidden) {
    pon($('#perfiles'), (E.perfiles ?? []).map(p => `<div class="perfil${p === E.perfil ? ' si' : ''}" data-p="${esc(p)}"><button data-q="usar" aria-pressed="${p === E.perfil}">${esc(p)}</button><button data-q="borra" aria-label="Borrar ${esc(p)}">${seguroBorrar === p ? '¿Borrar?' : icono('quita')}</button></div>`).join(''));
    const mu = E.musica ?? []; pon($('#musica'), (mu.length ? mu.map(m => `<div class="perfil si" title="${esc(m)}"><button disabled>${esc(ruta2(m))}</button><button data-m="${esc(m)}" aria-label="Quitar ${esc(ruta2(m))}">${icono('quita')}</button></div>`).join('') : '<p class="tenue">Rumbix escoge de toda tu música.</p>') + `<button data-mas>${mu.length ? 'Agregar otra carpeta' : 'Solo de una carpeta'}</button>`);
    cierre();
    $('#grabar').textContent = E.graba != null ? `Terminar y guardar (${reloj(E.graba)})` : 'Empezar a grabar'; $('#grabar').classList.toggle('loca', E.graba != null);
    $('#grabaTxt').textContent = E.graba != null ? 'Se está guardando en mp3, con la lista de canciones y la hora de cada una.' : grabado || 'Guarda la mezcla en un mp3 en tu carpeta de Música.';
    $('#orejas').hidden = tarjetas.length < 2; if (tarjetas.length > 1) elige($('#tarjeta'), E.audifonos ?? '', tarjetas.find(t => t[0] === E.audifonos)?.[1] ?? 'Escoge dónde están');
    const M = [...(E.malas ?? []).map(([n, e]) => [n, e]), ...canciones.filter(c => c.falla).map(c => [c.titulo, c.falla])]; $('#malas').hidden = !M.length;
    if (M.length) { $('#malas h3').textContent = M.length === 1 ? 'Un archivo con problemas' : `${M.length} archivos con problemas`; pon($('#malas ul'), M.slice(0, 40).map(([n, e]) => `<li><strong>${esc(n)}</strong> <span class="tenue">${esc(e)}</span></li>`).join('')); }
  }
  const pv = E.previa, z = $('#previa'); z.hidden = !pv; if (pv) { pon(z.querySelector('.car'), cara(pv[0])); const t = `${porRuta.get(pv[0])?.titulo ?? ''} · ${reloj(pv[1])}`; z.querySelector('strong').textContent = t; pon($('#previaNo'), icono('quita')); }
}
$('#listaPedidos').onclick = e => { const b = e.target.closest('[data-si]'); if (b) orden(b.dataset.si === '0' ? 'pedido_no' : 'pedido_si', { id: +b.closest('[data-id]').dataset.id, donde: b.dataset.si }); };
$('#laCola').onclick = e => {
  const b = e.target.closest('[data-m]'), r = b?.closest('li').dataset.r, m = +b?.dataset.m; if (!r) return;
  if (!m) return void orden('fila_quitar', { ruta: r });
  const v = [...E.enCola], i = v.indexOf(r); [v[i], v[i + m]] = [v[i + m], v[i]]; orden('fila', { rutas: v });
};
$('#anotar').oninput = () => { const b = llano($('#anotar').value.trim()).split(/\s+/).filter(Boolean), v = b.length ? canciones.filter(c => { const t = llano(`${c.titulo} ${c.artista}`); return b.every(x => t.includes(x)); }).slice(0, 5) : [];
  pon($('#anotados'), v.map(c => `<button data-r="${esc(c.ruta)}"><span class="car">${cara(c.ruta)}</span><span class="dos"><strong>${esc(c.titulo)}</strong><small>${esc(c.artista)}${E.yaSonaron.includes(c.ruta) ? ' · ya sonó' : ''}</small></span></button>`).join('') || (b.length ? '<p class="tenue">No tienes esa canción.</p>' : '')); };
$('#anotados').onclick = e => { const b = e.target.closest('[data-r]'); if (!b) return; pedir('orden', { que: 'pedido_anotar', a: { ruta: b.dataset.r } }).then(() => { $('#anotar').value = ''; pon($('#anotados'), ''); tic(); }, x => pon($('#anotados'), `<p class="tenue">${esc(x)}</p>`)); };
$('#perfiles').onclick = e => { const b = e.target.closest('button'), p = b?.closest('[data-p]')?.dataset.p; if (!p) return; if (b.dataset.q === 'usar') return void orden('perfil_usar', { nombre: p });
  if (seguroBorrar === p) { seguroBorrar = null; orden('perfil_borrar', { nombre: p }); } else { seguroBorrar = p; extras(); setTimeout(() => { if (seguroBorrar === p) { seguroBorrar = null; extras(); } }, 4000); } };
$('#nuevoPerfil').onsubmit = e => { e.preventDefault(); const i = $('#nombrePerfil'); if (i.value.trim()) orden('perfil_guardar', { nombre: i.value }); i.value = ''; i.blur(); };
$('#musica').onclick = e => { const b = e.target.closest('button'); if (!b) return; if (b.dataset.m) orden('musica_quitar', { ruta: b.dataset.m }); else pedir('musica_de').then(tic, console.error); };
$('#grabar').onclick = () => pedir('grabar').then(a => { if (a) grabado = `Quedó guardada en ${a}`; tic(); }, x => { grabado = String(x); tic(); });
$('#tarjeta').onclick = e => { const b = e.currentTarget, k = b.getBoundingClientRect(); llenarMenu(tarjetas.map(([id, n]) => [n, () => { menu.hidden = true; ajuste('audifonos', id); }, null, id === E.audifonos]), k.left, k.bottom + 4, 1, b); };
const oir = (ruta, x = {}) => pedir('previa', { ruta, ...x }).then(tic, e => { $('#aviso').textContent = e; });
$('#previa').onclick = e => { const b = e.target.closest('button'); if (!b) return; if (b.dataset.s) oir(null, { salto: +b.dataset.s }); else { if (b.id === 'previaSig') orden('elegir', { ruta: E.previa[0], ya: false }); oir(null); } };

/* ---------- El cierre, y retomar la noche ---------- */
/** La hora escogida; mientras no haya, propone la hora en punto dentro de unas tres horas. */
let horaCierre = new Date(Date.now() + 3 * 3600e3).getHours() * 60;
function cierre() {
  const si = E.cierre != null; if (si) { const t = new Date(Date.now() + E.cierre * 1000 + 500); horaCierre = t.getHours() * 60 + t.getMinutes(); }
  const h = Math.floor(horaCierre / 60), m = horaCierre % 60, u = porRuta.get(E.ultima); $('#cierra').checked = si;
  elige($('#ch'), h % 12, h % 12 || 12); elige($('#cm'), m, String(m).padStart(2, '0')); elige($('#cap'), h >= 12 ? 12 : 0, h >= 12 ? 'p. m.' : 'a. m.');
  $('#cierreMas').hidden = !si;
  $('#cierreTxt').textContent = !si ? (u ? 'Falta la hora: marca a qué hora se acaba.' : 'La energía baja al final y Rumbix se despide con una canción completa.') : `Faltan ${enPalabras(Math.max(0, E.cierre))}. Los últimos 40 minutos van bajando de a poquitos.${u ? '' : ' La última la escoge Rumbix; para escogerla tú, usa el menú de la canción.'}`;
  pon($('#laUltima'), u ? `<span class="car">${cara(u.ruta)}</span><span class="dos"><strong>${esc(u.titulo)}</strong><small>La última de la noche</small></span><button data-si="0" aria-label="Que no sea la última">${icono('quita')}</button>` : '');
  if (u && !caras.has(u.ruta)) { urgentes.push(u.ruta); pedirCaras(); }
}
const ponerCierre = min => { horaCierre = min; orden('cierre', { hora: Math.floor(min / 60), minuto: min % 60 }); };
$('#cierra').onchange = e => e.target.checked ? ponerCierre(horaCierre) : orden('cierre', { hora: null });
abrirSel('ch', HORAS, 4, x => ponerCierre((x + $('#cap').value) * 60 + horaCierre % 60)); abrirSel('cm', MINUTOS, 4, x => ponerCierre(horaCierre - horaCierre % 60 + x));
$('#cap').onclick = () => ponerCierre((horaCierre + 720) % 1440); $('#cierreMas').onclick = () => orden('cierre_mas', { minutos: 30 });
$('#laUltima').onclick = e => { if (e.target.closest('button')) orden('ultima', { ruta: null }); };
/** Se fue la luz o se cerró la app a media fiesta: ofrece seguir. */
function ofrecer() {
  const r = E.retomar, c = r && porRuta.get(r.ruta); $('#retomar').hidden = !c; linea.classList.toggle('calla', !!c); if (!c) return;
  pon($('#retomar .car'), cara(c.ruta)); $('#retomar strong').textContent = 'La noche quedó a medias';
  $('#retomar small').textContent = `Iba en ${c.titulo}, ${r.hace < 90 ? 'hace un momento' : `hace ${enPalabras(r.hace)}`}${r.loca ? ', en plena hora loca' : ''}.`;
  if (!caras.has(c.ruta)) { urgentes.push(c.ruta); pedirCaras(); }
}
$('#retomarSi').onclick = () => orden('retomar'); $('#retomarNo').onclick = () => orden('retomar_no');
const buscarTarjetas = () => pedir('salidas').then(v => { tarjetas = v ?? []; }, () => {}); buscarTarjetas(); $('#verFiesta').addEventListener('click', buscarTarjetas);

/* Código de los invitados */
const qr = d => { let p = ''; for (let i = 0; i < d.puntos.length; i++) if (d.puntos[i] === '1') p += `M${i % d.lado + 3} ${Math.floor(i / d.lado) + 3}h1v1h-1z`; return `<svg viewBox="0 0 ${d.lado + 6} ${d.lado + 6}" shape-rendering="crispEdges" role="img" aria-label="Código"><path fill="#fff" d="M0 0h${d.lado + 6}v${d.lado + 6}H0z"/><path fill="#1c1436" d="${p}"/></svg>`; };
async function invitar(poner) {
  let d; try { d = await pedir('invitados', { poner: poner ?? null }); } catch (e) { $('#invitaTxt').textContent = e; return; }
  $('#invitaTxt').textContent = !d.prendido ? 'Tus invitados pueden pedir desde el celular. Tú decides cuáles entran.' : !d.red ? 'Este computador no está en ninguna red. Conéctalo a un wifi.' : 'Los pedidos están abiertos para quien escanee el código en el mismo wifi.';
  $('#invitaPoner').textContent = d.prendido ? 'Cerrar los pedidos' : 'Abrir los pedidos'; $('#invitaPoner').onclick = () => invitar(!d.prendido);
  $('#invitaVer').hidden = !d.red; $('#invitaVer').onclick = () => { $('#cartelQr div').innerHTML = `${qr(d)}<small>${esc(d.url)}</small>`; $('#cartelQr').hidden = false; panel(null); };
}
$('#verPedidos').addEventListener('click', () => invitar()); $('#cartelQr button').onclick = () => $('#cartelQr').hidden = true;
