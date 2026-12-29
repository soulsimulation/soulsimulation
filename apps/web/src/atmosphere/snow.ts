import * as THREE from 'three';
import {hash01} from './weather.ts';
import {COVER_A,COVER_B,COVER_MAP} from './rain-cover.ts';
/** Falling snow (#11832): soft round flakes near the camera, one draw of points, one vertex a flake (rain takes six a drop).
 * Loaded only by a page whose world has snow (WorldAtmosphere.ts). Each flake is anchored in the world in a box that wraps
 * around the camera, so moving the camera does not drag the snow: a small dense box for the flakes one sees one by one, and one
 * three times as wide that gives the air its depth. They sink slowly, sway, and go with the wind; the distance the wind has
 * carried them is summed here, so a turn of the wind never makes them jump. What a roof or a tree shelters (rain-cover.ts, the
 * map from above) has none, and lamps light the flakes around them. */
export const FLAKES=20000,NEAR_M=14,LAMPS=4;
const VERT=/* glsl */`
uniform vec4 uSnow; // x time, y how much falls 0..1, z daylight, w pixels per metre at 1 m
uniform vec3 uCam;
uniform vec2 uDrift; // metres the wind has carried the flakes, wrapped at the wide box
uniform vec4 uLamps[${LAMPS}]; // xyz where, w how bright
uniform sampler2D uEdenCoverMap;uniform vec4 uEdenCoverA;uniform vec4 uEdenCoverB;
attribute vec4 aSeed; // xyz 0..1 position seeds, w which flakes fall first
varying vec4 vC;
bool sheltered(vec3 p){if(uEdenCoverA.w<.5)return false;vec2 uv=(p.xz-uEdenCoverA.xy)*uEdenCoverA.z;
 if(uv.x<=0.0||uv.y<=0.0||uv.x>=1.0||uv.y>=1.0)return false;vec4 c=texture2D(uEdenCoverMap,uv);
 return c.a>.5&&p.y<uEdenCoverB.x+(c.r*65280.0+c.g*255.0)/65535.0*uEdenCoverB.y-.3;}
void main(){
 float wide=step(.42,fract(aSeed.w*97.0)),box=mix(${NEAR_M}.0,${NEAR_M*3}.0,wide),high=mix(9.0,20.0,wide),t=uSnow.x;
 float ph=aSeed.z*40.0,own=fract(aSeed.x*17.3+aSeed.y*5.1);
 float y=mod(aSeed.y*high-t*(.75+own*.6)-uCam.y,high);
 vec2 xz=mod(aSeed.xz*box+uDrift-uCam.xz,box)-box*.5;
 vec3 p=vec3(uCam.x+xz.x,uCam.y-high*.45+y,uCam.z+xz.y);
 // each sways on its own, and all of them a little together, as air does
 p.xz+=vec2(sin(t*(.7+own*.6)+ph),cos(t*(.5+own*.7)+ph*1.7))*.16+vec2(sin(p.z*.31+t*.37),cos(p.x*.27+t*.29))*.35;
 vec4 mv=viewMatrix*vec4(p,1.0);
 float dist=length(mv.xyz),px=mix(.017,.038,own*own)*uSnow.w/max(-mv.z,.1),drawn=clamp(px,2.0,26.0);
 float on=smoothstep(aSeed.w-.05,aSeed.w,uSnow.y*1.05);
 float a=on*smoothstep(.5,1.8,dist)*(1.0-smoothstep(box*.3,box*.5,length(xz)))*clamp(px/drawn,.42,1.0)*.92;
 vec3 lit=mix(vec3(.105,.125,.185),vec3(.93,.95,.98),uSnow.z);
 for(int i=0;i<${LAMPS};i++){vec3 d=uLamps[i].xyz-p;lit+=vec3(1.0,.74,.42)*uLamps[i].w/(1.0+dot(d,d)*.45);}
 vC=vec4(min(lit,vec3(1.0)),a);
 gl_PointSize=drawn;gl_Position=a<.004||sheltered(p)?vec4(2.0,2.0,2.0,1.0):projectionMatrix*mv;
}`;
const FRAG=/* glsl */`
varying vec4 vC;
void main(){float r=length(gl_PointCoord-.5)*2.0;float a=vC.a*(1.0-smoothstep(.25,1.0,r));if(a<.004)discard;gl_FragColor=vec4(vC.rgb,a);
 #include <colorspace_fragment>
}`;
const size=new THREE.Vector2();
export class Snow{
 readonly points:THREE.Points<THREE.BufferGeometry,THREE.ShaderMaterial>;
 readonly uniforms={uSnow:{value:new THREE.Vector4(0,0,1,800)},uCam:{value:new THREE.Vector3()},uDrift:{value:new THREE.Vector2()},
  uLamps:{value:Array.from({length:LAMPS},()=>new THREE.Vector4())},uEdenCoverMap:COVER_MAP,uEdenCoverA:COVER_A,uEdenCoverB:COVER_B};
 private lampsAt=-Infinity;
 constructor(){
  const g=new THREE.BufferGeometry(),S=new Float32Array(FLAKES*4);
  for(let i=0;i<FLAKES;i++)S.set([hash01(i,21),hash01(i,22),hash01(i,23),hash01(i,24)],i*4);
  g.setAttribute('position',new THREE.BufferAttribute(new Float32Array(FLAKES*3),3));g.setAttribute('aSeed',new THREE.BufferAttribute(S,4));
  this.points=new THREE.Points(g,new THREE.ShaderMaterial({vertexShader:VERT,fragmentShader:FRAG,uniforms:this.uniforms,transparent:true,depthWrite:false}));
  this.points.name='atmosphere: snow';this.points.frustumCulled=false;this.points.userData.cameraTransparent=true;this.points.raycast=()=>{};this.points.renderOrder=6;
  this.points.onBeforeRender=(renderer,_scene,camera)=>{renderer.getDrawingBufferSize(size);const eye=camera as THREE.PerspectiveCamera;
   this.uniforms.uSnow.value.w=size.y/(2*Math.tan((eye.isPerspectiveCamera?eye.fov:50)*Math.PI/360));};
 }
 /** `amount` 0..1; `glow`: the lamps' own glow sprites (halos.ts), where each lamp's head and its strength stand. */
 update(seconds:number,dt:number,amount:number,daylight:number,camera:THREE.Camera,windX:number,windZ:number,wind:number,glow:THREE.InstancedMesh|null,night:number){
  this.points.visible=amount>.01;if(!this.points.visible)return;
  const {uSnow,uCam,uDrift}=this.uniforms,far=NEAR_M*3,go=(.2+wind*3.2)*Math.min(dt,.25);
  uSnow.value.set(seconds%7200,amount,daylight,uSnow.value.w);camera.getWorldPosition(uCam.value);
  uDrift.value.set((uDrift.value.x+windX*go+far)%far,(uDrift.value.y+windZ*go+far)%far);
  if(seconds-this.lampsAt>=.5||seconds<this.lampsAt){this.lampsAt=seconds;this.nearest(glow,night);}
 }
 /** The lamps nearest the camera, read off their glow. */
 private nearest(glow:THREE.InstancedMesh|null,night:number){
  const lamps=this.uniforms.uLamps.value,cam=this.uniforms.uCam.value;for(const l of lamps)l.set(0,0,0,0);
  if(!glow||!glow.visible||night<.05)return;
  const at=glow.instanceMatrix.array,found:[number,number][]=[];
  for(let i=0;i<glow.count;i++){const d=Math.hypot(at[i*16+12]!-cam.x,at[i*16+13]!-cam.y,at[i*16+14]!-cam.z);if(d<40)found.push([d,i]);}
  found.sort((a,b)=>a[0]-b[0]).slice(0,LAMPS).forEach(([,i],k)=>lamps[k]!.set(at[i*16+12]!,at[i*16+13]!,at[i*16+14]!,night*.8));
 }
 dispose(){this.points.removeFromParent();this.points.geometry.dispose();this.points.material.dispose();}
}
