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

let E = null, rev = -1, canciones = [], porRuta = new Map(), locaAntes = null, origen = null;
const D = [0, 1].map(i => ({ el: $('#d' + i), h: $(`#d${i} h2`), p: $(`#d${i} .datos`), ruta: undefined, onda: null, seg: 0, vel: 1, suena: false, altoT: 40 }));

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

  const gl3 = !quieto && ESCENA.modo, oscura = gl3 && gl3 !== 'laca'; document.body.classList.toggle('oscura', !!oscura);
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

  sugerencias(); loca(a); filas();
}

function sugerencias() {
  const caja = $('#sugerencias'), v = E.sugerencias.map(s => [s, porRuta.get(s.ruta)]).filter(x => x[1]).sort((x, y) => (y[0].ruta === E.siguiente) - (x[0].ruta === E.siguiente));
  const clave = v.map(([s]) => s.ruta).join('|'), antes = new Map([...caja.querySelectorAll('.sug')].map(b => [b.dataset.r, b.offsetTop]));
  const html = v.map(([s, c]) => `<button class="sug${s.ruta === E.siguiente ? ' elegida' : ''}" data-r="${esc(s.ruta)}" title="Clic para que sea la siguiente"><span class="pts">${Math.round(s.puntos)}</span><span class="dos"><strong>${esc(c.titulo)}</strong><small>${s.ruta === E.siguiente ? (E.manual ? 'La elegiste tú: ' : 'Sigue esta: ') : ''}${esc(s.motivo)}</small></span><span class="lado"><span class="bpm">${Math.round(c.bpm)}</span>${tono(c)}</span></button>${s.ruta === E.siguiente && E.manual ? '<button class="soltar" data-soltar>Que vuelva a escoger Rumbix</button>' : ''}`).join('')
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

const opciones = (el, v) => el.innerHTML = v.map(([a, b]) => `<option value="${a}">${b}</option>`).join('');
opciones($('#h'), Array.from({ length: 12 }, (_, i) => [(i + 1) % 12, i + 1]));
opciones($('#m'), Array.from({ length: 60 }, (_, i) => [i, String(i).padStart(2, '0')]));
opciones($('#dura'), [15, 30, 45, 60, 90, 120, 180, 240].map(x => [x, x < 60 ? `${x} min` : `${x / 60} h`.replace('.', ',')]));
opciones($('#corte'), [[0, 'completa'], ...[45, 60, 90, 120, 180].map(x => [x, `${x} s`])]);
const elige = (el, v) => { if (document.activeElement === el) return; if (![...el.options].some(o => +o.value === v)) el.add(new Option(v, v)); el.value = v; };

function loca(a) {
  elige($('#h'), a.hora % 12); elige($('#m'), a.minuto); elige($('#ap'), a.hora >= 12 ? 12 : 0); elige($('#dura'), a.dura); elige($('#corte'), a.corte);
  const on = E.loca != null; for (const b of [$('#locaYa'), $('#locaYa2')]) { b.disabled = !canciones.length; pon(b, on ? 'Terminar' : '¡Arrancar ya!'); }
  const n = a.lista.length, hora = `${a.hora % 12 || 12}:${String(a.minuto).padStart(2, '0')} ${a.hora >= 12 ? 'p. m.' : 'a. m.'}`;
  $('#locaResumen').textContent = [n ? `${n} ${n === 1 ? 'canción' : 'canciones'}` : 'Sin lista todavía', a.programada && `empieza a las ${hora}`].filter(Boolean).join(' · ');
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
let vista = [], por = 'bpm', reves = false, eligiendo = false;
try { [por, reves] = JSON.parse(localStorage.orden); } catch { /* primera vez, o sin almacenamiento */ }
function filtrar() {
  const b = llano($('#buscar').value.trim());
  vista = canciones.filter(c => !b || llano(`${c.artista} ${c.titulo}`).includes(b));
  vista.sort((x, y) => por === 'titulo' ? x.titulo.localeCompare(y.titulo, 'es') : por === 'energia' ? y.energia - x.energia : por === 'num' ? x.num - y.num || y.menor - x.menor || x.bpm - y.bpm : x.bpm - y.bpm || x.num - y.num);
  if (reves) vista.reverse();
  document.querySelectorAll('#cab button').forEach(x => {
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
  pon(alto, vista.slice(i0, i1).map((c, k) => {
    const s = c.ruta === E.sonando, y = sono.has(c.ruta) && !s, l = enL.has(c.ruta);
    const sub = [c.artista, c.prende && `prendió ${c.prende}`, c.enfria && `enfrió ${c.enfria}`, y && 'ya sonó'].filter(Boolean).map(esc).concat(l && !eligiendo ? '<b class="marca">hora loca</b>' : []).join(' · ');
    return `<div class="can${s ? ' suena' : ''}${y ? ' sono' : ''}" data-r="${esc(c.ruta)}" style="transform:translateY(${(i0 + k) * FILA}px)"><span class="dos"><strong>${esc(c.titulo)}</strong><small>${sub}</small></span><span class="bpm">${Math.round(c.bpm)}</span>${tono(c)}<span class="ene" title="Energía ${c.energia.toFixed(0)} de 10" style="--e:${c.energia * 10}%"></span><span class="dur tenue">${reloj(c.duracion)}</span><span class="acc">${eligiendo ? `<button class="toca${l ? ' si' : ''}" data-q="loca" aria-pressed="${l}" aria-label="${l ? 'Quitar de' : 'Agregar a'} la hora loca: ${esc(c.titulo)}">${l ? icono('listo') : ''}</button>` : `<button class="sig" data-q="sig">Siguiente</button><button class="mas" data-q="mas" aria-label="Más opciones">${icono('mas')}</button>`}</span></div>`;
  }).join('') || (canciones.length ? '<p class="nada">Ninguna canción coincide con la búsqueda.</p>' : '<p class="nada">Tu música va a aparecer aquí.</p>'));
}
lista.addEventListener('scroll', () => E && filas(), { passive: true }); addEventListener('scroll', () => E && filas(), { passive: true });

/* ---------- Órdenes ---------- */
const menu = $('#menu');
function abrirMenu(ruta, x, y) {
  const c = porRuta.get(ruta), ops = [['Poner ya', 'elegir', { ruta, ya: true }], ['Que sea la siguiente', 'elegir', { ruta, ya: false }], [E.ajustes.lista.includes(ruta) ? 'Quitar de la hora loca' : 'Agregar a la hora loca', 'loca_poner', { ruta }]];
  if (c.bpm * 2 <= 240) ops.push([`El ritmo real es el doble (${Math.round(c.bpm * 2)})`, 'bpm', { ruta, doble: true }]);
  if (c.bpm / 2 >= 40) ops.push([`El ritmo real es la mitad (${Math.round(c.bpm / 2)})`, 'bpm', { ruta, doble: false }]);
  ops.push(['Quitar de la biblioteca', 'quitar', { ruta }]);
  menu.replaceChildren(...ops.map(([t, q, a]) => { const b = document.createElement('button'); b.textContent = t; b.onclick = () => { menu.hidden = true; orden(q, a); }; return b; }));
  menu.hidden = false; const w = menu.offsetWidth, h = menu.offsetHeight, px = Math.max(8, Math.min(x, innerWidth - w - 8)), py = Math.max(8, Math.min(y, innerHeight - h - 8));
  menu.style.cssText = `left:${px}px;top:${py}px;--ox:${x - px}px;--oy:${y - py}px`; menu.firstChild.focus({ focusVisible: false });
}
addEventListener('pointerdown', e => { if (!menu.contains(e.target)) menu.hidden = true; });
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
  if (b.dataset.q === 'sig') { volar(r, b.closest('.can')); orden('elegir', { ruta: r, ya: false }); }
  else { const k = b.getBoundingClientRect(); abrirMenu(r, k.right, k.bottom); }
};
alto.ondblclick = e => { const r = e.target.closest('.can')?.dataset.r; if (r && !eligiendo && !e.target.closest('button')) orden('elegir', { ruta: r, ya: true }); };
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
$('#locaYa').onclick = $('#locaYa2').onclick = e => { const r = e.currentTarget.getBoundingClientRect(); origen = [r.left + r.width / 2, r.top + r.height / 2]; orden(E.loca != null ? 'loca_fin' : 'loca_ya'); };
$('#carpetaLoca').onclick = () => pedir('carpeta_loca').then(tic, console.error); $('#sinCarpeta').onclick = () => orden('loca_sin_carpeta');
$('#ordenar').onclick = () => orden('loca_ordenar'); $('#prendidas').onclick = () => orden('loca_prendidas');
document.querySelectorAll('.agregar button').forEach(b => b.onclick = () => pedir('agregar', { carpeta: b.dataset.que === 'carpeta' }).then(tic, console.error));
const ajuste = (clave, valor) => orden('ajuste', { clave, valor });
for (const id of ['volumen', 'mezcla']) { const s = $('#' + id); s.oninput = () => { s.moviendo = true; ajuste(id, +s.value); }; s.onchange = () => s.moviendo = false; }
for (const id of ['automatico', 'programada']) $('#' + id).onchange = e => ajuste(id, e.target.checked);
for (const id of ['dura', 'corte']) $('#' + id).onchange = e => { e.target.blur(); ajuste(id, +e.target.value); };
$('#m').onchange = e => { e.target.blur(); ajuste('minuto', +e.target.value); };
$('#h').onchange = $('#ap').onchange = e => { e.target.blur(); ajuste('hora', +$('#h').value + +$('#ap').value); };
$('#rumbo').onclick = e => { const b = e.target.closest('button'); if (b) ajuste('rumbo', b.dataset.v); };
$('#cab').onclick = e => { const o = e.target.closest('button')?.dataset.o; if (o) { reves = por === o && !reves; por = o; try { localStorage.orden = JSON.stringify([por, reves]); } catch { /* sin almacenamiento */ } lista.scrollTop = 0; filtrar(); } };
$('#buscar').oninput = () => { lista.scrollTop = 0; filtrar(); };
addEventListener('keydown', e => {
  if (e.key === 'Escape') { if (!menu.hidden) menu.hidden = true; else if (!$('#aspecto').hidden) aspecto(false); else if (eligiendo) elegirLoca(false); else if (document.body.classList.contains('abierto')) cajon(false); return; }
  if (e.target.matches('input[type=search],select') || e.ctrlKey || e.metaKey || e.altKey || e.repeat) return;
  const k = e.key.toLowerCase();
  if (k === ' ' && !e.target.matches('button,input')) { e.preventDefault(); orden('alternar'); }
  else if (k === 'p') votar(true); else if (k === 'e') votar(false); else if (k === 'f') $('#fps').hidden = !$('#fps').hidden;
});

/* ---------- Apariencia ---------- */
const gusto = { pista: 'polvo', letra: 'funnel' };
try { Object.assign(gusto, JSON.parse(localStorage.gusto2 ?? '{}')); } catch { /* primera vez, o sin almacenamiento */ }
function vestir() {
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
