// A thing that has stood outside for years (#10723): the kit pattern `weathered`. It is a program of its own: the shared surface
// program (WorldEdenRealism.ts) keeps its text and its key, and only a kit that names the pattern gets this one, in which the
// weather stands where the other patterns were. It reads no texture.
// What a shape is made of rides in its corners' word (`weatheredAttribute`), so that a whole kit stays one draw. Where stains, rust
// and dust lie follows the place in the world, so no two alike things wear alike and a joined batch draws as its pieces do; ribs,
// boards and the height over the foot follow the kit.
import * as THREE from 'three';
import type { KitShape, Material } from '@souls/generators';
import { SOFT_CUT } from './soft-cut.ts';

export const WEATHERED_KEY = '|weathered/1';
/** The one draw class of a kit's weathered shapes (kit.mesh.ts classOf). */
export const WEATHERED_CLASS = 'paint:0:weathered';
/** A material that is not here wears as paint. `ceramic` is a glazed pane, dull and dark, not seen through: glass itself takes no pattern (kit.ts). */
export const WEATHERED_AS: Readonly<Partial<Record<Material, number>>> = { metal: 1, plaster: 2, brick: 2, stone: 2, tile: 2, wood: 3, bark: 3, fabric: 4, ceramic: 5, rubber: 6, cobble: 7, sand: 7, gravel: 7, dirt: 7, mud: 7, asphalt: 7, leaf: 8, moss: 8, grass: 9 };
/** Leaves are a draw and a program apart: their edge is cut out by the pixel, which would slow everything it stood in. */
export const LEAVES_CLASS = 'leaf:0:weathered', LEAVES_KEY = '|weathered-leaves/3';
export const isLeaves = (material: string | undefined): boolean => material === 'leaf' || material === 'moss' || material === 'grass';
/** A thin upright pane: its frame is drawn on it. Its corners carry metres from its middle and its half size, not the kit's metres. */
const PANE = 10, isPane = (sh: KitShape) => sh.material === 'ceramic' && sh.kind === 'box' && !!sh.size && Math.min(sh.size[0], sh.size[2]) <= 0.05 && Math.max(sh.size[0], sh.size[2]) >= 0.8 && sh.size[1] >= 0.4;

/** A flat square of leaves: a cone of four sides and hardly any height. It is cut out as a round spray whose rim runs out in single
 *  leaves, and lit as a part of a round bush. Of `grass` it is the fan of a palm, whose stalk points back along its own z. Its corners carry metres from its middle, in its own plane, and how far it reaches. */
const SPRAY = 11, FAN = 12, isSpray = (sh: KitShape) => isLeaves(sh.material) && sh.kind === 'cone' && sh.segments === 4 && (sh.h ?? 1) <= 0.06;

/** The plate a spray is cut from: round enough that its shadow, which knows nothing of the cut, is no square, and no larger in all. */
export const sprayPlate = (sh: KitShape): THREE.BufferGeometry | null => (isSpray(sh) && sh.material !== 'grass' ? new THREE.ConeGeometry((sh.r ?? 0.5) * 0.82, sh.h, 8) : null);
/** What a phone draws of a weathered kit: its shapes in their plain colours, with the program every plain kit has, one draw and no sum of noise
 *  more. A spray would show there as the flat square it is, so a crown is blobs with a few tufts, and a palm's fan one narrow blade: no more
 *  triangles than such a plant had before it had leaves. `colorOf`: the colour of a material, for a shape that names no other. */
export function plainShapes(shapes: readonly KitShape[], colorOf: (material: Material | undefined) => string): KitShape[] {
  const out: KitShape[] = [], r3 = (v: number) => Math.round(v * 1000) / 1000; let fans = 0, upright = 0;
  for (const sh of shapes) {
    if (sh.pattern !== 'weathered' || sh.glow || sh.material === 'emissive' || sh.material === 'water') { out.push(sh); continue; }
    const { pattern: _, material, ...rest } = sh, plain: KitShape = { ...rest, color: sh.color ?? colorOf(material) } as KitShape; if (!isSpray(sh)) { out.push(plain); continue; }
    const size = sh.r ?? 0.5, pitch = sh.pitch ?? 0, yaw = sh.yaw ?? 0;
    if (material === 'grass') { if (fans++ % 8 !== 7) out.push({ ...plain, r: r3(0.4 * size), h: r3(Math.max(0.2, 1.7 * size)), segments: 3, pitch: r3(pitch - Math.PI / 2), scale: [1, 1, 0.16] }); continue; }
    if (Math.abs(Math.cos(pitch)) > 0.55) { const reach = size / 1.2; out.push({ ...plain, kind: 'sphere', h: undefined, r: r3(0.84 * reach), segments: 4, at: [sh.at[0], r3(sh.at[1] - 0.3 * reach), sh.at[2]], pitch: 0.12, scale: [1.15, 0.92, 1] }); continue; }
    const i = upright++; if (i % 6) continue;   // it stands: now and then a tuft that sticks out of the blob
    const reach = size / 1.41, turn = i % 12 ? yaw + Math.PI : yaw, up = 0.6;
    out.push({ ...plain, r: r3(0.45 * reach), h: r3(1.2 * reach), segments: 3, yaw: r3(turn), pitch: r3(Math.PI / 2 - up), scale: [1, 1, 0.7], at: [r3(sh.at[0] + 0.6 * reach * Math.cos(up) * Math.sin(turn)), r3(sh.at[1] + 0.6 * reach * Math.sin(up)), r3(sh.at[2] + 0.6 * reach * Math.cos(up) * Math.cos(turn))] });
  }
  return out;
}

const NOISE = /* glsl */`
// The noise of what the weather did (#10723): by place, which may be kilometres from the middle, so its cells repeat after
// 512 to stay exact; cell is its size in metres and px a pixel's: what is finer than a pixel is its own mean.
float oldHash(vec2 p){p=fract(mod(p,512.)*vec2(.1031,.1130));p+=dot(p,p.yx+33.33);return fract((p.x+p.y)*p.x*7.13+p.y);}
float oldNoise(vec2 at,vec2 cell,float px){vec2 p=at/cell,i=floor(p),f=fract(p);f=f*f*(3.-2.*f);
 float v=mix(mix(oldHash(i),oldHash(i+vec2(1.,0.)),f.x),mix(oldHash(i+vec2(0.,1.)),oldHash(i+vec2(1.,1.)),f.x),f.y);
 return mix(v,.5,smoothstep(.35,1.,px/min(cell.x,cell.y)));}
`;
/** What the weather did to a painted, ribbed or plastered face; `rust` of painted steel is held by a test. */
export const WEATHER = /* glsl */`
   float axis=floor(ring/16.),kind=ring-axis*16.;bool pane=kind>9.5;vec2 half2=vec2(0.);
   if(pane){float q=floor(L.z*1e4+.5);half2=vec2(mod(q,1000.),floor(q/1000.))*.01;kind=5.;}
   float h=pane?L.y+1.4:L.y,lying=smoothstep(.55,.8,abs(n.y));
#ifdef OLD_NIGHT
   oldRoof=1.-.94*lying*step(0.,n.y)*smoothstep(1.9,2.3,L.y);
   // what stands or lies on a roof keeps none of it on any side: painted boxes, and planks and cloths, which lie (a palm's trunk or a post stands, and is lit on)
   oldRoof*=1.-.94*max(step(kind,.5),step(2.5,kind)*step(kind,4.5)*step(.5,abs(axis-1.)))*smoothstep(2.4,2.5,L.y);
#endif
   vec2 s=mix(vec2(dot(vEdenW.xz,vec2(.8,.6)),vEdenW.y),vEdenW.xz,step(.5,lying));
   // the middle size lies askew and bent, so that the noise's squares do not stand in rows
   float broad=oldNoise(s,vec2(2.3),px),mid=oldNoise(mat2(.8,.6,-.6,.8)*s+broad*vec2(1.1,-.8)+31.,vec2(.55),px),fine=oldNoise(kind<.5?mat2(.6,.8,-.8,.6)*s+(mid-.5)*vec2(.32,-.26)+7.:s+7.,vec2(.09),px),grit=oldNoise(kind<.5?mat2(.8,-.6,.6,.8)*s+(fine-.5)*vec2(.04,.05)+3.:s+3.,vec2(.018),px);
   float runs=oldNoise(s+13.,mix(vec2(.07,1.3),vec2(.3),lying),px); // what the rain drew down a wall
   // along: metres the way its longest side goes; over: metres across it on this face
   vec3 a=abs(n);float along=axis<.5?L.x:axis<1.5?L.y:L.z,over=axis<.5?(a.y>a.z?L.z:L.y):axis<1.5?(a.x>a.z?L.z:L.x):(a.y>a.x?L.x:L.y),wide=a.x>a.z?L.z:L.x;
   vec3 c=diffuseColor.rgb;float lum=dot(c,vec3(.3,.59,.11));
   vec3 DUST=vec3(.46,.37,.265),RUST=mix(vec3(.12,.042,.018),vec3(.30,.115,.045),mid),BARE=vec3(.27,.235,.19)*(.7+.6*fine);
   float dusty=.5,rust=0.,shine=1.6;
   // the sun takes the colour out, most where it stands on it, never evenly
   c=mix(c,vec3(lum)*vec3(1.1,1.06,.98),(.18+.3*lying)*(.5+broad))*(.86+.2*broad+.12*mid);
   if(kind<.5){ // painted steel
    // the large sizes say where a spot is, the small ones only fray its edge: weighed alike, the spot fell into the noise's own squares
    float fray=(fine-.5)*.13+(grit-.5)*.035,w=min(.02+px*.8,.12),low=1.-smoothstep(.2,.62,h+(mid-.5)*.5+fray*1.5);
    rust=max(smoothstep(.67-w,.67+w,broad*.45+mid*.45+.05+fray),low*smoothstep(.55-w*2.,.55+w*2.,mid*.8+.1+fray*1.6));
    rust=mix(rust,.14+.28*low,smoothstep(.1,.45,px)); // where a pixel holds whole spots: the share of it they cover near by, or a van turns brown or clean as one climbs
    shine=1.05+.5*lying;
   }else if(kind<1.5){ // sheet metal: ribs, sheets that do not match, rust that runs down from their edges
    float f=wide/.2,rib=abs(fract(f)-.5)*2.,near2=1.-smoothstep(.03,.1,px),roof=0.,sheet=floor(wide/1.22),one=oldHash(vec2(sheet,floor(dot(vEdenW.xz,vec2(1.))/9.)));
    if(lying>.5){ // which roof this is: where its kit stands in the world, from the turn between the kit's metres and the world's, so that no sheet is cut in two
     vec2 dl=dFdx(L.xz),dw=dFdx(vEdenW.xz),dl2=dFdy(L.xz);if(dot(dl2,dl2)>dot(dl,dl)){dl=dl2;dw=dFdy(vEdenW.xz);}
     vec2 turn=normalize(vec2(dot(dl,dw),dl.x*dw.y-dl.y*dw.x)+vec2(1e-12,0.)),stand=vEdenW.xz-vec2(turn.x*L.x-turn.y*L.z,turn.y*L.x+turn.x*L.z);roof=dot(stand,vec2(.137,.093)); // it is a little uncertain: what follows from it changes smoothly, or a roof speckles
     sheet=floor(L.z/1.22)+7.*floor(L.x/1.9);one=abs(fract(oldHash(vec2(sheet,3.))+roof)-.5)*2.;f=L.x/.2;rib=abs(fract(f)-.5)*2.;}
    float seam=lying>.5?min(abs(fract(L.z/1.22)-.5),1.):abs(fract(wide/1.22)-.5);seam=smoothstep(.5-.012-px*1.2,.5,seam)*(1.-smoothstep(.05,.3,px));
    c*=.9+.16*one;if(lying>.5)c=mix(c,mix(vec3(.25,.25,.24),vec3(.035,.033,.032),smoothstep(.87,.93,one)),.75*smoothstep(.77,.83,one)); // a sheet put on later, or a square of tar
    c*=1.-.22*smoothstep(.55,.95,rib)*near2;edenBump=rib*.006;edenBumpAmt=near*near2;
    rust=smoothstep(.57,.72,runs*.5+broad*.3+mid*.2+seam*.12);rust=max(rust*.85,smoothstep(.5,.62,mid*.5+fine*.3+broad*.2)*(1.-smoothstep(.05,.35,h))*.8*(1.-lying));
    
    if(lying>.5){float aged=abs(fract(oldHash(vec2(sheet+31.,9.))+roof*1.7)-.5)*2.,run2=oldNoise(L.xz+aged*7.,vec2(.13,1.9),px); // a roof: one sheet more than the next, in long runs down its ribs, never in blots
     rust=.7*smoothstep(.42,.95,aged*.4+run2*.28+broad*.2+mid*.12);}
    c*=1.-.45*seam;shine=1.15;
   }else if(kind<2.5){ // plaster: stains, thin cracks, places where it came off the blocks
    float bend=(mid-.5)*.42+(fine-.5)*.09,line=abs(oldNoise(s+bend,vec2(1.05),px)-.5),crack=(1.-smoothstep(.001+px*.4,.005+px,line))*(.35+.65*grit)*smoothstep(.45,.62,broad)*(1.-smoothstep(.02,.07,px))*(1.-lying);
    float off=smoothstep(.685,.715,broad*.5+mid*.38+fine*.12)*(1.-lying);vec2 b=vec2(wide/.4+.5*floor(h/.2),h/.2);vec2 j=min(fract(b),1.-fract(b))*vec2(.4,.2);
    vec3 block=vec3(.30,.26,.21)*(.8+.4*fine)*(1.-.35*(1.-smoothstep(.008,.016+px,min(j.x,j.y))));
    c*=.9+.13*runs+.07*grit;c=mix(c,block,off);c*=1.-.45*crack;edenBump=-off*.012-crack*.004+grit*.0012;edenBumpAmt=near;
   }else if(kind<3.5){ // wood: boards gone grey, paint left here and there
    float board=floor(over/.15),fy=fract(over/.15),fade=1.-smoothstep(.015,.05,px),grain=oldNoise(vec2(over,along)+board*3.7,vec2(.012,.5),px),gap=(1.-smoothstep(.03,.05+px*8.,min(fy,1.-fy)))*fade;
    c=mix(c,BARE*(.75+.5*grain),smoothstep(.36,.58,mid*.4+grain*.3+broad*.3)*.8)*(.82+.32*oldHash(vec2(board,floor(broad*2.))))*(.78+.4*grain)*(1.-.5*gap);
    edenBump=grain*.0015-gap*.006;edenBumpAmt=near*fade;
   }else if(kind<4.5){ // cloth: faded, with folds
    c=mix(c,vec3(lum)*1.15,.3)*(.82+.3*oldNoise(vec2(along,over*.3),vec2(.22),px));
   }else if(kind<5.5){ // glass: the sky in it, dust on it, something pale behind it here and there
    // one window is one throw of the dice: which home it is in, to 11 m, and its own number there. Finer cells would split one: its middle is not exact to the millimetre
    float seat=floor(vEdenKS.y*100.+.5);vec2 mid2=pane?vEdenW.xz-normalize(vec2(vEdenN.z,-vEdenN.x)+1e-5)*L.x:floor(vEdenW.xz/2.7);float one=oldHash(floor(mid2/11.+.37)+seat*3.),two=oldHash(floor(mid2/11.+.37)+17.+seat*7.),back=pane?step(.62,one):0.;c=mix(c*.55,mix(vec3(.2,.27,.33),c,.35),smoothstep(-.4,.5,(mid-.5)+(h-1.35)*.8));
    c=mix(c,vec3(.42,.38,.31)*(.75+.35*oldNoise(vec2(wide,1.),vec2(.07),px)),back*.7);dusty=.6;shine=.55+.5*mid;
    if(pane){ // its frame, a bar down the middle of a wide one, dirt in the corners
     vec2 in2=half2-abs(L.xy);float e=min(in2.x,in2.y);if(half2.x>.55)e=min(e,abs(L.x)+.032);
     float frame=1.-smoothstep(.055,.056+px*1.5,e);c*=1.-.45*(1.-smoothstep(.055,.1+px,e))*(1.-smoothstep(.05,.2,px));
     float up=clamp(L.y/half2.y*.5+.5,0.,1.),fold2=oldNoise(vec2(L.x,1.),vec2(.1),px); // the sky towards its top, the dark room below; or the folds of a curtain
     c=mix(mix(c,vec3(.33,.43,.52),.6*up*up*(.7+.6*broad))*(.72+.5*up),c*(.72+.5*fold2)*(.86+.2*up),back);
     c=mix(c,mix(vec3(.5,.47,.41),vec3(.26,.2,.15),step(.6,two))*(.7+.45*mid),frame);shine=mix(shine,1.6,frame);
#ifdef OLD_NIGHT
     // a light behind it in the evening, in the homes that are lived in: lamps, now and then a screen; a curtain or a blind before most
     float lit=uEdenNight.x*step(oldHash(floor(mid2/11.+.37)+71.),uEdenWindows.x*.8)*step(two,.78); // about half the homes, and most of the windows of one
     if(lit>.001){float fold=oldNoise(vec2(L.x,1.),vec2(.09),px),blind=step(.75,fract(two*13.)),slat=mix(1.,.55+.45*step(.35,fract(L.y/.05)),blind*(1.-smoothstep(.01,.03,px)));
      vec3 lamp=mix(vec3(1.,.56,.22),vec3(1.,.74,.45),fract(one*7.));if(fract(one*31.)>.86)lamp=vec3(.2,.31,.5);
      oldGlow=lamp*lit*(1.-frame)*(.42+.4*fold)*slat*(.65+.5*smoothstep(-half2.y,half2.y,L.y))*(.6+.6*fract(one*17.));c*=1.-.8*lit*(1.-frame);}
#endif
    }
   }else if(kind<6.5){ // rubber
    c=mix(c,vec3(.06,.055,.05),.5*mid);dusty=.25;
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
const LEAF = /* glsl */`uniform float uLeafCut;
// Single small leaves in two layers, each with a place, a turn and a shade of its own: how much of the pixel they cover, their shade, their rib.
vec3 leafCover(vec2 q,float size,float full,float px){float best=-1.,cover=0.,shade=.5,rib=0.,soft=clamp(px/size*1.7,.03,.7);
 for(int k=0;k<2;k++){vec2 w=(k==0?q:mat2(.6,.8,-.8,.6)*q+5.3)/size,cell=floor(w);
  for(int y=-1;y<=1;y++)for(int x=-1;x<=1;x++){vec2 g=cell+vec2(x,y);float h=oldHash(g+float(k)*37.);if(fract(h*57.)>full*1.7-.7)continue;
   float a=h*6.2832;vec2 d=w-g-.5-.3*vec2(sin(h*41.),cos(h*67.));d=mat2(cos(a),sin(a),-sin(a),cos(a))*d;d.x*=.95;
   float c=1.-smoothstep(.72-soft,.72+soft,abs(d.y)*2.3+d.x*d.x*1.15),z=h*.6+float(k)*.4;cover=max(cover,c);
   if(c>.45&&z>best){best=z;shade=fract(h*91.);rib=(smoothstep(.1,.0,abs(d.y))*.35+.5*d.y)*(1.-soft);}}}
 return vec3(cover,shade,rib);}
`;
const LEAVES = /* glsl */`
   float kind=ring-floor(ring/16.)*16.;vec3 c=diffuseColor.rgb;
   if(kind>11.5){
    // the fan of a palm: a stalk from the trunk, then pointed blades that part from half their length on, each folded along its middle
    float size=L.z*1.41421,way=atan(L.x,L.y+.35*size),along=length(vec2(L.x,L.y+.35*size)),id=floor(way/.15),h=oldHash(vec2(id+40.,floor(fract(ring)*97.))),u=way/.15-id-.5;
    float end=along/(size*mix(.93,.46,smoothstep(1.2,1.95,abs(way)))*(.86+.14*h)),open2=.5*(1.-smoothstep(.45,1.,end)),wide=.15*along,soft=clamp(px/max(wide,.001),.02,1.);
    float blade=mix(smoothstep(-.5,.5,(open2-abs(u))/soft)*step(end,1.),2.*open2,smoothstep(.45,1.,soft));if(abs(way)>2.)blade=0.;
    float stalk=(1.-smoothstep(.013,.013+px,abs(L.x)))*step(L.y,-.3*size),face=abs(dot(normalize(cross(dFdx(vViewPosition),dFdy(vViewPosition))),normalize(vViewPosition)));
    float cover=max(blade,stalk)*smoothstep(.08,.2,face);if(cover<uLeafCut)discard;diffuseColor.a=cover;
    c*=mix(1.,.72+.5*step(0.,u)+.12*(h-.5),(1.-smoothstep(.4,1.,soft))*(1.-stalk))*(.72+.4*smoothstep(.1,.8,end));c*=1.-.22*soft;c=mix(c,vec3(.62,.53,.36),.34*smoothstep(.78,1.,end)*(1.-stalk)+.3*stalk);edenBump=0.;edenBumpAmt=0.;
   }else if(kind>10.5){
    // the edge is cut softly (alpha to coverage); with distance the leaves grow larger and then run together, so that nothing crumbles
    float face=abs(dot(normalize(cross(dFdx(vViewPosition),dFdy(vViewPosition))),normalize(vViewPosition)));vec2 q=L.xy+fract(ring)*97.;
    float body=oldNoise(q+9.,vec2(.36),px),small=oldNoise(q+31.,vec2(.13),px),full=1.-smoothstep(.6,.9,length(L.xy)/L.z+(body-.5)*.55+(small-.5)*.22);
    float f1=smoothstep(.006,.013,px),f2=smoothstep(.02,.05,px);vec3 a=f1<1.?leafCover(q,.062,full,px):vec3(0.),b=f1>0.&&f2<1.?leafCover(q+7.,.15,full,px):vec3(0.);
    float w=.07+px*2.,mean=smoothstep(.4-w,.4+w,full*(.68+.5*(small-.5)+.3*(body-.5))),core=smoothstep(.96,1.,full)*smoothstep(.34,.44,small);
    float got=mix(mix(a.x,b.x,f1),mean,f2),cover=max(got,mix(core,mean,f2))*smoothstep(.26,.52,face);if(cover<uLeafCut)discard;
    float shade=mix(mix(a.y,b.y,f1),.5,f2),rib=mix(a.z,b.z,f1)*(1.-f2);diffuseColor.a=cover;
    c*=mix(.27,.62+.6*shade,smoothstep(.1,.6,got))*(.64+.66*body)*(1.+.25*rib);edenBump=.012*got+.01*rib;edenBumpAmt=near*(1.-f1);
   }else if(kind<8.5){float t=.5*oldNoise(L.xy+L.z*.6,vec2(.09),px)+.5*oldNoise(L.zy+L.x*.6+19.,vec2(.22),px);c*=.55+.85*t;edenBump=t*.03;edenBumpAmt=near;
   }else{float pleat=oldNoise(vec2(L.x+L.z,L.y*.2),vec2(.05,.4),px);c*=(.6+.55*pleat)*(.82+.3*oldNoise(L.xy+L.z,vec2(.31),px));}
   float lum=dot(c,vec3(.3,.59,.11));c=mix(c,vec3(lum)*vec3(1.1,1.04,.86),.25);
   diffuseColor.rgb=mix(c,vec3(.46,.37,.265)*.8,.08+.1*clamp(n.y,0.,1.));edenRough=1.7;
`;
/** Put the weather where the patterns are, in a surface program that has just been patched (patchGodSurface). */
export function weatherShader(shader: { fragmentShader: string; uniforms?: Record<string, unknown> }, leaves = false): void {
  const f = shader.fragmentShader, from = f.indexOf('  if(pat<1.5){'), to = f.indexOf('\n }else\n #endif', from), main = f.indexOf('void main()');
  if (from < 0 || to < 0 || main < 0 || main > from) throw new Error('weathered: the surface program has no patterns to stand in for');
  // the evening's strength and how many rooms are lit at this hour, where the page has its night (WorldNightLights.ts), as building-windows.ts reads them
  const night = !leaves && !!shader.uniforms?.uEdenNight && !!shader.uniforms.uEdenWindows;
  shader.fragmentShader = `${f.slice(0, main)}${NOISE}${leaves ? LEAF : ''}${night ? '#define OLD_NIGHT\nuniform vec4 uEdenWindows;\nfloat oldRoof=1.;\n' : ''}vec3 oldGlow=vec3(0.);\n${f.slice(main, from)}  {${leaves ? LEAVES : WEATHER}  }${f.slice(to)}`;
  if (leaves && shader.uniforms) shader.uniforms.uLeafCut = SOFT_CUT;
  // its own stains are all it wears: the page's fine mottle and bump for plain surfaces (WorldLook.ts) lay on a white wall as rows of pale squares
  if (!leaves) shader.fragmentShader = shader.fragmentShader.replace('#include <normal_fragment_maps>', '#undef EDEN_DETAIL_PARS\n#include <normal_fragment_maps>');
  if (night) shader.fragmentShader = shader.fragmentShader.replace('#include <emissivemap_fragment>', '#include <emissivemap_fragment>\ntotalEmissiveRadiance+=oldGlow;')
    // a lamp by the door hangs under the roof's edge: the page's map of lights knows no roofs, so a roof takes next to nothing of it
    .replace('#include <lights_fragment_end>', 'vec4 oldNight=vec4(uEdenNight.x*oldRoof,uEdenNight.yzw);\n#define uEdenNight oldNight\n#include <lights_fragment_end>\n#undef uEdenNight');
}

/** The surface attribute of a weathered shape, once it is placed: metres in the kit's own frame, so that y is the height over its
 *  foot, and one word: what it is made of, and which way (x, y or z) it is longest. */
export function weatheredAttribute(sh: KitShape, g: THREE.BufferGeometry, offset?: THREE.Vector3): THREE.BufferAttribute {
  const p = g.attributes.position, n = p.count, out = new Float32Array(n * 4), lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity], from = offset ? offset.toArray() : [0, 0, 0];
  for (let i = 0; i < n; i++) for (let k = 0; k < 3; k++) { const v = p.array[i * 3 + k] + from[k]; out[i * 4 + k] = v; if (v < lo[k]) lo[k] = v; if (v > hi[k]) hi[k] = v; }
  const reach = hi.map((v, k) => v - lo[k]), axis = reach.indexOf(Math.max(...reach)), pane = isPane(sh), word = pane ? PANE + (Math.round(Math.abs(sh.at[0] * 7 + sh.at[1] * 13 + sh.at[2] * 29)) % 97) / 100 : isSpray(sh) ? (sh.material === 'grass' ? FAN : SPRAY) + (Math.round(Math.abs(sh.at[0] * 7 + sh.at[1] * 13 + sh.at[2] * 29)) % 97) / 100 : axis * 16 + (WEATHERED_AS[(sh.material ?? 'paint') as Material] ?? 0);
  // Its size is one number for all corners, and a small one: the program asks how L changes from pixel to pixel, and a number in the ten
  // thousands is only exact to millimetres there, as much as a pixel is wide: the glass was full of specks and its frame ragged.
  // `turn`: x runs to the right of one who looks out of it, so that the shader finds the window's middle in the world
  if (pane) { const u = reach[0] > reach[2] ? 0 : 2, turn = (u === 0 ? sh.at[2] < 0 : sh.at[0] > 0) ? -1 : 1, size = (Math.round(reach[u] * 50) + 1000 * Math.round(reach[1] * 50)) / 1e4; for (let i = 0; i < n; i++) { const x = (out[i * 4 + u] - (lo[u] + hi[u]) / 2) * turn, y = out[i * 4 + 1] - (lo[1] + hi[1]) / 2; out.set([x, y, size], i * 4); } }
  if (isSpray(sh)) {
    const q = new THREE.Quaternion().setFromEuler(new THREE.Euler(sh.pitch ?? 0, sh.yaw ?? 0, sh.roll ?? 0, 'YXZ')), e = [new THREE.Vector3(1, 0, 0).applyQuaternion(q), new THREE.Vector3(0, 0, 1).applyQuaternion(q)], size = sh.r ?? 0.5, at = new THREE.Vector3(...sh.at), v = new THREE.Vector3(), normal = g.attributes.normal ?? new THREE.BufferAttribute(new Float32Array(n * 3), 3);
    for (let i = 0; i < n; i++) { v.fromArray(out, i * 4).sub(at); const x = v.dot(e[0]), y = v.dot(e[1]); out.set([x, y, size * Math.SQRT1_2], i * 4); v.multiplyScalar(0.8 / size); v.y += 0.55; v.z += Math.sign(sh.at[2]) * 0.3; v.normalize(); normal.setXYZ(i, v.x, v.y, v.z); }
    g.setAttribute('normal', normal);
  }
  for (let i = 0; i < n; i++) out[i * 4 + 3] = word;
  return new THREE.BufferAttribute(out, 4);
}
