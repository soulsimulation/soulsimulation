// #11059: in a key of a creator's movement a word (brow, mouth, heart, hip) in place of a hand's three numbers: the hand goes
// to that place of the body it is drawn on, whatever its size, and along with its lean and its bowed head. By the way of a bite.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {activityFrame, onRecordedHand, type ActivityFrame} from './activity-poses.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {HumanViews, OWN_PALM, setHumanGround, type SampledHuman} from './humans.ts';
import {OWN_LIMITS, drawnFrom, learnOwn, ownActivity, type OwnPlace} from './own-drawings.ts';
import {templateFromGltf} from './people.ts';
import {blendFrames} from './posture-transition.ts';

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({name:'own-places-material', loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const read = async (file:string) => {const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
  const wire=CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE];
  const mesh=await read(wire.mesh), clips=await read(wire.clips);
  mesh.animations=clips.animations;
  return templateFromGltf(name,mesh);
}

const DOWN = [60, 20, -600], phases = { start_up_us: 1_000_000, recovery_us: 1_000_000 }, KIND = 'test:yard@1220cc';
type Hand = number[] | OwnPlace | null;
const there = (hands: [Hand, Hand], more = {}) => { const home = hands.map((h) => h && DOWN); return { phases, draw: { keys: [{ at_permille: 0, hands: home }, { at_permille: 400, hands, ...more }, { at_permille: 600, hands, ...more }, { at_permille: 1000, hands: home }] } }; };
learnOwn(KIND, Object.fromEntries(OWN_LIMITS.places.flatMap((p) => [
  [p, there([p, p])], [`${p}_bowed`, there([p, p], { look_mrad: 450 })], [`${p}_leant`, there([p, p], { side_mrad: 280, lean_mrad: 200 })],
]).concat([['one', there([null, 'brow'])], ['left', there(['brow', null])], ['from_hip', there(['hip', 'heart'])]])));
const id = (name: string) => { const a = ownActivity(`${KIND}/${name}`); assert(a, name); return a; };
const frame = (name: string, since: number) => activityFrame(id(name), 'idle', 3, 'ada', { since })!;

/** Skin of the body whose strongest bone is one of `bones`, world metres. */
function skin(root: THREE.Object3D, bones: RegExp): THREE.Vector3[] {
  const out: THREE.Vector3[] = [];
  root.traverse((object) => {
    const mesh = object as THREE.SkinnedMesh;
    if (!mesh.isSkinnedMesh || mesh.userData.bodyDraw) return;
    const g = mesh.geometry, at = g.getAttribute('skinIndex'), w = g.getAttribute('skinWeight');
    if (!at || !w) return;
    for (let i = 0; i < g.getAttribute('position').count; i++) {
      let k = 0; for (let j = 1; j < 4; j++) if (w.getComponent(i, j) > w.getComponent(i, k)) k = j;
      if (bones.test(mesh.skeleton.bones[at.getComponent(i, k)]?.name ?? '')) out.push(mesh.getVertexPosition(i, new THREE.Vector3()).applyMatrix4(mesh.matrixWorld));
    }
  });
  assert(out.length > 20, `skin of ${bones}`);
  return out;
}
const nearest = (from: THREE.Vector3[], to: THREE.Vector3[]) => Math.min(...from.map((a) => Math.min(...to.map((b) => a.distanceTo(b)))));
setHumanGround(() => 0);
const flat = (p: OwnPlace, more = {}) => { const m = there([p, p], more); for (const k of m.draw.keys as { curl_permille?: number[] }[]) k.curl_permille = [0, 0]; return m; };
learnOwn('test:flat@1220dd', Object.fromEntries((['brow', 'mouth', 'heart', 'hip'] as const).flatMap((p) => [[p, flat(p)], [p + '_bowed', flat(p, { look_mrad: 450 })], [p + '_leant', flat(p, { side_mrad: 280, lean_mrad: 200 })]])));
const mm = (v: THREE.Vector3) => [v.x, v.y, v.z].map((n) => Math.round(n * 1000)).join(' ');
const all = [] as { name: string; draw: (m: string | null) => THREE.Object3D; brow: number; spot: THREE.Vector3 }[];
for (const name of Object.keys(CHARACTER_WIRE)) {
  const views = new HumanViews(); views.setTemplates([await template(name)]);
  let t = 20;
  const draw = (move: string | null) => { t += 5; views.setFrame([{ id: 'm' + name, p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, baseActivity: 'idle', activity: move ? ownActivity('test:flat@1220dd/' + move)! : 'idle', activityAge: 1, prevActivity: 'idle' } as SampledHuman], 25); views.render(1); return views.bodyObject('m' + name)!; };
  const b = draw(null), h = b.getObjectByName('Head')!.getWorldPosition(new THREE.Vector3()), s = skin(b, /^Head$/);
  let brow = 0, best = Infinity; s.forEach((p, i) => { const q = p.clone().sub(h), d = Math.abs(q.y - .095) + Math.abs(q.z - .065) - q.x * .5; if (d < best) { best = d; brow = i; } });
  all.push({ name, draw, brow, spot: s[brow].clone().sub(h) }); console.log(name, 'brow point', mm(s[brow].clone().sub(h)));
}
// does the place go along as the head does?
const F = new THREE.Vector3(1, 0, 0), R = new THREE.Vector3(0, 0, 1);
for (const { name, draw, brow, spot } of all) for (const [how, lean, look, side] of [['_bowed', 0, .45, 0], ['_leant', .2, 0, .28]] as const) {
  const b = draw('brow' + how), h = b.getObjectByName('Head')!.getWorldPosition(new THREE.Vector3()), is = skin(b, /^Head$/)[brow].clone().sub(h);
  console.log(name, how, 'brow is at', mm(is), 'reckoned', mm(spot.clone().applyAxisAngle(R, -lean - look).applyAxisAngle(F, side)));
}
const P = OWN_PALM.brow as { fwd: number; up: number; side: number };
const cost = (say = false) => { let sum = 0; for (const { name, draw, brow } of all) for (const how of ['', '_bowed', '_leant']) {
  const b = draw('brow' + how), spot = skin(b, /^Head$/)[brow], tip = skin(b, /^(Index|Middle)4R$/), c = tip.reduce((a, p) => a.add(p), new THREE.Vector3()).divideScalar(tip.length);
  const want = spot.clone().add(new THREE.Vector3(.004, 0, .014)), d = c.distanceTo(want); sum += d * d;
  if (say) { const g = nearest(tip, skin(b, /^Head$/)), w = b.getObjectByName('WristR')!.getWorldPosition(new THREE.Vector3()), e = b.getObjectByName('LowerArmR')!.getWorldPosition(new THREE.Vector3()); console.log(name, 'brow' + how, 'tips off', Math.round(d * 1000), 'mm:', mm(c.clone().sub(spot)), 'nearest skin', Math.round(g * 1000), 'wrist-tip', mm(c.clone().sub(w)), 'elbow-wrist', mm(w.clone().sub(e))); }
} return sum; };
let now = cost(true), step = .04; console.log('start', P.fwd, P.up, P.side, now.toFixed(5));
while (step > .004) { let better = false; for (const k of ['fwd', 'up', 'side'] as const) for (const d of [step, -step]) { P[k] += d; const c = cost(); if (c < now - 1e-7) { now = c; better = true; } else P[k] -= d; } if (!better) step /= 2; }
console.log('found', P.fwd.toFixed(3), P.up.toFixed(3), P.side.toFixed(3), now.toFixed(5)); cost(true);
for (const { name, draw } of all) for (const place of ['mouth', 'heart', 'hip']) for (const how of ['', '_bowed', '_leant']) {
  const b = draw(place + how), face = place === 'mouth', on = skin(b, face ? /^Head$/ : place === 'heart' ? /^(Torso|Abdomen|Neck)$/ : /^(Hips|Body|Abdomen|UpperLeg[LR])$/), o = b.getObjectByName(face ? 'Head' : place === 'heart' ? 'Torso' : 'Hips')!.getWorldPosition(new THREE.Vector3());
  const at = (n: string) => mm(b.getObjectByName(n)!.getWorldPosition(new THREE.Vector3()).sub(o));
  console.log(name, place + how, 'flat: tips to skin', Math.round(nearest(skin(b, /^(Index|Middle)[34]R$/), on) * 1000), 'palm to skin', Math.round(nearest(skin(b, /^(Wrist|(Index|Middle|Ring|Pinky)[12])R$/), on) * 1000), 'wrist', at('WristR'), 'knuckle', at('Middle2R'), 'tip', at('Middle4R'));
}
