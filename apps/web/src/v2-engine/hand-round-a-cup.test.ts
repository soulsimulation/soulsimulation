// #11415, drawn as in hand-after-a-reach.test.ts (hand-reach-fixture.ts): how a hand goes to a cup, holds it by handle or rim,
// and lays it down.
import test from 'node:test';
import assert from 'node:assert/strict';
import { globSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import * as THREE from 'three';
import { CHARACTER_WIRE } from '../../../../mars/viewer/app/engine-view/character-wire.ts';
import { setHumanGround } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { type Arm } from '../../../../mars/viewer/app/engine-view/rig.ts';
import { template, type Reach, DEG, play, ONE_FRAME, skinOf } from './hand-reach-fixture.ts';

/** The most a hand turns in one frame, degrees: 60 on its way before, 180 at the world's moment where the cup stood turned. */
const TURNS_FRAME = 60;
test('#11415: a cup put down goes with the hand to its place, a hand that takes one goes to its handle, whatever way that points, and neither goes through it', async (t) => {
  setHumanGround(() => 0);
  type Mm = [number, number, number];
  // and Eden's cup of coffee by its own record, whose size has the handle in it: how far its side is, is said by its rim
  const coffee = JSON.parse(await readFile(new URL('../../../../content/kinds/kitchen/cup_of_coffee.json', import.meta.url), 'utf8')) as { geometry: { bounds_mm: Mm }; points: { grip: { at_mm: Mm }; rim: { at_mm: Mm } } };
  const every = [[400, 0], [700, 0], [1000, 0], ...[45, 90, 135, 180, 225, 270, 315].flatMap((a) => [[400, a], [700, a], [900, a]])];
  const CUPS: { what: string; R: number; H: number; grip: Mm; size: Mm; rim?: Mm; cases: number[][] }[] = [{ what: 'a cup', R: .042, H: .09, grip: [62, 48, 0], size: [90, 90, 84], cases: every },
    { what: 'a cup of coffee', R: .04, H: .088, grip: coffee.points.grip.at_mm, size: coffee.geometry.bounds_mm, rim: coffee.points.rim.at_mm, cases: [[400, 0], [900, 0], [700, 90], [700, 225]] }];
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const { what, R, H, grip, size, rim, cases } of CUPS) for (const mode of ['put', 'take'] as const) for (const hand of [1, 2] as const) for (const [ahead, turned] of cases) await t.test(`${name}: ${what}, ${mode}, ${hand === 1 ? 'left' : 'right'} hand, ${ahead / 1000} m, turned ${turned}`, () => {
      const box = { min: [-R, 0, -R] as Mm, max: [R + .028, H, R] as Mm };
      const side = hand === 1 ? 'left' : 'right', place = new THREE.Vector3(ahead, 760, 0).divideScalar(1000), p = new THREE.Vector3(); let skin: ReturnType<typeof skinOf> | undefined;
      const seen: { ms: number; off: number; cup: THREE.Vector3 }[] = [], deep = { by: -1, ms: 0 }, ways: THREE.Quaternion[] = [];
      const f = play(tpl, { mode, hand, ahead, aside: 0, thing: { kind: 'fixture:held@1', grip, box, size, rim, turned } }, 5, (x) => {
        if (x.ms < -520 || x.ms > 1000) return;
        const held = x.holds && [...(x.body as unknown as { heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }).heldPictures.values()].flatMap((m) => [...m.values()])[0]?.picture.object;
        const arm = (x.body as unknown as { views: Map<string, { arms: Arm[] }> }).views.values().next().value!.arms.find((a) => Math.sign(a.side) === (hand === 1 ? 1 : -1))!;
        x.root.updateMatrixWorld(true); skin ??= skinOf(x.root, arm); ways.push(arm.hand.getWorldQuaternion(new THREE.Quaternion()));
        if (held) { const cup = held.getWorldPosition(new THREE.Vector3()).sub(x.root.position); seen.push({ ms: x.ms, off: cup.distanceTo(place), cup }); }
        for (const { mesh, points } of skin) for (const i of points) {
          mesh.localToWorld(mesh.getVertexPosition(i, p)); if (held) held.worldToLocal(p); else p.sub(x.root.position).sub(place);
          if (p.y > 0 && p.y < H && R - Math.hypot(p.x, p.z) > deep.by) { deep.by = R - Math.hypot(p.x, p.z); deep.ms = x.ms; }
        }
      });
      const at = mode === 'put' ? seen.at(-1)! : seen.find((x) => x.ms > 5)!, palms = f.map((x) => x.palm[side]);
      const cups = Math.max(...seen.slice(1).map((x, k) => x.ms - seen[k].ms < 20 && (mode === 'put' || seen[k].ms > 5) ? x.cup.distanceTo(seen[k].cup) : 0)), hands = Math.max(...palms.slice(1).map((x, k) => x.distanceTo(palms[k])));
      const turns = Math.max(...ways.slice(1).map((q, k) => q.angleTo(ways[k]))) / DEG;
      t.diagnostic(`${name}, ${what}, ${mode}, ${side}, ${ahead / 1000} m, turned ${turned}: the cup is ${(at.off * 1000).toFixed(1)} mm from its place at ${at.ms.toFixed(0)} ms, goes ${(cups * 1000).toFixed(0)} mm in a frame at most, the hand ${(hands * 1000).toFixed(0)} and ${turns.toFixed(0)} degrees; skin ${(deep.by * 1000).toFixed(0)} mm in it at ${deep.ms.toFixed(0)} ms`);
      assert.ok(at.off < .01, `the cup is ${(at.off * 1000).toFixed(0)} mm from its place as the hand ${mode === 'put' ? 'lets go' : 'has it'}`);
      assert.ok(cups <= hands + (turned ? .015 : .002), // (one that turns in the hand swings about it: 12 mm at most)
        `the cup goes ${(cups * 1000).toFixed(0)} mm in one frame, the hand ${(hands * 1000).toFixed(0)}`);
      assert.ok(deep.by < (turned ? .015 : .01), `the hand is ${(deep.by * 1000).toFixed(0)} mm in the cup at ${deep.ms.toFixed(0)} ms`);
      assert.ok(hands <= ONE_FRAME, `the hand goes ${hands.toFixed(2)} m in one frame`);
      assert.ok(turns < TURNS_FRAME, `the hand turns ${turns.toFixed(0)} degrees in one frame`);
    }); }
  } finally { setHumanGround(null); }
});
test('#11415: a thing held by its rim turns in the hand from the way it stands to the way it is held, and back, whatever way that is, and neither leaps as the hand takes it or lets it go', async (t) => {
  setHumanGround(() => 0);
  type Mm = [number, number, number];
  const entry = async (file: string) => JSON.parse(await readFile(new URL(`../../../../content/kinds/${file}.json`, import.meta.url), 'utf8')) as { geometry: { bounds_mm: Mm }; points: Record<string, { role: string; at_mm: Mm }> };
  const files = globSync('*/{mess_kit,ration_tin}.json', { cwd: new URL('../../../../content/kinds/', import.meta.url) }).map((f) => f.slice(0, -5)); assert.equal(files.length, 2);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const file of files) { const { geometry: { bounds_mm: size }, points } = await entry(file), grip = Object.values(points).find((p) => p.role === 'grip')!.at_mm;
      // 0: as an older world left it, its hold away from the body; 90 and 270: to the one side and the other, as it is put down now; 45: as near to that as a table's quarter turns let it
      for (const mode of ['put', 'take'] as const) for (const hand of [1, 2] as const) for (const turned of [0, 45, 90, 180, 270]) await t.test(`${name}: ${file}, ${mode}, ${hand === 1 ? 'left' : 'right'} hand, turned ${turned}`, () => {
        const [w, h, d] = size.map((mm) => mm / 1000), box = { min: [-w / 2, 0, -d / 2] as Mm, max: [w / 2, h, d / 2] as Mm }, side = hand === 1 ? 'left' : 'right';
        const place = new THREE.Vector3(.5, .76, 0), way = new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 1, 0), turned * DEG), seen: { ms: number; at: THREE.Vector3; q: THREE.Quaternion }[] = [];
        const f = play(tpl, { mode, hand, ahead: 500, aside: 0, thing: { kind: 'fixture:held@1', grip, box, size, turned } }, 5, (x) => {
          const held = x.holds && [...(x.body as unknown as { heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }).heldPictures.values()].flatMap((m) => [...m.values()])[0]?.picture.object;
          if (held && x.ms > -520 && x.ms < 1000) seen.push({ ms: x.ms, at: held.getWorldPosition(new THREE.Vector3()).sub(x.root.position), q: held.getWorldQuaternion(new THREE.Quaternion()) });
        });
        const own = seen.filter((x) => mode === 'put' || x.ms > 5), end = mode === 'put' ? own.at(-1)! : own[0], off = end.at.distanceTo(place), turnedOff = end.q.angleTo(way) / DEG;
        const steps = own.slice(1).map((x, k) => x.q.angleTo(own[k].q) / DEG), spins = Math.max(...steps), when = own[steps.indexOf(spins) + 1].ms, palms = f.map((x) => x.palm[side]), hands = Math.max(...palms.slice(1).map((x, k) => x.distanceTo(palms[k])));
        t.diagnostic(`${name}, ${file}, ${mode}, ${side}, turned ${turned}: ${turnedOff.toFixed(1)} degrees and ${(off * 1000).toFixed(0)} mm off its place at ${end.ms.toFixed(0)} ms, turns ${steps.reduce((a, b) => a + b, 0).toFixed(0)} degrees in all, ${spins.toFixed(0)} in a frame at most, at ${when.toFixed(0)} ms; the hand goes ${(hands * 1000).toFixed(0)} mm`);
        assert.ok(turnedOff < 3, `${turnedOff.toFixed(0)} degrees from the way it stands`);
        assert.ok(off < .04, `${(off * 1000).toFixed(0)} mm from its place`); // (with its hold on the other hand's side the arm falls that short of it)
        assert.ok(spins < 15, `it turns ${spins.toFixed(0)} degrees in one frame`);
        assert.ok(hands <= ONE_FRAME, `the hand goes ${hands.toFixed(2)} m in one frame`);
      }); } }
  } finally { setHumanGround(null); }
});
/** How far a hand may be in the ground, m: the arm falls so far short of where it is asked to be (it was up to 0.116). Round the handle of a
 *  cup that stands there the knuckles are lower than that: lifted out, the cup would hop. */
const IN_GROUND = .02, ROUND_A_HANDLE = .03;
test('#11415: a hand that lays a cup on the ground or takes one from there does not go through the ground, empty or not, nor snatches at it, whether the body stands or sits there', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const onGround of [undefined, true] as const) for (const mode of ['put', 'take'] as const) for (const hand of [1, 2] as const) for (const turned of [10, 100, 190]) await t.test(`${name}: ${onGround ? 'sits there' : 'stands'}, ${mode}, ${hand === 1 ? 'left' : 'right'} hand, turned ${turned}`, () => {
      const p = new THREE.Vector3(), under = { by: 0, ms: 0 }, there = { by: 0, ms: 0 }, place = new THREE.Vector3(.5, 0, hand === 1 ? -.25 : .25); let skin: ReturnType<typeof skinOf> | undefined, off = 0;
      const f = play(tpl, { mode, hand, onGround, ahead: 500, aside: hand === 1 ? -250 : 250, high: 40, thing: { kind: 'fixture:held@1', grip: [62, 48, 0], box: { min: [-.042, 0, -.042], max: [.07, .09, .042] }, size: [90, 90, 84], turned } }, 5, (x) => {
        if (x.ms < -520 || x.ms > 1000) return;
        const held = x.holds && [...(x.body as unknown as { heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }).heldPictures.values()].flatMap((m) => [...m.values()])[0]?.picture.object;
        x.root.updateMatrixWorld(true); skin ??= skinOf(x.root, (x.body as unknown as { views: Map<string, { arms: Arm[] }> }).views.values().next().value!.arms.find((a) => Math.sign(a.side) === (hand === 1 ? 1 : -1))!);
        for (const { mesh, points } of skin) for (const i of points) { mesh.localToWorld(mesh.getVertexPosition(i, p)); const u = held || Math.abs(x.ms) < 120 ? there : under; if (-p.y > u.by) { u.by = -p.y; u.ms = x.ms; } }
        if (held && Math.abs(x.ms) < 17) off = held.getWorldPosition(new THREE.Vector3()).sub(x.root.position).distanceTo(place);
      });
      assert.ok(under.by < IN_GROUND, `the hand is ${(under.by * 1000).toFixed(0)} mm in the ground at ${under.ms.toFixed(0)} ms`);
      const palms = f.map((x) => x.palm[hand === 1 ? 'left' : 'right']), far = Math.max(...palms.slice(1).map((x, k) => x.distanceTo(palms[k])));
      assert.ok(far <= ONE_FRAME, `the hand goes ${far.toFixed(2)} m in one frame`);
      assert.ok(there.by < ROUND_A_HANDLE, `round the handle the hand is ${(there.by * 1000).toFixed(0)} mm in the ground at ${there.ms.toFixed(0)} ms`);
      if (!onGround && turned === 100) assert.ok(off < .01, `the cup is ${(off * 1000).toFixed(0)} mm from its place, lifted with the hand`);
    }); }
  } finally { setHumanGround(null); }
});
/** The farthest a hand goes in one frame, m, as a body that has a cup at arm's length turns round at once to sit or to walk off: 0.128, the body's own turn (one that gave the lean up at once: 0.22 to 0.48). */
const TURNS_WITH_CUP = .13;
test('#11415: whatever a body does right after it takes a cup, no hand jumps, and for one low down near it its feet stay', async (t) => {
  setHumanGround(() => 0);
  const thing: Reach['thing'] = { kind: 'fixture:held@1', grip: [62, 48, 0], box: { min: [-.042, 0, -.042], max: [.07, .09, .042] }, size: [90, 90, 84] };
  const CASES: [string, Reach, stays?: true][] = [
    ...[200, 40].map((high): [string, Reach] => [`walks up to one ${high} mm up beside its feet`, { mode: 'take', hand: 1, high, ahead: 50, aside: -430, walksIn: 0 }]),
    ...[200, 40].map((high): [string, Reach, true] => [`takes one ${high} mm up, 0.42 m ahead`, { mode: 'take', hand: 1, high, ahead: 420, aside: -160 }, true]),
    ...[100_000, 300_000].map((at): [string, Reach] => [`sits down ${at / 1e6} s after it took one far off`, { mode: 'take', hand: 1, ahead: 900, sitsDown: at }]),
    ['walks off 0.1 s after it took one far off', { mode: 'take', hand: 1, ahead: 900, walk: 100_000 }]];
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const [what, r, stays] of CASES) await t.test(`${name}: ${what}`, () => {
      const feet: THREE.Vector3[][] = [], far: string[] = [];
      const f = play(tpl, { ...r, thing }, 5, (x) => { if (stays) feet.push([...(x.body as unknown as { views: Map<string, { legs: { foot: THREE.Object3D }[] }> }).views.values()][0].legs.map((l) => l.foot.getWorldPosition(new THREE.Vector3()))); });
      for (let k = 1; k < f.length; k++) for (const s of ['left', 'right'] as const) { const d = f[k].palm[s].distanceTo(f[k - 1].palm[s]); if (d > TURNS_WITH_CUP) far.push(`the ${s} hand ${d.toFixed(2)} m at ${f[k].ms.toFixed(0)} ms`); }
      assert.deepEqual(far, [], 'in one frame');
      const slid = Math.max(0, ...feet.flatMap((now) => now.map((p, i) => p.distanceTo(feet[0][i])))); assert.ok(slid < .01, `a foot goes ${(slid * 1000).toFixed(0)} mm`);
    }); }
  } finally { setHumanGround(null); }
});
