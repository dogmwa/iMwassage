// Link with the server. Opened on its own, the page shows the invented conversations and this file does nothing.
const Serveur = {
  vif: "live" in document.documentElement.dataset,
  trouve: null,
  etat: {},
  async demande(m, u, d) {
    const brut = d instanceof Blob,
      r = await fetch(u, {
        method: m,
        redirect: "manual",
        headers: d && !brut ? { "content-type": "application/json" } : {},
        body: d && (brut ? d : JSON.stringify(d)),
      }),
      j = await r.json().catch(() => ({}));
    if (r.type == "opaqueredirect") this.dehors();
    if (r.status == 401) {
      this.porte();
      throw Error("porte");
    }
    if (!r.ok) throw Error(j.error || r.status);
    return j;
  },

  async hello() {
    const r = await fetch("/api/hello", { redirect: "manual" });
    if (r.type == "opaqueredirect") this.dehors();
    return r.json();
  },
  // the sign-in page in front wants to see someone: loading the page again leads there. Not in a loop
  dehors() {
    try {
      if (Date.now() - (sessionStorage.dehors || 0) > 3e4) {
        sessionStorage.dehors = Date.now();
        location.reload();
      }
    } catch {}
    throw Error("dehors");
  },

  // --- the door. Four faces: sign-in, first account (code), invitation (link), new password
  billet: "",
  async porte() {
    const h = await this.hello(),
      p = $("#login p"),
      lien = /^#ticket=([0-9a-f]{64}|[0-9a-z]{4}-?[0-9a-z]{4})$/i.exec(location.hash)?.[1];
    this.sourd();
    if (h.signed && !lien) return location.reload(); // another sign-in, in front, has closed the session
    let t = null,
      mode = h.ready ? "entree" : "neuf";
    if (lien && h.ready)
      try {
        t = await this.demande("POST", "/api/ticket", { ticket: lien });
        this.billet = lien;
        mode = t.new ? "invite" : "change";
      } catch {
        history.replaceState(null, "", "/");
        if (h.signed) return location.reload();
        p.textContent = T.erreurs.ticket;
      }
    this.montreEntree(mode, h);
    const raison = /^#sso=([a-z]+)$/.exec(location.hash)?.[1];
    if (raison) {
      history.replaceState(null, "", "/");
      p.textContent = this.raison(raison);
    }
    if (t) {
      $("#m").value = t.email || "";
      p.textContent = t.new ? T.invite : T.change.replace("{qui}", t.name);
    }
  },
  raison: (r) => T.erreurs["sso-" + r] || T.erreurs["sso-provider"],
  montreEntree(mode, h = this.h) {
    this.h = h;
    this.mode = mode;
    const L = $("#login"),
      neuf = mode != "entree" && mode != "oublie";
    L.className =
      mode +
      (mode == "entree" && h.one ? " seul" : "") +
      (mode == "entree" && h.mail ? " poste" : "") +
      (h.sso && (mode == "entree" || mode == "invite") ? " unique" + (h.password ? "" : " sansmdp") : "");
    $("#sso").textContent = T.sso.replace("Pocket ID", h.sso);
    $("#sso").className = h.password ? "lien" : "plein";
    $("#sso").onclick = () => (location.href = `/sso?lang=${racine.lang}` + (mode == "invite" ? `&ticket=${this.billet}` : ""));
    if (mode == "neuf") $("#login p").textContent = T.bienvenue;
    if (mode == "oublie") $("#login p").textContent = T.oublie;
    $("#p").placeholder = neuf ? T.nouveau : T.mdp;
    $("#p").autocomplete = neuf ? "new-password" : "current-password";
    $("#login .plein").textContent = mode == "oublie" ? T.envoyer : mode == "neuf" || mode == "invite" ? T.creer : T.entrer;
    $("#oubli").onclick = () =>
      h.one
        ? this.demande("POST", "/api/forgot", { name: "" }).then(
            () => ($("#login p").textContent = T.parti),
            (e) => ($("#login p").textContent = T.erreurs[e.message] || T.erreurs.reseau),
          )
        : this.montreEntree("oublie");
    app.classList.add("login");
    [...$$("#login input")].find((x) => x.offsetParent)?.focus();
  },
  async entre() {
    const p = $("#login p"),
      v = (x) => $(x).value.trim(),
      pw = $("#p").value;
    try {
      if (this.mode == "oublie") {
        await this.demande("POST", "/api/forgot", { name: v("#u") });
        this.montreEntree("entree");
        p.textContent = T.parti;
        return;
      }
      if (this.mode == "entree") await this.demande("POST", "/api/login", { name: v("#u"), password: pw });
      else await this.demande("POST", "/api/join", { ticket: this.billet || v("#k"), name: v("#u"), email: v("#m"), password: pw, lang: racine.lang });
      this.billet = "";
      history.replaceState(null, "", "/");
      for (const x of $$("#login input")) x.value = "";
      entrer();
      await this.debut();
    } catch (e) {
      p.textContent = T.erreurs[e.message] || T.erreurs.reseau;
    }
  },
  async debut() {
    let h;
    try {
      h = await this.hello();
    } catch {
      // no network: the page opened from what the browser keeps
      $("#liste").innerHTML = `<p class="vide">${T.horsligne}</p>`;
      app.classList.add("vierge");
      clearTimeout(this.encore);
      this.encore = setTimeout(() => this.debut(), 8000);
      return;
    }
    if (!h.signed || /^#ticket=/.test(location.hash)) return this.porte();
    this.h = h;
    const raison = /^#sso=([a-z]+)$/.exec(location.hash)?.[1];
    if (raison) {
      history.replaceState(null, "", "/");
      feuille(`<header>${ech(h.sso || "")}</header><p class="aide" style="margin-top:16px">${this.raison(raison)}</p>`);
    }
    await this.liste();
    if (cur) ouvrir(cur);
    if (!this.lienChat() && cur && !tel) this.charge(cur);
    this.ecoute();
    Appareil.debut();
  },
  // a notification opens its conversation: /#chat=12
  lienChat() {
    const id = /^#chat=(\d+)$/.exec(location.hash)?.[1];
    if (!id) return false;
    history.replaceState(null, "", "/");
    return this.va(id);
  },
  va(id) {
    const c = C.find((c) => c.id == id);
    if (!c) return false;
    ferme();
    sortFiche();
    app.classList.add("ouvert");
    c.nl = 0;
    ouvrir(c);
    this.choisit(c);
    return true;
  },
  // the server says when something changes. A look from time to time stays useful if a proxy holds these lines back
  ecoute() {
    this.sourd();
    const s = (this.ligneDirecte = new EventSource("/api/live"));
    s.onmessage = () => {
      clearTimeout(this.bientot);
      this.bientot = setTimeout(() => this.regarde(), 250);
    };
    let n = 0;
    this.montre = setInterval(() => {
      if (document.hidden) return;
      if (s.readyState == 2) this.ecoute();
      if (s.readyState != 1 || ++n % 3 == 0) this.regarde();
    }, 20000);
  },
  sourd() {
    clearInterval(this.montre);
    this.ligneDirecte?.close();
    this.ligneDirecte = null;
  },
  async regarde() {
    if (Papier.ouvert) return;
    if (this.lit) return void (this.relire = true);
    this.lit = true;
    try {
      await this.lis();
    } catch {
    } finally {
      this.lit = false;
      if (this.relire) {
        this.relire = false;
        this.regarde();
      }
    }
  },
  async lis() {
    const avant = this.etat.change;
    this.etat = await this.demande("GET", "/api/status");
    if (this.etat.change == avant) return;
    await this.liste();
    if (cur && !cur.charge && !tel) {
      ouvrir(cur);
      return this.charge(cur);
    }
    // what is on screen is read
    if (cur?.nl && !document.hidden && (!tel || app.classList.contains("ouvert"))) {
      this.lu(cur);
      cur.nl = 0;
      liste();
    }
    if (cur?.charge && !cur.tard) {
      const pos = fil.scrollHeight - fil.scrollTop - fil.clientHeight;
      await this.charge(cur, pos);
    }
  },

  // --- list
  nom: (w) => w.name,
  visage: (w) => (w?.contact ? `/api/portraits/${w.contact}` : ""),
  async liste() {
    this.etat = await this.demande("GET", "/api/status");
    const L = await this.demande("GET", "/api/conversations"),
      vieux = new Map(C.map((c) => [c.id, c])),
      lus = this.lus();
    C.length = 0;
    for (const x of L) {
      const id = String(x.id),
        c = vieux.get(id) || { id, m: [] },
        M = x.members;
      Object.assign(c, {
        n: x.name || M.map((w) => w.name.split(" ")[0]).join(", ") || "?",
        num: x.unknown,
        sms: x.sms,
        tel: x.phone || "",
        mail: x.email || "",
        ne: x.birthday || "",
        img: x.photo ? `/api/files/${x.photo}/original` : this.visage(x),
        emo: (x.group && !x.photo && (x.name || "").match(/\p{Extended_Pictographic}/u)?.[0]) || "",
        membres: x.group ? M.map(this.nom) : null,
        visages: M.map(this.visage),
        fond: x.background || "",
        image: x.background == "photo" ? `/api/files/look-${id}/original?${this.etat.change}` : "",
        sup: x.deleted,
        nl: x.unread > 0 && x.last.date > (lus[id] || 0),
        fin: x.last.date,
      });
      if (!c.charge)
        c.m = [
          {
            me: x.last.me,
            d: new Date(x.last.date),
            ...this.partie(
              x.last.kind == "file"
                ? { k: "file", file: x.last.file }
                : { k: ["poll", "touch", "place"].includes(x.last.kind) ? x.last.kind : "text", t: x.last.text },
              c,
            ),
          },
        ];
      C.push(c);
    }
    cur = C.find((c) => c.id == cur?.id) || C[0];
    app.classList.toggle("vierge", !C.length);
    liste();
  },
  lus() {
    try {
      return JSON.parse(localStorage.iMwassageLus || "{}");
    } catch {
      return {};
    }
  },
  lu(c) {
    const l = this.lus();
    l[c.id] = c.fin;
    try {
      localStorage.iMwassageLus = JSON.stringify(l);
    } catch {}
  },

  // --- messages: what the server gives becomes what the page draws
  effets: {
    slam: "claque",
    loud: "fort",
    gentle: "doux",
    ink: "encre",
    confetti: "confettis",
    echo: "echo",
    fireworks: "artifice",
    balloons: "ballons",
    heart: "coeur",
    lasers: "lasers",
    spotlight: "projecteur",
    celebration: "fete",
  },
  signes: { love: "coeur", like: "oui", dislike: "non", laugh: "haha", emphasize: "ex", question: "quoi" },
  poids: (n) => (n > 1e6 ? (n / 1e6).toLocaleString(T.loc, { maximumFractionDigits: 1 }) + " Mo" : Math.ceil(n / 1e3) + " ko"),
  fichier(f) {
    const u = `/api/files/${f.id}/`,
      t = f.mime || "",
      r = f.w && f.h ? Math.min(3, Math.max(0.4, f.w / f.h)) : 0.75,
      montrable = /^image\/(jpeg|png|gif|webp)$/.test(t),
      vue = f.preview ? u + "preview" : montrable ? u + "original" : "";
    if (!f.have) return { t: "", attend: /^image/.test(t) ? T.photo : /^video/.test(t) ? T.video : f.name || T.fichier };
    if (/^audio/.test(t))
      return { t: "", voix: Math.max(1, Math.round(f.seconds || 1)), barres: f.bars?.split(",").map(Number), son: u + (f.preview ? "preview" : "original") };
    if (/^video/.test(t)) return { t: "", photo: vue || "/vide", r, video: u + "original" };
    if (/^image/.test(t) && vue) return { t: "", photo: vue, r, colle: f.sticker, grande: montrable ? u + "original" : vue };
    return { t: "", lien: { t: f.name || T.fichier, d: this.poids(f.size), c: "#535353", u: u + "original" } };
  },
  partie(p, c) {
    const qui = p.who?.name || "",
      site = (u) => {
        try {
          return new URL(u).hostname.replace(/^www\./, "");
        } catch {
          return "";
        }
      };
    if (p.k == "file") return this.fichier(p.file || {});
    if (p.k == "link") {
      const F = (p.files || []).filter((f) => f.have && /^image/.test(f.mime || "image/")),
        g = F.find((f) => f.w >= 200),
        i = F.find((f) => f != g),
        v = (f) => `/api/files/${f.id}/${f.preview ? "preview" : "original"}`;
      return {
        t: "",
        lien: { t: p.title || p.url, d: p.site || site(p.url), c: "#535353", u: /^https?:/.test(p.url) ? p.url : "", img: g && v(g), ico: i && !g && v(i) },
      };
    }
    if (p.k == "app") return { t: "", lien: { t: p.t || T.apps[p.name] || p.name || T.appli, d: (p.t && p.name) || p.sub || T.appli, c: "#535353" } };
    if (p.k == "poll")
      return {
        t: "",
        sondage: (p.options || []).map((o) => ({ t: o.t, moi: o.me, votes: o.votes.map((w) => ({ n: w.name, num: w.unknown, img: this.visage(w) })) })),
      };
    if (p.k == "touch") return { t: "", touche: p };
    if (p.k == "place") return { t: "", lieu: { ...p, texte: p.t || T.position } };
    if (p.k == "unsent") return { note: T.annule };
    if (p.k == "note") return T.notes[p.what] && { note: T.notes[p.what](qui, p.t || "") };
    return { t: p.t || "", mod: p.before };
  },
  messages(L, c) {
    const S = [];
    let avant = 0;
    for (const x of L) {
      const P = x.parts.map((p) => [p, this.partie(p, c)]).filter((y) => y[1]),
        de = c.membres && !x.me ? this.place(c, x.who) : 0;
      let base = S.length;
      P.forEach(([p, o], i) => {
        const m = { id: x.id, me: +x.me, t: "", d: new Date(x.date), de, del: x.deleted ? 1 : 0, ...o };
        if (x.date - avant > 36e5 && !i) m.tete = 1;
        avant = x.date;
        if (m.note) m.note = ech(m.note.replace("{qui}", x.me ? T.vous : x.who?.name || c.n));
        if (x.reply && !i) {
          const r = x.reply,
            av = S.at(-1);
          if (av?.id == r.id && !m.tete && !x.me) m.rep = 1;
          else m.cite = { me: +r.me, t: r.kind == "poll" ? T.sondage : r.kind == "touch" ? T.touche : r.text || (r.file ? resume(this.fichier(r.file)) : "") };
        }
        if (x.effect && i == P.length - 1) m.effet = this.effets[x.effect];
        if (x.read) m.vu = new Date(x.read);
        S.push(m);
      });
      for (const r of x.reactions) {
        const k = P.findIndex(([p]) => p.i == r.part),
          m = S[base + Math.max(0, k)];
        if (!m || m.note) continue;
        m.re = this.signes[r.kind] || r.kind;
        m.par = r.me ? null : c.membres ? this.place(c, r.who) : 0;
        (m.toutes ??= []).push([m.re, m.par]);
      }
    }
    const d = S.findLast((m) => m.me && m.vu);
    if (d) d.lu = 1;
    return S;
  },
  place(c, w) {
    if (!w) return 0;
    let i = c.membres.indexOf(w.name);
    if (i < 0) {
      i = c.membres.push(w.name) - 1;
      c.visages[i] = this.visage(w);
    }
    return i;
  },
  async charge(c, pos = 0) {
    const n = c.tard ? 80 : Math.min(500, Math.max(80, c.brut?.length || 0)),
      r = await this.demande("GET", `/api/conversations/${c.id}?limit=${n}`);
    const neuf = JSON.stringify(r.messages),
      deja = c.charge && !c.tard;
    if (deja && c.texte == neuf) return;
    // far back in the past, the oldest ones already shown stay
    const vieux = deja && c.brut.length > n ? c.brut.filter((m) => m.date < r.messages[0]?.date) : [];
    Object.assign(c, { brut: [...vieux, ...r.messages], plus: vieux.length ? c.plus : r.more, charge: true, tard: false, texte: neuf });
    c.m = this.messages(c.brut, c);
    if (c != cur) return;
    if (!deja) return ouvrir(c);
    dessine(c);
    fil.scrollTop = fil.scrollHeight - fil.clientHeight - (pos > 40 ? pos : 0);
    degrade();
  },
  // lands on a message, or on the first one after a date
  async saute(c, date, id) {
    const r = await this.demande("GET", `/api/conversations/${c.id}?around=${date}&limit=80`);
    Object.assign(c, { brut: r.messages, plus: r.more, tard: r.later, charge: true, texte: "" });
    c.m = this.messages(c.brut, c);
    if (c != cur) return;
    ouvrir(c);
    const V = visibles(c),
      i = V.findIndex((m) => (id ? m.id == id : +m.d >= date));
    this.occupe = true;
    montreMessage(i < 0 ? V.length - 1 : i);
    requestAnimationFrame(() => (this.occupe = false));
  },
  fin(c) {
    return this.charge(c);
  },
  async apres() {
    const c = cur;
    if (!c?.tard || this.occupe) return;
    this.occupe = true;
    try {
      const r = await this.demande("GET", `/api/conversations/${c.id}?limit=150&after=${c.brut.at(-1).date}`),
        la = new Set(c.brut.map((m) => m.id)),
        N = r.messages.filter((m) => !la.has(m.id));
      c.tard = r.later && N.length > 0;
      c.brut = [...c.brut, ...N];
      c.texte = "";
      c.m = this.messages(c.brut, c);
      if (c == cur) {
        const y = fil.scrollTop;
        dessine(c);
        fil.scrollTop = y;
        degrade();
        $("#bas").hidden = !c.tard;
      }
    } finally {
      this.occupe = false;
    }
  },
  async avant() {
    const c = cur;
    if (!c?.charge || !c.plus || this.occupe) return;
    this.occupe = true;
    try {
      const r = await this.demande("GET", `/api/conversations/${c.id}?limit=150&before=${c.brut[0].date + 1}`),
        la = new Set(c.brut.map((m) => m.id)),
        N = r.messages.filter((m) => !la.has(m.id));
      c.plus = r.more && N.length > 0;
      c.brut = [...N, ...c.brut];
      c.texte = "";
      c.m = this.messages(c.brut, c);
      if (c == cur) {
        const bas = fil.scrollHeight - fil.scrollTop;
        dessine(c);
        fil.scrollTop = fil.scrollHeight - bas;
        degrade();
      }
    } finally {
      this.occupe = false;
    }
  },
  choisit(c) {
    this.lu(c);
    if (c.tard || !c.charge) this.charge(c);
  },
  async medias(c) {
    const r = await this.demande("GET", `/api/conversations/${c.id}?media=true&limit=5000`);
    c.medias = this.messages(r.messages, c);
    if (c == cur && app.classList.contains("fiche")) fiche(page);
  },
  async fond(c, k, f) {
    if (f) {
      await this.demande("PUT", `/api/conversations/${c.id}/photo`, f);
    } else await this.demande("POST", `/api/conversations/${c.id}/look`, { background: k || null });
  },

  // --- settings: account, paired Macs, and for the administrator, accounts and mail
  ligne: (x, t, v = "") => `<button data-agir="${x}">${t}<span class="suite">${ech(v)}${CHEVRON}</span></button>`,
  champ: (n, t, v = "", o = "") => `<label>${t}<input name="${n}" value="${ech(v ?? "")}" autocomplete="off" ${o}></label>`,
  macs() {
    const m = this.etat.me || {};
    return `<h3>${T.compte}</h3><div class="groupe">${this.ligne("compte", ech(m.name || ""), m.email || "")}${this.ligne("secret", m.password ? T.changer : T.choisir)}${this.h?.sso ? (m.sso ? `<div><span>${ech(this.h.sso)}</span><span class="suite">${T.relie}</span></div>` : this.ligne("relieSso", ech(this.h.sso), T.relierCompte)) : ""}${this.ligne("sauvegarde", T.sauvegarde)}</div>${Appareil.reglages()}<h3>${T.mac}</h3><div class="groupe">${(this.etat.devices || []).map((d) => `<div><span>${ech(d.name)}<small>${T.vuLe} ${quand(new Date(d.seen * 1e3))}</small></span><button class="oter" data-oter="${d.id}">${T.oter}</button></div>`).join("")}<button data-relier>${T.relier}</button></div>${m.admin ? `<h3>${T.instance}</h3><div class="groupe">${this.ligne("gens", T.comptes)}${this.ligne("poste", T.poste)}${this.ligne("unique", T.connexion)}</div>` : ""}`;
  },
  // a sheet to fill in: "envoi" receives the fields and decides where to go next
  remplir(titre, h, envoi, ok = T.enregistrer, retour = reglages) {
    feuille(`<header>${titre}</header>${h}<p class="faute"></p>`);
    const f = $("#sheet footer");
    f.innerHTML = `<button class="doux">${T.annuler}</button><button class="plein">${ok}</button>`;
    const [non, oui] = f.children,
      S = $("#sheet .corps");
    non.onclick = (e) => {
      e.stopPropagation();
      retour();
    };
    oui.onclick = async (e) => {
      e.stopPropagation();
      oui.disabled = true;
      $("#sheet .faute").textContent = "";
      try {
        await envoi(Object.fromEntries([...S.querySelectorAll("[name]")].map((x) => [x.name, x.value])));
      } catch (x) {
        const [a, ...r] = x.message.split(": ");
        $("#sheet .faute").textContent = (T.erreurs[a] || T.erreurs.reseau) + (r.length ? " (" + r.join(": ") + ")" : "");
      }
      oui.disabled = false;
    };
    S.onkeydown = (e) => {
      if (e.key == "Enter" && e.target.matches("input")) oui.click();
    };
  },
  async relit() {
    this.etat = await this.demande("GET", "/api/status");
    reglages();
  },
  compte() {
    const m = this.etat.me;
    this.remplir(
      T.compte,
      `<div class="groupe" style="margin-top:16px">${this.champ("name", T.nom, m.name)}${this.champ("email", T.email, m.email, 'type="email"')}</div>${m.password ? `<div class="groupe" style="margin-top:16px">${this.actuel()}</div>` : ""}`,
      async (v) => {
        await this.demande("POST", "/api/account", v);
        await this.relit();
      },
    );
  },
  actuel: () => Serveur.champ("current", T.actuel, "", 'type="password" autocomplete="current-password"'),
  relieSso: () => (location.href = `/sso?link=true&lang=${racine.lang}`),
  secret() {
    const a = this.etat.me.password;
    this.remplir(
      a ? T.changer : T.choisir,
      `<div class="groupe" style="margin-top:16px">${a ? this.actuel() : ""}${this.champ("password", T.nouveau, "", 'type="password" autocomplete="new-password"')}</div><p class="aide" style="margin-top:12px">${T.ailleurs}</p>`,
      async (v) => {
        await this.demande("POST", "/api/account", v);
        await this.relit();
      },
    );
  },
  async gens() {
    const L = await this.demande("GET", "/api/admin/people"),
      moi = this.etat.me.name;
    feuille(
      `<header>${T.comptes}</header><div class="groupe" style="margin-top:16px">${L.map((u) => `<div><span>${ech(u.name)}${u.admin ? ` (${T.admin})` : ""}<small>${ech([u.email, T.nbMacs(u.macs)].filter(Boolean).join(", "))}</small></span>${u.name == moi ? "" : `<span class="suite"><button class="oter" data-agir="neufPour" data-id="${u.id}">${T.mdp}</button><button class="oter" data-agir="renvoie" data-id="${u.id}">${T.oter}</button></span>`}</div>`).join("")}${this.ligne("inviter", T.inviter)}</div><p class="aide" style="margin-top:12px">${T.prive}</p>`,
    );
  },
  renvoie(b) {
    if (!b.dataset.sur) {
      b.dataset.sur = 1;
      b.textContent = T.toutEffacer;
      return;
    }
    return this.demande("DELETE", "/api/admin/people/" + b.dataset.id).then(() => this.gens());
  },
  donne(titre, lien, aide) {
    const u = location.origin + lien;
    feuille(
      `<header>${titre}</header><div class="groupe" style="margin-top:16px"><div class="copie">${u}</div></div><p class="aide" style="margin-top:12px">${aide}</p>`,
    );
    $("#sheet footer").insertAdjacentHTML("afterbegin", `<button class="doux">${T.copier}</button>`);
    $("#sheet .doux").onclick = (e) => {
      e.stopPropagation();
      navigator.clipboard?.writeText(u).then(() => (e.target.textContent = T.copie));
    };
  },
  async neufPour(b) {
    this.donne(T.nouveau, (await this.demande("POST", `/api/admin/people/${b.dataset.id}/reset`)).link, T.lienJour);
  },
  inviter() {
    this.remplir(
      T.inviter,
      `<div class="groupe" style="margin-top:16px">${this.champ("email", T.email, "", `type="email" placeholder="${T.facultatif}"`)}</div><p class="aide" style="margin-top:12px">${T.aideInvite}</p>`,
      async (v) => {
        const r = await this.demande("POST", "/api/admin/invite", v);
        this.donne(T.inviter, r.link, r.sent ? T.envoye.replace("{a}", v.email) : T.lienSemaine);
      },
      T.continuer,
    );
  },
  async poste() {
    const m = (await this.demande("GET", "/api/admin/mail")) || { security: "tls", port: 465, url: location.origin };
    this.remplir(
      T.poste,
      `<div class="groupe" style="margin-top:16px">${this.champ("host", T.serveur, m.host, 'placeholder="mail.example.com"')}${this.champ("port", T.port, m.port, 'inputmode="numeric"')}<label>${T.chiffre}<select name="security">${[
        ["tls", "TLS"],
        ["starttls", "STARTTLS"],
        ["none", T.aucun],
      ]
        .map(([a, b]) => `<option value="${a}" ${m.security == a ? "selected" : ""}>${b}</option>`)
        .join(
          "",
        )}</select></label>${this.champ("user", T.utilisateur, m.user)}${this.champ("password", T.mdp, "", `type="password" autocomplete="new-password" placeholder="${m.password ? "••••••••" : ""}"`)}</div><div class="groupe" style="margin-top:16px">${this.champ("from", T.expediteur, m.from, 'placeholder="iMwassage &lt;app@example.com&gt;"')}${this.champ("url", T.adresseSite, m.url)}</div><p class="aide" style="margin-top:12px">${T.aidePoste}</p>`,
      async (v) => {
        await this.demande("POST", "/api/admin/mail", { ...v, port: +v.port || 0 });
        await this.relit();
      },
      T.essayer,
    );
    $("#sheet [name=security]").onchange = (e) => ($("#sheet [name=port]").value = { tls: 465, starttls: 587, none: 25 }[e.target.value]);
  },
  async unique() {
    const s = (await this.demande("GET", "/api/admin/sso")) || { name: "Pocket ID", url: location.origin, password: true };
    this.remplir(
      T.connexion,
      `<div class="groupe" style="margin-top:16px">${this.champ("name", T.nomBouton, s.name)}${this.champ("issuer", T.adresse, s.issuer, 'placeholder="https://id.example.com"')}${this.champ("client", T.client, s.client)}${this.champ("secret", T.secret, "", `type="password" autocomplete="new-password" placeholder="${s.secret ? "••••••••" : ""}"`)}${this.champ("url", T.adresseSite, s.url)}</div><div class="groupe" style="margin-top:16px"><label>${T.motdepasse}<input type="checkbox" id="mdpAussi" ${s.password ? "checked" : ""}></label></div><p class="aide" style="margin-top:12px">${T.aideSso}</p><div class="groupe"><div class="copie"></div></div>`,
      async (v) => {
        await this.demande("POST", "/api/admin/sso", { ...v, password: $("#mdpAussi").checked });
        this.h = await this.hello();
        await this.relit();
      },
    );
    const u = $("#sheet [name=url]"),
      montre = () => ($("#sheet .copie").textContent = u.value.trim().replace(/\/+$/, "") + "/sso/callback");
    u.oninput = montre;
    montre();
  },
  async sauvegarde() {
    const t = await this.demande("GET", "/api/backup"),
      poids = (n) => (n > 1e9 ? (n / 1e9).toLocaleString(T.loc, { maximumFractionDigits: 1 }) + T.go : Math.ceil(n / 1e6).toLocaleString(T.loc) + T.mo);
    this.remplir(
      T.sauvegarde,
      `<div class="groupe" style="margin-top:16px">${this.champ("un", T.mdp, "", `type="password" autocomplete="new-password" placeholder="${T.douze}"`)}${this.champ("deux", T.encoreUneFois, "", 'type="password" autocomplete="new-password"')}<label>${T.avecFichiers}<span class="suite">${poids(t.files)}<input type="checkbox" id="avecFichiers" checked></span></label></div><p class="aide" style="margin-top:12px">${T.aideSauvegarde}</p>`,
      async (v) => {
        if (v.un != v.deux) throw Error("deux");
        const r = await this.demande("POST", "/api/backup", { password: v.un, files: $("#avecFichiers").checked }),
          a = document.createElement("a");
        a.href = r.link;
        a.download = "";
        a.click();
        feuille(`<header>${T.sauvegarde}</header><p class="aide" style="margin-top:16px">${T.partiSauvegarde}</p>`);
      },
      T.telecharger,
    );
  },
  async relie() {
    const r = await this.demande("POST", "/api/pairing");
    feuille(`<header>${T.relier}</header><p class="code">${r.code}</p><p class="aide">${T.aideCode}</p><p class="aide"><a href="/app">${T.app}</a></p>`);
    const n = this.etat.devices.length,
      t = setInterval(async () => {
        if (!$("#sheet .code") || !$("#sheet").classList.contains("on")) return clearInterval(t);
        this.etat = await this.demande("GET", "/api/status");
        if (this.etat.devices.length > n) {
          clearInterval(t);
          reglages();
        }
      }, 2000);
  },
};

// What belongs to this device: notifications, and the icon on the Home Screen
const Appareil = {
  abonne: false,
  installer: null,
  seul: matchMedia("(display-mode: standalone)").matches || navigator.standalone === true,
  tactile: matchMedia("(pointer: coarse)").matches,
  ios: /iPhone|iPad/.test(navigator.userAgent) || (/Mac/.test(navigator.platform) && navigator.maxTouchPoints > 1),
  get peut() {
    return "serviceWorker" in navigator && "PushManager" in window && "Notification" in window;
  },
  async abonnement() {
    return this.peut ? (await navigator.serviceWorker.ready).pushManager.getSubscription() : null;
  },
  async debut() {
    try {
      const a = await this.abonnement();
      this.abonne = !!a && Notification.permission == "granted";
      // the session may be a new one
      if (this.abonne) await this.envoie(a);
    } catch {}
  },
  envoie(a) {
    const { endpoint, keys } = a.toJSON();
    return Serveur.demande("POST", "/api/push", { endpoint, public: keys.p256dh, secret: keys.auth, lang: racine.lang });
  },
  async avise(on) {
    try {
      let a = await this.abonnement();
      if (!on) {
        if (a) {
          await Serveur.demande("DELETE", "/api/push", { endpoint: a.endpoint });
          await a.unsubscribe();
        }
        return (this.abonne = false);
      }
      if ((await Notification.requestPermission()) != "granted") return false;
      const { pushManager: p } = await navigator.serviceWorker.ready,
        ou = { userVisibleOnly: true, applicationServerKey: (await Serveur.demande("GET", "/api/push")).key };
      try {
        a = await p.subscribe(ou);
      } catch (e) {
        // made with the key of another server
        if (!a) throw e;
        await a.unsubscribe();
        a = await p.subscribe(ou);
      }
      await this.envoie(a);
      return (this.abonne = true);
    } catch {
      return false;
    }
  },
  async bascule(x) {
    const veut = x.checked;
    x.disabled = true;
    x.checked = await this.avise(veut);
    x.disabled = false;
    $("#sheet .avis").textContent = veut && !x.checked ? T.avisRefus : "";
  },
  reglages() {
    const a = this.peut ? `<label>${T.notifications}<input type="checkbox" id="avis" ${this.abonne ? "checked" : ""}></label>` : "",
      i = !this.seul && (this.installer || this.tactile) ? Serveur.ligne("installe", T.accueil) : "";
    return a || i
      ? `<h3>${T.appareil}</h3><div class="groupe">${i}${a}</div><p class="aide avis" style="margin-top:8px">${!this.peut && this.ios && !this.seul ? T.avisAccueil : ""}</p>`
      : "";
  },
  installe() {
    if (this.installer) {
      this.installer.prompt();
      this.installer = null;
      return ferme();
    }
    feuille(`<header>${T.accueil}</header><ol class="etapes">${(this.ios ? T.etapesIos : T.etapesAndroid).map((x) => `<li>${x}</li>`).join("")}</ol>`);
  },
};
Serveur.installe = () => Appareil.installe();
if (Serveur.vif) {
  navigator.serviceWorker?.register("/sw.js").catch(() => {});
  navigator.serviceWorker?.addEventListener("message", (e) => e.data?.chat && Serveur.va(e.data.chat));
  addEventListener("beforeinstallprompt", (e) => {
    e.preventDefault();
    Appareil.installer = e;
  });
  const revient = () => {
    if (document.hidden) return Serveur.sourd();
    if (!Serveur.h?.signed) return Serveur.h || Serveur.debut();
    Serveur.ecoute();
    Serveur.regarde();
  };
  document.addEventListener("visibilitychange", revient);
  addEventListener("online", revient);
}
