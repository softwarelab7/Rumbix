// El logo al abrir: dos gotas de pintura chocan y se vuelven la X. Un toque o una tecla lo salta.
(() => {
const tapa=document.getElementById('arranque'), cv=tapa.querySelector('canvas');
const quitar=()=>{ if(!vivo)return; vivo=false; tapa.animate([{opacity:1},{opacity:0}],{duration:320,easing:'cubic-bezier(.23,1,.32,1)'}).onfinish=()=>tapa.remove(); };
let vivo=true;
if(matchMedia('(prefers-reduced-motion: reduce)').matches){ tapa.remove(); return; }
const G={"letras": [{"d": "M109 0H591V-475H1126Q1397 -475 1525 -589Q1653 -702 1653 -908Q1653 -1116 1532 -1233Q1411 -1350 1154 -1350H109ZM1158 0H1693L1211 -636L727 -629ZM591 -767V-1034H1006Q1094 -1034 1132 -1001Q1170 -969 1170 -899Q1170 -832 1133 -799Q1096 -767 1006 -767Z", "x": 0, "w": 1760}, {"d": "M2990 0H3357V-1179H2882V-197ZM2328 -1179H1852V-580Q1852 -291 1984 -140Q2115 10 2390 10Q2749 10 2933 -186Q3117 -382 3117 -527L2885 -635Q2885 -487 2786 -396Q2686 -306 2556 -306Q2439 -306 2384 -370Q2328 -434 2328 -612Z", "x": 1760, "w": 1730}, {"d": "M3599 0H4075V-1013L3971 -1179H3599ZM4517 0H4993V-652Q4993 -892 4871 -1040Q4748 -1189 4467 -1189Q4211 -1189 4003 -1008Q3795 -827 3795 -653L4070 -582Q4070 -717 4143 -795Q4215 -873 4323 -873Q4420 -873 4469 -810Q4517 -747 4517 -604ZM5430 0H5906V-652Q5906 -891 5787 -1040Q5667 -1189 5387 -1189Q5130 -1189 4922 -1004Q4715 -819 4715 -653L4991 -582Q4991 -717 5063 -795Q5135 -873 5242 -873Q5340 -873 5385 -810Q5430 -747 5430 -604Z", "x": 3490, "w": 2556}, {"d": "M6155 0H6603L6631 -167V-1570H6155ZM7114 8Q7405 8 7571 -148Q7736 -305 7736 -593Q7736 -881 7571 -1035Q7405 -1189 7114 -1189Q6834 -1189 6630 -1077Q6426 -965 6426 -866L6630 -666Q6630 -746 6731 -810Q6832 -873 6959 -873Q7100 -873 7177 -809Q7253 -745 7253 -590Q7253 -433 7177 -370Q7100 -306 6959 -306Q6832 -306 6731 -370Q6630 -434 6630 -516L6426 -313Q6426 -215 6630 -103Q6834 8 7114 8Z", "x": 6046, "w": 1766}, {"d": "M7953 0H8430V-1179H7953ZM7953 -1564V-1277H8430V-1564Z", "x": 7812, "w": 772}], "x": 8662, "w": 1508.88703125, "h": 1178.8179931640625, "g": 365.4335778808594, "alto": 1350};
const lim=(x,a=0,b=1)=>Math.min(b,Math.max(a,x)), tramo=(t,a,d)=>lim((t-a)/d), sale=x=>1-Math.pow(1-x,4), va=x=>x<.5?8*x**4:1-Math.pow(-2*x+2,4)/2;
const resorte=(x,z=5.2,w=11)=>x<=0?0:x>=1.6?1:1-Math.exp(-z*x)*Math.cos(w*x);
const AN=G.x+G.w, m=G.x+G.w/2;
const gl=cv.getContext('webgl2',{alpha:false,antialias:false}); let pr,U={},tx,listo=false;
if(gl){
  const V=`#version 300 es
void main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.-1.,0,1);}`;
  const F=`#version 300 es
precision highp float;uniform vec2 uR;uniform float uT,uF,uSep,uL,uE;uniform vec4 uX;uniform vec4 uP;uniform sampler2D uW;out vec4 o;
#define qF clamp(uF,0.,1.)
float seg(vec2 p,vec2 a,vec2 b){vec2 q=p-a,r=b-a;return length(q-r*clamp(dot(q,r)/max(dot(r,r),1e-4),0.,1.));}
/* curva de la X; uF=0 es una gota, uF=1 la curva completa */
vec2 pt(float s,float d){float x=(s-.5)*uX.z,c=smoothstep(.10,.90,s),y=(c-.5)*(uX.w-uP.x)*d;vec2 f=vec2(x,y);vec2 g=vec2(d*-uSep,0.)+vec2((s-.5)*uX.z*.12,0.);return uX.xy+mix(g,f,uF);}
float cur(vec2 p,float d){float m=1e5;vec2 a=pt(0.,d);for(int i=1;i<=18;i++){vec2 b=pt(float(i)/18.,d);m=min(m,seg(p,a,b));a=b;}return m-mix(uP.x*1.05,uP.x*.55,qF)*uE;}
float sm(float a,float b,float k){float h=clamp(.5+.5*(b-a)/k,0.,1.);return mix(b,a,h)-k*h*(1.-h);}
vec2 D(vec2 p){return vec2(cur(p,1.),cur(p,-1.));}
float H(vec2 p){vec2 d=D(p);float k=mix(uP.x*.9,uP.x*.10,qF),R=uP.x*.5*mix(2.,1.,qF);float a=clamp(-d.x/R,0.,1.),b=clamp(-d.y/R,0.,1.);float s=clamp(-sm(d.x,d.y,k)/R,0.,1.);float h=max(sqrt(1.-pow(1.-s,2.)),0.);float enc=sqrt(1.-pow(1.-b,2.));return R*(h+qF*.55*enc*step(d.y,0.)*smoothstep(uP.x*.5,0.,abs(d.x)));}
void main(){vec2 p=vec2(gl_FragCoord.x,uR.y-gl_FragCoord.y);vec2 d=D(p);float k=mix(uP.x*.9,uP.x*.10,qF),s=sm(d.x,d.y,k);
 vec3 am=vec3(1.,.72,.16),tu=vec3(.10,.72,.65),fo=vec3(.039,.075,.082);vec2 c=(p-uX.xy)/uR.x;fo+=(am*exp(-dot(c+vec2(.12,0),c+vec2(.12,0))*22.)+tu*exp(-dot(c-vec2(.12,0),c-vec2(.12,0))*22.))*.07;
 vec2 so=D(p-vec2(10.,16.)*uP.y);fo*=1.-.6*smoothstep(uP.x*.5,-uP.x*.2,min(so.x,so.y))*uE;
 float e=1.2;vec3 n=normalize(vec3(-(H(p+vec2(e,0))-H(p-vec2(e,0)))/(2.*e),-(H(p+vec2(0,e))-H(p-vec2(0,e)))/(2.*e),.9));
 float q=mix(clamp(.5+(d.x-d.y)/(uP.x*1.2),0.,1.),smoothstep(1.5,-1.5,d.y),qF);vec3 b=mix(am,tu,q);
 vec3 L=normalize(vec3(-.45,-.75,.6)),r=reflect(vec3(0,0,-1),n);float df=max(dot(n,L),0.),es=pow(max(dot(n,normalize(L+vec3(0,0,1))),0.),110.);
 float ve=smoothstep(.30,.38,-r.y)*smoothstep(.86,.74,-r.y)*smoothstep(-.8,-.45,-abs(r.x));float ba=exp(-pow((p.x-uL)/(uR.x*.03),2.));
 vec3 col=b*(.42+.72*df)+vec3(1,.97,.9)*(es*.95+ve*.30+ba*.45*n.z)+b*pow(1.-n.z,2.)*.5;
 float co=mix(1.,smoothstep(uP.x*.06,uP.x*.06+1.5,d.y)+step(d.y,0.),qF);
 vec3 z=mix(fo,col,smoothstep(1.,-1.,s)*clamp(co,0.,1.)*step(.01,uE));
 vec4 w=texture(uW,vec2(p.x,p.y)/uR);z=mix(z,vec3(1.,.945,.86)*(.92+ba*.3),w.a);z+=(fract(sin(dot(p,vec2(12.99,78.23))+uT)*43758.5)-.5)*.012;o=vec4(z,1);}`;
  try{pr=gl.createProgram();for(const[t,s]of[[gl.VERTEX_SHADER,V],[gl.FRAGMENT_SHADER,F]]){const h=gl.createShader(t);gl.shaderSource(h,s);gl.compileShader(h);if(!gl.getShaderParameter(h,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(h));gl.attachShader(pr,h)}gl.linkProgram(pr);gl.useProgram(pr);
  for(const n of['uR','uT','uF','uSep','uL','uE','uX','uP','uW'])U[n]=gl.getUniformLocation(pr,n);gl.bindVertexArray(gl.createVertexArray());tx=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,tx);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);listo=true}catch(x){console.error(x)}
}
if(!listo){ tapa.remove(); return; }
const pap=document.createElement('canvas'),pc=pap.getContext('2d'),tr=G.letras.map(l=>new Path2D(l.d));
function tres(t){
  if(!listo)return;const k=Math.min(devicePixelRatio||1,1.5),w=Math.round(cv.clientWidth*k),h=Math.round(cv.clientHeight*k);if(!w)return;
  if(cv.width!==w||cv.height!==h){cv.width=pap.width=w;cv.height=pap.height=h}
  const an=Math.min(w*.78,900*k),e=an/AN,ox=(w-an)/2,oy=h/2+G.alto*e/2-14*k;
  const f=resorte(tramo(t,.86,1.25)*1.25,5.6,9.5),v=va(tramo(t,1.75,.8)),g=2.0-v;
  const cx=(w/2)*(1-v)+(ox+m*e)*v,cy=(h/2-14*k)*(1-v)+(oy-G.h*e/2)*v;
  pc.clearRect(0,0,w,h);pc.fillStyle='#fff';
  G.letras.forEach((l,i)=>{const n=4-i,r=sale(tramo(t,1.95+n*.05,.7));if(r<=0)return;pc.save();pc.globalAlpha=lim(r*1.6);pc.translate(ox+(1-r)*120*e,oy+(1-r)*0);pc.scale(e,e);pc.fill(tr[i]);pc.restore()});
  gl.viewport(0,0,w,h);gl.bindTexture(gl.TEXTURE_2D,tx);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,pap);
  const ap=1-Math.pow(tramo(t,.1,.78),3);
  gl.uniform2f(U.uR,w,h);gl.uniform1f(U.uT,t%10);gl.uniform1f(U.uF,Math.max(0,f));gl.uniform1f(U.uSep,ap*w*.30+G.g*e*.35);gl.uniform1f(U.uE,sale(tramo(t,.05,.35)));
  gl.uniform1f(U.uL,(t>3?((t-3)%2.6)/1.1:-1)*w*1.2-w*.1);gl.uniform4f(U.uX,cx,cy,G.w*e*g,G.h*e*g);gl.uniform4f(U.uP,G.g*e*g,k,0,0);gl.uniform1i(U.uW,0);gl.drawArrays(gl.TRIANGLES,0,3);
}

addEventListener('pointerdown',quitar,{once:true}); addEventListener('keydown',quitar,{once:true});
let t0=0; (function c(a){ if(!tapa.isConnected){ gl.getExtension('WEBGL_lose_context')?.loseContext(); return; } requestAnimationFrame(c); t0||=a; const t=(a-t0)/1000; tres(t); if(t>4.1)quitar(); })(performance.now());
})();
