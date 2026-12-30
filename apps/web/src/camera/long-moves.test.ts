// #12203: what opens or moves for a while is a short scene: which things, the picture of both, how often.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { goesUntil, longMoves, MovingNow, viewOfBoth, type Moving } from './long-moves.ts';
import { WorldFacts } from './world-facts.ts';
import { MIN_CUT, WorldDirector } from '../WorldDirector.ts';
import type { NodeRec, PartRec } from '../v2-engine/source/source.ts';

const entry = (name: string) => JSON.parse(readFileSync(new URL(`../../../../content/kinds/${name}.json`, import.meta.url), 'utf8')) as Parameters<typeof longMoves>[0];
const own = (over_us: number, what = 'rotate') => ({ state: { down: { n: 41 } }, looks: { table: [{ part: 'deck', field: 'down', do: what, axis: 'x', at: { true: 0, false: -80000 }, over_us }] } });

test('by the thing\'s own looks: a flag that goes up and a creator\'s drawbridge, not a gate, a lamp or a tint', () => {
  assert.deepEqual(longMoves(own(8e6)), [{ field: 41, secs: 8 }]); assert.deepEqual(longMoves(own(9e5)), []); assert.deepEqual(longMoves(own(8e6, 'tint')), []); assert.deepEqual(longMoves({}), []);
  assert.deepEqual(longMoves(entry('containers/field_gate')), []);
});
test('each is told once, from its moment on; what had begun before the first look is not', () => {
  const m = (at: number): Moving => ({ id: 'n' + at, at, secs: 8, place: [0, 0, 0], reach: 3, tall: 3 }), now = new MovingNow(), a = m(1e6), b = m(5e6);
  assert.deepEqual(now.due([a], 2e6), []); assert.deepEqual(now.due([a, b], 4e6), []); assert.deepEqual(now.due([a, b], 5e6), [b]); assert.deepEqual(now.due([a, b], 6e6), []);
});
test('the picture has both in it, from the side that is free; none is free: no picture', () => {
  const m = { place: [0, 0, 0] as const, reach: 3, tall: 4 }, soul = { p: [6, 0, 0], yaw: Math.PI }, half = Math.PI / 8, wide = Math.atan(Math.tan(half) * 16 / 9);
  for (const blocked of [0, 1]) { const v = viewOfBoth(m, soul, 16 / 9, (eye) => !blocked || eye[2] < 0)!; assert.ok(v); if (blocked) assert.ok(v.eye[2] < 0);
    const f = v.target.map((x, i) => x - v.eye[i]!), way = Math.atan2(f[2]!, f[0]!);
    for (const p of [[6, 1.5, 0], [0, 2, 0]]) { const d = Math.atan2(p[2]! - v.eye[2], p[0]! - v.eye[0]) - way; assert.ok(Math.abs(Math.atan2(Math.sin(d), Math.cos(d))) < wide, 'in the picture'); } }
  assert.equal(viewOfBoth(m, soul, 16 / 9, () => false), null);
  const phone = 9 / 19.5, near = viewOfBoth(m, { p: [3, 0, 0] }, phone, () => true); assert.equal(viewOfBoth(m, { p: [12, 0, 0] }, phone, () => true), null, 'too far apart for an upright phone: no picture, rather than one without them');
  if (near) { const f = near.target.map((x, i) => x - near.eye[i]!), way = Math.atan2(f[2]!, f[0]!); for (const p of [[3, 1.5, 0], [0, 2, 0]]) { const d = Math.atan2(p[2]! - near.eye[2], p[0]! - near.eye[0]) - way; assert.ok(Math.abs(Math.atan2(Math.sin(d), Math.cos(d))) < Math.atan(Math.tan(half) * phone)); } }
});
test('the director: one short scene, from its beginning; many in a minute are one; nothing in the middle of a line', () => {
  const run = (opens: (t: number) => object | undefined, saying = false, long = 300) => { const d = new WorldDirector(3, { cast: true }), out: { t: number; key: string }[] = [];
    for (let t = 0; t < long; t += .25) { const bodies = ['read', 'paint', 'build'].map((activity, i) => ({ id: 's' + i, p: [i * 25, 0, 0], activity, acts: true }));
      const c = d.choose({ bodies, speaking: new Map(), saying: saying ? new Map(bodies.map((b) => [b.id, 1000 + 100])) : new Map(), now: 1000 + t, landmarks: [{ id: 'v', label: 'v', p: [0, 20, 90], target: [0, 0, 60] }], opens: opens(t) } as unknown as Parameters<WorldDirector['choose']>[0]);
      if (c && out.at(-1)?.key !== c.key) out.push({ t, key: c.key }); }
    return out; };
  const open = (id: string, from: number, secs = 8) => ({ id: 'thing:' + id, label: 'thing', p: [0, 3, 9], target: [0, 1, 0], until: 1000 + from + goesUntil(secs), still: 1000 + from + secs }), at = (t: number, from: number, id = 'bridge', secs = 8) => (t >= from && t < from + goesUntil(secs) ? open(id, from, secs) : undefined);
  const one = run((t) => at(t, 100)), i = one.findIndex((x) => x.key === 'thing:bridge'); assert.ok(i > 0, JSON.stringify(one)); assert.ok(one[i]!.t - 100 <= 6 && one[i]!.t - one[i - 1]!.t >= MIN_CUT); const secs = one[i + 1]!.t - one[i]!.t; assert.ok(secs >= 6 && secs <= 9, `${secs} s`); assert.equal(one.filter((x) => x.key === 'thing:bridge').length, 1);
  const lift = run((t) => at(t, 100, 'lift', 20)), k = lift.findIndex((x) => x.key === 'thing:lift'), on = lift[k + 1]!.t - lift[k]!.t; assert.ok(on > 9 && on <= 15.25, `${on} s of one that moves for 20 s`);
  const many = run((t) => at(t, Math.floor(t / 6) * 6, 'n' + Math.floor(t / 6))).filter((x) => x.key.startsWith('thing:')); assert.ok(many.length >= 3 && many.length <= 5, String(many.length)); for (let k = 1; k < many.length; k++) assert.ok(many[k]!.t - many[k - 1]!.t >= 60);
  assert.equal(run((t) => at(t, Math.floor(t / 20) * 20), false, 400).filter((x) => x.key.startsWith('thing:')).length, 2, 'the same thing: not again for five minutes');
  assert.ok(run(() => undefined).every((x) => !x.key.startsWith('thing:')));
});
test('from the stream: the set of the field that moves the part, where the thing stands and how big it is; no other field, and nothing of the first look', () => {
  const Q = 2 ** 30, node = (id: string, kind: string, parent: string | null, extra: Partial<NodeRec> = {}): NodeRec => ({ id, kind, parent, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, ...extra });
  const part = (n: number, happened: PartRec['happened'] = []): PartRec => ({ number: n, from: n * 1e6, to: (n + 1) * 1e6, nodes: [], removed: [], samples: [], hash: true, happened }), f = new WorldFacts();
  f.snapshot({ removed: [], nodes: [node('ground', 'eden:ground@1', null), node('k', 'souls:kind@1', null, { defines: 'town:bridge@9', entry: new TextEncoder().encode(JSON.stringify({ kind: 'town:bridge', ...own(8e6) })) }), node('b', 'town:bridge@9', 'ground', { pos: [4_000_000, 0, 2_000_000] })] });
  f.part(part(1, [{ at: 1_200_000, node: 'b', field: 40, to: 1 }, { at: 1_300_000, node: 'ground', field: 41, to: 1 }])); assert.deepEqual(f.moving(), []);
  f.part(part(2, [{ at: 2_500_000, node: 'b', field: 41, to: 1 }])); assert.deepEqual(f.moving().map((m) => [m.id, m.at, m.secs, m.place]), [['b', 2_500_000, 8, [4, 0, 2]]]);
});
