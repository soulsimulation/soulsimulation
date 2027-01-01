// #12068: the partner dance on bodies of every height, as far apart as its entry stands them: nobody dances on their partner's feet, and every arm reaches the
// joined hands bent. Drawn as the page draws it (HumanViews.setFrame → render) from the third second of a dance on, eighteen seconds, twenty pictures a second.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { HumanViews, type SampledHuman } from '../src/people/humans.ts';
import * as facingHold from '../src/people/facing-hold.ts';
import { HumanoidKit } from '../src/humanoid/compose.ts';

const root = new URL('../../../', import.meta.url), content = (file: string) => JSON.parse(readFileSync(new URL('content/' + file, root), 'utf8'));
const entry = content('kinds/together/partner_dance.json').roles.other, APART = entry.places.row_mm / 1000, DT = .05, SINCE = 400;
const files = new URL('apps/web/public-assets/modular/humanoid/', root);
const kit = new HumanoidKit(new GLTFLoader(), '/', async (url) => { const b = readFileSync(new URL(url.slice(1), files)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
type P = [x: number, z: number];
type Drawn = { arms: { side: string; palm: number[]; shoulder: number[]; len: number }[] };

/** The outline of `points`, seen from above. */
function outline(points: P[]): P[] {
  const a = [...points].sort((p, q) => p[0] - q[0] || p[1] - q[1]), left = (o: P, p: P, q: P) => (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0]);
  const half = (l: P[]) => { const h: P[] = []; for (const q of l) { while (h.length > 1 && left(h[h.length - 2], h[h.length - 1], q) <= 0) h.pop(); h.push(q); } h.pop(); return h; };
  return [...half(a), ...half(a.reverse())];
}
/** How far outline `q` would have to go along +x to be clear of `p`, m: less than 0 where it is, by that much. */
function into(p: P[], q: P[]): number {
  const across = (h: P[], z: number) => { let least = Infinity, most = -Infinity; h.forEach((a, i) => { const b = h[(i + 1) % h.length]; if ((a[1] <= z) === (b[1] <= z)) return; const x = a[0] + (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]); least = Math.min(least, x); most = Math.max(most, x); }); return [least, most]; };
  const z = (f: (...n: number[]) => number, h: P[]) => f(...h.map((v) => v[1])), from = Math.max(z(Math.min, p), z(Math.min, q)), to = Math.min(z(Math.max, p), z(Math.max, q)); let most = -Infinity;
  if (to > from) for (let i = 1; i < 40; i++) { const at = from + (to - from) * i / 40; most = Math.max(most, across(p, at)[1] - across(q, at)[0]); }
  return most;
}
/** The points of each of a body's two shoes in the world, from the skin that goes with that foot. */
function shoes(body: THREE.Object3D): THREE.Vector3[][] {
  const out: Record<string, THREE.Vector3[]> = { FootL: [], FootR: [] };
  body.traverse((o) => { const m = o as THREE.SkinnedMesh; if (!m.isSkinnedMesh || !m.visible) return;
    const { skinIndex: bone, skinWeight: weight } = m.geometry.attributes, of = m.userData.shoe ??= Array.from({ length: bone.count }, (_, i) => { let k = 0; for (let c = 1; c < 4; c++) if (weight.getComponent(i, c) > weight.getComponent(i, k)) k = c; return m.skeleton.bones[bone.getComponent(i, k)]?.name; });
    of.forEach((name: string, i: number) => out[name]?.push(m.getVertexPosition(i, new THREE.Vector3()).applyMatrix4(m.matrixWorld))); });
  return Object.values(out);
}
/** Two of these heights and frames face to face `apart` from each other, hand in hand: how far a shoe is in one of the other's at the most, and an arm's longest reach. */
async function pair([a, b]: [number, number], frames: [string, string], apart: number, moves: boolean, seconds: number) {
  const bodies = await Promise.all([a, b].map((height, i) => kit.template({ preset: 'none', frame: frames[i], height } as never))), v = new HumanViews(); v.facingHold = facingHold; v.setTemplates([bodies[0]]); v.setBodyTemplates(new Map([['0', bodies[0]], ['1', bodies[1]]]));
  let toes = -Infinity, reach = 0; const palms: number[][] = [];
  for (let k = SINCE; k < SINCE + (2 + seconds) / DT; k++) {
    const at = (i: number): SampledHuman => ({ id: 'd' + i, bodyModel: '' + i, p: [i * apart, 0, 0], yaw: i * Math.PI, walk: 0, walkDist: 0, activity: moves ? 'dance' : 'idle', ...(moves ? { activityAge: (k - SINCE) * DT, prevActivity: 'idle', onBeat: 'dance' } : { restAge: 30 }), handHold: { with: 'd' + (1 - i), hand: i ? 'right' : 'left', since: SINCE, facing: true, ...(moves ? { moves } : {}) }, handGameTick: k, handGameDt: DT } as SampledHuman);
    v.setFrame([at(0), at(1)], k * DT); v.render(1); if (k < SINCE + 2 / DT) continue;
    const drawn = v.bones() as unknown as Record<string, Drawn>; ['left', 'right'].forEach((side, i) => { const arm = drawn['d' + i].arms.find((x) => x.side === side)!; reach = Math.max(reach, Math.hypot(...arm.palm.map((c, j) => c - arm.shoulder[j])) / arm.len); if (!i) palms.push(arm.palm); else palms.push(palms.pop()!.map((c, j) => (c + arm.palm[j]) / 2)); });
    const [one, other] = [0, 1].map((i) => shoes(v.group.getObjectByName('d' + i)!)); assert.ok([...one, ...other].every((s) => s.length > 20), 'both shoes of both');
    for (const p of one) for (const q of other) { // (a foot stepped over the other is not in it)
      const y = (f: (...n: number[]) => number, s: THREE.Vector3[]) => f(...s.map((c) => c.y)); if (Math.max(y(Math.min, p), y(Math.min, q)) >= Math.min(y(Math.max, p), y(Math.max, q))) continue;
      toes = Math.max(toes, into(outline(p.map((c) => [c.x, c.z])), outline(q.map((c) => [c.x, c.z])))); }
  }
  return { toes, reach, palms };
}

/** Clear of each other up to two of 1.90 m. Of two still taller, in the largest shoes there are, one is in the other's by this much at the most: the entry stands them
 *  no farther apart, for its move reaches no farther (below). */
const most = (heights: number[]) => { const both = heights[0] + heights[1]; return both > 3.9 ? .0255 : both > 3.8 ? .0085 : 0; };
for (const frames of [['masc', 'masc'], ['fem', 'fem'], ['fem', 'masc']] as [string, string][]) for (const heights of [[1.5, 1.5], [1.6, 1.6], [1.75, 1.75], [1.9, 1.9], [1.95, 1.95], [2, 1.5], [1.5, 2], [2, 1.75], [2, 1.95], [2, 2]] as [number, number][])
  test(`the feet of two who dance hand in hand, ${heights.join(' m and ')} m (${frames.join(', ')})`, async () => {
    const { toes, reach } = await pair(heights, frames, APART, true, 18), limit = most(heights);
    if (process.env.HG_DEBUG) console.log(frames.join(), heights.join(), 'toes', (toes * 100).toFixed(2), 'cm, reach', reach.toFixed(3));
    assert.ok(toes <= limit, `a shoe is ${(toes * 100).toFixed(2)} cm in the other's (at most ${(limit * 100).toFixed(2)})`);
    assert.ok(reach <= .95, `an arm reaches ${reach.toFixed(3)} of its length`);
  });

test('the two stand as far apart as the world lets them hold hands, each up to 1 cm off its place, and no farther', () => {
  const { reach_mm } = content(`moves/${entry.move}.json`);
  assert.ok(entry.places.row_mm + 2 * 10 < reach_mm, `${entry.places.row_mm} mm apart, and the move reaches ${reach_mm}: beyond it the world lets go, and at just as much a few µm of rounding are enough`);
});

test('two who only hold hands, face to face, hold them where they always did', async () => {
  const { palms } = await pair([1.75, 1.75], ['masc', 'fem'], .6, false, 1);
  for (const [x, y, z] of palms) assert.ok(Math.hypot(x - .3, y - 1.12, Math.abs(z) - .27) < .003, `the middle between the two palms at ${[x, y, z].map((c) => c.toFixed(3))}`);
});
