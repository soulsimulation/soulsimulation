// #11052: who kneels stays down. A clip that goes into a pose and out of it again, drawn as a loop, goes in once and keeps
// the pose; a movement that is meant to repeat goes on repeating. On the visitors' own meshes and clips.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {templateFromGltf} from './people.ts';
import {CHARACTER_WIRE} from './character-wire.ts';
import {WORLD_BEAT, clipTime, libraryPick} from './clip-library.ts';
import {HumanViews, setHumanGround, type SampledHuman} from './humans.ts';
import {learnOwn, ownActivity} from './own-drawings.ts';
import {BEAT_US} from '../../../../apps/web/src/v2-engine/takes.ts';
import {gestureFrom, gestureNow} from '../../../../apps/web/src/v2-engine/take-gestures.ts';

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({name:'stays-test-material', loadMaterial:async()=>new THREE.MeshStandardMaterial()}));
  const read = async (file:string) => {const b=await readFile(rigDir+'/'+file);return loader.parseAsync(b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),'');};
  const wire=CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE];
  const mesh=await read(wire.mesh), clips=await read(wire.clips);
  mesh.animations=clips.animations;
  return templateFromGltf(name,mesh);
}

const KIND = 'test:carpet@1220aa', phases = { start_up_us: 500_000, contact_us: 39_000_000, recover_us: 500_000 };
learnOwn(KIND, {
  kneel: { phases, draw: { clip: 'Fixing_Kneeling', mode: 'loop', body: 'stand' } },
  sway: { phases, draw: { clip: 'Dance_Loop', mode: 'loop', body: 'stand' } },
  knead: { phases: { start_up_us: 400_000, contact_us: 1_200_000, recover_us: 400_000 }, draw: { loop: true, keys: [
    { at_permille: 0, hands: [[-120, -200, 330], [120, -200, 330]], lean_mrad: 200 },
    { at_permille: 500, hands: [[-120, -300, 480], [120, -300, 480]], lean_mrad: 320 },
    { at_permille: 1000, hands: [[-120, -200, 330], [120, -200, 330]], lean_mrad: 200 }] } },
});
const act = (name: string) => { const id = ownActivity(`${KIND}/${name}`); assert(id, `${name} is drawn`); return id; };

test('a kneeling clip is kept at its pose as a loop, and played through as once', () => {
  const kneel = libraryPick({ activity: act('kneel'), base: 'idle', seated: false, ground: false, speaking: false, speed: 0 })!;
  const at = (since: number | undefined, id = 'ada', now = 100 + (since ?? 0)) => clipTime(kneel, 5.2, now, id, since);
  assert.equal(at(0), 0, 'it begins standing');
  let before = 0;
  for (let t = 0; t <= 60; t += .05) { const now = at(t); assert(now >= before && now < 1.1, `at ${t.toFixed(2)} s the clip is at ${now}`); before = now; }
  assert.equal(at(undefined), at(60), 'begun before the page looked: in the pose');
  assert.equal(at(.4, 'ada'), at(.4, 'bo', 7), 'no point of its own for each body, and not by the clock');
  assert(clipTime({ ...kneel, mode: 'once' }, 5.2, 0, 'ada', 5) > 4.9, 'once: down and up, as before');
  const dance = libraryPick({ activity: act('sway'), base: 'idle', seated: false, ground: false, speaking: false, speed: 0 })!;
  for (const since of [3, 33]) assert(Math.abs(clipTime(dance, 2, since + .5, WORLD_BEAT, since + .5) - clipTime(dance, 2, since, WORLD_BEAT, since)) > .4, 'a clip that is meant to repeat goes on');
});

test('made again and again on the beat, it is one kneeling: the page never leaves the pose between two records', () => {
  const id = act('kneel'), made = [0, 1, 2].map((n) => gestureFrom({ name: KIND + '/kneel', start: n * (3_000_000 + BEAT_US), ends: [500_000, 2_500_000, 3_000_000].map((e) => e + n * (3_000_000 + BEAT_US)) })!);
  const last = made[2].end;
  for (let t = 0; t < last; t += 50_000) assert.equal(gestureNow(made, t)?.activity, id, t / 1e6 + ' s'); // so its age runs on
  assert.equal(gestureNow(made, last), null, 'and then it ends');
});

test('for 40 seconds the hips stay low, then the body gets up once; kneading goes on to its end', async t => {
  setHumanGround(() => 0);
  try {
    for (const name of ['casual', 'woman']) await t.test(name, async () => {
      const views = new HumanViews(); views.setTemplates([await template(name)]);
      const id = 'stays-' + name;
      const draw = (at: number, extra: Partial<SampledHuman>) => {
        views.setFrame([{ id, p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, baseActivity: 'idle', activity: 'idle', ...extra }], at); views.render(1);
        const y = (bone: string) => views.bodyObject(id)!.getObjectByName(bone)!.getWorldPosition(new THREE.Vector3());
        return { hips: Math.max(y('UpperLegL').y, y('UpperLegR').y), hands: [y('WristL'), y('WristR')], feet: Math.min(y('FootL').y, y('FootR').y) };
      };
      try {
        const kneel = act('kneel'), stand = draw(10, { restAge: 10 }).hips;
        const down = (since: number) => draw(20 + since, { activity: kneel, activityAge: since, prevActivity: 'idle' });
        const floor = down(.0).feet;
        for (let s = 2; s <= 40; s += .25) { const b = down(s); assert(b.hips < stand * .65, `${s} s: hips at ${b.hips.toFixed(2)} of ${stand.toFixed(2)} m`); assert(b.feet > floor - .1, `${s} s: foot at ${b.feet.toFixed(2)} m`); }
        const late = draw(33, { activity: kneel }).hips;
        assert(late < stand * .65, 'somebody who looks later sees it on its knee');
        // after the act: up once, without a way down again
        let last = down(40).hips;
        for (let s = 0; s <= 1.2; s += 1 / 30) {
          const now = draw(60 + s, { activityAge: s, restAge: s, prevActivity: kneel, prevActivityDuration: 40 }).hips;
          assert(now > last - .01, `${s.toFixed(2)} s after it: ${now.toFixed(3)} after ${last.toFixed(3)}`); last = now;
        }
        assert(last > stand * .97, `it stands again: ${last.toFixed(2)} of ${stand.toFixed(2)} m`);
        // kneading for as long: the hands are never still for a second
        const knead = act('knead'), round = (since: number) => draw(100 + since, { activity: knead, activityAge: since, prevActivity: 'idle' }).hands[1];
        for (let s = 1; s <= 39; s += 1) { const a = round(s).clone(), b = round(s + .5), c = round(s + 1); assert(Math.max(a.distanceTo(b), b.distanceTo(c)) > .03, `the hand is still at ${s} s`); }
      } finally { views.clear(); }
    });
  } finally { setHumanGround(null); }
});
