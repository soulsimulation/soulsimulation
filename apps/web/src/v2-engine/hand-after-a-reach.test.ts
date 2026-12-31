// #8856: the hands of a standing body around a take and a put. The world's records go through the page's own bridge,
// takes and people onto the real rigs, window after window as the live page draws them. Whatever idle turn the body was in
// (folded arms, a hand at the hair) and whatever cuts the reach short, neither hand jumps, and the thing stays in the hand.
// No kind is named in the code under test.
// Three files, so that the parts of the page tests can share them out: this one, hand-after-two-reaches and hand-round-a-cup.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { CHARACTER_WIRE } from '../../../../mars/viewer/app/engine-view/character-wire.ts';
import { REACH_LEAN_OUT, setHumanGround } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { palm } from '../../../../mars/viewer/app/engine-view/rig.ts';
import { CONTACT_FADE, WorldIdleLife } from '../WorldIdleLife.ts';
import { AT, template, type Reach, alongAt, DEG, type Frame, play, ONE_FRAME, REACHES, afterIdleLife } from './hand-reach-fixture.ts';

test('#8856: around a standing take or put neither hand jumps, whatever the body did before and does next, and the thing stays in the hand', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of REACHES) await t.test(`${name}: ${what}`, () => {
        for (const phase of [0, 2.5, 5, 10, 17.5]) {
          const f = play(tpl, r, phase), far: string[] = [];
          for (let i = 1; i < f.length; i++) for (const side of ['left', 'right'] as const) { const d = f[i].palm[side].distanceTo(f[i - 1].palm[side]); if (d > ONE_FRAME) far.push(`${side} ${d.toFixed(2)} m at ${f[i].ms.toFixed(0)} ms, ${f[i - 1].activity} to ${f[i].activity}`); }
          assert.deepEqual(far, [], `${phase} s into the idle turns`);
          for (const x of f) if (Math.abs(x.ms) > 1) assert.equal(x.holds, r.mode === 'take' ? x.ms > 0 : x.ms < 0, `${x.ms.toFixed(0)} ms: the thing in the hand or not`);
        }
      });
    }
  } finally { setHumanGround(null); }
});
/** At one moment, in the body's own frame (m, rad): the palm from the thing's grip, how far the chest is bent forward, where the
 *  head is and how far it looks from the thing, and the feet. */
function stance(f: Frame, grip: THREE.Vector3) {
  const v = [...(f.body as unknown as { views: Map<string, { spine: { body: THREE.Object3D; torso: THREE.Object3D; head: THREE.Object3D }; legs: { foot: THREE.Object3D }[] }> }).views.values()][0];
  const at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3()).sub(f.root.position), head = at(v.spine.head), hips = at(v.spine.body);
  const faces = new THREE.Vector3(0, 0, 1).applyQuaternion(v.spine.head.getWorldQuaternion(new THREE.Quaternion()));
  return { short: f.palm.left.distanceTo(grip), bent: Math.atan2(head.x - hips.x, head.y - hips.y), hips, looksOff: faces.angleTo(grip.clone().sub(head)), feet: v.legs.map((l) => at(l.foot)) };
}
test('#8856: a standing body leans over for a thing beyond its arm, its feet where they were and its eyes on it, and hardly for a near one', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      const lean = (ahead: number, aside: number) => {
        const grip = new THREE.Vector3(ahead / 1000, 0.8, aside / 1000), seen: { ms: number; s: ReturnType<typeof stance> }[] = [];
        play(tpl, { mode: 'take', hand: 1, ahead, aside }, 17.5, (f) => seen.push({ ms: f.ms, s: stance(f, grip) }));
        const near = (ms: number) => seen.reduce((a, b) => (Math.abs(b.ms - ms) < Math.abs(a.ms - ms) ? b : a)).s;
        return { before: near(-500), out: near(0), after: near(1_000), seen };
      };
      await t.test(`${name}: 0.97 m away`, () => {
        const { before, out, after, seen } = lean(900, 350);
        assert.ok(out.bent > 35 * DEG && out.bent < 60 * DEG, `bent ${(out.bent / DEG).toFixed(0)} degrees`);
        assert.ok(out.short < 0.3, `the palm ${out.short.toFixed(2)} m short of it`); // 0.49 to 0.50 before: the rest is for the world, which lets a thing be taken from here
        assert.ok(out.looksOff < 0.35, `the head looks ${(out.looksOff / DEG).toFixed(0)} degrees past it`);
        assert.ok(out.hips.x < before.hips.x && before.hips.y - out.hips.y < 0.03, 'the hips go back, not down');
        for (const { ms, s } of seen) s.feet.forEach((foot, i) => assert.ok(foot.distanceTo(before.feet[i]) < 0.02, `${ms.toFixed(0)} ms: a foot ${(foot.distanceTo(before.feet[i]) * 1000).toFixed(0)} mm from where it stood`));
        for (let i = 1; i < seen.length; i++) assert.ok(Math.abs(seen[i].s.bent - seen[i - 1].s.bent) < 6 * DEG, `${seen[i].ms.toFixed(0)} ms: the body bends ${((seen[i].s.bent - seen[i - 1].s.bent) / DEG).toFixed(0)} degrees in one frame`);
        assert.ok(Math.abs(after.bent - before.bent) < 3 * DEG, 'upright again');
      });
      await t.test(`${name}: within the arm`, () => {
        const { out } = lean(350, -100);
        assert.ok(out.short < 0.03, `the palm ${out.short.toFixed(2)} m from it`);
        assert.ok(out.bent < 15 * DEG, `bent ${(out.bent / DEG).toFixed(0)} degrees`);
      });
    }
  } finally { setHumanGround(null); }
});
/** The farthest a knee goes in one frame of a reach, m: a far lean moves them by 0.018 at most; turned aside at once they went 0.08. */
const KNEE_FRAME = 0.025;
test('#8856: the knees go with the lean of a reach, in no frame at once, from its first to its last', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of REACHES.filter(([, r]) => r.walk === undefined && r.move?.[0] !== 'souls:nod')) await t.test(`${name}: ${what}`, () => { // (a walk and a nod move the knees by themselves, as they did)
        for (const phase of [0, 5, 17.5]) {
          const far: string[] = []; let was: THREE.Vector3[] | null = null;
          play(tpl, r, phase, (f) => {
            const legs = [...(f.body as unknown as { views: Map<string, { legs: { lower: THREE.Object3D }[] }> }).views.values()][0].legs, now = legs.map((l) => l.lower.getWorldPosition(new THREE.Vector3()).sub(f.root.position));
            now.forEach((knee, i) => { const d = was ? knee.distanceTo(was[i]) : 0; if (d > KNEE_FRAME) far.push(`${i ? 'right' : 'left'} knee ${(d * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms`); }); was = now;
          });
          assert.deepEqual(far, [], `${phase} s into the idle turns`);
        }
      });
    }
  } finally { setHumanGround(null); }
});
/** How far a knee's step in one frame may stand out from the larger of the steps beside it, m: 0.015 to 0.019 when the feet were let go at the world's moment. */
const KNEE_HITCH = 0.004;
test('#8856: the knees do not hitch in the frame the thing comes to the hand or leaves it', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of REACHES.filter(([, r]) => r.walk === undefined && !r.move)) await t.test(`${name}: ${what}`, () => {
        for (const phase of [0, 5, 17.5]) {
          const at: { ms: number; activity: string; knees: THREE.Vector3[] }[] = [], hitches: string[] = [];
          play(tpl, r, phase, (f) => at.push({ ms: f.ms, activity: f.activity, knees: [...(f.body as unknown as { views: Map<string, { legs: { lower: THREE.Object3D }[] }> }).views.values()][0].legs.map((l) => l.lower.getWorldPosition(new THREE.Vector3()).sub(f.root.position)) }));
          const step = (i: number, knee: number) => at[i].knees[knee].distanceTo(at[i - 1].knees[knee]);
          for (let i = 2; i < at.length - 1; i++) if (at[i - 1].activity === 'reach' && at[i].activity === 'reach') for (const knee of [0, 1]) {
            const out = step(i, knee) - Math.max(step(i - 1, knee), step(i + 1, knee));
            if (out > KNEE_HITCH) hitches.push(`${knee ? 'right' : 'left'} knee ${(step(i, knee) * 1000).toFixed(0)} mm at ${at[i].ms.toFixed(0)} ms, ${(out * 1000).toFixed(0)} more than beside it`);
          }
          assert.deepEqual(hitches, [], `${phase} s into the idle turns`);
        }
      });
    }
  } finally { setHumanGround(null); }
});
// #8874: nor in the frame a wave or a nod cuts the reach short, or while its feet are let go after it (over a while, not at once)
test('#8874: the knees do not hitch in the frame a wave or a nod cuts a reach short, nor as its feet are let go', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of REACHES.filter(([, r]) => r.move)) await t.test(`${name}: ${what}`, () => {
        for (const phase of [0, 5, 17.5]) {
          const at: { ms: number; activity: string; knees: THREE.Vector3[] }[] = [], hitches: string[] = [];
          play(tpl, r, phase, (f) => at.push({ ms: f.ms, activity: f.activity, knees: [...(f.body as unknown as { views: Map<string, { legs: { lower: THREE.Object3D }[] }> }).views.values()][0].legs.map((l) => l.lower.getWorldPosition(new THREE.Vector3()).sub(f.root.position)) }));
          const step = (i: number, knee: number) => at[i].knees[knee].distanceTo(at[i - 1].knees[knee]);
          const cut = at.findIndex((f, i) => i > 0 && at[i - 1].activity === 'reach' && f.activity !== 'reach');
          for (let i = Math.max(cut, 2); cut > 0 && i < at.length - 1 && at[i].ms <= at[cut].ms + REACH_LEAN_OUT * 1000 + 100; i++) for (const knee of [0, 1]) {
            const out = step(i, knee) - Math.max(step(i - 1, knee), step(i + 1, knee));
            if (out > KNEE_HITCH) hitches.push(`${knee ? 'right' : 'left'} knee ${(step(i, knee) * 1000).toFixed(0)} mm at ${at[i].ms.toFixed(0)} ms (${at[i].activity}), ${(out * 1000).toFixed(0)} more than beside it`);
          }
          assert.deepEqual(hitches, [], `${phase} s into the idle turns`);
        }
      });
    }
  } finally { setHumanGround(null); }
});
/** The farthest the chest turns in one frame, degrees: 6 in a far lean's own swing, 8 as a body sits down out of it (main, which has
 *  no lean, 8 too); the lean dropped at once was 20 to 58, and the next place's taken at once 25 to 60. */
const TORSO_FRAME = 10;
/** The farthest a hand goes in one frame, m, as a body turns round and sits down out of a far lean: 0.128, 0.130 and 0.129 one after the other, no jump (#9684: those were 0.35 to 0.38). It was 0.121 while the body sank evenly on the way to the seat; since #11713 it stays up longer and the hand has farther to come. */
const SITS_DOWN = 0.131;
const GOES_ON: [string, Reach][] = [...[100_000, 300_000, 600_000].map((at): [string, Reach] => [`sits down ${at / 1e6} s after a far take`, { mode: 'take', hand: 1, ahead: 900, sitsDown: at }]), ['sits down 0.3 s after a far put', { mode: 'put', hand: 2, ahead: 900, aside: 350, sitsDown: 300_000 }],
  ...[500_000, 900_000, 1_300_000].map((after): [string, Reach] => [`takes a near thing with the other hand ${after / 1e6} s after a far one`, { mode: 'take', hand: 1, ahead: 900, aside: -200, then: { after, ahead: 400, aside: 200 } }]),
  ['takes a far thing with the other hand 0.5 s after a near one', { mode: 'take', hand: 2, ahead: 400, aside: 200, then: { after: 500_000, ahead: 900, aside: -200 } }], ['takes two far things, one with each hand', { mode: 'take', hand: 1, ahead: 900, aside: -300, then: { after: 500_000, ahead: 900, aside: 300 } }]];
test('#8856: a body that sits down out of the lean of a reach, or goes on to another place, goes over to it and does not change in one frame', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of GOES_ON) await t.test(`${name}: ${what}`, () => {
        const far: string[] = []; let was: { torso: THREE.Quaternion; palm: Frame['palm'] } | null = null;
        play(tpl, r, 8, (f) => {
          const v = [...(f.body as unknown as { views: Map<string, { spine: { torso: THREE.Object3D } }> }).views.values()][0], now = { torso: v.spine.torso.getWorldQuaternion(new THREE.Quaternion()), palm: f.palm };
          if (was) {
            const turned = now.torso.angleTo(was.torso) / DEG; if (turned > TORSO_FRAME) far.push(`the chest ${turned.toFixed(0)} degrees at ${f.ms.toFixed(0)} ms`);
            if (f.ms > -500) for (const side of ['left', 'right'] as const) { const d = now.palm[side].distanceTo(was.palm[side]); if (d > (r.then ? ONE_FRAME : SITS_DOWN)) far.push(`the ${side} hand ${d.toFixed(2)} m at ${f.ms.toFixed(0)} ms`); }
          }
          was = now;
        });
        assert.deepEqual(far, []);
      });
    }
  } finally { setHumanGround(null); }
});
test('#8856, #9684: a seated body reaches without the lean of one on its feet, and only the hand that reached goes from there to what comes next', async () => {
  setHumanGround(() => 0);
  try {
    const tpl = await template('casual');
    for (const move of [undefined, ['souls:nod', 900_000, 1_500_000], ['souls:wave', 400_000, 2_000_000]] as Reach['move'][]) for (const mode of ['take', 'put'] as const) {
      let faded = 0;
      const frames = play(tpl, { mode, hand: 1, ahead: 400, seated: true, move }, 8, (f) => {
        const v = [...(f.body as unknown as { views: Map<string, { base: string; prevReach?: { sits?: boolean }[]; heldArmOrigin?: { hands: string[]; sample: { stood?: boolean } } }> }).views.values()][0];
        assert.equal(v.base, 'sit'); assert.ok(!v.prevReach?.some((left) => !left.sits), 'nothing it left leans');
        if (v.heldArmOrigin) { faded++; assert.deepEqual(v.heldArmOrigin.hands, ['left'], `${f.ms.toFixed(0)} ms: the hand that never held gives up nothing`); }
      });
      assert.ok(frames.some((f) => f.activity === 'reach') && faded > 0, 'it reaches, and its holding hand fades');
    }
  } finally { setHumanGround(null); }
});
/** The hand that holds, as it is drawn: how far the middle of its palm (between the wrist and the middle knuckle, not the
 *  rig's fixed palm point) is from the thing's grip, m, and how far the hand is bent against the forearm, rad. */
function grasp(f: Frame, side: 'left' | 'right') {
  type ArmBones = { side: number; lower: THREE.Object3D; hand: THREE.Object3D; fingers: THREE.Object3D[] };
  const inner = f.body as unknown as { views: Map<string, { arms: ArmBones[] }>; heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> };
  const at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3()), arm = [...inner.views.values()][0].arms.find((a) => (a.side > 0 ? 'left' : 'right') === side)!;
  const thing = [...[...inner.heldPictures.values()][0].values()][0].picture.object, grip = thing.localToWorld(new THREE.Vector3(0, .04, 0));
  const wrist = at(arm.hand), knuckle = at(arm.fingers[5]);
  return { off: wrist.clone().lerp(knuckle, .5).distanceTo(grip), bent: wrist.clone().sub(at(arm.lower)).angleTo(knuckle.clone().sub(wrist)) };
}
test('#8856: from the moment of a take the grip of the thing is at the middle of the hand as it is drawn, and the wrist stays straight, whatever the idle turn does with the arms', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of [['the left hand', { mode: 'take', hand: 1 }], ['the right hand', { mode: 'take', hand: 2 }], ['the left hand, far', { mode: 'take', hand: 1, ahead: 900, aside: 350 }]] as [string, Reach][]) await t.test(`${name}: ${what}`, () => {
        // the idle turns at these moments: none, folded arms, looking round (a hand at the hair), hands on the hips
        for (const phase of [8, 36, 76, 1]) {
          const off: string[] = [], bent: string[] = [];
          play(tpl, r, phase, (f) => {
            if (f.ms < 1 || !f.holds) return;
            const g = grasp(f, r.hand === 1 ? 'left' : 'right');
            if (g.off > 0.015) off.push(`${(g.off * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms`);
            if (f.ms > 800 && g.bent > 20 * DEG) bent.push(`${(g.bent / DEG).toFixed(0)} degrees at ${f.ms.toFixed(0)} ms`); // (over the table the hand lies level)
          });
          assert.deepEqual([off.length, off[0], off.at(-1)], [0, undefined, undefined], `${phase} s into the idle turns: the thing beside the palm`);
          assert.deepEqual([bent.length, bent[0], bent.at(-1)], [0, undefined, undefined], `${phase} s into the idle turns: the wrist`);
        }
      });
    }
  } finally { setHumanGround(null); }
});
test('#8876: a thing in the hand stays at the palm after idle life turns the body and shifts its weight, alone or with a Soul near, standing and seated', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, number> = {};
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of [['standing, the left hand', { mode: 'take', hand: 1 }], ['standing, the right hand', { mode: 'take', hand: 2 }], ['standing, far', { mode: 'take', hand: 1, ahead: 900, aside: 350 }],
        ['seated, the left hand', { mode: 'take', hand: 1, ahead: 400, seated: true }], ['seated, the right hand', { mode: 'take', hand: 2, ahead: 400, seated: true }]] as [string, Reach][])
        for (const near of [false, true]) await t.test(`${name}: ${what}, ${near ? 'a Soul near' : 'nobody near'}`, () => {
          for (const phase of [8, 36]) {
            const life = new WorldIdleLife(), off: string[] = [];
            let before = 0, frames = 0;
            play(tpl, r, phase, (f) => {
              if (f.ms < 1 || !f.holds) return;
              const d = afterIdleLife(f, life, (AT + f.ms * 1000) / 1e6 + phase, r, near);
              frames++; before = Math.max(before, d.before);
              if (d.after > 0.01) off.push(`${(d.after * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms, ${f.activity}`);
            });
            const key = `${what}, ${near ? 'near' : 'alone'}`; most[key] = Math.max(most[key] ?? 0, before);
            assert(frames > 60, 'the thing is held');
            assert.deepEqual([off.length, off[0], off.at(-1)], [0, undefined, undefined], `${phase} s into the idle turns: the grip off the palm`);
          }
        });
    }
  } finally { setHumanGround(null); t.diagnostic(`without followHands, the most mm: ${JSON.stringify(Object.fromEntries(Object.entries(most).map(([k, v]) => [k, Math.round(v * 1000)])))}`); }
});
test('#8876: a thing in the hand still follows the hand when the body walks off or sits down with it', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of [['walks off', { mode: 'take', hand: 1, walk: 100_000 }], ['walks off after a far take', { mode: 'take', hand: 1, ahead: 900, walk: 100_000 }], ['sits down', { mode: 'take', hand: 1, ahead: 900, sitsDown: 300_000 }]] as [string, Reach][])
        for (const near of [false, true]) await t.test(`${name}: ${what}, ${near ? 'a Soul near' : 'nobody near'}`, () => {
          const life = new WorldIdleLife(), off: string[] = [], seen = new Set<string>();
          let frames = 0;
          play(tpl, r, 8, (f) => {
            if (f.ms < 1 || !f.holds) return;
            const d = afterIdleLife(f, life, (AT + f.ms * 1000) / 1e6 + 8, r, near);
            frames++; seen.add(f.activity);
            if (d.after > 0.01) off.push(`${(d.after * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms, ${f.activity}`);
          });
          assert(frames > 60, 'the thing is held');
          assert(seen.has(r.walk !== undefined ? 'walk' : 'sit'), `it ${what}: ${[...seen]}`);
          assert.deepEqual([off.length, off[0], off.at(-1)], [0, undefined, undefined], 'the grip off the palm');
        });
    }
  } finally { setHumanGround(null); }
});
/** The most idle life may move a hand in one frame, m: as it starts to turn a body to a Soul 1 m away, about 0.02. */
const IDLE_STEP = 0.04;
test('#8876: while the world says a hand touches a place, idle life does not move that hand, and lets it go and takes it up again without a step', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, number> = {}, steps: Record<string, number> = {};
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of [['a take', { mode: 'take', hand: 1 }], ['a far take', { mode: 'take', hand: 1, ahead: 900, aside: 350 }], ['a put', { mode: 'put', hand: 2 }], ['a seated take', { mode: 'take', hand: 1, ahead: 400, seated: true }]] as [string, Reach][])
        for (const near of [false, true]) await t.test(`${name}: ${what}, ${near ? 'a Soul near' : 'nobody near'}`, () => {
          for (const phase of [8, 36]) {
            const life = new WorldIdleLife(), side = r.hand === 1 ? 'left' : 'right', moved: string[] = [], stepped: string[] = [];
            let since: number | undefined, last: Record<'left' | 'right', THREE.Vector3> | undefined, touched = 0;
            play(tpl, r, phase, (f) => {
              const d = afterIdleLife(f, life, (AT + f.ms * 1000) / 1e6 + phase, r, near), key = `${what}, ${near ? 'near' : 'alone'}`;
              since = d.handContact ? since ?? f.ms : undefined;
              if (since !== undefined && f.ms - since >= CONTACT_FADE * 1000) { touched++; most[key] = Math.max(most[key] ?? 0, d.moved[side].length()); if (d.moved[side].length() > 0.001) moved.push(`${(d.moved[side].length() * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms`); }
              if (last) for (const s of ['left', 'right'] as const) { const step = d.moved[s].distanceTo(last[s]); steps[key] = Math.max(steps[key] ?? 0, step); if (step > IDLE_STEP) stepped.push(`${s} ${(step * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms`); }
              last = d.moved;
            });
            assert(touched > 20, 'the world says the hand touches the place');
            assert.deepEqual([moved.length, moved[0], moved.at(-1)], [0, undefined, undefined], `${phase} s into the idle turns: the touching hand moved by idle life`);
            assert.deepEqual([stepped.length, stepped[0], stepped.at(-1)], [0, undefined, undefined], `${phase} s into the idle turns: idle life's part of a hand in one frame`);
          }
        });
    }
  } finally { setHumanGround(null); t.diagnostic(`the touching palm moved by idle life, most mm: ${JSON.stringify(Object.fromEntries(Object.entries(most).map(([k, v]) => [k, Math.round(v * 1000)])))}; its largest step in one frame, mm: ${JSON.stringify(Object.fromEntries(Object.entries(steps).map(([k, v]) => [k, Math.round(v * 1000)])))}`); }
});
/** #9659: speech over a take: when it starts and ends, ms from the world's moment. */
const SPEECH: [string, number, number][] = [['before the reach and through it', -1e9, 1e9], ['until just before the reach', -1e9, -450], ['until the hand is out', -1e9, 100], ['until after it', -1e9, 1500], ['from the moment on', 0, 1e9], ['for a tenth of a second', 1200, 1300]];
test('#9659: a body that starts or stops speaking moves its hands there, with a reach before, during or after it', async (t) => {
  setHumanGround(() => 0);
  let most = 0;
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const seated of [false, true]) for (const [when, from, to] of SPEECH) await t.test(`${name}, ${seated ? 'seated' : 'standing'}: speaks ${when}`, () => {
        for (const phase of [0, 5, 11, 17.5]) {
          const f = play(tpl, { mode: 'take', hand: 2, ahead: 450, aside: 100, ...(seated ? { seated: true as const } : {}) }, phase, ({ ms, body }) => body.setSpeaking(new Set(ms >= from && ms < to ? Object.keys(body.bones()) : [])), 2_000_000); // (it has long spoken when the reach begins, and a picture falls on that very moment)
          for (let i = 1; i < f.length; i++) for (const s of ['left', 'right'] as const) { const d = f[i].palm[s].distanceTo(f[i - 1].palm[s]); most = Math.max(most, d); assert.ok(d <= ONE_FRAME, `${phase} s: the ${s} hand goes ${d.toFixed(2)} m in one frame at ${f[i].ms.toFixed(0)} ms`); }
        }
      });
    }
  } finally { setHumanGround(null); t.diagnostic(`a hand in one frame: at most ${Math.round(most * 1000)} mm`); }
});
/** #9637: ten takes and four puts at the end of a walk: the hand, the way it walks up, and where the thing is. */
const ARRIVALS: Reach[] = [...([1, 2] as const).flatMap((hand) => [-80, -40, 0, 45, 100].map((walksIn) => ({ mode: 'take' as const, hand, walksIn, ahead: 420, aside: hand === 1 ? -120 : 150 }))),
  ...([1, 2] as const).flatMap((hand) => [-60, 60].map((walksIn) => ({ mode: 'put' as const, hand, walksIn, ahead: 420, aside: 0 })))];
test('#9637: at the end of a walk the thing changes hands when the hand is at it, and neither hand jumps', async (t) => {
  setHumanGround(() => 0);
  const far: number[] = [], turned: number[] = [], steps: number[] = [];
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const r of ARRIVALS) await t.test(`${name}: a ${r.mode} with the ${r.hand === 1 ? 'left' : 'right'} hand, walking up at ${r.walksIn} degrees`, () => {
        for (const phase of [0, 5, 17.5]) {
          const side = r.hand === 1 ? 'left' : 'right', grip = new THREE.Vector3(r.ahead! / 1000, 0.8, r.aside! / 1000), off: number[] = [], yaws: number[] = [];
          const f = play(tpl, r, phase, (x) => { off.push(x.palm[side].clone().add(x.root.position).distanceTo(grip)); yaws.push(-new THREE.Euler().setFromQuaternion(x.root.quaternion, 'YXZ').y); }), all = off.slice(-f.length), yaw = yaws.slice(-f.length);
          const i = f.findIndex((x, k) => k > 0 && x.holds !== f[k - 1].holds), face = Math.atan2(r.aside!, r.ahead!);
          assert.ok(i > 0 && Math.abs(f[i].ms) < 20, `the thing changes hands at the world's moment, not at ${f[i]?.ms.toFixed(0)} ms`);
          far.push(all[i]); turned.push(Math.abs(Math.atan2(Math.sin(yaw[i] - face), Math.cos(yaw[i] - face))));
          for (let k = 1; k < f.length; k++) for (const s of ['left', 'right'] as const) steps.push(f[k].palm[s].distanceTo(f[k - 1].palm[s]));
          assert.ok(all[i] < 0.03, `${phase} s: the hand is ${(all[i] * 1000).toFixed(0)} mm from the thing as it changes hands`);
          assert.ok(turned.at(-1)! < 2 * DEG, `${phase} s: the body is turned ${(turned.at(-1)! / DEG).toFixed(0)} degrees from the thing`);
          for (let k = 1; k < f.length; k++) for (const s of ['left', 'right'] as const) { const d = f[k].palm[s].distanceTo(f[k - 1].palm[s]); assert.ok(d <= ONE_FRAME, `${phase} s: the ${s} hand goes ${d.toFixed(2)} m in one frame at ${f[k].ms.toFixed(0)} ms`); }
        }
      });
    }
  } finally { setHumanGround(null); t.diagnostic(`as it changes hands, the hand from the thing: ${Math.round(Math.min(...far) * 1000)} to ${Math.round(Math.max(...far) * 1000)} mm; the body from facing it: at most ${Math.round(Math.max(...turned) / DEG)} degrees; a hand in one frame: at most ${Math.round(Math.max(...steps) * 1000)} mm`); }
});
/** #9637: what comes at once after such a take, and the farthest a hand then goes in one frame, m: none said for a second thing (one hand
 *  goes out at a time). The page's turn at its fastest (TURN_RATE, eased) is 22.5 degrees a tick, a palm at arm's length 0.12 m with it;
 *  a body that begins to sit drops 0.16 to 0.20 m for one frame whether it walked up or stood, so there: no farther than if it had stood. */
const ONE_TICK = 23 * DEG;
const AFTERWARDS: [string, Partial<Reach>, number][] = [['nothing', {}, ONE_FRAME], ...[100, 200, 500].flatMap((ms): [string, Partial<Reach>, number][] => [
  [`the world turns it to 90 degrees ${ms} ms later`, { turns: { after: ms * 1000, to: 90 } }, ONE_FRAME], [`the world turns it right round ${ms} ms later`, { turns: { after: ms * 1000, to: 180 } }, .13],
  [`it walks off ${ms} ms later`, { walk: ms * 1000, into: 420_000 }, ONE_FRAME], [`it walks off ${ms} ms later, all in one part`, { walk: ms * 1000 }, Infinity], // (the turn to the thing is then in no record)
  [`it sits down ${ms} ms later`, { sitsDown: ms * 1000 }, ONE_FRAME], [`it takes a second thing ${ms} ms later`, { then: { after: ms * 1000, ahead: -100, aside: 420 } }, ONE_FRAME]])];
/** From three sides; and a large body, and all of it on a floor that moves (there a body that walks off is not looked at: it counts as
 *  walking while it stands, as before, and nor are its hands). */
const ARRIVES: [string, Partial<Reach>][] = [['', { walksIn: -80 }], ['', { walksIn: 0 }], ['', { walksIn: 100 }], [', a large body', { walksIn: 100, size: 'large' }], [', on a floor that moves', { walksIn: 100, rides: 300 }]];
test('#9637: whatever comes right after a take at the end of a walk starts from the facing drawn, and turns the body no faster than the page turns', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, [number, number]> = {}, names = Object.keys(CHARACTER_WIRE), rigs = await Promise.all(names.map(template)); let n = 0;
  try {
    for (const [what, next, limit] of AFTERWARDS) for (const [who, how] of ARRIVES) {
      if (how.rides && next.walk) continue;
      const rig = n++ % rigs.length;
      await t.test(`${names[rig]}${who}: walking up at ${how.walksIn} degrees, ${what}`, () => {
        const r: Reach = { mode: 'take', hand: 1, ahead: 420, aside: -120, ...next, ...how }, yaws: number[] = [], off: number[] = [];
        const f = play(rigs[rig], r, 5, (x) => { yaws.push(-new THREE.Euler().setFromQuaternion(x.root.quaternion, 'YXZ').y); off.push(x.palm.left.clone().add(x.root.position).distanceTo(new THREE.Vector3(.42, .8, -.12 + alongAt(r, AT + x.ms * 1000)))); });
        const yaw = yaws.slice(-f.length), i = f.findIndex((x) => x.holds); let turn = 0, hand = 0;
        for (let k = 3; k < f.length; k++) turn = Math.max(turn, Math.abs(Math.atan2(Math.sin(yaw[k] - yaw[k - 3]), Math.cos(yaw[k] - yaw[k - 3])))); // three pictures are one tick
        const farthest = (f: Frame[]) => Math.max(...f.slice(1).flatMap((x, k) => (['left', 'right'] as const).map((s) => x.palm[s].distanceTo(f[k].palm[s]))));
        hand = farthest(f);
        const m = most[what] ??= [0, 0]; m[0] = Math.max(m[0], turn / DEG); if (!how.rides) m[1] = Math.max(m[1], hand * 1000);
        assert.ok(turn < ONE_TICK, `the body turns ${(turn / DEG).toFixed(0)} degrees in one tick`);
        if (limit !== Infinity) assert.ok(off.slice(-f.length)[i] < (how.rides ? .05 : .03), `the hand is ${(off.slice(-f.length)[i] * 1000).toFixed(0)} mm from the thing as it changes hands`);
        if (!how.rides) assert.ok(hand <= limit, `a hand goes ${hand.toFixed(2)} m in one frame`);
      });
    }
  } finally { setHumanGround(null); for (const [what, m] of Object.entries(most)) t.diagnostic(`as it changes: ${what}: ${m[0].toFixed(0)} degrees in a tick, a hand ${m[1].toFixed(0)} mm in a frame`); }
});
