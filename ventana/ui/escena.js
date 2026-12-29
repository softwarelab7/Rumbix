'use strict';
/* Las pistas en 3D/luz (WebGL2). app.js calcula posiciones y tiempos; aquí solo se dibuja.
   Si el equipo no tiene WebGL2, app.js sigue con el dibujo plano de siempre. */
const crearEscena = () => {
  const N = 4096, ANTES = 1024, MODOS = ['bloques', 'capas', 'polvo'];
  const cuerpo = `#version 300 es
precision highp float; precision highp int; precision highp sampler2D;
uniform sampler2D uT; uniform vec2 uR; uniform float uS, uK, uTi, uAg, uIz, uCr, uSe, uOla, uCal, uGolpe;
uniform vec4 uD[2]; /* centro y, amplitud, desfase en la textura, muestras por px */
uniform vec4 uE[2]; /* vivo 0..1, latido, fase, base y */
uniform vec3 uC[2], uM[2]; uniform vec3 uG[2]; /* golpe bajo la aguja, golpes por px, golpes por barra */ uniform vec3 uTinta, uCrema, uAnillo; uniform float uAn;
vec4 son(int d, float x){ float s=(uD[d].z+(x-uAg)*uD[d].w)/${N}.; return s<0.||s>1.?vec4(0):texture(uT,vec2(s,(float(d)+.5)/2.)); }
float azar(vec2 p){ p=fract(p*vec2(123.34,456.21)); p+=dot(p,p+45.32); return fract(p.x*p.y); }
float ruido(vec2 p){ vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f); return mix(mix(azar(i),azar(i+vec2(1,0)),f.x),mix(azar(i+vec2(0,1)),azar(i+vec2(1,1)),f.x),f.y); }
float costura(float x){ return uSe+uOla*(sin(x*.011+uTi*1.6)*.6+sin(x*.027-uTi*2.3)*.3+(ruido(vec2(x*.02,uTi*.7))-.5)*.9); }
`;
  const lleno = `#version 300 es
void main(){ vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2); gl_Position=vec4(p*2.-1.,0,1); }`;

  /* Las tres ondas leen lo mismo: r = bajos, g = voces, b = brillos. Los bajos llevan el color de la
     canción, las voces uno vecino y los brillos van en crema. Lo que ya pasó por la aguja se apaga. */

  /* Bloques: cada barra es un cuarto de golpe, con los bajos abajo, las voces en medio y los brillos arriba. */
  const bloques = cuerpo + `out vec4 o;
float caja(vec2 p, vec2 c, vec2 m, float r){ vec2 q=abs(p-c)-m+r; return length(max(q,0.))+min(max(q.x,q.y),0.)-r; }
void main(){
  vec2 p=vec2(gl_FragCoord.x,uR.y*uK-gl_FragCoord.y)/uK; int d=p.y>uSe?1:0; vec3 g=uG[d], col=uTinta; float viv=mix(.45,1.,uE[d].x);
  float k=floor((g.x+(p.x-uAg)*g.y)/g.z), an=g.z/g.y, cx=uAg+((k+.5)*g.z-g.x)/g.y; vec3 e=vec3(0);
  for(int j=0;j<10;j++) e=max(e,son(d,cx+(float(j)/9.-.5)*an*.92).rgb);
  bool fuerte=abs(fract(k*g.z+.001))<.01; float en=step(abs(p.x-uAg+0.),1e4)*(1.-smoothstep(0.,an*.5,abs(cx-uAg)-an*.02)), pasado=step(cx,uAg-an*.5);
  e=pow(e,vec3(1.9,1.7,1.5))*1.12; float H=uD[d].y*1.80, base=uD[d].x+uD[d].y*.94, w=max(an*.39,1.5), r=min(w,3.5), salto=1.+.10*uE[d].y*en;
  vec3 alto=e*vec3(.50,.31,.17)*H*salto; alto.x=max(alto.x,3.); alto*=step(2.,alto);
  float y1=base-alto.x-2., y2=y1-(alto.y>0.?alto.y+2.:0.), luz=en*(.35+.45*uE[d].y), izqd=smoothstep(uIz+20.,uIz+60.,p.x);
  float y0=p.y>y1+1.?base:p.y>y2+1.?y1:y2, h=p.y>y1+1.?alto.x:p.y>y2+1.?alto.y:alto.z; vec3 c=p.y>y1+1.?uC[d]:p.y>y2+1.?uM[d]:uCrema;
  c=mix(c,uCrema,luz); c=mix(c,mix(uTinta,c,.34),pasado); c=mix(c,mix(uTinta,c,.80),fuerte||en>.5?0.:1.);
  if(h>0.) col=mix(col,mix(uTinta,c,viv),smoothstep(.6,-.6,caja(p,vec2(cx,y0-h*.5),vec2(w,h*.5),min(r,h*.5)))*izqd);
  if(uAn>0.){ float q=length(p-vec2(uAg,mix(uD[0].x,uD[1].x,uCr))); col=mix(col,uAnillo,(1.-uAn)*.55*exp(-pow((q-uAn*uR.x*.55)/20.,2.))); }
  o=vec4(col,1);
}`;

  /* Capas: la onda llena y nítida, los tres sonidos uno sobre otro. */
  const capas = cuerpo + `out vec4 o;
void main(){
  vec2 p=vec2(gl_FragCoord.x,uR.y*uK-gl_FragCoord.y)/uK; int d=p.y>uSe+(uOla>0.?costura(p.x)-uSe:0.)?1:0; float viv=mix(.45,1.,uE[d].x), px=1./uK; vec3 e=vec3(0), col=uTinta;
  for(int j=-1;j<=1;j++) e=max(e,son(d,p.x+float(j)*.4*px).rgb);
  float cerca=exp(-abs(p.x-uAg)/26.); e=pow(e,vec3(1.3,1.15,1.1))*(1.+cerca*.16*uE[d].y);
  float dy=abs(p.y-uD[d].x), A=uD[d].y; vec3 h=max(e*vec3(1.,.70,.40)*A,vec3(1.2,0.,0.)); vec3 tono[3]=vec3[3](uC[d],uM[d],uCrema);
  float pas=smoothstep(.7,-.7,p.x-uAg);
  for(int f=0;f<3;f++){ vec3 c=mix(tono[f],uCrema,cerca*(.18+.35*uE[d].y)); c=mix(c,mix(uTinta,c,.36),pas);
    float s=dy-h[f]; col=mix(col,mix(uTinta,c,viv),smoothstep(.7,-.7,s)); if(f<2) col=mix(col,uTinta,.55*smoothstep(1.6,.6,abs(dy-h[f+1]-1.))*step(h[f+1]+1.,h[f])*step(2.,h[f+1])); }
  if(uAn>0.){ float q=length(p-vec2(uAg,mix(uD[0].x,uD[1].x,uCr))); col=mix(col,uAnillo,(1.-uAn)*.55*exp(-pow((q-uAn*uR.x*.55)/20.,2.))); }
  o=vec4(col,1);
}`;
  const cieloF = cuerpo + `out vec4 o; void main(){ vec2 p=vec2(gl_FragCoord.x,uR.y*uK-gl_FragCoord.y)/uK; vec3 c=uTinta;
  for(int d=0;d<2;d++){ float y=(p.y-uD[d].x)/(uD[d].y*1.9), x=(p.x-uAg)/(uR.x*.42); c+=uC[d]*exp(-(x*x+y*y)*1.6)*(.05+.13*uE[d].x+.07*uE[d].y*uE[d].x); }
  c+=(azar(p+fract(uTi))-.5)*.018; o=vec4(c,1); }`;

  /* Polvo de luz: cada sonido son partículas; al pasar la aguja se sueltan. */
  const CAPAS = 16, SLOTS = 3072;
  const polvoV = cuerpo + `uniform int uDk; uniform ivec2 uI; out vec4 vC; out float vF;
float h1(ivec2 p,float s){ uvec2 q=uvec2(p)*uvec2(1597334673u,3812015801u)+uint(s*977.); uint n=(q.x^q.y)*1597334673u; n^=n>>15; n*=2246822519u; n^=n>>13; return float(n&0xffffffu)/16777215.; }
void main(){
  int d=uDk, slot=gl_VertexID%${SLOTS}, capa=gl_VertexID/${SLOTS}, i0=d==0?uI.x:uI.y, m=i0%${SLOTS}; if(m<0)m+=${SLOTS};
  int k=i0+((slot-m+${SLOTS})%${SLOTS}); ivec2 id=ivec2(k+d*70001,capa);
  float a=h1(id,1.), b=h1(id,2.), c=h1(id,3.), rel=float(k-i0)-${ANTES}.+floor(uD[d].z)*0.;
  float x0=uAg+(rel-(uD[d].z-${ANTES}.)+(a-.5)*2.)/uD[d].w; vec4 s=son(d,x0);
  int f=capa<6?0:capa<12?1:2; float e=f==0?pow(s.r,1.25):f==1?pow(s.g,1.15)*.76:pow(s.b,1.1)*.95, dir=b*2.-1.;
  /* Se juntan hacia el borde, para que el dibujo de cada golpe se lea; los brillos van en la punta. */
  dir=sign(dir)*(f==2?.62+.38*abs(dir):pow(abs(dir),f==0?.42:.6)); bool gra=f==0;
  float edad=max(0.,(uAg-x0)/105.), y=uD[d].x+dir*(e*uD[d].y+1.5), x=x0;
  float w=edad*edad*7.+edad*5.; vec2 q=vec2(x0*.008+c*3.,y*.018+uTi*.22);
  x+=uCal*(ruido(q)-.5)*w*3.4; y+=uCal*((ruido(q.yx+7.)-.5)*w*3.6-edad*edad*2.2*c);
  float golpe=uE[d].y*exp(-abs(x0-uAg)/46.); y+=dir*golpe*uD[d].y*.22;
  float pasa=0.; if(uE[d].x<.999&&uE[1-d].x<.999){ float f=1.-uE[d].x; pasa=smoothstep(c*.82,c*.82+.18,f)*step(.35,b*.6+a*.4); float des=uD[1-d].x-uD[d].x; y+=des*pasa; x+=sin(pasa*3.1416)*(a-.35)*150.; }
  float cerca=exp(-abs(x0-uAg)/20.), viv=mix(.36,1.,uE[d].x);
  float pres=smoothstep(.02,.10,e+.03)*smoothstep(uIz-10.,uIz+50.,x)*exp(-edad*.52)*(rel<-900.?0.:1.);
  vec3 col=mix(uC[d],uC[1-d],pasa); col=f==0?mix(col,uCrema,.12):f==1?uM[d]:uCrema; col=mix(col,uCrema,cerca*.5);
  if(uAn>0.){ float r=length(vec2(x-uAg,y-uD[d].x)); float g=(1.-uAn)*exp(-pow((r-uAn*uR.x*.55)/30.,2.)); col=mix(col,uAnillo*1.6,g); pres*=1.+g*2.; y+=g*18.*sign(dir); }
  vC=vec4(col,pres*viv*(f==0?.50:f==1?.46:.62)*(1.+.35*cerca)); float t=(f==0?2.1:f==1?1.6:1.15)+c*.8+cerca*1.1+min(edad,3.)*.7; vF=t;
  gl_Position=vec4(x/uR.x*2.-1.,1.-y/uR.y*2.,0,1); gl_PointSize=t*uK*1.75;
}`;
  const polvoF = cuerpo + `in vec4 vC; in float vF; out vec4 o; void main(){ float r=length(gl_PointCoord-.5)*2.; float a=exp(-r*r*3.4)-.034; if(a<=0.)discard; o=vec4(vC.rgb*vC.a*a,0); }`;

  let gl, tex, P = {}, modo = null, K = 1;
  const datos = new WeakMap(), fila = new Uint8Array(N * 4);
  const nombres = ['uT', 'uR', 'uS', 'uK', 'uTi', 'uAg', 'uIz', 'uCr', 'uSe', 'uOla', 'uCal', 'uGolpe', 'uD', 'uE', 'uC', 'uM', 'uG', 'uTinta', 'uCrema', 'uAnillo', 'uAn', 'uDk', 'uI'];
  function programa(v, f) {
    const p = gl.createProgram();
    for (const [t, s] of [[gl.VERTEX_SHADER, v], [gl.FRAGMENT_SHADER, f]]) {
      const h = gl.createShader(t); gl.shaderSource(h, s); gl.compileShader(h);
      if (!gl.getShaderParameter(h, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(h));
      gl.attachShader(p, h);
    }
    gl.linkProgram(p); if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
    return { p, u: Object.fromEntries(nombres.map(n => [n, gl.getUniformLocation(p, n)])) };
  }
  /** Las tres franjas intercaladas, con aire antes y después. */
  function preparar(o) {
    const n = o.bajos.length, r = new Uint8Array((n + ANTES + N) * 4);
    for (let i = 0; i < n; i++) { const j = (i + ANTES) * 4; r[j] = o.bajos[i]; r[j + 1] = o.voces[i]; r[j + 2] = o.brillos[i]; }
    return r;
  }
  function iniciar(lienzo) {
    gl = lienzo.getContext('webgl2', { alpha: false, antialias: true, powerPreference: 'high-performance' });
    if (!gl) return false;
    tex = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, N, 2, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    gl.bindVertexArray(gl.createVertexArray());
    return true;
  }
  const crear = {
    bloques: () => ({ a: programa(lleno, bloques) }),
    capas: () => ({ a: programa(lleno, capas) }),
    polvo: () => ({ f: programa(lleno, cieloF), a: programa(polvoV, polvoF) }),
  };
  const hex = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) / 255);
  function pintar(q) {
    const c = gl.canvas, k = Math.min(devicePixelRatio || 1, 2), w = Math.round(q.W * k), h = Math.round(q.H * k);
    if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
    K = k; gl.viewport(0, 0, w, h);
    const I = [0, 0], uD = [], uE = [], uG = [];
    q.decks.forEach((d, i) => {
      let z = ANTES, por = 1, ini = 0;
      if (d.onda) {
        let r = datos.get(d.onda); if (!r) datos.set(d.onda, r = preparar(d.onda));
        const m = d.seg * d.onda.hz; ini = Math.floor(m); z = m - ini + ANTES + .5; por = d.onda.hz / d.pps * d.vel;
        const a = Math.max(0, Math.min(r.length / 4 - N, ini)); fila.set(r.subarray(a * 4, (a + N) * 4)); if (ini < 0) z += ini;
      } else fila.fill(0);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, i, N, 1, gl.RGBA, gl.UNSIGNED_BYTE, fila);
      I[i] = Math.max(0, ini); uD.push(d.cy, d.amp, z, por); uE.push(d.vivo, d.late, d.fase, 0);
      // Barras de un cuarto de golpe; en ritmos muy lentos o muy rápidos, la mitad o el doble.
      const gpx = d.golpesPx || .02; let q = .25; while (q / gpx > 21) q /= 2; while (q / gpx < 9) q *= 2; uG.push(d.golpe || 0, gpx, q);
    });
    const pr = P[modo] ??= crear[modo]();
    const usar = x => {
      const u = x.u; gl.useProgram(x.p); gl.uniform2f(u.uR, q.W, q.H); gl.uniform1f(u.uK, K); gl.uniform1f(u.uTi, q.t % 600);
      gl.uniform1f(u.uAg, q.aguja); gl.uniform1f(u.uIz, q.izq); gl.uniform1f(u.uCr, q.cruce); gl.uniform1f(u.uSe, q.costura); gl.uniform1f(u.uOla, q.ola); gl.uniform1f(u.uCal, q.calma ? 0 : 1);
      gl.uniform4fv(u.uD, uD); gl.uniform4fv(u.uE, uE); gl.uniform3fv(u.uG, uG); gl.uniform3fv(u.uM, [...hex('#ff5a5f'), ...hex('#7cc4ff')]); gl.uniform3fv(u.uC, [...hex('#ffb829'), ...hex('#19b8a6')]); gl.uniform3fv(u.uTinta, hex(q.tinta)); gl.uniform3fv(u.uCrema, hex('#fff1db'));
      gl.uniform3fv(u.uAnillo, hex(q.anillo?.color ?? '#ffffff')); gl.uniform1f(u.uAn, q.anillo?.p ?? 0); gl.uniform2i(u.uI, I[0], I[1]);
    };
    gl.disable(gl.BLEND); gl.disable(gl.DEPTH_TEST);
    if (pr.f) { usar(pr.f); gl.drawArrays(gl.TRIANGLES, 0, 3); }
    usar(pr.a);
    if (modo !== 'polvo') gl.drawArrays(gl.TRIANGLES, 0, 3);
    else {
      gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE);
      for (const i of [0, 1]) if (q.decks[i].onda) { gl.uniform1i(pr.a.u.uDk, i); gl.drawArrays(gl.POINTS, 0, SLOTS * CAPAS); }
    }
  }
  return {
    MODOS, get modo() { return modo; }, pintar,
    /** Cambia de pista. Devuelve el modo que quedó: null = dibujo plano. */
    poner(m, lienzo) {
      modo = null;
      if (MODOS.includes(m)) try { if (gl || iniciar(lienzo)) { P[m] ??= crear[m](); modo = m; } } catch (e) { console.error('Pista', m, e); }
      if (lienzo.id === "gl") document.body.dataset.pista = modo ?? "plana"; return modo;
    },
  };
};
const ESCENA = crearEscena();
