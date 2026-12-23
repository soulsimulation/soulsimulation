// #9660: the page's 200 ms step (picture-hands.ts `wireHands`) looks again only at what has changed: it says what a page that
// looks at everything each time says, diff for diff and in the same order, through everything that makes the world new.
// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/step-cost.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import type { WorldModel } from '@souls/world-compiler';
import { CarriedParts } from './take-parts.ts';
import { CreatorKinds, entityId } from './creator-kinds.ts';
import { EdgeLog, setKindFields, WorldState, worldDiff } from './world-state.ts';
import { wireHands } from './picture-hands.ts';
import { handStep, setHandStep } from './hand-step.ts';
import { entryLooks } from './source/stream-scene.ts';
import { reconcileSnapshot, type NodeRec } from './source/source.ts';
import { contentKinds, edenModel, plainLayer, stretch, type Stretch } from './step-stretch.ts';

const content = contentKinds(), enc = new TextEncoder(), town = edenModel('eden-district'), SECONDS = 24, SOULS = 40, S = 1e6;
type Part = { number: number; from: number; to: number; nodes: NodeRec[]; removed: string[]; samples: unknown[]; carryChanges: unknown[] };
type Page = ReturnType<typeof page>;
/** What a page remembers between steps, by name (its own; read here to forget it, and to see that it stays small). */
const inside = (p: Page) => ({ kinds: p.kinds as unknown as Record<string, Map<string, unknown> | Set<string> | null>, world: p.world as unknown as Record<string, unknown> });

/** One page. `forgets`: it remembers nothing between steps, so it looks at every thing at each, as the page once did. */
function page(first: Stretch['first'], forgets: boolean) {
  setKindFields(content.state as never);
  const kinds = new CreatorKinds(), world = new WorldState(), parts = new CarriedParts(kinds as never, entryLooks(content.bounds)), edges = new EdgeLog();
  const step = wireHands(parts, world, kinds, edges, () => []), said: unknown[] = [], out: string[] = [];
  const read = (m: { t: 'snapshot'; s: unknown } | { t: 'part'; p: unknown }) => { // as `watch` hands a message on
    parts.receive(m as never); world.receive(m as never);
    const c = (m.t === 'part' ? m.p : m.s) as { nodes: never[]; removed: string[] };
    kinds.apply(c.nodes, m.t === 'part' ? c.removed.filter((id) => !kinds.keeps(id)) : c.removed);
  };
  const p = { kinds, world, parts, out, read, layer: plainLayer(town.fork()), plans: false,
    /** The step at world time `at`, then a frame: what is in a hand, and the log (`late`: the layer takes no log yet). */
    step(at: number, late = false) {
      const forget = () => { if (forgets) { (kinds as unknown as { due: null }).due = null; (world as unknown as { quiet: null }).quiet = null; } };
      forget();
      const log = step(p.layer as never, at, Math.round(at / 1000), said, p.plans), before = p.layer.seq;
      for (const again of [false, true]) {
        forget();
        for (const d of handStep(p.layer as never, at / 50_000, again)) { out.push(`hand ${JSON.stringify(d)}`); p.layer.put(d as never, p.layer.seq); }
        if (!again && !late) p.layer.take(log);
      }
      for (const d of log as { seq: number }[]) if (d.seq > before) out.push(JSON.stringify(d));
    } };
  read({ t: 'snapshot', s: structuredClone(first) });
  parts.addLooks(new Map(Object.entries(content.looks).map(([k, e]) => [k, enc.encode(JSON.stringify(e))]))); kinds.addFollows(content.looks);
  return p;
}

const plain = stretch(town, SOULS, SECONDS);
/** Plays the stretch on both pages, `then(second, page, its parts so far)` before each second's steps; the diffs of both are the same. */
function same(then: (k: number, p: Page) => void = () => {}, s: Stretch = plain, late: (k: number) => boolean = () => false, least = 10) {
  const run = (forgets: boolean) => {
    const p = page(s.first, forgets), from = (s.parts[0] as Part).from;
    try {
      s.parts.forEach((part, k) => { p.read({ t: 'part', p: structuredClone(part) }); then(k, p); if (k) for (let i = 0; i < 5; i++) p.step(from + (k - 1) * S + i * 0.2 * S, late(k)); });
      for (let i = 0; i < 5; i++) p.step(from + (s.parts.length - 1) * S + i * 0.2 * S);
      return p;
    } finally { setHandStep(null); }
  };
  const all = run(true), some = run(false);
  assert.ok(all.out.length > least, `${all.out.length} diffs`);
  assert.equal(some.out.length, all.out.length);
  some.out.forEach((d, i) => assert.equal(d, all.out[i], `diff ${i}`));
  assert.deepEqual([...some.layer.model.entities], [...all.layer.model.entities]);
  return some;
}
const still = (n: number): Stretch => ({ ...plain, first: { ...plain.first, nodes: plain.first.nodes.filter((x) => !x.soul) }, parts: plain.parts.slice(0, n).map((p) => ({ ...p, nodes: [], removed: [], samples: [], carryChanges: [] })) });
/** A world in which nothing happens but `what`, by second: the nodes that part brings, and those it takes away. */
const one = (what: Record<number, [nodes: object[], removed?: string[], carryChanges?: object[]]>, then: (k: number, p: Page) => void = () => {}) => {
  const s = still(19);
  s.parts = s.parts.map((p, k) => (what[k] ? { ...p, nodes: what[k][0], removed: what[k][1] ?? [], carryChanges: what[k][2] ?? [] } : p));
  return same(then, s, () => false, 0);
};
/** What the stream holds after second `k`: a new copy of the world, as the reader reconciles it with the last. */
function copyAt(s: Stretch, k: number, held: Iterable<string>) {
  const now = new Map(s.first.nodes.map((n) => [n.id, n]));
  for (const p of s.parts.slice(0, k + 1) as Part[]) { for (const id of p.removed) now.delete(id); for (const n of p.nodes) now.set(n.id, n); }
  return structuredClone(reconcileSnapshot(held, { nodes: [...now.values()], removed: [] }));
}

test('Souls walk, take things, set them down and switch lamps; creators add, change and remove things', () => {
  const p = same();
  assert.ok(p.out.some((d) => d.startsWith('hand ')), 'things went through hands');
});
test('a kind made anew while the world runs, that revision taken away again, and a kind’s only definition', () => {
  const box = (kind: string) => enc.encode(JSON.stringify({ format: 'souls-entry/1', kind, owner: 'thing', geometry: { bounds_mm: [300, 300, 300], parts: [{ kind: 'box', at: [0, 150, 0], size: [300, 300, 300] }] } }));
  const definer = plain.first.nodes.find((n) => n.id === 'k.1')!, defs: string[] = [], there: boolean[] = [];
  const again = { ...definer, id: 'k.4', defines: 'maker:b@2', entry: box('maker:b') }, lone = { ...definer, id: 'k.5', defines: 'maker:z@1', entry: box('maker:z') };
  const of = { id: 'z.1', kind: 'maker:z@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], at: null };
  one({ 2: [[lone, of]], 4: [[again]], 8: [[], ['k.4']], 12: [[], ['k.5']] }, (k, q) => {
    const d = q.layer.model.entities.get(entityId('c.10'))?.def ?? 'none'; // c.10 names `maker:b` plainly
    if (k > 1 && defs.at(-1) !== d) defs.push(d);
    if (k === 11 || k === 14) there.push(q.layer.model.entities.has(entityId('z.1')));
  });
  assert.ok(new Set(defs).size >= 2 && defs.every((d) => d.startsWith('v2-')), defs.join());
  assert.deepEqual(there, [true, false, true, false], 'a thing whose kind has no definition left is not drawn');
});
test('a thing placed, moved with what stands on it, and removed', () => {
  const at = (id: string, parent: string, pos: number[], extra = {}) => ({ id, kind: 'maker:a@1', parent, slot: null, pos, rot: [2 ** 30, 0, 0, 0], at: null, ...extra });
  const put = (q: Page, k: number, nodes: object[], removed: string[] = []) => q.read({ t: 'part', p: { ...structuredClone(plain.parts[k]), nodes, removed, samples: [], carryChanges: [] } });
  const seen: unknown[] = [];
  same((k, q) => {
    const top = () => q.layer.model.entities.get(entityId('x.2'))?.p;
    if (k === 5) put(q, k, [at('x.1', 'w.0', [S, 0, 0]), at('x.2', 'x.1', [0, S, 0])]);
    if (k === 8) { seen.push(top()); put(q, k, [at('x.1', 'w.0', [5 * S, 0, 0])]); }
    if (k === 11) { seen.push(top()); put(q, k, [], ['x.1']); } // and what stood on it is nowhere
    if (k === 14) { seen.push(top()); put(q, k, [at('x.2', 'w.0', [0, 0, 0])]); }
    if (k === 17) { seen.push(top()); assert.ok(!q.layer.model.entities.has(entityId('x.1')), 'what was taken away is not drawn'); }
  });
  assert.deepEqual(seen.slice(4), [[1, 1, 0], [5, 1, 0], undefined, [0, 0, 0]]);
});
for (const [what, sort] of [['with a state', /:chair@/], ['with none', /:bench_seat@/]] as const) test(`one of the world’s own things, ${what}: switched, moved, moved with what it stands on, taken, set down, gone and back`, () => {
  const own = plain.first.nodes.filter((n) => n.origin && !n.origin.includes('/')), thing = own.find((n) => sort.test(n.kind))!, lamp = own.find((n) => /:lamp_post@/.test(n.kind))!, other = own.filter((n) => /:bench_seat@/.test(n.kind)).at(-1)!;
  const T0 = (plain.parts[0] as Part).from, Q = 2 ** 30, seat = { id: 'x.1', kind: 'maker:a@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null }, who = { id: 'b.1', kind: 'souls:body@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, soul: 'soul-1' };
  const on = { ...thing, parent: 'x.1', pos: [0, S, 0] }, taken = { ...thing, parent: 'b.1', slot: 5, pos: [0, 0, 0] }, put = { ...thing, pos: [7 * S, 0, 0] };
  const change = (k: number, n: typeof thing) => ({ at: T0 + (k + 0.5) * S, node: n.id, pose: { parent: n.parent, slot: n.slot, pos: n.pos, rot: n.rot } });
  const places: unknown[] = [], lit: unknown[] = [], e = (q: Page, n: typeof thing) => q.layer.model.entities.get(n.origin!);
  one({ 0: [[seat, who]], 1: [[{ ...other, parent: 'b.1', slot: 6, pos: [0, 0, 0] }]], 2: [[{ ...lamp, fields: { 28: 0 } }]], 4: [[on]], 6: [[{ ...seat, pos: [3 * S, 0, 0] }]], 7: [[{ ...lamp, fields: { 28: 0 }, pos: [9 * S, 0, 0] }]], 8: [[taken], [], [change(8, taken as typeof thing)]], 9: [[other]], 10: [[put], [], [change(10, put as typeof thing)]], 14: [[], [thing.id]], 16: [[{ ...put, id: 'w.99999' }]] },
    (k, q) => {
      if (k === 2 || k === 4) lit.push(e(q, lamp)?.state?.on); const p = JSON.stringify(e(q, thing)?.p?.map((v) => Math.round(v)) ?? 'not here'); if (k >= 5 && places.at(-1) !== p) places.push(p);
      if (k === 8) assert.equal(p, '[3,1,0]', 'it went with what it stands on, at the latest when another thing moves');
      if (k === 8 || k === 12) assert.equal(!!e(q, other), k === 12, 'taken, and put back on the very place it had');
      if (k === 12) { const m = q.layer.model, was = m.entities.get(thing.origin!)!; m.delete(was.id); m.insert({ ...was, p: [1, 0, 1] }); } // the layer has it elsewhere: put right
    });
  const all = ['[0,1,0]', '[3,1,0]', '"not here"', '[7,0,0]', '"not here"', '[7,0,0]'];
  assert.deepEqual(places, [...all, ...all], 'on the page that forgets, then on the one that does not');
  assert.deepEqual(lit, [true, false, true, false], 'the lamp was switched off');
});
for (const [what, moves] of [['moved', [11]], ['moved twice', [11, 12]], ['moved, and taken away', [11]], ['moved in the part it is set down in', [10]], ['moved, with a new copy of the world before the picture is there,', [11]]] as [string, number[]][]) test(`one of the world’s own things, set down and ${what} by a creator (removed and placed under its origin) before the picture is there`, () => {
  const Q = 2 ** 30, T0 = (plain.parts[0] as Part).from, who = { id: 'b.1', kind: 'souls:body@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, soul: 'soul-1' };
  const thing = plain.first.nodes.find((n) => n.origin && !n.origin.includes('/') && /:chair@/.test(n.kind))!, taken = { ...thing, parent: 'b.1', slot: 5, pos: [0, 0, 0] }, put = { ...thing, pos: [7 * S, 0, 0] };
  const change = (k: number, n: typeof thing) => ({ at: T0 + (k + 0.5) * S, node: n.id, pose: { parent: n.parent, slot: n.slot, pos: n.pos, rot: n.rot } });
  const what10: [object[], string[], object[]] = [[put], [], [change(10, put as typeof thing)]], script: Record<number, [object[], string[]?, object[]?]> = { 0: [[who]], 8: [[taken], [], [change(8, taken as typeof thing)]], 10: what10 };
  let last = thing.id;
  moves.forEach((k, j) => { const id = `w.9999${j}`, now = { ...put, id, pos: [(20 + j) * S, 0, 0] }; if (k === 10) { what10[0] = [now]; what10[1] = [last]; } else script[k] = [[now], [last]]; last = id; });
  if (/away/.test(what)) script[12] = [[], [last]];
  const places: string[][] = [];
  one(script, (k, q) => {
    if (!k) places.push([]);
    if (k === 11 && /new copy/.test(what)) q.read({ t: 'snapshot', s: copyAt({ ...plain, first: still(19).first, parts: plain.parts.map((p, j) => ({ ...p, nodes: script[j]?.[0] ?? [], removed: script[j]?.[1] ?? [] })) as never }, k, q.kinds.seen.keys()) });
    const p = JSON.stringify(q.layer.model.entities.get(thing.origin!)?.p?.map((v) => Math.round(v)) ?? 'not here'); if (k > 8 && places.at(-1)!.at(-1) !== p) places.at(-1)!.push(p);
  });
  for (const page of places) assert.equal(page.at(-1), /away/.test(what) ? '"not here"' : `[${19 + moves.length},0,0]`, page.join(' '));
});
// changes to one of the world's own chairs, a second each (with + in one second), from second 6, and the places it is drawn at from then on (null: not drawn)
for (const [ops, places] of [
  ['take put move take gone back', [null, 7, 8, null, 9]], // it waits, is taken and goes again before its turn
  ['take move', [null, 7]], ['take gone back', [null, 7]], // never where it stood before it was taken
  ['take put move move', [null, 7, 9]], // the place between is not shown
  ['take put+move+take put take put+move move', [null, 7, null, 9, null, 10, 12]], // more than one waits; a short stay is not shown
  ['take put move gone back', [null, 7, 9]], ['take put gone back take', [null, 7, 8, null]],
] as [string, (number | null)[]][]) test(`one of the world’s own things: ${ops}`, () => {
  const Q = 2 ** 30, T0 = (plain.parts[0] as Part).from, who = { id: 'b.1', kind: 'souls:body@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, soul: 'soul-1' };
  const thing = plain.first.nodes.find((n) => n.origin && !n.origin.includes('/') && /:chair@/.test(n.kind))!, script: Record<number, [object[], string[], object[]]> = { 0: [[who], [], []] };
  let now = thing, x = 6, fresh = 0, gone = false;
  ops.split(' ').forEach((second, i) => {
    const k = 6 + i, known = now.id, changes: object[] = [];
    second.split('+').forEach((op, j, all) => {
      const anew = op === 'move' || op === 'back';
      if (op === 'take') now = { ...now, parent: 'b.1', slot: 5, pos: [0, 0, 0] }; else if (op !== 'gone') now = { ...now, parent: 'w.0', slot: null, pos: [++x * S, 0, 0], ...(anew ? { id: `w.9999${fresh++}` } : {}) };
      if (op !== 'gone') changes.push({ at: T0 + (k + (j + 0.5) / all.length) * S, node: now.id, pose: { parent: now.parent, slot: now.slot, pos: now.pos, rot: now.rot } });
    });
    script[k] = [second === 'gone' ? [] : [now], second === 'gone' || (now.id !== known && !gone) ? [known] : [], changes]; gone = second === 'gone';
  });
  // every diff the page is handed, so a place shown for one step of 0.2 s counts too
  const drawn: (number | null)[] = [];
  for (const line of one(script).out) {
    const { diff } = JSON.parse(line.replace(/^hand /, '')) as { diff: { upserts: { id: string; p: number[] }[]; removes: string[] } }, there = diff.upserts.find((e) => e.id === thing.origin);
    const at = there ? Math.round(there.p[0]) : diff.removes.includes(thing.origin!) ? null : undefined;
    if (at !== undefined && (!drawn.length || drawn.at(-1) !== at)) drawn.push(at);
  }
  if (drawn[0] === Math.round(thing.pos[0] / S)) drawn.shift(); // where it stands from the first, told once
  assert.deepEqual(drawn, places);
});
test('one of the world’s own things, moved by a creator, then taken and set down before the page has looked where it is', () => {
  const Q = 2 ** 30, thing = plain.first.nodes.find((n) => n.origin && !n.origin.includes('/') && /:chair@/.test(n.kind))!, who = { id: 'b.x', kind: 'souls:body@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, soul: 'soul-x' };
  const p = page(plain.first, false), put = { ...thing, id: 'w.99990', parent: 'w.0', slot: null, pos: [8 * S, 0, 0] }, draw = (d: { seq: number } | null) => { if (d) p.layer.put(d as never, p.layer.seq); };
  p.world.receive({ t: 'part', p: { nodes: [who, put], removed: [thing.id] } } as never);
  draw(p.world.hand(p.layer as never, [{ ...put, parent: 'b.x', slot: 5, pos: [0, 0, 0] }] as never, []));
  draw(p.world.diff(p.layer as never, 0)); // the look comes while it is in the hand
  assert.ok(!p.layer.model.entities.has(thing.origin!));
  draw(p.world.hand(p.layer as never, [put] as never, []));
  assert.deepEqual(p.layer.model.entities.get(thing.origin!)?.p, [8, 0, 0]);
});
test('one of the world’s own things, moved three times before the picture is there: each record leaves in its turn, none waits for good', () => {
  const thing = plain.first.nodes.find((n) => n.origin && !n.origin.includes('/') && /:chair@/.test(n.kind))!, p = page(plain.first, false), ids = [thing.id, 'w.99990', 'w.99991', 'w.99992'];
  p.world.keeps = () => true; // each still has something the picture has not reached
  for (let i = 1; i < 4; i++) p.world.receive({ t: 'part', p: { nodes: [{ ...thing, id: ids[i], parent: 'w.0', slot: null, pos: [i * S, 0, 0] }], removed: [ids[i - 1]] } } as never);
  for (let i = 0; i < 3; i++) { const d = p.world.hand(p.layer as never, [], [ids[i]]); if (d) p.layer.put(d as never, p.layer.seq); }
  assert.deepEqual(p.layer.model.entities.get(thing.origin!)?.p, [3, 0, 0]);
  for (const name of ['leaving', 'awaiting']) assert.equal((inside(p).world[name] as Map<string, string>).size, 0, name);
});
test('the kinds’ state table comes after the world, and a kind of the world’s own is met late', () => {
  const own = plain.first.nodes.filter((n) => n.origin && !n.origin.includes('/')), lamp = own.find((n) => /:lamp_post@/.test(n.kind))!, chair = own.find((n) => /:chair@/.test(n.kind))!;
  let p!: Page;
  const odd = { id: 'z.1', kind: 'town:odd@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], at: null }, drawn: boolean[] = [], lit: unknown[] = [];
  try {
    p = one({ 2: [[odd, { ...lamp, kind: 'town:light@1', fields: { 28: 0 } }]], 6: [[{ ...chair, id: 'z.2', kind: 'town:odd@1' }]], 7: [[{ ...own.find((n) => /:bench_seat@/.test(n.kind))!, id: 'z.3', pos: [7 * S, 0, 0] }]] }, (k, q) => {
      if (k === 0) setKindFields({} as never);
      if (k === 9) { setKindFields({ 'town:light': content.state['eden:lamp_post'] } as never); q.world.restate(); }
      if (k === 5 || k === 9) { drawn.push(q.layer.model.entities.has(entityId('z.1'))); }
      if (k === 9 || k === 12) lit.push(q.layer.model.entities.get(lamp.origin!)?.state?.on);
    });
  } finally { setKindFields(content.state as never); }
  assert.ok(p.layer.model.entities.get(own.find((n) => /:bench_seat@/.test(n.kind))!.origin!)!.p![0] === 7, 'a thing first seen where the scene does not have it');
  assert.deepEqual(drawn, [false, true, false, true], 'as the world’s own of its kind, once there is one');
  assert.equal(lit[1], false, 'switched off once the table says which field that is');
  assert.notEqual(lit[0], false);
});
test('a reconnect: the world comes as a new copy, some things gone and some new', () => {
  const held = (q: Page) => q.kinds.seen.keys();
  same((k, q) => { if (k === 12) { const c = copyAt(plain, k, [...held(q)].filter((id) => /^[a-z]+\.\d+$/.test(id))); c.nodes = c.nodes.filter((n) => n.id !== 'c.7' && n.id !== 'w.9'); c.removed.push('c.7', 'w.9'); q.read({ t: 'snapshot', s: c }); } });
});
test('the kinds’ state table comes after a creator’s gate and window are drawn: the gate opens, the window shuts', () => {
  // two kinds whose state only the table names (a door's or a lamp's is known without it)
  const made = (id: string, kind: string, open: number, x: number) => ({ id, kind, parent: 'w.0', slot: null, pos: [x * S, 0, 0], rot: [2 ** 30, 0, 0, 0], at: null, fields: { 28: open } });
  const seen: unknown[][] = [];
  try {
    one({ 2: [[made('z.1', 'eden:field_gate@1', 1, 3), made('z.2', 'eden:blind_window@1', 0, 5)]] }, (k, q) => {
      if (k === 0) setKindFields({} as never);
      if (k === 9 || k === 10) seen.push(['z.1', 'z.2'].map((id) => { const e = q.layer.model.entities.get(entityId(id)); assert.ok(e); return e.state?.open; }));
      if (k === 9) { setKindFields(content.state as never); q.world.restate(); } // as use-v2-souls.ts does; their own records do not change
    });
  } finally { setKindFields(content.state as never); }
  const page = [[undefined, undefined], [true, false]];
  assert.deepEqual(seen, [...page, ...page], 'on the page that forgets, then on the one that does not');
});
test('the layer has another model: a new generation of the world, or a new copy of its scene', () => {
  const p = same((k, q) => { if (k === 12) q.layer = plainLayer(town.fork()); });
  assert.ok(p.layer.model.entities.has(entityId('c.3')) || p.layer.model.entities.has(entityId('c.4')), 'the creators’ things are drawn in the new one');
});
test('the layer takes its things and defs again under the same model', () => {
  same((k, q) => {
    const m = q.layer.model as WorldModel;
    if (k === 10) for (const id of [...m.entities.keys()].filter((x) => x.startsWith('e_v')).slice(0, 40)) m.delete(id);
    if (k === 15) for (const ref of [...m.defs.keys()].filter((r) => r.startsWith('v2-')).slice(0, 5)) m.defs.delete(ref);
  });
});
test('the time slider: the picture goes back, stands and comes forward again', () => {
  const from = (plain.parts[0] as Part).from;
  same((k, q) => { if (k === 14) for (const s of [13, 6, 6, 6, 2, 9, 13]) q.step(from + s * S); });
});
test('plans are shown while Build is open, and hidden after', () => {
  const first = structuredClone(plain.first), kind = 'maker:plan@1';
  const plan = { format: 'souls-entry/1', kind: 'maker:plan', owner: 'thing', geometry: { bounds_mm: [2000, 100, 2000], frame: true, parts: [] }, slots: { leg: { joins: [{ to: 'beam' }] }, beam: {} } };
  first.nodes.push({ id: 'k.9', kind: 'souls:kind@1', parent: null, slot: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], at: null, defines: kind, entry: enc.encode(JSON.stringify(plan)) },
    { id: 'p.1', kind, parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], at: null });
  const seen: boolean[] = [];
  same((k, q) => { if (k === 6 || k === 12 || k === 18) seen.push(q.layer.model.entities.has(entityId('p.1'))); q.plans = k >= 6 && k < 12; }, { ...plain, first });
  assert.deepEqual(seen.slice(3), [false, true, false]);
});
test('the layer takes no diff for a while (a hidden page), then all of them', () => {
  same(undefined, plain, (k) => k > 6 && k < 11);
});

test('a step in which nothing has changed asks the layer for next to nothing', () => {
  const p = page(plain.first, false), from = (plain.parts[0] as Part).from;
  try {
    for (let i = 0; i < 6; i++) p.step(from);
    const m = p.layer.model, get = m.entities.get.bind(m.entities);
    let asked = 0;
    m.entities.get = (id) => { asked++; return get(id); };
    p.step(from);
    assert.ok(m.entities.size > 300 && asked < 20, `${asked} of ${m.entities.size} things`);
  } finally { setHandStep(null); }
});
test('a step in which one thing has changed looks at that thing and not at every other', () => {
  const p = page(plain.first, false), from = (plain.parts[0] as Part).from, lamp = plain.first.nodes.find((n) => n.origin && !n.origin.includes('/') && /:lamp_post@/.test(n.kind))!;
  try {
    for (let i = 0; i < 6; i++) p.step(from);
    const m = p.layer.model, resolved = m.resolvedDef.bind(m), was = p.world.things.size;
    let looked = 0;
    m.resolvedDef = (ref) => { looked++; return resolved(ref); }; // asked for each thing with a state that is looked at
    p.world.receive({ t: 'part', p: { nodes: [{ ...lamp, fields: { 28: 0 } }], removed: [], to: from } } as never);
    for (let i = 0; i < 3; i++) { const d = p.world.next(p.layer as never, 0); assert.equal(!!d, !i); if (d) p.layer.put(d as never, p.layer.seq); }
    assert.equal(m.entities.get(lamp.origin!)?.state?.on, false);
    assert.ok(was > 100 && looked < 10, `${looked} of ${was} things with a state`);
    p.world.receive({ t: 'part', p: { nodes: [], removed: [lamp.id], to: from } } as never);
    assert.ok(!(inside(p).world.seen as Map<string, unknown>).has(lamp.origin!), 'one that has left is forgotten');
  } finally { setHandStep(null); }
});
test('the frame everything stands in, named as changed again: with nothing other in it no thing is looked at, with another name only itself, turned all of them', () => {
  const p = page(plain.first, false), from = (plain.parts[0] as Part).from, all = plain.first.nodes.length, world = plain.first.nodes.find((n) => n.id === 'w.0')!;
  const due = () => inside(p).kinds.due!.size, tell = (n: object) => p.kinds.apply([structuredClone(n)] as never, []);
  try {
    for (let i = 0; i < 6; i++) p.step(from);
    const least = due();
    tell(world); assert.equal(due(), least, 'the same, value for value');
    tell({ ...world, name: 'Eden' }); assert.equal(due(), least + 1);
    p.step(from); assert.equal(due(), least);
    for (const [what, v] of [['pos', [S, 0, 0]], ['rot', [0, 0, 2 ** 30, 0]], ['slot', 3], ['slots', [[1, 0, 450, 0, 0, 1]]], ['parent', 'w.1'], ['kind', 'souls:body@1'], ['soul', 'soul-1'], ['origin', 'world-1']] as const) {
      tell({ ...world, [what]: v }); assert.ok(due() > all * 0.8, `${what}: ${due()} of ${all}`);
      tell(world); p.step(from); assert.ok(due() < all * 0.1, `${what}, back: ${due()}`);
    }
  } finally { setHandStep(null); }
});
test('one of the world’s own things: its def is made anew under its name, and a removal still in the log takes it out once it is back', () => {
  const own = plain.first.nodes.filter((n) => n.origin && !n.origin.includes('/')), lamp = own.find((n) => /:lamp_post@/.test(n.kind))!, bench = own.find((n) => /:bench_seat@/.test(n.kind))!;
  const p = page(plain.first, false), m = p.layer.model, draw = () => { const d = p.world.diff(p.layer as never, 0); if (d) p.layer.put(d as never, p.layer.seq); return d; };
  p.world.receive({ t: 'part', p: { nodes: [{ ...lamp, fields: { 28: 0 } }], removed: [], to: 0 } } as never);
  for (let i = 0; i < 4 && draw(); i++);
  assert.equal(draw(), null);
  const ref = m.entities.get(lamp.origin!)!.def, resolved = m.resolvedDef.bind(m), other = { ...resolved(ref)!, state: { lit: { type: 'bool' } } };
  m.resolvedDef = ((r: string) => (r === ref ? other : resolved(r))) as never; m.defs.set('test-only', m.defs.values().next().value!);
  draw();
  assert.equal(m.entities.get(lamp.origin!)?.state?.lit, false, 'as the new def names it');
  const who = { id: 'b.x', kind: 'souls:body@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], at: null, soul: 'soul-1' }, tell = (nodes: object[]) => p.world.receive({ t: 'part', p: { nodes, removed: [], to: 0 } } as never);
  p.world.removing = (id) => id === bench.origin;
  tell([who, { ...bench, parent: 'b.x', slot: 5, pos: [0, 0, 0] }]); draw();
  assert.ok(!m.entities.has(bench.origin!));
  tell([bench]); for (let i = 0; i < 4 && draw(); i++);
  assert.ok(m.entities.has(bench.origin!));
  m.delete(bench.origin!); draw();
  assert.ok(m.entities.has(bench.origin!), 'drawn again');
});
test('two of the world’s own lamps: one switched off while it was gone and another’s diff waited, one whose old record the layer puts back', () => {
  const [a, b] = plain.first.nodes.filter((n) => n.origin && !n.origin.includes('/') && /:lamp_post@/.test(n.kind)), off = { ...a, fields: { 28: 0 } };
  const p = page(plain.first, false), m = p.layer.model, lit = (n: typeof a) => m.entities.get(n.origin!)?.state?.on, put = (d: { seq: number } | null) => { if (d) p.layer.put(d as never, d.seq); return d; };
  const next = () => p.world.next(p.layer as never, 0), tell = (n: object) => p.world.receive({ t: 'part', p: { nodes: [n], removed: [], to: 0 } } as never);
  tell({ ...a, fields: { 28: 1 } }); tell({ ...b, fields: { 28: 1 } });
  for (let i = 0; i < 4 && put(next()); i++);
  assert.equal(next(), null);
  const first = m.entities.get(a.origin!)!;
  tell({ ...b, fields: { 28: 0 } });
  const waits = next();
  tell(off); p.world.frames([{ ...off, gone: true }] as never);
  assert.equal(next(), null, 'the diff of the other lamp is not drawn yet');
  p.world.frames([off] as never); put(waits);
  for (let i = 0; i < 4 && put(next()); i++);
  assert.deepEqual([lit(a), lit(b)], [false, false]);
  m.entities.set(a.origin!, first); put(next());
  assert.equal(lit(a), false, 'looked at again though the layer held this record once before');
});
test('a thing that has left the world and lies tilted in the layer once more is not looked at', () => {
  const e = { id: 'e1', in: { parent: 'world' }, p: [0, 0, 0], r: [0, 0, 0] }, layer = { seq: 1, model: { entities: new Map([['e1', e]]) } }, tilted = new Set(['e1']);
  assert.equal(worldDiff(layer as never, new Map(), null, 0, undefined, undefined, tilted, undefined, undefined, undefined, undefined, undefined, undefined, undefined, new Set(['e1'])), null);
  assert.ok(tilted.has('e1'), 'so it is stood up when it comes back standing');
});
test('what is remembered grows with the things there are, not with time', () => {
  const long = stretch(town, SOULS, 90, 7), p = page(long.first, false), from = (long.parts[0] as Part).from, sizes: number[] = [];
  try {
    long.parts.forEach((part, k) => {
      p.read({ t: 'part', p: structuredClone(part) });
      // the same thing comes and goes, each time under a new id
      p.read({ t: 'part', p: { ...(part as Part), samples: [], carryChanges: [], removed: k ? [`y.${k - 1}`] : [], nodes: [{ id: `y.${k}`, kind: 'maker:a@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], at: null }] } });
      for (let i = 0; i < 5; i++) p.step(from + Math.max(0, k - 1) * S + i * 0.2 * S);
      const { kinds, world } = inside(p), nodes = p.kinds.seen.size;
      assert.ok((world.changed as Set<string>).size <= nodes, 'nor what has yet to be placed');
      for (const name of ['again', 'seen']) assert.ok((world[name] as Set<string>).size <= p.world.things.size + p.world.moved.size, name);
      for (const name of ['due', 'settled', 'loose', 'children', 'order', 'unnamed']) assert.ok((kinds[name]?.size ?? 0) <= nodes, `${name}: ${kinds[name]?.size} for ${nodes} nodes`);
      const kids = [...(kinds.children as Map<string, Set<string>>).values()].reduce((n, c) => n + c.size, 0), framed = [...p.kinds.seen.values()].filter((n) => n.parent != null).length;
      sizes.push(kinds.order!.size - nodes, kids - framed);
    });
    assert.ok(sizes.every((x) => x === 0), 'a place in the order, and one in its frame, for each node held and no other');
  } finally { setHandStep(null); }
});
