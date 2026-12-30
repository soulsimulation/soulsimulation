// #12087: a thing that lies or stands still keeps its pose from one picture to the next, and every pose is the one that would be worked out afresh.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/settled-pose.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { RecordedCarry } from './recorded-carry.ts';
import { CarriedParts } from './take-parts.ts';
import { carryPageAt } from './carry-page.ts';
import type { NodeRec, PartRec, SampleRec } from './source/source.ts';

const Q = 2 ** 30, HALF = 500_000, PICTURE = 16_667;
type Rot = [number, number, number, number];
const turned = (a: number): Rot => [Math.cos(a / 2) * Q, 0, Math.sin(a / 2) * Q, 0];
const node = (id: string, parent: string | null, pos: NodeRec['pos'] = [0, 0, 0], extra: Partial<NodeRec> = {}): NodeRec => ({ id, parent, pos, kind: 'test:part', rot: turned(0), slot: null, at: null, ...extra });
const part = (from: number, extra: Partial<PartRec>): { t: 'part'; p: PartRec } => ({ t: 'part', p: { number: 1 + from / HALF, from, to: from + HALF, nodes: [], removed: [], samples: [], hash: true, ...extra } });
const slots: NodeRec['slots'] = [[1, 500, 200, 0], [2, -500, 200, 0]];
const start = () => ({ t: 'snapshot' as const, s: { removed: [], nodes: [node('ground', null), node('house', 'ground', [5e6, 0, 2e6], { rot: turned(0.4) }), node('wall', 'house', [1e6, 0, 0]), node('beam', 'wall', [0, 2e6, 0], { rot: turned(1.1) }),
  node('cart', 'ground', [2e6, 0, 0], { slots }), node('boat', 'ground', [-4e6, 0, 0], { slots }), node('crate', 'ground', [1e6, 0, 1e6]), node('sack', 'crate', [0, 6e5, 0]), node('crew', 'ground', [0, 0, 0], { slots })] } });

test('a thing that stays where it is has one pose, worked out once; one that moves has a new one for every picture', () => {
  const r = new RecordedCarry(); r.receive(start());
  const cart = (at: number, x: number): SampleRec => ['cart', 'ground', null, at, x, 0, 0, turned(x / 1e6)];
  r.receive(part(0, { samples: [cart(0, 2e6), cart(250_000, 2e6), cart(400_000, 3e6), ['boat', 'ground', null, 0, -4e6, 0, 0, turned(0)], ['boat', 'ground', null, 400_000, -4e6, 0, 0, turned(0)]] }));
  const beam = r.pose('beam', PICTURE)!, boat = r.pose('boat', PICTURE)!, still = r.pose('cart', PICTURE)!;
  for (let at = 2 * PICTURE; at < 250_000; at += PICTURE) { assert.equal(r.pose('beam', at), beam, 'a part of a building'); assert.equal(r.pose('boat', at), boat, 'told twice, and in the same place'); assert.equal(r.pose('cart', at), still, 'before it goes'); }
  assert.notDeepEqual(r.pose('cart', 300_000), still); assert.notDeepEqual(r.pose('cart', 320_000), r.pose('cart', 300_000));
  assert.equal(r.pose('cart', 320_000), r.pose('cart', 320_000), 'asked for twice in one picture');
  r.receive(part(HALF, { nodes: [node('house', 'ground', [6e6, 0, 2e6], { rot: turned(0.4) })] }));
  assert.equal(r.pose('beam', HALF - 1)!.p[0], beam.p[0]); assert.ok(Math.abs(r.pose('beam', 2 * HALF)!.p[0] - beam.p[0] - 1) < 1e-9, 'it goes with what it is built onto');
});

test('after a new snapshot nothing is known from before', () => {
  const r = new RecordedCarry(); r.receive(start()); assert.equal(r.pose('crate', PICTURE)!.p[0], 1);
  const again = start(); again.s.nodes.find((n) => n.id === 'crate')!.pos = [7e6, 0, 0]; r.receive(again); assert.equal(r.pose('crate', PICTURE)!.p[0], 7);
});

test('kept or worked out afresh, every pose is the same: things carried, stacked, on a cart and a boat, in frames that go away, forwards and looking back', () => {
  let seed = 7, asked = 0, kept = 0; const rnd = () => (seed = (Math.imul(seed, 1103515245) + 12345) >>> 0) / 2 ** 32, pick = <T>(l: readonly T[]) => l[Math.floor(rnd() * l.length)];
  for (let run = 0; run < 12; run++) {
    const a = new RecordedCarry(), b = new RecordedCarry(), forget = (b as unknown as { settled: Map<string, unknown> }).settled; a.receive(start()); b.receive(start());
    const ids = ['beam', 'wall', 'house', 'cart', 'boat', 'crate', 'sack', 'crew'], frames = ['ground', 'crew', 'cart', 'boat', 'crate'], parent = new Map<string, string | null>([...a.nodes].map(([id, n]) => [id, n.parent]));
    let last = new Map<string, object | null>();
    for (let k = 0; k < 90; k++) {
      const from = k * HALF, samples: SampleRec[] = [], nodes: NodeRec[] = [], removed: string[] = [], carryChanges: NonNullable<PartRec['carryChanges']> = [];
      for (const id of ['cart', 'boat', 'crew', 'crate']) if (parent.has(id) && rnd() < 0.5) { const goes = rnd() < 0.6, x = rnd() * 9e6, way = rnd() * 6, up = parent.get(id)!; for (let t = 0; t < HALF; t += 100_000) samples.push([id, up, up === 'ground' ? null : 1, from + t, goes ? x + t : x, 0, 0, turned(goes ? way + t / HALF : way)]); }
      for (const id of ['sack', 'crate']) if (rnd() < 0.25) { const to = pick(frames.filter((f) => f !== id && parent.has(f) && parent.get(f) !== id)), slot = to === 'ground' || to === 'crate' ? null : pick([1, 2]), pos: NodeRec['pos'] = [Math.round(rnd() * 1e6), 0, 0], rot = turned(rnd() * 6);
        nodes.push(node(id, to, pos, { slot, rot })); if (rnd() < 0.7) carryChanges.push({ at: from + Math.floor(rnd() * HALF), node: id, pose: { parent: to, slot, pos, rot } }); parent.set(id, to); }
      if (rnd() < 0.1) nodes.push(node('house', 'ground', [Math.round(rnd() * 9e6), 0, 0]));
      if (parent.has('crew') && rnd() < 0.15 && ![...parent.values()].includes('crew')) { removed.push('crew'); parent.delete('crew'); } else if (parent.has('crew') && rnd() < 0.1) { removed.push('crew'); parent.delete('crew'); for (const [id, up] of parent) if (up === 'crew') { const pos: NodeRec['pos'] = [3e6, 0, 0]; nodes.push(node(id, 'ground', pos)); carryChanges.push({ at: from + 200_000, node: id, pose: { parent: 'ground', slot: null, pos, rot: turned(0) } }); parent.set(id, 'ground'); } }
      else if (!parent.has('crew') && rnd() < 0.5) { nodes.push(node('crew', 'ground', [0, 0, 0], { slots })); parent.set('crew', 'ground'); }
      const p = part(from, { samples, nodes, removed, carryChanges }); a.receive(p); b.receive(p);
      const times = Array.from({ length: 30 }, (_, i) => from - 100_000 + i * PICTURE); if (k % 5 === 4) times.push(from - 20 * HALF, from - 20 * HALF + PICTURE, from - 70 * HALF, ...Array.from({ length: 6 }, () => Math.round(from - rnd() * 40 * HALF)));
      for (const at of times) { const now = new Map<string, object | null>(); for (const id of ids) { forget.clear(); const mine = a.pose(id, at); assert.deepEqual(mine, b.pose(id, at), `${id} at ${at} in run ${run}`); asked++; if (mine && last.get(id) === mine) kept++; now.set(id, mine); } last = now; }
    }
  }
  assert.ok(asked > 200_000 && kept > asked / 3, `${kept} of ${asked} kept`);
});

test('what a check of the page reads is worked out when it is asked for, and only then', () => {
  const parts = new CarriedParts({ apply: () => {} }); let made = 0; const records = parts.recorded, real = records.evidence.bind(records); records.evidence = (id, at) => { made++; return real(id, at); };
  parts.receive({ t: 'snapshot', s: { removed: [], nodes: [node('ground', null), node('crew', 'ground', [0, 0, 0], { crewMembers: [], carryGrips: { crew: 'crew', load: 'load', phase: 'souls:carry', sinceUs: 0, holds: [] } }), node('load', 'ground', [1e6, 0, 0])] } } as never);
  const page = carryPageAt(0, new Map(), parts)!; assert.equal(page.observations.length, 1); assert.equal(made, 0);
  assert.equal(page.evidence.load?.source, 'native-records'); const once = made; assert.ok(once > 0); assert.equal(page.evidence, page.evidence); assert.equal(made, once);
});
