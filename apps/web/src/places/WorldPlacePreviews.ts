import { chooseContextPhoto, planContextPhoto, type PhotoChoice, type PhotoCandidate } from './context-photographer.ts';
import { contextPhotoScene, contextPhotoGeometry, type ContextMesh, type ContextPhotoTarget, type ContextGround } from './context-photo-scene.ts';
import {GRADE_A} from '../atmosphere/grade.ts';
import {cdnRoute} from '../start/cdn-assets.ts';
import {ShotPacer} from '../camera/place-shot-pacer.ts';
import * as THREE from 'three';
import type {WorldLocation} from './WorldLocations.ts';
import {INTERIOR_PLACE_VIEWS,worldPlaceView,type WorldPlaceId} from './WorldPlaces.ts';
const PREVIEW_OWNERS:Readonly<Record<string,string>>={gallery:'eden-library-1',library:'eden-library-1',libraryroom:'eden-library-1','int-library':'eden-library-1',roofseating:'eden-house-3','int-house-3-kitchen':'eden-house-3','int-house-3-living':'eden-house-3','int-house-2':'eden-house-2','int-office-studio':'eden-office-1','int-office-upper-lounge':'eden-office-1','int-office-post-room':'eden-office-1',market:'eden-market-1','int-barn-workshop':'eden-barn-1'};
/** Fit the selected geometry in camera space, including its depth, rather than using a tour distance. */
export function fitPlacePreviewCamera(box:THREE.Box3,direction:THREE.Vector3,aspect=160/112){
 const aim=box.getCenter(new THREE.Vector3()),camera=new THREE.PerspectiveCamera(38,aspect,.01,10000),view=direction.clone().normalize();
 if(view.lengthSq()<.5)view.set(1,.6,1).normalize();
 camera.position.copy(aim).add(view);camera.lookAt(aim);const inverse=camera.quaternion.clone().invert(),vertical=Math.tan(camera.fov*Math.PI/360),horizontal=vertical*aspect;let distance=.1;
 for(const x of[box.min.x,box.max.x])for(const y of[box.min.y,box.max.y])for(const z of[box.min.z,box.max.z]){const p=new THREE.Vector3(x,y,z).sub(aim).applyQuaternion(inverse);distance=Math.max(distance,p.z+Math.abs(p.x)/(horizontal*.88),p.z+Math.abs(p.y)/(vertical*.88));}
 camera.position.copy(aim).addScaledVector(view,distance);camera.lookAt(aim);camera.updateMatrixWorld(true);return camera;
}
/** Transparent thumbnails of the actual authored mesh data, using the world's existing renderer.
 * Work runs only for visible Explore cards, caches at most24 images and never loads a second model. An empty capture
 * (the place not drawn yet, e.g. a god world still streaming its things in) is not cached: the next opening retries. */
export class WorldPlacePreviews{
 private images=new Map<string,string|null>();private pending=new Map<string,{job:Promise<string|null>;wanted:(()=>boolean)[]}>();private closed=false;private revision=0;private tail:Promise<unknown>=Promise.resolve();
 /** Every shot step waits for the visitor to be still and the browser idle (3.74 rollback: back-to-back shots starved clicks). */
 private pacer=new ShotPacer();private maxHidden=.4;
 /** The drawn objects of a place that is one thing (LiveWorld: the entity layer's, for `context:<id>`); none: its region is sliced. */
 owner:(id:string)=>readonly THREE.Object3D[]=()=>[];private stopListening:()=>void;private warmed=false;
 /** What the first picture has asked the card's programs for so far (materials; 0 and 1: the black and the white set), and their linking. */
 private asked=new Set<unknown>();private linked:Promise<unknown>[]=[];
 private renderer:THREE.WebGLRenderer;private live:()=>THREE.Scene|null;private roots:()=>readonly THREE.Object3D[];private pose:()=>()=>void;
 /** `pose` puts the live world in the shot light (PLACE_SHOT_MINUTES, clear, dry, still) and returns the undo; it wraps only
  * the one offscreen render, so the main view never draws it. */
 constructor(renderer:THREE.WebGLRenderer,roots:()=>readonly THREE.Object3D[],live:()=>THREE.Scene|null=()=>null,pose:()=>()=>void=()=>()=>{}){this.renderer=renderer;this.roots=roots;this.live=live;this.pose=pose;this.stopListening=typeof window!=='undefined'?this.pacer.listen(window):()=>{};}
 /** `wanted`: whether the card that asks is still on the screen; once none that asked is, the drawing ends at its next step. */
 capture(id:WorldPlaceId,wanted?:()=>boolean):Promise<string|null>{return this.request(id,alive=>this.render(id,id,alive),wanted);}
 captureLocation(location:WorldLocation,sceneKey:string,wanted?:()=>boolean):Promise<string|null>{const key=sceneKey+':'+location.id;return this.request(key,alive=>this.render(location.id,key,alive,location),wanted);}
 /** Frozen server-owned scene: exact bound geometry, no browser/CDN pixel cache and no live simulation. */
 async captureContext(target: ContextPhotoTarget, entries: readonly ContextMesh[], detail = false, ground?: ContextGround): Promise<{ url?: string; thumb?: string; photo?: PhotoChoice; reason?: string }> {
  const selection = contextPhotoScene(target, entries);
  if (!selection) return { reason: 'needs-viewpoint: unsupported or empty subject geometry' };
  try { return await this.shootContextPhoto(selection, entries, detail ? [640, 448] : [320, 224], ground); }
  finally { selection.dispose(); }
 }
 private async shootContextPhoto(selection: NonNullable<ReturnType<typeof contextPhotoScene>>, entries: readonly ContextMesh[], size: readonly [number, number], ground?: ContextGround) {
  const { mask, subject, planes } = selection, renderer = this.renderer, world = this.live();
  if (!world) return { reason: 'immutable scene unavailable' };
  const [width, height] = size, cw = 80, ch = 56;
  const white = new THREE.MeshBasicMaterial({ color: 0xffffff, fog: false, side: THREE.DoubleSide, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -8, clippingPlanes: planes });
  const black = new THREE.MeshBasicMaterial({ color: 0, fog: false, side: THREE.DoubleSide });
  const check = new THREE.WebGLRenderTarget(cw, ch, { depthBuffer: true }), output = new THREE.WebGLRenderTarget(width, height, { depthBuffer: true });
  output.texture.colorSpace = THREE.SRGBColorSpace;
  const prior = { target: renderer.getRenderTarget(), clear: renderer.getClearColor(new THREE.Color()), alpha: renderer.getClearAlpha(), autoClear: renderer.autoClear, clipping: renderer.localClippingEnabled, override: world.overrideMaterial, background: world.background };
  const pixels = new Uint8Array(cw * ch * 4);
  const count = () => { renderer.readRenderTargetPixels(check, 0, 0, cw, ch, pixels); let total = 0; for (let i = 0; i < pixels.length; i += 4) if (pixels[i] > 127) total++; return total; };
  const cameraFor = (candidate: { eye: readonly number[]; at: readonly number[]; fov: number }) => { const camera = new THREE.PerspectiveCamera(candidate.fov, width / height, .01, 10000); camera.position.fromArray(candidate.eye); camera.lookAt(new THREE.Vector3().fromArray(candidate.at)); camera.updateMatrixWorld(true); return camera; };
  const withCutaway = <T>(candidate: { cutaway?: { occluderIds: string[] } }, work: () => T): T => {
   const selected = new Set(candidate.cutaway?.occluderIds ?? []), changed = entries.filter(entry => selected.has(entry.id)).map(entry => [entry.mesh, entry.mesh.visible] as const);
   try { for (const [mesh] of changed) mesh.visible = false; return work(); }
   finally { for (const [mesh, visible] of changed) mesh.visible = visible; }
  };
  try {
   renderer.localClippingEnabled = true; mask.overrideMaterial = white;
   const plan = planContextPhoto(subject);
   if (plan.candidates[0]) {
    const camera = cameraFor(plan.candidates[0]);
    await renderer.compileAsync(world, camera);
    await renderer.compileAsync(mask, camera);
    world.overrideMaterial = black;
    try { await renderer.compileAsync(world, camera); } finally { world.overrideMaterial = prior.override; }
   }
   const photo = await chooseContextPhoto(plan, async (candidate: PhotoCandidate) => withCutaway(candidate, () => {
    const camera = cameraFor(candidate), geometry = contextPhotoGeometry(subject, candidate, entries, ground);
    renderer.setRenderTarget(check); renderer.setClearColor(0, 1); renderer.autoClear = true;
    renderer.render(mask, camera); const all = count();
    const transparent = entries.filter(entry => entry.mesh.visible && entry.mesh.userData.cameraTransparent).map(entry => entry.mesh);
    for (const mesh of transparent) mesh.visible = false;
    world.background = null; world.overrideMaterial = black;
    let seen = 0;
    try { renderer.render(world, camera); renderer.autoClear = false; renderer.render(mask, camera); seen = count(); }
    finally { for (const mesh of transparent) mesh.visible = true; world.background = prior.background; world.overrideMaterial = prior.override; }
    return { ...geometry, subjectPresent: all > 0, visibleFraction: all ? Math.min(1, seen / all) : 0, projectedFill: all / (cw * ch) };
   }));
   if (photo.status !== 'ready') return { photo, reason: photo.reason };
   const camera = cameraFor(photo), data = new Uint8Array(width * height * 4);
   withCutaway(photo, () => { renderer.autoClear = true; renderer.setRenderTarget(output); renderer.render(world, camera); renderer.readRenderTargetPixels(output, 0, 0, width, height, data); });
   const canvas = document.createElement('canvas'); canvas.width = width; canvas.height = height;
   const context = canvas.getContext('2d'); if (!context) return { photo, reason: 'canvas unavailable' };
   const image = context.createImageData(width, height);
   for (let y = 0; y < height; y++) image.data.set(data.subarray((height - 1 - y) * width * 4, (height - y) * width * 4), y * width * 4);
   context.putImageData(image, 0, 0);
   if (photo.cutaway) { context.fillStyle = '#101010'; context.fillRect(0, height - 22, 78, 22); context.font = 'bold 13px sans-serif'; context.fillStyle = '#ffffff'; context.fillText('Cutaway', 7, height - 7); }
   // #2192: the PNG stays the agents' picture; Explore shows this compact copy of the same pixels (WebP, as the live previews)
   const thumb = canvas.toDataURL('image/webp', .82);
   return { url: canvas.toDataURL('image/png'), ...(thumb.startsWith('data:image/webp') ? { thumb } : {}), photo };
  } finally {
   renderer.setRenderTarget(prior.target); renderer.setClearColor(prior.clear, prior.alpha); renderer.autoClear = prior.autoClear; renderer.localClippingEnabled = prior.clipping;
   world.overrideMaterial = prior.override; world.background = prior.background; mask.overrideMaterial = null;
   check.dispose(); output.dispose(); white.dispose(); black.dispose();
  }
 }
 /** A headless page that only draws places (?placeShots=1, tools/world-launcher/place-shots.mjs) has no visitor to wait for,
  * and keeps the clearest of the 8 views of a place mostly hidden (a house among trees) rather than none. */
 forShots(){this.pacer=new ShotPacer({now:()=>performance.now(),wait:()=>Promise.resolve(),idle:()=>Promise.resolve()},0,0);this.maxHidden=.85;}
 invalidate(){this.revision++;this.images.clear();this.pending.clear();}
 private request(key:string,render:(alive:()=>boolean)=>Promise<string|null>,wanted:()=>boolean=()=>true):Promise<string|null>{
  if(this.closed)return Promise.resolve(null);if(this.images.has(key))return Promise.resolve(this.images.get(key)!);const shared=this.pending.get(key);if(shared){shared.wanted.push(wanted);return shared.job;}const revision=this.revision;
  // given up for good at the first look that finds nobody waiting: who asks after that gets a drawing of its own
  const entry={job:Promise.resolve<string|null>(null),wanted:[wanted]},end=()=>{if(this.pending.get(key)===entry)this.pending.delete(key);};let dropped=false;
  const alive=()=>{if(dropped)return false;if(!this.closed&&revision===this.revision&&entry.wanted.some(w=>w()))return true;dropped=true;end();return false;};
  const job=this.tail.then(()=>alive()?render(alive):null).catch(()=>null).then(image=>{end();if(this.closed||revision!==this.revision)return null;if(image)this.images.set(key,image);if(this.images.size>24)this.images.delete(this.images.keys().next().value!);return image;});entry.job=job;this.pending.set(key,entry);this.tail=job;return job;
 }
 private async render(id:string,key:string,alive:()=>boolean,location?:WorldLocation,whole=true):Promise<string|null>{
  const served=await cdnRoute(placeShotPath(key)).catch(()=>null);if(served)return served.url;  // published per build by the release (perf owns CDN): every visitor sees the same picture
  const kept=readKept(key);if(kept)return kept;
  const view=location??worldPlaceView(id as WorldPlaceId);if(!view||!await this.pacer.turn(alive))return null;const sliceStart=performance.now();  // the region slice below is its own paced step
  const center=new THREE.Vector3().fromArray(view.target),radius=location?Math.min(100,location.radius):Math.min(35,Math.max(8,new THREE.Vector3().fromArray(view.p).distanceTo(center)*.28));
  const scene=new THREE.Scene(),geometries:THREE.BufferGeometry[]=[],instances:THREE.InstancedMesh[]=[],materials=new Map<THREE.Material,THREE.Material>(),target=new THREE.WebGLRenderTarget(160,112,{depthBuffer:true});target.texture.colorSpace=THREE.SRGBColorSpace;
  const material=(original:THREE.Material)=>{let m=materials.get(original);if(!m){m=original.clone();materials.set(original,m);}return m;};
  const point=new THREE.Vector3(),a=new THREE.Vector3(),b=new THREE.Vector3(),c=new THREE.Vector3(),matrix=new THREE.Matrix4();let triangles=0,visited=0;const worldBox=new THREE.Box3(),regionBox=new THREE.Box3(new THREE.Vector3(center.x-radius,-10000,center.z-radius),new THREE.Vector3(center.x+radius,10000,center.z+radius));
  try{
   const roots=this.roots(),owner=PREVIEW_OWNERS[id],selected=owner?roots.flatMap(root=>{const found=root.getObjectByName(owner);return found?[found]:[];}):roots;
   // a listed thing (Explore's `context:<id>`) is pictured from its own drawn meshes, whole, when the page draws it
   try{for(const root of whole?this.owner(id):[]){root.updateWorldMatrix(true,true);root.traverse(object=>{
    for(let parent:THREE.Object3D|null=object;parent&&parent!==root.parent;parent=parent.parent)if(!parent.visible)return;
    if(!(object instanceof THREE.Mesh)||object instanceof THREE.SkinnedMesh||object instanceof THREE.BatchedMesh||Array.isArray(object.material))return;
    const copy=object.clone(false);if(copy instanceof THREE.InstancedMesh)instances.push(copy);copy.matrixAutoUpdate=false;copy.matrix.copy(object.matrixWorld);copy.matrixWorldNeedsUpdate=true;scene.add(copy);
   });}}catch{scene.clear();}  // a mesh that cannot be copied: its region instead
   const owned=scene.children.length>0;
   if(!owned)for(const root of selected){root.updateWorldMatrix(true,true);root.traverse(object=>{
    for(let parent:THREE.Object3D|null=object;parent&&parent!==root;parent=parent.parent)if(!parent.visible)return;
    if(!(object instanceof THREE.Mesh)||object instanceof THREE.SkinnedMesh||Array.isArray(object.material)||/terrain|ground|outside|sea|water|shore|rain|sky|cloud|marker|ring|label/i.test(object.name.startsWith('instances:')?'':object.name))return;  // a god thing's instanced parts are named by their def and palette ("water":…): always the thing itself
    const geometry=object.geometry,position=geometry.getAttribute('position');if(!position||triangles>24000||visited>=120000)return;
    if(!(object instanceof THREE.InstancedMesh)){if(!geometry.boundingBox)geometry.computeBoundingBox();if(geometry.boundingBox&&!worldBox.copy(geometry.boundingBox).applyMatrix4(object.matrixWorld).intersectsBox(regionBox))return;}
    if(object instanceof THREE.InstancedMesh){const selected:number[]=[];for(let i=0;i<object.count;i++){object.getMatrixAt(i,matrix);matrix.premultiply(object.matrixWorld);point.setFromMatrixPosition(matrix);if(Math.hypot(point.x-center.x,point.z-center.z)<=radius)selected.push(i);}if(!selected.length)return;const mesh=new THREE.InstancedMesh(geometry,material(object.material),selected.length),color=new THREE.Color();instances.push(mesh);selected.forEach((source,i)=>{object.getMatrixAt(source,matrix);matrix.premultiply(object.matrixWorld);mesh.setMatrixAt(i,matrix);if(object.instanceColor){object.getColorAt(source,color);mesh.setColorAt(i,color);}});mesh.instanceMatrix.needsUpdate=true;if(mesh.instanceColor)mesh.instanceColor.needsUpdate=true;scene.add(mesh);return;}
    const indices=geometry.index,vertices:number[]=[],normals:number[]=[],colors:number[]=[],uvs:number[]=[],normal=geometry.getAttribute('normal'),color=geometry.getAttribute('color'),uv=geometry.getAttribute('uv'),count=indices?.count??position.count;
    for(let i=0;i<count&&visited<120000;i+=3){visited++;const ia=indices?indices.getX(i):i,ib=indices?indices.getX(i+1):i+1,ic=indices?indices.getX(i+2):i+2;
     a.fromBufferAttribute(position,ia).applyMatrix4(object.matrixWorld);b.fromBufferAttribute(position,ib).applyMatrix4(object.matrixWorld);c.fromBufferAttribute(position,ic).applyMatrix4(object.matrixWorld);
     if(Math.hypot(a.x-center.x,a.z-center.z)>radius||Math.hypot(b.x-center.x,b.z-center.z)>radius||Math.hypot(c.x-center.x,c.z-center.z)>radius)continue;
     for(const j of[ia,ib,ic]){vertices.push(position.getX(j),position.getY(j),position.getZ(j));if(normal)normals.push(normal.getX(j),normal.getY(j),normal.getZ(j));if(color)colors.push(color.getX(j),color.getY(j),color.getZ(j));if(uv)uvs.push(uv.getX(j),uv.getY(j));}triangles++;if(triangles>24000)break;
    }
    if(!vertices.length)return;const sliced=new THREE.BufferGeometry();geometries.push(sliced);sliced.setAttribute('position',new THREE.Float32BufferAttribute(vertices,3));if(normals.length)sliced.setAttribute('normal',new THREE.Float32BufferAttribute(normals,3));else sliced.computeVertexNormals();if(colors.length)sliced.setAttribute('color',new THREE.Float32BufferAttribute(colors,3));if(uvs.length)sliced.setAttribute('uv',new THREE.Float32BufferAttribute(uvs,2));const mesh=new THREE.Mesh(sliced,material(object.material));mesh.matrixAutoUpdate=false;mesh.matrix.copy(object.matrixWorld);mesh.matrixWorldNeedsUpdate=true;scene.add(mesh);
   });}
   this.pacer.done();STEPS.push(['slice',Math.round(performance.now()-sliceStart)]);
   const bare=!scene.children.length;if(bare&&!this.live())return null;  // nothing of the place drawn: with a live world it is still pictured (a lake that is only water), never kept
   scene.updateMatrixWorld(true);
   const inside=location?.inside;  // a one-room building: shot from inside its room at eye level, like the room cards
   const shot=await this.shoot(scene,center,radius,inside??view,key,alive,!!inside||id.startsWith('room:')||Object.hasOwn(INTERIOR_PLACE_VIEWS,id),owned);  // one thing: framed by its own bounds, wherever it is now (a balloon aloft), not its regionif(!shot&&owned)return this.render(id,key,alive,location,false);  // a thing it cannot picture alone (a ground patch): its region
   if(shot&&!bare)keep(key,shot);return shot;
  }finally{target.dispose();for(const mesh of instances)mesh.dispose();for(const g of geometries)g.dispose();for(const m of materials.values())m.dispose();scene.clear();}
 }
 /** Gene 2026-10-23 (#13): a full photogenic shot of the place in the real world (terrain, water, sky, neighbours), not a
  * cut-out of its assets. Rule: frame the place's geometry plus its region at a 35° elevated 3/4 view from its tour side;
  * occlusion check: draw the place alone (white), then the world in black with the place on top, and count how much of the
  * place stays visible; above 40 % hidden, turn 45° and retry, keeping the clearest of the 8 views. */
 private async shoot(mask:THREE.Scene,center:THREE.Vector3,radius:number,view:{readonly p:readonly number[];readonly target:readonly number[]},key:string,alive:()=>boolean,interior=false,exact=false,size:readonly[number,number]=[SHOT_W,SHOT_H]):Promise<string|null>{
  const from=view.p;
  const world=this.live(),live=world??mask,insideWorld=interior&&!!world;  // isolated whole-building thumbnails must fit their geometry, even for a room card
  const t0=performance.now(),bare=!mask.children.length,box=new THREE.Box3().setFromObject(mask),r=world&&!exact?radius*.8:0,extent=r<=0?box.clone():box.clone().union(new THREE.Box3(new THREE.Vector3(center.x-r,center.y,center.z-r),new THREE.Vector3(center.x+r,center.y,center.z+r)));
  // one thing (exact): at least 2.5 m, and a third of its height, of ground around it, so a lamp or a flagpole is pictured whole
  // with its surroundings from a step back and up, never filling the frame with what stands in front of it
  if(exact&&world&&!box.isEmpty()){const c=box.getCenter(new THREE.Vector3()),size=box.getSize(new THREE.Vector3()),half=Math.max(2.5,size.y*.35);extent.union(new THREE.Box3(new THREE.Vector3(c.x-half,box.min.y,c.z-half),new THREE.Vector3(c.x+half,box.min.y,c.z+half)));}
  const aim=extent.getCenter(new THREE.Vector3());
  const az0=Math.atan2(from[0]-aim.x,from[2]-aim.z),el=35*Math.PI/180,W=size[0],H=size[1],CW=80,CH=56,renderer=this.renderer;
  const white=new THREE.MeshBasicMaterial({color:0xffffff,fog:false,polygonOffset:true,polygonOffsetFactor:-2,polygonOffsetUnits:-8}),black=new THREE.MeshBasicMaterial({color:0,fog:false});
  const check=new THREE.WebGLRenderTarget(CW,CH,{depthBuffer:true}),target=new THREE.WebGLRenderTarget(W,H,{depthBuffer:true});target.texture.colorSpace=THREE.SRGBColorSpace;
  // the pixels are copied on the card, in order, and come back when it is done: the page never waits for the card (a busy or a
  // small one kept it for seconds: clicks in the open window waited)
  const back=async(from:THREE.WebGLRenderTarget,w:number,h:number)=>{const pixels=new Uint8Array(w*h*4);await renderer.readRenderTargetPixelsAsync(from,0,0,w,h,pixels);return pixels;};
  const count=async()=>{const small=await back(check,CW,CH);let n=0;for(let i=0;i<small.length;i+=4)if(small[i]>127)n++;return n;};
  /** The drawn world without a new shadow map: the main view's stays as it is. */
  const unshadowed=(draw:()=>void)=>{const map=renderer.shadowMap,auto=map.autoUpdate,due=map.needsUpdate;map.autoUpdate=false;map.needsUpdate=false;try{draw();}finally{map.autoUpdate=auto;map.needsUpdate=due;}};
  let work=0;
  /** One paced step (one or two renders, sent in one go): the renderer state and the live world's hidden markers are back before
   * the main view draws its next frame. What the card gives back is waited for outside it. Null when the job was dropped while waiting. */
  const step=async<T>(label:string,fn:()=>T):Promise<{v:Awaited<T>}|null>=>{
   if(!await this.pacer.turn(alive))return null;
   const s0=performance.now();let sent:T;const previous=renderer.getRenderTarget(),viewport=renderer.getViewport(new THREE.Vector4()),scissor=renderer.getScissor(new THREE.Vector4()),scissorTest=renderer.getScissorTest(),clear=renderer.getClearColor(new THREE.Color()),alpha=renderer.getClearAlpha(),autoClear=renderer.autoClear,gradeStrength=GRADE_A.x;
   const hidden:THREE.Object3D[]=[];live.traverse(o=>{if(o.visible&&/marker|label/i.test(o.name)){o.visible=false;hidden.push(o);}});
   try{renderer.setScissorTest(false);sent=fn();}
   finally{for(const o of hidden)o.visible=true;renderer.setRenderTarget(previous);renderer.setViewport(viewport);renderer.setScissor(scissor);renderer.setScissorTest(scissorTest);renderer.setClearColor(clear,alpha);renderer.autoClear=autoClear;GRADE_A.x=gradeStrength;const ms=performance.now()-s0;work+=ms;STEPS.push([label,Math.round(ms)]);if(STEPS.length>200)STEPS.shift();this.pacer.done(ms);}
   const v=await sent;this.pacer.done(performance.now()-s0);return{v};
  };
  try{
   // the programs these renders need (the black/white occlusion variants of every live material kind, the shot light's
   // other light counts) are linked once, asynchronously, before the first check: compiling them inside a render stalled
   // the first shot for 0.7-1.6 s on a cold context
   if(world&&!this.warmed){
    const eye=fitPlacePreviewCamera(extent,new THREE.Vector3(Math.sin(az0)*Math.cos(el),Math.sin(el),Math.cos(az0)*Math.cos(el)),W/H);
    // the programs are asked for in several steps (together they kept the page 0.25 s), and what was asked for stays so when the
    // card is scrolled past meanwhile: the next card goes on from there
    const sets:{of:unknown[];ask:()=>Promise<unknown>}[]=[black,white].map((one,i)=>({of:[i],ask:()=>{
     const swapped:[THREE.Object3D&{material:unknown},unknown][]=[];renderer.setRenderTarget(check);
     try{live.traverse(o=>{const m=o as THREE.Object3D&{material?:unknown};if(m.material){swapped.push([m as THREE.Object3D&{material:unknown},m.material]);m.material=one;}});return renderer.compileAsync(live,eye);}
     finally{for(const [o,m] of swapped)o.material=m;}
    }})).filter(set=>!this.asked.has(set.of[0]));
    // the shot light's programs, for some materials at a time
    const kinds=new Map<unknown,THREE.Object3D[]>();live.traverse(o=>{const m=(o as THREE.Mesh).material;if(m){const one=Array.isArray(m)?m[0]:m,of=kinds.get(one);if(of)of.push(o);else if(!this.asked.has(one))kinds.set(one,[o]);}});
    const all=[...kinds];
    for(let i=0;i<all.length;i+=WARM_MATERIALS){const some=all.slice(i,i+WARM_MATERIALS),meshes=some.flatMap(([,of])=>of),part=new THREE.Object3D();part.traverse=visit=>{for(const m of meshes)visit(m);};part.traverseVisible=()=>{};  // the lights are the world's own, counted once
     sets.push({of:some.map(([m])=>m),ask:()=>{renderer.setRenderTarget(target);const undo=this.pose();try{return renderer.compileAsync(part,eye,live);}finally{undo();}}});}
    for(const {of,ask} of sets){const sent=await step('warm',()=>({linked:ask()}));if(!sent)return null;for(const one of of)this.asked.add(one);this.linked.push(sent.v.linked.catch(()=>{}));}  // linked beside the page: not a part of a step
    await Promise.all(this.linked);this.linked=[];this.asked.clear();this.warmed=true;
   }
   mask.overrideMaterial=white;let best:THREE.PerspectiveCamera|null=null,bestHidden=2,turn=0;
   // a room ("Inside: …") is pictured from its own tour eye, standing inside it: from above it would be the roof
   for(let k=0;k<(insideWorld?1:8)&&bestHidden>.4;k++){
    const az=az0+k*Math.PI/4,camera=insideWorld?new THREE.PerspectiveCamera(64,W/H,.05,3000):fitPlacePreviewCamera(extent,new THREE.Vector3(Math.sin(az)*Math.cos(el),Math.sin(el),Math.cos(az)*Math.cos(el)),W/H);
    if(insideWorld){camera.position.fromArray(from);camera.lookAt(new THREE.Vector3().fromArray(view.target));camera.updateMatrixWorld(true);}
    const d=camera.position.distanceTo(aim);camera.near=Math.max(.05,d/400);camera.far=d+extent.getSize(new THREE.Vector3()).length();camera.updateProjectionMatrix();  // only what stands before the place can hide it
    const seen=await step('check'+k,async()=>{
     renderer.setRenderTarget(check);renderer.setClearColor(0,1);renderer.autoClear=true;renderer.render(mask,camera);const whole=count();if(!world)return{all:await whole,blocked:0};
     const seeThrough:THREE.Object3D[]=[];live.traverse(o=>{const m=(o as THREE.Mesh).material;if(o.visible&&(/water|sea|sky|cloud|rain|fog/i.test(o.name)||(!!m&&!Array.isArray(m)&&m.transparent&&m.opacity<.95))&&!/marker|label/i.test(o.name))seeThrough.push(o);});  // glass (Verdelis's dome) hides nothing under it
     const background=live.background,override=live.overrideMaterial;for(const o of seeThrough)o.visible=false;live.background=null;live.overrideMaterial=black;
     let left:Promise<number>;try{unshadowed(()=>renderer.render(live,camera));renderer.autoClear=false;renderer.render(mask,camera);left=count();}finally{for(const o of seeThrough)o.visible=true;live.background=background;live.overrideMaterial=override;}
     const [all,clear]=await Promise.all([whole,left]);return{all,blocked:all?1-Math.min(1,clear/all):0};
    });
    if(!seen)return null;
    if(!seen.v.all){if(bare){best=camera;bestHidden=0;break;}continue;}if(!world){best=camera;bestHidden=0;break;}
    if(seen.v.blocked<bestHidden){bestHidden=seen.v.blocked;best=camera;turn=k;}
   }
   if(!best||bestHidden>this.maxHidden)return null;const shotCamera=best;shotCamera.far=Math.max(3000,shotCamera.position.distanceTo(aim)*20);shotCamera.updateProjectionMatrix();
   const rendered=await step('shot',()=>{
    renderer.setRenderTarget(target);if(!world)GRADE_A.x=0;  // the bare place-only picture stays ungraded
    // the live world in the shot light (Gene #13: never the visitor's night or storm); the shadow map is the main view's, left as it is
    const undo=world?this.pose():null;try{unshadowed(()=>renderer.render(live,shotCamera));}finally{undo?.();}
    return back(target,W,H);
   });
   // making the picture of its pixels is a step of its own
   const shot=rendered&&await step('read',()=>{
    const pixels=rendered.v;
    const canvas=document.createElement('canvas');canvas.width=W;canvas.height=H;const ctx=canvas.getContext('2d');if(!ctx)return null;const image=ctx.createImageData(W,H);for(let y=0;y<H;y++)image.data.set(pixels.subarray((H-1-y)*W*4,(H-y)*W*4),y*W*4);ctx.putImageData(image,0,0);
    const webp=canvas.toDataURL('image/webp',.82);return webp.startsWith('data:image/webp')?webp:canvas.toDataURL('image/jpeg',.85);
   });
   STATS.set(key,{turn,hidden:Math.round(bestHidden*100)/100,ms:Math.round(performance.now()-t0),work:Math.round(work),bare});
   return shot?shot.v:null;
  }finally{mask.overrideMaterial=null;check.dispose();target.dispose();white.dispose();black.dispose();}
 }
 dispose(){this.closed=true;this.stopListening();this.invalidate();}
}
declare const __BUILD__:string;
/** Minutes after midnight of the light every place shot is taken in: late morning. */
export const PLACE_SHOT_MINUTES=10*60+30;
/** How many materials' programs one step asks for. */
const WARM_MATERIALS=32;
const BUILD=typeof __BUILD__==='string'?__BUILD__:'dev',SHOT_W=320,SHOT_H=224,KEPT='sim.placeShot.';
/** The last framing per place (turns of 45° from the tour side, share of the place hidden): read by the shot export script. */
/** The last paced shot steps and their main-thread ms (diagnostics, read by the Explore repro). */
export const STEPS:[string,number][]=[];
export const STATS=new Map<string,{turn:number;hidden:number;ms:number;work:number;bare:boolean}>();
/** Where a release publishes a place's shot (world-scoped in the CDN manifest; the query pins the build). */
export function placeShotPath(key:string){return '/place-shots/'+encodeURIComponent(key.replace(/[^\w.:-]+/g,'_'))+'.webp?b='+encodeURIComponent(BUILD);}
/** Shots are kept per build in this browser, so a visitor renders each place once per release. */
function readKept(key:string):string|null{try{return localStorage.getItem(KEPT+BUILD+'.'+key);}catch{return null;}}
function keep(key:string,shot:string){try{localStorage.setItem(KEPT+BUILD+'.'+key,shot);}catch{try{for(let i=localStorage.length-1;i>=0;i--){const k=localStorage.key(i);if(k?.startsWith(KEPT)&&!k.startsWith(KEPT+BUILD+'.'))localStorage.removeItem(k);}localStorage.setItem(KEPT+BUILD+'.'+key,shot);}catch{/* full: the in-memory cache still holds it */}}}
if(typeof window!=='undefined')(window as unknown as {__placeShotStats?:typeof STATS;__placeShotSteps?:typeof STEPS}).__placeShotStats=STATS,(window as unknown as {__placeShotSteps?:typeof STEPS}).__placeShotSteps=STEPS;
