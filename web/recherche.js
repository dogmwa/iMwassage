// Search through every message: words, a person, dates, or only photos and links. Needs the server.
const Recherche = {
  genre: "", // "photos" or "links"
  qui: null, // { id, name }
  dans: null, // a conversation
  de: "",
  a: "",
  mots: "",
  trouve: null,
  plus: false,
  n: 40,
  get filtre() {
    return !!(this.genre || this.qui || this.dans || this.de || this.a);
  },
  get active() {
    return vif && (this.filtre || !!this.mots);
  },
  jour: (j, d) => +new Date(j + d),

  montre() {
    const on = this.active || document.activeElement == $("#cherche"),
      p = (k, t, x, oter) =>
        `<button class="verre ${x ? "on" : ""}" data-f="${k}" aria-pressed="${!!x}">${ech(x && oter ? x : t)}${x && oter ? CROIX : ""}</button>`,
      dates =
        this.de && this.de == this.a ? this.court(this.de) : [this.de && this.court(this.de), this.a && this.court(this.a)].map((x) => x || "…").join(" – ");
    $("#filtres").innerHTML =
      p("photos", T.photosO, this.genre == "photos") +
      p("links", T.liens, this.genre == "links") +
      p("qui", T.personne, this.qui?.name, 1) +
      p("dates", T.dates, (this.de || this.a) && dates, 1) +
      (this.dans ? p("dans", "", this.dans.n, 1) : "");
    app.classList.toggle("cherche", vif && on);
  },
  court: (j) => new Date(j + "T12:00").toLocaleDateString(T.loc, { day: "numeric", month: "short", year: "2-digit" }),
  appuie(b) {
    const k = b.dataset.f;
    if (k == "photos" || k == "links") this.genre = this.genre == k ? "" : k;
    else if (k == "dans") this.dans = null;
    else if (k == "qui") {
      if (!this.qui) return this.choisitQui();
      this.qui = null;
    } else {
      if (!this.de && !this.a) return this.choisitDates();
      this.de = this.a = "";
    }
    this.lance(0);
  },
  async choisitQui() {
    const L = [{ id: "me", name: T.vous, unknown: 1 }, ...(await Serveur.demande("GET", "/api/people"))];
    feuille(
      `<header>${T.personne}</header><div class="groupe" style="margin-top:16px"><label><input id="quiCherche" type="search" placeholder="${T.chercher}" autocomplete="off"></label></div><div class="groupe gens" style="margin-top:16px"></div>`,
    );
    const q = $("#quiCherche"),
      montre = () => {
        const f = plat(q.value.trim());
        $("#sheet .gens").innerHTML = L.map((w, i) =>
          plat(w.name).includes(f)
            ? `<button data-w="${i}"><span class="suite">${av({ n: w.name, num: w.unknown, img: Serveur.visage(w) })}<span>${ech(w.name)}</span></span></button>`
            : "",
        ).join("");
      };
    q.oninput = montre;
    montre();
    if (!tel) q.focus();
    $("#sheet .gens").onclick = (e) => {
      const b = e.target.closest("[data-w]");
      if (!b) return;
      this.qui = L[b.dataset.w];
      ferme();
      this.lance(0);
    };
  },
  choisitDates() {
    const a = Papier.jour(new Date());
    Serveur.remplir(
      T.dates,
      `<div class="groupe" style="margin-top:16px">${Serveur.champ("de", T.du, "", `type="date" max="${a}"`)}${Serveur.champ("a", T.au, a, `type="date"`)}</div>`,
      async (v) => {
        if (v.de && v.a && v.de > v.a) throw Error("dates");
        this.de = v.de;
        this.a = v.a;
        ferme();
        this.lance(0);
      },
      T.chercher,
      ferme,
    );
  },
  // "Search in this conversation", from its panel
  chez(c) {
    this.dans = c;
    sortFiche();
    app.classList.remove("ouvert");
    this.lance(0);
    setTimeout(() => $("#cherche").focus(), tel ? 350 : 0);
  },
  lance(pause = 200, n = 40) {
    this.mots = $("#cherche").value.trim();
    this.montre();
    clearTimeout(this.delai);
    this.n = n;
    if (!this.active) {
      this.trouve = null;
      liste();
      return;
    }
    const cle = (this.cle = {});
    this.delai = setTimeout(async () => {
      const p = new URLSearchParams({ q: this.mots, kind: this.genre, who: this.qui?.id || "", limit: n });
      if (this.dans) p.set("chat", this.dans.id);
      if (this.de) p.set("from", this.jour(this.de, "T00:00"));
      if (this.a) p.set("to", this.jour(this.a, "T23:59:59.999") + 1);
      try {
        const r = await Serveur.demande("GET", "/api/search?" + p);
        if (cle != this.cle) return;
        this.trouve = r.hits.filter((h) => G.garder || !h.deleted);
        this.plus = r.more && n < 200;
      } catch {
        if (cle != this.cle) return;
        this.trouve = [];
        this.plus = false;
      }
      const haut = $("#liste").scrollTop;
      liste();
      if (n > 40) $("#liste").scrollTop = haut;
    }, pause);
    liste();
  },
  // the words found stand out in the text
  marque(t) {
    const M = this.mots.split(/\s+/).map(plat).filter(Boolean),
      L = [...t],
      P = L.map(plat),
      gras = new Set(),
      tout = P.join(""),
      ou = P.flatMap((x, i) => Array(x.length).fill(i));
    for (const m of M) for (let i = tout.indexOf(m); i >= 0; i = tout.indexOf(m, i + m.length)) for (let k = i; k < i + m.length; k++) gras.add(ou[k]);
    return L.map((c, i) => {
      const g = gras.has(i);
      return (g && !gras.has(i - 1) ? "<mark>" : "") + ech(c) + (g && !gras.has(i + 1) ? "</mark>" : "");
    }).join("");
  },
  page() {
    if (!this.trouve) return `<p class="vide">…</p>`;
    const H = this.trouve.map((h) => ({ h, c: C.find((c) => c.id == h.chat) })).filter((x) => x.c),
      suite = this.plus ? `<button class="lien suivants" data-suite>${T.suivants}</button>` : "",
      noms = this.filtre ? [] : C.filter((c) => plat(c.n).includes(plat(this.mots)));
    if (this.genre == "photos") {
      const P = H.flatMap(({ h, c }) => h.parts.map((p) => ({ h, c, m: p.k == "file" ? Serveur.partie(p, c) : {} }))).filter((x) => x.m.photo && !x.m.colle);
      return P.length
        ? `<div class="trouvees">${P.map(({ h, c, m }) => `<button data-h="${h.date}" data-hc="${c.id}" data-hi="${ech(h.id)}" aria-label="${ech(c.n)}, ${quand(new Date(h.date))}"><img loading="lazy" alt="" src="${m.photo}">${m.video ? LECTURE : ""}</button>`).join("")}</div>${suite}`
        : `<p class="vide">${T.rien}</p>`;
    }
    const ligne = ({ h, c }) => {
      const L = h.parts.map((p) => Serveur.partie(p, c)).filter(Boolean),
        l = this.genre == "links" && L.find((m) => m.lien)?.lien,
        t = l ? l.t : h.text || resume(L[0] || {}),
        qui = h.me ? T.vous + " : " : c.membres ? (h.who?.name || "").split(" ")[0] + " : " : "";
      return `<button class="conv" data-h="${h.date}" data-hc="${c.id}" data-hi="${ech(h.id)}">${av(c)}<span class="tx"><span class="l"><b>${ech(c.n)}</b><time>${quand(new Date(h.date))}${CHEVRON}</time></span><p>${ech(qui)}${this.marque(t)}</p></span></button>`;
    };
    return (
      (noms.length ? `<h4>${T.conversations}</h4>${noms.slice(0, 6).map(rang).join("")}` : "") +
      (H.length ? `${noms.length ? `<h4>${T.messages}</h4>` : ""}${H.map(ligne).join("")}${suite}` : "") +
      (noms.length || H.length ? "" : `<p class="vide">${T.rien}</p>`)
    );
  },
  clic(e) {
    if (e.target.closest("[data-suite]")) return this.lance(0, Math.min(200, this.n + 80));
    const b = e.target.closest("[data-h]");
    if (!b) return;
    const c = C.find((c) => c.id == b.dataset.hc);
    app.classList.add("ouvert");
    if (c != cur) ouvrir(c);
    Serveur.saute(c, +b.dataset.h, b.dataset.hi);
  },
  // jump to a day, from the panel of a conversation
  allerA(c) {
    Serveur.remplir(
      T.allerA,
      `<div class="groupe" style="margin-top:16px">${Serveur.champ("jour", T.date, "", `type="date" max="${Papier.jour(new Date())}"`)}</div><p class="aide" style="margin-top:12px">${T.aideAller}</p>`,
      async (v) => {
        if (!v.jour) throw Error("dates");
        ferme();
        if (tel) sortFiche();
        await this.auJour(c, this.jour(v.jour, "T00:00"));
      },
      T.aller,
      ferme,
    );
  },
  auJour(c, d) {
    if (vif) return Serveur.saute(c, d);
    const i = visibles(c).findIndex((m) => +m.d >= d);
    montreMessage(i < 0 ? visibles(c).length - 1 : i);
  },
};
// without accents or capitals, as the server does
const plat = (s) => s.normalize("NFKD").replace(/\p{M}/gu, "").replace(/’/g, "'").toLowerCase();
