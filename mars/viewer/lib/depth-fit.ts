import * as THREE from 'three';
/** Depth-buffer precision for big views (a fix for surfaces that speckle or flicker at some angles: layered
 * panels, decals, roof layers z-fighting). A 24-bit depth buffer resolves about z²/(near·2²⁴) metres at distance
 * z, so the near plane, not the far plane, sets the precision. Keep near as large as the view allows: a camera
 * h metres above the ground cannot have anything closer than about h·0.035 in front of it without that thing
 * being right under it, so near = clamp(h·0.035, min, max) — 0.1 m at eye height and indoors, up to ~1.5 m for
 * high overview and drone shots (15× the precision there). With an orbit target the near plane also stays well
 * short of the subject. Only perspective cameras; the projection is updated only when near changes by > 2 %.
 * From about 300 m up it goes on to grow, h·0.005 to 10 m (5 m at 1,000 m: paint a centimetre or two above the ground is told
 * from it), but only for a camera whose ground is known (`setDepthFitView`). */
let groundSample:((x:number,z:number)=>number|null)|null=null;
/** Visual ground under the camera (the Eden expansion sets it; otherwise y = 0 is the ground). */
export function setDepthFitGround(sample:((x:number,z:number)=>number|null)|null){groundSample=sample;}
/** What the page knows of a camera of its own, told before each picture: the ground under it (null: none known, y = 0) and how far off
 * what it follows is (a Soul on a roof, a balloon), which is never cut. Without it a camera on a hill counts as high up. */
const views=new WeakMap<THREE.Camera,{ground:number|null;subject:number}>();
export function setDepthFitView(camera:THREE.Camera,ground:number|null,subject=Infinity){const v=views.get(camera);if(v){v.ground=ground;v.subject=subject;}else views.set(camera,{ground,subject});}
/** A height above which a camera draws nothing (a house cut open from above, #11663); null: the whole world again. */
const cuts=new WeakMap<THREE.Camera,number>();
export function setDepthFitCut(camera:THREE.Camera,y:number|null){if(y===null)cuts.delete(camera);else cuts.set(camera,y);}
/**
 * The near plane of a camera's projection laid flat at the height `y`: nothing above it is drawn, whatever draws it, and no
 * shader changes for it (E. Lengyel, "Oblique View Frustum Depth Projection and Clipping"). `p`: the projection, column by column,
 * changed in place; `view`: the world as the camera has it. A camera below `y` is left as it is.
 */
export function cutFlat(p:number[],view:readonly number[],y:number):boolean{
 // the plane "below y" in the camera's own frame: its way is the world's down, turned
 const n=[-view[4]!,-view[5]!,-view[6]!] as const,w=-(n[0]*(view[4]!*y+view[12]!)+n[1]*(view[5]!*y+view[13]!)+n[2]*(view[6]!*y+view[14]!));
 if(w>=0)return false;
 const qx=(Math.sign(n[0])+p[8]!)/p[0]!,qy=(Math.sign(n[1])+p[9]!)/p[5]!,qw=(1+p[10]!)/p[14]!,k=2/(n[0]*qx+n[1]*qy-n[2]+w*qw);
 p[2]=n[0]*k;p[6]=n[1]*k;p[10]=n[2]*k+1;p[14]=w*k;
 return true;
}
const _p=new THREE.Vector3();
export function fitNearPlane(camera:THREE.Camera,opts:{min?:number;max?:number;k?:number;target?:THREE.Vector3|null}={}){
 const cam=camera as THREE.PerspectiveCamera;if(!cam.isPerspectiveCamera)return cam;
 const min=opts.min??.1,max=opts.max??1.5,k=opts.k??.035,view=views.get(camera);cam.getWorldPosition(_p);
 const g=view?view.ground:groundSample?.(_p.x,_p.z),ground=g!==null&&g!==undefined&&Number.isFinite(g)?g:0;
 let near=Math.min(max,Math.max(min,(_p.y-ground)*k));
 if(view)near=Math.max(min,Math.min(Math.max(near,Math.min(10,(_p.y-ground)*.005)),view.subject*.05));
 if(opts.target)near=Math.max(min,Math.min(near,_p.distanceTo(opts.target)*.2));
 const cut=cuts.get(camera);
 if(cut!==undefined||Math.abs(near-cam.near)>cam.near*.02){cam.near=near;cam.updateProjectionMatrix();}
 if(cut!==undefined&&cutFlat(cam.projectionMatrix.elements,cam.matrixWorldInverse.elements,cut))cam.projectionMatrixInverse.copy(cam.projectionMatrix).invert();
 return cam;
}
