// Sin el motor de Rust (por ejemplo, al abrir esta página en un navegador) se usa esta
// imitación: canciones inventadas y una mezcla simulada, sin sonido.
if (!window.__TAURI__) window.DEMO = (() => {
  let azar = 7; const r = () => (azar = (azar * 16807) % 2147483647) / 2147483647;
  const base = [
    ['Fiebre de patio', 'Los del Andén', 96, 6, 1, 6.4], ['Agua de panela', 'Combo Trasnocho', 95, 7, 0, 5.2],
    ['La vecina tiene razón', 'Orquesta Tejado', 98, 6, 0, 6.9], ['Medianoche en la terraza', 'Nina Farol', 92, 8, 1, 4.6],
    ['Corazón de parlante', 'Picó Marino', 100, 7, 1, 7.6], ['Que no se acabe', 'Los del Andén', 124, 8, 1, 7.9],
    ['Luces de la 80', 'Voltio Lento', 126, 9, 1, 8.1], ['Bajo la carpa', 'Nina Farol', 122, 8, 0, 6.6],
    ['Merengue de afán', 'Orquesta Tejado', 152, 5, 0, 9.1], ['Zapato roto', 'Picó Marino', 150, 5, 1, 9.4],
    ['Dame espacio', 'Voltio Lento', 128, 10, 1, 8.7], ['Tía Gloria', 'Combo Trasnocho', 148, 6, 0, 8.8],
    ['Última y nos vamos', 'Los del Andén', 90, 5, 1, 3.8], ['Sombra y maraca', 'Picó Marino', 97, 7, 0, 6.1],
    ['Tres cuadras más', 'Nina Farol', 94, 6, 1, 5.7], ['Pólvora mojada', 'Voltio Lento', 130, 9, 0, 8.3],
  ];
  const tonos = { 5: ['Do menor', 'Mib mayor'], 6: ['Sol menor', 'Sib mayor'], 7: ['Re menor', 'Fa mayor'], 8: ['La menor', 'Do mayor'], 9: ['Mi menor', 'Sol mayor'], 10: ['Si menor', 'Re mayor'] };
  const bib = base.map(([titulo, artista, bpm, num, menor, energia], i) => ({
    ruta: 'demo' + i, titulo, artista, bpm, num, menor: !!menor, camelot: num + (menor ? 'A' : 'B'), tono: tonos[num][menor ? 0 : 1],
    energia, duracion: 170 + Math.floor(r() * 70), prende: [0, 0, 2, 0, 3, 1][i] || 0, enfria: i === 3 ? 1 : 0,
  }));
  const GEN = ['Vallenato', 'Cumbia', 'Salsa', 'Balada', 'Champeta', 'Electrónica', 'Electrónica', 'Pop', 'Merengue', 'Merengue', 'Electrónica', 'Merengue', 'Vallenato', 'Cumbia', '', 'Electrónica']; bib.forEach((c, i) => c.genero = GEN[i]);
  const de = x => bib.find(c => c.ruta === x);
  const ondas = {};
  const onda = c => ondas[c.ruta] ??= (() => {
    const hz = 200, n = Math.floor(c.duracion * hz), g = 60 / c.bpm, bajos = new Uint8Array(n), voces = new Uint8Array(n), brillos = new Uint8Array(n), semilla = c.bpm * 7 + c.num;
    const bajo = [1, 0, 0, .55, 0, 0, .8, 0, .95, 0, 0, .6, 0, .4, .75, 0], az = i => { const x = Math.sin(i * 127.1 + semilla) * 43758.5; return x - Math.floor(x); };
    for (let i = 0; i < n; i++) {
      const b = i / hz / g, sec = Math.floor(b / 32), lleno = sec === 0 ? .55 : (sec + semilla) % 4 === 3 ? .5 : 1, q = Math.floor(b * 4), f = b * 4 - q, s2 = Math.floor(b), clave = [2, 3, 6, 8].includes(s2 % 8);
      bajos[i] = 235 * bajo[q % 16] * lleno * Math.exp(-f * 1.5);
      const frase = Math.floor(b / 2), larga = b / 2 - frase; voces[i] = 220 * Math.max((.3 + .6 * az(frase)) * Math.sin(Math.PI * Math.min(1, larga * 1.15)) ** .6 * (az(frase + 9) > .25 ? 1 : .15), clave ? .85 * Math.exp(-(b - s2) * 7) : 0);
      brillos[i] = 225 * lleno * Math.max((.35 + .55 * az(q % 16)) * Math.exp(-f * 3.2), s2 % 2 ? .95 * Math.exp(-(b - s2) * 6) : 0);
    }
    const todo = Array.from(bajos, (x, i) => Math.max(x, voces[i]));
    const p = Math.floor(n / 500), mini = Array.from({ length: 500 }, (_, k) => Math.max(...todo.slice(k * p, k * p + p)));
    const frases = []; for (let k = 0; k * 16 * g < c.duracion; k++) frases.push([k * 16 * g, k % 2 ? .15 : .85]);
    return { ruta: c.ruta, hz, bajos, voces, brillos, golpes: Array.from({ length: Math.floor(c.duracion / g) }, (_, k) => k * g), frases, mini, duracion: c.duracion };
  })();
  const A = { automatico: true, mezcla: 10, volumen: .9, rumbo: 'Mantener', anima: true, programada: false, hora: 0, minuto: 0, dura: 60, corte: 90, lista: ['demo8', 'demo9', 'demo11'] };
  const E = { rev: 1, sonando: 'demo0', siguiente: null, yaSonaron: ['demo0'], voto: null, avisos: [], progreso: [0, 0], loca: null,
    decks: [{ ruta: 'demo0', seg: 61.3, vel: 1, sonando: true }, { ruta: null, seg: 0, vel: 1, sonando: false }], activo: 0, cruce: 0, mezclando: false, pausado: false, nivel: .5, cita: null, mezclarYa: false };
  Object.assign(E, { pedidos: [{ id: 1, ruta: 'demo4', quien: 'Marta', votos: 3 }, { id: 2, ruta: 'demo11', quien: '', votos: 1 }], perfiles: ['Matrimonio', 'Rumba con amigos'], perfil: '', musica: [], malas: [], audifonos: null, previa: null, graba: null });
  let nPed = 2, fx = null; E.voces = ['Saludo de la tía'];
  let tCierre = null, graba0 = 0, mano = false, t0 = 0, mz = null;
  const puntuar = (a, c) => {
    const v = [.5, 1, 2].map(m => a.bpm * m / c.bpm).sort((x, y) => Math.abs(Math.log(x)) - Math.abs(Math.log(y)))[0], d = Math.abs(v - 1);
    const k = Math.min((a.num - c.num + 12) % 12, (c.num - a.num + 12) % 12), igual = a.menor === c.menor, dif = c.energia - a.energia;
    const tono = k === 0 ? (igual ? 1 : .9) : k === 1 ? (igual ? .85 : .6) : k === 2 && igual ? .45 : .1;
    const meta = { Comida: -2, Calmar: -1, Mantener: 0, Subir: 1 }[A.rumbo], voto = (c.prende - c.enfria) / (c.prende + c.enfria + 2);
    const ene = E.loca != null ? (c.energia - 1) / 9 * 2 : 1 - Math.min(1, Math.abs(dif - meta) / 4);
    return { ruta: c.ruta, v, puntos: Math.max(0, Math.min(100, 50 * (1 - Math.min(1, Math.max(0, d - .01) / .09)) + 30 * tono + 20 * ene + 30 * voto)),
      motivo: [voto > 0 ? 'prende la pista' : voto < 0 ? 'ha enfriado la pista' : '', d < .01 ? 'mismo ritmo' : d <= .03 ? 'ritmo muy cercano' : d <= .06 ? 'ritmo ajustable' : 'ritmo distinto',
        k === 0 ? (igual ? 'misma tonalidad' : 'tonalidad hermana') : k === 1 ? 'tonalidad vecina' : 'tonalidad distinta', dif > .8 ? 'sube la energía' : dif < -.8 ? 'baja la energía' : 'energía pareja'].filter(Boolean).join(', ') };
  };
  const paso = () => {
    const t = performance.now(), dt = Math.min(.5, (t - t0) / 1000); t0 = t;
    const act = E.decks[E.activo], cual = de(act.ruta), libre = E.decks[1 - E.activo];
    if (!E.pausado) for (const d of E.decks) if (d.sonando) d.seg += dt * d.vel;
    E.nivel = E.pausado ? 0 : .5 + .3 * Math.random();
    if (E.loca != null && (E.loca -= dt) <= 0) E.loca = null;
    E.manual = mano;
    let s = bib.filter(c => c.ruta !== E.sonando && !E.salto?.includes(c.ruta) && !E.antes?.includes(c.ruta) && !E.yaSonaron.includes(c.ruta)).map(c => puntuar(cual, c)).sort((a, b) => b.puntos - a.puntos);
    if (!s.length) E.yaSonaron = [E.sonando];
    E.sugerencias = s.slice(0, 4);
    if (!mano && E.fila?.length) { E.siguiente = E.fila.shift(); mano = true; }
    if (!mano) E.siguiente = (E.loca != null && A.lista.find(x => !E.yaSonaron.includes(x))) || E.sugerencias[0]?.ruta || null;
    if (E.siguiente && !E.sugerencias.some(x => x.ruta === E.siguiente)) E.sugerencias.unshift(puntuar(cual, de(E.siguiente)));
    if (mz) {
      if (!E.pausado) mz.p += dt / mz.dura;
      const p = Math.min(1, mz.p); E.cruce = E.activo ? p : 1 - p;
      if (p >= 1) { E.decks[1 - E.activo].sonando = false; mz = null; E.mezclando = false; }
      return;
    }
    act.vel += Math.max(-dt * .004, Math.min(dt * .004, 1 - act.vel));
    const cerca = E.mezclarYa || cual.duracion - act.seg < 50;
    if (!E.siguiente || !cerca) { E.cita = null; if (!cerca && libre.ruta && !mano) return; }
    if (E.siguiente && libre.ruta !== E.siguiente) { Object.assign(libre, { ruta: E.siguiente, seg: 0, vel: 1, sonando: false }); E.cita = null; }
    if (!cerca) return;
    if (!E.cita || (E.mezclarYa && !E.cita.pedida)) {
      const fr = onda(cual).frases.map(f => f[0]).filter(f => f > act.seg + .3), g = 60 / cual.bpm;
      const en = E.mezclarYa ? fr[0] : fr.filter(f => f < cual.duracion - 14).pop();
      E.cita = { en: en ?? act.seg + g, cue: 0, pedida: E.mezclarYa };
    }
    E.cita.falta = Math.max(0, (E.cita.en - act.seg) / act.vel);
    if (E.cita.falta < .06 || E.sinEsperar) {
      const p = puntuar(cual, de(libre.ruta)), ok = Math.abs(p.v - 1) <= .06;
      Object.assign(libre, { seg: 0, vel: ok ? p.v : 1, sonando: true });
      mz = { p: 0, dura: ok ? A.mezcla : 4 }; E.mezclando = true; E.activo = 1 - E.activo; E.antes = [...E.antes, E.sonando].slice(-3); E.sonando = libre.ruta;
      E.yaSonaron.push(libre.ruta); E.cita = null; E.mezclarYa = E.sinEsperar = mano = false; E.siguiente = null;
    }
  };
  const orden = (que, a) => {
    const l = A.lista, i = l.indexOf(a?.ruta);
    ({
      alternar: () => E.pausado = !E.pausado, mezclar: () => { E.sinEsperar = E.mezclarYa; E.mezclarYa = true; },
      votar: () => { const c = de(a.ruta), pre = E.voto?.[0] === a.ruta ? E.voto[1] : null;
        if (pre === true) c.prende--; if (pre === false) c.enfria--; E.voto = null;
        if (pre !== a.prendio) { a.prendio ? c.prende++ : c.enfria++; E.voto = [a.ruta, a.prendio]; } E.rev++; },
      cierre: () => { if (a.hora == null) return void (tCierre = null); const h = new Date(); h.setHours(a.hora, a.minuto, 0, 0); if (h <= Date.now()) h.setDate(h.getDate() + 1); tCierre = +h; }, cierre_mas: () => tCierre += a.minutos * 6e4, ultima: () => E.ultima = a.ruta,
      a_la_cola: () => { if (E.siguiente === a.ruta) return void (mano = true); E.fila = [...E.fila.filter(r => r !== a.ruta), a.ruta]; },
      pedido_si: () => { const p = E.pedidos.find(p => p.id === a.id); E.pedidos = E.pedidos.filter(x => x !== p);
        if (a.donde === 'cola') return orden('a_la_cola', { ruta: p.ruta });
        if (a.donde === 'sigue') { const q = [p.ruta, ...(mano ? [E.siguiente] : []), ...E.fila]; E.siguiente = null; mano = false; E.fila = [...new Set(q)]; return; } const v = E.viene.filter(r => r !== p.ruta).slice(0, 5), k = Math.min(2, v.length); E.siguiente = null; mano = false; E.fila = [...v.slice(0, k), p.ruta, ...v.slice(k).filter(r => E.fila.includes(r))]; },
      pedido_no: () => E.pedidos = E.pedidos.filter(p => p.id !== a.id), pedido_anotar: () => E.pedidos.push({ id: ++nPed, ruta: a.ruta, quien: '', votos: 1 }),
      perfil_usar: () => { E.perfil = a.nombre; A.rumbo = a.nombre === 'Matrimonio' ? 'Comida' : 'Subir'; }, perfil_guardar: () => { if (!E.perfiles.includes(a.nombre)) E.perfiles.push(a.nombre); E.perfil = a.nombre; }, perfil_borrar: () => E.perfiles = E.perfiles.filter(p => p !== a.nombre), musica_quitar: () => E.musica = E.musica.filter(m => m !== a.ruta),
      fila: () => { E.siguiente = null; mano = false; E.fila = a.rutas.filter(r => r !== E.sonando); },
      fila_quitar: () => { if (!E.fila.includes(a.ruta) && !(mano && E.siguiente === a.ruta)) (E.salto ??= []).push(a.ruta); E.fila = E.fila.filter(r => r !== a.ruta); if (E.siguiente === a.ruta) { E.siguiente = null; mano = false; } },
      elegir: () => { E.siguiente = a.ruta; mano = true; if (a.ya) E.mezclarYa = true; },
      soltar: () => { mano = false; E.mezclarYa = E.sinEsperar = false; E.siguiente = null; E.cita = null; },
      saltar: () => { E.decks[a.deck].seg = a.seg; E.cita = null; }, avisos: () => E.avisos = [],
      quitar: () => { if (a.ruta !== E.sonando) { bib.splice(bib.indexOf(de(a.ruta)), 1); E.rev++; if (i >= 0) l.splice(i, 1); } },
      bpm: () => { de(a.ruta).bpm *= a.doble ? 2 : .5; E.rev++; },
      loca_ya: () => { E.loca = A.dura * 60 || 600; E.mezclarYa = true; mano = false; E.pausado = false; }, loca_fin: () => E.loca = null,
      loca_poner: () => i >= 0 ? l.splice(i, 1) : l.push(a.ruta),
      loca_sin_carpeta: () => { A.carpeta = null; A.lista = l.filter(r => !['demo13', 'demo4'].includes(r)); },
      loca_mover: () => { const j = Math.max(0, Math.min(l.length - 1, i + a.hacia)); [l[i], l[j]] = [l[j], l[i]]; },
      loca_ordenar: () => l.sort((x, y) => de(x).energia - de(y).energia),
      loca_prendidas: () => bib.filter(c => c.prende > c.enfria && !l.includes(c.ruta)).forEach(c => l.push(c.ruta)),
      efecto: () => { if (a.nombre === 'bajos') E.sinBajos = !E.sinBajos; else { const n = { subida: 5, repetir: 2.5, eco: 2.5, freno: 2.5 }[a.nombre]; if (n) fx = { k: a.nombre, t: performance.now(), n: n * 1000 }; } },
      voz: () => {}, voz_quitar: () => E.voces.splice(a.cual, 1),
      olvidar_sonadas: () => E.yaSonaron = a.ruta ? E.yaSonaron.filter(x => x !== a.ruta) : [E.sonando],
      genero: () => { const c = de(a.ruta); bib.filter(x => x.artista === c.artista).forEach(x => x.genero = a.genero); E.rev++; },
      ajuste: () => A[a.clave] = a.valor,
    })[que]?.();
  };
  return async (cmd, x) => {
    if (cmd === 'biblioteca') return { rev: E.rev, canciones: structuredClone(bib) };
    if (cmd === 'onda_de') return onda(de(x.ruta));
    if (cmd === 'onda') { const d = E.decks[x.deck]; return d.ruta ? onda(de(d.ruta)) : null; }
    if (cmd === 'orden') return orden(x.que, x.a);
    if (cmd === 'caratula') { // Portadas inventadas, solo para la demostración.
      const i = parseInt(x.ruta.replace(/\D/g, '')) || 0; if (i % 7 === 6) return new ArrayBuffer(0);
      const h = i * 67 % 360, f = [`<circle cx="50" cy="54" r="${20 + i % 4 * 6}" fill="hsl(${h + 40},85%,62%)"/>`, `<path d="M0 100 50 ${20 + i % 5 * 8} 100 100z" fill="hsl(${h + 60},80%,60%)"/>`, `<path d="M0 60q25-40 50 0t50 0v40H0z" fill="hsl(${h + 180},70%,60%)"/>`][i % 3];
      const b = new TextEncoder().encode(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect width="100" height="100" fill="hsl(${h},55%,32%)"/>${f}</svg>`); b.tipo = 'image/svg+xml'; return b;
    }
    if (cmd === 'agregar_voz') { E.voces.push('Mi voz ' + (E.voces.length + 1)); return; }
    if (cmd === 'grabar') { if (E.graba == null) { graba0 = performance.now(); E.graba = 0; return null; } E.graba = null; return 'tu carpeta de Música (en la app; aquí es una demostración)'; }
    if (cmd === 'salidas') return []; if (cmd === 'previa') return; if (cmd === 'musica_de') { E.musica = ['/Música/Fiesta']; return; }
    if (cmd === 'telefono' || cmd === 'invitados') { if (x.poner != null) E[cmd] = x.poner; if (!E[cmd]) return { prendido: false }; const l = 25, z = (i, j, a, b) => Math.max(Math.abs(i - a), Math.abs(j - b)); return { prendido: true, red: true, url: 'En la app verás aquí la dirección', lado: l, puntos: Array.from({ length: l * l }, (_, q) => { const i = Math.floor(q / l), j = q % l, d = Math.min(z(i, j, 3, 3), z(i, j, 3, l - 4), z(i, j, l - 4, 3)); return d < 5 ? +(d < 2 || d === 3) : (i * 7 + j * 13 + i * j) % 3 ? 0 : 1; }).join('') }; }
    if (cmd === 'version_nueva') return null;
    if (cmd === 'carpeta_loca') { A.carpeta = 'Hora Loca'; ['demo13', 'demo4'].forEach(r => A.lista.includes(r) || A.lista.push(r)); return; }
    if (cmd === 'agregar') { E.avisos = ['Esto es una demostración: en la app aquí eliges tu música.']; return; }
    if (E.graba != null) E.graba = (performance.now() - graba0) / 1000;
    paso(); if (fx && performance.now() - fx.t > fx.n) fx = null; E.fx = fx && [fx.k, (performance.now() - fx.t) / fx.n];
    E.antes = E.antes ?? ['demo3', 'demo12', 'demo14']; E.fila = E.fila ?? []; E.manual = mano; E.quedanLoca = E.loca != null ? A.lista.length : null;
    { const f = [E.siguiente, ...(E.loca != null ? A.lista.filter(r => !E.yaSonaron.includes(r)) : []), ...E.fila].filter(Boolean), v = [...new Set(f)].filter(r => r !== E.sonando && de(r)); let u = v.at(-1); while (v.length < 8) { const o = bib.filter(c => c.ruta !== E.sonando && !v.includes(c.ruta) && !E.yaSonaron.includes(c.ruta) && !E.antes.includes(c.ruta) && !E.salto?.includes(c.ruta) && !A.lista.includes(c.ruta)).map(c => puntuar(de(u ?? E.sonando), c)).sort((a, b) => b.puntos - a.puntos)[0]; if (!o) break; v.push(u = o.ruta); } E.viene = v; }
    E.cierre = tCierre && (tCierre - Date.now()) / 1000; if (tCierre && E.loca == null) { const resta = de(E.sonando).duracion - E.decks[E.activo].seg; let q = E.cierre - resta, k = 0; while (k < E.viene.length - 1 && q > 1.6 * de(E.ultima ?? E.viene[k]).duracion) q -= de(E.viene[k++]).duracion - 8; if (q <= 1.6 * de(E.ultima ?? E.viene[k]).duracion) { const u = E.ultima ?? E.viene[k]; E.viene = [...E.viene.slice(0, k).filter(r => r !== u), u]; } }
    E.enCola = [...(mano && E.siguiente ? [E.siguiente] : []), ...E.fila];
    E.cola = E.loca != null ? A.lista.filter(r => !E.yaSonaron.includes(r)) : null;
    let falta = null;
    if (A.programada) { const h = new Date(); h.setHours(A.hora, A.minuto, 0, 0); if (h <= Date.now()) h.setDate(h.getDate() + 1); falta = (h - Date.now()) / 1000; }
    return structuredClone({ ...E, ajustes: A, proximaLoca: falta, hayPrendidas: bib.some(c => c.prende > c.enfria && !A.lista.includes(c.ruta)) });
  };
})();
