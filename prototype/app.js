const $=s=>document.querySelector(s),$$=s=>[...document.querySelectorAll(s)],app=$("#app"),fil=$("#fil"),rows=$("#rows"),racine=document.documentElement;
const ech=s=>String(s).replace(/[&<>"']/g,c=>`&#${c.charCodeAt()};`);
// Réglages gardés dans ce navigateur
let G={langue:"auto",teinte:"blue",photos:true,videos:true,garder:true};try{Object.assign(G,JSON.parse(localStorage.iMwassage||"{}"))}catch{}
const garde=(k,v)=>{G[k]=v;try{localStorage.iMwassage=JSON.stringify(G)}catch{}};
// Couleurs système d'Apple : [clair, sombre]. Le rouge est celui mesuré sur macOS.
const TEINTES={blue:["#0088ff","#0091ff","#1e6ef4","#5cb8ff"],purple:["#cb30e0","#db34f2"],pink:["#ff2d55","#ff375f"],red:["#e53539","#ff5257"],orange:["#ff8d28","#ff9230"],yellow:["#ffcc00","#ffd600"],green:["#34c759","#30d158"],graphite:["#8e8e93","#8e8e93"]};
let T,cur=C[0],tri="tous",tel=false;
const COCHE='<svg viewBox="0 0 24 24"><path d="M4.500 12.500l5 5.500L19.500 6"/></svg>',PERSONNE='<svg viewBox="0 0 40 40"><circle cx="20" cy="15.500" r="7.200"/><path d="M6.500 33c1.500-6.500 7-9 13.500-9s12 2.500 13.500 9a20 20 0 0 1-27 0z"/></svg>';
const CHEVRON='<svg class="chev" viewBox="0 0 7 10"><path d="M1.500 1l4 4-4 4"/></svg>',LECTURE='<svg viewBox="0 0 24 24"><path d="M7.500 5.200v13.600c0 .8.800 1.200 1.500.8l10.500-6.800c.6-.4.6-1.200 0-1.600L9 4.400c-.7-.4-1.500 0-1.500.8z"/></svg>';
const av=c=>c.emo?`<span class="av emoji">${c.emo}</span>`:`<span class="av">${c.num?PERSONNE:ech(c.n.split(" ").map(x=>x[0]).slice(0,2).join(""))}</span>`;

// --- dates, comme dans la liste d'Apple : heure, hier, jour de la semaine, puis date
const ecart=d=>Math.round((new Date().setHours(0,0,0,0)-new Date(d).setHours(0,0,0,0))/864e5),heure=d=>d.toLocaleTimeString(T.loc,{hour:"2-digit",minute:"2-digit"}),maj=s=>s[0].toUpperCase()+s.slice(1);
// dans le fil, une date ancienne s'écrit « lun. 21 déc. à 08:36 »
const tete=d=>ecart(d)<7?`<b>${quand(d,1)}</b> ${heure(d)}`:`<b>${d.toLocaleDateString(T.loc,{weekday:"short",day:"numeric",month:"short"}).replace(",","")}</b>${T.a}${heure(d)}`;
const quand=(d,fil)=>{const e=ecart(d);return e<1?(fil?T.ajd:heure(d)):e<2?T.hier:e<7?maj(d.toLocaleDateString(T.loc,{weekday:"long"})):d.toLocaleDateString(T.loc,{day:"2-digit",month:"2-digit",year:"numeric"})};

// --- liste
const visibles=c=>G.garder?c.m:c.m.filter(m=>!m.del);
function liste(){const f=$("#cherche").value.trim().toLowerCase(),haut=tel&&!f&&tri=="tous"?C.filter(c=>c.epingle):[];
 $("#liste").innerHTML=(haut.length?`<div id="epingles">${haut.map(c=>`<button data-c="${c.id}" class="${c.nl?"nl":""}">${av(c)}<span>${ech(c.n.split(" ")[0])}</span></button>`).join("")}</div>`:"")+(C.filter(c=>!haut.includes(c)&&(tri=="tous"||(tri=="nonlus"?c.nl:c.m.some(m=>m.del)))&&(!f||c.n.toLowerCase().includes(f)||visibles(c).some(m=>m.t.toLowerCase().includes(f)))).map(c=>{const L=visibles(c),d=L.at(-1),x=f&&L.findLast(m=>m.t.toLowerCase().includes(f))||(tri=="supprimes"?c.m.find(m=>m.del):d);return`<button class="conv ${c==cur?"on":""} ${c.nl?"nl":""}" data-c="${c.id}">${av(c)}<span class="tx"><span class="l"><b>${ech(c.n)}</b><time>${quand(x.d)}${CHEVRON}</time></span><p>${ech(x.t)}</p></span></button>`}).join("")||`<p class="vide">${T.rien}</p>`);
 const n=C.filter(c=>c.nl).length;n?$("#filtre").dataset.n=n:delete $("#filtre").dataset.n;$("#retour b").textContent=n||""}
$("#liste").onclick=e=>{const b=e.target.closest("[data-c]");if(!b)return;const c=C.find(c=>c.id==b.dataset.c);app.classList.add("ouvert");c.nl=0;ouvrir(c);if(!tel&&app.classList.contains("fiche"))fiche(page)};
$("#cherche").oninput=liste;

// --- conversation
const emo=t=>/^(\p{Extended_Pictographic}|\uFE0F|\u200D){1,6}$/u.test(t);
// « Rejouer » : sous chaque message envoyé avec un effet, sauf l'encre invisible
const TOUR='<svg viewBox="0 0 24 24"><path d="M6.200 7.800a8.300 8.300 0 1 1-2.400 5.400M6.300 2.500v5.500h5.500"/></svg>',rejoue=m=>!!m.effet&&m.effet!="encre";
const recu=m=>`<b>${T.lu}</b> ${ecart(m.d)?m.d.toLocaleDateString(T.loc):heure(m.d)}`;
// « Modifié » ouvre les versions d'avant au-dessus de la bulle, texte atténué ; un second appui les replie
function versions(b){const m=visibles(cur)[b.dataset.mod],r=b.parentElement,ouvert=r.classList.toggle("versions"),t=b.querySelector(":scope>b"),bas=fil.scrollHeight-fil.scrollTop;
 if(ouvert){r.insertAdjacentHTML("beforebegin",m.mod.map(x=>`<div class="row ${m.me?"moi":""} ${r.matches(".grp")?"grp":""} ancien"><div class="b"><i></i><svg aria-hidden="true"><path/></svg><span>${ech(x)}</span></div></div>`).join(""));formes()}
 else while(r.previousElementSibling?.matches(".ancien"))r.previousElementSibling.remove();
 if(ouvert)fil.scrollTop=fil.scrollHeight-bas;degrade();t.textContent=ouvert?T.masquer:T.modifie;if(calme.matches)return;
 b.animate([{opacity:0},{opacity:1}],{duration:200,delay:130,fill:"backwards"});let a=r.previousElementSibling,d=0;while(a?.matches(".ancien")){d+=a.offsetHeight;a.animate([{opacity:0,transform:`translateY(${d}px)`},{opacity:1,transform:"none"}],{duration:270,easing:"cubic-bezier(.3,.8,.3,1)"});a=a.previousElementSibling}}
rows.onclick=e=>{const v=e.target.closest("[data-mod]");if(v)return versions(v);const b=e.target.closest("[data-rejoue]");if(b)Effets.joue(b.dataset.rejoue,b.parentElement.querySelector(".b"))};
function ouvrir(c){Effets.stop();cur=c;liste();app.classList.toggle("sms",!!c.sms);app.classList.toggle("nuit",!!c.fond);app.dataset.fond=c.fond||"";Fond.met(c.fond);$("#chat").style.backgroundImage=c.fond=="photo"?`url("${c.image}")`:"";const L=visibles(c);
 $("#qui").innerHTML=av(c)+`<span class="verre">${ech(c.n)}${CHEVRON}</span>`;
 rows.innerHTML=L.map((m,i)=>{const a=L[i-1],z=L[i+1],suite=a&&!m.tete&&a.me==m.me,fin=!z||z.tete||z.me!=m.me||z.de!=m.de||!!m.re||!!m.mod||rejoue(m),neuf=!suite||a.de!=m.de||!!a.re,groupe=cur.membres&&!m.me,nomme=groupe&&(!suite||a.de!=m.de);
  return(m.tete?`<div class="date">${tete(m.d)}</div>`:"")+`<div class="row ${m.me?"moi":""} ${neuf?"neuf":""} ${fin?"fin":""} ${groupe?"grp":""} ${nomme?"nomme":""}">${nomme?`<div class="nom">${ech(cur.membres[m.de].split(" ")[0])}</div>`:""}<div class="b ${emo(m.t)?"emo":""} ${m.voix?"voix":""} ${m.photo?"photo":""} ${m.effet=="encre"?"encre":""} ${m.lien?m.lien.img?"lien grand":"lien":""}" ${m.effet?`data-t="${ech(m.t)}"`:""} data-i="${i}">${emo(m.t)?"":`<i${m.lien?` style="background:${m.lien.c}"`:m.photo?` style="background-image:url('${Fond.image(m.photo,480,640)}')"`:""}></i><svg aria-hidden="true"><path/></svg>`}${m.voix?voix(m):m.lien?lien(m.lien):m.effet=="encre"?`<span class="cache">${ech(m.t)}</span>`:ech(m.t)}${m.re?reaction(m.re,m.par==null):""}${m.rep?`<svg class="fil" viewBox="0 0 30 46"><path d="M1.250 44.700V19.250a18 18 0 0 1 18-18H28.500"/></svg>`:""}${groupe&&fin?av({n:cur.membres[m.de]}):""}</div>${rejoue(m)?`<button class="sous rejoue" data-rejoue="${m.effet}">${TOUR}<b>${T.rejouer}</b></button>`:""}${m.mod?`<button class="sous mod" data-mod="${i}">${m.lu&&fin?`<span>${recu(m)}</span> • `:""}<b>${T.modifie}</b>${CHEVRON}</button>`:""}${m.del?`<div class="sous"><b>${T.supprime}</b></div>`:""}${m.lu&&fin&&!m.mod?`<div class="sous">${recu(m)}</div>`:""}</div>`}).join("");
 formes();fil.scrollTop=1e6;degrade();$$('#rows .b.encre').forEach(Effets.encre)}
// Réactions : pastille en haut du côté libre de la bulle. Dessins maison, les émojis restent ceux de l'appareil
const POUCE='<path d="M8.700 20.200c-1.300.2-2.600 0-3.700-.5-1.300-.6-2-2.400-2-4.300s.8-3.700 2.200-4.100c1.100-.3 2.200-.3 3-.9 1.300-1 2.500-3.300 3-5.600.3-1.500 1-2.300 2.100-2.100 1.500.3 2 2 1.700 3.700-.2 1.200-.6 2.200-.8 3.100h4.700c1.200 0 2 .8 2 1.800 0 .8-.4 1.400-1 1.700.5.300.8.9.700 1.500-.1.8-.6 1.400-1.300 1.600.3.400.4.900.3 1.400-.2.8-.8 1.300-1.500 1.400.1 1.300-.9 2-2.200 2-2.600 0-4.800-.3-7.200-.7z"/>';
const SIGNES={coeur:'<defs><linearGradient id="rose" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#ffc4de"/><stop offset="1" stop-color="#ff6fae"/></linearGradient></defs><path fill="url(#rose)" d="M12 21.500C6 17.300 1.500 13.500 1.500 8.700 1.500 5.500 4 3 7 3c2.100 0 3.900 1.100 5 2.900C13.100 4.100 14.900 3 17 3c3 0 5.500 2.500 5.500 5.700 0 4.800-4.500 8.600-10.500 12.800z"/>',oui:POUCE,non:`<g transform="rotate(180 12 12)">${POUCE}</g>`,haha:'<text x="12" y="11.500">HA</text><text x="12.500" y="20.500" class="p">HA</text>',ex:'<g transform="rotate(6 12 12)"><path d="M6.500 3.500h3.600l-.7 11h-2.200z M13.500 3.500h3.600l-.7 11h-2.200z" stroke="#f2fbff" stroke-width="1.200"/><circle cx="8.300" cy="19.200" r="1.900"/><circle cx="15.300" cy="19.200" r="1.900"/></g>',quoi:'<text x="12" y="20.500" class="g">?</text>'};
// les réactions des autres ont la couleur d'une bulle reçue, les miennes celle d'une bulle envoyée
const reaction=(k,moi)=>`<span class="re ${moi?"":"autre"}"><u></u><u></u><u></u>${SIGNES[k]?`<svg viewBox="0 0 24 24">${SIGNES[k]}</svg>`:`<span>${k}</span>`}</span>`;
// Aperçu d'un lien : carte à la couleur du site, avec image ou petite icône
const BOUSSOLE='<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9.5"/><path class="plat" d="M16.800 7.200l-3.200 6.400-6.400 3.200 3.200-6.400z"/></svg>';
const lien=l=>`${l.img?`<span class="vue" style="background-image:url('${Fond.image(l.img,700,466)}')"></span>`:""}<span class="pied"${l.p?` style="background:${l.p}"`:""}><strong>${ech(l.t)}</strong><small>${ech(l.d)}</small></span>${l.img?"":`<span class="icone">${ech(l.t[0])}</span>`}`;
// Message vocal : 35 barres, hauteurs relevées sur la capture
const BARRES=[4,4,4,4,6,9,8,7,16,18,20,20,21,20,19,16,17,17,18,19,19,18,16,16,14,13,10,13,17,17,15,13,9,5,4];
const voix=m=>`<span class="lecture">${LECTURE}</span><span class="onde">${BARRES.map(h=>`<u style="--h:${h}"></u>`).join("")}</span><span class="duree">00:${String(m.voix).padStart(2,"0")}</span>`;
// Contour d'une bulle : coins ronds et queue sous la bulle, relevés sur macOS. k = échelle.
function contour(w,h,moi,fin,k){const r=Math.min(15.6*k,h/2),X=x=>(moi?w-x:x).toFixed(2),Y=y=>y.toFixed(2),A=(x,y)=>`A${r} ${r} 0 0 ${moi?0:1} ${X(x)} ${Y(y)}`,x0=6.2*k,y0=h-r+Math.sqrt(Math.max(0,r*r-(r-x0)**2));
 return`M${X(r)} 0L${X(w-r)} 0${A(w,r)}L${X(w)} ${Y(h-r)}${A(w-r,h)}`+(fin?`L${X(Math.min(16.3*k,w-r))} ${Y(h)}C${X(13.8*k)} ${Y(h+1.5*k)} ${X(11*k)} ${Y(h+4*k)} ${X(7.9*k)} ${Y(h+5.3*k)}C${X(6.5*k)} ${Y(h+5.8*k)} ${X(5.7*k)} ${Y(h+5*k)} ${X(6.3*k)} ${Y(h+4*k)}C${X(7.3*k)} ${Y(h+2.5*k)} ${X(8.9*k)} ${Y(h-.6*k)} ${X(x0)} ${Y(y0)}`:`L${X(r)} ${Y(h)}`)+`${A(0,h-r)}L${X(0)} ${Y(r)}${A(r,0)}Z`}
function formes(){$$("#rows .b:not(.emo)").forEach(b=>{const cle=b.offsetWidth+"/"+b.offsetHeight+tel;if(b.cle==cle)return;b.cle=cle;const r=b.parentElement,d=contour(b.offsetWidth,b.offsetHeight,r.matches(".moi"),r.matches(".fin"),tel?1.365:1);b.children[0].style.clipPath=`path("${d}")`;b.querySelector("path").setAttribute("d",d)});
 // la pastille écarte la bulle du dessus seulement si elle la toucherait
 $$("#rows .re").forEach(x=>{const r=x.closest(".row"),a=r.previousElementSibling,k=tel?1.365:1,v=a?.querySelector(".b"),b=x.parentElement;r.style.marginTop=v&&r.matches(".moi")&&b.offsetLeft+18*k>v.offsetLeft&&b.offsetLeft-15*k<v.offsetLeft+v.offsetWidth?30.6*k+"px":""})}
// Le dégradé des bulles envoyées suit l'écran, pas la bulle
function degrade(){$$("#rows .moi .b").forEach(b=>b.style.setProperty("--y",b.getBoundingClientRect().top|0))}
fil.addEventListener("scroll",degrade,{passive:true});document.fonts?.ready.then(()=>{formes();degrade()});

// --- menus
function menu(x,y,L,ancre){const M=$("#menu");M.innerHTML=L.map((m,i)=>m?`<button role="menuitem" data-n="${i}" class="${m.vu?"vu":""}">${L.some(m=>m&&"vu"in m)?COCHE:m.i||""}${ech(m.t)}</button>`:"<hr>").join("");const w=M.offsetWidth,h=M.offsetHeight;M.style.left=Math.max(8,Math.min(innerWidth-w-8,ancre?x-w:x))+"px";M.style.top=Math.max(8,y+h+8>innerHeight?y-h:y)+"px";M.classList.add("on");$("#voile").className="on";
 M.onclick=e=>{const n=e.target.closest("[data-n]")?.dataset.n;if(n==null)return;ferme();L[n].f()}}
// Appui long (iPhone) : tout s'assombrit, la bulle reste claire, le menu s'ouvre dessous, qui a réagi s'affiche en haut
const COPIE='<svg viewBox="0 0 24 24"><path d="M9 7V5.500A2.500 2.500 0 0 1 11.500 3h4L20 7.500v7a2.500 2.500 0 0 1-2.500 2.500H16M15 3.500V8h4.500"/><path d="M6.500 7.500h4L15 12v6.500a2.500 2.500 0 0 1-2.500 2.500h-6A2.500 2.500 0 0 1 4 18.500V10a2.500 2.500 0 0 1 2.500-2.500zM10.500 8v4.500h4"/></svg>';
function appuiLong(b){const m=visibles(cur)[b.dataset.i];if(!m?.t)return;const r=b.getBoundingClientRect(),moi=b.parentElement.matches(".moi"),c=b.parentElement.cloneNode(true),z=document.createElement("div"),y=Math.min(r.top,innerHeight-r.height-90);z.id="leve";z.className=app.matches(".nuit")?"nuit":"";[...c.children].forEach(x=>x.matches(".b")||x.remove());c.style.cssText=`position:absolute;margin:0;padding:0;width:${r.width}px;left:${r.left}px;top:${y}px`;const q=c.querySelector(".b");q.style.maxWidth="none";q.style.width=r.width+"px";
 const qui=m.re&&(m.par==null?null:cur.membres?{n:cur.membres[m.par]}:cur);z.innerHTML=qui?`<div class="reagi">${SIGNES[m.re]?`<svg viewBox="0 0 24 24">${SIGNES[m.re]}</svg>`:`<span>${m.re}</span>`}${av(qui)}</div>`:"";z.append(c);$("#voile").before(z);b.style.visibility="hidden";z.fini=()=>{b.style.visibility="";z.remove()};
 menu(moi?r.right:r.left,y+r.height+14,[{t:T.copier,i:COPIE,f:()=>navigator.clipboard?.writeText(m.t).catch(()=>{})}],moi);$("#voile").className="on"}
function ferme(){$("#leve")?.fini();$("#menu").classList.remove("on");$("#sheet").classList.remove("on");$("#voile").className=""}
$("#voile").onclick=ferme;$("#voile").oncontextmenu=e=>{e.preventDefault();ferme()};
$("#filtre").onclick=e=>{const r=e.currentTarget.getBoundingClientRect(),t=k=>({t:T[k],vu:tri==k,f(){tri=k;liste()}});menu(tel?r.right:r.left,r.bottom+6,[t("tous"),t("nonlus"),t("supprimes"),...(tel?[]:[null,{t:T.reglages,vu:false,f:reglages}])],tel)};
const surBulle=(b,x,y)=>visibles(cur)[b.dataset.i].t&&menu(x,y,[{t:T.copier,f:()=>navigator.clipboard?.writeText(visibles(cur)[b.dataset.i].t).catch(()=>{})}]);
rows.oncontextmenu=e=>{const b=e.target.closest(".b");if(b){e.preventDefault();surBulle(b,e.clientX,e.clientY)}};
let appui;rows.onpointerdown=e=>{const b=e.target.closest(".b");if(b&&e.pointerType=="touch")appui=setTimeout(()=>appuiLong(b),500)};rows.onpointerup=rows.onpointercancel=rows.onpointermove=()=>clearTimeout(appui);

// --- feuilles
function feuille(h){$("#sheet").innerHTML=`<div class="corps">${h}</div><footer><button class="plein" data-ok>${T.ok}</button></footer>`;$("#sheet").classList.add("on");$("#voile").className="on sombre"}
const FONDS=()=>[["",T.aucun],["photo",T.photo],["couleur",T.couleurF],["ciel",T.ciel],["eau",T.eau],["aurore",T.aurore]];
function change(k){if(k=="photo")return $("#fichier").click();cur.fond=k;ouvrir(cur);choisi()}
const choisi=()=>$$("#fiche [data-fond]").forEach(x=>{x.classList.toggle("vu",x.dataset.fond==(cur.fond||""));if(x.dataset.fond=="photo"&&cur.image){const v=x.firstChild;v.innerHTML="";v.style.backgroundImage=`url('${cur.image}')`}});
$("#fichier").onchange=e=>{const f=e.target.files[0];if(!f)return;cur.image=URL.createObjectURL(f);e.target.value="";cur.fond="photo";ouvrir(cur);choisi()};
// Fiche du contact : plein écran sur iPhone, panneau de 300 points sur Mac
const TELEPHONE='<svg class="plat" viewBox="0 0 24 24"><path d="M7.200 3.200c-.6-.7-1.600-.8-2.300-.2L3.500 4.200c-.9.8-1.200 2-.9 3.200 1.800 6.900 7.100 12.200 14 14 1.200.3 2.400 0 3.200-.9l1.200-1.400c.6-.7.5-1.700-.2-2.300l-3.200-2.500c-.6-.5-1.500-.5-2.100 0l-1.300 1.100c-.4.3-.9.3-1.300.1a13 13 0 0 1-4.400-4.400c-.2-.4-.2-.9.1-1.300l1.100-1.300c.5-.6.5-1.500 0-2.100z"/></svg>',CAMERA='<svg class="plat" viewBox="0 0 24 24"><rect x="1" y="5" width="15.500" height="14" rx="3.600"/><path d="M18 10.200v3.600l3.500 2.900c.6.500 1.500.1 1.500-.7V8c0-.8-.9-1.200-1.500-.7z"/></svg>',LETTRE='<svg class="plat" viewBox="0 0 24 24"><path d="M1.700 5.800l8.800 8.500c.9.800 2.100.8 3 0l8.800-8.500c-.4-.5-1-.8-1.800-.8h-17c-.8 0-1.400.3-1.800.8zM1 7.300v9.400l4.900-4.700zM23 7.300v9.400L18.100 12zM1.800 18.300c.4.400 1 .7 1.700.7h17c.7 0 1.300-.3 1.700-.7L17 13.100l-2.400 2.300c-1.500 1.400-3.700 1.400-5.200 0L7 13.100z"/></svg>',IMAGES='<svg viewBox="0 0 24 24"><path d="M5.500 16.500H5A2.500 2.500 0 0 1 2.500 14V7.500A2.500 2.500 0 0 1 5 5h9.500A2.500 2.500 0 0 1 17 7" /><rect class="plein2" x="6.500" y="8" width="15" height="11.500" rx="2.500"/><path class="creux" stroke-width=".6" d="M8 18l3.600-3.800 2.400 2.100 3-3.300 3.200 3.600V18z"/><circle class="creux" cx="11" cy="11.300" r=".9"/></svg>';
const AGENDA='<svg viewBox="0 0 24 24"><rect x="4" y="5" width="16" height="14.500" rx="3"/><path d="M4.500 9.500h15" stroke-width="2.500"/><path d="M8 13h.01M12 13h.01M16 13h.01M8 16h.01M12 16h.01" stroke-width="1.800"/></svg>',CROIX='<svg viewBox="0 0 24 24"><path d="M5.500 5.500l13 13M18.500 5.500l-13 13"/></svg>',FLECHE='<svg viewBox="0 0 24 24"><path d="M14.500 5l-7 7 7 7"/></svg>';
let page="";
function fiche(o){const c=cur,num=(c.tel||"").replace(/ /g,""),V=visibles(c),groupe=c.membres,ph=V.filter(m=>m.photo),li=V.filter(m=>m.lien).reverse();
 const P=[["infos",T.infos,groupe?`<div class="ronds membres">${groupe.map(n=>`<div>${av({n})}${ech(n.split(" ")[0])}</div>`).join("")}</div>`:num&&`<a class="carte" href="tel:${num}"><small>${T.mobile}</small>${ech(c.tel)}<em>${TELEPHONE}</em></a>${c.ne?`<div class="carte"><small>${T.anniv}</small>${new Date(c.ne+"T12:00").toLocaleDateString(T.loc,{day:"numeric",month:"long"})}<em>${AGENDA}</em></div>`:""}`],
 ["fonds",T.fonds,`<div class="ronds">${FONDS().map(([k,t])=>`<button data-fond="${k}"><span${Fond.NOMS.includes(k)?` style="background-image:url('${Fond.image(k,321,321)}')"`:""}>${k=="photo"?IMAGES:""}</span><em>${COCHE}</em>${t}</button>`).join("")}</div>`],
 ["photos",T.photosO,ph.length&&`<div class="grille">${ph.map(m=>`<span style="background-image:url('${Fond.image(m.photo,480,640)}')"></span>`).join("")}</div><p class="compte">${T.nbPhotos(ph.length)}</p>`],
 ["liens",T.liens,li.length&&`<div class="cartes">${li.map(({lien:l})=>`<div style="background:${l.img?l.c:"#535353"}"><span class="vue"${l.img?` style="background-image:url('${Fond.image(l.img,700,466)}')"`:""}>${l.img?"":BOUSSOLE}</span><span class="pied"${l.p?` style="background:${l.p}"`:""}><strong>${ech(l.t)}</strong><small>${ech(l.d)}</small></span></div>`).join("")}</div>`]].filter(x=>x[2]);
 const a=(h,t,i)=>`<a ${h?`href="${h}"`:"class=eteint"} aria-label="${t}">${i}</a>`;
 $("#fiche").innerHTML=`<div class="tete"><button class="verre rond" data-retour aria-label="${tel?T.retour:T.fermer}">${tel?FLECHE:CROIX}</button>${av(c)}<h2>${ech(c.n)}</h2><div class="actions">${a(num&&"tel:"+num,T.appeler,TELEPHONE)}${a(num&&"facetime:"+num,T.facetime,CAMERA)}${a(c.mail&&"mailto:"+c.mail,T.ecrire,LETTRE)}</div><div class="onglets"><i class="verre"></i>${P.map(([k,t])=>`<button data-o="${k}">${t}</button>`).join("")}</div></div><div class="pages">${P.map(([k,,h])=>`<section data-page="${k}">${h}</section>`).join("")}</div>`;
 choisi();if(!P.some(x=>x[0]==o))o=P[0][0];page="";app.classList.add("fiche");onglet(o);$$("#fiche section").forEach(x=>x.onscroll=()=>x.dataset.page==page&&reduit(x));
 if(tel)Fond.pause=true;else panneau(300)}
const reduit=x=>$("#fiche").style.setProperty("--p",tel?0:Math.min(1,Math.max(0,x.scrollTop/67.5)).toFixed(3));
// Les pages sont côte à côte et la pastille glisse : 0,25 s, comme mesuré sur macOS
function onglet(o){const B=$$("#fiche [data-o]"),n=B.findIndex(b=>b.dataset.o==o),L=$$("#fiche section"),x=L[n],av=L.find(l=>l.dataset.page==page),pages=$("#fiche .pages"),i=$("#fiche .onglets i");if(!page){pages.style.transition=i.style.transition="none"}if(av)x.scrollTop=Math.min(67.5,av.scrollTop);page=o;B.forEach(b=>b.classList.toggle("on",b.dataset.o==o));i.style.left=B[n].offsetLeft+"px";i.style.width=B[n].offsetWidth+"px";pages.style.transform=`translateX(${-100*n}%)`;B[n].scrollIntoView({block:"nearest",inline:"nearest"});if(!av){pages.offsetWidth;pages.style.transition=i.style.transition=""}reduit(x)}
// Le panneau glisse en repoussant les messages : ressort amorti relevé image par image (ω = 20)
let large=0,anim=0;
function panneau(but){cancelAnimationFrame(anim);const de=large,t0=performance.now(),c=$("#app");c.style.setProperty("--df",but+"px");const pas=t=>{const s=Math.max(0,t-t0)/1000,p=calme.matches||s>.45?1:1-(1+20*s)*Math.exp(-20*s),bas=fil.scrollHeight-fil.scrollTop-fil.clientHeight;large=de+(but-de)*p;c.style.setProperty("--d",large+"px");formes();fil.scrollTop=fil.scrollHeight-fil.clientHeight-bas;degrade();if(p<1)anim=requestAnimationFrame(pas)};pas(t0)}
const calme=matchMedia("(prefers-reduced-motion:reduce)");
$("#qui").onclick=()=>app.classList.contains("fiche")?sortFiche():fiche("infos");
const sortFiche=()=>{if(!app.classList.contains("fiche"))return;app.classList.remove("fiche");Fond.pause=false;panneau(0)};
$("#fiche").onclick=e=>{const b=e.target.closest("button");if(!b)return;if("retour"in b.dataset)sortFiche();else if("o"in b.dataset)onglet(b.dataset.o);else if("fond"in b.dataset)change(b.dataset.fond)};
$("#reglages").onclick=()=>reglages();
function reglages(){const c=(k,t)=>`<label>${t}<input type="checkbox" data-k="${k}" ${G[k]?"checked":""}></label>`,i=(k,t,p="",y="text")=>`<label>${t}<input data-s="${k}" type="${y}" placeholder="${p}" autocomplete="off"></label>`,s=(k,t,L)=>`<label>${t}<select data-k="${k}">${L.map(([a,b])=>`<option value="${a}" ${G[k]==a?"selected":""}>${b}</option>`).join("")}</select></label>`;
 feuille(`<header>${T.titreReglages}</header><div class="groupe" style="margin-top:16px">${s("langue",T.langue,[["auto",T.auto],["fr","Français"],["en","English"]])}${s("teinte",T.couleur,Object.entries(T.teintes))}</div><h3>${T.messages}</h3><div class="groupe">${c("photos",T.photos)}${c("videos",T.videos)}${c("garder",T.garder)}</div><h3>${T.connexion}</h3><div class="groupe">${c("sso",T.activer)}${i("adresse",T.adresse,"https://id.example.com")}${i("client",T.client)}${i("secret",T.secret,"","password")}${c("mdp",T.motdepasse)}</div><div class="groupe" style="margin-top:20px"><button data-sortir>${T.sortir}</button></div>`)}
$("#sheet").onclick=e=>{const b=e.target.closest("button");if(!b)return;if("ok"in b.dataset)ferme();else if("sortir"in b.dataset){ferme();app.classList.add("login")}else if("fond"in b.dataset)change(b.dataset.fond)};
$("#sheet").onchange=e=>{const k=e.target.dataset.k;if(!k)return;garde(k,e.target.type=="checkbox"?e.target.checked:e.target.value);if(k=="langue"){textes();ouvrir(cur);reglages()}if(k=="teinte")theme();if(k=="garder")ouvrir(cur)};
addEventListener("keydown",e=>{if(e.key=="Escape"){ferme();sortFiche()}if(e.key==","&&(e.metaKey||e.ctrlKey)){e.preventDefault();reglages()}});
$("#retour").onclick=()=>{Effets.stop();app.classList.remove("ouvert");sortFiche()};
const entrer=()=>{app.classList.remove("login");const n=$("#noir");n.style.animation="none";n.offsetWidth;n.style.animation=""};$("#login").onsubmit=e=>{e.preventDefault();$("#p").value="";entrer()};$("#sso").onclick=entrer;

// --- langue, thème, disposition
function textes(){const l=G.langue!="auto"?G.langue:(navigator.language||"en").startsWith("fr")?"fr":"en";T=LANGUES[l];racine.lang=l;$$("[data-t]").forEach(e=>e.textContent=T[e.dataset.t]);$$("[data-p]").forEach(e=>e.placeholder=T[e.dataset.p]);$("#cherche").placeholder=T.chercher;$("#filtre").ariaLabel=T.filtrer;$("#retour").ariaLabel=T.retour}
const nuit=matchMedia("(prefers-color-scheme:dark)"),contraste=matchMedia("(prefers-contrast:more)");function theme(){racine.dataset.theme=nuit.matches?"dark":"light";const c=TEINTES[G.teinte]||TEINTES.blue;racine.style.setProperty("--accent",contraste.matches&&c[2+nuit.matches]||c[+nuit.matches])}nuit.onchange=contraste.onchange=theme;
function taille(){const avant=tel;tel=innerWidth<700;if(avant!=tel)Effets.stop();app.classList.toggle("tel",tel);if(avant!=tel){sortFiche();liste()}formes();degrade()}addEventListener("resize",taille);
Fond.init($("#fond"));textes();theme();taille();ouvrir(cur);
