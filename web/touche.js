// Digital Touch: drawings and taps, as seen on iPhone. A press plays them again.
const Touche = {
  // the line is thick and white where the finger is, then thin and in its colour
  FIN: 1.7,
  GROS: 10,
  TRAINE: 22, // points still thick behind the finger
  couleur: ([r, g, b], blanc = 0) => `rgb(${[r, g, b].map((x) => Math.round(x + (255 - x) * blanc)).join()})`,

  // everything the drawing shows at a moment; without one, the finished drawing
  dessine(cv, m, t = Infinity) {
    const d = Math.min(3, devicePixelRatio || 1),
      w = cv.clientWidth,
      h = cv.clientHeight;
    if (!w) return;
    cv.width = w * d;
    cv.height = h * d;
    const x = cv.getContext("2d");
    x.scale(d, d);
    x.lineCap = x.lineJoin = "round";
    const k = w / 201.6;
    m.strokes ? this.traits(x, m.strokes, w, h, k, t) : this.appuis(x, m.taps, w, h, k, t);
  },

  // 60 points per second, one line after the other
  traits(x, L, w, h, k, t) {
    let reste = t == Infinity ? Infinity : (t / 1000) * 60;
    for (const { c, p } of L) {
      if (reste <= 0) return;
      const n = Math.min(p.length, Math.ceil(reste)),
        P = p.slice(0, n).map(([a, b]) => [(a / 1000) * w, (b / 1000) * h]),
        queue = Math.max(0, reste - p.length);
      reste -= p.length + 8;
      x.strokeStyle = this.couleur(c);
      x.lineWidth = this.FIN * k;
      x.beginPath();
      x.moveTo(...P[0]);
      // curves through the middle of each segment
      for (let i = 1; i < P.length - 1; i++) x.quadraticCurveTo(...P[i], (P[i][0] + P[i + 1][0]) / 2, (P[i][1] + P[i + 1][1]) / 2);
      x.lineTo(...P.at(-1));
      x.stroke();
      if (queue > this.TRAINE) continue;
      for (let i = Math.max(1, P.length - this.TRAINE); i < P.length; i++) {
        const f = 1 - (P.length - 1 - i + queue) / this.TRAINE;
        if (f <= 0) continue;
        x.strokeStyle = this.couleur(c, f);
        x.lineWidth = (this.FIN + (this.GROS - this.FIN) * f) * k;
        x.beginPath();
        x.moveTo(...P[i - 1]);
        x.lineTo(...P[i]);
        x.stroke();
      }
    }
  },

  // a disc opens into a ring, which ends in dust
  OUVRE: 450,
  appuis(x, L, w, h, k, t) {
    let debut = 0;
    L.forEach(({ c, at, wait }, n) => {
      debut += n ? wait : 0;
      const p = Math.min(1, (t - debut) / this.OUVRE);
      if (p < 0) return;
      const X = (at[0] / 1000) * w,
        Y = (at[1] / 1000) * h,
        f = 1 - (1 - p) ** 2,
        R = 45 * k * f,
        trou = R * Math.min(1, 0.2 + f);
      if (p < 1) {
        x.fillStyle = this.couleur(c);
        x.beginPath();
        x.arc(X, Y, R, 0, 7);
        x.arc(X, Y, Math.min(trou, R - 0.8), 7, 0, true);
        x.fill("evenodd");
        return;
      }
      let g = 7 + n;
      const hasard = () => (g = (g * 16807) % 2147483647) / 2147483647;
      for (let i = 0; i < 110; i++) {
        const a = hasard() * 6.2832,
          r = R + (hasard() - 0.5) * 7 * k,
          gros = i < 45;
        x.globalAlpha = gros ? 0.1 : 0.75;
        x.fillStyle = this.couleur(c);
        x.beginPath();
        x.arc(X + Math.cos(a) * r, Y + Math.sin(a) * r, (gros ? 4.5 : 0.7) * k, 0, 7);
        x.fill();
      }
      x.globalAlpha = 1;
    });
  },

  duree: (m) =>
    m.strokes ? (m.strokes.reduce((s, l) => s + l.p.length + 8, Touche.TRAINE) / 60) * 1000 : m.taps.reduce((s, p, i) => s + (i ? p.wait : 0), Touche.OUVRE),
  joue(cv, m) {
    if (calme.matches) return;
    const jeton = (cv.jeton = {}),
      fin = this.duree(m),
      t0 = performance.now(),
      pas = (t) => {
        if (cv.jeton != jeton || !cv.isConnected) return;
        const e = Math.max(0, t - t0);
        this.dessine(cv, m, e < fin ? e : Infinity);
        if (e < fin) requestAnimationFrame(pas);
      };
    requestAnimationFrame(pas);
  },
};
