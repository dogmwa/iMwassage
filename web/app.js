const $ = (s) => document.querySelector(s),
  $$ = (s) => [...document.querySelectorAll(s)],
  app = $("#app"),
  fil = $("#fil"),
  rows = $("#rows"),
  racine = document.documentElement;
const ech = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt()};`);
// Settings kept in this browser
let G = { langue: "auto", teinte: "blue", photos: true, videos: true, garder: true };
try {
  Object.assign(G, JSON.parse(localStorage.iMwassage || "{}"));
} catch {}
const garde = (k, v) => {
  G[k] = v;
  try {
    localStorage.iMwassage = JSON.stringify(G);
  } catch {}
};
// Apple's system colours: [light, dark]. The red was measured on macOS.
const TEINTES = {
  blue: ["#0088ff", "#0091ff", "#1e6ef4", "#5cb8ff"],
  purple: ["#cb30e0", "#db34f2"],
  pink: ["#ff2d55", "#ff375f"],
  red: ["#e53539", "#ff5257"],
  orange: ["#ff8d28", "#ff9230"],
  yellow: ["#ffcc00", "#ffd600"],
  green: ["#34c759", "#30d158"],
  graphite: ["#8e8e93", "#8e8e93"],
};
let T,
  cur = C[0],
  tri = "tous",
  tel = false;
const COCHE = '<svg viewBox="0 0 24 24"><path d="M4.500 12.500l5 5.500L19.500 6"/></svg>',
  PERSONNE =
    '<svg viewBox="0 0 40 40"><circle cx="20" cy="15.500" r="7.200"/><path d="M6.500 33c1.500-6.500 7-9 13.500-9s12 2.500 13.500 9a20 20 0 0 1-27 0z"/></svg>';
const CHEVRON = '<svg class="chev" viewBox="0 0 7 10"><path d="M1.500 1l4 4-4 4"/></svg>',
  LECTURE =
    '<svg viewBox="0 0 24 24"><path d="M7.500 5.200v13.600c0 .8.800 1.200 1.500.8l10.500-6.800c.6-.4.6-1.200 0-1.600L9 4.400c-.7-.4-1.500 0-1.500.8z"/></svg>',
  PAUSE =
    '<svg class="pause" viewBox="0 0 24 24"><rect x="5.500" y="4.500" width="4.600" height="15" rx="1"/><rect x="13.900" y="4.500" width="4.600" height="15" rx="1"/></svg>';
const av = (c) =>
  c.img
    ? `<span class="av img" style="background-image:url('${c.img}')"></span>`
    : c.emo
      ? `<span class="av emoji">${c.emo}</span>`
      : `<span class="av">${
          c.num
            ? PERSONNE
            : ech(
                c.n
                  .split(" ")
                  .map((x) => [...x][0])
                  .slice(0, 2)
                  .join(""),
              )
        }</span>`;

// --- dates, as in Apple's list: time, yesterday, day of the week, then the date
const ecart = (d) => Math.round((new Date().setHours(0, 0, 0, 0) - new Date(d).setHours(0, 0, 0, 0)) / 864e5),
  heure = (d) => d.toLocaleTimeString(T.loc, { hour: "2-digit", minute: "2-digit" }),
  maj = (s) => s[0].toUpperCase() + s.slice(1);
// in the conversation, an old date reads "Mon 21 Dec at 08:36"
const tete = (d) =>
  Papier.ouvert
    ? Papier.tete(d)
    : ecart(d) < 7
      ? `<b>${quand(d, 1)}</b> ${heure(d)}`
      : `<b>${d.toLocaleDateString(T.loc, { weekday: "short", day: "numeric", month: "short" }).replace(",", "")}</b>${T.a}${heure(d)}`;
const quand = (d, fil) => {
  const e = ecart(d);
  return e < 1
    ? fil
      ? T.ajd
      : heure(d)
    : e < 2
      ? T.hier
      : e < 7
        ? maj(d.toLocaleDateString(T.loc, { weekday: "long" }))
        : d.toLocaleDateString(T.loc, { day: "2-digit", month: "2-digit", year: "numeric" });
};

// --- list
// what the list shows under the name when the message has no text
const resume = (m) =>
    m.t ||
    m.note ||
    m.attend ||
    (m.sondage ? T.sondage : m.touche ? T.touche : m.lieu ? m.lieu.texte : m.video ? T.video : m.photo ? T.photo : m.voix ? T.vocal : m.lien ? m.lien.t : ""),
  vif = Serveur.vif;
const visibles = (c) => (G.garder ? c.m : c.m.filter((m) => !m.del));
// one line of the list; x is the message it sums up
const rang = (c, x = visibles(c).at(-1) || c.m.at(-1)) =>
  `<button class="conv ${c == cur ? "on" : ""} ${c.nl ? "nl" : ""}" data-c="${c.id}">${av(c)}<span class="tx"><span class="l"><b>${ech(c.n)}</b><time>${quand(x.d)}${CHEVRON}</time></span><p>${ech(resume(x))}</p></span></button>`;
function liste() {
  const f = $("#cherche").value.trim().toLowerCase(),
    haut = tel && !f && tri == "tous" ? C.filter((c) => c.epingle) : [],
    trouve = (c) => visibles(c).findLast((m) => m.t?.toLowerCase().includes(f));
  $("#liste").innerHTML = Recherche.active
    ? Recherche.page()
    : (haut.length
        ? `<div id="epingles">${haut.map((c) => `<button data-c="${c.id}" class="${c.nl ? "nl" : ""}">${av(c)}<span>${ech(c.n.split(" ")[0])}</span></button>`).join("")}</div>`
        : "") +
      (C.filter(
        (c) =>
          !haut.includes(c) &&
          (tri == "tous" || (tri == "nonlus" ? c.nl : vif ? c.sup : c.m.some((m) => m.del))) &&
          (!f || c.n.toLowerCase().includes(f) || trouve(c)),
      )
        .map((c) => rang(c, (f && trouve(c)) || (tri == "supprimes" && c.m.findLast((m) => m.del)) || undefined))
        .join("") || `<p class="vide">${vif && !C.length ? T.vierge : T.rien}</p>`);
  const n = C.filter((c) => c.nl).length;
  n ? ($("#filtre").dataset.n = n) : delete $("#filtre").dataset.n;
  $("#retour b").textContent = n || "";
  if (vif) navigator.setAppBadge?.(n).catch(() => {});
}
$("#liste").onclick = (e) => {
  const b = e.target.closest("[data-c]");
  if (!b) return Recherche.clic(e);
  const c = C.find((c) => c.id == b.dataset.c);
  app.classList.add("ouvert");
  c.nl = 0;
  ouvrir(c);
  if (vif) Serveur.choisit(c);
  if (!tel && app.classList.contains("fiche")) fiche(page);
};
$("#cherche").oninput = () => (vif ? Recherche.lance() : liste());
$("#cherche").onfocus = $("#cherche").onblur = () => vif && Recherche.montre();
// pressing a filter must not close the keyboard
$("#filtres").onpointerdown = (e) => e.preventDefault();
$("#filtres").onclick = (e) => {
  const b = e.target.closest("[data-f]");
  if (b) Recherche.appuie(b);
};

// --- conversation
const emo = (t) => /^(\p{Extended_Pictographic}|\uFE0F|\u200D){1,6}$/u.test(t);
// "Replay": under each message sent with an effect, except invisible ink
const TOUR = '<svg viewBox="0 0 24 24"><path d="M6.200 7.800a8.300 8.300 0 1 1-2.400 5.400M6.300 2.500v5.500h5.500"/></svg>',
  rejoue = (m) => !!m.effet && m.effet != "encre";
const recu = ({ vu, d }) => `<b>${T.lu}</b> ${ecart(vu || d) ? (vu || d).toLocaleDateString(T.loc) : heure(vu || d)}`;
// "Edited" opens the earlier versions above the bubble, in faded text; a second press folds them back
function versions(b) {
  const m = visibles(cur)[b.dataset.mod],
    r = b.parentElement,
    ouvert = r.classList.toggle("versions"),
    t = b.querySelector(":scope>b"),
    bas = fil.scrollHeight - fil.scrollTop;
  if (ouvert) {
    r.insertAdjacentHTML(
      "beforebegin",
      m.mod
        .map(
          (x) =>
            `<div class="row ${m.me ? "moi" : ""} ${r.matches(".grp") ? "grp" : ""} ancien"><div class="b"><i></i><svg aria-hidden="true"><path/></svg><span>${ech(x)}</span></div></div>`,
        )
        .join(""),
    );
    formes();
  } else while (r.previousElementSibling?.matches(".ancien")) r.previousElementSibling.remove();
  if (ouvert) fil.scrollTop = fil.scrollHeight - bas;
  degrade();
  t.textContent = ouvert ? T.masquer : T.modifie;
  if (calme.matches) return;
  b.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 200, delay: 130, fill: "backwards" });
  let a = r.previousElementSibling,
    d = 0;
  while (a?.matches(".ancien")) {
    d += a.offsetHeight;
    a.animate(
      [
        { opacity: 0, transform: `translateY(${d}px)` },
        { opacity: 1, transform: "none" },
      ],
      { duration: 270, easing: "cubic-bezier(.3,.8,.3,1)" },
    );
    a = a.previousElementSibling;
  }
}
rows.onclick = (e) => {
  const v = e.target.closest("[data-mod]");
  if (v) return versions(v);
  const d = e.target.closest(".b.touche");
  if (d) return Touche.joue(d.querySelector("canvas"), visibles(cur)[d.dataset.i].touche);
  const g = e.target.closest("[data-voir]");
  if (g) return voir(visibles(cur)[g.dataset.voir]);
  const t = e.target.closest(".allure");
  if (t) return allures(t);
  const s = e.target.closest(".lecture");
  if (s) return ecoute(s);
  const b = e.target.closest("[data-rejoue]");
  if (b) Effets.joue(b.dataset.rejoue, b.parentElement.querySelector(".b"));
};
function ouvrir(c) {
  Effets.stop();
  cur = c;
  liste();
  app.classList.toggle("sms", !!c.sms);
  app.classList.toggle("nuit", !!c.fond);
  app.dataset.fond = c.fond || "";
  Fond.met(c.fond);
  $("#chat").style.backgroundImage = c.fond == "photo" ? `url("${c.image}")` : "";
  $("#qui").innerHTML = av(c) + `<span class="verre">${ech(c.n)}${CHEVRON}</span>`;
  dessine(c);
  fil.scrollTop = 1e6;
  degrade();
  $("#bas").hidden = !c.tard;
}
function dessine(c) {
  const L = vif && !c.charge ? [] : visibles(c);
  rows.innerHTML = L.map((m, i) => {
    const a = L[i - 1],
      z = L[i + 1],
      suite = a && !m.tete && !a.note && !a.sondage && !m.cite && a.me == m.me,
      fin = !z || z.tete || z.note || z.sondage || z.cite || z.me != m.me || z.de != m.de || !!m.re || !!m.mod || rejoue(m),
      neuf = !suite || a.de != m.de || !!a.re,
      groupe = cur.membres && !m.me,
      nomme = groupe && (!suite || a.de != m.de);
    const haut = m.tete ? `<div class="date">${tete(m.d)}</div>` : "";
    if (m.note) return haut + `<div class="date note">${m.note}</div>`;
    if (m.sondage)
      return (
        haut +
        `<div class="row neuf fin sondage ${m.me ? "moi" : ""} ${groupe ? "grp nomme" : ""}" data-i="${i}">${groupe ? `<div class="nom">${ech(cur.membres[m.de].split(" ")[0])}</div>` : ""}${m.me && T.sondageMoi ? `<div class="envoye">${SONDAGE}${T.sondageMoi}</div>` : ""}${sondage(m)}${m.del ? `<div class="sous"><b>${T.supprime}</b></div>` : ""}${m.lu ? `<div class="sous">${recu(m)}</div>` : ""}</div>`
      );
    return (
      haut +
      (m.cite
        ? `<div class="row cite ${m.cite.me ? "moi" : ""} ${groupe ? "grp" : ""}"><div class="b"><i></i><svg aria-hidden="true"><path/></svg><span>${ech(m.cite.t)}</span></div></div>`
        : "") +
      `<div class="row ${m.me ? "moi" : ""} ${neuf ? "neuf" : ""} ${fin ? "fin" : ""} ${groupe ? "grp" : ""} ${nomme ? "nomme" : ""}">${nomme ? `<div class="nom">${ech(cur.membres[m.de].split(" ")[0])}</div>` : ""}<div class="b ${emo(m.t) ? "emo" : ""} ${m.voix ? "voix" : ""} ${m.touche ? "touche" : ""} ${m.lieu ? (m.lieu.asked || m.lieu.lat == null ? "lieu demande" : "lieu") : ""} ${m.photo ? "photo" : ""} ${m.colle ? "colle" : ""} ${m.attend ? "attend" : ""} ${m.effet == "encre" ? "encre" : ""} ${m.lien ? (m.lien.img ? "lien grand" : "lien") : ""}" ${m.effet ? `data-t="${ech(m.t)}"` : ""} data-i="${i}"${m.r ? ` style="--r:${m.r}"` : ""}${m.photo && vif ? ` data-voir="${i}"` : ""}>${emo(m.t) ? "" : `<i${m.lien ? ` style="background:${m.lien.c}"` : m.photo ? ` style="background-image:url('${vue(m.photo, 480, 640)}')"` : ""}>${m.touche ? "<canvas></canvas>" : ""}</i><svg aria-hidden="true"><path/></svg>`}${m.video ? `<span class="jouer">${LECTURE}</span>` : ""}${m.voix ? voix(m) : m.touche ? "" : m.lieu ? lieu(m) : m.attend ? ech(m.attend) : m.lien ? lien(m.lien) : m.effet == "encre" ? `<span class="cache">${ech(m.t)}</span>` : liens(m.t)}${m.re ? reaction(m.re, m.par == null) : ""}${m.rep || (m.cite && !m.me && !m.cite.me) ? `<svg class="fil" viewBox="0 0 30 46"><path d="M1.250 44.700V19.250a18 18 0 0 1 18-18H28.500"/></svg>` : ""}${groupe && fin ? av({ n: cur.membres[m.de], img: cur.visages?.[m.de] }) : ""}</div>${rejoue(m) ? `<button class="sous rejoue" data-rejoue="${m.effet}">${TOUR}<b>${T.rejouer}</b></button>` : ""}${m.mod ? `<button class="sous mod" data-mod="${i}">${m.lu && fin ? `<span>${recu(m)}</span> • ` : ""}<b>${T.modifie}</b>${CHEVRON}</button>` : ""}${m.del ? `<div class="sous"><b>${T.supprime}</b></div>` : ""}${m.lu && fin && !m.mod ? `<div class="sous">${recu(m)}</div>` : ""}</div>`
    );
  }).join("");
  formes();
  $$("#rows .b.encre").forEach(Effets.encre);
  touches();
}
const touches = () => $$("#rows .b.touche").forEach((b) => Touche.dessine(b.querySelector("canvas"), visibles(cur)[b.dataset.i].touche));
// brings a message to the middle of the screen and lights it for a moment
function montreMessage(i) {
  const b = $(`#rows [data-i="${i}"]`);
  if (!b) return;
  b.scrollIntoView({ block: "center" });
  degrade();
  b.animate([{ filter: "brightness(1.35)" }, { filter: "none" }], { duration: 1200, delay: 250, fill: "backwards" });
}
// a picture from the server, or one drawn here
const vue = (x, w, h) => (x[0] == "/" ? x : Fond.image(x, w, h));
// addresses written in a message open in a new tab
const liens = (t) => ech(t).replace(/https?:\/\/(?:(?!&#(?:34|39|60|62);)\S)+/g, (u) => `<a href="${u}" target="_blank" rel="noopener noreferrer">${u}</a>`);
// photo or video, full size
function voir(m) {
  const z = document.createElement("div");
  z.id = "grand";
  z.innerHTML = m.video ? `<video src="${m.video}" controls autoplay playsinline></video>` : `<img src="${m.grande || m.photo}" alt="">`;
  z.onclick = (e) => {
    if (!e.target.matches("video")) z.remove();
  };
  app.append(z);
}
let son,
  vitesse = 1;
function ecoute(b) {
  const v = b.closest(".b"),
    m = visibles(cur)[v.dataset.i];
  if (!m.son) return;
  const memo = son;
  if (son) {
    son.pause();
    son = null;
  }
  if (memo?.b == b) return;
  const a = (son = new Audio(m.son)),
    U = [...v.querySelectorAll(".onde u")],
    temps = v.querySelector(".duree time"),
    fini = () => {
      v.classList.remove("parle");
      b.innerHTML = LECTURE;
      temps.textContent = duree(m.voix);
      U.forEach((u) => u.classList.remove("loin"));
    },
    avance = () => {
      if (son != a || !v.isConnected) return;
      const p = a.currentTime / (a.duration || m.voix);
      U.forEach((u, i) => u.classList.toggle("loin", i / U.length >= p));
      // on macOS the time counts up while it plays
      if (!tel) temps.textContent = duree(a.currentTime | 0);
      requestAnimationFrame(avance);
    };
  a.b = b;
  a.playbackRate = tel ? 1 : vitesse;
  v.classList.add("parle");
  b.innerHTML = PAUSE;
  avance();
  a.onpause = a.onended = () => {
    fini();
    if (son == a) son = null;
  };
  a.play().catch(fini);
}
// macOS: the speed shows while a voice message plays, and opens a menu
const allure = (x) => x.toLocaleString(T.loc) + "×";
function allures(b) {
  const r = b.getBoundingClientRect(),
    choix = (x) => ({
      t: allure(x),
      vu: vitesse == x,
      f() {
        vitesse = x;
        if (son) son.playbackRate = x;
        $$("#rows .allure").forEach((y) => (y.textContent = allure(x)));
      },
    });
  menu(r.left - 24.5, r.top + 15, Object.assign([1, 1.25, 1.5, 2].map(choix), { etroit: true }));
}
// Tapbacks: a badge on the free upper side of the bubble. Drawn from scratch; emoji stay those of the device
const POUCE =
  '<path d="M8.700 20.200c-1.300.2-2.600 0-3.700-.5-1.300-.6-2-2.400-2-4.300s.8-3.700 2.200-4.100c1.100-.3 2.200-.3 3-.9 1.300-1 2.500-3.300 3-5.600.3-1.500 1-2.300 2.100-2.100 1.500.3 2 2 1.700 3.700-.2 1.200-.6 2.200-.8 3.100h4.700c1.200 0 2 .8 2 1.800 0 .8-.4 1.400-1 1.700.5.300.8.9.700 1.500-.1.8-.6 1.400-1.300 1.600.3.400.4.900.3 1.400-.2.8-.8 1.300-1.500 1.400.1 1.300-.9 2-2.200 2-2.600 0-4.800-.3-7.200-.7z"/>';
const SIGNES = {
  coeur:
    '<defs><linearGradient id="rose" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#ffc4de"/><stop offset="1" stop-color="#ff6fae"/></linearGradient></defs><path fill="url(#rose)" d="M12 21.500C6 17.300 1.500 13.500 1.500 8.700 1.500 5.500 4 3 7 3c2.100 0 3.900 1.100 5 2.900C13.100 4.100 14.900 3 17 3c3 0 5.500 2.500 5.500 5.700 0 4.800-4.500 8.600-10.500 12.800z"/>',
  oui: POUCE,
  non: `<g transform="rotate(180 12 12)">${POUCE}</g>`,
  haha: '<text x="12" y="11.500">HA</text><text x="12.500" y="20.500" class="p">HA</text>',
  ex: '<g transform="rotate(6 12 12)"><path d="M6.500 3.500h3.600l-.7 11h-2.200z M13.500 3.500h3.600l-.7 11h-2.200z" stroke="#f2fbff" stroke-width="1.200"/><circle cx="8.300" cy="19.200" r="1.900"/><circle cx="15.300" cy="19.200" r="1.900"/></g>',
  quoi: '<text x="12" y="20.500" class="g">?</text>',
};
// tapbacks from others take the colour of a received bubble, mine that of a sent one
const reaction = (k, moi) =>
  `<span class="re ${moi ? "" : "autre"}"><u></u><u></u><u></u>${SIGNES[k] ? `<svg viewBox="0 0 24 24">${SIGNES[k]}</svg>` : `<span>${ech(k)}</span>`}</span>`;
// Link preview: a card in the colour of the site, with a picture or a small icon
const BOUSSOLE = '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9.5"/><path class="plat" d="M16.800 7.200l-3.200 6.400-6.400 3.200 3.200-6.400z"/></svg>';
const lien = (l) =>
  `${l.u ? `<a class="ou" href="${ech(l.u)}" target="_blank" rel="noopener noreferrer" aria-label="${ech(l.t)}"></a>` : ""}${l.img ? `<span class="vue" style="background-image:url('${vue(l.img, 700, 466)}')"></span>` : ""}<span class="pied"${l.p ? ` style="background:${l.p}"` : ""}><strong>${ech(l.t)}</strong><small>${ech(l.d)}</small></span>${l.img ? "" : l.ico ? `<span class="icone" style="background:url('${l.ico}') center/cover"></span>` : `<span class="icone">${ech([...l.t][0] || "")}</span>`}`;
// Voice message: 35 bars, heights measured on a screenshot
const BARRES = [4, 4, 4, 4, 6, 9, 8, 7, 16, 18, 20, 20, 21, 20, 19, 16, 17, 17, 18, 19, 19, 18, 16, 16, 14, 13, 10, 13, 17, 17, 15, 13, 9, 5, 4];
const duree = (s) => `${String((s / 60) | 0).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
// macOS draws 55 of them, up to 33 pt high
const elargit = (B) =>
  Array.from({ length: 55 }, (_, i) => {
    const x = (i * (B.length - 1)) / 54,
      k = x | 0;
    return 4 + Math.round(((B[k] + ((B[k + 1] ?? B[k]) - B[k]) * (x - k) - 4) * 29) / 17);
  });
const voix = (m) => {
  const B = m.barres?.length ? m.barres : BARRES;
  return `<span class="lecture">${LECTURE}</span><span class="onde">${(tel ? B : elargit(B)).map((h) => `<u style="--h:${h}"></u>`).join("")}</span><span class="duree"><button class="allure">${allure(vitesse)}</button><time>${duree(m.voix)}</time></span>`;
};
// Poll: one pill per choice, longer with more votes, orange when it is mine. Measured on macOS and iPhone.
const SONDAGE = '<svg viewBox="0 0 16 16"><path d="M5 5.200h6M5 8h3.500M5 10.800h5"/></svg>';
function sondage(m) {
  const plus = Math.max(1, ...m.sondage.map((o) => o.votes.length + o.moi));
  return m.sondage
    .map(
      (o) =>
        `<div class="choix ${o.moi ? "vote" : ""}" style="--p:${(o.votes.length + o.moi) / plus}"><b>${ech(o.t)}</b><span class="votants">${o.votes.slice(-3).map(av).join("")}${o.moi ? av({ n: T.vous, num: 1 }) : "<u></u>"}</span></div>`,
    )
    .join("");
}
// a long choice gets smaller, then goes to the next line: its pill never grows for it
function ajuste() {
  $$("#rows .choix b").forEach((b) => {
    b.style.cssText = "white-space:nowrap;flex:none";
    const w = b.offsetWidth,
      t = parseFloat(getComputedStyle(b).fontSize);
    b.style.cssText = w > 94 ? `font-size:${Math.max(0.6, 94 / w) * t}px` : "";
  });
}
// Location: asked for, or shared. The map stays grey, as Apple's before it loads: a real one would tell its maker where people are.
const VOITURE =
  '<svg viewBox="0 0 22 18"><path d="M5.200 1.500h11.600c1 0 1.800.6 2.100 1.500l1.300 4c.8.6 1.300 1.500 1.300 2.500v6.300c0 .7-.5 1.200-1.200 1.200h-1c-.7 0-1.200-.5-1.200-1.200V15H3.900v.8c0 .7-.5 1.200-1.200 1.200h-1C1 17 .5 16.500.5 15.800V9.500C.5 8.500 1 7.600 1.800 7l1.300-4c.3-.9 1.100-1.500 2.100-1.500zM5 6.500h12L16 3.500H6zM4.700 12a1.300 1.300 0 1 0 0-2.600 1.300 1.300 0 0 0 0 2.600zM17.300 12a1.300 1.300 0 1 0 0-2.600 1.300 1.300 0 0 0 0 2.600zM8.500 9.900h5v1.700h-5z"/></svg>';
function lieu({ lieu: l, me, de }) {
  const prenom = cur.membres ? "" : ech(cur.n.split(" ")[0]);
  if (l.asked) return `<span class="halo"><u></u></span><span class="dit">${me && prenom && T.demande ? T.demande(prenom) : ech(l.texte)}</span>`;
  if (l.lat == null) return `<span class="halo"><u></u></span><span class="dit">${ech(l.texte)}</span>`;
  const ou = `https://maps.apple.com/?ll=${l.lat},${l.lon}&q=${l.lat},${l.lon}`,
    qui = cur.membres ? { n: cur.membres[de], img: cur.visages?.[de] } : cur;
  return `<a class="ou" href="${ou}" target="_blank" rel="noopener noreferrer" aria-label="${ech(l.texte)}"></a>${me ? '<u class="point"></u>' : `<span class="epingle">${av(qui)}</span><span class="route">${VOITURE}${T.itineraire}</span>`}`;
}
// Outline of a bubble: round corners and a tail below, measured on macOS. k = scale.
function contour(w, h, moi, fin, k) {
  const r = Math.min(15.6 * k, h / 2),
    X = (x) => (moi ? w - x : x).toFixed(2),
    Y = (y) => y.toFixed(2),
    A = (x, y) => `A${r} ${r} 0 0 ${moi ? 0 : 1} ${X(x)} ${Y(y)}`,
    x0 = 6.2 * k,
    y0 = h - r + Math.sqrt(Math.max(0, r * r - (r - x0) ** 2));
  return (
    `M${X(r)} 0L${X(w - r)} 0${A(w, r)}L${X(w)} ${Y(h - r)}${A(w - r, h)}` +
    (fin
      ? `L${X(Math.min(16.3 * k, w - r))} ${Y(h)}C${X(13.8 * k)} ${Y(h + 1.5 * k)} ${X(11 * k)} ${Y(h + 4 * k)} ${X(7.9 * k)} ${Y(h + 5.3 * k)}C${X(6.5 * k)} ${Y(h + 5.8 * k)} ${X(5.7 * k)} ${Y(h + 5 * k)} ${X(6.3 * k)} ${Y(h + 4 * k)}C${X(7.3 * k)} ${Y(h + 2.5 * k)} ${X(8.9 * k)} ${Y(h - 0.6 * k)} ${X(x0)} ${Y(y0)}`
      : `L${X(r)} ${Y(h)}`) +
    `${A(0, h - r)}L${X(0)} ${Y(r)}${A(r, 0)}Z`
  );
}
function formes() {
  ajuste();
  $$("#rows .b:not(.emo)").forEach((b) => {
    const cle = b.offsetWidth + "/" + b.offsetHeight + tel;
    if (b.cle == cle) return;
    b.cle = cle;
    const r = b.parentElement,
      d = contour(b.offsetWidth, b.offsetHeight, r.matches(".moi"), r.matches(".fin"), tel ? 1.365 : 1);
    b.children[0].style.clipPath = `path("${d}")`;
    b.querySelector("path").setAttribute("d", d);
  });
  // the badge pushes the bubble above away only if it would touch it
  $$("#rows .re").forEach((x) => {
    const r = x.closest(".row"),
      a = r.previousElementSibling,
      k = tel ? 1.365 : 1,
      v = a?.querySelector(".b"),
      b = x.parentElement;
    r.style.marginTop =
      v && r.matches(".moi") && b.offsetLeft + 18 * k > v.offsetLeft && b.offsetLeft - 15 * k < v.offsetLeft + v.offsetWidth ? 30.6 * k + "px" : "";
  });
}
// The gradient of sent bubbles follows the screen, not the bubble
function degrade() {
  $$("#rows .moi .b").forEach((b) => b.style.setProperty("--y", b.getBoundingClientRect().top | 0));
}
fil.addEventListener(
  "scroll",
  () => {
    degrade();
    if (vif && !Papier.ouvert && fil.scrollTop < 800) Serveur.avant();
    if (vif && !Papier.ouvert && cur?.tard && fil.scrollHeight - fil.scrollTop - fil.clientHeight < 800) Serveur.apres();
  },
  { passive: true },
);
document.fonts?.ready.then(() => {
  formes();
  degrade();
});

// --- menus
function menu(x, y, L, ancre) {
  const M = $("#menu");
  M.innerHTML = L.map((m, i) =>
    m ? `<button role="menuitem" data-n="${i}" class="${m.vu ? "vu" : ""}">${L.some((m) => m && "vu" in m) ? COCHE : m.i || ""}${ech(m.t)}</button>` : "<hr>",
  ).join("");
  M.classList.toggle("etroit", !!L.etroit);
  const w = M.offsetWidth,
    h = M.offsetHeight;
  M.style.left = Math.max(8, Math.min(innerWidth - w - 8, ancre ? x - w : x)) + "px";
  M.style.top = Math.max(8, y + h + 8 > innerHeight ? y - h : y) + "px";
  M.classList.add("on");
  $("#voile").className = "on";
  M.onclick = (e) => {
    const n = e.target.closest("[data-n]")?.dataset.n;
    if (n == null) return;
    ferme();
    L[n].f();
  };
}
// Long press (iPhone): everything darkens, the bubble stays bright, the menu opens below, and who reacted shows at the top
const COPIE =
  '<svg viewBox="0 0 24 24"><path d="M9 7V5.500A2.500 2.500 0 0 1 11.500 3h4L20 7.500v7a2.500 2.500 0 0 1-2.500 2.500H16M15 3.500V8h4.500"/><path d="M6.500 7.500h4L15 12v6.500a2.500 2.500 0 0 1-2.500 2.500h-6A2.500 2.500 0 0 1 4 18.500V10a2.500 2.500 0 0 1 2.500-2.500zM10.500 8v4.500h4"/></svg>';
function appuiLong(b) {
  const m = visibles(cur)[b.dataset.i];
  if (!m?.t) return;
  const r = b.getBoundingClientRect(),
    moi = b.parentElement.matches(".moi"),
    c = b.parentElement.cloneNode(true),
    z = document.createElement("div"),
    y = Math.min(r.top, innerHeight - r.height - 90);
  z.id = "leve";
  z.className = app.matches(".nuit") ? "nuit" : "";
  [...c.children].forEach((x) => x.matches(".b") || x.remove());
  c.style.cssText = `position:absolute;margin:0;padding:0;width:${r.width}px;left:${r.left}px;top:${y}px`;
  const q = c.querySelector(".b");
  q.style.maxWidth = "none";
  q.style.width = r.width + "px";
  const R = (m.toutes || [[m.re, m.par]]).filter((x) => m.re && (vif || x[1] != null)),
    personne = (p) => (p == null ? { n: T.vous, num: 1 } : cur.membres ? { n: cur.membres[p], img: cur.visages?.[p] } : cur);
  z.innerHTML =
    R.length == 1 && R[0][1] != null
      ? R.map(
          ([k, p]) => `<div class="reagi">${SIGNES[k] ? `<svg viewBox="0 0 24 24">${SIGNES[k]}</svg>` : `<span>${ech(k)}</span>`}${av(personne(p))}</div>`,
        ).join("")
      : "";
  z.append(c);
  $("#voile").before(z);
  b.style.visibility = "hidden";
  z.fini = () => {
    b.style.visibility = "";
    z.remove();
  };
  menu(moi ? r.right : r.left, y + r.height + 14, [{ t: T.copier, i: COPIE, f: () => navigator.clipboard?.writeText(m.t).catch(() => {}) }], moi);
  $("#voile").className = "on";
}
function ferme() {
  $("#leve")?.fini();
  $("#menu").classList.remove("on");
  $("#sheet").classList.remove("on");
  $("#voile").className = "";
}
$("#voile").onclick = ferme;
$("#voile").oncontextmenu = (e) => {
  e.preventDefault();
  ferme();
};
$("#filtre").onclick = (e) => {
  const r = e.currentTarget.getBoundingClientRect(),
    t = (k) => ({
      t: T[k],
      vu: tri == k,
      f() {
        tri = k;
        liste();
      },
    });
  menu(tel ? r.right : r.left, r.bottom + 6, [t("tous"), t("nonlus"), t("supprimes"), ...(tel ? [] : [null, { t: T.reglages, vu: false, f: reglages }])], tel);
};
const surBulle = (b, x, y) =>
  visibles(cur)[b.dataset.i].t && menu(x, y, [{ t: T.copier, f: () => navigator.clipboard?.writeText(visibles(cur)[b.dataset.i].t).catch(() => {}) }]);
rows.oncontextmenu = (e) => {
  const b = e.target.closest(".b");
  if (b) {
    e.preventDefault();
    surBulle(b, e.clientX, e.clientY);
  }
};
let appui;
rows.onpointerdown = (e) => {
  const b = e.target.closest(".b");
  if (b && e.pointerType == "touch") appui = setTimeout(() => appuiLong(b), 500);
};
rows.onpointerup = rows.onpointercancel = rows.onpointermove = () => clearTimeout(appui);

// --- sheets
function feuille(h) {
  // a title does not end with the dots of its button
  $("#sheet").innerHTML = `<div class="corps">${h.replace("…</header>", "</header>")}</div><footer><button class="plein" data-ok>${T.ok}</button></footer>`;
  $("#sheet").classList.add("on");
  $("#voile").className = "on sombre";
}
const FONDS = () => [
  ["", T.aucun],
  ["photo", T.photo],
  ["couleur", T.couleurF],
  ["ciel", T.ciel],
  ["eau", T.eau],
  ["aurore", T.aurore],
];
function change(k) {
  if (k == "photo") return $("#fichier").click();
  if (vif) Serveur.fond(cur, k);
  cur.fond = k;
  ouvrir(cur);
  choisi();
}
const choisi = () =>
  $$("#fiche [data-fond]").forEach((x) => {
    x.classList.toggle("vu", x.dataset.fond == (cur.fond || ""));
    if (x.dataset.fond == "photo" && cur.image) {
      const v = x.firstChild;
      v.innerHTML = "";
      v.style.backgroundImage = `url('${cur.image}')`;
    }
  });
$("#fichier").onchange = (e) => {
  const f = e.target.files[0];
  if (!f) return;
  cur.image = URL.createObjectURL(f);
  if (vif) Serveur.fond(cur, "photo", f);
  e.target.value = "";
  cur.fond = "photo";
  ouvrir(cur);
  choisi();
};
// Contact panel: full screen on iPhone, 300 points wide on Mac
const TELEPHONE =
    '<svg class="plat" viewBox="0 0 24 24"><path d="M7.200 3.200c-.6-.7-1.600-.8-2.300-.2L3.500 4.200c-.9.8-1.200 2-.9 3.200 1.800 6.900 7.100 12.200 14 14 1.200.3 2.400 0 3.200-.9l1.200-1.400c.6-.7.5-1.700-.2-2.300l-3.200-2.500c-.6-.5-1.500-.5-2.100 0l-1.300 1.100c-.4.3-.9.3-1.300.1a13 13 0 0 1-4.400-4.400c-.2-.4-.2-.9.1-1.300l1.100-1.300c.5-.6.5-1.500 0-2.100z"/></svg>',
  CAMERA =
    '<svg class="plat" viewBox="0 0 24 24"><rect x="1" y="5" width="15.500" height="14" rx="3.600"/><path d="M18 10.200v3.600l3.500 2.900c.6.500 1.500.1 1.500-.7V8c0-.8-.9-1.200-1.500-.7z"/></svg>',
  LETTRE =
    '<svg class="plat" viewBox="0 0 24 24"><path d="M1.700 5.800l8.800 8.500c.9.800 2.100.8 3 0l8.800-8.500c-.4-.5-1-.8-1.800-.8h-17c-.8 0-1.400.3-1.800.8zM1 7.300v9.400l4.900-4.700zM23 7.300v9.400L18.100 12zM1.800 18.300c.4.400 1 .7 1.700.7h17c.7 0 1.300-.3 1.700-.7L17 13.100l-2.400 2.300c-1.500 1.400-3.700 1.400-5.200 0L7 13.100z"/></svg>',
  IMAGES =
    '<svg viewBox="0 0 24 24"><path d="M5.500 16.500H5A2.500 2.500 0 0 1 2.500 14V7.500A2.500 2.500 0 0 1 5 5h9.500A2.500 2.500 0 0 1 17 7" /><rect class="plein2" x="6.500" y="8" width="15" height="11.500" rx="2.500"/><path class="creux" stroke-width=".6" d="M8 18l3.600-3.800 2.400 2.100 3-3.300 3.200 3.600V18z"/><circle class="creux" cx="11" cy="11.300" r=".9"/></svg>';
const FEUILLE = '<svg viewBox="0 0 24 24"><path d="M12 15V3.500M8 7l4-4 4 4M8 10.500H6.500v10h11v-10H16"/></svg>',
  AGENDA =
    '<svg viewBox="0 0 24 24"><rect x="4" y="5" width="16" height="14.500" rx="3"/><path d="M4.500 9.500h15" stroke-width="2.500"/><path d="M8 13h.01M12 13h.01M16 13h.01M8 16h.01M12 16h.01" stroke-width="1.800"/></svg>',
  LOUPE = '<svg viewBox="0 0 24 24"><circle cx="10" cy="10" r="6.500"/><path d="M15 15l5.500 5.500"/></svg>',
  CROIX = '<svg viewBox="0 0 24 24"><path d="M5.500 5.500l13 13M18.500 5.500l-13 13"/></svg>',
  FLECHE = '<svg viewBox="0 0 24 24"><path d="M14.500 5l-7 7 7 7"/></svg>';
let page = "";
function fiche(o) {
  const c = cur;
  if (!c) return;
  if (vif && !c.medias) {
    c.medias = visibles(c);
    Serveur.medias(c);
  }
  const num = (c.tel || "").replace(/ /g, ""),
    V = c.medias || visibles(c),
    groupe = c.membres,
    ph = V.filter((m) => m.photo && !m.colle),
    li = V.filter((m) => m.lien && (!vif || /^http/.test(m.lien.u))).reverse();
  const P = [
    [
      "infos",
      T.infos,
      ((groupe
        ? `<div class="ronds membres">${groupe.map((n, i) => `<div>${av({ n, img: c.visages?.[i] })}${ech(n.split(" ")[0])}</div>`).join("")}</div>`
        : num &&
          `<a class="carte" href="tel:${num}"><small>${T.mobile}</small>${ech(c.tel)}<em>${TELEPHONE}</em></a>${c.ne ? `<div class="carte"><small>${T.anniv}</small>${new Date(c.ne + "T12:00").toLocaleDateString(T.loc, { day: "numeric", month: "long" })}<em>${AGENDA}</em></div>` : ""}`) ||
        "") +
        (vif ? `<button class="carte" data-dedans>${T.chercherIci}<em>${LOUPE}</em></button>` : "") +
        `<button class="carte" data-aller>${T.allerA}<em>${AGENDA}</em></button>` +
        `<button class="carte" data-exporte>${T.exporter}<em>${FEUILLE}</em></button>`,
    ],
    [
      "fonds",
      T.fonds,
      `<div class="ronds">${FONDS()
        .map(
          ([k, t]) =>
            `<button data-fond="${k}"><span${Fond.NOMS.includes(k) ? ` style="background-image:url('${Fond.image(k, 321, 321)}')"` : ""}>${k == "photo" ? IMAGES : ""}</span><em>${COCHE}</em>${t}</button>`,
        )
        .join("")}</div>`,
    ],
    [
      "photos",
      T.photosO,
      ph.length &&
        `<div class="grille">${ph.map((m, i) => `<img loading="lazy" alt="" data-ph="${i}" src="${vue(m.photo, 480, 640)}">`).join("")}</div><p class="compte">${T.nbPhotos(ph.length)}</p>`,
    ],
    [
      "liens",
      T.liens,
      li.length &&
        `<div class="cartes">${li.map(({ lien: l }) => `<div style="background:${l.img ? l.c : "#535353"}"><span class="vue"${l.img ? ` style="background-image:url('${vue(l.img, 700, 466)}')"` : ""}>${l.img ? "" : BOUSSOLE}</span>${l.u ? `<a class="ou" href="${ech(l.u)}" target="_blank" rel="noopener noreferrer" aria-label="${ech(l.t)}"></a>` : ""}<span class="pied"${l.p ? ` style="background:${l.p}"` : ""}><strong>${ech(l.t)}</strong><small>${ech(l.d)}</small></span></div>`).join("")}</div>`,
    ],
  ].filter((x) => x[2]);
  const a = (h, t, i) => `<a ${h ? `href="${h}"` : "class=eteint"} aria-label="${t}">${i}</a>`;
  $("#fiche").innerHTML =
    `<div class="tete"><button class="verre rond" data-retour aria-label="${tel ? T.retour : T.fermer}">${tel ? FLECHE : CROIX}</button>${av(c)}<h2>${ech(c.n)}</h2><div class="actions">${a(num && "tel:" + num, T.appeler, TELEPHONE)}${a(num && "facetime:" + num, T.facetime, CAMERA)}${a(c.mail && "mailto:" + c.mail, T.ecrire, LETTRE)}</div><div class="onglets"><i class="verre"></i>${P.map(([k, t]) => `<button data-o="${k}">${t}</button>`).join("")}</div></div><div class="pages">${P.map(([k, , h]) => `<section data-page="${k}">${h}</section>`).join("")}</div>`;
  choisi();
  if (!P.some((x) => x[0] == o)) o = P[0][0];
  page = "";
  app.classList.add("fiche");
  onglet(o);
  $$("#fiche section").forEach((x) => (x.onscroll = () => x.dataset.page == page && reduit(x)));
  if (tel) Fond.pause = true;
  else panneau(300);
}
const reduit = (x) => $("#fiche").style.setProperty("--p", tel ? 0 : Math.min(1, Math.max(0, x.scrollTop / 67.5)).toFixed(3));
// Pages sit side by side and the pill slides: 0.25 s, as measured on macOS
function onglet(o) {
  const B = $$("#fiche [data-o]"),
    n = B.findIndex((b) => b.dataset.o == o),
    L = $$("#fiche section"),
    x = L[n],
    av = L.find((l) => l.dataset.page == page),
    pages = $("#fiche .pages"),
    i = $("#fiche .onglets i");
  if (!page) {
    pages.style.transition = i.style.transition = "none";
  }
  if (av) x.scrollTop = Math.min(67.5, av.scrollTop);
  page = o;
  B.forEach((b) => b.classList.toggle("on", b.dataset.o == o));
  i.style.left = B[n].offsetLeft + "px";
  i.style.width = B[n].offsetWidth + "px";
  pages.style.transform = `translateX(${-100 * n}%)`;
  B[n].scrollIntoView({ block: "nearest", inline: "nearest" });
  if (!av) {
    pages.offsetWidth;
    pages.style.transition = i.style.transition = "";
  }
  reduit(x);
}
// The panel slides in and pushes the messages: a damped spring measured frame by frame (ω = 20)
let large = 0,
  anim = 0;
function panneau(but) {
  cancelAnimationFrame(anim);
  const de = large,
    t0 = performance.now(),
    c = $("#app");
  c.style.setProperty("--df", but + "px");
  const pas = (t) => {
    const s = Math.max(0, t - t0) / 1000,
      p = calme.matches || s > 0.45 ? 1 : 1 - (1 + 20 * s) * Math.exp(-20 * s),
      bas = fil.scrollHeight - fil.scrollTop - fil.clientHeight;
    large = de + (but - de) * p;
    c.style.setProperty("--d", large + "px");
    formes();
    fil.scrollTop = fil.scrollHeight - fil.clientHeight - bas;
    degrade();
    if (p < 1) anim = requestAnimationFrame(pas);
  };
  pas(t0);
}
const calme = matchMedia("(prefers-reduced-motion:reduce)");
$("#qui").onclick = () => (!cur ? 0 : app.classList.contains("fiche") ? sortFiche() : fiche("infos"));
const sortFiche = () => {
  if (!app.classList.contains("fiche")) return;
  app.classList.remove("fiche");
  Fond.pause = false;
  panneau(0);
};
$("#fiche").onclick = (e) => {
  const b = e.target.closest("button"),
    ph = vif && e.target.dataset.ph;
  if (ph) voir(cur.medias.filter((m) => m.photo && !m.colle)[ph]);
  if (!b) return;
  if ("retour" in b.dataset) sortFiche();
  else if ("exporte" in b.dataset) Papier.choisir(cur);
  else if ("dedans" in b.dataset) Recherche.chez(cur);
  else if ("aller" in b.dataset) Recherche.allerA(cur);
  else if ("o" in b.dataset) onglet(b.dataset.o);
  else if ("fond" in b.dataset) change(b.dataset.fond);
};
$("#bas").onclick = () => Serveur.fin(cur);
$("#reglages").onclick = () => reglages();
function reglages() {
  const c = (k, t) => `<label>${t}<input type="checkbox" data-k="${k}" ${G[k] ? "checked" : ""}></label>`,
    i = (k, t, p = "", y = "text") => `<label>${t}<input data-s="${k}" type="${y}" placeholder="${p}" autocomplete="off"></label>`,
    s = (k, t, L) =>
      `<label>${t}<select data-k="${k}">${L.map(([a, b]) => `<option value="${a}" ${G[k] == a ? "selected" : ""}>${b}</option>`).join("")}</select></label>`;
  if (vif) for (const k of ["photos", "videos"]) G[k] = Serveur.etat[k] !== false;
  feuille(
    `<header>${T.titreReglages}</header><div class="groupe" style="margin-top:16px">${s("langue", T.langue, [
      ["auto", T.auto],
      ["fr", "Français"],
      ["en", "English"],
    ])}${s("teinte", T.couleur, Object.entries(T.teintes))}</div><h3>${T.messages}</h3><div class="groupe">${c("photos", T.photos)}${c("videos", T.videos)}${c("garder", T.garder)}</div>${vif ? Serveur.macs() : `<h3>${T.connexion}</h3><div class="groupe">${c("sso", T.activer)}${i("adresse", T.adresse, "https://id.example.com")}${i("client", T.client)}${i("secret", T.secret, "", "password")}${c("mdp", T.motdepasse)}</div>`}<div class="groupe" style="margin-top:20px"><button data-sortir>${T.sortir}</button></div>`,
  );
}
$("#sheet").onclick = (e) => {
  const b = e.target.closest("button");
  if (!b) return;
  if ("ok" in b.dataset) ferme();
  else if ("sortir" in b.dataset) {
    ferme();
    vif
      ? Appareil.avise(false)
          .then(() => Serveur.demande("POST", "/api/logout"))
          .then(() => location.reload())
      : app.classList.add("login");
  } else if ("agir" in b.dataset) Serveur[b.dataset.agir](b);
  else if ("relier" in b.dataset) Serveur.relie();
  else if ("oter" in b.dataset)
    b.dataset.sur
      ? Serveur.demande("DELETE", "/api/devices/" + b.dataset.oter)
          .then(() => Serveur.demande("GET", "/api/status"))
          .then((x) => {
            Serveur.etat = x;
            reglages();
          })
      : ((b.dataset.sur = 1), (b.textContent = T.sur));
  else if ("fond" in b.dataset) change(b.dataset.fond);
};
$("#sheet").onchange = (e) => {
  const k = e.target.dataset.k;
  if (e.target.id == "avis") return Appareil.bascule(e.target);
  if (!k) return;
  garde(k, e.target.type == "checkbox" ? e.target.checked : e.target.value);
  if (vif && (k == "photos" || k == "videos")) {
    Serveur.etat[k] = e.target.checked;
    Serveur.demande("POST", "/api/options", { [k]: e.target.checked });
  }
  if (k == "langue") {
    textes();
    if (vif) Serveur.demande("POST", "/api/account", { lang: racine.lang });
    cur && ouvrir(cur);
    reglages();
  }
  if (k == "teinte") theme();
  if (k == "garder" && cur) ouvrir(cur);
};
addEventListener("keydown", (e) => {
  if (e.key == "Escape") {
    if (Papier.ouvert) return Papier.ferme();
    const g = $("#grand");
    if (g) return g.remove();
    ferme();
    sortFiche();
  }
  if (e.key == "," && !Papier.ouvert && (e.metaKey || e.ctrlKey)) {
    e.preventDefault();
    reglages();
  }
});
$("#retour").onclick = () => {
  Effets.stop();
  app.classList.remove("ouvert");
  sortFiche();
};
const entrer = () => {
  app.classList.remove("login");
  const n = $("#noir");
  n.style.animation = "none";
  n.offsetWidth;
  n.style.animation = "";
};
$("#login").onsubmit = (e) => {
  e.preventDefault();
  if (vif) return Serveur.entre();
  $("#p").value = "";
  entrer();
};
$("#sso").onclick = entrer;

// --- language, theme, layout
function textes() {
  const l = G.langue != "auto" ? G.langue : (navigator.language || "en").startsWith("fr") ? "fr" : "en";
  T = LANGUES[l];
  racine.lang = l;
  $$("[data-t]").forEach((e) => (e.textContent = T[e.dataset.t]));
  $$("[data-p]").forEach((e) => (e.placeholder = T[e.dataset.p]));
  $("#cherche").placeholder = T.chercher;
  $("#bas").ariaLabel = T.derniers;
  if (vif) Recherche.montre();
  $("#filtre").ariaLabel = T.filtrer;
  $("#retour").ariaLabel = T.retour;
}
const nuit = matchMedia("(prefers-color-scheme:dark)"),
  contraste = matchMedia("(prefers-contrast:more)");
function theme() {
  if (Papier.ouvert) return;
  racine.dataset.theme = nuit.matches ? "dark" : "light";
  const c = TEINTES[G.teinte] || TEINTES.blue;
  racine.style.setProperty("--accent", (contraste.matches && c[2 + nuit.matches]) || c[+nuit.matches]);
}
nuit.onchange = contraste.onchange = theme;
function taille() {
  if (Papier.ouvert) return;
  const avant = tel;
  tel = innerWidth < 700;
  if (avant != tel) Effets.stop();
  app.classList.toggle("tel", tel);
  if (avant != tel) {
    sortFiche();
    liste();
    // voice messages and polls are not drawn the same way
    if (cur && rows.firstChild) dessine(cur);
  }
  formes();
  degrade();
}
addEventListener("resize", taille);
Fond.init($("#fond"));
textes();
theme();
taille();
if (vif) {
  app.classList.add("vif");
  Serveur.debut();
} else ouvrir(cur);
