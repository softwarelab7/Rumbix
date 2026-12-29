/* La onda: Seda. Una cinta de hilos finos que se retuerce con la música.
   No dibuja cada muestra del sonido sino su forma suave: los bajos la mueven, la voz la abre
   y los brillos la iluminan. Al mezclar, una cinta se encoge mientras la otra crece encima. */
const ESCENA = (() => {
  const N = 4096, ANTES = 1400;
  const sombreador = `#version 300 es
precision highp float; precision highp sampler2D;
uniform sampler2D uT; uniform vec2 uR; uniform float uK, uTi, uAg, uBaja; uniform vec3 uFon; uniform vec4 uAn;
uniform vec4 uD[2]; /* muestra bajo la aguja, muestras por px, presencia, latido */
uniform vec2 uG[2]; /* golpe bajo la aguja, golpes por px */
out vec4 o; const vec3 CRE=vec3(1.,.945,.859);
vec4 son(int d,float x){ float s=(uD[d].x+(x-uAg)*uD[d].y)/4096.; return texture(uT,vec2(clamp(s,.0002,.9998),(float(d)+.5)/2.)); }
void main(){ vec2 p=gl_FragCoord.xy/uK; vec3 c=uFon; float cy=uR.y*.5+uBaja*.5; const int H=34;
  for(int d=0;d<2;d++){ float w=uD[d].z; if(w<.01) continue; vec4 s=son(d,p.x), s1=son(d,p.x+1.5);
    vec3 A=d==0?vec3(1.,.722,.161):vec3(.098,.722,.651), B=d==0?vec3(1.,.247,.498):vec3(.35,.55,1.), C=CRE;
    float g=uG[d].x+(p.x-uAg)*uG[d].y, g1=g+1.5*uG[d].y, pas=smoothstep(uAg+2.,uAg-uR.x*.22,p.x), Q=(uR.y-uBaja)*.39*w*(1.-.72*pas);
    if(abs(p.y-cy)>Q*1.75+14.) continue; /* lejos de la cinta no hay nada que pintar */
    float ola=uAn.a*exp(-pow((abs(p.x-uAg)-(1.-uAn.a)*uR.x*.6)/60.,2.));
    float toque=exp(-abs(p.x-uAg)/70.)*uD[d].w; vec3 suma=vec3(0);
    for(int j=0;j<H;j++){ float u=float(j)/float(H-1), v=u*2.-1.;
      #define Y(S,G) (Q*( v*(.10+.62*S.a*(.35+.65*abs(sin(G*.785+uTi*.18+v*.35))))*(1.+.25*toque) + (.16+.55*S.r)*sin(G*1.5708+v*1.15+uTi*.35)*(.55+.45*S.g) + .16*S.g*sin(G*3.1416-v*2.2-uTi*.5) ))
      float y=Y(s,g), y1=Y(s1,g1), m=(y1-y)/1.5, e=abs(p.y-cy-y)/sqrt(1.+m*m);
      float gr=.55+.55*s.b*(1.-abs(v))+toque*.5, l=smoothstep(gr+.75,gr-.35,e)*(.42+.58*(1.-abs(v)*.55)); vec3 k=mix(A,B,smoothstep(.0,1.,u)); k=mix(k,C,.75*smoothstep(.35,1.,s.b)*smoothstep(.5,.0,abs(v))+.35*toque);
      k=mix(k,uAn.rgb,ola*.9); suma=max(suma,k*l*(1.+ola*.5)); suma+=k*.0035*Q/(e+3.)*.35; }
    c=max(c,mix(uFon,suma,.30+.70*(1.-pas))*(.25+.75*w)); }
  o=vec4(c,1); }`;
  let gl, U, lienzo, listo = false; const nada = new Float32Array(N * 4);
  const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) / 255);

  function iniciar() {
    const pieza = (t, s) => { const x = gl.createShader(t); gl.shaderSource(x, s); gl.compileShader(x); if (!gl.getShaderParameter(x, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(x)); return x; };
    const p = gl.createProgram();
    gl.attachShader(p, pieza(gl.VERTEX_SHADER, '#version 300 es\nvoid main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.-1.,0,1);}'));
    gl.attachShader(p, pieza(gl.FRAGMENT_SHADER, sombreador)); gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p));
    gl.useProgram(p); U = Object.fromEntries(['uR', 'uK', 'uTi', 'uAg', 'uBaja', 'uFon', 'uAn', 'uD', 'uG'].map(n => [n, gl.getUniformLocation(p, n)]));
    gl.bindVertexArray(gl.createVertexArray()); gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, N, 2, 0, gl.RGBA, gl.FLOAT, null);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  }

  /** Alisa cada franja, como la siente el cuerpo y no como la ve un osciloscopio. */
  function alisar(o) {
    const n = o.bajos.length, k = o.hz / 200, r = new Float32Array((n + ANTES + N) * 4);
    const media = (v, m) => { for (let z = 0; z < 3; z++) { const q = new Float32Array(n); let a = 0; for (let i = -m; i < n; i++) { if (i + m < n) a += v[i + m]; if (i - m - 1 >= 0) a -= v[i - m - 1]; if (i >= 0) q[i] = a / (2 * m + 1); } v = q; } return v; };
    const franja = (v, m) => { const q = media(v, Math.max(2, Math.round(m * k))), s = q.filter((_, i) => i % 7 === 0).sort(), a = s[s.length * .04 | 0] ?? 0, b = Math.max(a + 6, s[s.length * .985 | 0] ?? 0); return q.map(x => Math.max(0, Math.min(1.08, (x - a) / (b - a)))); };
    const todo = [franja(o.bajos, 9), franja(o.voces, 16), franja(o.brillos, 8), franja(Float32Array.from(o.bajos, (x, i) => (x + o.voces[i]) / 2), 70)];
    for (let i = 0; i < n; i++) for (let c = 0; c < 4; c++) r[(i + ANTES) * 4 + c] = todo[c][i];
    return r;
  }

  return {
    /** Prepara la gráfica. Devuelve si este equipo la puede dibujar. */
    poner(c) {
      lienzo = c;
      try { gl = c.getContext('webgl2', { alpha: false, antialias: false, powerPreference: 'high-performance' }); if (!gl) return false; iniciar(); listo = true; } catch (e) { console.error('Onda:', e); listo = false; }
      // Si la tarjeta de video se reinicia, se vuelve a armar.
      c.addEventListener('webglcontextlost', e => { e.preventDefault(); listo = false; });
      c.addEventListener('webglcontextrestored', () => { try { iniciar(); listo = true; } catch { listo = false; } });
      return listo;
    },
    get modo() { return listo; },
    pintar(q) {
      const k = Math.min(devicePixelRatio || 1, 2), w = Math.round(q.W * k), h = Math.round(q.H * k); if (!w || !h) return;
      if (lienzo.width !== w || lienzo.height !== h) { lienzo.width = w; lienzo.height = h; }
      gl.viewport(0, 0, w, h); const uD = [], uG = [];
      q.decks.forEach((d, i) => {
        const o = d.onda; let a = 0, m = 0;
        if (o) { o.seda ??= alisar(o); m = d.seg * o.hz + ANTES; a = Math.max(0, Math.min(o.seda.length / 4 - N, Math.floor(m) - ANTES)); }
        if (d.presente > .005) gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, i, N, 1, gl.RGBA, gl.FLOAT, o ? o.seda.subarray(a * 4, (a + N) * 4) : nada);
        uD.push(m - a + .5, (o?.hz ?? 200) * d.vel / q.pps, o ? d.presente : 0, d.late); uG.push(d.golpe, d.golpesPx);
      });
      gl.uniform2f(U.uR, q.W, q.H); gl.uniform1f(U.uK, k); gl.uniform1f(U.uTi, q.t); gl.uniform1f(U.uAg, q.aguja); gl.uniform1f(U.uBaja, q.baja); gl.uniform3fv(U.uFon, rgb(q.fondo));
      gl.uniform4f(U.uAn, ...(q.anillo ? [...rgb(q.anillo.color), 1 - q.anillo.p] : [0, 0, 0, 0])); gl.uniform4fv(U.uD, uD); gl.uniform2fv(U.uG, uG);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
  };
})();
