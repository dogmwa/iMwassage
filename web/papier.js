// Save a conversation as PDF. The page becomes a light sheet without controls, and the browser saves it.
const Papier = {
  ouvert: false,
  MAX: 5000,
  jour: (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`,
  long: (d) => d.toLocaleDateString(T.loc, { day: "numeric", month: "long", year: "numeric" }),
  tete(d) {
    return `<b>${d.toLocaleDateString(T.loc, { weekday: "long", day: "numeric", month: "long", year: "numeric" })}</b>${T.a}${heure(d)}`;
  },
  choisir(c) {
    const a = new Date(),
      de = new Date();
    de.setFullYear(a.getFullYear() - 1);
    Serveur.remplir(
      T.exporter,
      `<div class="groupe" style="margin-top:16px">${Serveur.champ("de", T.du, this.jour(de), 'type="date"')}${Serveur.champ("a", T.au, this.jour(a), 'type="date"')}</div><p class="aide" style="margin-top:12px">${T.aideExport}</p>`,
      async (v) => {
        const x = new Date(v.de + "T00:00"),
          y = new Date(v.a + "T23:59:59.999");
        if (!(x <= y)) throw Error("dates");
        const L = await this.cueille(c, +x, +y);
        if (!L.length) throw Error("vide");
        await this.montre(c, L, x, y);
      },
      T.continuer,
      ferme,
    );
  },
  // every message of the period, oldest first
  async cueille(c, de, a) {
    if (!vif) return visibles(c).filter((m) => m.d >= de && m.d <= a);
    let L = [],
      avant = a + 1;
    const vus = new Set();
    for (;;) {
      const r = await Serveur.demande("GET", `/api/conversations/${c.id}?limit=500&before=${avant}`),
        N = r.messages.filter((m) => m.date >= de && !vus.has(m.id));
      N.forEach((m) => vus.add(m.id));
      L = [...N, ...L];
      if (L.length > this.MAX) throw Error("long");
      if (!r.more || !N.length || r.messages[0].date < de) break;
      avant = r.messages[0].date + 1;
    }
    return visibles({ m: Serveur.messages(L, c) });
  },
  async montre(c, L, de, a) {
    ferme();
    sortFiche();
    Effets.stop();
    this.ouvert = true;
    this.avant = { c, titre: document.title, vue: $("meta[name=viewport]").content };
    $("meta[name=viewport]").content = "width=700";
    racine.classList.add("papier");
    racine.dataset.theme = "light";
    tel = false;
    app.classList.remove("tel", "nuit");
    Fond.met("");
    $("#chat").style.backgroundImage = "";
    document.title = `${c.n} ${this.jour(de)} ${this.jour(a)}`.replace(/[\\/:*?"<>|]/g, " ");
    // a date for each new day; an effect cannot be replayed on paper, and invisible ink would be lost
    cur = { ...c, m: L.map((m, i) => ({ ...m, effet: null, tete: m.tete || !i || this.jour(m.d) != this.jour(L[i - 1].d) })), charge: true, fond: "" };
    dessine(cur);
    rows.insertAdjacentHTML(
      "afterbegin",
      `<header><h1>${ech(c.n)}</h1><p>${[c.tel, T.periode(this.long(de), this.long(a)), T.nbMessages(L.length)].filter(Boolean).map(ech).join("<br>")}</p></header>`,
    );
    const o = document.createElement("div");
    o.id = "outils";
    o.innerHTML = `<button class="doux">${T.fermer}</button><button class="plein" disabled>${T.prepare}</button>`;
    document.body.append(o);
    const [non, oui] = o.children;
    non.onclick = () => this.ferme();
    oui.onclick = () => print();
    scrollTo(0, 0);
    // photos first: one still on its way would be missing from the PDF
    const U = new Set(
      [...$$("#rows [style*=url]")]
        .flatMap((x) => [...x.style.backgroundImage.matchAll(/url\("(.+?)"\)/g)].map((m) => m[1]))
        .concat($$("#rows img").map((x) => x.src)),
    );
    await Promise.all([
      document.fonts?.ready,
      ...[...U].map(
        (u) =>
          new Promise((f) => {
            const i = new Image();
            i.onload = i.onerror = f;
            i.src = u;
          }),
      ),
    ]);
    formes();
    oui.disabled = false;
    oui.textContent = T.pdf;
  },
  ferme() {
    if (!this.ouvert) return;
    this.ouvert = false;
    $("#outils")?.remove();
    const { c, titre, vue } = this.avant;
    racine.classList.remove("papier");
    document.title = titre;
    $("meta[name=viewport]").content = vue;
    theme();
    cur = C.find((x) => x.id == c.id) || C[0];
    taille();
    ouvrir(cur);
    if (vif && !cur.charge) Serveur.charge(cur);
  },
};
