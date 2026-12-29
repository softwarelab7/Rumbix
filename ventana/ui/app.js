'use strict';
const pedir = window.DEMO ?? window.__TAURI__.core.invoke;
const $ = s => document.querySelector(s);
const orden = (que, a = {}) => pedir('orden', { que, a }).then(tic, e => console.error(que, e));
const calma = matchMedia('(prefers-reduced-motion: reduce)');
const TINTA = '#0f1c1e', COLOR = [[255, 184, 41], [25, 184, 166]];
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
const D = [0, 1].map(i => ({ el: $('#d' + i), h: $(`#d${i} h2`), p: $(`#d${i} .datos`), car: $(`#d${i} .car`), ruta: undefined, onda: null, seg: 0, vel: 1, suena: false, altoT: 40 }));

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
  D.forEach(d => d.altoT = d.h.offsetHeight);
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
  const flaco = W < 700 ? 82 : 88, gordo = H - flaco, costura = quieto ? H / 2 : gordo + (flaco - gordo) * cruce;
  const izq = W < 700 ? W * .47 : Math.min(360, Math.max(150, W * .285)), aguja = izq + (W - izq) * .24;
  const vivo = [1 - cruce, cruce];

  const gl3 = !quieto && ESCENA.modo, oscura = !!gl3; document.body.classList.toggle('oscura', !!oscura);
  g.clearRect(0, 0, W, H);
  const fondo = COLOR.map((c, i) => rgb(mezcla(mezcla(c, [15, 28, 30], .34), c, quieto ? 1 : vivo[i])));
  if (!gl3) { g.fillStyle = fondo[0]; g.fillRect(0, 0, W, H); }
  // La costura es pintura fresca: solo se mueve mientras los colores se están mezclando.
  const ola = calma.matches ? 0 : Math.sin(Math.PI * cruce) * 13;
  const borde = x => costura + ola * (Math.sin(x * .011 + ahora * .0016) * .65 + Math.sin(x * .027 - ahora * .0023) * .35);
  g.beginPath(); g.moveTo(0, H); g.lineTo(0, borde(0));
  if (ola > .3) for (let x = 0; x <= W + 12; x += 12) g.lineTo(x, borde(x)); else g.lineTo(W, costura);
  g.lineTo(W, H); g.fillStyle = fondo[1]; if (!gl3) g.fill();
  if (gl3) tablero3d(ahora, { costura, izq, aguja, vivo, ola, gordo, flaco });

  miniZona = null;
  D.forEach((d, i) => {
    const y0 = i ? costura : 0, alto = i ? H - costura : costura, grande = (alto - flaco) / (gordo - flaco || 1);
    // Texto: el título crece con su carril, sin recalcular la página.
    const m0 = Math.min(W < 700 ? .66 : .52, 42 / (d.altoT || 42)), s = m0 + (1 - m0) * grande, y = y0 + 13;
    d.el.style.transform = `translate3d(0,${y.toFixed(1)}px,0)`;
    d.h.style.transform = `scale(${s.toFixed(3)})`;
    d.p.style.transform = `translate3d(0,${((d.altoT - 4) * s + 3).toFixed(1)}px,0)`;
    // Carátula: grande debajo de los datos; en el carril angosto pasa a la derecha del título.
    const bajo = (d.altoT - 4) * s + 32, cabe = Math.min(84, alto - 13 - bajo - 12), an = W < 700, k = an || grande > .5 ? 0 : 1; // En plena mezcla se desvanece y aparece en el otro puesto: no pasa por encima del texto.
    const lado = cabe * (1 - k) + 62 * k;
    d.car.style.transform = `translate3d(${(k * (izq - 62 - 32)).toFixed(1)}px,${(bajo * (1 - k)).toFixed(1)}px,0) scale(${(Math.max(1, lado) / 84).toFixed(3)})`;
    d.car.style.opacity = d.ruta && lado > 34 ? (an ? Math.max(0, grande * 2 - 1) : Math.max(0, Math.abs(grande * 2 - 1) * 1.6 - .6)) : 0;
    const o = d.onda;
    if (!o || o.ruta !== d.ruta) return;
    g.save(); g.beginPath(); g.rect(izq, y0, W - izq, alto); g.clip();
    const conMini = Math.max(0, (grande - .5) * 2), base = alto - 30 * conMini, cy = y0 + base / 2, amp = base / 2 - 9, pps = W < 700 ? 74 : 104;
    // Frases: dónde empieza cada bloque.
    const trazo = oscura ? '#fff1db' : TINTA; g.fillStyle = trazo; const x = t => aguja + (t - d.seg) / d.vel * pps;
    for (const [t, f] of o.frases) { const px = x(t); if (px > izq - 4 && px < W + 4) { g.globalAlpha = gl3 ? .10 + .22 * f : .14 + .3 * f; g.fillRect(px - 1, y0, gl3 ? 1.5 : 2, base); } }
    const paso = 3, dx = paso / o.hz / d.vel * pps, k0 = Math.floor((d.seg - (aguja - izq) / pps * d.vel) * o.hz / paso) - 1, n = Math.ceil((W - izq) / dx) + 3;
    if (!gl3) for (const [datos, alfa, ancho] of [[o.todo, .42, .66], [o.graves, 1, .66]]) for (const pasado of [1, 0]) {
      g.beginPath(); g.globalAlpha = alfa * (pasado ? .5 : 1);
      for (let k = k0; k < k0 + n; k++) {
        const j = k * paso; if (j < 0 || j >= datos.length) continue;
        const px = x(j / o.hz); if ((px < aguja) !== !!pasado) continue;
        const h = Math.max(1, Math.max(datos[j], datos[j + 1] || 0, datos[j + 2] || 0) / 255 * amp);
        g.rect(px, cy - h, dx * ancho, h * 2);
      }
      g.fill();
    }
    g.globalAlpha = 1;
    // Aguja, con un latido en cada golpe.
    const G = o.golpes; let lo = 0, hi = G.length; while (lo < hi) { const q = (lo + hi) >> 1; G[q] <= d.seg ? lo = q + 1 : hi = q; }
    const fase = lo && lo < G.length ? (d.seg - G[lo - 1]) / (G[lo] - G[lo - 1]) : 1, late = E.decks[i].sonando && !E.pausado ? Math.pow(1 - fase, 3) : 0;
    g.fillStyle = '#fff1db'; g.fillRect(aguja - (gl3 ? 1 : 1.5), y0, gl3 ? 2 : 3, base);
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
    if (conMini > .02 && gl3) {
      // La canción completa: una sola línea fina con su avance.
      const my = y0 + alto - 16, mw = W - izq - 24, av = Math.min(1, Math.max(0, d.seg / o.duracion));
      g.lineCap = 'round'; g.lineWidth = 4;
      for (const [hasta, alfa] of [[1, .16], [av, 1]]) { g.globalAlpha = conMini * alfa; g.strokeStyle = alfa === 1 && oscura ? rgb(COLOR[i]) : trazo; g.beginPath(); g.moveTo(izq + 2, my); g.lineTo(izq + 2 + (mw - 4) * hasta, my); g.stroke(); }
      g.globalAlpha = conMini; g.fillStyle = '#fff1db'; g.beginPath(); g.arc(izq + 2 + (mw - 4) * av, my, 6, 0, 7); g.fill(); g.globalAlpha = 1;
      if (conMini > .9) miniZona = { deck: i, x: izq, w: mw, y: y0 + alto - 33, dur: o.duracion };
    } else if (conMini > .02) {
      const my = y0 + alto - 17, mw = W - izq - 16, av = d.seg / o.duracion; g.fillStyle = trazo;
      for (const pasado of [1, 0]) {
        g.globalAlpha = conMini * (pasado ? .95 : .34); g.beginPath();
        for (let k = 0; k < mw / 3; k++) { const q = k * 3 / mw; if ((q < av) !== !!pasado) continue; const h = Math.max(1, o.mini[Math.floor(q * o.mini.length)] / 255 * 11); g.rect(izq + k * 3, my - h, 2, h * 2); }
        g.fill();
      }
      g.globalAlpha = 1; if (conMini > .9) miniZona = { deck: i, x: izq, w: mw, y: y0 + alto - 32, dur: o.duracion };
    }
    g.restore();
  });
  // Prendió / Enfrió: una onda que sale de la aguja.
  anillos = anillos.filter(a => ahora - a.t < 700);
  if (!gl3) for (const a of anillos) {
    const p = (ahora - a.t) / 700, e = 1 - Math.pow(1 - p, 4), cy = cruce > .5 ? costura + (H - costura) / 2 : costura / 2;
    g.globalAlpha = (1 - p) * .8; g.strokeStyle = a.color; g.lineWidth = 26 * (1 - p) + 2; g.beginPath(); g.arc(aguja, cy, 20 + e * W * .5, 0, 7); g.stroke(); g.globalAlpha = 1;
  }
}
/** Le pasa a la gráfica lo que necesita de cada deck. */
function tablero3d(ahora, m) {
  const pps = W < 700 ? 74 : 104, an = anillos.at(-1);
  ESCENA.pintar({ W, H, ...m, cruce, t: ahora / 1000, calma: calma.matches, anillo: an && { color: an.color, p: Math.min(1, (ahora - an.t) / 700) },
    decks: D.map((d, i) => {
      const y0 = i ? m.costura : 0, alto = i ? H - m.costura : m.costura, grande = (alto - m.flaco) / (m.gordo - m.flaco || 1), base = alto - 30 * Math.max(0, (grande - .5) * 2);
      const o = d.onda?.ruta === d.ruta ? d.onda : null; let fase = 1;
      if (o && E.decks[i].sonando && !E.pausado) { const G = o.golpes; let lo = 0, hi = G.length; while (lo < hi) { const q = (lo + hi) >> 1; G[q] <= d.seg ? lo = q + 1 : hi = q; } if (lo && lo < G.length) fase = (d.seg - G[lo - 1]) / (G[lo] - G[lo - 1]); }
      return { onda: o, seg: d.seg, vel: d.vel || 1, pps, cy: y0 + base / 2, amp: base / 2 - 9, pie: y0 + base - 5, vivo: m.vivo[i], fase, late: Math.pow(1 - fase, 3) };
    }) });
}
requestAnimationFrame(cuadro);
lienzo.onclick = e => { const r = lienzo.getBoundingClientRect(), x = e.clientX - r.left, z = miniZona; if (z && e.clientY - r.top > z.y && e.clientY - r.top < z.y + 34 && x >= z.x) orden('saltar', { deck: z.deck, seg: Math.min(1, (x - z.x) / z.w) * z.dur }); };

/* ---------- Pintar lo demás ---------- */
const seOye = () => E.decks[E.cruce > .5 ? 1 : 0].ruta;
function pintar() {
  const a = E.ajustes, vacia = !canciones.length, arrancada = !!E.sonando;
  E.decks.forEach((m, i) => {
    const d = D[i], c = porRuta.get(m.ruta);
    if (m.ruta !== d.ruta) {
      d.ruta = m.ruta; d.seg = m.seg; d.onda = null; d.h.textContent = c?.titulo ?? ''; d.altoT = d.h.offsetHeight;
      d.el.classList.remove('entra'); void d.el.offsetWidth; d.el.classList.add('entra');
      if (m.ruta) pedir('onda', { deck: i }).then(o => { if (o?.ruta === d.ruta) d.onda = o; });
    }
    d.vel = m.vel;
    const cam = (m.vel - 1) * 100;
    pon(d.p, c ? `<b>${(c.bpm * m.vel).toFixed(1)}</b> BPM${Math.abs(cam) > .05 ? ` (${cam > 0 ? '+' : ''}${cam.toFixed(1)} %)` : ''} · ${esc(c.camelot)} · ${m.sonando ? '−' + reloj(c.duracion - m.seg) : 'lista'}` : '');
  });
  pon($('#irSuena'), icono('mira') + 'La que suena'); $('#irSuena').disabled = !arrancada;
  const v = $('#vacio'); v.style.opacity = E.decks.some(d => d.ruta) ? 0 : 1;
  v.textContent = vacia ? (E.progreso[1] ? 'Escuchando tu música…' : 'Arrastra aquí tu carpeta de música') : 'Todo listo. Dale Empezar.';

  const play = $('#play'); play.disabled = vacia;
  pon(play, !arrancada ? icono('play') + 'Empezar' : E.pausado ? icono('play') + 'Seguir' : icono('pausa') + 'Pausar');
  const mz = $('#mezclar'), ped = E.mezclarYa && E.cita?.pedida;
  mz.disabled = !arrancada || E.mezclando || E.pausado || (E.mezclarYa && !ped);
  mz.classList.toggle('espera', !!ped);
  mz.title = 'Espera el comienzo de la próxima frase. Toca otra vez para que entre de inmediato.';
  if (ped) { mz.total = Math.max(mz.total || 0, E.cita.falta); mz.firstChild.style.transform = `scaleX(${1 - E.cita.falta / (mz.total || 1)})`; } else mz.total = 0;
  mz.lastChild.textContent = E.mezclando ? 'Mezclando…' : ped ? `Entra en ${Math.ceil(E.cita.falta)} s` : 'Mezclar ya';
  const mio = E.voto && E.voto[0] === seOye() ? E.voto[1] : null;
  for (const [id, si, n, t] of [['#prendio', true, 'fuego', 'Prendió'], ['#enfrio', false, 'nieve', 'Enfrió']]) { const b = $(id); b.disabled = !arrancada; pon(b, icono(n) + t); b.classList.toggle('si', mio === si); b.setAttribute('aria-pressed', mio === si); }

  for (const id of ['volumen', 'mezcla']) { const s = $('#' + id); if (document.activeElement !== s || !s.moviendo) s.value = a[id]; s.style.setProperty('--p', (s.value - s.min) / (s.max - s.min) * 100 + '%'); }
  $('#mezclaTxt').textContent = `${$('#mezcla').value} s`;
  $('#automatico').checked = a.automatico; $('#programada').checked = a.programada;
  const iR = ['Calmar', 'Mantener', 'Subir'].indexOf(a.rumbo); $('#rumbo i').style.transform = `translateX(${iR * 100}%)`;
  document.querySelectorAll('#rumbo button').forEach((b, i) => { b.classList.toggle('si', i === iR); b.setAttribute('aria-pressed', i === iR); });

  const av = $('#aviso'), [he, to] = E.progreso;
  av.textContent = to ? `Analizando ${Math.min(he + 1, to)} de ${to}` : E.avisos.length ? E.avisos.at(-1) + (E.avisos.length > 1 ? `  (+${E.avisos.length - 1})` : '') : '';
  av.title = to ? '' : E.avisos.join('\n');
  const f = E.proximaLoca;
  $('#cuenta').textContent = E.loca != null ? `Hora loca: quedan ${Math.ceil(E.loca / 60)} min` : f != null ? `Hora loca en ${f >= 3600 ? `${Math.floor(f / 3600)} h ${Math.floor(f % 3600 / 60)} min` : reloj(f)}` : '';
  $('#reloj').textContent = new Date().toLocaleTimeString('es-CO', { hour: 'numeric', minute: '2-digit' });

  urgentes = [...E.decks.map(d => d.ruta), ...E.sugerencias.map(s => s.ruta), ...(E.cola ?? [])].filter(r => porRuta.has(r)); D.forEach(d => pon(d.car, d.ruta ? cara(d.ruta) : ''));
  sugerencias(); loca(a); filas(); if (urgentes.some(r => !caras.has(r))) pedirCaras();
}

function sugerencias() {
  const caja = $('#sugerencias'), v = (E.loca != null && E.cola?.length ? [...new Set([E.siguiente, ...E.cola].filter(Boolean))].slice(0, 5).map(ruta => ({ ruta })) : E.sugerencias).map(s => [s, porRuta.get(s.ruta)]).filter(x => x[1]).sort((x, y) => (y[0].ruta === E.siguiente) - (x[0].ruta === E.siguiente));
  const clave = v.map(([s]) => s.ruta).join('|'), antes = new Map([...caja.querySelectorAll('.sug')].map(b => [b.dataset.r, b.offsetTop]));
  const html = v.map(([s, c]) => `<button class="sug${s.ruta === E.siguiente ? ' elegida' : ''}" data-r="${esc(s.ruta)}" title="Clic para que sea la siguiente"><span class="car">${cara(s.ruta)}</span><span class="dos"><strong>${esc(c.titulo)}</strong><small>${s.motivo == null ? esc([s.ruta === E.siguiente && (E.manual ? 'La elegiste tú' : 'Sigue esta'), c.artista, c.genero].filter(Boolean).join(' · ')) : `${s.ruta === E.siguiente ? (E.manual ? 'La elegiste tú: ' : 'Sigue esta: ') : ''}${esc(s.motivo)}${c.genero ? `. ${esc(c.genero)}` : ''}`}</small></span><span class="lado"><span class="bpm">${Math.round(c.bpm)}</span>${tono(c)}${s.puntos != null ? `<span class="pts" title="Qué tan bien combina, de 0 a 100">${Math.round(s.puntos)}%</span>` : ''}</span></button>${s.ruta === E.siguiente && E.manual ? '<button class="soltar" data-soltar>Que vuelva a escoger Rumbix</button>' : ''}`).join('')
    || `<p class="tenue">${!canciones.length ? 'Cuando algo esté sonando, aquí verás las tres que mejor combinan.' : !E.sonando ? 'Dale Empezar o elige una canción de la lista.' : 'Agrega más canciones para tener qué sugerir.'}</p>`;
  if (!pon(caja, html) || caja.clave === clave) return;
  caja.clave = clave;
  // Las que siguen en la lista se deslizan a su puesto; las nuevas aparecen.
  caja.querySelectorAll('.sug').forEach((b, i) => {
    const y = antes.get(b.dataset.r), mueve = y != null && y !== b.offsetTop;
    if (mueve && !calma.matches) b.animate([{ transform: `translateY(${y - b.offsetTop}px)` }, { transform: 'none' }], { duration: 260, easing: SALE });
    else if (y == null) b.animate([{ opacity: 0, transform: calma.matches ? 'none' : 'translateY(8px)' }, { opacity: 1, transform: 'none' }], { duration: 240, delay: [0, 40, 70, 90][i] || 0, easing: SALE, fill: 'backwards' });
  });
}

/** La canción elegida viaja hasta el carril que está esperando. */
function volar(ruta, desde) {
  const c = porRuta.get(ruta); if (!c || calma.matches || !E.sonando) return;
  const r = desde.getBoundingClientRect(), esc0 = $('#escena').getBoundingClientRect(), abajo = E.activo === 0;
  const x = esc0.left + 18, y = abajo ? esc0.bottom - 76 : esc0.top + 12, s = document.createElement('div');
  s.className = 'vuela'; s.textContent = c.titulo; s.style.background = abajo ? 'var(--b)' : '#ffb829';
  Object.assign(s.style, { left: 0, top: 0, width: r.width + 'px', height: r.height + 'px' }); document.body.append(s);
  s.animate([{ transform: `translate(${r.left}px,${r.top}px)`, opacity: 1 }, { opacity: 1, offset: .75 }, { transform: `translate(${x}px,${y}px) scale(.8)`, opacity: 0 }], { duration: 420, easing: MUEVE }).onfinish = () => s.remove();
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
  const on = E.loca != null; $('#pads').hidden = $('#verLista').hidden = $('#lAnima').hidden = !on; $('#lAuto').hidden = on; $('#tituloSigue').textContent = on ? 'Lo que viene' : 'Qué sigue'; if (!on) return;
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
  const on = E.loca != null; for (const b of [$('#locaYa'), $('#locaYa2'), $('#locaYa3')]) { const s = seguroLoca.b === b; b.disabled = !canciones.length; b.classList.toggle('seguro', s); pon(b, s ? (on ? '¿Terminarla? Toca otra vez' : '¿Seguro? Toca otra vez') : on ? 'Terminar' : '¡Arrancar ya!'); }
  const n = a.lista.length, hora = `${a.hora % 12 || 12}:${String(a.minuto).padStart(2, '0')} ${a.hora >= 12 ? 'p. m.' : 'a. m.'}`;
  $('#locaResumen').textContent = [n ? `${n} ${n === 1 ? 'canción' : 'canciones'}, unos ${enPalabras(alcanza)}` : 'Sin lista todavía', a.programada && `empieza a las ${hora}`].filter(Boolean).join(' · ');
  pon($('#abrirLoca i'), icono('lado')); pon($('#cerrarLoca'), icono('quita'));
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
  const c = $('#papel'), q = c.getContext('2d'), w = c.width = innerWidth, h = c.height = innerHeight, col = ['#ffb829', '#19b8a6', '#fff1db', '#ff3f7f', '#0f1c1e'];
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
    const sub = [c.artista, c.genero, c.prende && `prendió ${c.prende}`, c.enfria && `enfrió ${c.enfria}`].filter(Boolean).map(esc).concat(y ? '<b class="ya">Ya sonó</b>' : []).concat(l && !eligiendo ? '<b class="marca">hora loca</b>' : []).join(' · ');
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
function abrirMenu(ruta, x, y) {
  const c = porRuta.get(ruta), ops = [['Poner ya', 'elegir', { ruta, ya: true }], ['Que sea la siguiente', 'elegir', { ruta, ya: false }], [E.ajustes.lista.includes(ruta) ? 'Quitar de la hora loca' : 'Agregar a la hora loca', 'loca_poner', { ruta }]];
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
/* ---------- Panel de la hora loca: entra desde la derecha ---------- */
function cajon(si) {
  document.body.classList.toggle('abierto', si); $('#cajon').inert = !si; $('#abrirLoca').setAttribute('aria-expanded', si);
  if (!si && eligiendo && innerWidth > 860) elegirLoca(false);
  if (si) $('#cerrarLoca').focus({ focusVisible: false }); else $('#abrirLoca').focus({ focusVisible: false });
}
$('#abrirLoca').onclick = () => cajon(true); $('#cerrarLoca').onclick = () => cajon(false);
// Elegir para la hora loca es un modo aparte: fuera de él, ningún toque en la lista la cambia.
function elegirLoca(si) {
  eligiendo = si; document.body.classList.toggle('eligiendo', si);
  $('#listo').hidden = !si; $('#tituloLista').textContent = si ? 'Elige para la hora loca' : 'Tu música';
  $('#elegirLoca').textContent = si ? 'Terminar de elegir' : 'Elegir canciones';
  filas();
  if (si && innerWidth <= 860) cajon(false);
  if (si && innerWidth <= 860) $('#biblioteca').scrollIntoView({ behavior: calma.matches ? 'auto' : 'smooth' });
}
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
$('#sugerencias').onclick = e => { if (e.target.closest('[data-soltar]')) return void orden('soltar'); const b = e.target.closest('.sug'); if (b) { volar(b.dataset.r, b); orden('elegir', { ruta: b.dataset.r, ya: false }); } };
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
$('#locaYa').onclick = $('#locaYa2').onclick = $('#locaYa3').onclick = e => {
  const b = e.currentTarget, t = performance.now();
  if (seguroLoca.b !== b) { seguroLoca = { b, t }; pintar(); setTimeout(() => { if (seguroLoca.b === b && seguroLoca.t === t) { seguroLoca = {}; pintar(); } }, 5000); return; }
  if (t - seguroLoca.t < 600) return;
  seguroLoca = {}; const r = e.currentTarget.getBoundingClientRect(); origen = [r.left + r.width / 2, r.top + r.height / 2]; orden(E.loca != null ? 'loca_fin' : 'loca_ya');
};
$('#carpetaLoca').onclick = () => pedir('carpeta_loca').then(tic, console.error); $('#sinCarpeta').onclick = () => orden('loca_sin_carpeta');
$('#ordenar').onclick = () => orden('loca_ordenar'); $('#prendidas').onclick = () => orden('loca_prendidas');
document.querySelectorAll('.agregar button').forEach(b => b.onclick = () => pedir('agregar', { carpeta: b.dataset.que === 'carpeta' }).then(tic, console.error));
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
  if (e.key === 'Escape') { if (!menu.hidden) menu.hidden = true; else if (!$('#tele').hidden) $('#tele').hidden = true; else if (!$('#aspecto').hidden) aspecto(false); else if (eligiendo) elegirLoca(false); else if (document.body.classList.contains('abierto')) cajon(false); return; }
  if (e.target.matches('input[type=search]') || e.ctrlKey || e.metaKey || e.altKey || e.repeat) return;
  const k = e.key.toLowerCase();
  if (k === ' ' && !e.target.matches('button,input')) { e.preventDefault(); orden('alternar'); }
  else if (/^[0-9]$/.test(k) && E?.loca != null) lanzar(FX[(+k + 9) % 10][0]);
  else if (k === 'p') votar(true); else if (k === 'e') votar(false); else if (k === 's') irASuena(); else if (k === 'f') $('#fps').hidden = !$('#fps').hidden;
});

/* ---------- Apariencia ---------- */
const gusto = { pista: 'polvo', letra: 'funnel' };
try { Object.assign(gusto, JSON.parse(localStorage.gusto2 ?? '{}')); } catch { /* primera vez, o sin almacenamiento */ }
function vestir() {
  if (gusto.pista !== 'plana' && !ESCENA.MODOS.includes(gusto.pista)) gusto.pista = 'polvo';
  const m = ESCENA.poner(gusto.pista, $('#gl')); document.body.dataset.letra = gusto.letra;
  for (const [id, v] of [['#aPista', m ?? 'plana'], ['#aLetra', gusto.letra]]) document.querySelectorAll(id + ' button').forEach(b => b.setAttribute('aria-pressed', b.dataset.v === v));
  document.fonts.ready.then(() => D.forEach(d => d.altoT = d.h.offsetHeight));
}
function aspecto(si) { $('#aspecto').hidden = !si; $('#verAspecto').setAttribute('aria-expanded', si); }
$('#verAspecto').onclick = () => aspecto($('#aspecto').hidden);
addEventListener('pointerdown', e => { if (!e.target.closest('#aspecto,#verAspecto')) aspecto(false); });
for (const [id, k] of [['#aPista', 'pista'], ['#aLetra', 'letra']]) $(id).onclick = e => {
  const b = e.target.closest('button'); if (!b) return;
  gusto[k] = b.dataset.v; vestir(); try { localStorage.gusto2 = JSON.stringify(gusto); } catch { /* sin almacenamiento */ }
};
vestir();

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
  let p = ''; for (let i = 0; i < d.puntos.length; i++) if (d.puntos[i] === '1') p += `M${i % d.lado + 3} ${Math.floor(i / d.lado) + 3}h1v1h-1z`;
  $('#teleQr').innerHTML = `<svg viewBox="0 0 ${d.lado + 6} ${d.lado + 6}" shape-rendering="crispEdges" role="img" aria-label="Código para el teléfono"><path fill="#fff" d="M0 0h${d.lado + 6}v${d.lado + 6}H0z"/><path fill="#0f1c1e" d="${p}"/></svg>`;
}
$('#telefono').onclick = () => { const t = $('#tele'); t.hidden = !t.hidden; $('#telefono').setAttribute('aria-expanded', !t.hidden); if (!t.hidden) { aspecto(false); tele(); } };
addEventListener('pointerdown', e => { if (!$('#tele').contains(e.target) && !$('#telefono').contains(e.target)) { $('#tele').hidden = true; $('#telefono').setAttribute('aria-expanded', false); } });
