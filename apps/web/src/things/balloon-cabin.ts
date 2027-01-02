import * as THREE from 'three';
/** The balloon's own measures and meshes, apart from the ride (WorldBalloonRide.ts). A god's balloon takes its basket from
 * here (gen-mesh/kits/balloon.mesh.ts) and is drawn with a world's first picture; the ride's route, frames and riders load
 * with the app. Keep this file free of them: whatever it imports, every visitor loads first (PHASE_ONE_CEILING, vite.config.ts). */

export type RideSeat={slot:string;at:readonly [number,number];yaw:number;pose:string};
export const BALLOON={def:'hot-air-balloon',basket:{length:1.5,width:1.2,height:1.1},envelope:{radius:4.2,mouthHeight:3.2,crownHeight:12.9},
  seats:[{slot:'rider-a',at:[.3,-.3],yaw:.35,pose:'stand, hands on the rim'},{slot:'rider-b',at:[.3,.3],yaw:-.35,pose:'stand, hands on the rim'}] as RideSeat[],
  door:{at:[-1.25,0] as const,width:.56,note:'an open doorway in the back wall; riders walk in and out through it, never over the rim'}} as const;
/** The floor of a balloon in the world, m over its origin: how high its entry's places are, where the riders' feet stand
 *  (content/kinds/rides/balloon.json; gen-mesh/kits/balloon.mesh.test.ts holds the two together). The world does not scale it with the thing. */
export const WORLD_FLOOR_Y=.1;

export type V3=[number,number,number];
export class Builder{
 pos:number[]=[];col:number[]=[];nor:number[]=[];private c=new THREE.Color();private n=new THREE.Vector3();private e1=new THREE.Vector3();private e2=new THREE.Vector3();
 tri(color:string,a:V3,b:V3,d:V3,na?:V3,nb?:V3,nd?:V3){this.c.set(color);
  if(!na){this.e1.set(b[0]-a[0],b[1]-a[1],b[2]-a[2]);this.e2.set(d[0]-a[0],d[1]-a[1],d[2]-a[2]);this.n.crossVectors(this.e1,this.e2).normalize();}
  for(const [p,nn] of [[a,na],[b,nb],[d,nd]] as [V3,V3|undefined][]){this.pos.push(...p);this.col.push(this.c.r,this.c.g,this.c.b);if(nn)this.nor.push(...nn);else this.nor.push(this.n.x,this.n.y,this.n.z);}}
 quad(color:string,a:V3,b:V3,c:V3,d:V3){this.tri(color,a,b,c);this.tri(color,a,c,d);}
 box(color:string,x:number,y:number,z:number,w:number,h:number,d:number,yaw=0){
  const cs=Math.cos(yaw),sn=Math.sin(yaw),P=(dx:number,dy:number,dz:number):V3=>[x+dx*cs-dz*sn,y+dy,z+dx*sn+dz*cs],X=[-w/2,w/2],Y=[0,h],Z=[-d/2,d/2];
  this.quad(color,P(X[0],Y[0],Z[1]),P(X[1],Y[0],Z[1]),P(X[1],Y[1],Z[1]),P(X[0],Y[1],Z[1]));this.quad(color,P(X[1],Y[0],Z[0]),P(X[0],Y[0],Z[0]),P(X[0],Y[1],Z[0]),P(X[1],Y[1],Z[0]));
  this.quad(color,P(X[1],Y[0],Z[1]),P(X[1],Y[0],Z[0]),P(X[1],Y[1],Z[0]),P(X[1],Y[1],Z[1]));this.quad(color,P(X[0],Y[0],Z[0]),P(X[0],Y[0],Z[1]),P(X[0],Y[1],Z[1]),P(X[0],Y[1],Z[0]));
  this.quad(color,P(X[0],Y[1],Z[1]),P(X[1],Y[1],Z[1]),P(X[1],Y[1],Z[0]),P(X[0],Y[1],Z[0]));}
 /** thin line as a crossed pair of quads */
 rope(color:string,a:V3,b:V3,w=.03){this.quad(color,a,[a[0]+w,a[1],a[2]],[b[0]+w,b[1],b[2]],b);this.quad(color,a,[a[0],a[1],a[2]+w],[b[0],b[1],b[2]+w],b);}
 geometry(){const g=new THREE.BufferGeometry();g.setAttribute('position',new THREE.Float32BufferAttribute(this.pos,3));g.setAttribute('color',new THREE.Float32BufferAttribute(this.col,3));g.setAttribute('normal',new THREE.Float32BufferAttribute(this.nor,3));g.computeBoundingSphere();return g;}
}
/** Envelope profile [height above the basket floor, radius]: a classic teardrop from the mouth to the crown. */
const PROFILE:readonly [number,number][]=[[3.2,.85],[4.4,1.7],[5.8,2.9],[7.2,3.8],[8.7,4.2],[10,4.1],[11.1,3.5],[12,2.5],[12.6,1.3],[12.9,0]];
const GORES=16,RED='#c8382c',CREAM='#f2ebdb',GOLD='#e0b040',WICKER='#b98a52',WICKER_DARK='#7c5530',LEATHER='#4a3020',STEEL='#5a5a5e';
export const ROPE='#cdbf9c',WOOD='#8b6440',SAND='#b49c70';
/** Balloon in basket-local space (origin = basket floor centre, +x forward). Hollow basket so riders show inside. */
/** Half the door gap in the back wall (BALLOON.door.width / 2); the cabin's canopy valance (its bottom edge = the door's lintel,
 *  2.08 m) and the burner frame stand above the head of the tallest Soul at its place (Gene 2026-10-23: no head through the "ceiling"). */
const DOOR_HALF=BALLOON.door.width/2,CANOPY_Y=2.3;
export const FRAME_Y=2.75;
/** `basketOnly`: the cabin without the envelope (a god's balloon keeps its own envelope; its load tapes reach `mouthY`). `floorY`: how high
 *  the riders' feet are over the basket's origin; the floor's top is there, and the floor goes as far below the origin as it stands above it
 *  (the ground at a wall may lie that much higher or lower). */
export function buildBalloon(o:{basketOnly?:boolean;mouthY?:number;floorY?:number}={}){
 const b=new Builder(),L=BALLOON.basket.length,W=BALLOON.basket.width,H=BALLOON.basket.height,mouthY=o.mouthY??PROFILE[0][0],F=o.floorY??0,under=Math.max(.075,F);
 if(!o.basketOnly)for(let j=0;j<PROFILE.length-1;j++){const [h0,r0]=PROFILE[j],[h1,r1]=PROFILE[j+1];
  // smooth normals across gores from the profile slope
  const nrm=(k:number):[number,number]=>{const [ha,ra]=PROFILE[Math.max(0,k-1)],[hb,rb]=PROFILE[Math.min(PROFILE.length-1,k+1)],dh=hb-ha,dr=rb-ra,l=Math.hypot(dh,dr)||1;return [dh/l,-dr/l];};
  const [n0h,n0y]=nrm(j),[n1h,n1y]=nrm(j+1);
  for(let g=0;g<GORES;g++){const a=g/GORES*Math.PI*2,c=(g+1)/GORES*Math.PI*2,ca=Math.cos(a),sa=Math.sin(a),cc=Math.cos(c),sc=Math.sin(c);
   const color=j===PROFILE.length-2?RED:j===4?GOLD:g%2?CREAM:RED;
   const A:V3=[ca*r0,h0,sa*r0],B:V3=[ca*r1,h1,sa*r1],C:V3=[cc*r1,h1,sc*r1],D:V3=[cc*r0,h0,sc*r0];
   const nA:V3=[ca*n0h,n0y,sa*n0h],nB:V3=[ca*n1h,n1y,sa*n1h],nC:V3=[cc*n1h,n1y,sc*n1h],nD:V3=[cc*n0h,n0y,sc*n0h];
   b.tri(color,A,B,C,nA,nB,nC);b.tri(color,A,C,D,nA,nC,nD);}}
 // wicker walls (double-sided material shows the inside), floor, padded leather rim
 const x0=-L/2,x1=L/2,z0=-W/2,z1=W/2;
 b.quad(WICKER,[x0,0,z1],[x1,0,z1],[x1,H,z1],[x0,H,z1]);b.quad(WICKER,[x1,0,z0],[x0,0,z0],[x0,H,z0],[x1,H,z0]);
 b.quad(WICKER,[x1,0,z1],[x1,0,z0],[x1,H,z0],[x1,H,z1]);
 // the back wall (local -x) has the door: two wall pieces either side of a static open gap DOOR_HALF wide each way (no gate leaf:
 // the doorway's posts and lintel are part of this one basket mesh, so the ride stays four meshes)
 const g=DOOR_HALF;b.quad(WICKER,[x0,0,z0],[x0,0,-g],[x0,H,-g],[x0,H,z0]);b.quad(WICKER,[x0,0,g],[x0,0,z1],[x0,H,z1],[x0,H,g]);
 // a cabin, not a crate: corner posts up to a canopy valance above the tallest head; the door posts carry the valance as a lintel
 const cy=CANOPY_Y,vh=.22;for(const z of [-g,g])b.box(WOOD,x0,0,z,.07,cy-vh,.06);// door posts
 for(const [sx,sz] of [[-1,-1],[1,-1],[1,1],[-1,1]] as const)b.box(WOOD,sx*(L/2-.03),0,sz*(W/2-.03),.06,cy,.06);
 for(const [x,z,w,d] of [[0,z1,L+.06,.03],[0,z0,L+.06,.03],[x1,0,.03,W+.06],[x0,0,.03,W+.06]] as const){b.box(RED,x,cy-vh,z,w,vh,d);b.box(CREAM,x,cy-vh-.005,z,w+.01,.045,d+.01);}
 // the floor, its edge outside the walls and in the doorway as the sill; its underside is seen in flight
 b.box(WICKER_DARK,0,-under,0,L+.04,under+F,W+.04);b.quad(WICKER_DARK,[x0-.02,-under,z0-.02],[x1+.02,-under,z0-.02],[x1+.02,-under,z1+.02],[x0-.02,-under,z1+.02]);
 const side=(W/2-g),mid=(W/2+g)/2;for(const [x,z,w,d] of [[0,z1,L+.08,.09],[0,z0,L+.08,.09],[x1,0,.09,W],[x0,-mid,.09,side],[x0,mid,.09,side]] as const)b.box(LEATHER,x,H-.02,z,w,.09,d);
 // wicker weave bands so the basket reads as woven, not as a crate
 for(const y of [.28,.56,.84])for(const [x,z,w,d] of [[0,z1+.006,L,.01],[0,z0-.006,L,.01],[x1+.006,0,.01,W],[x0-.006,-mid,.01,side],[x0-.006,mid,.01,side]] as const)b.box(WICKER_DARK,x,y,z,w,.05,d);
 // burner frame: four uprights, a square, the twin burner, load tapes to the mouth
 const fy=FRAME_Y;for(const [sx,sz] of [[-1,-1],[1,-1],[1,1],[-1,1]] as const){b.rope(STEEL,[sx*(L/2-.03),CANOPY_Y,sz*(W/2-.03)],[sx*.45,fy,sz*.4],.035);b.rope(ROPE,[sx*.45,fy,sz*.4],[sx*.62,mouthY+.05,sz*.62],.025);}
 for(const [a,c] of [[[-.45,-.4],[.45,-.4]],[[.45,-.4],[.45,.4]],[[.45,.4],[-.45,.4]],[[-.45,.4],[-.45,-.4]]] as const)b.rope(STEEL,[a[0],fy,a[1]],[c[0],fy,c[1]],.04);
 b.box(STEEL,0,fy-.18,0,.42,.28,.3);b.box('#2e2e30',-.1,fy+.1,0,.14,.12,.14);b.box('#2e2e30',.1,fy+.1,0,.14,.12,.14);
 // fuel tanks in the back corners, below the rim, clear of the door
 for(const z of [-.44,.44])b.box('#7a8590',-.5,F,z,.3,.75,.24);
 return b.geometry();
}
