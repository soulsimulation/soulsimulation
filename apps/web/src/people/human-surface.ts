// The body's own surface: which points of the skin lie lowest, foremost and at each limb, measured once per model, and how high a lying body rests.
import * as THREE from 'three';
import { humanGroundSampler } from './people-light.ts';
import { NEARBY, seatedSupportY } from './seated-ground.ts';
import { lowestOver } from './lowest-point.ts';
import type { Rig, Template } from './people.ts';
import { BODY_DRAW } from './body-merge.ts';
import { PACK_BONE } from '../things/pack.ts';
import { BODY_MODEL, UP, ankleLocal, armLen, palm, turn, type Arm, type Spine } from './rig.ts';
import { lowestOf } from './lowest-point.ts';
import { measureStairRigContact } from './stair-rig-contact.ts';
import { stairShoeRefs } from './stair-shoe-refs.ts';
import { settle, tipped, type AsleepPart } from './asleep-pose.ts';
import type { Trunk } from './hug-pose.ts';
import { type BodyPart, type GatheredRefs, type RestCache, V, type VertexRefs, type View } from './human-view.ts';

export function poseBones(model:THREE.Object3D) {
  const joints:THREE.Object3D[]=[];model.traverse(o=>{if((o as THREE.Bone).isBone)joints.push(o);});return joints;
}

/**
 * Rig measurements in the person's frame from the Idle clip at t = 0, holder at the origin facing
 * +x (right = +z): hip / pivot / ankle heights, leg and arm lengths, shoulder position, ankle in the
 * shin frame, rest foot rotation. Arms / legs are re-labelled left / right from where they are.
 */
export function measure(v: View) {
  const { rig, legs, arms, spine } = v;
  if (legs.length < 2 || !arms.length || !spine) return;
  const h = rig.holder;
  const p0 = h.position.clone(), r0 = h.rotation.y;
  h.position.set(0, 0, 0);
  h.rotation.y = 0;
  rig.walk.setEffectiveWeight(0);
  rig.idle.setEffectiveWeight(1);
  rig.idle.time = 0;
  rig.mixer.update(0);
  h.updateMatrixWorld(true);
  const w = (o: THREE.Object3D) => o.getWorldPosition(V());
  const hips = legs.map((l) => w(l.upper)), knees = legs.map((l) => w(l.lower)), feet = legs.map((l) => w(l.foot));
  for (const [i, l] of legs.entries()) l.side = feet[i].z > 0 ? -1 : 1; // + = left (right is +z here)
  for (const a of arms) a.side = w(a.upper).z > 0 ? -1 : 1;
  const hipH = (hips[0].y + hips[1].y) / 2;
  const ankleH = (feet[0].y + feet[1].y) / 2;
  const thigh = (hips[0].distanceTo(knees[0]) + hips[1].distanceTo(knees[1])) / 2, shin = (knees[0].distanceTo(feet[0]) + knees[1].distanceTo(feet[1])) / 2;
  const legLen = thigh + shin;
  const pivot = w(spine.hips ?? spine.body);
  const sh = arms.map((a) => w(a.upper));
  const shMid = sh.reduce((s, q) => s.add(q), V()).multiplyScalar(1 / sh.length);
  const joints = [pivot, w(spine.abdomen), w(spine.torso), shMid];
  const hipMid = hips[0].clone().add(hips[1]).multiplyScalar(0.5);
  const limbSides = new Map<THREE.Object3D, number>();
  for (const limb of legs) for (const bone of [limb.upper, limb.lower, limb.foot]) limbSides.set(bone, limb.side);
  for (const limb of arms) for (const bone of [limb.upper, limb.lower, limb.hand, ...limb.fingers, ...limb.thumb]) limbSides.set(bone, limb.side);
  const shape = standingShape(rig,limbSides,()=>frontDepths(rig, hipMid.x, shMid.x, shMid.y, pivot, feet[legs[0].side > 0 ? 0 : 1], legs.flatMap((_, i) => [[hips[i], knees[i]], [knees[i], feet[i]]] as [THREE.Vector3, THREE.Vector3][])));
  const front=shape.front;
  v.dims = {
    hipH,
    pivotH: pivot.y,
    ankleH,
    legLen,
    thigh,
    shin,
    sh: { f: shMid.x - pivot.x, up: shMid.y - pivot.y },
    chain: joints.slice(1).map((q, i) => ({ f: q.x - joints[i].x, up: q.y - joints[i].y })),
    shHalf: sh.length > 1 ? Math.abs(sh[0].z - sh[1].z) / 2 : 0.19,
    armLen: armLen(arms[0]),
    pivotF: pivot.x - hipMid.x,
    pivotUp: pivot.y - hipH,
    lieHip: front.body,
    chestDepth: front.chest,
    trunk: { ...front.trunk, arm: armLengths(arms[0]) },
    foot: front.foot,
  };
  v.ankle = legs.map((l) => ankleLocal(l));
  v.footRest = legs.map((l) => l.foot.getWorldQuaternion(new THREE.Quaternion()));
  v.made = new Map(poseBones(rig.model).map((o) => [o, { p: o.position.clone(), q: o.quaternion.clone() }]));
  v.footLat = feet.map((f) => f.z);
  v.surf = shape.surf;
  v.stairShoes=stairShoeRefs(rig,v.legs);
  v.stairContact=measureStairRigContact(rig,v.legs,v.stairShoes,legLen);
  h.position.copy(p0);
  h.rotation.y = r0;
  h.updateMatrixWorld(true);
}
function partOf(bone: string): BodyPart {
  if (/^(Wrist|Thumb|Index|Middle|Ring|Pinky)/.test(bone)) return 'hand';
  if (/^(Shoulder|UpperArm|LowerArm)/.test(bone)) return 'arm';
  if (/^(Neck|Head)/.test(bone)) return 'head';
  if (/^(UpperLeg|LowerLeg)/.test(bone)) return 'leg';
  if (/^(Foot|Toe)/.test(bone)) return 'foot';
  if (bone.startsWith(PACK_BONE)) return 'pack';
  return 'torso';
}

/** Skinned vertices of a rig in world space (every `stride`-th), each with its body part. */
export function skinnedPoints(rig: Rig, stride: number, out: (p: THREE.Vector3, part: BodyPart, mesh: THREE.SkinnedMesh, i: number, bone: string) => void) {
  rig.holder.updateMatrixWorld(true);
  const p = V(), idx = new THREE.Vector4(), wt = new THREE.Vector4();
  rig.model.traverse((o) => {
    const m = o as THREE.SkinnedMesh;
    if (!m.isSkinnedMesh || !m.geometry.attributes.skinIndex || m.userData[BODY_DRAW]) return;
    const pos = m.geometry.attributes.position, si = m.geometry.attributes.skinIndex as THREE.BufferAttribute, sw = m.geometry.attributes.skinWeight as THREE.BufferAttribute;
    const indices=Array.from({length:Math.ceil(pos.count/stride)},(_,i)=>i*stride);let at=0;
    eachSkinnedWorld([{mesh:m,idx:indices}],p,p=>{
      const i=indices[at++];
      idx.fromBufferAttribute(si, i);
      wt.fromBufferAttribute(sw, i);
      let k = 0;
      for (let j = 1; j < 4; j++) if (wt.getComponent(j) > wt.getComponent(k)) k = j;
      const bone = m.skeleton.bones[idx.getComponent(k)]?.name ?? ''; out(p, partOf(bone), m, i, bone);
    });
  });
}

type StoredRefs={mesh:number;idx:readonly number[]}[];
type ShapeStamp={geometry:THREE.BufferGeometry;attributes:(THREE.BufferAttribute|THREE.InterleavedBufferAttribute)[];versions:number[]};
type StandingShape={stamps:ShapeStamp[];front:ReturnType<typeof frontDepths>;body:StoredRefs;leg:Map<number,StoredRefs>;foot:Map<number,StoredRefs>;hand:Map<number,StoredRefs>};
const standingShapes=new WeakMap<Template,StandingShape>();
/** The same immutable template in Idle0 has the same surface measurements for every actor. Cache numbers and vertex
 * indices only: mesh references are rebound to this actor, never retained
 * from the actor that first measured them.
 * Attribute replacement/version changes invalidate the cache (kit shape edits and geometry updates). */
function standingShape(rig:Rig,limbSides:ReadonlyMap<THREE.Object3D,number>,measureFront:()=>ReturnType<typeof frontDepths>){
 const meshes:THREE.SkinnedMesh[]=[];
 rig.model.traverse(o=>{if((o as THREE.SkinnedMesh).isSkinnedMesh&&!o.userData[BODY_DRAW])meshes.push(o as THREE.SkinnedMesh);});
 const attributes=(m:THREE.SkinnedMesh)=>[...Object.values(m.geometry.attributes),...Object.values(m.geometry.morphAttributes).flat()];
 const version=(a:THREE.BufferAttribute|THREE.InterleavedBufferAttribute)=>'version'in a?a.version:a.data.version;
 const old=standingShapes.get(rig.template);
 const matches=old&&old.stamps.length===meshes.length&&old.stamps.every((s,i)=>{
  const a=attributes(meshes[i]);
  return s.geometry===meshes[i].geometry&&s.attributes.length===a.length&&a.every((v,k)=>v===s.attributes[k]&&version(v)===s.versions[k]);
 });
 if(old&&matches){
  const bind=(refs:StoredRefs):VertexRefs=>refs.map(r=>({mesh:meshes[r.mesh],idx:r.idx}));
  return{
   front:{...old.front,foot:old.front.foot.map(p=>[...p] as [number,number])},
   surf:{body:bind(old.body),leg:new Map([...old.leg].map(([side,r])=>[side,bind(r)])),foot:new Map([...old.foot].map(([side,r])=>[side,bind(r)])),hand:new Map([...old.hand].map(([side,r])=>[side,bind(r)]))},
  };
 }
 const front=measureFront(),surf=surfaceRefs(rig,limbSides),save=(refs:VertexRefs):StoredRefs=>refs.map(r=>({mesh:meshes.indexOf(r.mesh),idx:r.idx}));
 standingShapes.set(rig.template,{
  stamps:meshes.map(m=>{const a=attributes(m);return{geometry:m.geometry,attributes:a,versions:a.map(version)};}),
  front:{...front,foot:front.foot.map(p=>[...p] as [number,number])},
  body:save(surf.body),leg:new Map([...surf.leg].map(([side,r])=>[side,save(r)])),foot:new Map([...surf.foot].map(([side,r])=>[side,save(r)])),hand:new Map([...surf.hand].map(([side,r])=>[side,save(r)])),
 });
 return{front,surf};
}

/** Foot and hand vertices of a rig, per side (+1 = the person's left: z < 0 with the holder at the origin facing +x). */
function surfaceRefs(rig: Rig, limbSides: ReadonlyMap<THREE.Object3D, number>) {
  const out: { leg: Map<number, GatheredRefs>; foot: Map<number, GatheredRefs>; hand: Map<number, GatheredRefs>; body: GatheredRefs } = { leg:new Map(), foot: new Map(), hand: new Map(), body: [] };
  const p = V(), idx = new THREE.Vector4(), wt = new THREE.Vector4();
  rig.holder.updateMatrixWorld(true);
  rig.model.traverse((o) => {
    const m = o as THREE.SkinnedMesh;
    if (!m.isSkinnedMesh || !m.geometry.attributes.skinIndex || m.userData[BODY_DRAW]) return;
    const pos = m.geometry.attributes.position, si = m.geometry.attributes.skinIndex as THREE.BufferAttribute, sw = m.geometry.attributes.skinWeight as THREE.BufferAttribute;
    const contacts:{i:number;part:'foot'|'hand'|'leg';side?:number}[]=[];
    for (let i = 0; i < pos.count; i++) {
      idx.fromBufferAttribute(si, i);
      wt.fromBufferAttribute(sw, i);
      let k = 0;
      for (let j = 1; j < 4; j++) if (wt.getComponent(j) > wt.getComponent(k)) k = j;
      const bone = m.skeleton.bones[idx.getComponent(k)], part = partOf(bone?.name ?? '');
      // a sample of the torso, hips and head: what a body lying on the ground rests on
      if ((part === 'torso' || part === 'head') && i % 3 === 0) { let r = out.body.find((q) => q.mesh === m); if (!r) out.body.push((r = { mesh: m, idx: [] })); r.idx.push(i); }
      if (part !== 'foot' && part !== 'hand' && part !== 'leg') continue;
      // A crossed idle stance can put one foot's vertices across the body midline.
      // Support follows the owning limb, including toes/fingers under its bones.
      let owner: THREE.Object3D | null = bone ?? null;
      while (owner && !limbSides.has(owner)) owner = owner.parent;
      contacts.push({i,part,side:owner ? limbSides.get(owner) : undefined});
    }
    let at=0;eachSkinnedWorld([{mesh:m,idx:contacts.map(c=>c.i)}],p,p=>{
      const {i,part,side:ownedSide}=contacts[at++];
      const side = ownedSide ?? (p.z < 0 ? 1 : -1), map = out[part];
      const refs = map.get(side) ?? [];
      let r = refs.find((q) => q.mesh === m);
      if (!r) refs.push((r = { mesh: m, idx: [] }));
      r.idx.push(i);
      map.set(side, refs);
    });
  });
  return out;
}

/** PERF-PASSES: the lift that rests a lying body's back and head just on the ground: the largest (ground + 0.012 − y)
 *  over its sampled torso / head vertices (~1,000 a body). Every 8th pose, and whenever the layout or the floor rule
 *  changes (moved 5 cm, turned 0.01 rad), every sample is skinned and the REST_KEEP lowest relative to the ground are kept; the poses between read only
 *  those (in 8 frames breathing moves a back by well under a millimetre, so the lowest sample stays among them). */
export const REST_KEEP = 48, REST_FULL_EVERY = 8;
export function restNeed(v: View, layout: string, bench: number, floor: number): number {
  const all = bench ? headAndTrunk(v).trunk : v.surf.body ?? []; // (#11264: on a bed the back lies, and the head after it, `headOnBed`)
  const h = v.rig.holder, key = `${layout}|${bench}|${Math.round(h.position.x * 20)}|${Math.round(h.position.z * 20)}|${Math.round(h.rotation.y * 100)}`, c = v.restCache, under = (x: number, z: number) => (bench ? floor : groundUnder(x, z, floor)) + 0.012;
  const r = restOn(c, key, REST_FULL_EVERY, all, under);
  v.restCache = r.cache;
  return r.need;
}
/** How far these vertices must rise to rest on `under`; with the REST_KEEP nearest to it, which are all it reads while `key` stays, `every` times. */
function restOn(c: RestCache | undefined, key: string, every: number, all: VertexRefs, under: (x: number, z: number, y: number) => number): { need: number; cache: RestCache } {
  let need = -Infinity;
  if (c && c.key === key && ++c.n < every) { eachSkinnedWorld(c.refs, _vp, (p) => { need = Math.max(need, under(p.x, p.z, p.y) - p.y); }); return { need, cache: c }; }
  const scored: { mesh: THREE.SkinnedMesh; i: number; n: number }[] = [];
  for (const r of all) { let k = 0; eachSkinnedWorld([r], _vp, (p) => { const n = under(p.x, p.z, p.y) - p.y; scored.push({ mesh: r.mesh, i: r.idx[k++], n }); if (n > need) need = n; }); }
  scored.sort((a, b) => b.n - a.n);
  const refs: GatheredRefs = [];
  for (const s of scored.slice(0, REST_KEEP)) { let r = refs.find((q) => q.mesh === s.mesh); if (!r) refs.push((r = { mesh: s.mesh, idx: [] })); r.idx.push(s.i); }
  return { need, cache: { key, n: 0, refs } };
}
/** #11264: what of a body's surface is its head (hair and hat too), and what its trunk. */
const parted = new WeakMap<VertexRefs, { head: VertexRefs; trunk: VertexRefs }>();
export function headAndTrunk(v: View): { head: VertexRefs; trunk: VertexRefs } {
  const all = v.surf.body ?? []; let out = parted.get(all); if (out) return out;
  const on = new Set<THREE.Object3D>(); v.spine?.head?.traverse((o) => on.add(o));
  const split = (head: boolean) => all.map((r) => { const { skinIndex, skinWeight } = r.mesh.geometry.attributes, bones = r.mesh.skeleton.bones;
    return { mesh: r.mesh, idx: r.idx.filter((i) => { let k = 0; for (let j = 1; j < 4; j++) if (skinWeight.getComponent(i, j) > skinWeight.getComponent(i, k)) k = j; return on.has(bones[skinIndex.getComponent(i, k)]) === head; }) }; }).filter((r) => r.idx.length);
  parted.set(all, out = { head: split(true), trunk: split(false) }); return out;
}
/** #11395: a place to lie in that is lower than this is a mat or a carpet, m: flat, and walked on like the ground (the engine's `place::FLAT`). */
export const LOW_PLACE = 0.22;
/** #11395: whoever lies on a mat lies on it with their legs too, as on the bare ground (`settle`): the clip holds them in the air, stiff from the head on. By share `k`;
 *  once they lie still, as far as it was then. */
export function limbsOnMat(v: View, spine: Spine, floor: number, k: number): void {
  if (k <= 1e-4 || v.legs.length < 2 || !spine.head) return;
  const b = { spine, legs: v.legs, holder: v.rig.holder }, key = v.restCache!.key, y = b.holder.position.y, rise = (by: number) => { if (Number.isFinite(by)) b.holder.position.y += by; };
  if (k >= 1 && (v.since ?? Infinity) > HEAD_SETTLED && v.onMat?.key === key) { tipped(b, v.onMat.tip); rise(v.onMat.up); b.holder.updateMatrixWorld(true); return; }
  const tip = settle(b, k, (part) => groundNeed(v, floor, part, false, true, true), rise); v.onMat = { key, tip, up: b.holder.position.y - y };
}
/** The drawn skin of a part of a body, each point in the world. */
export const skinOf = (refs: VertexRefs | undefined) => (each: (q: THREE.Vector3) => void) => eachSkinnedWorld(refs, _vp, each);
/** #11264: whoever lies with their back on a bed lies on it with their head too: it is behind the back's line, so it comes up at the neck as far as
 *  that takes (by share `k`), HEAD_UP at most. */
export const HEAD_UP = .95, /** lying still from then on, s */ HEAD_SETTLED = 3;
export function headOnBed(v: View, floor: number, k: number): void {
  const head = v.spine?.head, refs = headAndTrunk(v).head; if (!head || !refs.length) return;
  const pivot = head.getWorldPosition(V()), crown = pivot.clone().sub(v.spine!.body.getWorldPosition(V())).setY(0); if (crown.lengthSq() < 1e-4) return;
  crown.normalize(); const axis = V().crossVectors(crown, UP), rest = head.quaternion.clone(), at = V(), key = v.restCache!.key, settled = k >= 1 && (v.since ?? Infinity) > HEAD_SETTLED;
  // (settled, it goes on from where it was: one look at the head's points a picture in place of up to five)
  let tip = settled && v.headTip?.key === key ? v.headTip.tip : 0; if (tip > 0) turn(head, axis, tip);
  for (let n = 0; n < 5; n++) {
    let need = 0, lever = 0; eachSkinnedWorld(refs, _vp, (p) => { const under = floor + 0.012 - p.y; if (under > need) { need = under; lever = at.copy(p).sub(pivot).dot(crown); } });
    if (need < 0.002 || tip >= HEAD_UP) break;
    tip = Math.min(HEAD_UP, tip + need / Math.max(0.08, lever)); head.quaternion.copy(rest); turn(head, axis, tip);
  }
  v.headTip = settled ? { key, tip } : undefined;
  if (tip > 0 && k < 1) { head.quaternion.copy(rest); turn(head, axis, tip * k); }
}
/** #11075: the same for a part of one asleep on the ground. Settled, it only breathes. Its seat is what is near its hip joints, of its trunk and its thighs. */
const SEAT_ROUND = .22, _vq = V();
export function groundNeed(v: View, floor: number, part: AsleepPart, settled: boolean, lies = false, flat = false): number {
  const h = v.rig.holder.position, { leg, foot, hand, body } = v.surf, seat = part === 'seat', hip = v.legs[0].upper.getWorldPosition(V()).add(v.legs[1].upper.getWorldPosition(_vq)).multiplyScalar(.5), round = (SEAT_ROUND * (v.rig.template.bodyScale ?? 1)) ** 2;
  const all = typeof part === 'number' ? [...leg?.get(part) ?? [], ...foot.get(part) ?? []] : [...leg?.values() ?? [], ...(seat ? [flat ? headAndTrunk(v).trunk : body ?? []] : [...foot.values(), ...hand.values()])].flat();
  const r = restOn(settled ? v.asleepCache?.[part] : undefined, `${v.activity}|${Math.round(h.x * 20)}|${Math.round(h.z * 20)}|${Math.round(v.rig.holder.rotation.y * 100)}|${floor}`, 90 + Math.floor(v.vary * 60), all, (x, z, y) => ((x - hip.x) ** 2 + (y - hip.y) ** 2 + (z - hip.z) ** 2 < round || lies && seat) === seat ? (flat ? floor : groundUnder(x, z, floor)) + .008 : -Infinity);
  if (settled) (v.asleepCache ??= {})[part] = r.cache; else v.asleepCache = undefined;
  return r.need;
}
/** How far the drawn skin reaches the way `N` points (world m, its dot product). */
export function highestAlong(refs: VertexRefs | undefined, N: THREE.Vector3) {
  let high = -Infinity;
  eachSkinnedWorld(refs ?? [], _vp, (p) => { high = Math.max(high, p.dot(N)); });
  return high;
}
/** Lowest point (world y) of these vertices as rendered now (bone world matrices up to date): lowest-point.ts. */
export function lowestY(refs: VertexRefs | undefined) {
  let low = Infinity;
  for (const r of refs ?? []) low = Math.min(low, bonesOnly(r.mesh) ? lowestOf(r.mesh, r.idx) : lowestEach(r));
  return low;
}
/** How far the lowest of these vertices is over what a seated foot can rest on (`seatedSupportY`). */
export function overSupport(refs: VertexRefs | undefined, rootY: number, ground: ((x: number, z: number) => number | null) | null) {
  const bears = (x: number, z: number) => seatedSupportY(rootY, ground?.(x, z)); let low = Infinity;
  for (const r of refs ?? []) if (!bonesOnly(r.mesh)) eachSkinnedWorld([r], _vp, (p) => { low = Math.min(low, p.y - bears(p.x, p.z)); });
    else low = Math.min(low, ground ? lowestOver(r.mesh, r.idx, rootY, NEARBY, bears) : lowestOf(r.mesh, r.idx) - rootY);
  return low;
}
/** The same, each vertex worked out whole: for a mesh with morphs, and what the test holds the other against. */
export function lowestEach(r: VertexRefs[number]) {
  let low = Infinity;
  eachSkinnedWorld([r], _vp, (p) => { low = Math.min(low, p.y); });
  return low;
}
/** Bones alone move its vertices. */
const bonesOnly = (m: THREE.SkinnedMesh) => m.isSkinnedMesh && !(m.geometry.morphAttributes.position && m.morphTargetInfluences) && !!m.geometry.attributes.skinIndex;
export const _vp = new THREE.Vector3();
/** PERF-PASSES: each vertex's world position as rendered now, exactly `mesh.getVertexPosition(i, out).applyMatrix4(mesh.matrixWorld)`
 *  (three 0.186's SkinnedMesh.applyBoneTransform, the same operations in the same order), but each bone's skinning
 *  matrix (bone.matrixWorld × boneInverse) is formed once per call instead of once per vertex influence: a lying body
 *  rests on ~1,000 sampled torso / head vertices every pose (Eden 2026: most of humans.render while orbiting). */
const _skinM: THREE.Matrix4[] = [], _skinB = new THREE.Vector4(), _skinT = new THREE.Vector4(), _skinI = new THREE.Vector4(), _skinW = new THREE.Vector4();
let _skinMark = new Uint32Array(0), _skinGen = 0;
export function eachSkinnedWorld(refs: VertexRefs | undefined, out: THREE.Vector3, each: (p: THREE.Vector3) => void) {
  eachSkinned(refs,out,each,true);
}
function eachSkinned(refs: VertexRefs | undefined, out: THREE.Vector3, each: (p: THREE.Vector3) => void, world:boolean) {
  for (const r of refs ?? []) {
    const m = r.mesh as THREE.SkinnedMesh, g = m.geometry;
    if (!bonesOnly(m)) { for (const i of r.idx) {m.getVertexPosition(i,out);if(world)out.applyMatrix4(m.matrixWorld);each(out);} continue; }
    const bones = m.skeleton.bones, inverses = m.skeleton.boneInverses, pos = g.attributes.position, si = g.attributes.skinIndex, sw = g.attributes.skinWeight;
    if (_skinMark.length < bones.length) _skinMark = new Uint32Array(bones.length * 2);
    while (_skinM.length < bones.length) _skinM.push(new THREE.Matrix4());
    if (++_skinGen === 0xffffffff) { _skinMark.fill(0); _skinGen = 1; }
    for (const i of r.idx) {
      out.fromBufferAttribute(pos, i);
      _skinI.fromBufferAttribute(si as THREE.BufferAttribute, i); _skinW.fromBufferAttribute(sw as THREE.BufferAttribute, i);
      _skinB.set(out.x, out.y, out.z, 1).applyMatrix4(m.bindMatrix);
      out.set(0, 0, 0);
      for (let k = 0; k < 4; k++) {
        const w = _skinW.getComponent(k); if (w === 0) continue;
        const b = _skinI.getComponent(k), mat = _skinM[b];
        if (_skinMark[b] !== _skinGen) { mat.multiplyMatrices(bones[b].matrixWorld, inverses[b]); _skinMark[b] = _skinGen; }
        out.addScaledVector(_skinT.copy(_skinB).applyMatrix4(mat), w);
      }
      out.applyMatrix4(m.bindMatrixInverse);if(world)out.applyMatrix4(m.matrixWorld);each(out);
    }
  }
}

/** Three computes this on the first draw even for a body with frustum culling off (opaque depth sorting). The same
 * vertex order and Sphere.expandByPoint keep its result exact; only repeated bone-matrix multiplication is removed. */
export function computeBodySphere(this:THREE.SkinnedMesh){
 const sphere=this.boundingSphere??(this.boundingSphere=new THREE.Sphere());sphere.makeEmpty();
 const idx=Array.from({length:this.geometry.attributes.position.count},(_,i)=>i);
 eachSkinned([{mesh:this,idx}],new THREE.Vector3(),p=>sphere.expandByPoint(p),false);
}

/** Points [forward, right] of a cut → its convex outline. */
function outlineOf(points: readonly [number, number][]): [number, number][] {
  const p = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]), half = (list: readonly [number, number][]) => {
    const out: [number, number][] = [];
    for (const q of list) { while (out.length > 1 && (out.at(-1)![0] - out.at(-2)![0]) * (q[1] - out.at(-2)![1]) - (out.at(-1)![1] - out.at(-2)![1]) * (q[0] - out.at(-2)![0]) <= 0) out.pop(); out.push(q); }
    return out.slice(0, -1);
  };
  return p.length < 3 ? p : [...half(p), ...half([...p].reverse())];
}
/** #11292: the outlines of what is given of each mesh (vertex → where it is), every BAND from `low` up. */
const BAND = 0.05;
function cutsOf(meshes: ReadonlyMap<THREE.SkinnedMesh, ReadonlyMap<number, THREE.Vector3>>, low: number): Trunk['cuts'] {
  const cuts = new Map<number, [number, number][]>();
  for (const [mesh, at] of meshes) {
    const index = mesh.geometry.index, count = index?.count ?? mesh.geometry.attributes.position.count;
    for (let t = 0; t < count; t += 3) {
      const corners = [0, 1, 2].map((k) => at.get(index ? index.getX(t + k) : t + k)); if (corners.some((c) => !c)) continue;
      for (let k = 0; k < 3; k++) {
        const [a, b] = [corners[k]!, corners[(k + 1) % 3]!].sort((p, q) => p.y - q.y);
        for (let n = Math.ceil(Math.max(low, a.y) / BAND); n * BAND < b.y; n++) { const m = (n * BAND - a.y) / (b.y - a.y); let cut = cuts.get(n); if (!cut) cuts.set(n, cut = []); cut.push([a.x + (b.x - a.x) * m, a.z + (b.z - a.z) * m]); }
      }
    }
  }
  return [...cuts].sort((a, b) => a[0] - b[0]).map(([n, points]) => ({ up: n * BAND, outline: outlineOf(points) })).filter((c) => c.outline.length > 2);
}
/** #11292: Trunk.arm of an arm. */
function armLengths(a: Arm): Trunk['arm'] {
  const at = (o: THREE.Object3D) => o.getWorldPosition(V()), wrist = at(a.hand), middle = palm(a, V());
  return [at(a.upper).distanceTo(at(a.lower)), at(a.lower).distanceTo(wrist), wrist.distanceTo(middle), a.fingers.length < 16 ? 0.24 * armLen(a) : at(a.fingers[7]).distanceTo(middle)];
}
/**
 * Front depths of the body in the Idle pose (holder at the origin facing +x): `body` = how far the front of the
 * torso is ahead of the hip joints, or a leg's surface (above the shoes) from its bones, whichever is more (lying on
 * the stomach with the pelvis pitched 90° and the legs straight, the hip joints are this high above the floor);
 * `chest` = how far the front of the chest (torso vertices within 0.25 m below the shoulders) is ahead of the shoulder
 * joints (lying flat, the shoulder joints this high); `foot` = a sample of the foot's surface about its ankle.
 */
function frontDepths(rig: Rig, hipX: number, shX: number, shY: number, pivot: THREE.Vector3, ankle: THREE.Vector3, legBones: [THREE.Vector3, THREE.Vector3][]) {
  const seg = new THREE.Line3(), q = V();
  let body = 0, chest = 0;
  const foot: [number, number][] = [], worn = new Map<THREE.SkinnedMesh, Map<number, THREE.Vector3>>(), head = { low: Infinity, xs: [] as number[] };
  skinnedPoints(rig, 1, (p, part, mesh, i, bone) => {
    // (what is worn on the back goes with the trunk, also on a bone of its own (#11303), and so do the shoulder blades)
    if (part === 'torso' || /^(Shoulder|Pack)/.test(bone)) { let of = worn.get(mesh); if (!of) worn.set(mesh, of = new Map()); of.set(i, p.clone()); }
    if (part === 'head' && p.y > shY + 0.08) { head.low = Math.min(head.low, p.y); head.xs.push(p.x); }
    if (part === 'foot' && p.z * ankle.z > 0) foot.push([+(p.x - ankle.x).toFixed(4), +(p.y - ankle.y).toFixed(4)]);
    if (part === 'torso') body = Math.max(body, p.x - hipX);
    // a leg lies straight: its front is its radius about the bone (the Idle clip stands with a knee forward)
    if (part === 'leg' && p.y > 0.2) body = Math.max(body, Math.min(...legBones.map(([a, b]) => seg.set(a, b).closestPointToPoint(p, true, q).distanceTo(p))));
    if (part === 'torso' && p.y < shY + 0.02 && p.y > shY - 0.25) chest = Math.max(chest, p.x - shX);
  });
  const xs = head.xs.sort((a, b) => a - b), r = 0.11 * (shY / BODY_MODEL.shoulderHeight), trunk: Omit<Trunk, 'arm'> = { f: pivot.x, head: { f: xs.length ? xs[xs.length >> 1] : shX, up: (xs.length ? head.low : shY + 0.1) + r, r },
    cuts: cutsOf(worn, pivot.y) };
  return { body: body + 0.005, chest, trunk, foot: foot.filter((_, i) => i % 3 === 0) };
}
/** Ground under a point (the viewer's visual ground where known, else the given floor). */
export const groundUnder = (x: number, z: number, floor: number) => { const g = humanGroundSampler()?.(x, z); return g !== null && g !== undefined && Number.isFinite(g) && Math.abs(g - floor) < 0.8 ? g : floor; };
