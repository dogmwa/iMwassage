// Arrière-plan « Aurore », dessiné par la carte graphique.
const Fond={on:false,init(cv){const g=cv.getContext("webgl",{antialias:false});this.cv=cv;if(!g)return;this.g=g;const p=g.createProgram(),s=(t,x)=>{const o=g.createShader(t);g.shaderSource(o,x);g.compileShader(o);if(!g.getShaderParameter(o,g.COMPILE_STATUS))console.error(g.getShaderInfoLog(o));g.attachShader(p,o)};
s(g.VERTEX_SHADER,"attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}");
s(g.FRAGMENT_SHADER,`precision highp float;uniform vec2 r;uniform float t;
float h(vec2 p){p=fract(p*vec2(123.34,345.45));p+=dot(p,p+34.345);return fract(p.x*p.y);}
float q(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
// un rideau : bord net à gauche, longue traîne à droite
float rideau(float s,float w,float net){return s>0.?exp(-s/w*2.4):exp(s/w*net);}
void main(){vec2 u=gl_FragCoord.xy/r;float y=u.y,A=min(r.x/r.y,2.2),x=(u.x-.5)*A;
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
 gl_FragColor=vec4(min(c,1.),1.);}`);
g.linkProgram(p);g.useProgram(p);g.bindBuffer(g.ARRAY_BUFFER,g.createBuffer());g.bufferData(g.ARRAY_BUFFER,new Float32Array([-1,-1,3,-1,-1,3]),g.STATIC_DRAW);const l=g.getAttribLocation(p,"a");g.enableVertexAttribArray(l);g.vertexAttribPointer(l,2,g.FLOAT,false,0,0);this.r=g.getUniformLocation(p,"r");this.t=g.getUniformLocation(p,"t");
const calme=matchMedia("(prefers-reduced-motion:reduce)");let av=0;const pas=t=>{requestAnimationFrame(pas);if(this.on&&t-av>32&&!(calme.matches&&this.fait==this.taille())){av=t;this.trace(calme.matches?0:t/1000)}};requestAnimationFrame(pas)},
taille(){return this.cv.clientWidth+"x"+this.cv.clientHeight},
trace(t){const g=this.g;if(!g)return;const d=Math.min(1.5,devicePixelRatio||1),w=this.cv.clientWidth*d|0,h=this.cv.clientHeight*d|0;if(this.cv.width!=w||this.cv.height!=h){this.cv.width=w;this.cv.height=h}g.viewport(0,0,w,h);g.uniform2f(this.r,w,h);g.uniform1f(this.t,t);g.drawArrays(g.TRIANGLES,0,3);this.fait=this.taille()},
met(k){this.on=k=="aurore";if(this.on)this.trace(performance.now()/1000)}};
