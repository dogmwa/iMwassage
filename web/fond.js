// "Color", "Sky", "Water" and "Aurora" backgrounds, drawn by the graphics card.
// Colours measured in the Messages app (iOS and macOS 26).
const Fond = {
  on: false,
  init(cv) {
    const g = cv.getContext("webgl", { antialias: false });
    this.cv = cv;
    if (!g) return;
    this.g = g;
    const p = g.createProgram(),
      s = (t, x) => {
        const o = g.createShader(t);
        g.shaderSource(o, x);
        g.compileShader(o);
        if (!g.getShaderParameter(o, g.COMPILE_STATUS)) console.error(g.getShaderInfoLog(o));
        g.attachShader(p, o);
      };
    s(g.VERTEX_SHADER, "attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}");
    s(
      g.FRAGMENT_SHADER,
      `precision highp float;uniform vec2 r;uniform float t,k0;
float h(vec2 p){p=fract(p*vec2(123.34,345.45));p+=dot(p,p+34.345);return fract(p.x*p.y);}
float q(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
// a curtain: sharp edge on the left, long trail on the right
float rideau(float s,float w,float net){return s>0.?exp(-s/w*2.4):exp(s/w*net);}
float fb(vec2 p){return q(p)*.5+q(p*2.03+7.)*.28+q(p*4.1+3.)*.14+q(p*8.3)*.08;}
vec3 C3(float a,float b,float c){return vec3(a,b,c)/255.;}
float R(float a,float b,float x){return clamp((x-a)/(b-a),0.,1.);}
vec3 auroreLarge(vec2 u){float y=u.y,A=min(r.x/r.y,2.2),x=(u.x-.5)*A;
 vec3 c=mix(vec3(.004,.07,.17),vec3(.006,.008,.03),smoothstep(0.,.62,y));
 c+=vec3(.25,.24,.72)*smoothstep(.34,-.04,y)*smoothstep(-.35*A,.22*A,x);
 vec2 sg=floor(gl_FragCoord.xy/34.),sp=fract(gl_FragCoord.xy/34.)-.5;float a=fract(sin(dot(mod(sg,211.),vec2(12.9898,78.233)))*43758.5453),b=fract(a*91.7),d=fract(a*517.3);
 if(a>.88)c+=vec3(.8,.9,1.)*smoothstep(.05,0.,length(sp-(vec2(b,d)-.5)*.8))*(.5+.4*sin(t*(.5+b)+d*40.))*(.2+.8*b)*smoothstep(.1,.45,y);
 float k=x+(y-.5)*.215,o=sin(t*.05)*.02;
 float f=.62+.55*q(vec2(k*46.,t*.12))+.22*q(vec2(k*130.,t*.2+4.)),g=.55+.9*q(vec2(k*20.-t*.05,y*.6));
 vec3 ciel=mix(vec3(.02,.42,1.),vec3(0.,.80,.86),smoothstep(.1,.5,y)),vert=vec3(0.,.44,.44);
 float m=rideau(k-.03-o,.20,20.),co=exp(-pow((y-.53-.02*sin(t*.11))*3.6,2.));
 float bas=smoothstep(.10,.40,y);
 c+=vec3(0.,.30,.34)*rideau(k+.02-o,.55,5.)*(.45+.55*g)*smoothstep(.08,.5,y)*smoothstep(1.25,.5,y)*.75;
 c+=ciel*m*f*(.22+.50*smoothstep(1.0,.35,y))*bas+vec3(.0,.95,1.05)*rideau(k-.05-o+.012*sin(y*5.+t*.07),.085,11.)*co*(.35+.95*f*g);
 c+=vert*rideau(k-.20*A-o*2.,.30,8.)*f*g*smoothstep(.22,.9,y)*.9;
 c+=mix(vec3(.02,.50,1.1),vec3(0.,.34,.52),smoothstep(0.,.42,y))*rideau(k+.20*A+o,.16,24.)*f*g*smoothstep(.66,.02,y)*1.05;
 c+=vec3(0.,.42,.44)*rideau(k+.33*A-o,.10,10.)*f*g*smoothstep(.45,.05,y)*.55;
 c+=vec3(.08,.40,1.)*rideau(k-.27*A+o,.12,9.)*f*g*smoothstep(.34,0.,y)*.55;
 return c;}
// a beam from p to q0: sharp on the right, trail on the left, brighter towards the bottom
float faisceau(vec2 u,vec2 p,vec2 q0,float g,float d,float bas){float s=(u.y-p.y)/(q0.y-p.y),x=u.x-mix(p.x,q0.x,s);
 float n=.62+.6*q(vec2(x*55.+p.x*90.,t*.1))+.25*q(vec2(x*140.,t*.15+p.y*30.));
 return(x<0.?exp(x/g*2.2):exp(-x/d))*n*smoothstep(-.35,.75,s)*(1.-smoothstep(1.-bas,1.+bas*.6,s+.10*q(vec2(x*30.,p.x*9.))));}
vec3 auroreHaute(vec2 u){float o=sin(t*.06)*.015,v=u.y;u.x+=o;
 vec3 c=mix(C3(1.,5.,16.),C3(5.,38.,74.),smoothstep(.12,.55,v));
 c=mix(c,C3(22.,72.,150.),smoothstep(.25,.95,u.x)*smoothstep(.2,.6,v));c=mix(c,C3(22.,78.,118.),smoothstep(.7,1.,v)*(1.-u.x));
 c=mix(c,C3(76.,58.,168.),smoothstep(.42,0.,length((u-vec2(.72,.93))*vec2(1.,1.7))));
 c+=C3(34.,36.,120.)*smoothstep(.30,0.,length((u-vec2(.27,.60))*mat2(.8,-.6,.6,.8)*vec2(.8,1.6)))*.9;
 c+=C3(38.,24.,104.)*smoothstep(.27,0.,length((u-vec2(.86,.41))*mat2(.8,-.5,.5,.9)*vec2(1.4,1.)))*.9;
 c+=C3(8.,66.,62.)*smoothstep(.34,0.,length((u-vec2(1.,.27))*vec2(1.,1.3)));
 c+=C3(58.,150.,148.)*faisceau(u,vec2(.47,.0),vec2(.60,.47),.34,.06,.12)*.95;
 c+=mix(C3(44.,128.,205.),C3(66.,160.,240.),v)*faisceau(u,vec2(.575,.05),vec2(.83,.69),.27,.010,.12)*.72;
 c+=C3(40.,200.,215.)*faisceau(u,vec2(.575,.05),vec2(.845,.68),.016,.006,.10)*smoothstep(.25,.6,v)*.8;
 c+=C3(60.,190.,185.)*faisceau(u,vec2(.335,.10),vec2(.455,.45),.006,.035,.12)*smoothstep(.1,.4,v)*.55;
 c+=mix(C3(36.,120.,128.),C3(56.,150.,205.),smoothstep(.5,.8,v))*faisceau(u,vec2(.40,.36),vec2(.475,.80),.20,.035,.10)*.9;
 c+=C3(60.,128.,136.)*faisceau(u,vec2(.25,.58),vec2(.30,.84),.16,.035,.08)*.95;
 c+=C3(48.,112.,170.)*faisceau(u,vec2(.52,.66),vec2(.61,.88),.20,.05,.08)*.75;
 c+=C3(20.,90.,100.)*faisceau(u,vec2(.03,.45),vec2(.10,.85),.08,.04,.15)*.6;
 vec2 e=u*r/r.x*26.,g=floor(e);float a=fract(sin(dot(g,vec2(12.9898,78.233)))*43758.5453);if(a>.975)c+=.45*smoothstep(.07,0.,length(fract(e)-.5-(vec2(fract(a*91.7),fract(a*517.3))-.5)*.8));
 c=mix(c,vec3(dot(c,vec3(.3,.5,.2))),.14);return c*(1.-.10*c);}
vec3 ciel(vec2 u){float v=u.y,x=u.x;
 vec3 c=mix(C3(5.,3.,16.),C3(4.,9.,35.),R(.20,.43,v));c=mix(c,C3(5.,17.,50.),R(.43,.55,v));c=mix(c,C3(10.,31.,69.),R(.55,.63,v));c=mix(c,C3(17.,41.,77.),R(.63,.67,v));c=mix(c,C3(66.,92.,107.),R(.67,.75,v));c=mix(c,C3(150.,149.,128.),R(.75,.83,v));c=mix(c,C3(184.,162.,124.),R(.83,.875,v));c=mix(c,C3(176.,120.,88.),R(.875,.905,v));c=mix(c,C3(165.,62.,38.),R(.905,.935,v));c=mix(c,C3(98.,33.,28.),R(.935,1.,v));
 vec2 w=vec2(x*1.9-t*.006,v*8.5);w.y+=(fb(w*.8+4.)-.5)*1.6;float n=fb(w*1.25+vec2(.3,1.7));
 float haut=smoothstep(.34,.70,n)*smoothstep(.03,.2,v)*(1.-smoothstep(.36,.46,v));
 c=mix(c,C3(66.,31.,34.),haut*.62);
 float l=.62+.18*(fb(vec2(v*16.,t*.01))-.5)-x*.95+t*.0;float bord=.525-.02*x-.05*smoothstep(.25,.62,x)+.02*(q(vec2(x*9.-t*.02,2.))-.5);
 float d=smoothstep(.38,.50,v)*(1.-smoothstep(bord-.016,bord+.012,v))*smoothstep(-.02,.28,l+.10*(n-.5));
 float e=smoothstep(.395,.425,v+.02*n)*(1.-smoothstep(.43,.475,v))*smoothstep(.25,.02,x);
 float f=fb(vec2(x*3.4-t*.01,v*22.)+3.);
 c=mix(c,mix(C3(70.,34.,42.),C3(146.,60.,60.),R(.43,.505,v)*.75+f*.45),clamp(d*(.45+.75*f),0.,1.));c=mix(c,C3(124.,52.,54.),e*.75);
 c=mix(c,C3(44.,22.,48.),smoothstep(.45,.75,fb(vec2(x*2.,v*17.+9.)))*smoothstep(.45,.49,v)*(1.-smoothstep(.50,.53,v))*.7);
 return c;}
vec3 eau(vec2 u){float v=u.y,x=u.x;
 vec3 c=mix(C3(52.,120.,172.),C3(68.,152.,196.),R(0.,.18,v));c=mix(c,C3(104.,181.,211.),R(.18,.25,v));c=mix(c,C3(146.,196.,218.),R(.25,.34,v));c=mix(c,C3(190.,212.,230.),R(.34,.46,v));c=mix(c,C3(212.,217.,229.),R(.46,.58,v));c=mix(c,C3(202.,203.,214.),R(.58,.80,v));c=mix(c,C3(178.,190.,208.),R(.80,1.,v));
 c=mix(c,c*vec3(.72,.86,.92),smoothstep(.55,-.05,x)*smoothstep(.12,.3,v)*.85);c=mix(c,c*vec3(.84,.92,.96),smoothstep(.7,1.1,x)*.6);
 float z=pow(max(v-.16,0.),.86)*10.5,i=0.,o=0.;
 for(int j=0;j<2;j++){float J=float(j),P=z*(1.+J*.45)+x*(.15+v*1.5)*(1.-J*.45)+(q(vec2(x*1.5+J*5.,z*.45+t*.03))-.5)*(.95+J*.5)+.05*sin(x*7.+z*1.3+t*.12)-t*.02+J*.4,s=fract(P),w=(.15+1.1*q(vec2(x*1.9+J*3.,z*.8+J*9.)))*(1.-J*.5);
  i+=w*(exp(-s*13.)+exp(-(1.-s)*4.2));o+=w*smoothstep(.06,.30,s)*(1.-smoothstep(.34,.8,s));}
 float F=smoothstep(.20,.42,v);
 c+=C3(38.,31.,27.)*i*F*.95;c-=C3(34.,24.,14.)*o*F*.62;
 c+=C3(70.,60.,48.)*(fb(vec2(x*1.8+t*.01,v*15.))-.45)*smoothstep(.15,.28,v)*(1.-smoothstep(.4,.6,v))*.9;
 c+=(q(u*r/r.x*420.)-.5)*.022*smoothstep(.3,.6,v);
 return c;}
vec3 couleur(vec2 u){float v=u.y,x=u.x,o=t*.03;
 vec3 L=C3(226.,206.,249.),P=C3(242.,163.,164.),O=C3(243.,171.,98.),Y=C3(243.,181.,74.);
 float n=q(vec2(x*1.6+o,v*2.2-o*.5));
 vec3 c=mix(L,P,smoothstep(.60,.05,length((u-vec2(1.12,.53+.03*sin(o)))*vec2(1.25,1.15))));c=mix(c,C3(238.,172.,196.),smoothstep(.34,.0,length((u-vec2(-.02,.42))*vec2(.8,1.5))));
 c=mix(c,C3(236.,176.,200.),.55*smoothstep(.45,.9,n)*smoothstep(.1,.35,v));
 c=mix(c,C3(242.,176.,120.),smoothstep(.34,.02,length((u-vec2(1.05,.10))*vec2(.72,1.2))));
 vec2 e=(u-vec2(.33+.01*sin(o*1.3),.865))/vec2(.425,.395);float a=atan(e.y,e.x);
 float d=1.-length(e)+.045*sin(a*3.+1.+o)+.02*sin(a*7.+o*2.);
 float net=mix(.16,.0035,smoothstep(.10,.34,x+max(0.,.52-v)));
 vec3 i=mix(Y,P,smoothstep(.45,.0,length((u-vec2(.36,.60))*vec2(1.25,1.)))*smoothstep(.02,.16+.10*n,d));
 i=mix(i,O,smoothstep(.70,.85,v)*smoothstep(.10,.35,d)*.55);i=mix(i,C3(242.,160.,140.),smoothstep(.06,.0,abs(x-.20-(v-.66)*.35))*smoothstep(.55,.72,v)*(1.-smoothstep(.78,.92,v))*.7);
 return mix(c,i,smoothstep(-net,net,d));}
void main(){vec2 u=gl_FragCoord.xy/r;float A=r.x/r.y;vec2 h0=vec2((u.x-.5)*clamp(A/.462,1.,A>1.1?2.3:1.)+.5,1.-u.y);
 vec3 c=k0<.5?(A>1.1?auroreLarge(u):auroreHaute(h0)):k0<1.5?ciel(h0):k0<2.5?eau(h0):couleur(vec2(u.x,1.-u.y));
 c+=(h(gl_FragCoord.xy*.37)-.5)/255.;gl_FragColor=vec4(clamp(c,0.,1.),1.);}`,
    );
    g.linkProgram(p);
    g.useProgram(p);
    g.bindBuffer(g.ARRAY_BUFFER, g.createBuffer());
    g.bufferData(g.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), g.STATIC_DRAW);
    const l = g.getAttribLocation(p, "a");
    g.enableVertexAttribArray(l);
    g.vertexAttribPointer(l, 2, g.FLOAT, false, 0, 0);
    this.r = g.getUniformLocation(p, "r");
    this.t = g.getUniformLocation(p, "t");
    this.k = g.getUniformLocation(p, "k0");
    const calme = matchMedia("(prefers-reduced-motion:reduce)");
    let av = 0;
    const pas = (t) => {
      requestAnimationFrame(pas);
      if (this.on && !this.pause && t - av > 32 && !(calme.matches && this.fait == this.taille())) {
        av = t;
        this.trace(calme.matches ? 0 : t / 1000);
      }
    };
    requestAnimationFrame(pas);
  },
  taille() {
    return this.cv.clientWidth + "x" + this.cv.clientHeight + this.nom;
  },
  NOMS: ["aurore", "ciel", "eau", "couleur"],
  nom: "",
  dessine(k, w, h, t) {
    const g = this.g;
    if (this.cv.width != w || this.cv.height != h) {
      this.cv.width = w;
      this.cv.height = h;
    }
    g.viewport(0, 0, w, h);
    g.uniform2f(this.r, w, h);
    g.uniform1f(this.t, t);
    g.uniform1f(this.k, this.NOMS.indexOf(k));
    g.drawArrays(g.TRIANGLES, 0, 3);
  },
  trace(t) {
    if (!this.g) return;
    const d = Math.min(1.5, devicePixelRatio || 1);
    this.dessine(this.nom, (this.cv.clientWidth * d) | 0, (this.cv.clientHeight * d) | 0, t);
    this.fait = this.taille();
  },
  // still picture of a background, for the thumbnails
  image(k, w, h) {
    if (!this.g) return "";
    const id = k + w + "x" + h;
    if (!this.cache[id]) {
      this.dessine(k, w, h, 0);
      this.cache[id] = this.cv.toDataURL("image/jpeg", 0.92);
      if (this.on) this.trace(performance.now() / 1000);
    }
    return this.cache[id];
  },
  cache: {},
  met(k) {
    this.nom = k;
    this.on = this.NOMS.includes(k);
    if (this.on) this.trace(performance.now() / 1000);
  },
};
