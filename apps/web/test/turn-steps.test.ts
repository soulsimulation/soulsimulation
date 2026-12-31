// #12132: a body that turns on its spot steps round: the foot it stands on stays where it was set down, the other lifts and goes
// round, and the body itself turns and stands exactly as it did when it spun like a plate. Every picture at 60 a second, on real bodies.
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { HumanViews, keysReady, type SampledHuman } from '../../../mars/viewer/app/engine-view/humans.ts';
import { NO_STEP, stepRound, type TurnSteps } from '../../../mars/viewer/app/engine-view/turn-steps.ts';
import { HumanoidKit } from '../src/humanoid/compose.ts';

const files = process.env.HUMANOID_DIR ? new URL(`file://${process.env.HUMANOID_DIR}/`) : new URL('../../../mars/viewer/public/modular/humanoid/', import.meta.url);
const kit = new HumanoidKit(new GLTFLoader(), '/', async (url) => { const b = readFileSync(new URL(url.slice(1), files)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
await keysReady();
const RAD = Math.PI / 180, BEGINS = .3, masc = await kit.template({ frame: 'masc', height: 1.8 } as never);
/** The world's turn as the page draws it: half a turn in 0.6 s, eased (takes.ts). */
const heading = (deg: number, t: number) => { if (!deg) return 0; const u = Math.min(1, Math.max(0, (t - BEGINS) / (Math.abs(deg) / 180 * .6))); return deg * RAD * u * u * (3 - 2 * u); };
type Picture = { t: number; feet: THREE.Vector3[]; toes: THREE.Vector3[]; hips: THREE.Vector3; yaw: number };
/** Every picture of a body that turns by `deg`; `then` is what it does beside or after. */
async function turned(frame: string, deg: number, then: (t: number) => Partial<SampledHuman> = () => ({}), secs = 1.6): Promise<Picture[]> {
  const people = new HumanViews(); people.setTemplates([await kit.template({ frame, height: 1.7 } as never)]);
  const out: Picture[] = [], bones: Record<string, THREE.Object3D> = {}; let toe: THREE.Vector3[] = [];
  for (let k = 0; k <= secs * 60; k++) {
    const t = k / 60; people.setFrame([{ id: 'a', p: [0, 0, 0], yaw: heading(deg, t), walk: 0, walkDist: 0, activity: 'idle', activityAge: 10 + t, ...then(t) } as SampledHuman], t); people.render(1);
    const { rig } = (people as unknown as { views: Map<string, { rig: { holder: THREE.Object3D } }> }).views.get('a')!; rig.holder.updateMatrixWorld(true);
    if (!k) rig.holder.traverse((o) => { if ((o as THREE.Bone).isBone) bones[o.name] = o; });
    const at = (n: string) => bones[n].getWorldPosition(new THREE.Vector3());
    const feet = [at('FootL'), at('FootR')], both = ['FootL', 'FootR'].map((n) => bones[n]);
    // (the toes: on the ground, 15 cm before the ankle, as it stands in the first picture; the body faces +x)
    if (!k) toe = both.map((b, i) => b.worldToLocal(new THREE.Vector3(feet[i].x + .15, 0, feet[i].z)));
    out.push({ t, feet, toes: both.map((b, i) => b.localToWorld(toe[i].clone())), hips: at('Hips'), yaw: -rig.holder.rotation.y });
  }
  return out;
}
const flat = (a: THREE.Vector3, b: THREE.Vector3) => Math.hypot(a.x - b.x, a.z - b.z);
/** How far each foot slid on the ground, m; the farthest either moved in one picture; and the pictures with both in the air. `low`: the height of a standing foot. */
function read(all: Picture[]) {
  const low = [0, 1].map((i) => all[0].feet[i].y), up = (p: Picture, i: number) => Math.min(p.feet[i].y - low[i], p.toes[i].y) > .012;
  const slid = [0, 1].map((i) => all.reduce((sum, p, k) => k && !up(p, i) && !up(all[k - 1], i) ? sum + flat(p.feet[i], all[k - 1].feet[i]) : sum, 0));
  const most = Math.max(...all.flatMap((p, k) => k ? [0, 1].map((i) => p.feet[i].distanceTo(all[k - 1].feet[i])) : []));
  return { slid, most, flying: all.filter((p) => up(p, 0) && up(p, 1)).length, lifted: [0, 1].map((i) => all.some((p) => up(p, i))) };
}
const cm = (m: number) => (m * 100).toFixed(1);
/** What it holds in both hands before it, as the world has the hands: they go round with the body. */
const tray = (deg: number) => (t: number): Partial<SampledHuman> => { const y = heading(deg, t), at = (side: number): [number, number, number] => [Math.cos(y) * .35 - Math.sin(y) * side, 1.05, Math.sin(y) * .35 + Math.cos(y) * side]; return { activity: 'carry', hands: { left: at(-.2), right: at(.2) } } as never; };
/** The farthest a walking foot goes in one picture, at the pace a Soul walks. */
const walks = async (frame: string) => { const all = await turned(frame, 0, (t) => ({ activity: 'walk', walk: 1, speed: 1.35, walkDist: 1.35 * t, p: [1.35 * t, 0, 0] })); return read(all).most; };

for (const frame of ['masc', 'fem']) {
  for (const deg of [180, -180, 90, -90]) for (const [has, then] of [['with free hands', undefined], ['with something in both hands', tray(deg)]] as const) test(`${frame}: a turn of ${deg} degrees ${has} is stepped`, async (ctx) => {
    const all = await turned(frame, deg, then), r = read(all), after = await turned(frame, 0, has === 'with free hands' ? undefined : tray(0)), pace = await walks(frame);
    ctx.diagnostic(`slid ${r.slid.map(cm).join(' and ')} cm, at most ${cm(r.most)} cm in a picture (a walk: ${cm(pace)})`);
    for (const s of r.slid) assert.ok(s <= .05, `a foot on the ground slid ${cm(s)} cm`);
    assert.deepEqual(r.lifted, [true, true], 'both feet step'); assert.equal(r.flying, 0, 'one foot is always on the ground');
    assert.ok(r.most <= pace, `a foot goes ${cm(r.most)} cm in one picture, a walk's ${cm(pace)}`);
    for (const p of all) assert.ok(Math.abs(p.yaw - heading(deg, p.t)) < 1e-6 && flat(p.hips, all[0].hips.clone().applyAxisAngle(new THREE.Vector3(0, 1, 0), -p.yaw)) < .02, `the body turns as the world has it, on its place, at ${p.t.toFixed(2)} s`);
    const end = all.at(-1)!, stood = after.at(-1)!; end.feet.forEach((f, i) => { const d = f.distanceTo(stood.feet[i].clone().applyAxisAngle(new THREE.Vector3(0, 1, 0), -deg * RAD)); assert.ok(d < .02, `foot ${i} ends ${cm(d)} cm from where it stands without the turn`); });
  });
  for (const deg of [25, -25]) test(`${frame}: a turn of ${deg} degrees takes no step and slides no foot`, async () => { const r = read(await turned(frame, deg)); assert.deepEqual(r.lifted, [false, false]); for (const s of r.slid) assert.ok(s < .01, `${cm(s)} cm`); });
  for (const into of [.1, .2, .3, .45]) test(`${frame}: one who walks off ${into} s into a half turn: no foot jumps`, async (ctx) => {
    const from = BEGINS + into, pace = await walks(frame);
    const all = await turned(frame, 180, (t) => { const s = Math.max(0, t - from); return s ? { activity: 'walk', walk: Math.min(1, s / .2), speed: 1.35, walkDist: 1.35 * s, p: [0, 0, 1.35 * s] } : {}; }), r = read(all);
    ctx.diagnostic(`at most ${cm(r.most)} cm in a picture (a walk: ${cm(pace)})`); assert.ok(r.most <= pace * 1.25, `a foot goes ${cm(r.most)} cm in one picture`);
  });
}

test('a body that stops standing free in the middle of a step, for good or for a moment: its feet go back evenly', () => {
  for (const leaves of [.35, .42, .5, .6, .75]) for (const back of [.03, .1, .5]) {
    let s: TurnSteps | undefined, was = [0, 0], high = [0, 0];
    for (let k = 0; k <= 120; k++) {
      const t = k / 60, r = stepRound(s, heading(180, t), t, !(t > leaves && t < leaves + back), [1, -1]); s = r.state;
      r.off.forEach((o, i) => { assert.ok(Math.abs(o - was[i]) < .5 && Math.abs(r.lift[i] - high[i]) < .03, `left at ${leaves}, back ${back} s later: foot ${i} at ${t.toFixed(2)} s goes ${(o - was[i]).toFixed(2)} rad, ${cm(r.lift[i] - high[i])} cm up`); });
      was = r.off; high = r.lift;
    }
    assert.ok(was.every((o) => Math.abs(o) <= NO_STEP), 'both feet are under the body again');
  }
});
test('a time that jumps or goes back begins anew, with the feet where the pose has them', () => {
  let s: TurnSteps | undefined; for (let k = 0; k <= 32; k++) s = stepRound(s, heading(180, k / 60), k / 60, true, [1, -1]).state;
  for (const t of [.1, 5]) assert.deepEqual(stepRound(s, 1, t, true, [1, -1]).off, [0, 0]);
});

test('who stands in a basket that turns takes no step: the floor goes round with them', async () => {
  const [on, off] = [await turned('masc', 90, () => ({ activity: 'ride' })), await turned('masc', 90)], from = (p: Picture, i: number) => p.feet[i].clone().sub(p.hips).applyAxisAngle(new THREE.Vector3(0, 1, 0), p.yaw);
  const drift = (all: Picture[]) => Math.max(...all.flatMap((p) => [0, 1].map((i) => from(p, i).distanceTo(from(all[0], i)))));
  assert.ok(drift(on) < .05, `${drift(on)} m in the basket`); assert.ok(drift(off) > .1, `${drift(off)} m on the ground`);
});

test('who stands in a car that goes round a bend takes no step: its floor goes and turns with them', async () => {
  const bend = (t: number): Partial<SampledHuman> => { const y = heading(90, t); return { p: [Math.sin(y) * 10, 0, 10 - Math.cos(y) * 10] }; }, on = await turned('masc', 90, bend);
  const from = (p: Picture, i: number) => p.feet[i].clone().sub(p.hips).applyAxisAngle(new THREE.Vector3(0, 1, 0), p.yaw);
  const drift = Math.max(...on.flatMap((p) => [0, 1].map((i) => flat(from(p, i), from(on[0], i))))); assert.ok(drift < .05, `${drift} m in the car`);
});

test('small in the picture it turns without steps, by the measure that poses it less often (`nearM`); nearer it steps', () => {
  for (const [away, steps] of [[39, true], [41, false]] as const) {
    const people = new HumanViews(); people.setTemplates([masc]); const eye = new THREE.PerspectiveCamera(40, 1, .1, 200); eye.position.set(away, 0, 0); eye.lookAt(0, 0, 0); eye.updateMatrixWorld();
    people.viewer = { eye: eye.position, frustum: new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(eye.projectionMatrix, eye.matrixWorldInverse)), nearM: 40, farM: 90 }; let lifted = 0;
    for (let k = 0; k <= 72; k++) { const t = k / 60; people.setFrame([{ id: 'a', p: [0, 0, 0], yaw: heading(180, t), walk: 0, walkDist: 0, activity: 'idle', activityAge: 10 + t } as SampledHuman], t); people.render(1);
      const v = (people as unknown as { views: Map<string, { steps?: TurnSteps }> }).views.get('a')!; lifted = Math.max(lifted, ...v.steps?.lift ?? [0]); }
    assert.equal(lifted > .03, steps, `${away} m away`);
  }
});

test('sixty bodies turning at once: what the steps cost', async (ctx) => {
  const templates = [await kit.template({ frame: 'fem', height: 1.7 } as never), await kit.template({ frame: 'masc', height: 1.8 } as never)];
  const cost = (deg: number) => { const people = new HumanViews(); people.setTemplates(templates); const each: number[] = [];
    for (let k = 0; k <= 72; k++) { const t = k / 60; people.setFrame(Array.from({ length: 60 }, (_, i) => ({ id: `b${i}`, p: [i % 8, 0, Math.floor(i / 8)], yaw: heading(deg, t), walk: 0, walkDist: 0, activity: 'idle', activityAge: 10 + t }) as SampledHuman), t); const from = performance.now(); people.render(1); if (t > BEGINS && t < BEGINS + .7) each.push(performance.now() - from); }
    return each.sort((a, b) => a - b)[each.length >> 1]; };
  cost(180); cost(0); const [still, turning] = [0, 1].map((k) => Math.min(...[0, 1, 2].map(() => cost(k * 180))));
  ctx.diagnostic(`a picture of 60 who stand ${still.toFixed(2)} ms, of 60 who turn ${turning.toFixed(2)} ms`);
});
