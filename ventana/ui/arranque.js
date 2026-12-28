// El logo al abrir: empieza como una onda de sonido y se va formando el nombre.
// Un toque o una tecla lo salta.
(() => {
const tapa=document.getElementById('arranque'), s2=tapa.querySelector('svg'); let vivo=true;
if(matchMedia('(prefers-reduced-motion: reduce)').matches){ tapa.remove(); return; }
const quitar=()=>{ if(!vivo)return; vivo=false; tapa.animate([{opacity:1},{opacity:0}],{duration:320,easing:'cubic-bezier(.23,1,.32,1)'}).onfinish=()=>tapa.remove(); };
const G={"letras": [{"d": "M109 0H591V-475H1126Q1397 -475 1525 -589Q1653 -702 1653 -908Q1653 -1116 1532 -1233Q1411 -1350 1154 -1350H109ZM1158 0H1693L1211 -636L727 -629ZM591 -767V-1034H1006Q1094 -1034 1132 -1001Q1170 -969 1170 -899Q1170 -832 1133 -799Q1096 -767 1006 -767Z", "x": 0, "w": 1760}, {"d": "M2990 0H3357V-1179H2882V-197ZM2328 -1179H1852V-580Q1852 -291 1984 -140Q2115 10 2390 10Q2749 10 2933 -186Q3117 -382 3117 -527L2885 -635Q2885 -487 2786 -396Q2686 -306 2556 -306Q2439 -306 2384 -370Q2328 -434 2328 -612Z", "x": 1760, "w": 1730}, {"d": "M3599 0H4075V-1013L3971 -1179H3599ZM4517 0H4993V-652Q4993 -892 4871 -1040Q4748 -1189 4467 -1189Q4211 -1189 4003 -1008Q3795 -827 3795 -653L4070 -582Q4070 -717 4143 -795Q4215 -873 4323 -873Q4420 -873 4469 -810Q4517 -747 4517 -604ZM5430 0H5906V-652Q5906 -891 5787 -1040Q5667 -1189 5387 -1189Q5130 -1189 4922 -1004Q4715 -819 4715 -653L4991 -582Q4991 -717 5063 -795Q5135 -873 5242 -873Q5340 -873 5385 -810Q5430 -747 5430 -604Z", "x": 3490, "w": 2556}, {"d": "M6155 0H6603L6631 -167V-1570H6155ZM7114 8Q7405 8 7571 -148Q7736 -305 7736 -593Q7736 -881 7571 -1035Q7405 -1189 7114 -1189Q6834 -1189 6630 -1077Q6426 -965 6426 -866L6630 -666Q6630 -746 6731 -810Q6832 -873 6959 -873Q7100 -873 7177 -809Q7253 -745 7253 -590Q7253 -433 7177 -370Q7100 -306 6959 -306Q6832 -306 6731 -370Q6630 -434 6630 -516L6426 -313Q6426 -215 6630 -103Q6834 8 7114 8Z", "x": 6046, "w": 1766}, {"d": "M7953 0H8430V-1179H7953ZM7953 -1564V-1277H8430V-1564Z", "x": 7812, "w": 772}], "x": 8662, "w": 1508.88703125, "h": 1178.8179931640625, "g": 365.4335778808594, "alto": 1350}, C={cr:'#fff1db',a:'#ffb829',b:'#19b8a6'};
const lim=(x,a=0,b=1)=>Math.min(b,Math.max(a,x)), tramo=(t,a,d)=>lim((t-a)/d), sale=x=>1-Math.pow(1-x,4), va=x=>x<.5?8*x**4:1-Math.pow(-2*x+2,4)/2;
const resorte=(x,z=5.2,w=11)=>x<=0?0:x>=1.6?1:1-Math.exp(-z*x)*Math.cos(w*x);
const AN=G.x+G.w, y0=-G.h+G.g/2, y1=-G.g/2, m=G.x+G.w/2;
const curva=(a,b)=>`M${G.x} ${a}H${G.x+G.w*.1}C${m} ${a} ${m} ${b} ${G.x+G.w*.9} ${b}H${G.x+G.w}`;
const baja=curva(y0,y1), sube=curva(y1,y0);
const vb=`0 ${-G.alto-40} ${AN} ${G.alto+80}`;
const equis=id=>`<mask id="${id}" maskUnits="userSpaceOnUse" x="${G.x-400}" y="${-G.h-400}" width="${G.w+800}" height="${G.h+800}"><path d="M${G.x-400} ${-G.h-400}h${G.w+800}v${G.h+800}h-${G.w+800}z" fill="#fff"/><path class="s" d="${sube}" pathLength="1" fill="none" stroke="#000" stroke-width="${G.g*1.4}"/></mask><g mask="url(#${id})"><path class="ba" d="${baja}" pathLength="1" fill="none" stroke="${C.a}" stroke-width="${G.g}"/></g><path class="s su" d="${sube}" pathLength="1" fill="none" stroke="${C.b}" stroke-width="${G.g}"/>`;

const Q=84; s2.setAttribute('viewBox',vb);
s2.innerHTML=`<defs><g id="pal">${G.letras.map(l=>`<path d="${l.d}" fill="${C.cr}"/>`).join('')}${equis('k2')}</g>${Array.from({length:Q},(_,i)=>`<clipPath id="q${i}"><rect x="${i*AN/Q}" y="${-G.alto-60}" width="${AN/Q+24}" height="${G.alto+120}"/></clipPath>`).join('')}</defs>${Array.from({length:Q},(_,i)=>`<g class="col"><rect class="bar" x="${(i+.18)*AN/Q}" width="${AN/Q*.64}" y="${-G.alto}" height="${G.alto}" rx="${AN/Q*.3}"/><g class="tro"><use href="#pal" clip-path="url(#q${i})"/></g></g>`).join('')}`;
const col=[...s2.querySelectorAll('.col')].map(g=>({b:g.firstChild,t:g.lastChild})), med=-G.alto/2;
const mez=(p)=>{const h=(a,b)=>[1,3,5].map(i=>parseInt(a.slice(i,i+2),16)*(1-p)+parseInt(b.slice(i,i+2),16)*p|0);return `rgb(${h(C.a,C.b)})`};
function dos(t){
  col.forEach((c,i)=>{
    const u=i/(Q-1), lejos=Math.abs(u-.5)*2, ini=1.25+lejos*.55, r=resorte(tramo(t,ini,1.1)*1.1), pas=tramo(t,ini,.28);
    const son=(.16+.84*Math.abs(Math.sin(u*9+t*5.2)*Math.sin(u*23-t*7.1)))*(1-.55*lejos)*sale(tramo(t,.05+lejos*.25,.5));
    const lat=t>3.2?.10*Math.exp(-(((t-3.2)%.625)/.625)*5)*Math.exp(-Math.pow((u-((t-3.2)%.625)/.625)*3.2,2)):0;
    const k=son*(1-pas)+(.25+.75*r)*pas+lat;
    c.b.setAttribute('transform',`translate(0 ${med}) scale(1 ${Math.max(.02,son)}) translate(0 ${-med})`); c.b.setAttribute('fill',mez(u)); c.b.style.opacity=1-pas;
    c.t.setAttribute('transform',`translate(0 ${med}) scale(1 ${Math.max(.02,k)}) translate(0 ${-med})`); c.t.style.opacity=pas;
  });
}


addEventListener('pointerdown',quitar,{once:true}); addEventListener('keydown',quitar,{once:true});
let t0=0; (function c(a){ if(!tapa.isConnected)return; requestAnimationFrame(c); t0||=a; const t=(a-t0)/1000; dos(t); if(t>3.9)quitar(); })(performance.now());
})();
