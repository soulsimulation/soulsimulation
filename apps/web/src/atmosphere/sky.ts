import * as THREE from 'three';
import {GRADE_GLSL,GRADE_A,GRADE_B} from './grade.ts';
import {SKY_DEPTH} from './sky-depth.ts';
/** Sky dome: the Daylight background colour as a gentle gradient, a warm horizon glow toward the sun at
 * dawn and dusk, the sun's disc and glare, the moon with its true phase and a soft halo, a slowly turning
 * star field (two magnitudes, a few coloured, a faint Milky Way) and a drifting, self-shaded cloud layer
 * whose cover follows the weather. One opaque draw, drawn LAST among opaques with depth test on, so only
 * uncovered sky pixels run its fragment shader. Follows the camera (no scene traversal). Graded like the
 * fogged scene materials (grade.ts) so sky and ground stay one picture. */
const VERT=/* glsl */`
varying vec3 vDir;
uniform float uSkyDepth;
void main(){vDir=normalize((modelMatrix*vec4(position,1.0)).xyz-cameraPosition);vec4 p=projectionMatrix*viewMatrix*modelMatrix*vec4(position,1.0);gl_Position=p.xyww;gl_Position.z=gl_Position.w*uSkyDepth;}`;
/** #11978: what a creator asked of the sky beyond its colours. Each is a text of its own, written in only for a world that
 * has it: any other world's program stays as it was, letter for letter. */
export type OwnSky={moon:boolean;aurora:boolean};
/** Northern lights. A curtain stands over a slow, folded line in the air (`auroraFold` is 0 along it) and reaches from its lower
 * edge at height 1 up to 1+RISE. The ray goes through those heights in a few stretches; in each the fold is taken as straight, so how much
 * of the curtain the ray meets there, and where on average, is exact and not a sample: no steps are seen, however few there are. The rays
 * in it stand upright, since their pattern hangs on the place alone. Sines and the tiling noise only: no seam round the sky. */
const AURORA=/* glsl */`
uniform vec4 uAurora; // rgb low colour, w strength
uniform vec3 uAuroraTop;
uniform vec4 uAuroraAt; // xyz slow turns, w drift of the rays
float auroraFold(vec2 q){return sin(q.x*.8+q.y*.35+uAuroraAt.x+1.4*sin(q.y*.55+uAuroraAt.y))+.5*sin(q.y*1.25-q.x*.5+uAuroraAt.z+.9*sin(q.x*.7-uAuroraAt.x));}
vec3 aurora(vec3 d){
 const float RISE=1.5;
 vec2 at=d.xz/max(d.y,.05);float away=length(at),soft=.05+.065*away,even=min(1.0,away*away*.026); // as soft to the eye far off as near, and its rays even there: else a fold low in the sky ends in an upright edge, and is full of scratches
 float gaps=mix(smoothstep(.25,.7,textureLod(uNoise,at*.045-uAuroraAt.w*.5,0.0).g),.42,even);if(gaps<=0.0)return vec3(0.0); // here and there the curtain is open: there it costs nothing
 float h0=1.0,f0=auroraFold(at),was=auroraFold(at*(1.0-RISE/float(AURORA_PARTS)));vec3 sum=vec3(0.0);
 for(int i=1;i<=AURORA_PARTS;i++){
  float h1=1.0+RISE*float(i)/float(AURORA_PARTS),f1=auroraFold(at*h1);
  // where the fold turns within a part, as beside a curtain seen along its length, it is as much softer
  float thin=1.0/(soft+.3*abs(f1-2.0*f0+was)),x0=f0*thin,x1=f1*thin;
  // a curtain is (1+x*x)^-1.5 thick, x across it; its sum over the part, and the middle of what was met
  float r0=1.0/sqrt(1.0+x0*x0),r1=1.0/sqrt(1.0+x1*x1),met=r0*r0*r0,mid=.5;
  if(abs(x1-x0)>.02){float all=x1*r1-x0*r0;met=all/(x1-x0);mid=clamp(((r0-r1)/all-x0)/(x1-x0),0.0,1.0);}
  float v=(mix(h0,h1,mid)-1.0)/RISE;
  met*=smoothstep(0.0,.12,v)*exp(-v*2.6);
  if(met>.002){
   vec2 q=at*(1.0+RISE*v);
   float rays=mix(textureLod(uNoise,q*.21+uAuroraAt.w,0.0).r*.6+textureLod(uNoise,q*.63-uAuroraAt.w,0.0).a*.4,.5,even);
   sum+=mix(uAurora.rgb,uAuroraTop,smoothstep(.12,.7,v))*met*(.25+1.5*rays*rays);
  }
  was=f0;h0=h1;f0=f1;
 }
 return sum*gaps*uAurora.w*4.0/(float(AURORA_PARTS)*(d.y+.3))*smoothstep(.05,.36,d.y);
}`;
const frag=(own:OwnSky)=>/* glsl */`
uniform vec3 uZenith;
uniform vec3 uHorizon;
uniform vec3 uCloudLit;
uniform vec3 uCloudShade;
uniform vec4 uCloud; // x cover 0..1, y drift x, z drift z, w daylight
uniform vec3 uSunDir;
uniform vec4 uBow; // x rainbow intensity, y star visibility, z time, w fog veil
uniform sampler2D uNoise;
uniform vec4 uFlash; // distant lightning: x intensity, yzw unit direction
uniform vec4 uSun; // xyz true sun direction (may be below the horizon), w disc visibility
uniform vec3 uSunColor;
uniform vec4 uMoon; // xyz moon direction, w visibility
uniform vec4 uMoonLight; // x lit fraction, y night (halo), z Milky Way strength
uniform vec4 uDusk; // rgb horizon glow colour, w strength
uniform mat3 uStarRot;
uniform vec4 uEdenGradeA;
uniform vec4 uEdenGradeB;
varying vec3 vDir;${own.moon?'\nuniform vec4 uMoonOwn; // rgb colour, w radius, radians\nuniform vec4 uMoonSun; // xyz where its light comes from, w how much of its face is lit\nuniform float uMoonUp;':''}${own.aurora?AURORA:''}
float h(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float h3(vec3 p){p=fract(p*vec3(.1031,.1030,.0973));p+=dot(p,p.yxz+33.33);return fract((p.x+p.y)*p.z);}
float fbm(vec2 p){return texture2D(uNoise,p*.25).r*.72+texture2D(uNoise,p*.83+.37).a*.28;}
// One star per lit 3D cell on the sphere: magnitude, colour and twinkle from the cell hash.
vec3 starLayer(vec3 s,float n,float keep,float bright){
 vec3 q=s*n,cell=floor(q);float hs=h3(cell);if(hs<keep)return vec3(0.0);
 vec3 at=cell+.5+(vec3(h3(cell+3.1),h3(cell+7.7),h3(cell+1.3))-.5)*.7;float r=length(q-at),w=length(fwidth(q))*.9+.03;
 float mag=pow(fract(hs*97.0),2.2);
 float tw=.8+.2*sin(uBow.z*(1.3+hs*3.0)+hs*40.0);
 vec3 tint=mix(vec3(.78,.86,1.0),vec3(1.0,.86,.7),step(.75,fract(hs*13.0))*fract(hs*29.0));
 return tint*smoothstep(w,0.0,r)*(.25+.75*mag)*bright*tw;
}
void main(){
 vec3 d=normalize(vDir);float up=max(d.y,0.0);
 vec3 col=mix(uHorizon,uZenith,pow(up,.55));
 // Dawn/dusk: a warm band low on the horizon, strongest toward the sun's azimuth.
 if(uDusk.w>0.0){
  vec2 sa=uSun.xz;float sl=length(sa);float side=sl>1e-4?max(dot(normalize(d.xz+1e-5),sa/sl),0.0):.5;
  float band=exp(-max(d.y+.02,0.0)*6.0);
  col+=uDusk.rgb*uDusk.w*band*(.2+.8*side*side);
 }
 float night=uBow.y;${own.moon?'vec3 air=col;':''}
 if(night>0.0&&d.y>-.02){
  vec3 s=uStarRot*d;
  vec3 stars=starLayer(s,95.0,.982,1.0)+starLayer(s,210.0,.972,.45);
  // Milky Way: a soft, mottled band on a fixed great circle of the field.
  float b=dot(s,normalize(vec3(.42,.55,-.72)));
  vec2 mp=vec2(atan(s.z,s.x)*2.0,b*6.0);
  float milky=exp(-b*b*18.0)*(.45+.9*texture2D(uNoise,mp*.37).r*texture2D(uNoise,mp*.9+.5).g);
  float horizonFade=smoothstep(.02,.25,d.y);
  col+=(stars*1.15+vec3(.5,.56,.72)*milky*.075*uMoonLight.z)*night*horizonFade;
 }
 // Sun: disc and glare (cloud and fog cover it below).
 if(uSun.w>0.0){
  float c=dot(d,uSun.xyz);
  float disc=smoothstep(.99985,.99993,c);
  float glare=pow(max(c,0.0),900.0)*.5+pow(max(c,0.0),24.0)*.12;
  col+=uSunColor*(disc*1.6+glare)*uSun.w;
 }
 // Moon: a sphere lit by the sun (so the phase and terminator are true), faint maria, earthshine and a halo.
 if(${own.moon?'uMoonUp':'uMoon.w'}>0.0){
  vec3 m=uMoon.xyz;float c=dot(d,m);${own.moon?`float shine=0.0; // the glow lies before the dark part too, the lit one outshines it
  // Round in the picture, wherever it stands in it: a wide lens draws a round thing near the edge as an egg, and a huge moon shows it. So
  // it is measured on the picture's plane, and what is found there is turned to lie across the way to the moon.
  vec3 ahead=-vec3(viewMatrix[0].z,viewMatrix[1].z,viewMatrix[2].z);float md=dot(m,ahead);
  vec3 off=d*(md/max(dot(d,ahead),.01))-m;off-=(ahead+m)*(dot(off,m)/max(1.0+md,.1));`:''}
  ${own.moon?'float R=uMoonOwn.w;':'const float R=.0145;'}
  if(c>${own.moon?'.9':'.995'}){
   vec3 o=${own.moon?'off/R':'(d-m*c)/R'};float r2=dot(o,o);
   if(r2<1.08){
    float w=sqrt(max(0.0,1.0-r2));vec3 n=normalize(o-m*w);
    float lit=smoothstep(-.04,.12,dot(n,${own.moon?'uMoonSun.xyz':'normalize(uSun.xyz)'}));
    vec3 e1=normalize(cross(m,vec3(0.0,1.0,0.0)+1e-4)),e2=cross(e1,m);
    vec2 uv=vec2(dot(o,e1),dot(o,e2));
    float maria=texture2D(uNoise,uv*.33+.21).b;${own.moon?'maria=mix(maria,texture2D(uNoise,uv*.71+.4).g,.45);':''}
    float albedo=.78-.3*${own.moon?'smoothstep(.3,.72,maria)':'smoothstep(.45,.75,maria)'};
    vec3 moon=${own.moon?`uMoonOwn.rgb*albedo*(1.0+.3*uMoonLight.y);
    // its lit part in the colour given, never darker than the sky before it; its dark part is that sky, with a breath of earthshine
    const vec3 L=vec3(.2126,.7152,.0722);moon=mix(air+uMoonOwn.rgb*.035*uMoonLight.y,moon*clamp(dot(air,L)/max(dot(moon,L),1e-3),1.0,2.5),lit)`:'vec3(.96,.94,.88)*(albedo*lit+.035)'};
    float a=smoothstep(1.0,${own.moon?'1.0-.00116/R,r2)*uMoonUp*smoothstep(-.03,.0,d.y);shine=a*lit':'.92,r2)*uMoon.w'};
    col=mix(col,${own.moon?'moon':'moon*(1.0+.3*uMoonLight.y)'},a);
   }
  }
  ${own.moon?'float far=sqrt(max(0.0,2.0*(1.0-c)));far=mix(length(off),far,smoothstep(.35,1.0,far)); // about the disc as the disc is, far from it as the air is\n  ':''}float ang=${own.moon?'(max(R,far)-R+.0145)*max(.5,sqrt(min(1.0,.0145/R)))':'sqrt(max(0.0,2.0*(1.0-c)))'};
  col+=${own.moon?'uMoonOwn.rgb*vec3(.75,.83,1.05)*uMoonSun.w':'vec3(.72,.78,.92)*uMoonLight.x'}*uMoonLight.y*${own.moon?'uMoonUp':'uMoon.w'}*(exp(-ang*ang/.0016)*.22+exp(-ang/.18)*.05)${own.moon?'*(1.0-.75*shine)':''};
 }
${own.aurora?' if(uAurora.w>0.0&&d.y>.03)col+=aurora(d)*max(vec3(0.0),1.0-col);\n':''} if(d.y>0.015){
  vec2 p=d.xz/(d.y+.06)*1.4+uCloud.yz;
  float f=fbm(p)*.82+texture2D(uNoise,p*2.3+.71).r*.18;float cover=uCloud.x;
  float c=smoothstep(1.0-cover*.95-.18,1.0-cover*.95+.22,f);
  float edge=smoothstep(.0,.07,d.y);c*=edge;
  // Self-shading: denser toward the sun means the near side is shadowed, the far side catches light.
  vec2 toSun=uSunDir.xz/max(length(uSunDir.xz),1e-3);
  float fs=fbm(p+toSun*.09);
  float shade=clamp(.5+(f-fs)*3.5,0.0,1.0);
  float sunSide=pow(max(dot(d,uSunDir),0.0),6.0);
  float thick=smoothstep(.45,1.0,f+cover*.3);
  vec3 cc=mix(uCloudLit,uCloudShade,thick*.75);
  cc*=mix(.86,1.1,mix(.5,shade,uCloud.w));
  cc+=uCloudLit*sunSide*.25*uCloud.w;
  // Low sun colours the exposed cloud edges, fading continuously with solar elevation/weather.
  cc+=uDusk.rgb*uDusk.w*pow(max(dot(normalize(d.xz+1e-5),normalize(uSun.xz+1e-5)),0.0),2.0)*(1.0-thick*.65)*.55;
  // Moonlight silvers thin cloud near the moon at night.
  cc+=${own.moon?'uMoonOwn.rgb*vec3(.57,.64,.82)*uMoonSun.w':'vec3(.55,.6,.72)*uMoonLight.x'}*uMoonLight.y*${own.moon?'uMoonUp':'uMoon.w'}*pow(max(dot(d,uMoon.xyz),0.0),10.0)*(1.0-thick)*.35;
  col=mix(col,cc,c*(.55+.45*cover));
 }
 float bowK=0.0;vec3 bowTint=vec3(1.0),bowAdd=vec3(0.0);
 if(uBow.x>0.0&&d.y>-.02){
  // primary bow 40.5..42.5 deg around the antisolar point (violet inside, red outside), faint secondary at ~51 deg
  float ang=degrees(acos(clamp(dot(d,-uSunDir),-1.0,1.0)));
  float t=(ang-40.4)/2.2,band=smoothstep(0.0,.15,t)*smoothstep(1.0,.85,t);
  float hue=.78*(1.0-clamp(t,0.0,1.0));vec3 spec=clamp(abs(fract(vec3(hue)+vec3(0.0,2.0/3.0,1.0/3.0))*6.0-3.0)-1.0,0.0,1.0);
  float t2=(ang-50.2)/3.0,band2=smoothstep(0.0,.2,t2)*smoothstep(1.0,.8,t2);vec3 spec2=clamp(abs(fract(vec3(.78*clamp(t2,0.0,1.0))+vec3(0.0,2.0/3.0,1.0/3.0))*6.0-3.0)-1.0,0.0,1.0);
  float fade=smoothstep(-.02,.08,d.y);
  // tint (multiply) rather than only add: a pale, near-white after-rain sky swallowed the old additive .22 band
  bowK=(band*.6+band2*.15)*uBow.x*fade;bowTint=mix(vec3(1.0),.45+.9*mix(spec2,spec,band/(band+band2+1e-4)),min(bowK,1.0));
  bowAdd=(spec*band*.12+spec2*band2*.03)*uBow.x*fade;
 }
 if(uFlash.x>0.0){
  // distant lightning lights the cloud deck from within, strongest toward the strike
  float edenTo=pow(max(dot(d,uFlash.yzw),0.0),3.0);
  col+=uCloudLit*uFlash.x*(.06+.6*edenTo)*smoothstep(-.05,.2,d.y);
 }
 // inside a fog layer the whole sky veils toward the fog colour
 col=mix(col,uHorizon,uBow.w*(1.0-.35*up));
 // the bow is drawn over the veil (it forms in the near rain curtain), only thinned by it
 col=mix(col,col*bowTint+bowAdd,1.0-.5*uBow.w);
 gl_FragColor=vec4(col,1.0);
 #include <colorspace_fragment>
 ${own.aurora?'gl_FragColor.rgb+=(h(gl_FragCoord.xy*.017)-.5)/255.0; // a dark, even glow shows the steps of 8 bits\n ':''}${GRADE_GLSL}
}`;
/** Rainbow gate by sun height (sun direction y): none with the sun low/down, none with the sun above ~42 deg where the
 * whole primary bow sits below the horizon. */
export function bowSunGate(y:number){const s=(a:number,b:number,x:number)=>{const t=Math.min(1,Math.max(0,(x-a)/(b-a)));return t*t*(3-2*t);};return s(.06,.2,y)*(1-s(.6,.68,y));}
/** Half the width the page's own moon is drawn at, radians. */
export const MOON_R=.0145;
export class SkyDome{
 readonly mesh:THREE.Mesh<THREE.SphereGeometry,THREE.ShaderMaterial>;
 private own:OwnSky={moon:false,aurora:false};
 readonly uniforms={uZenith:{value:new THREE.Color()},uHorizon:{value:new THREE.Color()},uCloudLit:{value:new THREE.Color()},uCloudShade:{value:new THREE.Color()},uCloud:{value:new THREE.Vector4()},uSunDir:{value:new THREE.Vector3(0,1,0)},uBow:{value:new THREE.Vector4()},uFlash:{value:new THREE.Vector4()},uNoise:{value:null as THREE.Texture|null},
  uSun:{value:new THREE.Vector4(0,1,0,0)},uSunColor:{value:new THREE.Color(1,1,1)},uMoon:{value:new THREE.Vector4(0,1,0,0)},uMoonLight:{value:new THREE.Vector4()},uDusk:{value:new THREE.Vector4()},uStarRot:{value:new THREE.Matrix3()},
  uEdenGradeA:{value:GRADE_A},uEdenGradeB:{value:GRADE_B},uSkyDepth:SKY_DEPTH,
  uMoonOwn:{value:new THREE.Vector4(.96,.94,.88,MOON_R)},uMoonSun:{value:new THREE.Vector4(0,1,0,0)},uMoonUp:{value:0},uStars:{value:new THREE.Vector2(0,1)}, // x how well stars are seen, y times what a creator asked: together uBow.y
  uAurora:{value:new THREE.Vector4()},uAuroraTop:{value:new THREE.Color()},uAuroraAt:{value:new THREE.Vector4()}};
 constructor(){
  const m=new THREE.ShaderMaterial({vertexShader:VERT,fragmentShader:frag(this.own),uniforms:this.uniforms,side:THREE.BackSide,depthWrite:false,fog:false});
  this.mesh=new THREE.Mesh(new THREE.SphereGeometry(400,32,16),m);this.mesh.name='atmosphere: sky and clouds';
  this.mesh.frustumCulled=false;this.mesh.renderOrder=1e6;this.mesh.userData.cameraTransparent=true;this.mesh.raycast=()=>{};
  this.mesh.matrixAutoUpdate=false;
 }
 /** The program for what is asked of this sky; made anew only when that changes. A phone goes through a curtain in fewer parts. */
 wear(own:OwnSky,phone:boolean){
  if(own.moon===this.own.moon&&own.aurora===this.own.aurora)return;
  this.own=own;const m=this.mesh.material;m.fragmentShader=frag(own);if(own.aurora)m.defines.AURORA_PARTS=phone?6:14;else delete m.defines.AURORA_PARTS;m.needsUpdate=true;
 }
 follow(camera:THREE.Camera){camera.getWorldPosition(this.mesh.position);this.mesh.updateMatrix();}
 dispose(){this.mesh.removeFromParent();this.mesh.geometry.dispose();this.mesh.material.dispose();}
}
