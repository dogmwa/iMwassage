const $=s=>document.querySelector(s),$$=s=>[...document.querySelectorAll(s)],app=$("#app"),fil=$("#fil"),rows=$("#rows"),racine=document.documentElement;
const ech=s=>String(s).replace(/[&<>"']/g,c=>`&#${c.charCodeAt()};`);
// Réglages gardés dans ce navigateur
let G={langue:"auto",teinte:"blue",photos:true,videos:true,garder:true};try{Object.assign(G,JSON.parse(localStorage.iMwassage||"{}"))}catch{}
const garde=(k,v)=>{G[k]=v;try{localStorage.iMwassage=JSON.stringify(G)}catch{}};
// Couleurs système d'Apple : [clair, sombre]. Le rouge est celui mesuré sur macOS.
const TEINTES={blue:["#0088ff","#0091ff"],purple:["#cb30e0","#db34f2"],pink:["#ff2d55","#ff375f"],red:["#ff5257","#ff5257"],orange:["#ff8d28","#ff9230"],yellow:["#ffcc00","#ffd600"],green:["#34c759","#30d158"],graphite:["#8e8e93","#8e8e93"]};
let T,cur=C[0],tri="tous",tel=false;
const COCHE='<svg viewBox="0 0 24 24"><path d="M4.500 12.500l5 5.500L19.500 6"/></svg>',PERSONNE='<svg viewBox="0 0 40 40"><circle cx="20" cy="15.500" r="7.200"/><path d="M6.500 33c1.500-6.500 7-9 13.500-9s12 2.500 13.500 9a20 20 0 0 1-27 0z"/></svg>';
const av=c=>`<span class="av">${c.num?PERSONNE:ech(c.n.split(" ").map(x=>x[0]).slice(0,2).join(""))}</span>`;

// --- dates, comme dans la liste d'Apple : heure, hier, jour de la semaine, puis date
const ecart=d=>Math.round((new Date().setHours(0,0,0,0)-new Date(d).setHours(0,0,0,0))/864e5),heure=d=>d.toLocaleTimeString(T.loc,{hour:"2-digit",minute:"2-digit"}),maj=s=>s[0].toUpperCase()+s.slice(1);
const quand=(d,fil)=>{const e=ecart(d);return e<1?(fil?T.ajd:heure(d)):e<2?T.hier:e<7?maj(d.toLocaleDateString(T.loc,{weekday:"long"})):d.toLocaleDateString(T.loc,{day:"2-digit",month:"2-digit",year:"numeric"})};

// --- liste
const visibles=c=>G.garder?c.m:c.m.filter(m=>!m.del);
function liste(){const f=$("#cherche").value.trim().toLowerCase();
 $("#liste").innerHTML=C.filter(c=>(tri=="tous"||(tri=="nonlus"?c.nl:c.m.some(m=>m.del)))&&(!f||c.n.toLowerCase().includes(f)||visibles(c).some(m=>m.t.toLowerCase().includes(f)))).map(c=>{const L=visibles(c),d=L.at(-1),x=f&&L.findLast(m=>m.t.toLowerCase().includes(f))||(tri=="supprimes"?c.m.find(m=>m.del):d);return`<button class="conv ${c==cur?"on":""} ${c.nl?"nl":""}" data-c="${c.id}">${av(c)}<span class="tx"><span class="l"><b>${ech(c.n)}</b><time>${quand(x.d)}</time></span><p>${ech(x.t)}</p></span></button>`}).join("")||`<p class="vide">${T.rien}</p>`;
 const n=C.filter(c=>c.nl).length;n?$("#filtre").dataset.n=n:delete $("#filtre").dataset.n}
$("#liste").onclick=e=>{const b=e.target.closest("[data-c]");if(!b)return;const c=C.find(c=>c.id==b.dataset.c);app.classList.add("ouvert");c.nl=0;ouvrir(c)};
$("#cherche").oninput=liste;

// --- conversation
const emo=t=>/^(\p{Extended_Pictographic}|\uFE0F|\u200D){1,6}$/u.test(t);
function ouvrir(c){cur=c;liste();app.classList.toggle("sms",!!c.sms);app.classList.toggle("nuit",c.fond=="aurore");Fond.met(c.fond);const L=visibles(c);
 $("#qui").innerHTML=av(c)+`<span class="verre">${ech(c.n)}<svg viewBox="0 0 7 10"><path d="M1.500 1l4 4-4 4"/></svg></span>`;
 rows.innerHTML=L.map((m,i)=>{const a=L[i-1],z=L[i+1],suite=a&&!m.tete&&a.me==m.me,fin=!z||z.tete||z.me!=m.me;
  return(m.tete?`<div class="date"><b>${quand(m.d,1)}</b> ${heure(m.d)}</div>`:"")+`<div class="row ${m.me?"moi":""} ${suite?"":"neuf"} ${fin?"fin":""}"><div class="b ${emo(m.t)?"emo":""}" data-i="${i}">${emo(m.t)?"":'<i></i><svg aria-hidden="true"><path/></svg>'}${ech(m.t)}</div>${m.del?`<div class="sous"><b>${T.supprime}</b></div>`:""}${m.lu&&fin?`<div class="sous"><b>${T.lu}</b> ${heure(m.d)}</div>`:""}</div>`}).join("");
 formes();fil.scrollTop=1e6;degrade()}
// Contour d'une bulle : coins ronds et queue sous la bulle, relevés sur macOS. k = échelle.
function contour(w,h,moi,fin,k){const r=Math.min(15.6*k,h/2),X=x=>(moi?w-x:x).toFixed(2),Y=y=>y.toFixed(2),A=(x,y)=>`A${r} ${r} 0 0 ${moi?0:1} ${X(x)} ${Y(y)}`,x0=6.2*k,y0=h-r+Math.sqrt(Math.max(0,r*r-(r-x0)**2));
 return`M${X(r)} 0L${X(w-r)} 0${A(w,r)}L${X(w)} ${Y(h-r)}${A(w-r,h)}`+(fin?`L${X(Math.min(16.3*k,w-r))} ${Y(h)}C${X(13.8*k)} ${Y(h+1.5*k)} ${X(11*k)} ${Y(h+4*k)} ${X(7.9*k)} ${Y(h+5.3*k)}C${X(6.5*k)} ${Y(h+5.8*k)} ${X(5.7*k)} ${Y(h+5*k)} ${X(6.3*k)} ${Y(h+4*k)}C${X(7.3*k)} ${Y(h+2.5*k)} ${X(8.9*k)} ${Y(h-.6*k)} ${X(x0)} ${Y(y0)}`:`L${X(r)} ${Y(h)}`)+`${A(0,h-r)}L${X(0)} ${Y(r)}${A(r,0)}Z`}
function formes(){$$("#rows .b:not(.emo)").forEach(b=>{const r=b.parentElement,d=contour(b.offsetWidth,b.offsetHeight,r.matches(".moi"),r.matches(".fin"),tel?1.22:1);b.children[0].style.clipPath=`path("${d}")`;b.querySelector("path").setAttribute("d",d)})}
// Le dégradé des bulles envoyées suit l'écran, pas la bulle
function degrade(){$$("#rows .moi .b").forEach(b=>b.style.setProperty("--y",b.getBoundingClientRect().top|0))}
fil.addEventListener("scroll",degrade,{passive:true});document.fonts?.ready.then(()=>{formes();degrade()});

// --- menus
function menu(x,y,L,ancre){const M=$("#menu");M.innerHTML=L.map((m,i)=>m?`<button role="menuitem" data-n="${i}" class="${m.vu?"vu":""}">${L.some(m=>m&&"vu"in m)?COCHE:""}${ech(m.t)}</button>`:"<hr>").join("");const w=M.offsetWidth,h=M.offsetHeight;M.style.left=Math.max(8,Math.min(innerWidth-w-8,ancre?x-w:x))+"px";M.style.top=Math.max(8,y+h+8>innerHeight?y-h:y)+"px";M.classList.add("on");$("#voile").className="on";
 M.onclick=e=>{const n=e.target.closest("[data-n]")?.dataset.n;if(n==null)return;ferme();L[n].f()}}
function ferme(){$("#menu").classList.remove("on");$("#sheet").classList.remove("on");$("#voile").className=""}
$("#voile").onclick=ferme;$("#voile").oncontextmenu=e=>{e.preventDefault();ferme()};
$("#filtre").onclick=e=>{const r=e.currentTarget.getBoundingClientRect(),t=k=>({t:T[k],vu:tri==k,f(){tri=k;liste()}});menu(tel?r.right:r.left,r.bottom+6,[t("tous"),t("nonlus"),t("supprimes"),null,{t:T.reglages,vu:false,f:reglages}],tel)};
const surBulle=(b,x,y)=>menu(x,y,[{t:T.copier,f:()=>navigator.clipboard?.writeText(visibles(cur)[b.dataset.i].t).catch(()=>{})}]);
rows.oncontextmenu=e=>{const b=e.target.closest(".b");if(b){e.preventDefault();surBulle(b,e.clientX,e.clientY)}};
let appui;rows.onpointerdown=e=>{const b=e.target.closest(".b");if(b&&e.pointerType=="touch")appui=setTimeout(()=>{const r=b.getBoundingClientRect();surBulle(b,r.left,r.bottom+8)},500)};rows.onpointerup=rows.onpointercancel=rows.onpointermove=()=>clearTimeout(appui);

// --- feuilles
function feuille(h){$("#sheet").innerHTML=`<div class="corps">${h}</div><footer><button class="plein" data-ok>${T.ok}</button></footer>`;$("#sheet").classList.add("on");$("#voile").className="on sombre"}
$("#qui").onclick=()=>{const l=(k,t)=>`<button data-fond="${k}" class="${(cur.fond||"")==k?"vu":""}">${t}${COCHE}</button>`;feuille(`<header>${av(cur)}${ech(cur.n)}</header><h3>${T.fonds}</h3><div class="groupe">${l("",T.aucun)}${l("aurore",T.aurore)}</div>`)};
function reglages(){const c=(k,t)=>`<label>${t}<input type="checkbox" data-k="${k}" ${G[k]?"checked":""}></label>`,i=(k,t,p="",y="text")=>`<label>${t}<input data-s="${k}" type="${y}" placeholder="${p}" autocomplete="off"></label>`,s=(k,t,L)=>`<label>${t}<select data-k="${k}">${L.map(([a,b])=>`<option value="${a}" ${G[k]==a?"selected":""}>${b}</option>`).join("")}</select></label>`;
 feuille(`<header>${T.titreReglages}</header><div class="groupe" style="margin-top:16px">${s("langue",T.langue,[["auto",T.auto],["fr","Français"],["en","English"]])}${s("teinte",T.couleur,Object.entries(T.teintes))}</div><h3>${T.messages}</h3><div class="groupe">${c("photos",T.photos)}${c("videos",T.videos)}${c("garder",T.garder)}</div><h3>${T.connexion}</h3><div class="groupe">${c("sso",T.activer)}${i("adresse",T.adresse,"https://id.example.com")}${i("client",T.client)}${i("secret",T.secret,"","password")}${c("mdp",T.motdepasse)}</div><div class="groupe" style="margin-top:20px"><button data-sortir>${T.sortir}</button></div>`)}
$("#sheet").onclick=e=>{const b=e.target.closest("button");if(!b)return;if("ok"in b.dataset)ferme();else if("sortir"in b.dataset){ferme();app.classList.add("login")}else if("fond"in b.dataset){cur.fond=b.dataset.fond;$$("[data-fond]").forEach(x=>x.classList.toggle("vu",x==b));ouvrir(cur)}};
$("#sheet").onchange=e=>{const k=e.target.dataset.k;if(!k)return;garde(k,e.target.type=="checkbox"?e.target.checked:e.target.value);if(k=="langue"){textes();ouvrir(cur);reglages()}if(k=="teinte")theme();if(k=="garder")ouvrir(cur)};
addEventListener("keydown",e=>{if(e.key=="Escape")ferme();if(e.key==","&&(e.metaKey||e.ctrlKey)){e.preventDefault();reglages()}});
$("#retour").onclick=()=>app.classList.remove("ouvert");
const entrer=()=>{app.classList.remove("login");const n=$("#noir");n.style.animation="none";n.offsetWidth;n.style.animation=""};$("#login").onsubmit=e=>{e.preventDefault();$("#p").value="";entrer()};$("#sso").onclick=entrer;

// --- langue, thème, disposition
function textes(){const l=G.langue!="auto"?G.langue:(navigator.language||"en").startsWith("fr")?"fr":"en";T=LANGUES[l];racine.lang=l;$$("[data-t]").forEach(e=>e.textContent=T[e.dataset.t]);$$("[data-p]").forEach(e=>e.placeholder=T[e.dataset.p]);$("#cherche").placeholder=T.chercher;$("#filtre").ariaLabel=T.filtrer;$("#retour").ariaLabel=T.retour}
const nuit=matchMedia("(prefers-color-scheme:dark)");function theme(){racine.dataset.theme=nuit.matches?"dark":"light";racine.style.setProperty("--accent",(TEINTES[G.teinte]||TEINTES.blue)[+nuit.matches])}nuit.onchange=theme;
function taille(){tel=innerWidth<700;app.classList.toggle("tel",tel);formes();degrade()}addEventListener("resize",taille);
Fond.init($("#fond"));textes();theme();taille();ouvrir(cur);
