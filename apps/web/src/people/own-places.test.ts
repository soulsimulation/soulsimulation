// #11059: in a key of a creator's movement a word (brow, mouth, heart, hip) in place of a hand's three numbers: the hand goes
// to that place of the body it is drawn on, whatever its size, along with its lean and its bowed head, and lies flat on it: palm to the skin, fingers along it.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {activityFrame, onRecordedHand, type ActivityFrame} from './activity-poses.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {HumanViews, setHumanGround, type SampledHuman} from './humans.ts';
import {elbowTurn} from './own-hand.ts';
import {OWN_LIMITS, drawnFrom, learnOwn, ownActivity, type OwnPlace} from '../things/own-drawings.ts';
import {templateFromGltf} from './people.ts';
import {blendFrames} from './posture-transition.ts';

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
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
]).concat([['one', there([null, 'brow'])], ['fist', there([null, 'heart'], { curl_permille: [0, 1000] })], ['left', there(['brow', null])], ['from_hip', there(['hip', 'heart'])]])));
const id = (name: string) => { const a = ownActivity(`${KIND}/${name}`); assert(a, name); return a; };
const frame = (name: string, since: number) => activityFrame(id(name), 'idle', 3, 'ada', { since })!;

test('a word is a hand\'s goal: a share of the place, and the numbers of the other key for the rest', () => {
  assert.equal(drawnFrom(there([null, 'knee' as OwnPlace])), null, 'no such place');
  assert.deepEqual([frame('one', 1).curl, activityFrame(id('fist'), 'idle', 3, 'ada', { since: 1 })!.curl], [[0, 0], [0, 1]], 'an open hand, unless its creator closes it');
  assert.deepEqual([frame('one', 1).places, frame('one', 0).places?.[1]], [[null, { brow: 1 }], { brow: 0 }]);
  const way = frame('one', .4); // half way up, by time
  assert.deepEqual([way.places, way.hands], [[null, { brow: .5 }], [null, [.06, .02, -.6]]]);
  // written for the left hand alone it is drawn as the right one, and on the hand the world names
  assert.deepEqual(frame('left', 1).places, [null, { brow: 1 }]);
  assert.deepEqual(onRecordedHand(frame('left', 1), 'left')!.places, [{ brow: 1 }, null]);
});

test('a crossfade between two such movements has each in its share', () => {
  const a = frame('one', 1), b = frame('from_hip', 1), half = blendFrames(a, b, .5)!;
  assert.deepEqual([half.places, half.handW], [[{ hip: 1 }, { brow: .5, heart: .5 }], [.5, 1]]);
  const plain = { ...a, places: undefined, hands: [null, [.3, 0, 0]] } as ActivityFrame, part = blendFrames(plain, a, .25)!;
  assert.deepEqual([part.places, part.hands![1]!.map((n) => +n.toFixed(9))], [[null, { brow: .25 }], [.3, 0, 0]], 'the numbers are the plain one\'s alone');
  assert.equal(blendFrames(plain, plain, .5)!.places, undefined);
});

/** Skin of the body whose strongest bone is one of `bones`, world metres: its points, and its faces with the reach of each from its middle. */
function skin(root: THREE.Object3D, bones: RegExp) {
  const points: THREE.Vector3[] = [], faces: { face: THREE.Triangle; mid: THREE.Vector3; reach: number }[] = [];
  root.traverse((object) => {
    const mesh = object as THREE.SkinnedMesh;
    if (!mesh.isSkinnedMesh || mesh.userData.bodyDraw) return;
    const g = mesh.geometry, at = g.getAttribute('skinIndex'), w = g.getAttribute('skinWeight');
    if (!at || !w) return;
    const of = Array.from({ length: g.getAttribute('position').count }, (_, i) => {
      let k = 0; for (let j = 1; j < 4; j++) if (w.getComponent(i, j) > w.getComponent(i, k)) k = j;
      return bones.test(mesh.skeleton.bones[at.getComponent(i, k)]?.name ?? '') ? mesh.getVertexPosition(i, new THREE.Vector3()).applyMatrix4(mesh.matrixWorld) : null;
    });
    for (const p of of) if (p) points.push(p);
    const index = g.index ? Array.from(g.index.array) : [...of.keys()];
    for (let t = 0; t < index.length; t += 3) {
      const [a, b, c] = [of[index[t]], of[index[t + 1]], of[index[t + 2]]]; if (!a || !b || !c) continue;
      const face = new THREE.Triangle(a, b, c), mid = face.getMidpoint(new THREE.Vector3());
      faces.push({ face, mid, reach: Math.max(mid.distanceTo(a), mid.distanceTo(b), mid.distanceTo(c)) });
    }
  });
  assert(points.length > 5 && faces.length > 5, `skin of ${bones}`);
  return { points, faces };
}
/** How far `p` is from the skin, and which way the skin looks there. */
function onSkin(p: THREE.Vector3, { faces }: ReturnType<typeof skin>) {
  const out = new THREE.Vector3(), c = new THREE.Vector3(); let gap = Infinity;
  for (const { face, mid, reach } of faces) if (mid.distanceTo(p) < gap + reach && face.closestPointToPoint(p, c).distanceTo(p) < gap) { gap = c.distanceTo(p); face.getNormal(out); }
  return { out, gap };
}

test('on each visitor the hand lies flat on the place, also bowed and leant, and never goes through the head', async t => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) await t.test(name, async () => {
      const views = new HumanViews(); views.setTemplates([await template(name)]);
      const who = 'places-' + name;
      const draw = (move: string, since: number) => {
        views.setFrame([{ id: who, p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, baseActivity: 'idle', activity: id(move), activityAge: since, prevActivity: 'idle' } as SampledHuman], 20 + since); views.render(1);
        return views.bodyObject(who)!;
      };
      try {
        for (const place of OWN_LIMITS.places) for (const how of ['', '_bowed', '_leant']) {
          const body = draw(place + how, 1), on = skin(body, place === 'brow' || place === 'mouth' ? /^(Head|Neck)$/ : place === 'heart' ? /^(Torso|Abdomen|Neck|Shoulder[LR])$/ : /^(Hips|Body|Abdomen|Torso|UpperLeg[LR])$/);
          for (const side of ['L', 'R']) {
            const label = `${name}: ${place}${how}, ${side}`, bone = (n: string) => body.getObjectByName(n + side)!.getWorldPosition(new THREE.Vector3());
            // one rule for every place: each finger's end is at the skin, and the palm is turned to it
            for (const finger of ['Index', 'Middle', 'Ring', 'Pinky']) {
              const gap = Math.min(...skin(body, new RegExp(`^${finger}4${side}$`)).points.map((p) => onSkin(p, on).gap));
              assert(gap < .03, `${label}: the ${finger} finger ends ${Math.round(gap * 1000)} mm from the skin`);
            }
            const wrist = bone('Wrist'), palm = wrist.clone().lerp(bone('Middle2'), .5), out = bone('Middle2').sub(wrist).cross(bone('Index2').sub(bone('Pinky2'))).multiplyScalar(side === 'L' ? 1 : -1).normalize();
            // over the mouth and on the heart the whole hand lies on it, not only the fingers (from the bones in its middle, 2 cm deep in it)
            if (place === 'mouth' || place === 'heart') assert(onSkin(palm, on).gap < .04, `${label}: the palm is ${Math.round(onSkin(palm, on).gap * 1000)} mm off`);
            const into = ['Wrist', 'Index2', 'Middle2', 'Pinky2'].reduce((sum, n) => sum.sub(onSkin(bone(n), on).out), new THREE.Vector3()).normalize(), turned = Math.acos(Math.min(1, into.dot(out))) * 180 / Math.PI;
            assert(turned < 65, `${label}: the palm is turned ${Math.round(turned)} degrees away from the skin`);
            if (how) continue;
            // and it is that place a watcher sees: on the chest and not the stomach, at the waist and not towards the middle, over the mouth and not the chin
            const hand = skin(body, new RegExp(`^(Wrist|(Index|Middle|Ring|Pinky)[12])${side}$`)).points;
            const mean = hand.reduce((a, b) => a.add(b), new THREE.Vector3()).divideScalar(hand.length), below = body.getObjectByName('UpperArm' + side)!.getWorldPosition(new THREE.Vector3()).y - mean.y;
            const hips = body.getObjectByName('Hips')!.getWorldPosition(new THREE.Vector3()), over = mean.y - hips.y, middle = Math.min(...hand.map((p) => side === 'L' ? hips.z - p.z : p.z - hips.z));
            if (place === 'heart') assert(below > .02 && below < .13, `${name}: ${side} hand ${below.toFixed(3)} m under the shoulder`);
            if (place === 'mouth') { const up = palm.y - body.getObjectByName('Head')!.getWorldPosition(new THREE.Vector3()).y; assert(up > -.02 && up < .04, `${name}: ${side} palm ${up.toFixed(3)} m over the head's bone`); }
            if (place === 'hip') assert(over > .1 && middle > .06, `${name}: ${side} hand ${over.toFixed(3)} m over the hips, ${middle.toFixed(3)} m from the middle`);
          }
        }
        // the way there and back is one smooth one: the elbow never flips over at the shoulder, which the straight way to the brow goes through
        for (const place of OWN_LIMITS.places) for (const side of ['L', 'R']) {
          let turn = 0;
          const at = Array.from({ length: 108 }, (_, n) => {
            const body = draw(place, .1 + n / 60); turn = Math.max(turn, Math.abs(elbowTurn(body.getObjectByName('LowerArm' + side)!, body.getObjectByName('Wrist' + side)!)) * 180 / Math.PI);
            return body.getObjectByName('Middle4' + side)!.getWorldPosition(new THREE.Vector3());
          });
          // turned farther against the upper arm, the skin of the elbow folds in and one looks into the arm
          assert(turn < 95, `${name}: ${place}, ${side}: the forearm is turned ${Math.round(turn)} degrees against the upper arm`);
          const jerk = Math.max(...at.slice(2).map((p, n) => p.clone().sub(at[n + 1]).distanceTo(at[n + 1].clone().sub(at[n]))));
          assert(jerk < .012, `${name}: ${place}, ${side}: ${Math.round(jerk * 1000)} mm of change from one frame to the next`);
        }
        for (let s = 0; s <= 2; s += .05) {
          const body = draw('brow', s), head = body.getObjectByName('Head')!.getWorldPosition(new THREE.Vector3()).add(new THREE.Vector3(0, .1, 0));
          for (const side of ['L', 'R']) assert(body.getObjectByName('Wrist' + side)!.getWorldPosition(new THREE.Vector3()).distanceTo(head) > .12, `${name}: ${side} at ${s.toFixed(2)} s`);
        }
      } finally { views.clear(); }
    });
  } finally { setHumanGround(null); }
});

test('a bite comes to the mouth where it did before', async () => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const views = new HumanViews(); views.setTemplates([await template(name)]);
      try {
        const f = activityFrame('eat', 'sit', 40, 'eater', { since: 1 })!, k = f.mouth!;
        assert(k > .99, 'at the mouth');
        views.setFrame([{ id: 'eater', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, baseActivity: 'sit', activity: 'eat', activityAge: 1, seatHeight: .45 } as SampledHuman], 40); views.render(1);
        const bones = Object.values(views.bones())[0] as unknown as { head: number[]; arms: { side: string; palm: number[] }[] }, palm = bones.arms.find((a) => a.side === 'right')!.palm;
        // #2197: 0.11 m ahead of the head's bone, 0.06 under it and 0.02 to the hand's side (at yaw 0 ahead is +x, the right +z)
        const want = [bones.head[0] + .11, bones.head[1] - .06, bones.head[2] + .02], off = Math.hypot(...palm.map((n, i) => n - want[i]));
        assert(off < .005, `${name}: ${(off * 1000).toFixed(1)} mm off`);
      } finally { views.clear(); }
    }
  } finally { setHumanGround(null); }
});
