// The rest of hand-after-a-reach.test.ts, drawn the same way (hand-reach-fixture.ts): two hands and two things, low things, a
// seated body, and how a thing in the hand is held.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { CHARACTER_WIRE } from '../../../../mars/viewer/app/engine-view/character-wire.ts';
import * as handsFollow from '../../../../mars/viewer/app/engine-view/hands-follow.ts';
import { HumanViews, setHumanGround } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { palm, type Arm } from '../../../../mars/viewer/app/engine-view/rig.ts';
import { WorldIdleLife } from '../WorldIdleLife.ts';
import { AT, template, type Reach, DEG, takesOf, type Frame, play, ONE_FRAME, REACHES, afterIdleLife, skinOf } from './hand-reach-fixture.ts';

/** #9685: two things in one body's two hands: how long after the first the world gives (or lays down) the second, µs, where they are, and what
 *  the body does with them. */
const APART = [0, 50_000, 100_000, 300_000, 500_000];
const TWO: [string, Partial<Reach> & { ahead: number; aside: number }, { ahead: number; aside: number; mode?: 'put' }][] = [['takes two side by side', { ahead: 420, aside: -160 }, { ahead: 420, aside: 160 }],
  ['takes one near, one farther off', { ahead: 350, aside: -200 }, { ahead: 560, aside: 100 }], ['takes one, lays the other down', { ahead: 420, aside: -160 }, { ahead: 420, aside: 160, mode: 'put' }],
  ['lays one down, takes the other', { ahead: 420, aside: -160, mode: 'put' }, { ahead: 420, aside: 160 }], ['lays both down', { ahead: 420, aside: -160, mode: 'put' }, { ahead: 420, aside: 160, mode: 'put' }],
  ['takes two at the end of a walk', { ahead: 420, aside: -160, walksIn: 0 }, { ahead: 420, aside: 160 }], ['takes two at the end of a walk, from the side', { ahead: 420, aside: -160, walksIn: -60 }, { ahead: 420, aside: 160 }],
  ['sits and takes two', { ahead: 400, aside: -160, seated: true }, { ahead: 400, aside: 160 }], ['sits, takes one and lays the other down', { ahead: 400, aside: -160, seated: true }, { ahead: 400, aside: 160, mode: 'put' }]];
/** The farthest the chest and the head turn in one frame, degrees, on a body that stands or sits: one reach has 3 and 8 at most. */
const CHEST_FRAME = 5, HEAD_FRAME = 9;
test('#9685: a body that takes or lays down two things, at once or one soon after the other, has each hand at its own thing as the world says it, and nothing of it jumps', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, number[]> = {}; let n = 0;
  try {
    for (const [i, name] of Object.keys(CHARACTER_WIRE).entries()) {
      const tpl = await template(name);
      for (const [what, first, second] of TWO) for (const after of APART) { const hand = (n + i) % 2 ? 2 : 1, phase = [0, 5, 17.5][n++ % 3]; await t.test(`${name} ${what}: the ${hand === 1 ? 'left' : 'right'} hand first, the other ${after / 1000} ms later`, () => {
        const m = most[`${what}, ${after / 1000} ms`] ??= [0, 0, 0, 0, 0], flip = hand === 1 ? 1 : -1, r: Reach = { mode: 'take', hand, ...first, aside: first.aside * flip, ...(first.walksIn ? { walksIn: first.walksIn * flip } : {}), then: { ...second, after, aside: second.aside * flip } };
        const at = [[0, hand, first.ahead, first.aside * flip], [after / 1000, 3 - hand, second.ahead, second.aside * flip]] as const, off = [Infinity, Infinity], turned: string[] = [];
        let was: THREE.Quaternion[] | undefined;
        const f = play(tpl, r, phase, (x) => {
          at.forEach(([ms, slot, ahead, aside], i) => { if (Math.abs(x.ms - ms) < 1) off[i] = x.palm[slot === 1 ? 'left' : 'right'].clone().add(x.root.position).distanceTo(new THREE.Vector3(ahead / 1000, .8, aside / 1000)); });
          const { spine } = [...(x.body as unknown as { views: Map<string, { spine: { torso: THREE.Object3D; head: THREE.Object3D } }> }).views.values()][0], now = [spine.torso, spine.head].map((o) => o.getWorldQuaternion(new THREE.Quaternion()));
          if (was && r.walksIn === undefined) now.forEach((q, i) => { const d = q.angleTo(was![i]) / DEG; m[3 + i] = Math.max(m[3 + i], d); if (d > (i ? HEAD_FRAME : CHEST_FRAME)) turned.push(`the ${i ? 'head' : 'chest'} ${d.toFixed(0)} degrees at ${x.ms.toFixed(0)} ms`); });
          was = now;
        });
        off.forEach((d, i) => { m[i] = Math.max(m[i], d * 1000); });
        for (let k = 1; k < f.length; k++) for (const s of ['left', 'right'] as const) m[2] = Math.max(m[2], f[k].palm[s].distanceTo(f[k - 1].palm[s]) * 1000);
        off.forEach((d, i) => assert.ok(d < .03, `the ${i ? 'second' : 'first'} thing is ${(d * 1000).toFixed(0)} mm from its hand at the world's moment`));
        for (let k = 1; k < f.length; k++) for (const s of ['left', 'right'] as const) { const d = f[k].palm[s].distanceTo(f[k - 1].palm[s]); assert.ok(d <= ONE_FRAME, `the ${s} hand goes ${d.toFixed(2)} m in one frame at ${f[k].ms.toFixed(0)} ms`); }
        assert.deepEqual(turned, [], 'in one frame');
      }); }
    }
  } finally { setHumanGround(null); for (const [what, m] of Object.entries(most)) t.diagnostic(`${what}: the first thing ${m[0].toFixed(0)} mm from its hand, the second ${m[1].toFixed(0)} mm; a hand ${m[2].toFixed(0)} mm in a frame, the chest ${m[3].toFixed(1)} degrees, the head ${m[4].toFixed(1)}`); }
});
/** #9788: a thing low down (mm up, ahead, aside) and how near the hand comes to it, m: on the ground right beside the feet the arm, the squat and the bend together leave the rest. */
const LOW: [high: number, ahead: number, aside: number, near: number][] = [500, 200, 40].flatMap((high) => ([[420, -160], [50, -430], [600, -200]] as const).map(([ahead, aside]) => [high, ahead, aside, high === 40 && ahead !== 420 ? .15 : .05] as [number, number, number, number]));
test('#9788: a body goes down for a thing that lies low: its hand is there at the world\'s moment, its feet stay, its hips are pulled down no faster than looks possible, and it is up again', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [high, ahead, aside, near] of LOW) for (const how of ['takes', 'lays down', 'walks up and takes', 'takes and walks off'] as const) await t.test(`${name} ${how}, ${high} mm up, ${ahead} ahead, ${aside} aside`, (c) => {
        const hand = how === 'lays down' ? 2 : 1, flip = hand === 1 ? 1 : -1, thing = new THREE.Vector3(ahead / 1000, high / 1000, aside * flip / 1000), walks = how === 'walks up and takes';
        const r: Reach = { mode: how === 'lays down' ? 'put' : 'take', hand, high, ahead, aside: aside * flip, ...(walks ? { walksIn: 0 } : {}), ...(how === 'takes and walks off' ? { walk: 200_000 } : {}) };
        const hips: number[] = [], ms: number[] = [], feet: THREE.Vector3[][] = []; let off = Infinity;
        const f = play(tpl, r, 5, (x) => {
          const v = [...(x.body as unknown as { views: Map<string, { spine: { body: THREE.Object3D }; legs: { foot: THREE.Object3D }[] }> }).views.values()][0], at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3());
          hips.push(at(v.spine.body).y); ms.push(x.ms); feet.push(v.legs.map((l) => at(l.foot)));
          if (Math.abs(x.ms) < 1) off = x.palm[hand === 1 ? 'left' : 'right'].clone().add(x.root.position).distanceTo(thing);
        });
        let hard = 0, far = 0, when = 0, slid = 0;
        for (let i = 2; i < hips.length; i++) if (ms[i] > -750 && ms[i] < 1_300) hard = Math.max(hard, Math.abs(hips[i] - 2 * hips[i - 1] + hips[i - 2]) * 3600);
        for (let k = 1; k < f.length; k++) for (const s of ['left', 'right'] as const) { const d = f[k].palm[s].distanceTo(f[k - 1].palm[s]); if (d > far) [far, when] = [d, f[k].ms]; }
        for (let i = 0; i < feet.length; i++) if (ms[i] <= (how === 'takes and walks off' ? -50 : 2_400)) for (const k of [0, 1]) slid = Math.max(slid, feet[i][k].distanceTo(feet[0][k]));
        const low = Math.min(...hips), said = `hand ${(off * 1000).toFixed(0)} mm off, hips ${(hips[0] - low).toFixed(2)} m down at ${hard.toFixed(1)} m/s2, a hand ${(far * 1000).toFixed(0)} mm in a frame at ${when.toFixed(0)} ms, feet ${(slid * 1000).toFixed(0)} mm`;
        c.diagnostic(said);
        assert.ok(off < (walks ? .16 : near), said); assert.ok(far <= ONE_FRAME, said);
        if (!walks) assert.ok(slid < .01, said); assert.ok(hard <= 18, said);
        if (how === 'takes' || how === 'lays down') assert.ok(Math.abs(hips.at(-1)! - hips[0]) < .02, 'up again');
      });
    }
  } finally { setHumanGround(null); }
});
/** #9788: what follows a take from low down, µs after it: that hand lays the thing down elsewhere, the other takes one too, or both take hold of a load. */
const THEN_LOW: [string, Partial<Reach>][] = [...[600_000, 800_000, 1_200_000].map((after): [string, Partial<Reach>] => [`lays it down elsewhere ${after / 1e6} s later`, { lays: { after, ahead: 420, aside: -160 } }]),
  ...[0, 300_000].map((after): [string, Partial<Reach>] => [`the other hand takes one ${after / 1e6} s later`, { then: { after, ahead: 420, aside: 160 } }]), ...[700_000, 1_000_000].map((loads): [string, Partial<Reach>] => [`takes hold of a load ${loads / 1e6} s later`, { loads }])];
test('#9788: a body with two low moments goes down as low as the lowest asks, each hand is at its own thing, and nothing of it jumps', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const high of [430, 200]) for (const [what, then] of THEN_LOW) await t.test(`${name}, ${high} mm up: ${what}`, (c) => {
        const r: Reach = { mode: 'take', hand: 1, high, ...(then.lays ? { ahead: 200, aside: -520 } : { ahead: 420, aside: -160 }), ...then }, off = [Infinity, Infinity], hips: number[] = [], ends = then.loads === undefined ? Infinity : then.loads / 1000;
        const next = then.lays ? { ms: then.lays.after / 1000, side: 'left' as const } : then.then ? { ms: then.then.after / 1000, side: 'right' as const } : undefined, way = then.lays ?? then.then;
        const hipsOf = (x: Frame) => [...(x.body as unknown as { views: Map<string, { spine: { body: THREE.Object3D } }> }).views.values()][0].spine.body.getWorldPosition(new THREE.Vector3()).y;
        const at = (x: Frame, side: 'left' | 'right', ahead: number, aside: number) => x.palm[side].clone().add(x.root.position).distanceTo(new THREE.Vector3(ahead / 1000, high / 1000, aside / 1000));
        const f = play(tpl, r, 5, (x) => { if (x.ms < ends) hips.push(hipsOf(x)); if (Math.abs(x.ms) < 1) off[0] = at(x, 'left', r.ahead!, r.aside!); if (next && Math.abs(x.ms - next.ms) < 9) off[1] = Math.min(off[1], at(x, next.side, way!.ahead, way!.aside)); }).filter((x) => x.ms < ends);
        let alone = Infinity; play(tpl, { ...r, lays: undefined, then: undefined, loads: undefined }, 5, (x) => { alone = Math.min(alone, hipsOf(x)); });
        const hand = Math.max(...f.slice(1).flatMap((x, k) => (['left', 'right'] as const).map((s) => x.palm[s].distanceTo(f[k].palm[s])))), hip = Math.max(...hips.slice(1).map((y, k) => Math.abs(y - hips[k])));
        const said = `hands ${off.map((d) => (d * 1000).toFixed(0)).join(' and ')} mm off, a hand ${(hand * 1000).toFixed(0)} mm and the hips ${(hip * 1000).toFixed(0)} mm in a frame, hips ${((alone - Math.min(...hips)) * 1000).toFixed(0)} mm lower than for the first alone`;
        c.diagnostic(said);
        assert.ok(off[0] < .06 && (!next || off[1] < .06), said); assert.ok(hip < .05, said); if (!then.loads) assert.ok(hand <= ONE_FRAME, said); if (then.then) assert.ok(alone - Math.min(...hips) < .03, said);
      });
    }
  } finally { setHumanGround(null); }
});
test('#9685: the record of a hand of its own is only in the chunks of a body that reaches with both', () => {
  const says = (r: Reach) => takesOf(r).flatMap(({ take }) => take.changes).filter((c) => c[2] === 'reaches').map((c) => c[3]);
  for (const [what, r] of REACHES) assert.deepEqual(says(r), [], what);
  assert.deepEqual(says({ mode: 'take', hand: 1, ahead: 420, aside: -160, then: { after: 1_300_000, ahead: 420, aside: 160 } }), [], 'one after the other');
  assert.deepEqual(says({ mode: 'take', hand: 1, ahead: 420, aside: -160, then: { after: 100_000, ahead: 420, aside: 160 } }).at(0), { left: [.42, .8, -.16, AT - 400_000], right: [.42, .8, .16, AT - 300_000] });
});
/** #9685: reaches that overlap in other orders: by hand and moment (ms), where each thing is taken or laid down. Each case on one of the bodies in turn. */
test('#9685: a hand that acts twice, before or after the other hand or alone, and one that is almost back as the other sets out, is at its thing at each moment and jumps in no frame', async (t) => {
  setHumanGround(() => 0);
  type At = readonly [ms: number, side: 'left' | 'right', ahead: number, aside: number];
  const L = { ahead: 420, aside: -160 }, R = { ahead: 420, aside: 160 }, FAR = { ahead: 600, aside: -100 }, cases: [string, Reach, At[]][] = [], most: Record<string, number[]> = {};
  for (const d of [350, 500, 800, 1100]) {
    for (const p of [L, FAR]) cases.push(['one hand takes and lays down', { mode: 'take', hand: 1, ...L, lays: { after: d * 1000, ...p } }, [[0, 'left', 420, -160], [d, 'left', p.ahead, p.aside]]]);
    for (const then of [300, 700, 1000, 1150]) cases.push(['one hand takes and lays down, then the other takes', { mode: 'take', hand: 1, ...L, lays: { after: d * 1000, ...FAR }, then: { after: (d + then) * 1000, ...R } }, [[0, 'left', 420, -160], [d, 'left', 600, -100], [d + then, 'right', 420, 160]]]);
  }
  for (const d of [900, 1000, 1050, 1100, 1150, 1200, 1300]) for (const [hand, a, b] of [[1, L, R], [2, R, L]] as const)
    cases.push(['one hand lays down, the other takes', { mode: 'put', hand, ...a, then: { after: d * 1000, ...b } }, [[0, hand === 1 ? 'left' : 'right', a.ahead, a.aside], [d, hand === 1 ? 'right' : 'left', b.ahead, b.aside]]]);
  // The hand that laid down rests on through the other's second act; and a hand that goes on to its own next, seated, does not start afresh.
  for (const d of [300, 900, 1100]) for (const then of [500, 1100]) for (const [hand, a, b, c] of [[1, L, R, { ahead: 500, aside: 100 }], [2, R, L, FAR]] as const)
    cases.push(['one hand lays down, the other takes and lays down', { mode: 'put', hand, ...a, then: { after: d * 1000, ...b }, lays: { after: (d + then) * 1000, ...c } }, [[0, hand === 1 ? 'left' : 'right', a.ahead, a.aside], [d, hand === 1 ? 'right' : 'left', b.ahead, b.aside], [d + then, hand === 1 ? 'right' : 'left', c.ahead, c.aside]]]);
  for (const d of [900, 1000, 1050, 1100, 1150, 1200]) for (const [hand, a, seated] of [[1, L, true], [2, R, true], [1, L, undefined]] as const)
    cases.push([`one hand lays down and takes${seated ? ', seated' : ''}`, { mode: 'put', hand, ...a, ...(seated ? { seated } : {}), then: { after: d * 1000, ...a, own: true } }, [[0, hand === 1 ? 'left' : 'right', a.ahead, a.aside], [d, hand === 1 ? 'left' : 'right', a.ahead, a.aside]]]);
  // and one that is back while the other acts sets out again from where it rests
  for (const d of [100, 500, 900]) for (const again of [1000, 1100, 1200]) for (const seated of [true, undefined]) { const hand = cases.length % 2 ? 2 : 1, [a, b] = hand === 1 ? [L, R] : [R, L], [own, other] = hand === 1 ? ['left', 'right'] as const : ['right', 'left'] as const;
    cases.push([`one hand lays down, the other takes, the first takes again${seated ? ', seated' : ''}`, { mode: 'put', hand, ...a, ...(seated ? { seated } : {}), then: { after: d * 1000, ...b }, again: again * 1000 }, [[0, own, a.ahead, a.aside], [d, other, b.ahead, b.aside], [again, own, a.ahead, a.aside]]]); }
  try {
    const rigs: [string, Awaited<ReturnType<typeof template>>][] = []; for (const name of Object.keys(CHARACTER_WIRE)) rigs.push([name, await template(name)]);
    for (const [n, [what, r, at]] of cases.entries()) { const [name, tpl] = rigs[n % rigs.length], phase = [0, 5, 17.5][Math.floor(n / 3) % 3]; await t.test(`${name}: ${what}, ${at.map(([ms, side]) => `${side} ${ms} ms`).join(', ')}`, () => {
      const off = at.map(() => Infinity), m = most[what] ??= [0, 0];
      const f = play(tpl, r, phase, (x) => at.forEach(([ms, side, a, b], i) => { if (Math.abs(x.ms - ms) < 9) off[i] = Math.min(off[i], x.palm[side].distanceTo(new THREE.Vector3(a / 1000, .8, b / 1000))); }));
      const steps = f.slice(1).flatMap((x, k) => (['left', 'right'] as const).map((side) => [x.palm[side].distanceTo(f[k].palm[side]), side, x.ms] as const)).sort((a, b) => b[0] - a[0]);
      m[0] = Math.max(m[0], ...off.map((d) => d * 1000)); m[1] = Math.max(m[1], steps[0][0] * 1000);
      off.forEach((d, i) => assert.ok(d < .04, `thing ${i + 1} is ${(d * 1000).toFixed(0)} mm from its hand at the world's moment`));
      assert.ok(steps[0][0] <= ONE_FRAME, `the ${steps[0][1]} hand goes ${steps[0][0].toFixed(2)} m in one frame at ${steps[0][2].toFixed(0)} ms`);
    }); }
  } finally { setHumanGround(null); for (const [what, m] of Object.entries(most)) t.diagnostic(`${what}: ${m[0].toFixed(0)} mm from its thing, a hand ${m[1].toFixed(0)} mm in a frame`); }
});
/** #9685: the hand that took the first thing acts a third time while the other's reach lasts: it lays the thing down, so long after it took it.
 *  Each case on one of the bodies in turn (all three on each: the same, three times as long). */
test('#9685: a hand that takes, and lays down again while the other hand takes, is at its thing at each moment and out again in no frame', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, number[]> = {}; let n = 0;
  try {
    for (const [i, name] of Object.keys(CHARACTER_WIRE).entries()) {
      const tpl = await template(name); n = 0;
      for (const [where, ahead, aside] of [['where it was', 420, -160], ['farther off', 600, -100]] as const) for (const other of [0, 100_000, 300_000]) for (let after = 300_000; after <= 1_200_000; after += 100_000) {
        if (n++ % 3 !== i) continue;
        const phase = [0, 5, 17.5][Math.floor(n / 3) % 3], m = most[where] ??= [0, 0, 0, 0]; await t.test(`${name}: the other takes ${other / 1000} ms after it, and it lays its thing down ${where} ${after / 1000} ms after it took it`, () => {
          const at = [[0, 'left', 420, -160], [other / 1000, 'right', 420, 160], [after / 1000, 'left', ahead, aside]] as const, off = [Infinity, Infinity, Infinity];
          const f = play(tpl, { mode: 'take', hand: 1, ahead: 420, aside: -160, then: { after: other, ahead: 420, aside: 160 }, lays: { after, ahead, aside } }, phase, (x) => at.forEach(([ms, side, a, b], i) => { if (Math.abs(x.ms - ms) < 1) off[i] = x.palm[side].distanceTo(new THREE.Vector3(a / 1000, .8, b / 1000)); }));
          off.forEach((d, i) => { m[i] = Math.max(m[i], d * 1000); });
          const steps = f.slice(1).flatMap((x, k) => (['left', 'right'] as const).map((side) => [x.palm[side].distanceTo(f[k].palm[side]), side, x.ms] as const)).sort((a, b) => b[0] - a[0]);
          m[3] = Math.max(m[3], steps[0][0] * 1000);
          // (one arm with two places 0.2 m apart so soon is up to 38 mm off, with the other hand at rest too)
          off.forEach((d, i) => assert.ok(d < (ahead === 600 && after <= 400_000 ? .04 : .03), `thing ${i + 1} is ${(d * 1000).toFixed(0)} mm from its hand at the world's moment`));
          assert.ok(steps[0][0] <= ONE_FRAME, `the ${steps[0][1]} hand goes ${steps[0][0].toFixed(2)} m in one frame at ${steps[0][2].toFixed(0)} ms`);
        });
      }
    }
  } finally { setHumanGround(null); for (const [what, m] of Object.entries(most)) t.diagnostic(`laid down ${what}: the things ${m.slice(0, 3).map((x) => x.toFixed(0)).join(', ')} mm from their hands, a hand ${m[3].toFixed(0)} mm in a frame`); }
});
/** #9684: reaches of a body that sits, one after the other, overlapping, with a move in them, and what a body does that holds something: by hand and
 *  moment (ms), where each thing is taken or laid down; `from` ms on. Each case on one of the bodies in turn. */
test('#9684: a body that sits has each hand at its thing at each moment, whatever it does next, and no hand jumps; nor does the hand that holds something as the body makes a move or speaks', async (t) => {
  setHumanGround(() => 0);
  type At = readonly [ms: number, side: 'left' | 'right', ahead: number, aside: number];
  const L = { ahead: 420, aside: -160 }, R = { ahead: 420, aside: 160 }, FAR = { ahead: 600, aside: -100 }, S = { seated: true, faces: true } as const, cases: [string, Reach, At[], speaks?: true][] = [], most: Record<string, number[]> = {};
  const sides = (hand: 1 | 2) => hand === 1 ? ['left', 'right', L, R] as const : ['right', 'left', R, L] as const;
  for (const hand of [1, 2] as const) {
    const [own, other, a, b] = sides(hand);
    for (const d of [500, 700, 900, 1100, 1300]) cases.push(['seated, takes and lays down', { mode: 'take', hand, ...a, ...S, lays: { after: d * 1000, ...(hand === 1 ? FAR : a) } }, [[0, own, a.ahead, a.aside], [d, own, hand === 1 ? FAR.ahead : a.ahead, hand === 1 ? FAR.aside : a.aside]]]);
    for (const d of [300, 600, 900, 1100]) for (const then of [500, 800, 1100]) cases.push(['seated, one hand lays down, the other takes and lays down', { mode: 'put', hand, ...a, ...S, then: { after: d * 1000, ...b }, lays: { after: (d + then) * 1000, ...b } }, [[0, own, a.ahead, a.aside], [d, other, b.ahead, b.aside], [d + then, other, b.ahead, b.aside]]]);
    for (const d of [100, 400, 700]) for (const again of [1000, 1100, 1250]) cases.push(['seated, a hand, the other, the first again', { mode: 'put', hand, ...a, ...S, then: { after: d * 1000, ...b }, again: again * 1000 }, [[0, own, a.ahead, a.aside], [d, other, b.ahead, b.aside], [again, own, a.ahead, a.aside]]]);
    for (const [name, at] of [['nod', 100], ['nod', 300], ['wave', 400], ['nod', 900]] as const) for (const mode of ['take', 'put'] as const) cases.push([`seated, a ${name} cuts it short`, { mode, hand, ...a, ...S, move: [`souls:${name}`, at * 1000, 1_500_000] }, [[0, own, a.ahead, a.aside]]]);
    for (const name of ['nod', 'wave', 'listen', 'dance']) cases.push([`a ${name} with something in the hand`, { mode: 'take', hand, ...a, move: [`souls:${name}`, 1_300_000, 700_000] }, [[0, own, a.ahead, a.aside]]]);
    for (const at of [1300, 1700]) cases.push(['the free hand waves, then takes', { mode: 'take', hand, ...a, move: ['souls:wave', 500_000, 2_000_000], then: { after: at * 1000, ...b } }, [[0, own, a.ahead, a.aside], [at, other, b.ahead, b.aside]]]);
    for (const at of [500, 900, 1400]) for (const sits of [{}, S]) cases.push([`speaks and nods${'seated' in sits ? ', seated' : ''}`, { mode: 'take', hand, ...a, ...sits, move: ['souls:nod', at * 1000, 700_000] }, [[0, own, a.ahead, a.aside]], true]);
    for (const sits of [{}, S]) cases.push([`speaks and lays down${'seated' in sits ? ', seated' : ''}`, { mode: 'put', hand, ...a, ...sits }, [[0, own, a.ahead, a.aside]], true]);
  }
  // It nods in the tick its free hand sets out (0.4 s before that hand's moment), or just before: the hand goes out by its own clock.
  for (const [at, after] of [[500, 400], [500, 450], [700, 400], [900, 400]]) for (const hand of [1, 2] as const) { const [own, other, a, b] = sides(hand); cases.push(['seated, nods as the free hand sets out', { mode: 'take', hand, ...a, ...S, move: ['souls:nod', at * 1000, 1_500_000], then: { after: (at + after) * 1000, ...b } }, [[0, own, a.ahead, a.aside], [at + after, other, b.ahead, b.aside]]]); }
  // It holds something, and its free hand takes over a move that has only begun, or goes back into it: the move fades from as far as it had come.
  // (A cheer throws the arms up by itself, 0.15 m a frame at most.)
  for (const name of ['nod', 'cheer']) for (const at of [700, 1000]) for (const after of [400, 550]) for (const sits of [{}, S]) for (const hand of [1, 2] as const) { const [own, other, a, b] = sides(hand);
    cases.push([`holds something, begins a ${name} and takes${'seated' in sits ? ', seated' : ''}`, { mode: 'take', hand, ...a, ...sits, move: [`souls:${name}`, at * 1000, 1_500_000], then: { after: (at + after) * 1000, ...b } }, [[0, own, a.ahead, a.aside], [at + after, other, b.ahead, b.aside]]]); }
  try {
    const rigs: [string, Awaited<ReturnType<typeof template>>][] = []; for (const name of Object.keys(CHARACTER_WIRE)) rigs.push([name, await template(name)]);
    for (const [n, [what, r, at, speaks]] of cases.entries()) { const [name, tpl] = rigs[n % rigs.length], phase = [0, 5, 17.5][Math.floor(n / 3) % 3]; await t.test(`${name}: ${what}, ${at.map(([ms, side]) => `${side} ${ms} ms`).join(', ')}${r.move ? `, ${r.move[1] / 1000} ms` : ''}`, () => {
      const off = at.map(() => Infinity), m = most[what] ??= [0, 0];
      const f = play(tpl, r, phase, (x) => { if (speaks) x.body.setSpeaking(new Set(Object.keys(x.body.bones()))); at.forEach(([ms, side, a, b], i) => { if (Math.abs(x.ms - ms) < 9) off[i] = Math.min(off[i], x.palm[side].distanceTo(new THREE.Vector3(a / 1000, .8, b / 1000))); }); });
      const steps = f.slice(1).flatMap((x, k) => (['left', 'right'] as const).map((side) => [x.palm[side].distanceTo(f[k].palm[side]), side, x.ms] as const)).sort((a, b) => b[0] - a[0]);
      m[0] = Math.max(m[0], ...off.map((d) => d * 1000)); m[1] = Math.max(m[1], steps[0][0] * 1000);
      off.forEach((d, i) => assert.ok(d < .04, `thing ${i + 1} is ${(d * 1000).toFixed(0)} mm from its hand at the world's moment`));
      assert.ok(steps[0][0] <= (r.move?.[0] === 'souls:cheer' ? .16 : ONE_FRAME), `the ${steps[0][1]} hand goes ${steps[0][0].toFixed(2)} m in one frame at ${steps[0][2].toFixed(0)} ms`);
    }); }
  } finally { setHumanGround(null); for (const [what, m] of Object.entries(most)) t.diagnostic(`${what}: ${m[0].toFixed(0)} mm from its thing, a hand ${m[1].toFixed(0)} mm in a frame`); }
});
test('#8876: from a take to 1.5 s after it what the hand holds is drawn at the palm, the thing itself or, looking back at a take whose thing lies somewhere again, what the page draws in its place', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, number> = {};
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of [['the left hand', { mode: 'take', hand: 1 }], ['the right hand', { mode: 'take', hand: 2 }], ['far', { mode: 'take', hand: 1, ahead: 900, aside: 350 }],
        ['after a walk', { mode: 'take', hand: 1, walksIn: 0 }], ['after a walk from the side', { mode: 'take', hand: 2, walksIn: 90 }], ['walking off with it', { mode: 'take', hand: 1, walk: 400_000 }], ['seated', { mode: 'take', hand: 1, ahead: 400, seated: true }],
        ['with a thing in the other hand', { mode: 'take', hand: 1, then: { after: -1_500_000, ahead: 450, aside: 200 } }], ['with a thing in the other hand, the right', { mode: 'take', hand: 2, then: { after: -1_500_000, ahead: 450, aside: -200 } }],
        ['a tray', { mode: 'take', hand: 1, thing: { kind: 'fixture:tray@1', grip: [180, 20, 0] } }], ['a tool', { mode: 'take', hand: 2, thing: { kind: 'fixture:hammer@1', grip: [0, 220, 0] } }]] as [string, Reach][])
        for (const elsewhere of [false, true]) await t.test(`${name}: ${what}, ${elsewhere ? 'looking back' : 'the thing itself'}`, () => {
          for (const phase of [0, 10]) {
            const life = new WorldIdleLife(), off: string[] = [];
            let frames = 0;
            play(tpl, r, phase, (f) => {
              if (f.ms < -1 || f.ms > 1500) return;
              const inner = f.body as unknown as { views: Map<string, { prop?: { obj: THREE.Object3D } }>; heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }, [id, view] = [...inner.views][0];
              const itself = [...inner.heldPictures.get(id)?.values() ?? []].filter((x) => x.picture.object.visible).length;
              assert.deepEqual([itself, !!view.prop?.obj.visible], elsewhere ? [0, true] : [r.then ? 2 : 1, false], `${f.ms.toFixed(0)} ms: the thing itself, or something in its place, never both`);
              const d = afterIdleLife(f, life, (AT + f.ms * 1000) / 1e6 + phase, r, true), key = `${what}, ${elsewhere ? 'in its place' : 'itself'}`;
              frames++; most[key] = Math.max(most[key] ?? 0, d.after);
              if (d.after > 0.04) off.push(`${(d.after * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms, ${f.activity}`);
            }, 600_000, elsewhere);
            assert(frames > 80, 'the thing is held');
            assert.deepEqual([off.length, off[0], off.at(-1)], [0, undefined, undefined], `${phase} s into the idle turns: off the palm`);
          }
        });
    }
  } finally { setHumanGround(null); t.diagnostic(`the most mm: ${JSON.stringify(Object.fromEntries(Object.entries(most).map(([k, v]) => [k, Math.round(v * 1000)])))}`); }
});
// (#12055: with neither alone, but with both: it stays where it was posed in each)
test('#8876: what lies across both hands of a musician goes with neither of them alone when idle life moves the body, and what is in one hand goes with it', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, number[]> = {};
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, plays] of [['violin', { activity: 'play-music', instrument: 'violin' }], ['guitar', { activity: 'play-music', instrument: 'guitar' }], ['cup', { activity: 'idle', prop: 'cup' }]] as const) await t.test(`${name}: ${what}`, () => {
        const views = new HumanViews(), life = new WorldIdleLife(), m = most[what] ??= [0, 0, 0];
        views.hands = handsFollow; views.setTemplates([tpl]);
        try {
          for (let k = 0; k < 240; k++) {
            const seconds = 40 + k / 60;
            views.setFrame([{ id: 'b.7', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, baseActivity: 'idle', ...plays } as never], seconds); views.render(1);
            const root = views.bodyObject('b.7')!, d = afterIdleLife({ ms: k, activity: plays.activity, palm: {} as Frame['palm'], holds: true, body: views, root }, life, seconds, { mode: 'take', hand: what === 'cup' || k % 2 ? 2 : 1 }, true);
            m[0] = Math.max(m[0], d.moved.right.length()); m[1] = Math.max(m[1], Math.abs(d.after - d.was)); m[2] = Math.max(m[2], d.after);
          }
          assert.ok(m[0] > .02, 'idle life moves the hand');
          if (what === 'cup') assert.ok(m[2] < .001, `it is ${(m[2] * 1000).toFixed(0)} mm off the palm`);
          else assert.ok(m[1] < 5e-3, `it slips ${(m[1] * 1000).toFixed(0)} mm in a hand`);
        } finally { views.clear(); }
      });
    }
  } finally { setHumanGround(null); for (const [what, m] of Object.entries(most)) t.diagnostic(`${what}: the hand moved ${(m[0] * 1000).toFixed(0)} mm, in it the thing slipped ${(m[1] * 1000).toFixed(1)} mm`); }
});
/** #9658: things a hand takes and lays down again: what each takes up (m), its grip (mm), and whether its body hung behind the hand. */
const GRIPPED: [string, [number, number, number], { min: [number, number, number]; max: [number, number, number] }, boolean][] = [
  ['a handle on the far side', [62, 48, 0], { min: [-.045, 0, -.042], max: [.07, .09, .042] }, true], ['a rim on the far side', [120, 60, 0], { min: [-.12, 0, -.12], max: [.12, .1, .12] }, true],
  ['a handle on the near side', [-90, 150, 0], { min: [-.13, 0, -.09], max: [.13, .26, .09] }, false], ['a shaft', [-100, 70, 0], { min: [-.15, 0, -.015], max: [.15, .1, .015] }, false], ['a ball', [0, 40, 0], { min: [-.04, 0, -.04], max: [.04, .08, .04] }, false],
  ['a wide box held by its far side', [150, 60, 0], { min: [-.15, 0, -.09], max: [.15, .26, .09] }, false]];
/** #11345: the angle, seen from above, between the forearm and the way from the thing's grip to its middle, degrees. */
const acrossArm = (arm: Arm, held: THREE.Object3D, grip: THREE.Vector3) => {
  const along = arm.hand.getWorldPosition(new THREE.Vector3()).sub(arm.lower.getWorldPosition(new THREE.Vector3())).setY(0), out = held.localToWorld(new THREE.Vector3(0, grip.y, 0)).sub(held.localToWorld(grip.clone())).setY(0);
  return along.angleTo(out) / DEG;
};
test('#9658: a thing with its grip on its far side is held beside the forearm, not through it, and does not turn where it is taken or laid down', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const hand of [1, 2] as const) for (const [what, grip, box, turns] of GRIPPED) for (const both of turns ? [false, true] : [false]) await t.test(`${name}: ${what}, ${hand === 1 ? 'left' : 'right'} hand${both ? ', and the other takes one just before it lays this down' : ''}`, () => {
      const side = hand === 1 ? 'left' : 'right', seen: { ms: number; turn: number; off: number; across: number; inside: number }[] = [], at = new THREE.Vector3(...grip).divideScalar(1000), body = new THREE.Box3(new THREE.Vector3(...box.min), new THREE.Vector3(...box.max));
      const f = play(tpl, { mode: 'take', hand, ahead: 420, aside: hand === 1 ? -160 : 160, thing: { kind: 'fixture:held@1', grip, box }, lays: { after: 1_800_000, ahead: 420, aside: hand === 1 ? -160 : 160 }, ...(both ? { then: { after: 1_500_000, ahead: 420, aside: hand === 1 ? 160 : -160 } } : {}) }, 5, (x) => {
        const held = [...(x.body as unknown as { heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }).heldPictures.values()].flatMap((m) => [...m.values()])[0]?.picture.object;
        if (!held || x.ms > 1_799) return;
        const arm = (x.body as unknown as { views: Map<string, { arms: Arm[] }> }).views.values().next().value!.arms.find((a) => Math.sign(a.side) === (hand === 1 ? 1 : -1))!, turned = x.root.getWorldQuaternion(new THREE.Quaternion()).invert().multiply(held.getWorldQuaternion(new THREE.Quaternion()));
        const wrist = arm.hand.getWorldPosition(new THREE.Vector3()), elbow = arm.lower.getWorldPosition(new THREE.Vector3());
        const inside = Math.max(...Array.from({ length: 21 }, (_, k) => held.worldToLocal(wrist.clone().lerp(elbow, k / 20))).map((p) => -body.distanceToPoint(p) || Math.min(...[p.x - body.min.x, body.max.x - p.x, p.y - body.min.y, body.max.y - p.y, p.z - body.min.z, body.max.z - p.z])));
        seen.push({ ms: x.ms, turn: 2 * Math.atan2(turned.y, turned.w) / DEG, off: held.localToWorld(at.clone()).distanceTo(palm(arm, new THREE.Vector3())), across: acrossArm(arm, held, at), inside });
      });
      const off = Math.max(...seen.map((x) => x.off)), rests = seen.filter((x) => x.ms > 950 && x.ms < 1350), step = Math.max(...seen.slice(1).map((x, k) => Math.abs(x.turn - seen[k].turn)));
      t.diagnostic(`${name}, ${side}, ${what}: turned ${rests[0].turn.toFixed(0)} degrees, ${rests[0].across.toFixed(0)} to the arm, ${step.toFixed(1)} at most in a frame, ${seen[0].turn.toFixed(1)} when taken, ${seen.at(-1)!.turn.toFixed(1)} when laid down; the forearm ${(Math.max(...rests.map((x) => x.inside)) * 1000).toFixed(0)} mm in it`);
      assert.ok(off < (turns ? .05 : .001) && seen[0].off < .001 && seen.at(-1)!.off < .002, `the grip is ${(off * 1000).toFixed(1)} mm from the palm, ${(seen[0].off * 1000).toFixed(1)} when taken, ${(seen.at(-1)!.off * 1000).toFixed(1)} when laid down`);
      assert.ok(Math.abs(seen[0].turn) < 3 && Math.abs(seen.at(-1)!.turn) < 6, `turned ${seen[0].turn.toFixed(1)} degrees when taken, ${seen.at(-1)!.turn.toFixed(1)} when laid down`);
      assert.ok(step < 8, `it turns ${step.toFixed(1)} degrees in a frame`);
      for (const x of rests) assert.ok(turns ? Math.abs(x.across - 90) < 5 : Math.abs(x.turn) < .5, `turned ${x.turn.toFixed(0)} degrees, ${x.across.toFixed(0)} to the arm`);
      if (turns) assert.ok(Math.max(...rests.map((x) => x.inside)) < 0, 'the forearm goes through it');
      const far = Math.max(...f.slice(1).flatMap((x, k) => [x.palm.left.distanceTo(f[k].palm.left), x.palm.right.distanceTo(f[k].palm.right)]));
      assert.ok(far <= ONE_FRAME, `a hand goes ${far.toFixed(2)} m in one frame`);
    }); }
  } finally { setHumanGround(null); }
});
test('#11242: through a give a thing with a handle stays turned beside the forearm, in the hand that gives and in the one that takes', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const hand of [1, 2] as const) for (const [what, grip, box, turns] of GRIPPED) await t.test(`${name}: ${what}, ${hand === 1 ? 'left' : 'right'} hand`, () => {
      const seen: { ms: number; turn: number; across: number; inside: number }[] = [], at = new THREE.Vector3(...grip).divideScalar(1000), aside = hand === 1 ? -160 : 160, body = new THREE.Box3(new THREE.Vector3(...box.min), new THREE.Vector3(...box.max));
      play(tpl, { mode: 'take', hand, ahead: 420, aside, thing: { kind: 'fixture:held@1', grip, box }, lays: { after: 1_800_000, ahead: 420, aside }, given: true }, 5, (x) => {
        const id = Object.keys(x.body.bones())[0]; assert.match(id, /^v2_b_7/);
        const held = [...(x.body as unknown as { heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }).heldPictures.get(id)?.values() ?? []][0]?.picture.object;
        if (!held || x.ms > 1_799) return;
        const arm = (x.body as unknown as { views: Map<string, { arms: Arm[] }> }).views.values().next().value!.arms.find((a) => Math.sign(a.side) === (hand === 1 ? 1 : -1))!, turned = x.root.getWorldQuaternion(new THREE.Quaternion()).invert().multiply(held.getWorldQuaternion(new THREE.Quaternion()));
        const wrist = arm.hand.getWorldPosition(new THREE.Vector3()), elbow = arm.lower.getWorldPosition(new THREE.Vector3()), along = Array.from({ length: 21 }, (_, k) => held.worldToLocal(wrist.clone().lerp(elbow, k / 20)));
        seen.push({ ms: x.ms, turn: 2 * Math.atan2(turned.y, turned.w) / DEG, across: acrossArm(arm, held, at), inside: along.filter((p) => body.containsPoint(p) && !(what === 'a handle on the far side' && p.x > .045 && Math.abs(p.z) > .015)).length }); // (beside a handle there is nothing, though its box is as wide as the cup)
      });
      const off = Math.max(...seen.map((x) => turns ? Math.abs(x.across - 90) : Math.abs(x.turn))), step = Math.max(...seen.slice(1).map((x, k) => Math.abs(x.turn - seen[k].turn))), through = seen.filter((x) => x.inside > 0);
      t.diagnostic(`${name}, ${what}: ${seen.length} pictures from ${seen[0].ms.toFixed(0)} to ${seen.at(-1)!.ms.toFixed(0)} ms, at most ${off.toFixed(1)} degrees from ${turns ? 'beside the arm' : 'as it was'}, ${step.toFixed(1)} in a frame; the forearm goes through it in ${through.length}`);
      assert.ok(seen.length > 100, 'it is held all the while');
      assert.ok(off < (turns ? 5 : .5) && step < 8, `it turns ${off.toFixed(1)} degrees away, ${step.toFixed(1)} in a frame`);
      if (turns && box.max[0] - box.min[0] < .2) assert.equal(through.length, 0, 'the forearm goes through it'); // (a bowl 0.24 m wide reaches the arm stretched out beside it, turned or not)
    }); }
  } finally { setHumanGround(null); }
});
/** #11242: how straight a hand's four fingers are: 1 stretched out, less the more they close. */
const straight = (arm: Arm) => { const at = arm.fingers.map((o) => o.getWorldPosition(new THREE.Vector3())); return [0, 1, 2, 3].reduce((sum, f) => { const [a, b, c, d] = at.slice(f * 4, f * 4 + 4); return sum + a.distanceTo(d) / (a.distanceTo(b) + b.distanceTo(c) + c.distanceTo(d)) / 4; }, 0); };
test('#11242: a hand that gives or takes from hand to hand keeps its fingers round the thing as it reaches, and opens them only as it lets go', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const hand of [1, 2] as const) for (const [what, grip, box, turns] of GRIPPED.filter(([, , b]) => b.max[0] - b.min[0] < .2)) await t.test(`${name}: ${what}, ${hand === 1 ? 'left' : 'right'} hand`, () => {
      const seen: { ms: number; open: number }[] = [], aside = hand === 1 ? -160 : 160;
      play(tpl, { mode: 'take', hand, ahead: 420, aside, thing: { kind: 'fixture:held@1', grip, box }, lays: { after: 1_800_000, ahead: 420, aside }, given: true }, 5, (x) => {
        const arm = (x.body as unknown as { views: Map<string, { arms: Arm[] }> }).views.values().next().value!.arms.find((a) => Math.sign(a.side) === (hand === 1 ? 1 : -1))!;
        seen.push({ ms: x.ms, open: straight(arm) });
      });
      // (a third of a second after it is taken they are round it, and until 0.12 s before it is given; between, no picture shows them jump)
      const round = seen.find((x) => x.ms > 1_000)!.open, held = Math.max(...seen.filter((x) => x.ms > 330 && x.ms < 1_670).map((x) => x.open)), step = Math.max(...seen.map((x, k) => x.ms > 0 && x.ms < 1_900 ? Math.abs(x.open - seen[k - 1].open) : 0));
      t.diagnostic(`${name}, ${what}: ${round.toFixed(2)} round it, ${held.toFixed(2)} at most while it is held; ${step.toFixed(3)} at most in a frame`);
      assert.ok(held < round + .04, `the fingers open to ${held.toFixed(2)} with the thing in them, ${round.toFixed(2)} round it`);
      assert.ok(step < (turns ? .2 : .07), `the fingers go ${step.toFixed(3)} in one frame`); // (#11345: from open to closed round a handle, in 0.12 s)
    }); }
  } finally { setHumanGround(null); }
});
test('#10441: a page that opens in the middle of a walk, or just after a take, draws at once, and no hand jumps', async (t) => {
  setHumanGround(() => 0);
  // (what the page never saw of a walk or a reach it cannot draw: the arms begin elsewhere than with the whole past, and go on from there.
  // Where a reach is still to come the bound is that of every reach here, else half of it)
  const CASES: [string, Reach, number, number?][] = [['in mid-stride', { mode: 'take', hand: 1, walk: 0 }, -1_020_000], ['in mid-stride, a take at the end of the walk', { mode: 'take', hand: 1, walksIn: 0 }, 1_130_000, ONE_FRAME],
    ['0.1 s after a take', { mode: 'take', hand: 1 }, -100_000], ['0.3 s after a take', { mode: 'take', hand: 2 }, -300_000], ['0.6 s after a take, and it walks off', { mode: 'take', hand: 1, walk: 700_000 }, -600_000], ['0.1 s after a take, and it walks off', { mode: 'take', hand: 1, walk: 200_000 }, -100_000]];
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      await t.test(name, () => {
        for (const [what, r, before, bound = ONE_FRAME / 2] of CASES) for (const phase of [0, 3.5]) {
          const step = (f: Frame[]) => Math.max(...f.slice(1).flatMap((x, i) => (['left', 'right'] as const).map((s) => x.palm[s].distanceTo(f[i].palm[s]))));
          const cold = play(tpl, r, phase, undefined, before, false, true), whole = play(tpl, r, phase, undefined, before), apart = Math.max(...['left', 'right'].map((s) => cold[0].palm[s as 'left'].distanceTo(whole[0].palm[s as 'left'])));
          console.log(JSON.stringify({ name, what, phase, step: +step(cold).toFixed(4), withTheWholePast: +step(whole).toFixed(4), apartAtFirst: +apart.toFixed(4), activity: cold[0].activity }));
          assert.equal(cold.length, whole.length); assert.ok(step(cold) <= bound, `${what}, ${phase} s: a hand goes ${step(cold).toFixed(3)} m in one frame, ${step(whole).toFixed(3)} with the whole past`);
        }
      });
    }
  } finally { setHumanGround(null); }
});
test('#11345: the hand that holds a cup by its handle is at the handle and not inside the cup: while it is held, and all through a give', async (t) => {
  setHumanGround(() => 0);
  const R = .042, H = .09, grip: [number, number, number] = [62, 48, 0], box = { min: [-R, 0, -R] as [number, number, number], max: [.07, H, R] as [number, number, number] };
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const hand of [1, 2] as const) for (const given of [true, false]) await t.test(`${name}: ${given ? 'a give' : 'from a table and back'}, ${hand === 1 ? 'left' : 'right'} hand`, () => {
      const where = { ahead: 420, aside: hand === 1 ? -160 : 160 }, seen: { ms: number; deep: number; off: number }[] = [], p = new THREE.Vector3(), handle = new THREE.Vector3(.068, .048, 0); let skin: ReturnType<typeof skinOf> | undefined, points = 0;
      play(tpl, { mode: 'take', hand, ...where, thing: { kind: 'fixture:held@1', grip, box, size: [90, 90, 84] }, lays: { after: 1_800_000, ...where }, ...(given ? { given } : {}) }, 5, (x) => {
        // (on a table it does not turn where it is taken or laid down, #9658: there the hand comes over it from above)
        if (given ? x.ms < 0 || x.ms > 1_799 : x.ms < 950 || x.ms > 1_350) return;
        const id = Object.keys(x.body.bones())[0], held = [...(x.body as unknown as { heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }).heldPictures.get(id)?.values() ?? []][0]?.picture.object;
        if (!held) return;
        x.root.updateMatrixWorld(true);
        skin ??= skinOf(x.root, (x.body as unknown as { views: Map<string, { arms: Arm[] }> }).views.get(id)!.arms.find((a) => Math.sign(a.side) === (hand === 1 ? 1 : -1))!);
        points = skin.reduce((sum, k) => sum + k.points.length, 0);
        let deep = -Infinity, off = Infinity;
        for (const { mesh, points } of skin) for (const i of points) { held.worldToLocal(mesh.localToWorld(mesh.getVertexPosition(i, p))); off = Math.min(off, p.distanceTo(handle)); if (p.y > 0 && p.y < H) deep = Math.max(deep, R - Math.hypot(p.x, p.z)); }
        seen.push({ ms: x.ms, deep, off });
      });
      // (from hand to hand the fingers close in the first 0.12 s and open in the last: a little of them goes through the wall there)
      const [most, opens] = [seen.filter((x) => x.ms > 120 && x.ms < 1_680), seen].map((all) => all.reduce((a, b) => b.deep > a.deep ? b : a)), off = Math.max(...seen.filter((x) => x.ms > 200 && x.ms < 1_680).map((x) => x.off));
      t.diagnostic(`${name}, ${hand === 1 ? 'left' : 'right'}, ${given ? 'a give' : 'held'}: ${(most.deep * 1000).toFixed(0)} mm of the hand in the cup at most, at ${most.ms.toFixed(0)} ms, ${(opens.deep * 1000).toFixed(0)} as they close and open; the handle ${(off * 1000).toFixed(0)} mm from the skin at most (${seen.length} pictures, ${points} points)`);
      assert.ok(seen.length > (given ? 100 : 20) && points > 300, 'the hand is looked at');
      assert.ok(most.deep < .008 && opens.deep < .016, `the hand is ${(most.deep * 1000).toFixed(0)} mm inside the cup at ${most.ms.toFixed(0)} ms, ${(opens.deep * 1000).toFixed(0)} at ${opens.ms.toFixed(0)}`);
      assert.ok(off < .02, `the handle is ${(off * 1000).toFixed(0)} mm from the hand`);
    }); }
  } finally { setHumanGround(null); }
});
