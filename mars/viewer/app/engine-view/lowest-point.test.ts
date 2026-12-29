// #10666: a shoe's lowest point from fewer sums is the same point as when every vertex is worked out whole, on the
// production bodies: every activity the viewer knows, on a slope, a stair and a deck, seated, lying, with a load, and
// with every bone turned at random.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { HumanoidKit } from '../../../../apps/web/src/humanoid/compose.ts';
import { resolveLook } from '../../../../apps/web/src/humanoid/look.ts';
import { POSE_IDS } from './activity-poses.ts';
import { CLIP_BODY } from './clip-library.ts';
import { CHARACTER_WIRE } from './character-wire.ts';
import { templateFromGltf, type Template } from './people.ts';
import { HumanViews, lowestEach, lowestY, setHumanGround, type SampledHuman } from './humans.ts';
import { lowestOver } from './lowest-point.ts';

const media = fileURLToPath(new URL('../../public/modular/', import.meta.url)), rigDir = process.env.HUMAN_RIG_DIR ?? media + 'environment';
const bytes = async (file: string) => { const b = await readFile(file); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; };
const stock = async (name: keyof typeof CHARACTER_WIRE) => {
  const loader = new GLTFLoader(); loader.register(() => ({ name: 'plain', loadMaterial: async () => new THREE.MeshStandardMaterial() }) as never);
  const load = async (file: string) => loader.parseAsync(await bytes(`${rigDir}/${file}`), ''), mesh = await load(CHARACTER_WIRE[name].mesh);
  mesh.animations = (await load(CHARACTER_WIRE[name].clips)).animations; return templateFromGltf(name, mesh);
};
const kit = new HumanoidKit(new GLTFLoader(), 'humanoid/', (url) => bytes(media + url));
const look = (frame: 'masc' | 'fem', wear: string) => kit.template(resolveLook({ frame, preset: 'none', bottom: wear, shoes: wear } as never));

/** The deck of a build scene; a stair; a slope of 14 degrees, along which a body stands on steps of the ground's height. */
const DECK = .374, SLOPE = .25, slope = (x: number) => x * SLOPE;
const stair = { id: 'stair', kind: 'stairs', usable: true, width: 1.2, path: [[0, 0, 0], [.4, .18, 0], [.66, .36, 0], [.92, .54, 0], [1.18, .72, 0], [1.6, .72, 0]] };
type Part = Parameters<typeof lowestY>[0];
type Seen = { rig: { holder: THREE.Object3D }; surf: { foot: Map<number, NonNullable<Part>>; leg: Map<number, NonNullable<Part>>; hand: Map<number, NonNullable<Part>> } };
const random = (seed: number) => () => { seed = Math.imul(seed ^ seed >>> 15, 2246822519) + 0x9e3779b9 | 0; return ((seed ^ seed >>> 13) >>> 0) / 2 ** 32; };

async function sameOn(t: Template, poses: number) {
  const v = new HumanViews(), id = 'body'; v.setTemplates([t]); v.setBodyTemplates(new Map([[t.name, t]])); let looked = 0, most = 0;
  const seen = () => (v as unknown as { views: Map<string, Seen> }).views.get(id)!;
  const same = (what: string) => {
    for (const part of ['foot', 'leg', 'hand'] as const) for (const [side, refs] of seen().surf[part]) {
      const whole = Math.min(...refs.map(lowestEach)), low = lowestY(refs), off = Math.abs(whole - low);
      assert.ok(Number.isFinite(whole) && off < 1e-9, `${t.name} ${what} ${part} ${side}: ${low} for ${whole}`); looked++; most = Math.max(most, off);
    }
  };
  const draw = (what: string, person: Partial<SampledHuman>, time = 20) => { v.setFrame([{ id, bodyModel: t.name, p: [0, 0, 0], yaw: .4, walk: 0, walkDist: 0, activity: 'idle', activityAge: 5, ...person }], time); v.render(1); same(what); };
  const steps = [0, .3, .6, .9];
  try {
    setHumanGround(() => 0);
    for (const activity of new Set(['idle', 'climb', 'sit-down', 'stand-up', 'sleep', ...POSE_IDS, ...CLIP_BODY])) for (const s of [.1, 1.3]) draw(activity, { activity, activityAge: s }, 20 + s);
    for (const activity of ['sit', 'read', 'eat', 'wave', 'play-piano']) draw(`${activity} on a seat`, { activity, baseActivity: 'sit', seatHeight: .45 });
    for (const s of steps) for (const speed of [1.2, 3.5]) draw(`going at ${speed}`, { activity: 'walk', walk: 1, walkDist: s, speed }, 30 + s);
    const hands = { left: [.35, .9, -.2] as [number, number, number], right: [.35, .9, .2] as [number, number, number] };
    for (const s of steps) { draw('carrying, on the way', { activity: 'walk', walk: 1, walkDist: s, speed: .8, yaw: 0, hands, carryWeight: 1 }, 40 + s); draw('taking up a load', { yaw: 0, hands: { left: [.4, .15 + s / 2, -.2], right: [.4, .15 + s / 2, .2] }, carryWeight: s }, 41 + s); }
    setHumanGround(slope);
    for (const s of steps) for (const yaw of [0, 1.6, 3.1]) { draw('up a slope', { activity: 'walk', walk: 1, walkDist: s, speed: 1.2, yaw, p: [2 + s, slope(2 + s), 0] }, 50 + s); draw('standing on a slope', { yaw, p: [2 + s, slope(2 + s), 0] }, 51 + s); }
    setHumanGround((x) => x > 0 ? DECK : 0);
    for (const s of steps) { draw('on a deck', { p: [s, DECK, 0] }, 60 + s); draw('over the edge of a deck', { activity: 'walk', walk: 1, walkDist: s, speed: 1, p: [s / 4 - .1, DECK, 0], hands: { left: [.35 + s / 4, 1.27, -.2], right: [.35 + s / 4, 1.27, .2] }, carryWeight: 1, yaw: 0 }, 61 + s); }
    setHumanGround(() => 0); v.setStairs([stair] as never);
    for (let k = 0; k <= 12; k++) { const x = .2 + k * .1, y = Math.min(.72, Math.max(0, Math.floor((x - .27) / .26 + 1) * .18)); draw('on a stair', { activity: 'walk', walk: 1, walkDist: x, speed: .6, p: [x, y, 0], yaw: 0 }, 70 + k / 10); }
    // any pose at all: every bone turned, the body somewhere far out in a world
    const next = random(7), holder = seen().rig.holder;
    for (let k = 0; k < poses; k++) {
      holder.position.set(400 * next() - 200, 40 * next(), 400 * next() - 200); holder.rotation.set(next() * 6, next() * 6, next() * 6);
      holder.traverse((o) => { if ((o as THREE.Bone).isBone) o.quaternion.set(next() - .5, next() - .5, next() - .5, next() + .2).normalize(); });
      holder.updateMatrixWorld(true); same(`random pose ${k}`);
    }
    return { looked, most };
  } finally { v.clear(); setHumanGround(null); }
}

test('the lowest point is the same as with every vertex worked out whole', async (ctx) => {
  const bodies = [...await Promise.all((['casual', 'punk', 'woman'] as const).map(stock)), await look('masc', 'worker'), await look('fem', 'woman-witch')];
  for (const t of bodies) { const { looked, most } = await sameOn(t, 100); ctx.diagnostic(`${t.name}: ${looked} compared, at most ${most} m apart`); assert.ok(looked > 1000); }
});

test('a point that is moved in the shape is read anew', async () => {
  const t = await stock('woman'), v = new HumanViews(); v.setTemplates([t]); setHumanGround(() => 0);
  try {
    v.setFrame([{ id: 'body', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity: 'idle' }], 1); v.render(1);
    const refs = (v as unknown as { views: Map<string, Seen> }).views.get('body')!.surf.foot.get(1)!, before = lowestY(refs), at = refs[0].mesh.geometry.attributes.position as THREE.BufferAttribute;
    for (const i of refs[0].idx) at.setXYZ(i, at.getX(i) * 1.5, at.getY(i) * 1.5, at.getZ(i) * 1.5); at.needsUpdate = true;
    const after = lowestY(refs); assert.ok(Math.abs(after - before) > .001); assert.ok(Math.abs(after - Math.min(...refs.map(lowestEach))) < 1e-9);
  } finally { v.clear(); setHumanGround(null); }
});

test('the least height over uneven ground is the same as with every point worked out whole, and few of them are asked about', async () => {
  const t = await stock('woman'), v = new HumanViews(); v.setTemplates([t]); setHumanGround(() => 0);
  try {
    v.setFrame([{ id: 'body', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity: 'idle' }], 1); v.render(1);
    const { surf, rig: { holder } } = (v as unknown as { views: Map<string, Seen> }).views.get('body')!, next = random(11), p = new THREE.Vector3(); let asked = 0, points = 0;
    for (let k = 0; k < 60; k++) {
      holder.position.set(next() * 40, next() * 4, next() * 40); holder.rotation.y = next() * 6;
      holder.traverse((o) => { if ((o as THREE.Bone).isBone) o.quaternion.set(next() * .4 - .2, next() * .4 - .2, next() * .4 - .2, 1).normalize(); }); holder.updateMatrixWorld(true);
      const floor = holder.position.y + next() * .1, bears = (x: number, z: number) => floor + .06 * (1 + Math.sin(x * 40) * Math.cos(z * 30));
      for (const r of surf.foot.get(1)!) {
        let whole = Infinity; for (const i of r.idx) { r.mesh.getVertexPosition(i, p).applyMatrix4(r.mesh.matrixWorld); whole = Math.min(whole, p.y - bears(p.x, p.z)); }
        points += r.idx.length; const low = lowestOver(r.mesh, r.idx, floor, .12, (x, z) => { asked++; return bears(x, z); }); assert.ok(Math.abs(low - whole) < 1e-9, `${low} ${whole}`);
      }
    }
    assert.ok(asked < points / 3, `${asked} of ${points}`);
  } finally { v.clear(); setHumanGround(null); }
});
