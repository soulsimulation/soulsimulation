// #11060: in a key of a creator's movement the word "point": the hand goes to the point of the thing that the step names, is
// there as the world has its contact, rests until its last such key, and goes on. By the way of a press, as any touch.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {pressAlong, pressWeight, type FormPress} from './activity-poses.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {HumanViews, setHumanGround, type SampledHuman} from './humans.ts';
import {drawnFrom, learnOwn, ownActivity} from '../things/own-drawings.ts';
import {templateFromGltf} from './people.ts';

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({name:'own-touch-material', loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const read = async (file:string) => {const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
  const wire=CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh=await read(wire.mesh);
  mesh.animations=(await read(wire.clips)).animations;
  return templateFromGltf(name,mesh);
}

const DOWN = [60, 20, -600], WIDE = [100, 450, 100], phases = { start_up_us: 800_000, slide_us: 500_000, recovery_us: 700_000 };
type Hand = number[] | string | null;
const at = [0, 200, 400, 650, 1000], RIGHT: Hand[] = [DOWN, WIDE, 'point', 'point', DOWN];
const ring = (hands: [Hand, Hand][], times = at) => ({ phases, draw: { keys: hands.map((h, i) => ({ at_permille: times[i], hands: h })) } });
const right = RIGHT.map((h): [Hand, Hand] => [null, h]);

test('a key at the point keeps the place of the key before it, and the drawing says when the hand is there', () => {
  const d = drawnFrom(ring(right))!;
  assert.deepEqual(d.keys!.map((k) => k.hands![1]), [DOWN, WIDE, WIDE, WIDE, DOWN]);
  assert.deepEqual(d.touch, { hand: 1, at: [200, 400, 650, 1000] });
  assert.deepEqual(drawnFrom(ring(RIGHT.map((h): [Hand, Hand] => [h, null])))!.touch, d.touch, 'written for the left hand alone, it is drawn as the right one');
  assert.deepEqual(drawnFrom(ring(RIGHT.map((h): [Hand, Hand] => [h, DOWN])))!.touch, { ...d.touch, hand: 0 }, 'beside a hand that moves too, it is the one written');
  assert.equal(drawnFrom(ring([[null, DOWN], [null, WIDE]], [0, 1000]))!.touch, undefined);
});

test('one the world refuses is not drawn: at the point from the start, to the end, twice, or with both hands', () => {
  for (const [why, m] of Object.entries({
    start: ring(right.slice(2), at.slice(2)), end: ring(right.slice(0, 4), at),
    twice: ring([right[0], right[2], right[1], right[2], right[4]]), both: ring(RIGHT.map((h): [Hand, Hand] => [h, h])),
  })) assert.equal(drawnFrom(m), null, why);
});

test('the press of such a movement rests on its point, and is none where the point is not known', () => {
  const p: FormPress = { hand: 'right', start: 0, contact: 800_000, second: 1_300_000, end: 2_000_000, rests: true, at: [1, 1, 1] };
  assert.deepEqual([.8, 1, 1.3].map((s) => [pressWeight(p, s), pressAlong(p, s)]), [[1, 0], [1, 0], [1, 0]]);
  assert.equal(pressWeight({ ...p, at: undefined }, 1), 0);
});

test('on each visitor the hand is on the point while the drawing says so, and gets there and back without a jump', async (t) => {
  learnOwn('test:bell@1220cc', { ring_wide: ring(right) });
  const activity = ownActivity('test:bell@1220cc/ring_wide')!, T = 20_000_000, point: [number, number, number] = [.42, 1.2, .12];
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) await t.test(name, async () => {
      const views = new HumanViews(); views.setTemplates([await template(name)]);
      const who = 'touch-' + name;
      const palm = (s: number, side: 'left' | 'right', known = true) => {
        const press: FormPress = { hand: side, start: T + 400_000, contact: T + 800_000, second: T + 1_300_000, end: T + 2_000_000, rests: true, ...(known ? { at: point, declared: true } : {}) };
        views.setFrame([{ id: who, p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, baseActivity: 'idle', activity, activityAge: s, gestureHand: side, formPress: [press] } as SampledHuman], T / 1e6 + s); views.render(1);
        const bones = Object.values(views.bones())[0] as unknown as { arms: { side: string; palm: number[] }[] };
        return bones.arms.find((a) => a.side === side)!.palm;
      };
      const far = (a: number[], b: readonly number[]) => Math.hypot(...a.map((n, i) => n - b[i]));
      try {
        for (const side of ['left', 'right'] as const) {
          for (const s of [.8, 1, 1.3]) assert(far(palm(s, side), point) < .03, `${name}, ${side} at ${s} s: ${Math.round(far(palm(s, side), point) * 1000)} mm off`);
          assert(far(palm(.4, side), point) > .2 && far(palm(1.95, side), point) > .2, `${name}, ${side}: it comes from elsewhere and leaves`);
          for (const known of [true, false]) {
            let was = palm(0, side, known);
            for (let s = 1 / 60; s < 2; s += 1 / 60) { const now = palm(s, side, known); assert(far(now, was) < .12, `${name}, ${side} at ${s.toFixed(2)} s, point ${known}: ${far(now, was).toFixed(3)} m in one frame`); was = now; }
          }
        }
        assert(far(palm(1, 'right', false), palm(.45, 'right', false)) < .02, `${name}: with no point known the hand stays where the key before has it`);
      } finally { views.clear(); }
    });
  } finally { setHumanGround(null); }
});
