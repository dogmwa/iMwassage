// Lien avec le serveur. Ouverte toute seule, la page montre les conversations inventées et ce fichier ne fait rien.
const Serveur={vif:"live"in document.documentElement.dataset,trouve:null,etat:{},
async demande(m,u,d){const brut=d instanceof Blob,r=await fetch(u,{method:m,headers:d&&!brut?{"content-type":"application/json"}:{},body:d&&(brut?d:JSON.stringify(d))}),j=await r.json().catch(()=>({}));if(r.status==401&&!u.endsWith("login")){this.porte();throw Error("porte")}if(!r.ok)throw Error(j.error||r.status);return j},

// --- entrée : code et nouveau mot de passe la première fois, mot de passe ensuite
async porte(){const h=await(await fetch("/api/hello")).json();clearInterval(this.montre);if(h.signed)return location.reload(); // une autre porte, devant, a fermé la session
 $("#login").classList.toggle("neuf",!h.ready);$("#login p").textContent=h.ready?"":T.bienvenue;$("#p").placeholder=h.ready?T.mdp:T.nouveau;$("#p").autocomplete=h.ready?"current-password":"new-password";app.classList.add("login");(h.ready?$("#p"):$("#u")).focus()},
async entre(){const neuf=$("#login").classList.contains("neuf"),p=$("#login p");try{await this.demande("POST",neuf?"/api/setup":"/api/login",{password:$("#p").value,code:$("#u").value});$("#p").value=$("#u").value="";entrer();await this.debut()}catch(e){p.textContent=T.erreurs[e.message]||T.erreurs.reseau;$("#p").select()}},
async debut(){const h=await(await fetch("/api/hello")).json();if(!h.signed)return this.porte();await this.liste();if(cur)ouvrir(cur);if(cur&&!tel)this.charge(cur);clearInterval(this.montre);this.montre=setInterval(()=>document.hidden||this.regarde(),20000)},
async regarde(){const avant=this.etat.change;try{this.etat=await this.demande("GET","/api/status")}catch{return}if(this.etat.change==avant)return;await this.liste();if(cur?.charge&&!cur.tard){const pos=fil.scrollHeight-fil.scrollTop-fil.clientHeight;await this.charge(cur,0,pos)}},

// --- liste
nom:w=>w.name,
visage:w=>w?.contact?`/api/portraits/${w.contact}`:"",
async liste(){this.etat=await this.demande("GET","/api/status");const L=await this.demande("GET","/api/conversations"),vieux=new Map(C.map(c=>[c.id,c])),lus=this.lus();
 C.length=0;for(const x of L){const id=String(x.id),c=vieux.get(id)||{id,m:[]},M=x.members;
  Object.assign(c,{n:x.name||M.map(w=>w.name.split(" ")[0]).join(", ")||"?",num:x.unknown,sms:x.sms,tel:x.phone||"",mail:x.email||"",ne:x.birthday||"",img:x.photo?`/api/files/${x.photo}/original`:this.visage(x),emo:x.group&&!x.photo&&(x.name||"").match(/\p{Extended_Pictographic}/u)?.[0]||"",membres:x.group?M.map(this.nom):null,visages:M.map(this.visage),fond:x.background||"",image:x.background=="photo"?`/api/files/look-${id}/original?${this.etat.change}`:"",sup:x.deleted,nl:x.unread>0&&x.last.date>(lus[id]||0),fin:x.last.date});
  if(!c.charge)c.m=[{me:x.last.me,d:new Date(x.last.date),...this.partie(x.last.kind=="file"?{k:"file",file:x.last.file}:{k:"text",t:x.last.text},c)}];C.push(c)}
 cur=C.find(c=>c.id==cur?.id)||C[0];app.classList.toggle("vierge",!C.length);liste()},
lus(){try{return JSON.parse(localStorage.iMwassageLus||"{}")}catch{return{}}},
lu(c){const l=this.lus();l[c.id]=c.fin;try{localStorage.iMwassageLus=JSON.stringify(l)}catch{}},

// --- messages : ce que le serveur donne devient ce que la page dessine
effets:{slam:"claque",loud:"fort",gentle:"doux",ink:"encre",confetti:"confettis",echo:"echo",fireworks:"artifice",balloons:"ballons",heart:"coeur",lasers:"lasers",spotlight:"projecteur",celebration:"fete"},
signes:{love:"coeur",like:"oui",dislike:"non",laugh:"haha",emphasize:"ex",question:"quoi"},
poids:n=>n>1e6?(n/1e6).toLocaleString(T.loc,{maximumFractionDigits:1})+" Mo":Math.ceil(n/1e3)+" ko",
fichier(f){const u=`/api/files/${f.id}/`,t=f.mime||"",r=f.w&&f.h?Math.min(3,Math.max(.4,f.w/f.h)):.75,montrable=/^image\/(jpeg|png|gif|webp)$/.test(t),vue=f.preview?u+"preview":montrable?u+"original":"";
 if(!f.have)return{t:"",attend:/^image/.test(t)?T.photo:/^video/.test(t)?T.video:f.name||T.fichier};
 if(/^audio/.test(t))return{t:"",voix:Math.max(1,Math.round(f.seconds||1)),barres:f.bars?.split(",").map(Number),son:u+(f.preview?"preview":"original")};
 if(/^video/.test(t))return{t:"",photo:vue||"/vide",r,video:u+"original"};
 if(/^image/.test(t)&&vue)return{t:"",photo:vue,r,colle:f.sticker,grande:montrable?u+"original":vue};
 return{t:"",lien:{t:f.name||T.fichier,d:this.poids(f.size),c:"#535353",u:u+"original"}}},
partie(p,c){const qui=p.who?.name||"",site=u=>{try{return new URL(u).hostname.replace(/^www\./,"")}catch{return""}};
 if(p.k=="file")return this.fichier(p.file||{});
 if(p.k=="link"){const F=(p.files||[]).filter(f=>f.have&&/^image/.test(f.mime||"image/")),g=F.find(f=>f.w>=200),i=F.find(f=>f!=g),v=f=>`/api/files/${f.id}/${f.preview?"preview":"original"}`;return{t:"",lien:{t:p.title||p.url,d:p.site||site(p.url),c:"#535353",u:/^https?:/.test(p.url)?p.url:"",img:g&&v(g),ico:i&&!g&&v(i)}}}
 if(p.k=="app")return{t:"",lien:{t:p.t||T.apps[p.name]||p.name||T.appli,d:p.t&&p.name||p.sub||T.appli,c:"#535353"}};
 if(p.k=="unsent")return{note:T.annule};
 if(p.k=="note")return T.notes[p.what]&&{note:T.notes[p.what](qui,p.t||"")};
 return{t:p.t||"",mod:p.before}},
messages(L,c){const S=[];let avant=0;for(const x of L){const P=x.parts.map(p=>[p,this.partie(p,c)]).filter(y=>y[1]),de=c.membres&&!x.me?this.place(c,x.who):0;let base=S.length;
  P.forEach(([p,o],i)=>{const m={id:x.id,me:+x.me,t:"",d:new Date(x.date),de,del:x.deleted?1:0,...o};if(x.date-avant>36e5&&!i)m.tete=1;avant=x.date;
   if(m.note)m.note=ech(m.note.replace("{qui}",x.me?T.vous:x.who?.name||c.n));
   if(x.reply&&!i){const r=x.reply,av=S.at(-1);if(av?.id==r.id&&!m.tete&&!x.me)m.rep=1;else m.cite={me:+r.me,t:r.text||(r.file?resume(this.fichier(r.file)):"")}}
   if(x.effect&&i==P.length-1)m.effet=this.effets[x.effect];if(x.read)m.vu=new Date(x.read);S.push(m)});
  for(const r of x.reactions){const k=P.findIndex(([p])=>p.i==r.part),m=S[base+Math.max(0,k)];if(!m||m.note)continue;m.re=this.signes[r.kind]||r.kind;m.par=r.me?null:c.membres?this.place(c,r.who):0;(m.toutes??=[]).push([m.re,m.par])}}
 const d=S.findLast(m=>m.me&&m.vu);if(d)d.lu=1;return S},
place(c,w){if(!w)return 0;let i=c.membres.indexOf(w.name);if(i<0){i=c.membres.push(w.name)-1;c.visages[i]=this.visage(w)}return i},
async charge(c,depuis=0,pos=0){const q=depuis?`from=${depuis}`:`limit=${Math.max(80,c.brut?.length||0)}`,r=await this.demande("GET",`/api/conversations/${c.id}?${q}`);const neuf=JSON.stringify(r.messages);if(c.charge&&c.texte==neuf)return;
 Object.assign(c,{brut:r.messages,plus:r.more,charge:true,texte:neuf});c.m=this.messages(c.brut,c);if(c!=cur)return;ouvrir(c);if(pos>40)fil.scrollTop=fil.scrollHeight-fil.clientHeight-pos;
 if(depuis){const i=visibles(c).findIndex(m=>+m.d>=depuis);$(`#rows [data-i="${i}"]`)?.scrollIntoView({block:"center"})}},
async avant(){const c=cur;if(!c?.charge||!c.plus||this.occupe)return;this.occupe=true;try{const r=await this.demande("GET",`/api/conversations/${c.id}?limit=150&before=${c.brut[0].date+1}`),la=new Set(c.brut.map(m=>m.id)),N=r.messages.filter(m=>!la.has(m.id));c.plus=r.more&&N.length>0;c.brut=[...N,...c.brut];c.texte="";c.m=this.messages(c.brut,c);if(c==cur){const bas=fil.scrollHeight-fil.scrollTop;dessine(c);fil.scrollTop=fil.scrollHeight-bas;degrade()}}finally{this.occupe=false}},
choisit(c){this.lu(c);const h=this.trouve?.[c.id];if(h||!c.charge)this.charge(c,h?.date)},
async medias(c){const r=await this.demande("GET",`/api/conversations/${c.id}?media=true&limit=5000`);c.medias=this.messages(r.messages,c);if(c==cur&&app.classList.contains("fiche"))fiche(page)},
cherche(f){clearTimeout(this.delai);if(!f){this.trouve=null;return}this.delai=setTimeout(async()=>{const r=await this.demande("GET","/api/search?q="+encodeURIComponent(f));if($("#cherche").value.trim().toLowerCase()==f){this.trouve=r;liste()}},180)},
async fond(c,k,f){if(f){await this.demande("PUT",`/api/conversations/${c.id}/photo`,f)}else await this.demande("POST",`/api/conversations/${c.id}/look`,{background:k||null})},

// --- réglages : les Mac reliés
macs(){return`<h3>${T.mac}</h3><div class="groupe">${(this.etat.devices||[]).map(d=>`<div><span>${ech(d.name)}<small>${T.vuLe} ${quand(new Date(d.seen*1e3))}</small></span><button class="oter" data-oter="${d.id}">${T.oter}</button></div>`).join("")}<button data-relier>${T.relier}</button></div>`},
async relie(){const r=await this.demande("POST","/api/pairing");feuille(`<header>${T.relier}</header><p class="code">${r.code}</p><p class="aide">${T.aideCode}</p>`);const n=this.etat.devices.length,t=setInterval(async()=>{if(!$("#sheet .code")||!$("#sheet").classList.contains("on"))return clearInterval(t);this.etat=await this.demande("GET","/api/status");if(this.etat.devices.length>n){clearInterval(t);reglages()}},2000)}};
