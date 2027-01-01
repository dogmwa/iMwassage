// Message effects, redrawn from screen recordings (macOS 26 and iOS 26).
// A single canvas: in front of everything, or behind the bubbles for effects that darken the conversation.
// Measures in points on a window 1512 wide. t = seconds since "Replay".
const Effets = (() => {
  const P2 = Math.PI * 2,
    borne = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x)),
    doux = (x) => ((x = borne(x)), x * x * (3 - 2 * x)),
    h = (a, b) => a + Math.random() * (b - a),
    pris = (L) => L[(Math.random() * L.length) | 0];
  // value between keyframes [t, a, b, …]
  const cle = (K, t) => {
    let i = K.findIndex((k) => k[0] > t);
    if (i < 0) return K.at(-1).slice(1);
    if (!i) return K[0].slice(1);
    const a = K[i - 1],
      b = K[i],
      u = (t - a[0]) / (b[0] - a[0]);
    return a.slice(1).map((v, n) => v + (b[n + 1] - v) * u);
  };
  const sprite = (w, h, f) => {
    const c = document.createElement("canvas");
    c.width = w;
    c.height = h;
    f(c.getContext("2d"), w, h);
    return c;
  };
  const toile = document.createElement("canvas");
  toile.id = "effet";
  const g = toile.getContext("2d");
  let boucle = 0,
    bulle = null,
    anims = [],
    app,
    W,
    H,
    X0,
    bx,
    by,
    bw,
    bh;

  // --- heart: a solid surface computed by the graphics card
  const coeur3d = (() => {
    let gl, u, c;
    return (taille, rot, pli) => {
      if (!c) {
        c = document.createElement("canvas");
        gl = c.getContext("webgl", { premultipliedAlpha: true, preserveDrawingBuffer: true });
        if (!gl) return null;
        const p = gl.createProgram();
        [
          [gl.VERTEX_SHADER, "attribute vec2 a;varying vec2 v;void main(){v=a;gl_Position=vec4(a,0,1);}"],
          [
            gl.FRAGMENT_SHADER,
            `precision highp float;varying vec2 v;uniform vec2 r;
float f(vec3 p){float x=sqrt(p.x*p.x+.012);vec3 q=vec3(p.x*1.03,p.y*1.16+.12-.86*x*(1.-.3*x),p.z*(1.62-.28*p.y));return length(q)-1.;}
vec3 n(vec3 p){vec2 e=vec2(.004,0);return normalize(vec3(f(p+e.xyy)-f(p-e.xyy),f(p+e.yxy)-f(p-e.yxy),f(p+e.yyx)-f(p-e.yyx)));}
float fen(vec3 d,vec3 l,float s){return smoothstep(s,s+.05,dot(d,normalize(l)));}
vec4 un(vec2 q){float c=cos(r.x),s=sin(r.x),c2=cos(r.y),s2=sin(r.y);mat3 m=mat3(c,0,s,0,1,0,-s,0,c)*mat3(1,0,0,0,c2,-s2,0,s2,c2);
 vec3 o=m*vec3(q*1.32,2.),d=m*vec3(0,0,-1);float t=.8,pas=.05,a=0.;bool ok=false;
 for(int i=0;i<52;i++){if(f(o+d*t)<0.){ok=true;break;}t+=pas;}if(!ok)return vec4(0);
 for(int i=0;i<9;i++){pas*=.5;t+=f(o+d*t)<0.?-pas:pas;}
 vec3 N=n(o+d*t),R=reflect(d,N);vec3 V=N*m,L=R*m;
 float e=.5+.5*dot(V,normalize(vec3(-.35,.75,.55)));vec3 k=mix(vec3(.15,0.,0.),vec3(.66,0.,.005),smoothstep(.2,1.,e));
 k+=vec3(.95,.1,.1)*(fen(L,vec3(-.35,.62,.7),.968)*.5+pow(max(0.,dot(L,normalize(vec3(-.35,.62,.7)))),16.)*.45);
 k+=vec3(1.,.28,.26)*fen(L,vec3(-.95,.12,.3),.972)*.45;k+=vec3(.5,.02,.03)*pow(1.-max(0.,V.z),4.)*.5;return vec4(k,1);}
void main(){vec4 s=vec4(0);for(int i=0;i<4;i++)s+=un(v+r.x*0.+vec2(mod(float(i),2.)-.5,floor(float(i)/2.)-.5)*.0045);gl_FragColor=s/4.;}`,
          ],
        ].forEach(([t, s]) => {
          const o = gl.createShader(t);
          gl.shaderSource(o, s);
          gl.compileShader(o);
          if (!gl.getShaderParameter(o, gl.COMPILE_STATUS)) console.error(gl.getShaderInfoLog(o));
          gl.attachShader(p, o);
        });
        gl.linkProgram(p);
        gl.useProgram(p);
        gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
        gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
        gl.enableVertexAttribArray(0);
        gl.bindAttribLocation(p, 0, "a");
        gl.vertexAttribPointer(gl.getAttribLocation(p, "a"), 2, gl.FLOAT, false, 0, 0);
        u = gl.getUniformLocation(p, "r");
      }
      if (!gl) return null;
      taille = Math.min(900, taille | 0);
      if (c.width != taille) {
        c.width = c.height = taille;
        gl.viewport(0, 0, taille, taille);
      }
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.uniform2f(u, rot, pli);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      return c;
    };
  })();

  // --- balloon: translucent skin, light rim, two window reflections, a crescent on the left
  const oeuf = (c, w) => {
    const r = w / 2;
    c.beginPath();
    c.moveTo(0, -r * 1.08);
    c.bezierCurveTo(r * 0.58, -r * 1.08, r, -r * 0.64, r, -r * 0.06);
    c.bezierCurveTo(r, r * 0.55, r * 0.42, r * 1.02, r * 0.1, r * 1.28);
    c.quadraticCurveTo(0, r * 1.34, -r * 0.1, r * 1.28);
    c.bezierCurveTo(-r * 0.42, r * 1.02, -r, r * 0.55, -r, -r * 0.06);
    c.bezierCurveTo(-r, -r * 0.64, -r * 0.58, -r * 1.08, 0, -r * 1.08);
    c.closePath();
  };
  const ballons = {};
  const ballon = (n) =>
    ballons[n] ||
    (ballons[n] = sprite(440, 600, (c) => {
      const [a, b, o] = {
        bleu: ["#2f84c4", "#1d6fb0", 0.9],
        orange: ["#f58a25", "#d96a10", 0.97],
        rouge: ["#ee2a32", "#c40f1c", 0.97],
        vert: ["#8cc62b", "#6ba317", 0.97],
        jaune: ["#e0a52c", "#c98d1a", 0.9],
      }[n];
      c.translate(220, 232);
      const w = 400,
        r = 200;
      c.globalAlpha = o;
      oeuf(c, w);
      let d = c.createRadialGradient(-20, -30, 20, 0, 0, r * 1.3);
      d.addColorStop(0, a);
      d.addColorStop(0.75, a);
      d.addColorStop(1, b);
      c.fillStyle = d;
      c.fill();
      c.save();
      oeuf(c, w);
      c.clip();
      c.globalAlpha = 1;
      d = c.createLinearGradient(0, 0, 0, r * 1.3);
      d.addColorStop(0, "#fff0");
      d.addColorStop(1, "#ffffff3d");
      c.fillStyle = d;
      c.fillRect(-r, -r * 1.1, w, w * 1.3);
      c.filter = "blur(6px)";
      c.strokeStyle = "#ffffffb0";
      c.lineWidth = 11;
      oeuf(c, w);
      c.stroke();
      c.filter = "blur(13px)";
      [
        [-58, -70, 62, 74],
        [22, -76, 56, 74],
      ].forEach(([x, y, l, m]) => {
        const q = c.createLinearGradient(x, y, x + l * 0.5, y + m);
        q.addColorStop(0, "#ffffffb8");
        q.addColorStop(1, "#ffffff38");
        c.fillStyle = q;
        c.beginPath();
        c.roundRect(x, y, l, m, 10);
        c.fill();
      });
      c.filter = "blur(3px)";
      c.strokeStyle = "#ffffffd0";
      c.lineWidth = 9;
      c.lineCap = "round";
      c.beginPath();
      c.ellipse(0, 0, r * 0.84, r * 0.9, 0, Math.PI * 0.96, Math.PI * 1.2);
      c.stroke();
      c.strokeStyle = "#ffffff70";
      c.lineWidth = 5;
      c.beginPath();
      c.ellipse(0, 0, r * 0.86, r * 0.9, 0, -0.1, 0.35);
      c.stroke();
      c.restore();
      c.filter = "none";
      c.globalAlpha = 1;
      c.fillStyle = b;
      c.beginPath();
      c.moveTo(-9, r * 1.27);
      c.lineTo(9, r * 1.27);
      c.lineTo(8, r * 1.4);
      c.quadraticCurveTo(22, r * 1.47, 15, r * 1.53);
      c.quadraticCurveTo(0, r * 1.48, -15, r * 1.53);
      c.quadraticCurveTo(-22, r * 1.47, -8, r * 1.4);
      c.fill();
    }));
  // measured paths: t, x and y (fractions of the window), width in points
  const VOLS = [
    [
      "vert",
      [
        [0.5, 0.8, 1.02, 36],
        [1, 0.79, 0.93, 39],
        [1.53, 0.794, 0.725, 42],
        [1.92, 0.796, 0.603, 45],
        [2.3, 0.796, 0.487, 45],
        [2.68, 0.796, 0.351, 45],
        [3.06, 0.796, 0.212, 45],
        [3.45, 0.796, 0.073, 45],
        [3.75, 0.796, -0.12, 45],
      ],
    ],
    [
      "bleu",
      [
        [0.9, 0.95, 0.97, 40],
        [1.15, 0.895, 0.848, 42],
        [1.53, 0.931, 0.762, 42],
        [1.92, 0.974, 0.672, 40],
        [2.35, 1.03, 0.58, 38],
      ],
    ],
    [
      "vert",
      [
        [0.8, 0.875, 1.03, 46],
        [1.15, 0.877, 0.795, 52],
        [1.53, 0.892, 0.675, 55],
        [1.92, 0.908, 0.536, 55],
        [2.3, 0.918, 0.4, 55],
        [2.68, 0.931, 0.248, 58],
        [3.06, 0.942, 0.096, 58],
        [3.4, 0.95, -0.1, 58],
      ],
    ],
    [
      "rouge",
      [
        [0.45, 0.862, 1.05, 56],
        [0.77, 0.86, 0.887, 58],
        [1.15, 0.86, 0.752, 65],
        [1.53, 0.856, 0.603, 65],
        [1.92, 0.849, 0.444, 71],
        [2.3, 0.843, 0.285, 75],
        [2.68, 0.841, 0.099, 78],
        [3, 0.84, -0.12, 80],
      ],
    ],
    [
      "orange",
      [
        [0.5, 0.72, 1.08, 68],
        [0.77, 0.69, 1, 72],
        [1.15, 0.662, 0.877, 75],
        [1.53, 0.609, 0.715, 84],
        [1.92, 0.538, 0.516, 91],
        [2.3, 0.473, 0.325, 104],
        [2.68, 0.381, 0.086, 120],
        [3, 0.3, -0.18, 132],
      ],
    ],
    [
      "bleu",
      [
        [0.1, 0.9, 1.1, 78],
        [0.38, 0.871, 1, 88],
        [0.77, 0.832, 0.944, 130],
        [1.15, 0.774, 0.894, 179],
        [1.53, 0.695, 0.821, 237],
        [1.92, 0.576, 0.672, 299],
        [2.3, 0.391, 0.424, 367],
        [2.72, 0.1, 0.02, 450],
        [3, -0.16, -0.35, 510],
      ],
    ],
    [
      "jaune",
      [
        [0.8, 0.3, 1.2, 90],
        [1.15, 0.204, 1, 120],
        [1.53, 0.01, 0.887, 190],
        [1.9, -0.25, 0.7, 280],
      ],
    ],
  ];

  const BOKEH = sprite(128, 128, (c) => {
      let d = c.createRadialGradient(64, 64, 0, 64, 64, 63);
      d.addColorStop(0, "rgba(255,222,164,.95)");
      d.addColorStop(0.72, "rgba(255,206,140,.8)");
      d.addColorStop(0.86, "rgba(255,190,120,.5)");
      d.addColorStop(1, "rgba(255,140,70,0)");
      c.fillStyle = d;
      c.fillRect(0, 0, 128, 128);
    }),
    ECLAT = sprite(64, 64, (c) => {
      const d = c.createRadialGradient(32, 32, 0, 32, 32, 32);
      d.addColorStop(0, "#fff");
      d.addColorStop(0.25, "rgba(255,226,160,.9)");
      d.addColorStop(1, "rgba(255,140,50,0)");
      c.fillStyle = d;
      c.fillRect(0, 0, 64, 64);
    });
  const fond = (r, v, b, a) => {
    g.globalCompositeOperation = "source-over";
    g.globalAlpha = borne(a);
    g.fillStyle = `rgb(${r},${v},${b})`;
    g.fillRect(0, 0, W, H);
    g.globalAlpha = 1;
  };
  const teinte = (f) =>
    document.querySelectorAll("#rows .b").forEach((b) => {
      if (b == bulle) return;
      const r = b.getBoundingClientRect();
      if (r.bottom > 0 && r.top < H) b.style.setProperty("--fx", f(Math.hypot(r.left + r.width / 2 - bx, r.top + r.height / 2 - by), r));
    });

  // Each effect: [duration, behind?, setup → function(t)]
  const ECRAN = {
    confettis: [
      4.6,
      0,
      () => {
        const T = ["#7a4dff", "#8a24ff", "#55c8ff", "#55c8ff", "#ff1f2e", "#ff4f9a", "#e86bd0", "#ffc933", "#f2611f", "#5a78ff"],
          n = Math.min(1100, ((W * H) / 1150 + 120) | 0),
          L = Array.from({ length: n }, () => {
            const z = Math.random() ** 2.6;
            return {
              z,
              t: 0.35 + 2.05 * Math.sqrt(Math.random()),
              x: h(-0.05, 1.05) * W,
              d: h(-40, 40),
              v: (0.42 + 0.36 * z + h(0, 0.1)) * H,
              s: 2.4 + z * 15,
              c: pris(T),
              o: Math.random() < 0.13,
              a: h(0, P2),
              r: h(-5, 5),
              k: h(0, P2),
              q: h(4, 11),
            };
          }).sort((a, b) => a.z - b.z);
        return (t) => {
          for (const p of L) {
            const u = t - p.t;
            if (u < 0) continue;
            const y = -20 + p.v * u + 0.07 * H * u * u;
            if (y > H + 20) continue;
            g.save();
            g.translate(p.x + p.d * u + Math.sin(p.k + u * 2) * 7, y);
            g.rotate(p.a + p.r * u);
            g.scale(1, 0.25 + 0.75 * Math.abs(Math.cos(p.k + p.q * u)));
            g.fillStyle = p.c;
            if (p.o) {
              g.beginPath();
              g.arc(0, 0, p.s * 0.42, 0, P2);
              g.fill();
            } else g.fillRect(-p.s / 2, -p.s * 0.31, p.s, p.s * 0.62);
            g.restore();
          }
        };
      },
    ],
    ballons: [
      3.9,
      0,
      () => {
        const k = borne(W / 1512, 0.6, 1.2);
        return (t) =>
          VOLS.forEach(([n, K], i) => {
            if (t < K[0][0] || t > K.at(-1)[0]) return;
            let [x, y, w] = cle(K, t);
            const [x2, y2] = cle(K, t - 0.12);
            w *= k;
            x *= W;
            y *= H;
            const l = w * 1.35,
              dx = (x2 * W - x) * 0.5;
            g.strokeStyle = "#ffffffb5";
            g.lineWidth = Math.max(0.8, w * 0.012);
            g.beginPath();
            g.moveTo(x, y + w * 0.75);
            g.bezierCurveTo(
              x + dx * 0.2,
              y + w * 0.75 + l * 0.35,
              x + dx + w * 0.05,
              y + w * 0.75 + l * 0.6,
              x + dx - w * 0.1 + Math.sin(t * 3 + i) * w * 0.04,
              y + w * 0.75 + l,
            );
            g.stroke();
            if (n == "jaune") g.filter = "blur(9px)";
            g.drawImage(ballon(n), x - w * 0.55, y - w * 0.58, w * 1.1, w * 1.5);
            g.filter = "none";
          });
      },
    ],
    coeur: [
      5.3,
      0,
      () => {
        const S = W < 700 ? W * 0.8 : 234,
          dr = W < 700 ? W * 0.5 : bx - (bx - X0) * 0.38,
          sens = bx > X0 + (W - X0) / 2 ? 1 : -1,
          dpr = Math.min(2, devicePixelRatio || 1);
        return (t) => {
          const a = t - 0.3;
          if (a < 0) return;
          const w = S * (0.3 + 0.7 * (1 - Math.exp(-2.3 * a))),
            v = Math.max(0, t - 2.15),
            s = doux((v - 0.3) / 2.7),
            plat = 0.78 + 0.22 * doux(a / 1.3);
          let x = bx,
            y = by + bh / 2;
          const r = Math.sin(a * 2.2) * 0.1 - 0.28 * sens * (1 - s),
            inc = sens * (-0.05 + 0.34 * doux(v / 2.4));
          x += (dr - x) * s;
          y -= 55 * v * v * Math.max(1, H / 900);
          const c = coeur3d(w * 1.32 * dpr, r, 0.12 + 0.06 * Math.sin(a * 1.7));
          if (!c) return;
          const q = w * 1.16;
          g.save();
          g.translate(x, y);
          g.rotate(inc);
          g.scale(1, plat);
          g.drawImage(c, -q / 2, -q * 0.86, q, q);
          g.restore();
        };
      },
    ],
    echo: [
      2.9,
      0,
      () => {
        const k = 4,
          b = bulle.cloneNode(true),
          moi = bulle.parentElement.matches(".moi"),
          e = getComputedStyle(bulle),
          pad = 8,
          img = sprite((bw + pad * 2) * k, (bh + pad * 2) * k, (c) => {
            c.scale(k, k);
            c.translate(pad, pad);
            c.fillStyle = moi ? (app.matches(".sms") ? "#1c7a36" : "#003e8c") : "#3a3a3e";
            c.fill(new Path2D(bulle.querySelector("path")?.getAttribute("d") || ""));
            c.fillStyle = "#ffffffc4";
            c.font = `${e.fontWeight} ${e.fontSize} ${e.fontFamily}`;
            c.textBaseline = "middle";
            const lh = parseFloat(e.lineHeight),
              L = lignes(c, bulle.dataset.t || "", bw - parseFloat(e.paddingLeft) * 2 + 1),
              y = bh / 2 - ((L.length - 1) * lh) / 2;
            L.forEach((l, i) => c.fillText(l, parseFloat(e.paddingLeft), y + i * lh));
          });
        const n = W < 700 ? 150 : 330,
          cx = W * 0.46,
          cy = H * 0.42,
          f = W < 700 ? 0.75 : 1,
          L = Array.from({ length: n }, () => ({ x: h(-1, 1), y: h(-0.95, 1), z: h(0.75, 3.4), t: h(0.28, 0.95), c: h(1.5, 2.5) })).sort((a, b) => b.z - a.z);
        return (t) => {
          for (const p of L) {
            const u = t - p.t;
            if (u < 0 || t > p.c + 0.45) continue;
            const z = p.z - u * 1.15;
            if (z < 0.24) continue;
            const s = ((f * 1.35) / z) * (t > p.c ? 1 - (t - p.c) / 0.45 : 1),
              chute = (1 - doux(u / 0.75)) * -1.25,
              x = cx + (p.x * W * 0.62) / z ** 0.72,
              y = cy + ((p.y * 0.58 + chute) * H) / z ** 0.55,
              w = (bw + pad * 2) * s,
              l = (bh + pad * 2) * s;
            if (x + w < 0 || x - w > W || y + l < 0 || y - l > H) continue;
            g.drawImage(img, x - w / 2, y - l / 2, w, l);
          }
        };
      },
    ],
    projecteur: [
      4.9,
      0,
      () => {
        const r = 117 * (W < 700 ? 0.9 : 1),
          sens = bx > W / 2 ? 1 : -1,
          sx = bx + sens * 110,
          sy = -60;
        return (t) => {
          const a = 0.95 * (doux(t / 0.4) - doux((t - 4.4) / 0.45));
          if (a <= 0) return;
          fond(0, 0, 0, a);
          const l = doux((t - 0.75) / 0.35) - doux((t - 4.05) / 0.35);
          if (l <= 0) return;
          g.globalCompositeOperation = "destination-out";
          g.filter = "blur(7px)";
          const ang = Math.atan2(by - sy, bx - sx),
            d = Math.hypot(bx - sx, by - sy),
            o = Math.asin(borne(r / d)),
            m = Math.sqrt(Math.max(0, d * d - r * r)),
            q = g.createLinearGradient(sx, sy, bx, by);
          q.addColorStop(0, `rgba(0,0,0,${0.3 * l})`);
          q.addColorStop(1, `rgba(0,0,0,${0.16 * l})`);
          g.fillStyle = q;
          g.beginPath();
          g.moveTo(sx, sy);
          g.lineTo(sx + Math.cos(ang - o) * m, sy + Math.sin(ang - o) * m);
          g.lineTo(sx + Math.cos(ang + o) * m, sy + Math.sin(ang + o) * m);
          g.fill();
          g.filter = "blur(1.5px)";
          g.fillStyle = `rgba(0,0,0,${l})`;
          g.beginPath();
          g.arc(bx, by, r, 0, P2);
          g.fill();
          g.globalCompositeOperation = "source-over";
          g.filter = "blur(7px)";
          const c = g.createLinearGradient(sx, sy, bx, by);
          c.addColorStop(0, `rgba(215,235,240,${0.3 * l})`);
          c.addColorStop(1, `rgba(160,215,225,${0.06 * l})`);
          g.fillStyle = c;
          g.beginPath();
          g.moveTo(sx, sy);
          g.lineTo(sx + Math.cos(ang - o) * m, sy + Math.sin(ang - o) * m);
          g.lineTo(sx + Math.cos(ang + o) * m, sy + Math.sin(ang + o) * m);
          g.fill();
          g.filter = "none";
        };
      },
    ],
    artifice: [
      6.9,
      1,
      () => {
        const l = W - X0,
          R = Math.min(272, l * 0.62),
          X = (f) => X0 + f * l,
          jet = (t, x, y, r, n, c, type) => ({
            t,
            x,
            y,
            r,
            c,
            type,
            L: Array.from({ length: n }, () => {
              const z = h(-1, 1),
                a = h(0, P2),
                q = Math.sqrt(1 - z * z);
              return { x: Math.cos(a) * q, y: Math.sin(a) * q, v: h(0.9, 1.06), s: h(0.8, 2), k: h(0, 9), f: h(1.5, 3.1) };
            }),
          });
        const J = [
          jet(1.1, X(0.01), H * 0.5, R * 0.72, 210, [255, 70, 130], 1),
          jet(1.15, X(0.335), H * 0.365, R, 200, [255, 255, 255], 0),
          jet(1.28, X(0.745), H * 0.3, R * 0.66, 230, [170, 235, 40], 1),
          jet(2.35, X(0.62), H * 0.36, R * 0.68, 210, [255, 65, 125], 1),
          jet(2.45, X(0.365), H * 0.43, R * 1.04, 210, [255, 255, 255], 0),
        ];
        return (t) => {
          const o = doux((t - 0.25) / 0.55) - doux((t - 6.1) / 0.75),
            e = Math.max(0, ...J.map((j) => (t < j.t ? 0 : Math.exp(-(t - j.t) * 1.1))));
          fond(6 + 20 * e, 5 + 18 * e, 13 + 17 * e, o);
          teinte(() => `rgba(150,150,160,${0.55 * o})`);
          g.globalCompositeOperation = "lighter";
          for (const j of J) {
            const u = t - j.t;
            if (u < 0) continue;
            const ray = (x) => j.r * (1 - Math.exp(-3.4 * Math.max(0, x))),
              [r, v, b] = j.c;
            if (u < 0.5) {
              const q = j.r * 0.5,
                a = 1 - u / 0.5,
                d = g.createRadialGradient(j.x, j.y, 0, j.x, j.y, q);
              d.addColorStop(0, `rgba(${r},${v},${b},${a})`);
              d.addColorStop(0.25, `rgba(${r},${v},${b},${0.35 * a})`);
              d.addColorStop(1, `rgba(${r},${v},${b},0)`);
              g.fillStyle = d;
              g.fillRect(j.x - q, j.y - q, q * 2, q * 2);
            }
            for (const p of j.L) {
              const vie = j.type ? p.f * 0.62 : p.f * 1.15;
              if (u > vie) continue;
              const tombe = (x) => 18 * x * x,
                fin = borne((vie - u) / 0.6),
                d = ray(u) * p.v;
              if (!j.type)
                for (let i = 1; i < 26; i++) {
                  const w = u - i * 0.03 * (1 + u * 0.6);
                  if (w < 0) break;
                  const q = ray(w) * p.v,
                    a = (1 - i / 26) * fin * borne(1.9 - u * 0.6) * (0.45 + 0.55 * Math.abs(Math.sin(p.k * 7 + i * 12.9 + t * 9)));
                  if (a < 0.04) continue;
                  g.fillStyle = `rgba(255,${(235 - i * 3 - u * 14) | 0},${(215 - i * 7 - u * 28) | 0},${a})`;
                  const s = (i < 5 ? p.s * 1.15 : 1.35) * (1 + 0.9 * Math.exp(-u * 3));
                  g.fillRect(j.x + p.x * q - s / 2 + Math.sin(p.k + i * 5) * u * 1.3, j.y + p.y * q + tombe(u - i * 0.03) - s / 2, s, s);
                }
              const cl = j.type && u > 0.5 ? 0.35 + 0.65 * Math.abs(Math.sin(t * 14 + p.k * 5)) : 0.75 + 0.25 * Math.sin(t * 21 + p.k * 9),
                s = (j.type ? 1.5 : 1.7) * p.s * (1 + 0.5 * Math.exp(-u * 3));
              g.fillStyle = `rgba(${r},${v},${b},${fin * cl})`;
              g.beginPath();
              g.arc(j.x + p.x * d, j.y + p.y * d + tombe(u), s * 0.8, 0, P2);
              g.fill();
            }
          }
          g.globalCompositeOperation = "source-over";
        };
      },
    ],
    lasers: [
      5.9,
      1,
      () => {
        const sens = bx > X0 + (W - X0) / 2 ? 1 : -1,
          D = Math.hypot(W, H) * 1.2,
          TE = [
            [0, 212],
            [0.5, 222],
            [1, 262],
            [1.5, 290],
            [2, 322],
            [2.5, 343],
            [3, 377],
            [3.5, 404],
            [4, 435],
            [4.5, 475],
            [5, 505],
            [5.5, 530],
            [5.9, 550],
          ];
        // groups of beams: start, end, angle above the horizon at the start and at the end, then [spread, width]
        const F = [
          [
            0.65,
            1.75,
            -26,
            30,
            [
              [0, 1],
              [5, 4],
              [12, 7],
              [17, 1.2],
            ],
          ],
          [
            1.2,
            2.35,
            20,
            72,
            [
              [0, 3],
              [24, 9],
            ],
          ],
          [1.6, 2.45, 26, 36, [[0, 1.6]]],
          [
            1.75,
            2.5,
            52,
            62,
            [
              [0, 13],
              [10, 4],
            ],
          ],
          [
            2.75,
            3.9,
            42,
            66,
            [
              [0, 4],
              [4, 1.2],
              [20, 2],
            ],
          ],
          [
            2.9,
            4.3,
            78,
            90,
            [
              [0, 2],
              [5, 5],
            ],
          ],
          [
            3.3,
            4.7,
            64,
            42,
            [
              [0, 2.5],
              [9, 7],
            ],
          ],
          [
            4.05,
            4.85,
            54,
            36,
            [
              [0, 1.2],
              [5, 5],
            ],
          ],
          [
            4.95,
            5.75,
            6,
            -24,
            [
              [0, 1.2],
              [7, 5],
            ],
          ],
        ];
        return (t) => {
          const o = doux((t - 0.1) / 0.35) - doux((t - 5.35) / 0.5),
            [H1] = cle(TE, t),
            te = H1 % 360;
          fond(0, 0, 0, o);
          const r = (W - X0) * (0.18 + 0.95 * Math.sin(borne((t - 0.35) / 5.3) * Math.PI) ** 0.7),
            d = g.createRadialGradient(bx, by, 0, bx, by, r);
          d.addColorStop(0, `hsla(${te},100%,78%,${o})`);
          d.addColorStop(0.05, `hsla(${te},100%,58%,${0.92 * o})`);
          d.addColorStop(0.12, `hsla(${te},85%,38%,${0.62 * o})`);
          d.addColorStop(0.45, `hsla(${te},80%,26%,${0.5 * o})`);
          d.addColorStop(1, `hsla(${te},80%,12%,0)`);
          g.fillStyle = d;
          g.fillRect(0, 0, W, H);
          g.globalCompositeOperation = "lighter";
          for (const [a, b, x, y, L] of F) {
            if (t < a || t > b) continue;
            const u = (t - a) / (b - a),
              al = Math.sin(u * Math.PI) ** 0.6 * o,
              an = x + (y - x) * doux(u);
            for (const [e, l] of L) {
              const A = ((an + e) * Math.PI) / 180,
                m = (l * Math.PI) / 360,
                dir = (q) => [bx - sens * Math.cos(q) * D, by - Math.sin(q) * D],
                q = g.createRadialGradient(bx, by, 0, bx, by, D * 0.8);
              q.addColorStop(0, `hsla(${te},100%,60%,${0.85 * al})`);
              q.addColorStop(0.4, `hsla(${te},95%,45%,${0.36 * al})`);
              q.addColorStop(1, `hsla(${te},95%,38%,${0.2 * al})`);
              g.fillStyle = q;
              g.beginPath();
              g.moveTo(bx, by);
              g.lineTo(...dir(A - m));
              g.lineTo(...dir(A + m));
              g.fill();
              g.strokeStyle = q;
              g.lineWidth = 1.3;
              g.beginPath();
              g.moveTo(...dir(A - m));
              g.lineTo(bx, by);
              g.lineTo(...dir(A + m));
              g.stroke();
            }
          }
          g.globalCompositeOperation = "source-over";
          teinte((x) => {
            const p = Math.exp(-x / (r * 0.55));
            return `hsla(${te},${20 + 75 * p}%,${48 + 14 * p}%,${(0.45 + 0.45 * p) * o})`;
          });
        };
      },
    ],
    fete: [
      6.2,
      1,
      () => {
        const sens = 1,
          ox = W,
          l = W - X0,
          k = Math.min(1, 0.45 + l / 2200),
          n = l < 700 ? 330 : 620,
          L = Array.from({ length: n }, () => {
            const a = h(-0.12, 1.5),
              v = Math.random() ** 0.75;
            return {
              t: 0.55 + 2.6 * Math.random() ** 1.25,
              x: -sens * Math.cos(a) * l * (0.15 + 0.95 * v),
              y: Math.sin(a) * H * (0.1 + 1.0 * v),
              s: (Math.random() < 0.16 ? h(26, 52) : h(7, 26)) * k,
              f: h(1.1, 2.7),
              k: h(0, 9),
            };
          });
        return (t) => {
          const o = doux((t - 0.1) / 1.15) - doux((t - 5.5) / 0.65),
            c = doux((t - 0.4) / 1.1) * (1 - 0.65 * doux((t - 3.6) / 1.8));
          fond(14 + 66 * c, 5 + 15 * c, 4 + 4 * c, o);
          g.globalCompositeOperation = "lighter";
          const e = doux((t - 0.5) / 0.7) - doux((t - 2.4) / 1.3);
          if (e > 0) {
            const r = Math.min(l, H) * 0.85,
              d = g.createRadialGradient(ox, 0, 0, ox, 0, r);
            d.addColorStop(0, `rgba(255,225,160,${e * 0.95})`);
            d.addColorStop(0.35, `rgba(255,170,90,${e * 0.4})`);
            d.addColorStop(1, "rgba(160,60,20,0)");
            g.fillStyle = d;
            g.fillRect(0, 0, W, H);
          }
          for (const p of L) {
            const u = t - p.t;
            if (u < 0 || u > p.f) continue;
            const q = 1 - Math.exp(-1.9 * u),
              a = borne(u * 8) * borne((p.f - u) / 0.7) * (0.72 + 0.28 * Math.sin(t * 12 + p.k)) * o,
              x = ox + p.x * q,
              y = p.y * q + 34 * u * u,
              s = p.s * (1 - (0.25 * u) / p.f);
            if (x < X0 - 60 || y > H + 60) continue;
            g.globalAlpha = a * (s > 24 ? 0.55 : 0.95);
            g.drawImage(BOKEH, x - s, y - s, s * 2, s * 2);
            if (s < 20) {
              g.globalAlpha = a * 0.9;
              g.drawImage(ECLAT, x - s * 1.5, y - s * 1.5, s * 3, s * 3);
            }
          }
          g.globalAlpha = 1;
          g.globalCompositeOperation = "source-over";
          teinte((x) => {
            const p = Math.exp(-x / (H * 0.9));
            return `hsla(${14 + 10 * p},${26 + 30 * c}%,${44 + 8 * c}%,${(0.5 + 0.2 * c) * o})`;
          });
        };
      },
    ],
  };
  const lignes = (c, t, w) => {
    const L = [""];
    for (const m of t.split(" ")) {
      const e = L.at(-1) ? L.at(-1) + " " + m : m;
      if (c.measureText(e).width > w && L.at(-1)) L.push(m);
      else L[L.length - 1] = e;
    }
    return L;
  };

  // --- bubble effects: keyframes measured at 60 frames per second
  const anime = (e, K, o) => {
    const a = e.animate(K, { fill: "both", ...o });
    anims.push(a);
    return a;
  };
  // Shock wave: the messages above rise and come back, later and weaker each time
  const onde = (ligne, ampli, delai, dur) => {
    let r = ligne.previousElementSibling,
      i = 0,
      y = ligne.offsetTop;
    while (r && i < 24) {
      const d = y - r.offsetTop,
        a = ampli * Math.exp(-d / 420),
        K = Array.from({ length: 25 }, (_, n) => {
          const u = n / 24;
          return { transform: `translateY(${(-a * Math.sin(u * Math.PI * 3.2) * Math.exp(-3.6 * u) * 1.75).toFixed(2)}px)` };
        });
      K[24].transform = "none";
      anime(r, K, { duration: dur, delay: delai + d * 0.22 });
      r = r.previousElementSibling;
      i++;
    }
  };
  const BULLE = {
    claque(l, b, s) {
      anime(
        b,
        [
          [0, 1, 0],
          [0.01, 9.6, 20],
          [0.13, 9, 14],
          [0.27, 8, 8],
          [0.42, 5.6, 4],
          [0.56, 3.2, 0],
          [0.7, 2.1, -4],
          [0.84, 1.3, -3],
          [1, 1, 0],
        ].map(([offset, e, r]) => ({ offset, transform: `scale(${e}) rotate(${r * s}deg)`, opacity: offset && offset < 0.1 ? 0.5 : 1 })),
        { duration: 330, delay: 200, fill: "none" },
      );
      onde(l, 42, 500, 1000);
      return 1700;
    },
    fort(l, b, s) {
      anime(
        b,
        [
          [0, 1, 0],
          [0.16, 3.2, 8],
          [0.3, 4.8, 10],
          [0.44, 6, 9],
          [0.58, 5, 4],
          [0.72, 3.5, -2],
          [0.86, 1.9, -3],
          [1, 1, 0],
        ].map(([offset, e, r], i) => ({ offset, transform: `translate(${i % 2 ? 3 : -3}px,${i % 3 ? -2 : 3}px) scale(${e}) rotate(${r * s}deg)` })),
        { duration: 620, delay: 200, fill: "none", easing: "linear" },
      );
      onde(l, 26, 560, 750);
      return 1600;
    },
    doux(l, b) {
      const p = (1.62 - 1) * b.offsetHeight;
      anime(
        b,
        [
          [0, 0.1],
          [0.22, 1.62],
          [0.66, 1.62],
          [1, 1],
        ].map(([offset, e]) => ({ offset, transform: `scale(${e})`, easing: "cubic-bezier(.33,0,.3,1)" })),
        { duration: 1400, delay: 200, fill: "backwards" },
      );
      let r = l.previousElementSibling;
      while (r) {
        anime(
          r,
          [
            { transform: "none" },
            { offset: 0.22, transform: `translateY(${-p}px)` },
            { offset: 0.66, transform: `translateY(${-p}px)` },
            { transform: "none" },
          ],
          { duration: 1400, delay: 200, easing: "ease-in-out", fill: "none" },
        );
        r = r.previousElementSibling;
      }
      return 1750;
    },
  };

  function mesure() {
    const r = bulle.getBoundingClientRect(),
      d = Math.min(2, devicePixelRatio || 1),
      a = document.querySelector("#side");
    app = document.querySelector("#app");
    W = innerWidth;
    H = innerHeight;
    X0 = app.matches(".tel") ? 0 : a.getBoundingClientRect().right;
    bx = r.left + r.width / 2;
    by = r.top + r.height / 2;
    bw = r.width;
    bh = r.height;
    if (toile.width != ((W * d) | 0) || toile.height != ((H * d) | 0)) {
      toile.width = W * d;
      toile.height = H * d;
    }
    g.setTransform(d, 0, 0, d, 0, 0);
  }
  function stop() {
    cancelAnimationFrame(boucle);
    clearTimeout(boucle);
    anims.forEach((a) => a.cancel());
    anims = [];
    toile.remove();
    if (!bulle) return;
    app.classList.remove("joue", "sombre");
    bulle.classList.remove("joueuse");
    bulle.parentElement.classList.remove("saute");
    document.querySelectorAll("#rows .b").forEach((b) => b.style.removeProperty("--fx"));
    bulle = null;
  }
  function joue(nom, b) {
    stop();
    bulle = b;
    mesure();
    app.classList.add("joue");
    b.classList.add("joueuse");
    if (BULLE[nom]) {
      b.parentElement.classList.add("saute");
      const t = BULLE[nom](b.parentElement, b, b.parentElement.matches(".moi") ? 1 : -1);
      if (Effets.fige == null) boucle = setTimeout(stop, t);
      return;
    }
    const [dur, derriere, prepare] = ECRAN[nom];
    app.classList.toggle("sombre", !!derriere);
    derriere ? document.querySelector("#fond").after(toile) : app.append(toile);
    g.clearRect(0, 0, W, H);
    const f = prepare();
    let t0;
    const pas = (n) => {
      t0 ??= n;
      const t = Effets.fige ?? (n - t0) / 1000;
      if (t > dur || !b.isConnected) return stop();
      mesure();
      g.clearRect(0, 0, W, H);
      f(t);
      boucle = requestAnimationFrame(pas);
    };
    boucle = requestAnimationFrame(pas);
  }

  // --- invisible ink: grains sparkle in place of the text; hovering or pressing pushes them away
  const encres = new Set();
  let tourne = 0;
  function encre(b) {
    const e = getComputedStyle(b),
      w = b.offsetWidth,
      l = b.offsetHeight,
      d = Math.min(3, devicePixelRatio || 1),
      c = document.createElement("canvas");
    c.className = "grains";
    c.width = w * d;
    c.height = l * d;
    const s = sprite(w, l, (x) => {
        x.font = `${e.fontWeight} ${e.fontSize} ${e.fontFamily}`;
        x.textBaseline = "middle";
        const lh = parseFloat(e.lineHeight),
          p = parseFloat(e.paddingLeft),
          L = lignes(x, b.dataset.t, w - p * 2 + 1);
        L.forEach((t, i) => x.fillText(t, p, l / 2 + (i - (L.length - 1) / 2) * lh));
      })
        .getContext("2d")
        .getImageData(0, 0, w, l).data,
      pts = [];
    for (let i = 0; i < w * l; i++) if (s[i * 4 + 3] > 90) pts.push([i % w, (i / w) | 0]);
    if (!pts.length) return;
    const q = {
      b,
      c,
      x: c.getContext("2d"),
      d,
      w,
      l,
      ouv: 0,
      vise: 0,
      L: Array.from({ length: Math.min(900, (pts.length * 0.42) | 0) }, () => ({
        p: pris(pts),
        t: -h(0, 2),
        f: h(0.7, 2),
        dx: h(-3.5, 3.5),
        dy: h(-3.5, 3.5),
        s: h(0.45, 0.95),
        a: Math.random() < 0.4 ? 1 : 0.45,
      })),
      pts,
    };
    b.append(c);
    encres.add(q);
    const voir = () => {
        q.vise = 1;
        clearTimeout(q.m);
      },
      cache = () => {
        clearTimeout(q.m);
        q.m = setTimeout(() => (q.vise = 0), 900);
      };
    b.onpointerenter = b.onpointerdown = voir;
    b.onpointerleave = b.onpointerup = b.onpointercancel = cache;
    if (!tourne) tourne = requestAnimationFrame(seme);
  }
  let avant = 0;
  function seme(n) {
    const u = Math.min(0.05, (n - avant) / 1000);
    avant = n;
    for (const q of encres) {
      if (!q.b.isConnected) {
        encres.delete(q);
        continue;
      }
      q.ouv += (q.vise - q.ouv) * Math.min(1, u * 7);
      q.b.style.setProperty("--ouv", q.ouv.toFixed(3));
      const { x, d } = q;
      x.setTransform(d, 0, 0, d, 0, 0);
      x.clearRect(0, 0, q.w, q.l);
      if (q.ouv > 0.98) continue;
      const t = n / 1000;
      x.fillStyle = "#fff";
      for (const p of q.L) {
        let v = (t - p.t) / p.f;
        if (v > 1 || v < 0) {
          p.t = t;
          p.p = pris(q.pts);
          v = 0;
        }
        const k = 1 + q.ouv * 9;
        x.globalAlpha = Math.sin(Math.min(1, v) * Math.PI) * p.a * (1 - q.ouv);
        x.beginPath();
        x.arc(p.p[0] + p.dx * v * k, p.p[1] + p.dy * v * k, p.s, 0, P2);
        x.fill();
      }
      x.globalAlpha = 1;
    }
    tourne = encres.size ? requestAnimationFrame(seme) : 0;
  }
  return { joue, stop, encre, fige: null, NOMS: [...Object.keys(BULLE), "encre", ...Object.keys(ECRAN)] };
})();
