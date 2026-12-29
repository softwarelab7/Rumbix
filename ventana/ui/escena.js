/* Las ondas: Seda, una cinta de hilos; Aurora, cortinas de luz; y Perlas, un manto de bolitas.
   No dibujan cada muestra del sonido sino su forma suave, con los bajos, la voz y los brillos por
   separado. Al mezclar, la de una canción se encoge mientras la de la otra crece encima. */
const ESCENA = (() => {
  const N = 4096, ANTES = 1400;
  const COMUN = `#version 300 es
precision highp float; precision highp sampler2D;
uniform sampler2D uT; uniform vec2 uR; uniform float uK, uTi, uAg, uBaja; uniform vec3 uFon; uniform vec4 uAn;
uniform vec4 uD[2]; /* muestra bajo la aguja, muestras por px, presencia, latido */
uniform vec2 uL[2]; /* carril: desde abajo, y alto */
uniform vec4 uM[2]; /* de dónde a dónde aparece y se va */
uniform vec2 uG[2]; /* golpe bajo la aguja, golpes por px */
out vec4 o; const vec3 CRE=vec3(1.,.945,.859);
vec4 son(int d,float x){ float s=(uD[d].x+(x-uAg)*uD[d].y)/4096.; return texture(uT,vec2(clamp(s,.0002,.9998),(float(d)+.5)/2.)); }
vec4 sua(int d,float x,float a){ return (son(d,x)*3.+(son(d,x-a)+son(d,x+a))*2.4+(son(d,x-a*2.)+son(d,x+a*2.))*1.2+(son(d,x-a*3.)+son(d,x+a*3.))*.5)/11.2; }
float az(float n){ return fract(sin(n*91.345+3.1)*47453.5453); }
#define ALTO (uR.y-uBaja)
float pres(int d,float x){ return uD[d].z*smoothstep(uM[d].x,uM[d].y,x)*(1.-smoothstep(uM[d].z,uM[d].w,x)); }
/* el anillo de color de «prendió» y los efectos, que se abre desde la aguja */
float ola(float x){ return uAn.a*exp(-pow((abs(x-uAg)-(1.-uAn.a)*uR.x*.6)/60.,2.)); }
`;
  const FORMAS = {
    seda: `
void main(){ vec2 p=gl_FragCoord.xy/uK; vec3 c=uFon; const int H=34;
  for(int d=0;d<2;d++){ float w=pres(d,p.x); if(w<.01) continue; float cy=uL[d].x+uL[d].y*.5; vec4 s=son(d,p.x), s1=son(d,p.x+1.5);
    vec3 A=d==0?vec3(1.,.722,.161):vec3(.098,.722,.651), B=d==0?vec3(1.,.247,.498):vec3(.35,.55,1.), C=CRE;
    float g=uG[d].x+(p.x-uAg)*uG[d].y, g1=g+1.5*uG[d].y, pas=smoothstep(uAg+2.,uAg-uR.x*.22,p.x), Q=uL[d].y*.39*w*(1.-.72*pas);
    if(abs(p.y-cy)>Q*1.75+14.) continue; /* lejos de la cinta no hay nada que pintar */
    float an=ola(p.x);
    float toque=exp(-abs(p.x-uAg)/70.)*uD[d].w; vec3 suma=vec3(0);
    for(int j=0;j<H;j++){ float u=float(j)/float(H-1), v=u*2.-1.;
      #define Y(S,G) (Q*( v*(.10+.62*S.a*(.35+.65*abs(sin(G*.785+uTi*.18+v*.35))))*(1.+.25*toque) + (.16+.55*S.r)*sin(G*1.5708+v*1.15+uTi*.35)*(.55+.45*S.g) + .16*S.g*sin(G*3.1416-v*2.2-uTi*.5) ))
      float y=Y(s,g), y1=Y(s1,g1), m=(y1-y)/1.5, e=abs(p.y-cy-y)/sqrt(1.+m*m);
      float gr=.55+.55*s.b*(1.-abs(v))+toque*.5, l=smoothstep(gr+.75,gr-.35,e)*(.42+.58*(1.-abs(v)*.55)); vec3 k=mix(A,B,smoothstep(.0,1.,u)); k=mix(k,C,.75*smoothstep(.35,1.,s.b)*smoothstep(.5,.0,abs(v))+.35*toque);
      k=mix(k,uAn.rgb,an*.9); suma=max(suma,k*l*(1.+an*.5)); suma+=k*.0035*Q/(e+3.)*.35; }
    c=max(c,mix(uFon,suma,.30+.70*(1.-pas))*(.25+.75*w)); }
  o=vec4(c,1); }`,
    // La voz levanta las cortinas, los bajos encienden el borde y los brillos las deshilachan.
    aurora: `
float ru(float x){ float i=floor(x),f=fract(x); f=f*f*(3.-2.*f); return mix(az(i),az(i+1.),f); }
void main(){ vec2 pp=gl_FragCoord.xy/uK, p=pp; vec3 L=vec3(0);
  for(int d=0;d<2;d++){ float w=pres(d,pp.x); if(w<.01) continue; p.y=pp.y-uL[d].x; float AL=uL[d].y;
    for(int k=0;k<3;k++){ float f=float(k), x=p.x+sin(p.y*.013+uTi*.5+f*2.)*9.; vec4 s=son(d,x);
      float base=AL*(.14+.10*f)+sin(x*(.0075+.002*f)+uTi*(.35+.1*f)+f*2.1)*AL*.055+(s.r-.3)*AL*.06;
      float v=k==0?s.r:k==1?s.g:s.a, alto=AL*(.10+(.62-.10*f)*v)*w, u=(p.y-base)/alto;
      float hilo=.50+.50*ru(x*.16+f*17.+uTi*.6)*(.6+.8*ru(x*.045-uTi*.3+f*5.)); hilo=mix(hilo,hilo*(.55+.9*ru(x*.55+f*9.)),.35+.5*s.b);
      float l=smoothstep(-.035,.03,u)*exp(-max(u,0.)*2.3)*smoothstep(1.55,.55,u), borde=exp(-abs(p.y-base)/(2.+5.*s.r))*(.25+.9*s.r);
      vec3 a=d==0?vec3(1.,.70,.15):vec3(.10,.85,.70), b=d==0?vec3(1.,.22,.50):vec3(.16,.50,1.), e=d==0?vec3(.46,.20,.85):vec3(.45,.25,.90);
      vec3 t=u<.45?mix(a,b,smoothstep(.0,.45,u)):mix(b,e,smoothstep(.45,1.2,u)); float pas=smoothstep(uAg,uAg-uR.x*.25,p.x), tq=exp(-abs(p.x-uAg)/60.)*uD[d].w;
      L+=(t*l*hilo*(.62+.55*v+.5*tq)+mix(a,CRE,.45)*borde*(.45+.35*tq))*(1.-.62*pas)*w*(1.-.14*f); } }
  L+=uAn.rgb*ola(p.x)*.5*exp(-abs(p.y-ALTO*.3)/(ALTO*.3)); L=1.-exp(-L*1.25); o=vec4(uFon*(1.-.55*max(L.r,max(L.g,L.b)))+L,1); }`,
    // Adelante mandan los bajos; atrás, los brillos.
    perlas: `
void main(){ vec2 p=gl_FragCoord.xy/uK; vec3 c=uFon; const int F=15; float sp=clamp(uR.x/92.,8.,13.);
  for(int j=F-1;j>=0;j--){ float u=float(j)/float(F-1), cor=(mod(float(j),2.)-.5)*.5, i=floor(p.x/sp-cor), cx=(i+.5+cor)*sp;
    for(int q=0;q<2;q++){ int d=uD[0].z>uD[1].z?1-q:q; float w=pres(d,cx), AL=uL[d].y; if(w<.02) continue; vec4 s=sua(d,cx+(u-.5)*26.,6.);
      float v=u<.5?mix(s.r,s.g,u*2.):mix(s.g,s.b,u*2.-1.), pas=smoothstep(uAg,uAg-uR.x*.25,cx), tq=exp(-abs(cx-uAg)/50.)*uD[d].w;
      float y=uL[d].x+AL*(.13+.52*u*(1.-.18*u))+AL*(.02*sin(cx*.012+uTi*.7+u*4.)+.030*sin(cx*.021-uTi*.5+u*2.2))+AL*w*v*(.31-.09*u)*(1.+.25*tq);
      float r=sp*(.13+.40*v+.10*tq+.12*ola(cx))*(1.-.38*u)*sqrt(w)*(1.-.25*pas); float e=length(p-vec2(cx,y))-r;
      vec3 a=d==0?vec3(1.,.722,.161):vec3(.098,.75,.66), b=d==0?vec3(1.,.247,.498):vec3(.22,.50,.98), t=mix(a,b,smoothstep(.05,.85,u));
      t=mix(t,CRE,smoothstep(.62,1.,v)*.75); t=mix(t,uAn.rgb,ola(cx)*.9); t=mix(uFon,t,ola(cx)*.5+(1.-ola(cx)*.5)*(.30+.70*smoothstep(.02,.5,v))*(1.-.55*pas));
      c=mix(c,t,smoothstep(.65,-.65,e)); } }
  o=vec4(c,1); }`,
  };
  let gl, U, lienzo, forma = 'seda', armadas = {}, listo = false; const nada = new Float32Array(N * 4);
  const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) / 255);

  /** Arma una onda la primera vez que se escoge. */
  function armar(cual) {
    const pieza = (t, s) => { const x = gl.createShader(t); gl.shaderSource(x, s); gl.compileShader(x); if (!gl.getShaderParameter(x, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(x)); return x; };
    const p = gl.createProgram();
    gl.attachShader(p, pieza(gl.VERTEX_SHADER, '#version 300 es\nvoid main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.-1.,0,1);}'));
    gl.attachShader(p, pieza(gl.FRAGMENT_SHADER, COMUN + FORMAS[cual])); gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p));
    return { p, U: Object.fromEntries(['uR', 'uK', 'uTi', 'uAg', 'uBaja', 'uFon', 'uAn', 'uD', 'uG', 'uL', 'uM'].map(n => [n, gl.getUniformLocation(p, n)])) };
  }
  function usar(cual) { const a = armadas[cual] ??= armar(cual); gl.useProgram(a.p); U = a.U; forma = cual; }

  function iniciar() {
    armadas = {}; usar(forma);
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
    /** Cambia de onda. Si el equipo no puede con esa, se queda con la que había. */
    vestir(cual) {
      if (!FORMAS[cual]) cual = 'seda'; const antes = forma; forma = cual;
      if (listo) try { usar(cual); } catch (e) { console.error('Onda:', e); usar(antes); }
      return forma;
    },
    pintar(q) {
      const k = Math.min(devicePixelRatio || 1, 2), w = Math.round(q.W * k), h = Math.round(q.H * k); if (!w || !h) return;
      if (lienzo.width !== w || lienzo.height !== h) { lienzo.width = w; lienzo.height = h; }
      gl.viewport(0, 0, w, h); const uD = [], uG = [];
      q.decks.forEach((d, i) => {
        const o = d.onda; let a = 0, m = 0;
        if (o) { o.seda ??= alisar(o); m = d.seg * o.hz + ANTES; a = Math.max(0, Math.min(o.seda.length / 4 - N, Math.floor(m) - ANTES)); }
        if (d.presente > .005) gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, i, N, 1, gl.RGBA, gl.FLOAT, o ? o.seda.subarray(a * 4, (a + N) * 4) : nada);
        uD.push(m - a + .5, (o?.hz ?? 200) * d.vel / d.pps, o ? d.presente : 0, d.late); uG.push(d.golpe, d.golpesPx);
      });
      gl.uniform2f(U.uR, q.W, q.H); gl.uniform1f(U.uK, k); gl.uniform1f(U.uTi, q.t); gl.uniform1f(U.uAg, q.aguja); gl.uniform1f(U.uBaja, q.baja); gl.uniform3fv(U.uFon, rgb(q.fondo));
      gl.uniform4f(U.uAn, ...(q.anillo ? [...rgb(q.anillo.color), 1 - q.anillo.p] : [0, 0, 0, 0])); gl.uniform4fv(U.uD, uD); gl.uniform2fv(U.uG, uG); gl.uniform2fv(U.uL, q.decks.flatMap(d => d.carril)); gl.uniform4fv(U.uM, q.decks.flatMap(d => d.mascara));
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
  };
})();
