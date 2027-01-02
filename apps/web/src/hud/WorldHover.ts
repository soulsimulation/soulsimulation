import {onAir} from '../start/on-air.ts';
import * as THREE from 'three';
import {cameraGround} from '../camera/WorldCameraGround.ts';
import {WorldVisibilityInstances} from '../drawing/WorldVisibilityInstances.ts';
import {CLICK_PIVOT_DELAY_MS} from '../camera/WorldRtsCamera.ts';
export type HoverTarget={kind:'soul'|'object'|'place';id:string;name:string;detail?:string;point:THREE.Vector3;markerPoint?:THREE.Vector3;radius:number;/** What stands for it in the world's stream: the ring goes with it. */entity?:string;
 /** A thing of the world's stream: a click opens its card (ThingCard.tsx) and leaves the camera and the Soul it follows alone. */card?:true;/** Such a thing that shows its name and ring at any size: a sign, or one with places to use. */marked?:boolean};
export type HoverPlace={id:string;name:string;polygon:readonly(readonly[number,number])[];level?:number;schedule?:readonly{label:string}[]};
export function containingPlace(point:THREE.Vector3,places:readonly HoverPlace[]):HoverPlace|null{
 let best:HoverPlace|null=null,area=Infinity;
 for(const place of places){if(place.level&&Math.abs(point.y-place.level*3)>2)continue;const poly=place.polygon;let inside=false,size=0;
  for(let i=0,j=poly.length-1;i<poly.length;j=i++){const [x,z]=poly[i],[a,b]=poly[j];if(z>point.z!==b>point.z&&point.x<(a-x)*(point.z-z)/(b-z)+x)inside=!inside;size+=(a+x)*(b-z);}
  if(inside&&Math.abs(size)<area){best=place;area=Math.abs(size);}
 }return best;
}
/** #10189: the mouse's rays go by the page's triangle cells: a model of a few million triangles took 200 to 300 ms a pick.
 *  Cells still missing are made this many ms at a time while the mouse rests; a click makes the rest at once. */
const RAYS=new WorldVisibilityInstances(),MAKE_MS=6;
/** How long after a look the next one comes, for a mouse that moves and for one that rests. */
const MOVE_MS=34,REST_MS=250;
/** Whether the mouse passing over it shows its name and ring: a thing larger than a person (a house, a tree) only when it is
 *  `marked`. A click opens its card all the same. */
const named=(t:HoverTarget)=>!t.card||t.radius<=2||!!t.marked;
/** Whether what stands behind it is hidden by it. */
const solid=(o:THREE.Object3D)=>o.userData.cameraTransparent!==true&&[(o as THREE.Mesh).material].flat().some(m=>m&&m.visible&&(!m.transparent||m.opacity>=.5));
/** A drawing of things that move, all in one mesh (MotionInstancer.ts): the thing itself stands in the same place and answers. */
const pooled=(o:THREE.Object3D)=>o.parent?.name==='motion pools';
/** What lies under the mouse, one shared marker and a plain-text tooltip. */
export class WorldHover{
 /** A page that goes out as a stream marks nothing under the pointer, and doesn't look. */
 private readonly streamed=typeof location!=='undefined'&&onAir(location.search);
 readonly marker=new THREE.Mesh(new THREE.RingGeometry(.58,.67,48).rotateX(-Math.PI/2),new THREE.MeshBasicMaterial({color:'#fff0ab',transparent:true,opacity:.6,depthTest:false,side:THREE.DoubleSide}));
 private tooltip:HTMLDivElement;private pointer:{x:number;y:number;ndc:THREE.Vector2}|null=null;private last=0;private held=false;/** The mouse moved since the last look; that look lacked cells; how long it took, ms. */private moved=false;private unmade=false;private took=0;private listeners:[EventTarget,string,EventListener][]=[];private timer:ReturnType<typeof setTimeout>|null=null;
 private target:HoverTarget|null=null;private waiting:ReturnType<typeof setTimeout>|null=null;
 private canvas:HTMLCanvasElement;
 private camera:THREE.PerspectiveCamera;
 private o:{scene:()=>THREE.Object3D;roots:()=>readonly THREE.Object3D[];entity:(id:string)=>Omit<HoverTarget,'radius'>|null;copy?:(mesh:THREE.Object3D,place:number)=>{id:string;box:THREE.Box3}|null;places:()=>readonly HoverPlace[];available:()=>boolean;inspect:(t:HoverTarget)=>void};
 constructor(canvas:HTMLCanvasElement,camera:THREE.PerspectiveCamera,o:{scene:()=>THREE.Object3D;roots:()=>readonly THREE.Object3D[];entity:(id:string)=>Omit<HoverTarget,'radius'>|null;copy?:(mesh:THREE.Object3D,place:number)=>{id:string;box:THREE.Box3}|null;places:()=>readonly HoverPlace[];available:()=>boolean;inspect:(t:HoverTarget)=>void}){this.canvas=canvas;this.camera=camera;this.o=o;
  this.marker.name='hover-ring';this.marker.visible=false;this.marker.renderOrder=997;
  this.tooltip=document.createElement('div');this.tooltip.className='world-hover-tooltip';this.tooltip.hidden=true;this.tooltip.setAttribute('role','tooltip');canvas.parentElement?.append(this.tooltip);
  const listen=(t:EventTarget,n:string,f:EventListener)=>{t.addEventListener(n,f);this.listeners.push([t,n,f]);};
  listen(canvas,'pointermove',((e:PointerEvent)=>{if(e.buttons){this.clear();return;}this.remember(e);}) as EventListener);
  listen(canvas,'pointerleave',()=>{this.pointer=null;this.clear();});
  listen(canvas,'dblclick',()=>this.takeBack());
  listen(canvas,'pointerdown',((e:PointerEvent)=>{this.held=true;this.takeBack();this.clear();if(e.pointerType==='touch'){this.remember(e);this.timer=setTimeout(()=>{const t=this.pick(e.clientX,e.clientY);if(t){this.show(t,e.clientX,e.clientY);this.o.inspect(t);}},450);}}) as EventListener);
  listen(canvas,'pointerup',()=>{this.held=false;if(this.timer)clearTimeout(this.timer);this.timer=null;});
  listen(canvas,'pointercancel',()=>{this.held=false;this.pointer=null;this.clear();});
 }
 private remember(e:PointerEvent){this.moved=true;const r=this.canvas.getBoundingClientRect();this.pointer={x:e.clientX,y:e.clientY,ndc:new THREE.Vector2((e.clientX-r.left)/r.width*2-1,-(e.clientY-r.top)/r.height*2+1)};}
 /** A click on `t`. A thing's card waits as long as the pivot does for a second click: opened at once it would lie under the
  *  second tap of a double-tap, which then never flies. The next press, or the double-click itself, takes it back. */
 click(t:HoverTarget){this.takeBack();if(!t.card){this.o.inspect(t);return;}this.waiting=setTimeout(()=>{this.waiting=null;this.o.inspect(t);},CLICK_PIVOT_DELAY_MS);}
 private takeBack(){if(this.waiting)clearTimeout(this.waiting);this.waiting=null;}
 pick(x:number,y:number):HoverTarget|null{return this.under(x,y,Infinity);}
 private under(x:number,y:number,ms:number):HoverTarget|null{
  if(!this.o.available())return null;const r=this.canvas.getBoundingClientRect();if(!r.width||!r.height)return null;
  const ray=new THREE.Raycaster();ray.setFromCamera(new THREE.Vector2((x-r.left)/r.width*2-1,-(y-r.top)/r.height*2+1),this.camera);
  const visible=(o:THREE.Object3D)=>{for(let p:THREE.Object3D|null=o;p;p=p.parent)if(!p.visible)return false;return true;};
  const all=new Set(this.o.roots()),roots=[...all].filter(r=>{for(let p=r.parent;p;p=p.parent)if(all.has(p))return false;return true;});if(ms<Infinity&&!RAYS.ready(roots,ray,ms)){this.unmade=true;return null;}
  let through:HoverTarget|null=null;
  /* A thing with a card: seen from inside it is only what is round you, and through its glass you ask for what is behind (it answers when nothing is). */
  const asked=(t:HoverTarget,box:THREE.Box3,hit:THREE.Object3D)=>{if(box.containsPoint(this.camera.position))return null;if(solid(hit))return t;through??=t;return null;};
  search:for(const hit of RAYS.nearest(roots,ray)){if(pooled(hit.object)||!visible(hit.object))continue;let o:THREE.Object3D|null=hit.object;
   const copy=hit.instanceId===undefined?null:this.o.copy?.(hit.object,hit.instanceId)??null,thing=copy&&this.o.entity(copy.id);
   if(thing){/* one of many copies drawn as one mesh: the mesh's own box is all of theirs */
    const t=asked({...thing,markerPoint:thing.point,radius:Math.max(.5,copy.box.getSize(new THREE.Vector3()).length()/2)},copy.box,hit.object);
    if(t)return t;if(solid(hit.object))break;continue;
   }
   while(o){const id=typeof o.userData.entity==='string'?o.userData.entity:o.name;const entity=id?this.o.entity(id):null;if(entity){
     const box=new THREE.Box3().setFromObject(o),size=box.getSize(new THREE.Vector3());
     const valid=!box.isEmpty()&&[...box.min.toArray(),...box.max.toArray()].every(Number.isFinite);
     const t:HoverTarget={...entity,entity:id,markerPoint:entity.point,point:valid?box.getCenter(new THREE.Vector3()):entity.point,radius:valid?Math.max(.5,size.length()/2):entity.kind==='soul'?1:2};
     if(!t.card||asked(t,box,hit.object))return t;if(solid(hit.object))break search;continue search;
   }o=o.parent;}
   if(solid(hit.object))break;
  }
  if(through)return through;
  if(ray.ray.direction.y>=-.02)return null;let ground:THREE.Vector3|null=null;
  for(let t=1;t<600;t+=Math.max(1,t*.025)){const p=ray.ray.at(t,new THREE.Vector3()),height=cameraGround.heightAt(this.o.scene(),p.x,p.z)??0;if(p.y<=height){p.y=height;ground=p;break;}}
  if(!ground)return null;const place=containingPlace(ground,this.o.places());if(!place)return null;
  const point=new THREE.Vector3();for(const p of place.polygon)point.add(new THREE.Vector3(p[0],ground.y,p[1]));point.multiplyScalar(1/place.polygon.length);
  return {kind:'place',id:place.id,name:place.name,detail:place.schedule?.map(s=>s.label).join(' · '),point,radius:Math.max(8,...place.polygon.map(p=>Math.hypot(p[0]-point.x,p[1]-point.z)))};
 }
 private mark(p:THREE.Vector3){this.marker.position.copy(p);this.marker.position.y+=.05;}
 private show(t:HoverTarget,x:number,y:number){this.target=t;this.marker.visible=!this.streamed;this.mark(t.markerPoint??t.point);this.marker.scale.setScalar(t.kind==='place'?Math.min(7,t.radius*.25):1);this.canvas.style.cursor='pointer';
  // #1645: a Soul's name and doing are on its name tag under the body (the tag shows the doing line while hovered), so
  // a Soul gets the ring and no tooltip; a bubble above would only repeat the tag. Objects and places keep the tooltip.
  if(t.kind==='soul'){this.tooltip.hidden=true;return;}
  this.tooltip.textContent=hoverTooltipText(t.name,t.detail);this.tooltip.title=t.name+(t.detail?' · '+t.detail:'');const r=this.canvas.getBoundingClientRect();this.tooltip.style.left=Math.max(8,Math.min(r.width-180,x-r.left+12))+'px';this.tooltip.style.top=Math.max(8,y-r.top-40)+'px';this.tooltip.hidden=false;}
 /** The Soul under the pointer, if any (its name tag shows its doing line while hovered). */
 get hoveredSoul():string|null{return this.target?.kind==='soul'?this.target.id:null;}
 /** A look when the mouse has moved (30 a second at most), and now and then while it rests: the world goes on under it. In between, the ring
  *  goes with what it marks. Where a look takes long the next one waits ten times as long, up to `REST_MS`: what the mouse comes to rest on always shows by then. */
 update(now:number){if(this.streamed||this.held||!this.pointer)return;
  if(now-this.last<Math.min(REST_MS,Math.max(this.moved?MOVE_MS:REST_MS,this.took*10))){const at=this.target?.entity===undefined?null:this.o.entity(this.target.entity);if(at)this.mark(at.point);return;}
  this.last=now;this.moved=this.unmade=false;const began=performance.now(),t=this.under(this.pointer.x,this.pointer.y,MAKE_MS);this.took=performance.now()-began;this.moved=this.unmade;if(t&&named(t))this.show(t,this.pointer.x,this.pointer.y);else this.clear();}
 clear(){this.target=null;this.marker.visible=false;this.tooltip.hidden=true;this.canvas.style.cursor='';if(this.timer)clearTimeout(this.timer);this.timer=null;}
 dispose(){this.takeBack();this.clear();for(const [t,n,f] of this.listeners)t.removeEventListener(n,f);this.tooltip.remove();this.marker.removeFromParent();this.marker.geometry.dispose();(this.marker.material as THREE.Material).dispose();}
}

export function hoverTooltipText(name:string,detail?:string){const short=(text:string,max:number)=>text.length>max?text.slice(0,max-1).trimEnd()+'…':text;return short(name,54)+(detail?' · '+short(detail,76):'');}
