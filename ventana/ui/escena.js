'use strict';
/* Las pistas en 3D/luz (WebGL2). app.js calcula posiciones y tiempos; aquí solo se dibuja.
   Si el equipo no tiene WebGL2, app.js sigue con el dibujo plano de siempre. */
const ESCENA = (() => {
  const N = 2048, ANTES = 512, MODOS = ['barras', 'laca', 'relieve', 'polvo'];
  const cuerpo = `#version 300 es
precision highp float; precision highp int; precision highp sampler2D;
uniform sampler2D uT; uniform vec2 uR; uniform float uS, uK, uTi, uAg, uIz, uCr, uSe, uOla, uCal, uGolpe;
uniform vec4 uD[2]; /* centro y, amplitud, desfase en la textura, muestras por px */
uniform vec4 uE[2]; /* vivo 0..1, latido, fase, base y */
uniform vec3 uC[2]; uniform vec3 uTinta, uCrema, uAnillo; uniform float uAn;
vec4 son(int d, float x){ float s=(uD[d].z+(x-uAg)*uD[d].w)/${N}.; return s<0.||s>1.?vec4(0):texture(uT,vec2(s,(float(d)+.5)/2.)); }
float azar(vec2 p){ p=fract(p*vec2(123.34,456.21)); p+=dot(p,p+45.32); return fract(p.x*p.y); }
float ruido(vec2 p){ vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f); return mix(mix(azar(i),azar(i+vec2(1,0)),f.x),mix(azar(i+vec2(0,1)),azar(i+vec2(1,1)),f.x),f.y); }
float costura(float x){ return uSe+uOla*(sin(x*.011+uTi*1.6)*.6+sin(x*.027-uTi*2.3)*.3+(ruido(vec2(x*.02,uTi*.7))-.5)*.9); }
`;
  const lleno = `#version 300 es
void main(){ vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2); gl_Position=vec4(p*2.-1.,0,1); }`;

  /* 1. Laca: pintura gruesa y brillante. La onda es un relieve con luz de estudio. */
  const laca = cuerpo + `out vec4 o;
float bulto(int d, vec2 p, float cual){
  vec4 s=son(d,p.x); float ant=smoothstep(10.,-260.,p.x-uAg);
  float a=(cual<.5?s.b:s.a*.62)*uD[d].y*mix(1.,.55,ant)*(1.+.10*uE[d].y*exp(-abs(p.x-uAg)/90.))+(cual<.5?2.2:0.);
  float bor=smoothstep(uIz-6.,uIz+46.,p.x); a*=bor; if(a<.6) return 0.;
  float y=(p.y-uD[d].x)/a; float g=min(a,26.); return sqrt(max(0.,1.-y*y))*g;
}
float alto(vec2 p){
  float se=costura(p.x); int d=p.y>se?1:0; float h=bulto(d,p,0.);
  h=max(h, bulto(d,p,1.)*1.25);
  float dx=(p.y-se); h+=exp(-dx*dx/60.)*(3.+uOla*.55);
  float r=abs(p.x-uAg), v=uE[d].z*340.; h+=uCal*sin((r-v)*.16)*exp(-abs(r-v)/16.)*exp(-uE[d].z*3.2)*2.4*uE[d].x;
  h+=(ruido(p*vec2(.013,.03)+uTi*.05)-.5)*5.;
  return h;
}
void main(){
  vec2 p=vec2(gl_FragCoord.x,uR.y*uK-gl_FragCoord.y)/uK; float e=1.1;
  float se=costura(p.x); int d=p.y>se?1:0;
  float h=alto(p), hx=alto(p+vec2(e,0))-alto(p-vec2(e,0)), hy=alto(p+vec2(0,e))-alto(p-vec2(0,e));
  vec3 n=normalize(vec3(-hx/(2.*e),-hy/(2.*e),1.15));
  vec3 L=normalize(vec3(-.45,-.75,.62)), V=vec3(0,0,1), M=normalize(L+V), r=reflect(-V,n);
  vec3 c=mix(mix(uC[d],uTinta,.38),uC[d],uE[d].x);
  float b0=bulto(d,p,0.), b1=bulto(d,p,1.);
  float som=smoothstep(0.,16.,max(bulto(d,p+vec2(-7,-10),0.),0.));
  vec3 base=c*(1.-.34*som*(1.-smoothstep(0.,2.,b0)));
  vec3 negro=mix(uTinta*.55,uTinta*1.3,clamp(n.y*-.5+.5,0.,1.));
  float ant=smoothstep(6.,-6.,p.x-uAg);
  vec3 onda=mix(negro,mix(uTinta,c,.42),ant*.75);
  vec3 col=mix(base,onda,smoothstep(.0,3.,b0));
  vec3 nucleo=mix(c*1.12+.05,uCrema,.25+.5*uE[d].y*exp(-abs(p.x-uAg)/120.));
  col=mix(col,mix(nucleo,c*.75,ant*.7),smoothstep(.0,2.5,b1));
  float dif=max(dot(n,L),0.), esp=pow(max(dot(n,M),0.),90.);
  float caja=smoothstep(.36,.42,-r.y)*smoothstep(.80,.70,-r.y)*smoothstep(-.75,-.5,-abs(r.x)); /* reflejo de una ventana */
  float en=smoothstep(.5,4.,b0);
  col*=mix(.80,.76,1.-en)+mix(.38,.18,en)*dif;
  col+=vec3(1,.97,.9)*(esp*mix(.35,.95,en)+caja*mix(.05,.34,en));
  col+=c*pow(1.-n.z,2.)*.55*en;
  float ex=abs(p.y-se); col+=vec3(1,.97,.9)*exp(-ex*ex/3.)*.10*(1.+uOla*.12);
  float an=length(p-vec2(uAg,mix(uD[0].x,uD[1].x,uCr))); col=mix(col,uAnillo,uAn>0.?(1.-uAn)*.75*exp(-pow((an-uAn*uR.x*.55)/22.,2.)):0.);
  col+=(azar(p+fract(uTi))-.5)*.012; o=vec4(col,1);
}`;

  /* Barras: cápsulas de luz sobre fondo oscuro, con su reflejo. Limpia y fácil de leer. */
  const barras = cuerpo + `uniform ivec2 uI; out vec4 o;
/* Altura de una barra. La música de hoy viene pareja de volumen: se resalta el golpe. */
float nivel(int d, float k, float S, int i0){
  float m=0.,g=0.; for(int j=0;j<4;j++){ float s=(k*S+float(j)+.5-float(i0%int(S))+${ANTES}.)/${N}.; if(s<0.||s>1.) continue; vec4 t=texture(uT,vec2(s,(float(d)+.5)/2.)); m=max(m,t.r); g=max(g,t.a); }
  return clamp(.10*m+.32*m*m*m+.62*pow(g,1.7),0.,1.);
}
void main(){
  vec2 p=vec2(gl_FragCoord.x,uR.y*uK-gl_FragCoord.y)/uK; int d=p.y>uSe?1:0; float viv=uE[d].x; vec3 c=uC[d];
  vec3 col=uTinta*.62;
  for(int q=0;q<2;q++){ float y=(p.y-uD[q].x)/(uD[q].y*1.7), x=(p.x-uAg)/(uR.x*.36); col+=uC[q]*exp(-(x*x+y*y)*1.5)*(.05+.15*uE[q].x+.10*uE[q].y*uE[q].x); }
  const float S=4.; int i0=d==0?uI.x:uI.y; float por=uD[d].w, paso=S/por, frac=uD[d].z-${ANTES}.-.5;
  float m=(p.x-uAg)*por+frac+float(i0%int(S)), k=floor(m/S), cx=uAg+((k+.5)*S-float(i0%int(S))-frac)/por;
  float suelo=uD[d].x+uD[d].y*.42, alto=uD[d].y*1.34, an=paso*.31, luz=0., llena=0., refl=0.;
  for(float j=-1.;j<=1.;j++){
    float x=cx+j*paso, cerca=exp(-pow((x-uAg)/34.,2.)), h=nivel(d,k+j,S,i0)*alto;
    h=max(h*(1.+cerca*(.10+.20*uE[d].y)),an*1.2)*smoothstep(uIz-10.,uIz+50.,x); if(h<.5) continue;
    float y=p.y-suelo, w=an*(1.+.28*cerca); vec2 q=vec2(p.x-x, y+clamp(-y,w,max(h-w,w)));
    float s=length(q)-w; llena=max(llena,smoothstep(.6,-.6,s)); luz+=exp(-max(s,0.)*.17)*(.05+.22*cerca);
    float yr=(p.y-suelo-5.)*2.4; vec2 r=vec2(p.x-x, yr-clamp(yr,w,max(h-w,w))); refl=max(refl,smoothstep(1.2,-1.2,length(r)-w)*step(suelo+4.,p.y)*exp(-(p.y-suelo-5.)/(uD[d].y*.26)));
  }
  float ant=smoothstep(3.,-3.,p.x-uAg), cerca=exp(-pow((p.x-uAg)/44.,2.)), sub=clamp((suelo-p.y)/alto,0.,1.);
  vec3 b=mix(c*.72,mix(c,uCrema,.55),smoothstep(.05,.95,sub)); b=mix(b,uCrema,cerca*(.45+.45*uE[d].y));
  b=mix(b,mix(uTinta,c,.40),ant*(1.-cerca*.7)); float f=mix(.50,1.,viv);
  col+=c*luz*f*mix(1.,.35,ant); col=mix(col,b*f+uTinta*(1.-f)*.6,llena); col+=b*refl*.20*f;
  col*=1.-.55*exp(-abs(p.y-uSe)/1.1)*(1.-step(.5,uOla));
  if(uAn>0.){ float r=length(p-vec2(uAg,mix(uD[0].x,uD[1].x,uCr))); col=mix(col,uAnillo*1.1,(1.-uAn)*.6*exp(-pow((r-uAn*uR.x*.55)/18.,2.))); }
  col+=(azar(p+fract(uTi))-.5)*.014; o=vec4(col,1);
}`;

  /* 2. Relieve: la música como una cordillera que pasa bajo la aguja. */
  const MX = 420, MZ = 46;
  const relieveV = cuerpo + `uniform int uDk; out vec3 vN; out vec4 vP; out float vH; flat out int vD;
float cima(int d,float x,float z){
  vec4 s=son(d,x), t=son(d,x+ (z-.5)*26.);
  float cen=exp(-pow((z-.52)/.16,2.)), lad=exp(-pow((z-.24)/.12,2.))*.72+exp(-pow((z-.80)/.11,2.))*.60;
  float k=uD[d].z+(x-uAg)*uD[d].w; float roca=ruido(vec2(k*.115,z*17.+float(d)*9.));
  float h=s.a*cen*1.05+t.b*lad*(.45+.9*roca)+t.r*.13*roca;
  h*=mix(1.,.34,smoothstep(0.,-300.,x-uAg)); h*=smoothstep(uIz-60.,uIz+60.,x);
  return h*(1.+.16*uE[d].y*exp(-abs(x-uAg)/110.));
}
void main(){
  int d=uDk, fila=gl_VertexID/${2 * (MX + 1)}, j=gl_VertexID%${2 * (MX + 1)}; vD=d;
  float z=1.-float(fila+(j&1))/${MZ}., x=mix(uIz-50.,uR.x*1.25+60.,float(j>>1)/${MX}.);
  float e=3., h=cima(d,x,z), hx=cima(d,x+e,z)-cima(d,x-e,z), hz=cima(d,x,z+.02)-cima(d,x,z-.02);
  float A=uD[d].y*1.55; vN=vec3(-hx*A/(2.*e),1.,-hz*A/(.04*150.)); vH=h; vP=vec4(x,h,z,0);
  float w=1.+z*.42, y=uE[d].w-(z*uD[d].y*.86+h*A)/w;
  float X=uAg+(x-uAg)/w; vP.w=X;
  gl_Position=vec4(X/uR.x*2.-1.,1.-y/uR.y*2.,(z*.45+(d==1?0.:.5))*.98-.0,1.);
}`;
  const relieveF = cuerpo + `in vec3 vN; in vec4 vP; in float vH; flat in int vD; out vec4 o;
void main(){
  vec3 n=normalize(vN), L=normalize(vec3(-.55,.62,-.5)); float z=vP.z, x=vP.x; vec3 c=uC[vD];
  float viv=mix(.72,1.,uE[vD].x), dif=max(dot(n,L),0.), ant=smoothstep(4.,-4.,x-uAg);
  vec3 val=mix(uTinta,c,.10), cum=mix(c,uCrema,smoothstep(.42,.95,vH)*.85);
  vec3 col=mix(val,cum,smoothstep(.015,.42,vH));
  col*=.30+1.05*dif; col+=c*pow(1.-abs(n.y),3.)*.20;
  float fz=z*${MZ}.*.5, l=abs(fract(fz)-.5)/fwidth(fz); col+=cum*(1.-smoothstep(.0,1.3,abs(l-.0)))*0.; 
  float cu=vH*9., lc=abs(fract(cu+.5)-.5)/max(fwidth(cu),1e-4); col+=cum*(1.-smoothstep(.4,1.5,lc))*.42*smoothstep(.04,.12,vH);
  float luz=exp(-abs(x-uAg)/7.)*.9+exp(-abs(x-uAg)/70.)*.42*(.35+uE[vD].y); col+=mix(c,uCrema,.55)*luz*(.35+vH);
  col=mix(col,col*.42+uTinta*.1,ant*.72);
  float r=length(vec2(x-uAg,(z-.5)*260.)); if(uAn>0.) col=mix(col,uAnillo*1.2,(1.-uAn)*exp(-pow((r-uAn*uR.x*.6)/40.,2.)));
  float nie=smoothstep(uR.x*.62,uR.x*1.12,vP.w)*.8+z*.30; col=mix(col,uTinta,clamp(nie,0.,.92));
  col*=viv; vec2 q=vec2(gl_FragCoord.x,uR.y*uK-gl_FragCoord.y)/uK; vec3 fon=uTinta*.72;
  for(int d=0;d<2;d++){ float a=(q.y-uD[d].x)/(uD[d].y*1.9), b=(q.x-uAg)/(uR.x*.42); fon+=uC[d]*exp(-(a*a+b*b)*1.6)*(.05+.13*uE[d].x+.07*uE[d].y*uE[d].x); }
  o=vec4(mix(fon,col,smoothstep(uIz-34.,uIz+70.,x)*smoothstep(.0,.10,vH+.02+(1.-z)*.03)),1);
}`;
  const cieloF = cuerpo + `out vec4 o; void main(){ vec2 p=vec2(gl_FragCoord.x,uR.y*uK-gl_FragCoord.y)/uK; vec3 c=uTinta*.72;
  for(int d=0;d<2;d++){ float y=(p.y-uD[d].x)/(uD[d].y*1.9), x=(p.x-uAg)/(uR.x*.42); c+=uC[d]*exp(-(x*x+y*y)*1.6)*(.05+.13*uE[d].x+.07*uE[d].y*uE[d].x); }
  c+=(azar(p+fract(uTi))-.5)*.018; o=vec4(c,1); }`;

  /* 3. Polvo de luz: cada sonido son partículas; al pasar la aguja se sueltan. */
  const CAPAS = 26, SLOTS = 1536;
  const polvoV = cuerpo + `uniform int uDk; uniform ivec2 uI; out vec4 vC; out float vF;
float h1(ivec2 p,float s){ uvec2 q=uvec2(p)*uvec2(1597334673u,3812015801u)+uint(s*977.); uint n=(q.x^q.y)*1597334673u; n^=n>>15; n*=2246822519u; n^=n>>13; return float(n&0xffffffu)/16777215.; }
void main(){
  int d=uDk, slot=gl_VertexID%${SLOTS}, capa=gl_VertexID/${SLOTS}, i0=d==0?uI.x:uI.y, m=i0%${SLOTS}; if(m<0)m+=${SLOTS};
  int k=i0+((slot-m+${SLOTS})%${SLOTS}); ivec2 id=ivec2(k+d*70001,capa);
  float a=h1(id,1.), b=h1(id,2.), c=h1(id,3.), rel=float(k-i0)-${ANTES}.+floor(uD[d].z)*0.;
  float x0=uAg+(rel-(uD[d].z-${ANTES}.)+(a-.5)*2.)/uD[d].w; vec4 s=son(d,x0);
  bool gra=capa<8; float e=gra?s.a*.74:s.b, dir=b*2.-1.; dir=sign(dir)*pow(abs(dir),gra?.75:.62);
  float edad=max(0.,(uAg-x0)/105.), y=uD[d].x+dir*(e*uD[d].y+1.5), x=x0;
  float w=edad*edad*7.+edad*5.; vec2 q=vec2(x0*.008+c*3.,y*.018+uTi*.22);
  x+=uCal*(ruido(q)-.5)*w*3.4; y+=uCal*((ruido(q.yx+7.)-.5)*w*3.6-edad*edad*2.2*c);
  float golpe=uE[d].y*exp(-abs(x0-uAg)/46.); y+=dir*golpe*uD[d].y*.22;
  float pasa=0.; if(uE[d].x<.999&&uE[1-d].x<.999){ float f=1.-uE[d].x; pasa=smoothstep(c*.82,c*.82+.18,f)*step(.35,b*.6+a*.4); float des=uD[1-d].x-uD[d].x; y+=des*pasa; x+=sin(pasa*3.1416)*(a-.35)*150.; }
  float cerca=exp(-abs(x0-uAg)/20.), viv=mix(.36,1.,uE[d].x);
  float pres=smoothstep(.02,.10,e+.03)*smoothstep(uIz-10.,uIz+50.,x)*exp(-edad*.52)*(rel<-430.?0.:1.);
  vec3 col=mix(uC[d],uC[1-d],pasa); col=gra?mix(col,uCrema,.55):mix(col*(.62+.5*c),uCrema,.10*c); col=mix(col,uCrema,cerca*.8);
  if(uAn>0.){ float r=length(vec2(x-uAg,y-uD[d].x)); float g=(1.-uAn)*exp(-pow((r-uAn*uR.x*.55)/30.,2.)); col=mix(col,uAnillo*1.6,g); pres*=1.+g*2.; y+=g*18.*sign(dir); }
  vC=vec4(col,pres*viv*(gra?.62:.44)*(1.+.35*cerca)); float t=(gra?2.3:1.55)+c*1.1+cerca*1.1+min(edad,3.)*.7; vF=t;
  gl_Position=vec4(x/uR.x*2.-1.,1.-y/uR.y*2.,0,1); gl_PointSize=t*uK*1.75;
}`;
  const polvoF = cuerpo + `in vec4 vC; in float vF; out vec4 o; void main(){ float r=length(gl_PointCoord-.5)*2.; float a=exp(-r*r*3.4)-.034; if(a<=0.)discard; o=vec4(vC.rgb*vC.a*a,0); }`;

  let gl, tex, P = {}, modo = null, K = 1;
  const datos = new WeakMap(), fila = new Uint8Array(N * 4);
  const nombres = ['uT', 'uR', 'uS', 'uK', 'uTi', 'uAg', 'uIz', 'uCr', 'uSe', 'uOla', 'uCal', 'uGolpe', 'uD', 'uE', 'uC', 'uTinta', 'uCrema', 'uAnillo', 'uAn', 'uDk', 'uI'];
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
  /** Onda lista para la gráfica: todo, graves, todo suave, graves suave. */
  function preparar(o) {
    const n = o.todo.length, r = new Uint8Array((n + ANTES + N) * 4);
    const suave = (v, k) => { let q = Float32Array.from(v); for (let z = 0; z < 2; z++) { const w = new Float32Array(n); let s = 0; for (let i = -k; i < n; i++) { if (i + k < n) s += q[i + k]; if (i - k - 1 >= 0) s -= q[i - k - 1]; if (i >= 0) w[i] = s / (2 * k + 1); } q = w; } return q; };
    const a = suave(o.todo, 2), b = suave(o.graves, 2); let ma = 1, mb = 1; for (let i = 0; i < n; i++) { ma = Math.max(ma, a[i]); mb = Math.max(mb, b[i]); }
    for (let i = 0; i < n; i++) { const j = (i + ANTES) * 4; r[j] = o.todo[i]; r[j + 1] = o.graves[i]; r[j + 2] = a[i] / ma * 255; r[j + 3] = b[i] / mb * 255; }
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
    barras: () => ({ a: programa(lleno, barras) }),
    laca: () => ({ a: programa(lleno, laca) }),
    relieve: () => ({ f: programa(lleno, cieloF), a: programa(relieveV, relieveF) }),
    polvo: () => ({ f: programa(lleno, cieloF), a: programa(polvoV, polvoF) }),
  };
  const hex = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) / 255);
  function pintar(q) {
    const c = gl.canvas, k = Math.min(devicePixelRatio || 1, modo === 'laca' ? 1.5 : 2), w = Math.round(q.W * k), h = Math.round(q.H * k);
    if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
    K = k; gl.viewport(0, 0, w, h);
    const I = [0, 0], uD = [], uE = [];
    q.decks.forEach((d, i) => {
      let z = ANTES, por = 1, ini = 0;
      if (d.onda) {
        let r = datos.get(d.onda); if (!r) datos.set(d.onda, r = preparar(d.onda));
        const m = d.seg * d.onda.hz; ini = Math.floor(m); z = m - ini + ANTES + .5; por = d.onda.hz / d.pps * d.vel;
        const a = Math.max(0, Math.min(r.length / 4 - N, ini)); fila.set(r.subarray(a * 4, (a + N) * 4)); if (ini < 0) z += ini;
      } else fila.fill(0);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, i, N, 1, gl.RGBA, gl.UNSIGNED_BYTE, fila);
      I[i] = Math.max(0, ini); uD.push(d.cy, d.amp, z, por); uE.push(d.vivo, d.late, d.fase, d.pie);
    });
    const pr = P[modo] ??= crear[modo]();
    const usar = x => {
      const u = x.u; gl.useProgram(x.p); gl.uniform2f(u.uR, q.W, q.H); gl.uniform1f(u.uK, K); gl.uniform1f(u.uTi, q.t % 600);
      gl.uniform1f(u.uAg, q.aguja); gl.uniform1f(u.uIz, q.izq); gl.uniform1f(u.uCr, q.cruce); gl.uniform1f(u.uSe, q.costura); gl.uniform1f(u.uOla, q.ola); gl.uniform1f(u.uCal, q.calma ? 0 : 1);
      gl.uniform4fv(u.uD, uD); gl.uniform4fv(u.uE, uE); gl.uniform3fv(u.uC, [...hex('#ffb829'), ...hex('#19b8a6')]); gl.uniform3fv(u.uTinta, hex('#0f1c1e')); gl.uniform3fv(u.uCrema, hex('#fff1db'));
      gl.uniform3fv(u.uAnillo, hex(q.anillo?.color ?? '#ffffff')); gl.uniform1f(u.uAn, q.anillo?.p ?? 0); gl.uniform2i(u.uI, I[0], I[1]);
    };
    gl.disable(gl.BLEND); gl.disable(gl.DEPTH_TEST);
    if (pr.f) { usar(pr.f); gl.drawArrays(gl.TRIANGLES, 0, 3); }
    usar(pr.a);
    if (modo === 'laca' || modo === 'barras') gl.drawArrays(gl.TRIANGLES, 0, 3);
    else if (modo === 'relieve') {
      gl.enable(gl.DEPTH_TEST); gl.clear(gl.DEPTH_BUFFER_BIT); const T = 2 * (MX + 1);
      for (const i of [0, 1]) if (q.decks[i].onda) { gl.uniform1i(pr.a.u.uDk, i); for (let f = 0; f < MZ; f++) gl.drawArrays(gl.TRIANGLE_STRIP, f * T, T); }
    } else {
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
      document.body.dataset.pista = modo ?? 'plana'; return modo;
    },
  };
})();
