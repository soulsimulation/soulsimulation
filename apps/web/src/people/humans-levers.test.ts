// #11068: bodies of every size at a boat's oars. HUMAN_RIG_DIR names the bodies' folder where the checkout has none.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { CHARACTER_WIRE } from './character-wire.ts';
import { templateFromGltf, type Template } from './people.ts';
import { HumanViews, setHumanGround, type SampledHuman } from './humans.ts';
import { leverHands, type Levers } from './levers.ts';

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: 'casual' | 'punk' | 'woman', height: number): Promise<Template> {
  const wire = CHARACTER_WIRE[name], load = async (file: string) => { const b = await readFile(rigDir + '/' + file); return new GLTFLoader().parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const mesh = await load(wire.mesh); mesh.animations = (await load(wire.clips)).animations;
  mesh.scene.userData.humanoid = { look: { height } };
  return templateFromGltf(name, mesh);
}
// the rowing boat's oars and its rower's seat, as its entry has them (content/kinds/vehicles/rowing_boat.json)
const SEAT = .39, entry = JSON.parse(await readFile(new URL('../../../../content/kinds/vehicles/rowing_boat.json', import.meta.url), 'utf8')), S = 1e6, T = 1_798_000_000 * S;
const m = (a: number[]) => a.map((x) => x / 1000) as unknown as [number, number, number], pivots = [...new Set((entry.looks.shape.shapes as { role?: string; pivot?: number[] }[]).filter((s) => s.role === 'lever').map((s) => JSON.stringify(s.pivot)))].map((s) => JSON.parse(s) as number[]);
const boat: Levers = { at: [[m(pivots[0]), m(entry.points.oar_left.at_mm)], [m(pivots[1]), m(entry.points.oar_right.at_mm)]], seat: [0, 0, entry.slots.oars.at_mm[2] / 1000, (entry.slots.oars.yaw_mdeg ?? 0) / 180_000 * Math.PI] };
const rower = (us: number, stop?: number): SampledHuman => {
  const p: [number, number, number] = [0, 0, 0], yaw = Math.PI / 2;
  return { id: 'rower', p, yaw, walk: 0, walkDist: 0, activity: 'sit', baseActivity: 'sit', seatHeight: SEAT, activityAge: 9, ...leverHands({ levers: { ...boat, pulls: { from: T, ...(stop === undefined ? {} : { to: stop }) } } }, us, p, yaw, new Map()) };
};

test('#11068: a rower of any body and size has both hands on the oars the whole stroke, and comes to them and leaves them without a jump', async (t) => {
  setHumanGround(() => 0);
  try { for (const [name, height] of [['casual', 1.45], ['casual', 1.75], ['casual', 2], ['punk', 1.75], ['woman', 1.75], ['woman', 1.45]] as const) {
    const views = new HumanViews(); views.setTemplates([await template(name, height)]);
    try {
      let off = 0, step = 0, when = 0, was: THREE.Vector3[] | null = null, near = 9, far = 0, taking = 0, before = 9;
      const stop = T + 6 * S;
      for (let s = -.5; s < 8.5; s += 1 / 60) {
        const us = T + s * S, f = rower(us, s > 6 ? stop : undefined);
        views.setFrame([f], 9 + s); views.render(1); const arms = views.bones('rower').rower.arms, now = arms.map((a) => new THREE.Vector3(...a.palm));
        if (was) now.forEach((p, i) => { const d = p.distanceTo(was![i]); if (d > step) { step = d; when = s; } }); was = now;
        if (s > .9 && s < 2 || s > 6.05 && s < 7) for (const a of arms) taking = Math.max(taking, a.err ?? 9);
        if (s > .9 && s < 7) for (const p of now) before = Math.min(before, p.z); // it faces +z
        if (s > 2 && s < 6) for (const a of arms) { off = Math.max(off, a.err ?? 9); near = Math.min(near, a.ratio ?? 0); far = Math.max(far, a.ratio ?? 9); }
      }
      t.diagnostic(`${name}, ${height} m: a palm at most ${(off * 1000).toFixed(0)} mm from its grip (${(taking * 1000).toFixed(0)} as the oars go out and in), ${(step * 1000).toFixed(0)} mm a frame at most (at ${when.toFixed(2)} s), arm out ${(near * 100).toFixed(0)} to ${(far * 100).toFixed(0)} % of its length, the hands ${(before * 1000).toFixed(0)} mm before the body at least`); 
      assert.ok(off < .003 && taking < (height < 1.7 ? .1 : .003), `${name}, ${height}: ${off}, ${taking}`); assert.ok(near > .3 && far < 1, `${name}, ${height}: arm out ${near} to ${far}`); assert.ok(step < .06, `${name}, ${height}: a jump of ${step}`);
      assert.ok(before > .18, `${name}, ${height}: a hand ${before} m before the body, not behind it or in it`);
    } finally { views.clear(); }
  } } finally { setHumanGround(null); }
});
