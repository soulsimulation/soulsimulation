// The piano overlay observes the recorded seat/root and shared audible score.
// It fits the hand to the keys before the body, where and as large as the world has them (#12026), with the existing arm IK.
import * as THREE from 'three';
import type {PlayedAt} from './activity-poses.ts';
import {BODY_MODEL,ik,palm,setWorldQuat,swing,turn,type Arm} from './rig.ts';
const V=()=>new THREE.Vector3();
const P=(o:THREE.Object3D)=>o.getWorldPosition(V());
/** Palm down and fingers gently curled toward the keys. Solve the wrist once,
 * preserving that orientation; no body/root, seat, bone length or score changes. */
export function posePianoHand(arm:Arm,origin:THREE.Vector3,goal:THREE.Vector3,ahead_:THREE.Vector3,right_:THREE.Vector3,keyY:number,[ahead,,aside,size,askew]:PlayedAt,lift:number,weight:number,sampleSkin:(visit:(p:THREE.Vector3)=>void)=>void){
 if(arm.fingers.length!==16||weight<=0)return;
 // square to the keys, however the body stands to them
 const c=Math.cos(askew),s=Math.sin(askew),fwd=V().addScaledVector(ahead_,c).addScaledVector(right_,s),right=V().addScaledVector(ahead_,-s).addScaledVector(right_,c);
 const before=weight<1?[arm.upper,arm.lower,arm.hand,...arm.fingers,...arm.thumb].map(o=>({o,q:o.quaternion.clone(),p:o.position.clone()})):[];
 const f=palm(arm,V()).sub(P(arm.hand)).normalize(),across=P(arm.fingers[1]).sub(P(arm.fingers[13]));
 across.addScaledVector(f,-across.dot(f)).normalize();
 // (the palm is the side to which the fingers of a hanging hand bend, as in hand-games.ts)
 const n=(arm.side>0?V().crossVectors(f,across):V().crossVectors(across,f)).normalize(),inv=arm.hand.getWorldQuaternion(new THREE.Quaternion()).invert();
 const fl=f.applyQuaternion(inv),nl=n.applyQuaternion(inv),bl=V().crossVectors(fl,nl),N=V().set(0,-1,0),F=fwd.clone(),B=V().crossVectors(F,N);
 const q=new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(F,N,B).multiply(new THREE.Matrix4().makeBasis(fl,nl,bl).transpose()));
 setWorldQuat(arm.hand,q);
 for(let finger=0;finger<4;finger++){
  const chain=arm.fingers.slice(finger*4,finger*4+4);
  for(let j=1;j<3;j++){const a=P(chain[j-1]),b=P(chain[j]),c=P(chain[j+1]);swing(chain[j],c,b.clone().addScaledVector(b.clone().sub(a).normalize(),b.distanceTo(c)),1);}
  const d=P(chain[2]).sub(P(chain[1])).normalize(),axis=V().crossVectors(d,N).normalize();
  for(let j=1;j<4;j++)turn(chain[j],axis,[0,.5,.55,.2][j]);
 }
 const currentPalm=palm(arm,V()),wrist=P(arm.hand);
 if(arm.thumb.length===3){const tip=P(arm.thumb[2]),target=tip.clone().setY(currentPalm.y-.01);swing(arm.thumb[0],tip,target,1);}
 // Fit the actual skinned hand where it overlaps the keyboard, including the
 // thumb and palm. The keys are 16 cm deep about their middle, the
 // black ones 7 cm of that, and the white 12.5 mm lower than those; larger and smaller with the thing.
 const shift=goal.clone().sub(currentPalm),projected=V();shift.y=0;let dy=-Infinity;
 sampleSkin(p=>{projected.copy(p).add(shift).sub(origin);const depth=projected.dot(fwd),along=projected.dot(right);
  const on=(depth-ahead)/size;if(on>=-.08&&on<=.08&&Math.abs(along-aside)<=.65*size){const top=keyY-(on>=.005&&on<=.075?0:.0125*size);dy=Math.max(dy,top-p.y);}
 });
 if(!Number.isFinite(dy)){const low=Math.min(...[3,7,11,15].map(i=>P(arm.fingers[i]).y),...(arm.thumb.length?[P(arm.thumb.at(-1)!).y]:[]),currentPalm.y-.02);dy=keyY-low;}
 goal.y=currentPalm.y+dy+.002+lift;
 const wristGoal=goal.clone().sub(currentPalm).add(wrist),pole=right.clone().multiplyScalar(-arm.side*.6).add(new THREE.Vector3(0,-.5,0)).addScaledVector(fwd,-.2);
 ik(arm.upper,arm.lower,wrist,wristGoal,pole,1,BODY_MODEL.maxExtension);
 setWorldQuat(arm.hand,q);
 for(const b of before){b.o.quaternion.copy(b.q.slerp(b.o.quaternion.clone(),weight));b.o.position.copy(b.p.lerp(b.o.position.clone(),weight));}
 arm.upper.updateMatrixWorld(true);
}
