// #6499: how a body goes down to a load, comes up with it and up again after it, on the production rigs. In the film of the
// four builders everybody folded onto one knee, the head at the ground, for a tenth of a second at every pick-up.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { CHARACTER_WIRE } from './character-wire.ts';
import { templateFromGltf } from './people.ts';
import { HumanViews, setHumanGround, type SampledHuman } from './humans.ts';
import { CarriedParts, bundledEntries } from '../../../../apps/web/src/v2-engine/take-parts.ts';
import { carryPageAt } from '../../../../apps/web/src/v2-engine/carry-page.ts';
import { stoopsOf } from './stoop.ts';
import type { PartRec } from '../../../../apps/web/src/v2-engine/source/source.ts';

const dir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public/modular/environment/', import.meta.url));
type P = [number, number, number];
async function template(name: 'woman' | 'casual') {
  const load = async (file: string) => { const b = await readFile(dir + '/' + file); return new GLTFLoader().parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const mesh = await load(CHARACTER_WIRE[name].mesh); mesh.animations = (await load(CHARACTER_WIRE[name].clips)).animations;
  return templateFromGltf(name, mesh);
}
type View = { legs: { upper: THREE.Object3D; foot: THREE.Object3D }[]; cur: { pose: { kneel: number; bend: number } } };
/** One body of each rig, and what is measured on it: hips' height, feet, a knee on the floor, how far each palm is from its point. */
async function eachRig(run: (model: string, draw: (person: Partial<SampledHuman>, time: number) => { hips: number; feet: P[]; kneel: number; bend: number; gap: number; gaps: number[]; palms: P[] }) => void) {
  setHumanGround(() => 0);
  try {
    for (const model of ['woman', 'casual'] as const) {
      const t = await template(model), v = new HumanViews();
      v.setTemplates([t]); v.setBodyTemplates(new Map([[model, t]]));
      run(model, (person, time) => {
        v.setFrame([{ id: 'body', bodyModel: model, p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity: 'idle', restAge: 10, ...person } as SampledHuman], time);
        v.render(1);
        const view = (v as unknown as { views: Map<string, View> }).views.get('body')!, at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3());
        const gaps = (['left', 'right'] as const).map((side) => { const q = person.hands?.[side], p = new THREE.Vector3(); return q && v.palmOf('body', side, p) ? p.distanceTo(new THREE.Vector3(...q)) : 0; });
        return { hips: at(view.legs[0].upper).y, feet: view.legs.map((l) => at(l.foot).toArray() as P), kneel: view.cur.pose.kneel, bend: view.cur.pose.bend, gap: Math.max(...gaps), gaps, palms: (['left', 'right'] as const).map((side) => { const p = new THREE.Vector3(); v.palmOf('body', side, p); return p.toArray() as P; }) };
      });
      v.clear();
    }
  } finally { setHumanGround(null); }
}
const apart = (a: P[], b: P[]) => Math.max(...a.map((p, i) => Math.hypot(...p.map((x, k) => x - b[i][k]))));

// where the world puts the hands: on a beam's end one behind the other, on a wide load side by side
const HOLDS: Record<string, (y: number) => { left: P; right: P }> = {
  beam: (y) => ({ left: [0.34, y, 0], right: [0.54, y, 0] }),
  wide: (y) => ({ left: [0.35, y, -0.3], right: [0.35, y, 0.3] }),
};
test('a body rises with the load in its hands: no knee on the floor, no drop on the way up, and upright with it at the waist', async (ctx) => {
  await eachRig((model, draw) => {
    const stood = draw({}, 90);
    for (const [name, hold] of Object.entries(HOLDS)) {
      let last = -Infinity, back = 0, step = 0, gap = 0, feet = 0, kneel = 0, top = 0;
      for (let k = 0; k <= 60; k++) { // 1 m/s, as the world lifts
        const f = draw({ hands: hold(0.05 + k / 60), carryWeight: 1 }, 100 + k / 60);
        if (k) { back = Math.max(back, last - f.hips); step = Math.max(step, f.hips - last); }
        last = top = f.hips; gap = Math.max(gap, f.gap); feet = Math.max(feet, apart(f.feet, stood.feet)); kneel = Math.max(kneel, f.kneel);
      }
      ctx.diagnostic(JSON.stringify({ model, name, back, step, gap, feet, kneel, bentAtWaist: stood.hips - top }));
      assert.equal(kneel, 0, `${model}, ${name}: on one knee`);
      assert(back <= 0.002, `${model}, ${name}: the hips went ${back.toFixed(3)} m down while the load rose`);
      assert(step <= 0.04, `${model}, ${name}: the hips jumped ${step.toFixed(3)} m between two pictures`);
      assert(gap <= 0.01, `${model}, ${name}: a palm ${gap.toFixed(3)} m from its point`);
      assert(feet <= 0.01, `${model}, ${name}: a foot moved ${feet.toFixed(3)} m`);
      assert(stood.hips - top <= 0.06, `${model}, ${name}: ${(stood.hips - top).toFixed(3)} m down with the load at 1.05 m`);
    }
  });
});

test('a body goes down to a load and up from it no faster than it would fall, its hands on it for the whole hold', async (ctx) => {
  const Q = 2 ** 30, T = 100e6, END = T + 1e6, y = 0.05;
  const parts = new CarriedParts({ apply: () => {} } as never, bundledEntries({ load: { kind: 'fixture:load', points: { g: { at_mm: [440, 50, 0] } }, geometry: { bounds_mm: [1000, 100, 100] } } } as never));
  const n = (id: string, parent: string | null) => ({ id, parent, kind: 'fixture:load', slot: null, pos: [0, 0, 0] as P, rot: [Q, 0, 0, 0] as [number, number, number, number], at: null });
  parts.receive({ t: 'snapshot', s: { nodes: [n('ground', null), n('crew', 'ground'), n('load', 'ground'), { ...n('native', 'ground'), kind: 'souls:body' }], removed: [] } } as never);
  const members = [{ body: 'native', role: 'souls:front', soul: 's', link: 'l', intent: 'i' }], points = HOLDS.beam(y);
  const grips = (phase: string, sinceUs: number) => ({ crew: 'crew', load: 'load', phase, sinceUs, holds: [{ body: 'native', grip: 'point:g', gripUm: [440000, 50000, 0] as P, handsUm: [points.left, points.right].map((p) => p.map((x) => Math.round(x * 1e6))) as [P, P] }] });
  // a live stream: half a second a part, so that the page knows of the hold 0.6 s before it draws it
  const part = (number: number, from: number, carryChanges: unknown[]) => parts.receive({ t: 'part', p: { number, from, to: from + 5e5, nodes: [], removed: [], samples: [], hash: true, carryChanges } as unknown as PartRec });
  part(1, T - 5e5, [{ at: T, node: 'crew', members }, { at: T, node: 'crew', grips: grips('souls:carry', T) }]);
  part(2, T, []); part(3, T + 5e5, [{ at: END, node: 'crew', grips: grips('souls:released', END) }]);
  await eachRig((model, draw) => {
    const at = (us: number) => {
      const f = carryPageAt(us, new Map([['native', 'body']]), parts)!, b = f.bodies.body, stoop = stoopsOf(f.bodies).get('body');
      assert.deepEqual(f.errors, []);
      return draw({ ...(b?.weight ? { hands: b.hands, carryWeight: b.weight } : {}), ...(stoop ? { stoop } : {}) }, us / 1e6);
    };
    const stood = at(T - 1e6);
    for (const [way, from, to] of [['down', T - 8e5, T], ['up', END, END + 8e5]] as const) {
      let fastest = 0, last = at(from), feet = 0, hand = 0;
      for (let us = from + 1e6 / 60; us <= to + 1; us += 1e6 / 60) { const f = at(Math.round(us)); fastest = Math.max(fastest, Math.abs(f.hips - last.hips) * 60); feet = Math.max(feet, apart(f.feet, stood.feet)); hand = Math.max(hand, apart(f.palms, last.palms)); last = f; }
      ctx.diagnostic(JSON.stringify({ model, way, fastest, feet, hand }));
      assert(fastest <= 1.6, `${model}, ${way}: the hips move at ${fastest.toFixed(1)} m/s`);
      assert(feet <= 0.01, `${model}, ${way}: a foot moved ${feet.toFixed(3)} m`);
      // #9684: 0.29 before: from where it hung in the crouch the arm began again where it hangs on an upright body
      assert(hand <= 0.12, `${model}, ${way}: a hand goes ${hand.toFixed(2)} m in one picture`);
    }
    for (const us of [T, T + 5e5, END - 1]) assert(at(us).gap <= 0.01, `${model}: a palm off the load it holds`);
    assert(at(T).hips < stood.hips - 0.3, `${model}: down at the load when the hold begins`);
    const after = at(END + 8e5).hips - stood.hips; ctx.diagnostic(JSON.stringify({ model, after }));
    assert(Math.abs(after) <= 0.01, `${model}: upright again after it, but for the breathing of a body at rest`);
    const once = at(T - 3e5).hips; at(T + 5e5); assert(Math.abs(at(T - 3e5).hips - once) < 1e-6, `${model}: the same moment looks the same again`);
  });
});

// Where the world puts the hands of whoever walks a low beam in: 1.1 m up, the far one 0.7 m ahead.
test('a body that walks with a beam before its chest leans no more than its arms need, and both hands stay on it', async (ctx) => {
  await eachRig((model, draw) => {
    let bend = 0, gap = 0;
    for (let k = 0; k < 150; k++) {
      const x = 0.5 * k / 60, hands = { left: [x + 0.56, 1.1, -0.06], right: [x + 0.7, 1.1, 0.09] } as { left: P; right: P };
      const f = draw({ p: [x, 0, 0], hands, carryWeight: 1, walk: 1, walkDist: x, speed: 0.5, activity: 'walk', restAge: 0 }, 500 + k / 60);
      if (k < 60) continue; // the change from standing to walking
      bend = Math.max(bend, f.bend * 180 / Math.PI); gap = Math.max(gap, f.gap);
    }
    ctx.diagnostic(JSON.stringify({ model, bend, gap }));
    const most = model === 'woman' ? 32 : 25; // her arms are the shorter ones
    assert(bend <= most, `${model}: bent ${bend.toFixed(0)} degrees over the beam`);
    assert(gap <= 0.03, `${model}: a palm ${gap.toFixed(3)} m from the beam`);
  });
});

// Where the world puts the hands of whoever walks a floor sheet in over the beams, 1.99 m up, or a joist, 1.9 m.
test('a body that holds a load above its head has both hands at it, standing and walking', async (ctx) => {
  const wrong: string[] = [];
  await eachRig((model, draw) => {
    for (const [name, y] of [['joist', 1.94], ['sheet', 2]] as const) for (const way of ['stands', 'walks'] as const) {
      let left = 0, right = 0, least = 9;
      for (let k = 0; k < 120; k++) {
        const x = way === 'walks' ? 0.4 * k / 60 : 0, // as fast as the world walks a part in
          hands = { left: [x + 0.25, y, 0], right: [x + 0.45, y, 0] } as { left: P; right: P };
        const f = draw({ p: [x, 0, 0], hands, carryWeight: 1, ...(way === 'walks' ? { walk: 1, walkDist: x, speed: 0.4, activity: 'walk', restAge: 0 } : {}) }, 300 + k / 60);
        if (k < 30) continue; // the change from standing to walking
        left = Math.max(left, f.gaps[0]); right = Math.max(right, f.gaps[1]); least = Math.min(least, f.gaps[1]);
      }
      ctx.diagnostic(JSON.stringify({ model, name, way, near: left, far: right, sways: right - least }));
      if (way === 'stands') { // it lets go: the heels come down with the arms, not at once
        const hands = { left: [0.25, y, 0], right: [0.45, y, 0] } as { left: P; right: P };
        let last = draw({ hands, carryWeight: 1 }, 302).hips, drop = 0;
        for (let k = 0; k <= 24; k++) {
          const after = k / 60, w = Math.max(0, 1 - after / 0.3), now = draw({ ...(w ? { hands, carryWeight: w } : {}), stoop: { up: { hands, at: { p: [0, 0, 0], yaw: 0 }, after } } }, 302 + after).hips;
          drop = Math.max(drop, last - now); last = now;
        }
        if (drop > 0.012) wrong.push(`${model} lets go of a ${name}: the hips drop ${drop.toFixed(3)} m between two pictures`);
      }
      if (left > 0.04) wrong.push(`${model} ${way} under a ${name}: the near palm ${left.toFixed(3)} m from its point`);
      if (right > 0.14) wrong.push(`${model} ${way} under a ${name}: the far palm ${right.toFixed(3)} m from its point, beyond an arm's length`);
      if (right - least > 0.08) wrong.push( // its shoulder goes up and down with the steps
        `${model} ${way} under a ${name}: the far palm swings by ${(right - least).toFixed(3)} m`);
    }
  });
  assert.deepEqual(wrong, []);
});

test('a hand that only reaches for a thing far beyond its arm still hangs: only a hand the world has on a load is held out to it', async () => {
  await eachRig((model, draw) => {
    const hands = { left: [0.25, 2.1, 0], right: [0.45, 2.1, 0] } as { left: P; right: P };
    const far = (person: Partial<SampledHuman>) => { let g = 0; for (let k = 0; k < 60; k++) g = draw({ hands, ...person }, 400 + k / 60).gaps[1]; return g; };
    const reaches = far({}), holds = far({ carryWeight: 1 });
    assert(reaches > 0.5, `${model}: the far hand of a reach ${reaches.toFixed(3)} m from its point`);
    assert(holds < 0.25, `${model}: the far hand of a hold ${holds.toFixed(3)} m from its point`);
  });
});
