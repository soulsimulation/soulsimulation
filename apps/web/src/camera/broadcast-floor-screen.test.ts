// #10938: the whole of Broadcast (director, stage, and the page's own look at each picture) over the two tables of a card game and a chess game as a
// closed world recorded them, tables and chairs drawn. Before: the picture of several named their group as whom it shows, nobody by that name was found in
// it, and it was left after two seconds as one with nothing to see: 17 cuts in a minute, and whoever had the turn never shown.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { WorldBroadcast, openGroundScene } from './WorldBroadcast.ts';
import { FLOOR } from './floor-page.ts';
import { MIN_CUT } from './WorldDirector.ts';
import { speakingNow } from '../speech/dialogue-speaking.ts';
import type { Vec3 } from './planner/subject.ts';
import type { ActivityFloor } from './world-facts.ts';

Object.assign(globalThis, { window: globalThis, location: { search: '', pathname: '/', href: 'http://localhost/' }, Worker: class { addEventListener() {} postMessage() {} terminate() {} } });
const page = await import('./broadcast-page.ts');

/** Whom a table has round it, where (m) and which way they face. */
const round = (x: number, z: number, r: number, ids: string[]) => ids.map((id, i) => { const a = i * 2 * Math.PI / ids.length - Math.PI / 2; return [id, { p: [x + Math.cos(a) * r, 0, z + Math.sin(a) * r] as Vec3, yaw: a + Math.PI, activity: 'sit' }] as const; });
const CARDS = round(7, 7, .62, ['v2_n_0', 'v2_n_2', 'v2_n_4', 'v2_n_6']), CHESS = round(7.5, 11.5, .58, ['v2_n_8', 'v2_n_10']);
const frame = Object.fromEntries([...CARDS, ...CHESS, ['v2_n_12', { p: [-98, 0, 0] as Vec3, yaw: 0, activity: 'idle' }] as const]), ids = Object.keys(frame);
/** The turns of the recorded minute (s from its start). */
const TURNS: [number, number][] = [[0, 0], [9, 1], [31, 2], [36, 3], [46, 0], [56, 1]];
const node = (id: string) => id.slice(3).replace('_', '.');

/** Both tables with their chairs, and the ground. */
function drawn(): THREE.Object3D[] {
  const root = new THREE.Group(), box = (w: number, h: number, d: number, x: number, y: number, z: number) => { const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), new THREE.MeshBasicMaterial()); m.position.set(x, y, z); root.add(m); };
  box(300, .2, 300, 0, -.1, 0); box(.8, .05, .8, 7, .75, 7); box(.6, .05, .6, 7.5, .75, 11.5);
  for (const [, b] of [...CARDS, ...CHESS]) box(.4, .05, .4, b.p[0], .45, b.p[2]);
  root.updateMatrixWorld(true); return [root];
}

type Shot = { t: number; key: string; why: string; souls: string[] };
async function film(seed: number, seconds: number): Promise<Shot[]> {
  const real = performance.now, date = Date.now; let clock = 1000, stage: InstanceType<typeof page.BroadcastStage> | null = null;
  performance.now = () => clock * 1000; Date.now = () => 1.7e12 + clock * 1000;
  const b = new WorldBroadcast({ views: () => new Promise(() => {}), load: async () => ({ ...page, BroadcastStage: class extends page.BroadcastStage { constructor(...a: ConstructorParameters<typeof page.BroadcastStage>) { super(...a); stage = this; } } }) }, seed);
  for (let i = 0; !stage && i < 200; i++) await new Promise((r) => setTimeout(r, 5));
  assert.ok(stage, 'the planner\'s part loaded'); speakingNow.clear();
  const on = stage as InstanceType<typeof page.BroadcastStage>, facts = on.follow.world.facts; let t = 0;
  for (const id of ids) on.follow.world.nodeOf.set(id, node(id));
  await on.floorPart();
  const table = (who: string, of: readonly (readonly [string, unknown])[]) => ({ holders: [node(who)], started: true, members: of.map(([id]) => ({ body: node(id), role: 'player' })) }) satisfies ActivityFloor;
  facts.withFloor = () => ['cards', 'chess'];
  facts.floor = (id) => id === 'cards' ? table(CARDS[TURNS.filter((x) => x[0] <= t % 60).pop()![1]]![0], CARDS) : id === 'chess' ? table(CHESS[Math.floor(t / 20) % 2]![0], CHESS) : null;
  const records = Object.fromEntries(ids.map((id) => [id, { id, kind: 'human' }])) as never, scene = openGroundScene([-120, -60, 60, 60]), roots = drawn(), shots: Shot[] = [];
  try {
    for (let i = 0; i < seconds * 30; i++) {
      t = i / 30; clock = 1000 + t;
      const s = b.sample(frame as never, records, scene, 1000 + i, 1 / 30, 16 / 9, clock, 1 / 30, roots);
      const f = (b as unknown as { framing: { key: string; cut: boolean; beat?: string; souls: string[] } | null }).framing;
      if (s?.pose && f && (!shots.length || f.cut)) shots.push({ t, key: f.key, why: f.beat ?? '', souls: f.souls });
    }
  } finally { performance.now = real; Date.now = date; }
  return shots;
}

for (const seed of [1, 2, 3]) test(`two tables play, seed ${seed}: no picture of them is left before its time, and who has the turn is shown`, async () => {
  const shots = (await film(seed, 120)).filter((s) => s.t > 15), say = shots.map((s) => `${s.t.toFixed(1)} ${s.key} ${s.why} ${s.souls}`).join('\n');
  for (const s of shots) { assert.ok(s.key.startsWith('floor:'), say); assert.ok(s.souls.length && s.souls.every((id) => ids.includes(id)), `whom it shows are bodies of the page:\n${say}`); }
  assert.ok(shots.slice(1).every((s, i) => s.t - shots[i]!.t >= (s.key === shots[i]!.key ? FLOOR.cut : MIN_CUT) - .1), `none shorter than its time:\n${say}`);
  assert.ok(new Set(shots.filter((s) => s.souls.length === 1).map((s) => s.souls[0])).size >= 3, `the faces of those who have the turn:\n${say}`);
});
