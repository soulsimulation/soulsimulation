// A thing that has stood outside for years (#10723): the kit pattern `weathered`. It is a program of its own: the shared surface
// program (WorldEdenRealism.ts) keeps its text and its key, and only a kit that names the pattern gets this one, in which the
// weather stands where the other patterns were. It reads no texture.
// What a shape is made of rides in its corners' word (`weatheredAttribute`), so that a whole kit stays one draw. Where stains, rust
// and dust lie follows the place in the world, so no two alike things wear alike and a joined batch draws as its pieces do; ribs,
// boards and the height over the foot follow the kit.
import * as THREE from 'three';
import type { KitShape, Material } from '@souls/generators';

export const WEATHERED_KEY = '|weathered/1';
/** The one draw class of a kit's weathered shapes (kit.mesh.ts classOf). */
export const WEATHERED_CLASS = 'paint:0:weathered';
/** A material that is not here wears as paint. `ceramic` is a glazed pane, dull and dark, not seen through: glass itself takes no pattern (kit.ts). */
export const WEATHERED_AS: Readonly<Partial<Record<Material, number>>> = { metal: 1, plaster: 2, brick: 2, stone: 2, tile: 2, wood: 3, bark: 3, fabric: 4, ceramic: 5, rubber: 6, cobble: 7, sand: 7, gravel: 7, dirt: 7, mud: 7, asphalt: 7, leaf: 8, moss: 8, grass: 9 };
/** Leaves are a draw and a program apart: their edge is cut out by the pixel, which would slow everything it stood in. */
export const LEAVES_CLASS = 'leaf:0:weathered', LEAVES_KEY = '|weathered-leaves/1';
export const isLeaves = (material: string | undefined): boolean => material === 'leaf' || material === 'moss' || material === 'grass';
/** A thin upright pane: its frame is drawn on it. Its corners carry metres from its middle and its half size, not the kit's metres. */
const PANE = 10, isPane = (sh: KitShape) => sh.material === 'ceramic' && sh.kind === 'box' && !!sh.size && Math.min(sh.size[0], sh.size[2]) <= 0.05 && Math.max(sh.size[0], sh.size[2]) >= 0.8 && sh.size[1] >= 0.4;

const NOISE = /* glsl */`
// The noise of what the weather did (#10723): by place, which may be kilometres from the middle, so its cells repeat after
// 512 to stay exact; cell is its size in metres and px a pixel's: what is finer than a pixel is its own mean.
float oldHash(vec2 p){p=fract(mod(p,512.)*vec2(.1031,.1130));p+=dot(p,p.yx+33.33);return fract((p.x+p.y)*p.x*7.13+p.y);}
float oldNoise(vec2 at,vec2 cell,float px){vec2 p=at/cell,i=floor(p),f=fract(p);f=f*f*(3.-2.*f);
 float v=mix(mix(oldHash(i),oldHash(i+vec2(1.,0.)),f.x),mix(oldHash(i+vec2(0.,1.)),oldHash(i+vec2(1.,1.)),f.x),f.y);
 return mix(v,.5,smoothstep(.35,1.,px/min(cell.x,cell.y)));}
`;
const WEATHER = /* glsl */`
   float axis=floor(ring/16.),kind=ring-axis*16.;bool pane=kind>9.5;vec2 half2=vec2(0.);
   if(pane){float q=floor(L.z+.5);half2=vec2(mod(q,1000.),floor(q/1000.))*.01;kind=5.;}
   float h=pane?L.y+1.4:L.y,lying=smoothstep(.55,.8,abs(n.y));
   vec2 s=mix(vec2(dot(vEdenW.xz,vec2(.8,.6)),vEdenW.y),vEdenW.xz,step(.5,lying));
   float broad=oldNoise(s,vec2(2.3),px),mid=oldNoise(s+31.,vec2(.55),px),fine=oldNoise(s+7.,vec2(.09),px),grit=oldNoise(s+3.,vec2(.018),px);
   float runs=oldNoise(s+13.,mix(vec2(.07,1.3),vec2(.3),lying),px); // what the rain drew down a wall
   // along: metres the way its longest side goes; over: metres across it on this face
   vec3 a=abs(n);float along=axis<.5?L.x:axis<1.5?L.y:L.z,over=axis<.5?(a.y>a.z?L.z:L.y):axis<1.5?(a.x>a.z?L.z:L.x):(a.y>a.x?L.x:L.y),wide=a.x>a.z?L.z:L.x;
   vec3 c=diffuseColor.rgb;float lum=dot(c,vec3(.3,.59,.11));
   vec3 DUST=vec3(.46,.37,.265),RUST=mix(vec3(.12,.042,.018),vec3(.30,.115,.045),mid),BARE=vec3(.27,.235,.19)*(.7+.6*fine);
   float dusty=.5,rust=0.,shine=1.6;
   // the sun takes the colour out, most where it stands on it, never evenly
   c=mix(c,vec3(lum)*vec3(1.1,1.06,.98),(.18+.3*lying)*(.5+broad))*(.86+.2*broad+.12*mid);
   if(kind<.5){ // painted steel
    rust=max(smoothstep(.62,.72,broad*.45+mid*.35+fine*.2),(1.-smoothstep(.2,.62,h+(mid-.5)*.5))*smoothstep(.4,.62,fine*.45+mid*.55));
    shine=1.05+.5*lying;
   }else if(kind<1.5){ // sheet metal: ribs, sheets that do not match, rust that runs down from their edges
    float f=wide/.2,rib=abs(fract(f)-.5)*2.,near2=1.-smoothstep(.03,.1,px),sheet=floor(wide/1.22),one=oldHash(vec2(sheet,floor(dot(vEdenW.xz,vec2(1.))/9.)));
    if(lying>.5){sheet=floor(L.z/1.22)+7.*floor(L.x/1.9);one=oldHash(vec2(sheet,floor(dot(vEdenW.xz,vec2(1.))/9.)));f=L.x/.2;rib=abs(fract(f)-.5)*2.;}
    float seam=lying>.5?min(abs(fract(L.z/1.22)-.5),1.):abs(fract(wide/1.22)-.5);seam=smoothstep(.5-.012-px*1.2,.5,seam)*(1.-smoothstep(.05,.3,px));
    c*=.9+.16*one;if(lying>.5&&one>.8)c=mix(c,one>.9?vec3(.035,.033,.032):vec3(.25,.25,.24),.75); // a sheet put on later, or a square of tar
    c*=1.-.22*smoothstep(.55,.95,rib)*near2;edenBump=rib*.006;edenBumpAmt=near*near2;
    rust=smoothstep(.57,.72,runs*.5+broad*.3+mid*.2+seam*.12);rust=max(rust*.85,smoothstep(.5,.62,mid*.5+fine*.3+broad*.2)*(1.-smoothstep(.05,.35,h))*.8*(1.-lying));
    rust=max(rust,lying*smoothstep(.56,.7,broad*.5+mid*.35+fine*.15));c*=1.-.45*seam;shine=1.15;
   }else if(kind<2.5){ // plaster: stains, thin cracks, places where it came off the blocks
    float bend=(mid-.5)*.5,line=abs(oldNoise(s+bend,vec2(1.05),px)-.5),crack=(1.-smoothstep(.004+px*.5,.012+px*1.2,line))*smoothstep(.45,.62,broad)*(1.-smoothstep(.02,.07,px))*(1.-lying);
    float off=smoothstep(.66,.69,broad*.5+mid*.38+fine*.12)*(1.-lying);vec2 b=vec2(wide/.4+.5*floor(h/.2),h/.2);vec2 j=min(fract(b),1.-fract(b))*vec2(.4,.2);
    vec3 block=vec3(.30,.26,.21)*(.8+.4*fine)*(1.-.35*(1.-smoothstep(.008,.016+px,min(j.x,j.y))));
    c*=.9+.13*runs+.07*grit;c=mix(c,block,off);c*=1.-.45*crack;edenBump=-off*.012-crack*.004+grit*.0012;edenBumpAmt=near;
   }else if(kind<3.5){ // wood: boards gone grey, paint left here and there
    float board=floor(over/.15),fy=fract(over/.15),fade=1.-smoothstep(.015,.05,px),grain=oldNoise(vec2(over,along)+board*3.7,vec2(.012,.5),px),gap=(1.-smoothstep(.03,.05+px*8.,min(fy,1.-fy)))*fade;
    c=mix(c,BARE*(.75+.5*grain),smoothstep(.36,.58,mid*.4+grain*.3+broad*.3)*.8)*(.82+.32*oldHash(vec2(board,floor(broad*2.))))*(.78+.4*grain)*(1.-.5*gap);
    edenBump=grain*.0015-gap*.006;edenBumpAmt=near*fade;
   }else if(kind<4.5){ // cloth: faded, with folds
    c=mix(c,vec3(lum)*1.15,.3)*(.82+.3*oldNoise(vec2(along,over*.3),vec2(.22),px));
   }else if(kind<5.5){ // glass: the sky in it, dust on it, something pale behind it here and there
    float back=step(.62,oldHash(floor(vEdenW.xz/2.7)+floor(vEdenW.y/3.)));c=mix(c*.55,mix(vec3(.2,.27,.33),c,.35),smoothstep(-.4,.5,(mid-.5)+(h-1.35)*.8));
    c=mix(c,vec3(.42,.38,.31)*(.75+.35*oldNoise(vec2(wide,1.),vec2(.07),px)),back*.7);dusty=.6;shine=.55+.5*mid;
    if(pane){ // its frame, a bar down the middle of a wide one, dirt in the corners
     vec2 in2=half2-abs(L.xy);float e=min(in2.x,in2.y);if(half2.x>.55)e=min(e,abs(L.x)+.032);
     float frame=1.-smoothstep(.055,.056+px*1.5,e);c*=1.-.45*(1.-smoothstep(.055,.1+px,e))*(1.-smoothstep(.05,.2,px));
     c=mix(c,mix(vec3(.5,.47,.41),vec3(.26,.2,.15),step(.6,broad))*(.7+.45*mid),frame);shine=mix(shine,1.6,frame);}
   }else if(kind<6.5){ // rubber
    c=mix(c,vec3(.06,.055,.05),.5*mid);dusty=.9;
   }else{ // a slab or a floor of earth
    c*=.8+.25*mid+.15*fine;dusty=.9;
   }
   c=mix(c,RUST*(.75+.5*fine),clamp(rust,0.,1.)*.9);
   // dust thrown up against its foot, and lying where it is flat
   float foot=(1.-lying)*(1.-smoothstep(.02,.5+.5*(broad-.3)+.25*(mid-.5),h)),film=lying*smoothstep(.25,.8,broad*.55+mid*.45)*step(0.,n.y);
   c=mix(c,DUST*(.8+.4*fine),clamp(max(foot*.75,film*.55)*(.6+dusty*.5)+.05*dusty,0.,.85))*mix(1.,.72+.28*smoothstep(0.,.12,h),1.-lying);
   diffuseColor.rgb=c;edenRough=mix(shine,1.65,clamp(max(max(foot,film),rust),0.,1.));
`;
/** Leaves: the crown's edge is cut leaf by leaf where one looks along it, with dark holes between lit leaves. It follows the kit's own
 *  metres, so that it does not swim when the wind bends the plant. A palm's fans (kind 9) are pleated and keep their edge. */
const LEAVES = /* glsl */`
   float kind=ring-floor(ring/16.)*16.;vec2 p1=L.xy+L.z*vec2(.73,.31),p2=L.zy+L.x*vec2(.61,-.37);
   float leaf=.5*oldNoise(p1,vec2(.075,.06),px)+.5*oldNoise(p2+19.,vec2(.085,.065),px),tuft=.5*oldNoise(p1+5.,vec2(.3),px)+.5*oldNoise(p2+11.,vec2(.36),px);
   float hole=.55*leaf+.45*tuft,facing=abs(dot(normalize(vNormal),normalize(vViewPosition)));vec3 c=diffuseColor.rgb;
   if(kind<8.5){
    if(hole<mix(.53,.33,smoothstep(0.,.6,facing)))discard;
    c*=(.42+.8*smoothstep(.34,.6,hole))*(.8+.4*tuft);edenBump=hole*.05;edenBumpAmt=near;
   }else{float pleat=oldNoise(vec2(L.x+L.z,L.y*.2),vec2(.05,.4),px);c*=(.6+.55*pleat)*(.82+.3*tuft);}
   float lum=dot(c,vec3(.3,.59,.11));c=mix(c,vec3(lum)*vec3(1.1,1.04,.86),.25);
   diffuseColor.rgb=mix(c,vec3(.46,.37,.265)*.8,.1+.14*clamp(n.y,0.,1.));edenRough=1.7;
`;
/** Put the weather where the patterns are, in a surface program that has just been patched (patchGodSurface). */
export function weatherShader(shader: { fragmentShader: string }, leaves = false): void {
  const f = shader.fragmentShader, from = f.indexOf('  if(pat<1.5){'), to = f.indexOf('\n }else\n #endif', from), main = f.indexOf('void main()');
  if (from < 0 || to < 0 || main < 0 || main > from) throw new Error('weathered: the surface program has no patterns to stand in for');
  shader.fragmentShader = `${f.slice(0, main)}${NOISE}${f.slice(main, from)}  {${leaves ? LEAVES : WEATHER}  }${f.slice(to)}`;
}

/** The surface attribute of a weathered shape, once it is placed: metres in the kit's own frame, so that y is the height over its
 *  foot, and one word: what it is made of, and which way (x, y or z) it is longest. */
export function weatheredAttribute(sh: KitShape, g: THREE.BufferGeometry, offset?: THREE.Vector3): THREE.BufferAttribute {
  const p = g.attributes.position, n = p.count, out = new Float32Array(n * 4), lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity], from = offset ? offset.toArray() : [0, 0, 0];
  for (let i = 0; i < n; i++) for (let k = 0; k < 3; k++) { const v = p.array[i * 3 + k] + from[k]; out[i * 4 + k] = v; if (v < lo[k]) lo[k] = v; if (v > hi[k]) hi[k] = v; }
  const reach = hi.map((v, k) => v - lo[k]), axis = reach.indexOf(Math.max(...reach)), pane = isPane(sh), word = pane ? PANE : axis * 16 + (WEATHERED_AS[(sh.material ?? 'paint') as Material] ?? 0);
  if (pane) { const u = reach[0] > reach[2] ? 0 : 2, size = Math.round(reach[u] * 50) + 1000 * Math.round(reach[1] * 50); for (let i = 0; i < n; i++) { const x = out[i * 4 + u] - (lo[u] + hi[u]) / 2, y = out[i * 4 + 1] - (lo[1] + hi[1]) / 2; out.set([x, y, size], i * 4); } }
  for (let i = 0; i < n; i++) out[i * 4 + 3] = word;
  return new THREE.BufferAttribute(out, 4);
}
