// #4176: doors, lamps and the weather of a v2 world, as the old page's entity layer draws them.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { setWeatherInForce } from '@souls/world-compiler/weather-rules';
import { coreLibrary } from '@souls/world-compiler';
import { kitWhen } from '@souls/generators';
import { readFileSync } from 'node:fs';
import { CHUNK, V2Bridge } from './bridge.ts';
import { KIND_COVER, KIND_SLOTS } from './source/kind-bounds.ts';
import { bodySlotsOf } from './take-bodies.ts';
import { TICK_US } from './takes.ts';
import { appendEdge, thingState, weatherOf, WorldState, type LayerLike, type WorldDiff } from './world-state.ts';

const node = (id: string, kind: string, origin: string, fields: Record<number, unknown>) => ({ id, kind, parent: 'w.1', origin, fields });
const world = (sky: Record<number, unknown>) => ({ id: 'w.1', kind: 'souls:world', parent: null, sky });
const SKY = { 60: 86_400, 61: Date.UTC(2026, 5, 1) * 1000, 62: [[0, 0]] };
const part = (nodes: unknown[], removed: string[] = []) => ({ t: 'part', p: { number: 1, from: 0, to: 500_000, nodes, removed, samples: [] } });

/** A layer as WorldEntityLayer keeps it, applying world diffs in sequence as its applyDiff does (state replaced whole). */
function layer(entities: { id: string; state?: Record<string, unknown> }[], weather?: unknown) {
  const l = { seq: 7, model: { entities: new Map(entities.map((e) => [e.id, e])), state: { weather } } };
  const apply = (d: WorldDiff | null) => {
    if (!d) return;
    assert.equal(d.seq, l.seq + 1, 'next in the layer\'s sequence: never a gap (a resync)');
    l.seq = d.seq;
    for (const id of d.diff.removes) l.model.entities.delete(id);
    for (const e of d.diff.upserts as { id: string }[]) l.model.entities.set(e.id, e);
    if (d.diff.world) l.model.state = { ...l.model.state, ...d.diff.world };
  };
  return { l: l as LayerLike & typeof l, apply };
}

test('a door\'s and a lamp\'s v2 fields are the state the old page draws them by', () => {
  assert.deepEqual(thingState(node('a.1', 'eden:door@ab', 'e_door', { 6: 1, 7: 3 })), { open: true });
  assert.deepEqual(thingState(node('a.2', 'eden:desk_lamp', 'e_lamp', { 28: 0 })), { on: false });
  assert.deepEqual(thingState(node('a.3', 'eden:floor_lamp', 'e_fl', { 28: 2 })), { level: 2 });
  assert.deepEqual(thingState(node('a.7', 'eden:shop_door', 'e_shopdoor', { 6: 0 })), { open: false }, 'a door kind');
  assert.equal(thingState(node('a.8', 'eden:shelf', 'e_shelf', { 6: 1 })), null, 'field 6 on a thing that is not a door is not a door');
  assert.deepEqual(thingState(node('a.4', 'mars:thing', 'e_m', { 27: 'eden:pendant', 28: 1 })), { on: true }, 'a borrowed entry');
  assert.equal(thingState(node('a.5', 'eden:table', 'e_t', { 28: 1 })), null, 'not a door or a lamp');
  assert.equal(thingState(node('a.6', 'eden:door', 'e_d', {})), null, 'no field yet: drawn as the layer has it');
});

test('a door opened and a lamp lit on v2 are drawn so with the part that says it, and back when they change back', () => {
  const ws = new WorldState(), { l, apply } = layer([{ id: 'e_door', state: { open: false, locked: false } }, { id: 'e_lamp', state: { on: false } }]);
  ws.receive(part([node('a.1', 'eden:door', 'e_door', { 6: 0 }), node('a.2', 'eden:desk_lamp', 'e_lamp', { 28: 0 })]));
  assert.equal(ws.diff(l, 0), null, 'the layer already draws it');
  ws.receive(part([node('a.1', 'eden:door', 'e_door', { 6: 1 }), node('a.2', 'eden:desk_lamp', 'e_lamp', { 28: 1 })]));
  const d = ws.diff(l, 0)!;
  assert.deepEqual(d.diff.upserts, [{ id: 'e_door', state: { open: true, locked: false } }, { id: 'e_lamp', state: { on: true } }]);
  assert.equal(d.by, 'engine');
  assert.equal(d.tick, 500_000 / TICK_US, 'drawn when the picture reaches the part that says it, never before (light-diff-clock)');
  apply(d);
  assert.equal(ws.diff(l, 0), null, 'once drawn, no diff again');
  ws.receive(part([node('a.1', 'eden:door', 'e_door', { 6: 0 })]));
  apply(ws.diff(l, 0));
  assert.equal(l.model.entities.get('e_door')!.state!.open, false);
  assert.equal(l.model.entities.get('e_lamp')!.state!.on, true);
  ws.receive(part([], ['a.2']));
  assert.equal(ws.things.has('e_lamp'), false, 'a removed node is no longer v2\'s word');
});

test('what its creator has just changed is drawn at once, over a part from before the edit (source/early-rows.ts)', () => {
  const ws = new WorldState(), { l, apply } = layer([{ id: 'e_lamp', state: { on: false } }]);
  const lamp = (on: number) => node('a.2', 'eden:desk_lamp', 'e_lamp', { 28: on });
  ws.receive(part([lamp(0)]));
  ws.receive({ t: 'early', e: { nodes: [lamp(1)], removed: [] } } as never);
  const d = ws.diff(l, 0)!;
  assert.equal(d.tick, undefined, 'the layer does not hold it until the picture reaches a part\'s end');
  apply(d); assert.equal(l.model.entities.get('e_lamp')!.state!.on, true);
  const before = part([lamp(0)]) as { t: 'part'; p: object };
  ws.receive({ ...before, p: { ...before.p, early: { nodes: [lamp(1)], removed: [] } } } as never);
  assert.equal(ws.diff(l, 0), null);
  ws.receive(part([lamp(0)]));
  apply(ws.diff(l, 0)); assert.equal(l.model.entities.get('e_lamp')!.state!.on, false, 'and the part that holds it wins');
});

test('#10926: a bus is drawn as driven, its headlamps lit, while somebody sits at its wheel and at no other place', () => {
  const entry = JSON.parse(readFileSync(new URL('../../../../content/kinds/vehicles/open_bus.json', import.meta.url), 'utf8')), slots = Object.keys(entry.slots);
  const def = coreLibrary().get('core-open-bus@1')!, lit = (state: Record<string, unknown>) => (def.make as unknown as { args: { shapes: { tint?: string; glow?: number; when?: string }[] } }).args.shapes.filter((s) => s.tint === 'lamp' && kitWhen(s.when, {}, state)).map((s) => !!s.glow);
  const { l, apply } = layer([{ id: 'e_bus', def: def.ref } as never]);
  Object.assign(l.model, { resolvedDef: () => def });
  const ws = new WorldState(), bus = node('a.1', 'eden:open_bus@12', 'e_bus', {}), body = (slot: number | null) => ({ id: 'b.1', kind: 'eden:humanoid@1', parent: slot ? 'a.1' : 'w.1', slot, soul: 'Ada' });
  const driven = () => { apply(ws.diff(l, 0)); return l.model.entities.get('e_bus')!.state?.driven; };
  KIND_SLOTS['eden:open_bus'] = bodySlotsOf(entry); // as the build has it (vite.config.ts `kindBounds`)
  try {
    ws.receive(part([body(4), bus]));
    assert.equal(driven(), true, 'at the wheel before the page opened');
    assert.deepEqual(lit(l.model.entities.get('e_bus')!.state!), [true, true]);
    ws.receive(part([body(null)]));
    assert.equal(driven(), false);
    assert.deepEqual(lit(l.model.entities.get('e_bus')!.state!), [false, false]);
    assert.deepEqual(lit({}), [false, false], 'as it is drawn before anything is said of it');
    for (const [k] of slots.entries()) { ws.receive(part([body(k + 1)])); assert.equal(driven(), k === 3, slots[k]); }
    ws.receive(part([], ['b.1']));
    assert.equal(driven(), false, 'gone from the world');
    // whoever sits at the wheel comes to the page before the bus does, or the bus goes and comes back under them
    const late = new WorldState(), other = layer([{ id: 'e_bus', def: def.ref } as never]);
    late.receive(part([body(4)])); late.receive(part([bus]));
    other.apply(late.diff(other.l, 0));
    assert.equal(other.l.model.entities.get('e_bus')!.state?.driven, true, 'the driver first, then the bus');
  } finally { delete KIND_SLOTS['eden:open_bus']; }
});

test('a thing the layer does not hold, or a layer with no model yet, makes no diff', () => {
  const ws = new WorldState();
  ws.receive(part([node('a.1', 'eden:door', 'e_elsewhere', { 6: 1 })]));
  assert.equal(ws.diff(layer([]).l, 0), null);
  assert.equal(ws.diff({ seq: 1, model: null }, 0), null);
  assert.equal(ws.diff(undefined, 0), null);
});

test('the weather follows v2\'s fields 75-79: recorded frames of a change replace the captured rain', () => {
  const captured = { kind: 'rain', clouds: 0.9, rain: 0.8, wind: 0.3, until: 999_999 };
  const ws = new WorldState(), { l, apply } = layer([], captured);
  ws.receive(part([world({ ...SKY, 75: 'souls:clear', 76: 10, 77: 0, 78: 10, 79: 3_600_000_000 })]));
  apply(ws.diff(l, 0));
  assert.deepEqual(l.model.state.weather, { kind: 'clear', clouds: 0.1, rain: 0, wind: 0.1, fog: 0, intensity: 1 });
  assert.equal(ws.diff(l, 0), null);
  ws.receive(part([world({ ...SKY, 75: 'souls:storm', 76: 100, 77: 90, 78: 80, 79: 7_200_000_000 })]));
  apply(ws.diff(l, 0));
  const w = l.model.state.weather as unknown as { kind: string; until: number; rain: number };
  assert.equal(w.kind, 'storm');
  assert.equal(w.rain, 0.9);
  assert.equal(w.until, 7_200_000_000 / TICK_US, 'a wet kind ends at v2\'s next change, as a take tick');
  assert.ok(setWeatherInForce(w, 7_200_000_000 / TICK_US - 1) && !setWeatherInForce(w, 7_200_000_000 / TICK_US));
  ws.receive(part([world({ ...SKY, 75: 'souls:fog', 76: 60, 77: 0, 78: 5 })]));
  apply(ws.diff(l, 0));
  assert.deepEqual(l.model.state.weather, { kind: 'fog', clouds: 0.6, rain: 0, wind: 0.05, fog: 1, intensity: 1 });
});

test('a world with a calendar and no weather yet reads clear; a node with no calendar is no sky', () => {
  assert.deepEqual(weatherOf(SKY), { kind: 'clear', clouds: 0, rain: 0, wind: 0, fog: 0, intensity: 1 });
  assert.equal(weatherOf({ 1: 2 }), null);
  assert.equal(weatherOf(undefined), null);
});

test('the sky\'s clock follows v2\'s calendar fields 60-61 in the chunks', () => {
  const b = new V2Bridge({ rulesVersion: 'test/1' });
  const day = 3_600; // a world day of one hour: 24 civil hours an hour
  const body = { id: 'b.1', kind: 'souls:humanoid', parent: 'w.1', slot: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], at: 0, soul: 'soul-a-1', name: 'Ada' };
  const w = { id: 'w.1', kind: 'souls:world', parent: null, slot: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], at: null, sky: { 60: day, 61: Date.UTC(2026, 5, 1) * 1000 } };
  b.receive({ t: 'part', p: { number: 1, from: 0, to: 500_000, nodes: [w, body], removed: [], samples: [] } } as never);
  b.receive({ t: 'part', p: { number: 2, from: 500_000, to: 600 * 1_000_000, nodes: [], removed: [], samples: [] } } as never);
  const last = b.view.takes.chunks.at(-1)!, end = last.toTick;
  const env = (last.take as { finalState: { env: { datetime: string } } }).finalState.env;
  assert.equal(end % CHUNK, 0);
  // the chunks' clock is the newest chunk end's local time, naive (no zone): origin + t · 86,400 / day (no offsets here)
  const want = new Date(Date.UTC(2026, 5, 1) + Math.floor((b.view.takes.serverTick * TICK_US * 86_400) / day) / 1000).toISOString().slice(0, 23);
  assert.equal(env.datetime, want);
});

test('each diff is appended to the page\'s edge log once, beside the messages already there', () => {
  const ws = new WorldState(), { l, apply } = layer([{ id: 'e_door', state: { open: false } }]);
  ws.receive(part([node('a.1', 'eden:door', 'e_door', { 6: 1 })]));
  let log: unknown[] = [{ type: 'edge', kind: 'said', at: 1 }];
  const d = ws.next(l, 0)!;
  log = appendEdge(log, d);
  assert.equal(ws.next(l, 0), null, 'not applied yet: the same seq is not sent again');
  ws.receive(part([node('a.1', 'eden:door', 'e_door', { 6: 0 })]));
  assert.equal(ws.next(l, 0), null, 'nor a newer state under the same seq');
  apply(d);
  const d2 = ws.next(l, 0)!;
  assert.equal(d2.seq, d.seq + 1);
  assert.deepEqual(d2.diff.upserts, [{ id: 'e_door', state: { open: false } }], 'what is still unlike v2 goes in the next');
  log = appendEdge(log, d2);
  assert.deepEqual(log, [{ type: 'edge', kind: 'said', at: 1 }, d, d2], 'other edge messages are kept');
  assert.equal(appendEdge(Array.from({ length: 300 }, (_, i) => i), 300).length, 300, 'the last 300, as the socket keeps them');
});

// B2-2 (0.132 #4239): a thing a Soul takes from one table and puts on another.
const R = 2 ** 30, ID: [number, number, number, number] = [R, 0, 0, 0];
const yawQ = (yaw: number): [number, number, number, number] => [Math.round(Math.cos(yaw / 2) * R), 0, Math.round(Math.sin(yaw / 2) * R), 0];
const at = (id: string, kind: string, parent: string | null, pos: [number, number, number], extra: Record<string, unknown> = {}) =>
  ({ id, kind, parent, slot: null, pos, rot: ID, ...extra });
const ROOM = [
  at('w.1', 'souls:world', null, [0, 0, 0]),
  at('g.1', 'souls:ground', 'w.1', [0, 0, 0]),
  at('t.1', 'eden:table', 'g.1', [1_000_000, 0, 2_000_000], { origin: 'e_tablea', slots: [[1, 0, 750, 0, 0, 2]] }),
  at('t.2', 'eden:table', 'g.1', [5_000_000, 0, 2_000_000], { origin: 'e_tableb', rot: yawQ(Math.PI / 2) }),
  at('b.1', 'souls:humanoid', 'g.1', [3_000_000, 0, 2_000_000], { soul: 'soul-a-1', slots: [[4, 300, 1_000, 0, 0, 1]] }),
];
const CUP = { id: 'c.1', kind: 'eden:cup', origin: 'e_cup' };
const near = (a: number[], b: number[]) => a.length === b.length && a.every((v, k) => Math.abs(v - b[k]) < 1e-6);

test('a cup taken from one table and put on another is drawn on the second, where v2 has it', () => {
  const ws = new WorldState();
  const { l, apply } = layer([{ id: 'e_cup', in: { parent: 'e_tablea', slot: 'top' }, p: [0, 0], r: 0.25, state: { tea: 1 } } as never]);
  ws.receive({ t: 'snapshot', s: { nodes: [...ROOM, { ...CUP, parent: 't.1', slot: 1, pos: [0, 0, 0], rot: ID }], removed: [] } });
  assert.equal(ws.diff(l, 0), null, 'as captured: the layer draws it where it is');
  // taken: in the Soul's hand (the bodies' adapter draws what is held), so the layer's copy on the table goes
  ws.receive(part([{ ...CUP, parent: 'b.1', slot: 4, pos: [0, 0, 0], rot: ID }]));
  const taken = ws.diff(l, 0)!;
  assert.deepEqual(taken.diff.removes, ['e_cup'], 'a thing in a hand is not also drawn where it was taken from');
  assert.deepEqual(taken.diff.upserts, []);
  assert.equal(taken.tick, 500_000 / TICK_US, 'gone from the table when the picture reaches the part that takes it');
  apply(taken);
  assert.equal(ws.diff(l, 0), null, 'once gone, no diff again while it is held');
  // put down on the other table, half a metre along its top and turned a quarter more
  ws.receive(part([{ ...CUP, parent: 't.2', slot: null, pos: [500_000, 760_000, 0], rot: yawQ(Math.PI / 2) }]));
  const d = ws.diff(l, 0)!;
  assert.equal(d.diff.upserts.length, 1);
  const e = d.diff.upserts[0] as { id: string; in: { parent: string }; p: number[]; r: number; state: unknown };
  assert.equal(e.id, 'e_cup');
  assert.deepEqual(e.in, { parent: 'world' }, 'at the world\'s root, so its pose is its own');
  // table B at (5, 0, 2) turned a quarter: its +x is the world's -z
  assert.ok(near(e.p, [5, 0.76, 1.5]), `at the second table's top: ${e.p}`);
  assert.ok(Math.abs(e.r - Math.PI) < 1e-6, 'the table\'s turn and its own');
  assert.deepEqual(e.state, { tea: 1 }, 'the rest of the record as the layer had it');
  assert.equal(d.tick, 500_000 / TICK_US, 'drawn when the picture reaches the part that puts it down');
  apply(d);
  assert.equal(ws.diff(l, 0), null, 'once drawn there, no diff again');
  // taken again and put back on the first table's slot
  ws.receive(part([{ ...CUP, parent: 'b.1', slot: 4, pos: [0, 0, 0], rot: ID }]));
  const again = ws.diff(l, 0)!;
  assert.deepEqual(again.diff.removes, ['e_cup'], 'in the hand again: not drawn on the second table');
  apply(again);
  ws.receive(part([{ ...CUP, parent: 't.1', slot: 1, pos: [0, 0, 0], rot: ID }]));
  apply(ws.diff(l, 0));
  const back = l.model.entities.get('e_cup') as unknown as { p: number[]; r: number };
  assert.ok(near(back.p, [1, 0.75, 2]) && Math.abs(back.r) < 1e-6, `back on the first table's slot: ${back.p}`);
});

// A world whose scene is made from its stream has each thing at the world's root: nothing there goes with what it stands on
const TABLE = { id: 't.1', kind: 'eden:table', origin: 'e_tablea', slots: [[1, 0, 750, 0, 0, 2]] };
const table = (pos: [number, number, number], extra: Record<string, unknown> = {}) => ({ ...TABLE, parent: 'g.1', slot: null, pos, rot: ID, ...extra });
const CUPS = [{ ...CUP, parent: 't.1', slot: 1, pos: [0, 0, 0], rot: ID }, { id: 'c.2', kind: 'eden:bowl', origin: 'e_bowl', parent: 'c.1', slot: null, pos: [200_000, 0, 0], rot: ID }, // the bowl stands in the cup's frame
  { id: 'c.3', kind: 'eden:jug', origin: 'e_jug', parent: 't.1', slot: null, pos: [450_000, 760_000, 0], rot: ID }]; // and the jug on the table with a position of its own, in none of its places
const flat = (id: string, p: number[], r = 0) => ({ id, in: { parent: 'world' }, p, r });
const laid = () => {
  const ws = new WorldState(), made = layer([flat('e_tablea', [1, 0, 2]), flat('e_cup', [1, 0.75, 2]), flat('e_bowl', [1.2, 0.75, 2]), flat('e_jug', [1.45, 0.76, 2])] as never);
  ws.receive({ t: 'snapshot', s: { nodes: [...ROOM, ...CUPS], removed: [] } } as never);
  assert.equal(ws.diff(made.l, 0), null, 'as the scene has them');
  const drawn = (id: string) => (made.l.model.entities.get(id) as unknown as { p: number[] } | undefined)?.p;
  const are = (cup: number[], bowl: number[], why: string) => assert.ok(near(drawn('e_cup')!, cup) && near(drawn('e_bowl')!, bowl), `${why}: ${drawn('e_cup')} and ${drawn('e_bowl')}`);
  return { ws, l: made.l, apply: made.apply, drawn, are };
};

test('#9778: what stands on a thing that moves goes with it, though only the thing itself is named', () => {
  const { ws, l, apply, drawn, are } = laid();
  ws.receive(part([table([1_000_000, 1_500_000, 2_000_000])]));
  const up = ws.diff(l, 0)!;
  assert.equal(up.tick, 500_000 / TICK_US, 'all when the picture reaches the part that says it');
  apply(up);
  assert.ok(near(drawn('e_tablea')!, [1, 1.5, 2]));
  are([1, 2.25, 2], [1.2, 2.25, 2], 'raised with the table');
  assert.ok(near(drawn('e_jug')!, [1.45, 2.26, 2]), `what is in none of its places too: ${drawn('e_jug')}`);
  assert.equal(ws.diff(l, 0), null, 'once drawn there, no diff again');
  ws.receive(part([table([1_000_000, 0, 2_000_000], { rot: yawQ(Math.PI / 2) })]));
  apply(ws.diff(l, 0));
  are([1, 0.75, 2], [1, 0.75, 1.8], 'down again, and turned with it');
  // one that is new to the stream on a table that has moved before goes with it the next time
  const FORK = { id: 'f.1', kind: 'eden:fork', origin: 'e_fork', parent: 't.1', slot: 1, pos: [0, 0, 0], rot: ID };
  l.model.entities.set('e_fork', flat('e_fork', [1, 0.75, 2]) as never);
  ws.receive(part([FORK]));
  apply(ws.diff(l, 0));
  ws.receive(part([table([4_000_000, 0, 2_000_000])]));
  apply(ws.diff(l, 0));
  assert.ok(near(drawn('e_fork')!, [4, 0.75, 2]), `the new one too: ${drawn('e_fork')}`);
  are([4, 0.75, 2], [4.2, 0.75, 2], 'and those before it');
});

test('what stands on a load goes with it while a crew carries it, step by step, and stays where it is let down', () => {
  const { ws, l, apply, are } = laid();
  const crew = (x: number, y: number) => at('k.1', 'souls:crew', 'g.1', [x, y, 2_000_000], { slots: [[1, 0, 0, 0, 0, 1]] });
  ws.receive(part([crew(1_000_000, 0), table([0, 0, 0], { parent: 'k.1', slot: 1 })]));
  for (const [x, y] of [[1, 0.5], [2, 1], [3, 1]]) {
    ws.frames([crew(x * 1e6, y * 1e6)] as never);
    const d = ws.next(l, 0)!;
    assert.deepEqual([...d.glides!].sort(), ['e_bowl', 'e_cup', 'e_jug', 'e_tablea'], 'the world moves it: the page takes it there until the next look');
    apply(d);
    are([x, y + 0.75, 2], [x + 0.2, y + 0.75, 2], `carried at ${x}, ${y}`);
  }
  ws.receive(part([table([3_000_000, 0, 2_000_000])]));
  apply(ws.diff(l, 0));
  are([3, 0.75, 2], [3.2, 0.75, 2], 'let down');
  // nobody carries it now: a creator's edit puts it, and all on it, where it is in the first picture
  ws.frames([crew(5_000_000, 1_000_000)] as never);
  ws.receive(part([table([7_000_000, 0, 2_000_000])]));
  const put = ws.next(l, 0)!;
  assert.equal(put.glides, undefined);
  apply(put);
  are([7, 0.75, 2], [7.2, 0.75, 2], 'moved by hand');
});

test('a thing drawn before its part goes without a jump, with all on it, to where that part has it; a later edit does not', () => {
  const { ws, l, apply, are } = laid();
  ws.receive({ t: 'early', e: { nodes: [table([4_000_000, 0, 2_000_000])], removed: [] } } as never);
  const early = ws.next(l, 0)!; assert.equal(early.glides, undefined, 'the edit itself: at once'); apply(early);
  are([4, 0.75, 2], [4.2, 0.75, 2], 'drawn early');
  const p = part([table([4_300_000, 0, 2_000_000])]) as { t: 'part'; p: object };
  ws.receive({ ...p, p: { ...p.p, early: { nodes: [], removed: [], settled: ['t.1'] } } } as never);
  const d = ws.next(l, 0)!; assert.deepEqual([...d.glides!].sort(), ['e_bowl', 'e_cup', 'e_jug', 'e_tablea']); apply(d);
  are([4.3, 0.75, 2], [4.5, 0.75, 2], 'as the part has it');
  ws.receive(part([table([6_000_000, 0, 2_000_000])]));
  assert.equal(ws.next(l, 0)!.glides, undefined);
});

test('what stands on a thing taken into a hand leaves the scene with it, and is back on it where it is put', () => {
  const { ws, l, apply, drawn, are } = laid();
  ws.receive(part([table([0, 0, 0], { parent: 'b.1', slot: 4 })]));
  const taken = ws.diff(l, 0)!;
  assert.deepEqual([...taken.diff.removes].sort(), ['e_bowl', 'e_cup', 'e_jug', 'e_tablea'], 'the bodies\' adapter draws what is held, with all on it');
  apply(taken);
  assert.equal(drawn('e_cup'), undefined);
  assert.equal(ws.diff(l, 0), null);
  ws.receive(part([table([5_000_000, 0, 2_000_000])]));
  apply(ws.diff(l, 0));
  are([5, 0.75, 2], [5.2, 0.75, 2], 'put down elsewhere');
});

test('a cup put on a tray later goes with it into a hand', () => {
  const { ws, l, apply, drawn, are } = laid();
  ws.receive(part([table([2_000_000, 0, 2_000_000])]));
  ws.receive(part([{ ...CUP, parent: 'g.1', slot: null, pos: [6_000_000, 0, 2_000_000], rot: ID }]));
  ws.receive(part([CUPS[0]]));
  apply(ws.diff(l, 0));
  ws.receive(part([table([0, 0, 0], { parent: 'b.1', slot: 4 })]));
  apply(ws.diff(l, 0));
  assert.deepEqual([drawn('e_cup'), drawn('e_bowl')], [undefined, undefined]);
  // put down, with a cup on it that was out of the world for a while: into the hand with it again
  ws.receive(part([table([2_000_000, 0, 2_000_000])]));
  ws.receive(part([], ['c.1', 'c.2', 'c.3']));
  ws.receive(part(CUPS));
  apply(ws.diff(l, 0));
  are([2, 0.75, 2], [2.2, 0.75, 2], 'back on it');
  ws.receive(part([table([0, 0, 0], { parent: 'b.1', slot: 4 })]));
  apply(ws.diff(l, 0));
  assert.deepEqual([drawn('e_cup'), drawn('e_bowl')], [undefined, undefined]);
});

test('the picture behind the stream: a tray\'s cup goes into the hand with it, and one that was away for a moment stays drawn when its table moves', () => {
  const { ws, l, apply, drawn, are } = laid();
  // the picture reaches the taking, and the putting down, before any part's record says them here (CarriedParts.frames)
  ws.frames([table([0, 0, 0], { parent: 'b.1', slot: 4 })] as never);
  apply(ws.diff(l, 0));
  assert.deepEqual(['e_tablea', 'e_cup', 'e_bowl', 'e_jug'].map(drawn), [undefined, undefined, undefined, undefined], 'all of it');
  ws.frames([table([5_000_000, 0, 2_000_000])] as never);
  apply(ws.diff(l, 0));
  are([5, 0.75, 2], [5.2, 0.75, 2], 'put down');
  // the cup put away and set there again
  ws.frames([{ ...CUPS[0], gone: true }] as never);
  apply(ws.diff(l, 0));
  assert.equal(drawn('e_cup'), undefined, 'away');
  ws.frames([CUPS[0]] as never);
  apply(ws.diff(l, 0));
  are([5, 0.75, 2], [5.2, 0.75, 2], 'and back');
  ws.receive(part([table([3_000_000, 0, 2_000_000])]));
  apply(ws.diff(l, 0));
  are([3, 0.75, 2], [3.2, 0.75, 2], 'with the table when it moves');
});

test('what the stream no longer names is not brought back by its place moving, and what stands on a thing that is gone stays where it was', () => {
  const { ws, l, apply, drawn, are } = laid();
  // put out of sight in it (a cupboard shut): both leave the stream; the cupboard is moved
  ws.receive(part([], ['c.1', 'c.2', 'c.3']));
  apply(ws.diff(l, 0));
  assert.deepEqual([drawn('e_cup'), drawn('e_bowl')], [undefined, undefined]);
  ws.receive(part([table([4_000_000, 0, 2_000_000])]));
  assert.deepEqual((ws.diff(l, 0)!.diff.upserts as { id: string }[]).map((e) => e.id), ['e_tablea'], 'only the thing itself');
  apply(ws.diff(l, 0));
  ws.frames([table([4_500_000, 0, 2_000_000])] as never);
  apply(ws.diff(l, 0));
  assert.deepEqual([drawn('e_cup'), drawn('e_bowl')], [undefined, undefined]);
  ws.receive(part([table([5_000_000, 0, 2_000_000]), ...CUPS]));
  apply(ws.diff(l, 0));
  are([5, 0.75, 2], [5.2, 0.75, 2], 'open again: where the world has them now');
  // the table leaves the stream, the cup's record still says that it is on it: it has no place then, and is left alone
  ws.receive(part([], ['t.1']));
  apply(ws.diff(l, 0));
  assert.equal(drawn('e_tablea'), undefined);
  are([5, 0.75, 2], [5.2, 0.75, 2], 'as before');
});

test('a book picked up and put back where it was is drawn there again; one the stream no longer holds is removed', () => {
  const ws = new WorldState();
  const { l, apply } = layer([{ id: 'e_book', in: { parent: 'e_tablea', slot: 'top' }, p: [0, 0], r: 0 }, { id: 'e_cup', in: { parent: 'world' }, p: [1, 0, 2], r: 0 }] as never);
  const BOOK = { id: 'k.1', kind: 'eden:book', origin: 'e_book' };
  ws.receive({ t: 'snapshot', s: { nodes: [...ROOM, { ...BOOK, parent: 't.1', slot: 1, pos: [0, 0, 0], rot: ID }, { ...CUP, parent: 'g.1', slot: null, pos: [1_000_000, 0, 2_000_000], rot: ID }], removed: [] } });
  assert.equal(ws.diff(l, 0), null);
  ws.receive(part([{ ...BOOK, parent: 'b.1', slot: 4, pos: [0, 0, 0], rot: ID }]));
  apply(ws.diff(l, 0));
  assert.equal(l.model.entities.has('e_book'), false, 'held: not drawn on the table');
  ws.receive(part([{ ...BOOK, parent: 't.1', slot: 1, pos: [0, 0, 0], rot: ID }]));
  const back = ws.diff(l, 0)!;
  assert.deepEqual(back.diff.upserts, [{ id: 'e_book', in: { parent: 'e_tablea', slot: 'top' }, p: [0, 0], r: 0 }], 'put back on its captured spot: drawn as captured');
  apply(back);
  assert.equal(ws.diff(l, 0), null, 'drawn again: nothing more');
  // eaten, put away: the stream no longer holds it
  ws.receive(part([], ['c.1']));
  const gone = ws.diff(l, 0)!;
  assert.deepEqual(gone.diff.removes, ['e_cup']);
  apply(gone);
  assert.equal(ws.diff(l, 0), null);
});

test('a thing already in a hand in the first state the page receives is not drawn where the scene has it', () => {
  const ws = new WorldState(), { l } = layer([{ id: 'e_cup', in: { parent: 'e_tablea', slot: 'top' }, p: [0, 0], r: 0 }] as never);
  // the body comes after the cup in the snapshot: the hand is judged once every frame is in
  ws.receive({ t: 'snapshot', s: { nodes: [{ ...CUP, parent: 'b.1', slot: 4, pos: [0, 0, 0], rot: ID }, ...ROOM], removed: [] } });
  assert.deepEqual(ws.diff(l, 0)!.diff.removes, ['e_cup']);
});

test('a moved thing keeps its tilt and its door or lamp state goes in the same upsert; things that never moved make no diff', () => {
  const ws = new WorldState();
  const { l } = layer([{ id: 'e_lamp', in: { parent: 'world' }, p: [1, 0, 2], r: [0, 0.1, 0], state: { on: false } }, { id: 'e_tablea', in: { parent: 'world' }, p: [1, 0, 2] }] as never);
  const lamp = { id: 'l.1', kind: 'eden:desk_lamp', origin: 'e_lamp', fields: { 28: 0 } };
  ws.receive({ t: 'snapshot', s: { nodes: [...ROOM, { ...lamp, parent: 'g.1', slot: null, pos: [1_000_000, 0, 2_000_000], rot: ID }], removed: [] } });
  assert.equal(ws.diff(l, 0), null, 'nothing has moved or changed: the tables and the lamp as captured');
  ws.receive(part([{ ...lamp, fields: { 28: 1 }, parent: 'g.1', slot: null, pos: [2_000_000, 0, 2_000_000], rot: ID }]));
  const up = ws.diff(l, 0)!.diff.upserts as { id: string; p: number[]; r: number[]; state: unknown }[];
  assert.equal(up.length, 1);
  assert.ok(near(up[0].p, [2, 0, 2]));
  assert.deepEqual(up[0].r, [0, 0.1, 0], 'its yaw from v2, its tilt as the layer had it');
  assert.deepEqual(up[0].state, { on: true });
  ws.receive(part([], ['l.1']));
  assert.equal(ws.moved.has('e_lamp'), false, 'a removed node is no longer v2\'s word');
});

test('a cup already on the other table in the first state the page receives is drawn there; things where the scene has them are not touched', () => {
  const ws = new WorldState(), { l, apply } = layer([
    { id: 'e_cup', in: { parent: 'e_tablea', slot: 'top' }, p: [0, 0], r: 0, state: {} },
    { id: 'e_tablea', in: { parent: 'world' }, p: [1, 0, 2], r: 0 },
    { id: 'e_tableb', in: { parent: 'world' }, p: [5, 0, 2], r: Math.PI / 2 + 0.0001 },
  ] as never);
  // the captured scene's world poses (WorldModel.worldPose): the cup on table A's slot, 0.75 m up
  const poses: Record<string, { x: number; y: number; z: number; yaw: number; s: number }> = {
    e_cup: { x: 1, y: 0.75, z: 2, yaw: 0, s: 1 }, e_tablea: { x: 1, y: 0, z: 2, yaw: 0, s: 1 }, e_tableb: { x: 5.0004, y: 0, z: 2, yaw: Math.PI / 2 + 0.0001, s: 1 } };
  Object.assign(l.model, { worldPose: (e: { id: string }) => poses[e.id] });
  assert.equal(ws.diff(l, 0), null, 'nothing from the stream yet');
  ws.receive({ t: 'snapshot', s: { nodes: [...ROOM, { ...CUP, parent: 't.2', slot: null, pos: [500_000, 760_000, 0], rot: ID }], removed: [] } });
  const d = ws.diff(l, 0)!;
  assert.deepEqual((d.diff.upserts as { id: string }[]).map((e) => e.id), ['e_cup'], 'only the cup: the tables are where the scene has them, to the rounding');
  const e = d.diff.upserts[0] as { in: unknown; p: number[]; r: number };
  assert.deepEqual(e.in, { parent: 'world' });
  assert.ok(near(e.p, [5, 0.76, 1.5]) && Math.abs(e.r - Math.PI / 2) < 1e-6, `on table B: ${e.p}`);
  apply(d);
  assert.equal(ws.diff(l, 0), null, 'once drawn there, no diff again');
  // and it is followed from there as any moved thing
  ws.receive(part([{ ...CUP, parent: 't.1', slot: 1, pos: [0, 0, 0], rot: ID }]));
  apply(ws.diff(l, 0));
  assert.ok(near((l.model.entities.get('e_cup') as unknown as { p: number[] }).p, [1, 0.75, 2]), 'put back on table A');
});

test('#11832: snow is a weather of its own name, and its level is how much of it falls', () => {
  assert.deepEqual(weatherOf({ ...SKY, 75: 'souls:snow', 76: 85, 77: 60, 78: 10, 79: 7_200_000_000 }), { kind: 'snow', clouds: 0.85, rain: 0.6, wind: 0.1, fog: 0, intensity: 1 });
});

test('#5006 row 13: the creator\'s strike (field 69) is the old page\'s god strike, drawn once at its tick; a stream that repeats it makes no diff', () => {
  const ws = new WorldState(), { l, apply } = layer([]);
  const storm = { ...SKY, 75: 'souls:storm', 76: 100, 77: 90, 78: 80, 79: 7_200_000_000 };
  ws.receive(part([world({ ...storm, 69: [12_340, -8_000, 3_600_000_000] })]));
  apply(ws.diff(l, 0));
  const w = l.model.state.weather as unknown as { kind: string; strike: { x: number; z: number; tick: number } };
  assert.equal(w.kind, 'storm');
  assert.deepEqual(w.strike, { x: 12.34, z: -8, n: 0, tick: 3_600_000_000 / TICK_US });
  ws.receive(part([world({ ...storm, 69: [12_340, -8_000, 3_600_000_000] })]));
  assert.equal(ws.diff(l, 0), null, 'the same strike again: no redraw');
  ws.receive(part([world({ ...storm, 69: [0, 0, 4_000_000_000] })]));
  apply(ws.diff(l, 0));
  assert.equal((l.model.state.weather as unknown as { strike: { tick: number } }).strike.tick, 4_000_000_000 / TICK_US, 'a second strike is drawn');
  assert.equal(weatherOf({ ...SKY, 69: [1, 2] })?.strike, undefined, 'only a whole strike');
});

// A creator's move to another parent is a remove and a new place under the same origin (live Eden, 27 Nov: roof
// planters set on the ground). When the two come in different parts with a page tick between them, the layer's entity
// is gone (stashed) when the new node is first compared: it is compared with the stashed entity, and drawn where v2 has it.
test('a thing removed in one part and placed again under its origin in a later part is drawn at the new place', () => {
  const ws = new WorldState(), { l, apply } = layer([
    { id: 'e_cup', in: { parent: 'e_tablea', slot: 'top' }, p: [0, 0], r: 0 },
    { id: 'e_tablea', in: { parent: 'world' }, p: [1, 0, 2], r: 0 },
    { id: 'e_tableb', in: { parent: 'world' }, p: [5, 0, 2], r: Math.PI / 2 },
  ] as never);
  const poses: Record<string, { x: number; y: number; z: number; yaw: number; s: number }> = {
    e_cup: { x: 1, y: 0.75, z: 2, yaw: 0, s: 1 }, e_tablea: { x: 1, y: 0, z: 2, yaw: 0, s: 1 }, e_tableb: { x: 5, y: 0, z: 2, yaw: Math.PI / 2, s: 1 } };
  Object.assign(l.model, { worldPose: (e: { id: string }) => poses[e.id] });
  ws.receive({ t: 'snapshot', s: { nodes: [...ROOM, { ...CUP, parent: 't.1', slot: 1, pos: [0, 0, 0], rot: ID }], removed: [] } });
  apply(ws.diff(l, 0));
  assert.ok(l.model.entities.has('e_cup'), 'as captured');
  ws.receive(part([], ['c.1']));
  apply(ws.diff(l, 0));
  assert.equal(l.model.entities.has('e_cup'), false, 'removed: gone from the layer');
  ws.receive(part([{ ...CUP, id: 'c.2', parent: 'g.1', slot: null, pos: [8_000_000, 0, 3_000_000], rot: ID }]));
  const d = ws.diff(l, 0)!;
  const e = d.diff.upserts[0] as { id: string; in: unknown; p: number[] };
  assert.equal(e.id, 'e_cup');
  assert.deepEqual(e.in, { parent: 'world' });
  assert.ok(near(e.p, [8, 0, 3]), `on the ground where v2 placed it, not back on the table: ${e.p}`);
  apply(d);
  assert.equal(ws.diff(l, 0), null, 'once drawn there, no diff again');
});

test('#8148: the open ground\'s palette set on v2 redraws the layer\'s ground with the part that says it, and back on its undo', () => {
  const ground = (palette?: string) => ({ id: 'g.1', kind: 'eden:ground@ab', parent: 'w.1', tiles: [], ...(palette ? { groundPalette: palette } : {}) });
  const ws = new WorldState(), { l, apply } = layer([]);
  (l.model.state as { ground?: { palette?: string } }).ground = { palette: 'meadow' };
  assert.equal(ws.diff(l, 0), null, 'no ground shown yet: drawn as the layer has it');
  ws.receive(part([ground('souls:meadow')]));
  assert.equal(ws.diff(l, 0), null, 'the layer draws it already');
  ws.receive(part([ground('souls:desert')]));
  const d = ws.diff(l, 0)!;
  assert.deepEqual(d.diff.world, { ground: { palette: 'desert' } }, 'the ground alone: the weather is not sent');
  assert.equal(d.tick, 500_000 / TICK_US, 'drawn when the picture reaches the part that says it');
  apply(d);
  assert.equal((l.model.state as { ground?: { palette?: string } }).ground?.palette, 'desert');
  assert.equal(ws.diff(l, 0), null, 'once drawn, no diff again');
  ws.receive(part([ground()]));
  apply(ws.diff(l, 0));
  assert.equal((l.model.state as { ground?: { palette?: string } }).ground?.palette, 'meadow', 'undone to none: the captured scene\'s ground (#8295)');
  assert.equal(ws.diff(l, 0), null);
  ws.receive(part([ground('souls:lava')]));
  assert.equal(ws.diff(l, 0), null, 'a name the list does not hold reads as none');
  ws.receive(part([{ ...ground('souls:snow'), tiles: undefined, kind: 'eden:bench' }]));
  assert.equal(ws.diff(l, 0), null, 'only the open ground\'s palette');
});

test('#11318: the sky\'s palette set on v2 reaches a page that is open, with the part that says it, and its undo takes it back', () => {
  const world = (palette?: unknown) => ({ id: 'w.1', kind: 'souls:world@ab', parent: null, sky: { 60: 86_400, ...(palette === undefined ? {} : { 89: palette }) } });
  const ws = new WorldState(), { l, apply } = layer([]), state = () => l.model.state as { sky?: { palette?: string; sun?: number } };
  state().sky = { palette: 'eden-summer', sun: 0.6 };
  ws.receive(part([world()])); apply(ws.diff(l, 0)); // the weather
  assert.equal(state().sky?.palette, 'eden-summer', 'a world that names none: drawn as the layer has it');
  assert.equal(ws.diff(l, 0), null);
  ws.receive(part([world('souls:mars-desert')]));
  const d = ws.diff(l, 0)!;
  assert.deepEqual(d.diff.world, { sky: { palette: 'mars-desert', sun: 0.6 } }, 'the palette alone; the rest of the sky stays');
  assert.equal(d.tick, 500_000 / TICK_US, 'drawn when the picture reaches the part that says it');
  apply(d);
  assert.equal(state().sky?.palette, 'mars-desert');
  assert.equal(ws.diff(l, 0), null, 'once drawn, no diff again');
  ws.receive(part([world([])]));
  apply(ws.diff(l, 0));
  assert.equal(state().sky?.palette, 'clear-day', 'undone to none');
  assert.equal(ws.diff(l, 0), null);
});

test('#11569: a world\'s own colours reach a page that is open, beside its palette, and are gone with their undo', () => {
  const rows = [['mood:horizon', 0xffb0c0]], world = (mood?: unknown) => ({ id: 'w.1', kind: 'souls:world@ab', parent: null, sky: { 60: 86_400, ...(mood === undefined ? {} : { 176: mood }) } });
  const ws = new WorldState(), { l, apply } = layer([]), sky = () => (l.model.state as { sky?: { palette?: string; mood?: unknown } }).sky;
  (l.model.state as { sky?: unknown }).sky = { palette: 'eden-summer' };
  ws.receive(part([world()])); apply(ws.diff(l, 0));
  assert.deepEqual(sky(), { palette: 'eden-summer' });
  ws.receive(part([world(rows)]));
  const d = ws.diff(l, 0)!;
  assert.deepEqual(d.diff.world, { sky: { palette: 'eden-summer', mood: rows } });
  apply(d); assert.equal(ws.diff(l, 0), null, 'once drawn, no diff again');
  ws.receive(part([world([])])); apply(ws.diff(l, 0));
  assert.equal(sky()?.mood, null); assert.equal(ws.diff(l, 0), null);
});

test('#11569: a creator\'s fog comes with the weather it was set with, and goes with it', () => {
  const at = (more: Record<number, unknown>) => weatherOf({ 60: 86_400, 75: 'souls:clear', 76: 10, 77: 0, 78: 5, 79: 9_000, ...more })!.fog;
  assert.equal(at({}), 0);
  assert.equal(at({ 178: [40, 9_000] }), 0.4);
  assert.equal(at({ 178: [40, 8_000] }), 0, 'of an earlier weather');
  assert.equal(at({ 178: [] }), 0);
  assert.equal(at({ 75: 'souls:fog' }), 1);
  assert.equal(at({ 75: 'souls:fog', 178: [30, 9_000] }), 0.3, 'as thick as was said');
});

test('#11569: a ground\'s own colours lie over its palette, or over the captured one where it names none', () => {
  const red = '~~9c3b22~~';
  for (const [captured, named, want] of [['meadow', 'souls:desert', 'desert'], ['meadow', '', 'meadow'], [undefined, '', 'grass']] as const) {
    const { says, shown } = groundLayer(captured);
    says(named + red); assert.equal(shown(), want + red);
    says(undefined); assert.equal(shown(), captured);
  }
});

test('#11569: a place\'s own ground colours come and go with the place, over whatever ground lies open', () => {
  const { l, apply } = layer([]), ws = new WorldState(), shown = () => (l.model.state as { ground?: { palette?: string } }).ground?.palette;
  (l.model.state as { ground?: unknown }).ground = { palette: 'desert' };
  const yard = (rows?: unknown) => ({ id: 'y.1', kind: 'souls:yard@ab', parent: 'g.1', outline: [[0, 0], [4_000, 0], [4_000, 4_000]], ...(rows ? { ownColours: rows } : {}) });
  const says = (nodes: unknown[], removed: string[] = []) => { ws.receive({ ...part(nodes as never[]), p: { ...(part(nodes as never[]) as unknown as { p: object }).p, removed } } as never); apply(ws.diff(l, 0)); };
  says([yard([['ground:base', 0x9c3b22]]), { id: 'g.1', kind: 'eden:ground@ab', parent: 'w.1', tiles: [] }]);
  assert.equal(shown(), 'desert~~~~~.9c3b22..@0,0 4,0 4,4');
  assert.equal(ws.diff(l, 0), null, 'once drawn, no diff again');
  says([yard()]); assert.equal(shown(), 'desert', 'undone');
  says([yard([['ground:base', 0x9c3b22]])]); says([], ['y.1']);
  assert.equal(shown(), 'desert', 'gone with its place');
});

test('#11569: snow laid on a place by its kind\'s name colours the ground there as a colour given does, and goes with it', () => {
  const { l, apply } = layer([]), ws = new WorldState(), shown = () => (l.model.state as { ground?: { palette?: string } }).ground?.palette;
  (l.model.state as { ground?: unknown }).ground = { palette: 'meadow' };
  Object.assign(KIND_COVER, { 'souls:drift': { cover: 'ground', palettes: ['snow'] }, 'souls:pit': { cover: 'ground', palettes: ['sand'] } });
  const laid = (id: string, kind: string) => ({ id, kind: `${kind}@ab`, parent: 'g.1', outline: [[0, 0], [4_000, 0], [4_000, 4_000]] });
  const says = (nodes: unknown[], removed: string[] = []) => { ws.receive({ ...part(nodes as never[]), p: { ...(part(nodes as never[]) as unknown as { p: object }).p, removed } } as never); apply(ws.diff(l, 0)); };
  try {
    says([{ id: 'g.1', kind: 'eden:ground@ab', parent: 'w.1', tiles: [] }, laid('p.1', 'souls:pit')]); assert.equal(shown(), 'meadow', 'other ground laid there is drawn as ever');
    says([laid('d.1', 'souls:drift')]); assert.equal(shown(), 'meadow~~~~~.f2f4f6..@0,0 4,0 4,4');
    says([], ['d.1']); assert.equal(shown(), 'meadow');
  } finally { delete KIND_COVER['souls:drift']; delete KIND_COVER['souls:pit']; }
});

/** A layer whose scene came with a ground palette (or none), and a stream's open ground that names one (or none). */
function groundLayer(palette?: string, fromStream = false) {
  const { l, apply } = layer([]), state = () => (l.model.state as { ground?: { palette?: string } });
  if (palette) state().ground = { palette };
  (l as LayerLike).fromStream = fromStream;
  const ws = new WorldState(), shown = () => state().ground?.palette;
  const says = (p?: string) => { ws.receive(part([{ id: 'g.1', kind: 'eden:ground@ab', parent: 'w.1', tiles: [], ...(p ? { groundPalette: p } : {}) }])); const d = ws.diff(l, 0); apply(d); return d; };
  return { says, shown };
}

test('#8295: a captured scene\'s ground is kept while the stream\'s open ground names no palette', () => {
  const { says, shown } = groundLayer('desert');
  assert.equal(says(), null, 'field 103 never set: no ground change');
  assert.equal(shown(), 'desert');
});

test('#8295: a creator\'s palette wins over the captured one, and its undo (the empty list) goes back to it', () => {
  const { says, shown } = groundLayer('desert');
  says();
  assert.deepEqual(says('souls:snow')!.diff.world, { ground: { palette: 'snow' } });
  assert.equal(shown(), 'snow');
  assert.deepEqual(says()!.diff.world, { ground: { palette: 'desert' } });
  assert.equal(shown(), 'desert');
  assert.equal(says(), null, 'once drawn, no diff again');
});

test('#8295: with no captured palette the ground is the default, as is a scene built from the stream once its palette is undone', () => {
  const bare = groundLayer();
  assert.equal(bare.says(), null);
  bare.says('souls:snow');
  bare.says();
  assert.equal(bare.shown(), undefined);
  const streamed = groundLayer('desert', true);
  assert.equal(streamed.says('souls:desert'), null);
  streamed.says();
  assert.equal(streamed.shown(), undefined, 'the stream\'s own palette is not a captured one');
});

test('#9129: a thing the world\'s own scene draws shows the slide of its deck that its count names', async () => {
  const { wordsOf, forgetAllText } = await import('../gen-mesh/kits/slide.ts');
  forgetAllText();
  // the build's state table: the deck's text field (34) names the int field (35) that says which slide
  const kinds = { 'eden:talk': { slide: [34, 'text', null, [], 35], shown: [35, 'int', 0] } } as Parameters<typeof thingState>[1];
  const deck = 'Tides\n---\nSprings\n---\nNeaps';
  const at = (shown: number | undefined, text: string | null = deck) => thingState({ ...node('a.1', 'eden:talk@ab', 'e_talk', shown === undefined ? {} : { 35: shown }), texts: { 34: text } } as Parameters<typeof thingState>[0], kinds);
  at(1); assert.equal(wordsOf('e_talk', 'slide'), 'Tides');
  at(3); assert.equal(wordsOf('e_talk', 'slide'), 'Neaps');
  at(4); assert.equal(wordsOf('e_talk', 'slide'), null, 'past the end: an empty face');
  at(undefined, 'One slide'); assert.equal(wordsOf('e_talk', 'slide'), 'One slide', 'no count: the text as one slide');
  forgetAllText();
});

/** A world that came over from the old engine: a captured scene of a path, a pond, a house, a door and a counter in the house,
 *  and the stream that says how they are now. */
function oldScene() {
  const HOUSE = { id: 'e_house1', def: 'core-townhouse@1', params: { wall: '#efe9dc' }, in: { parent: 'world' }, p: [20, 0, 0], r: 0 };
  const PATH = { id: 'e_path1', def: 'core-footpath@1', params: { width: 4, material: 'stone' }, shape: { path: [[0, 0], [0, 10]] }, in: { parent: 'world' } };
  const POND = { id: 'e_pond1', def: 'core-pond@1', params: { reeds: true }, shape: { area: [[0, 0], [4, 0], [4, 4]] }, in: { parent: 'world' } };
  const COUNTER = { id: 'e_count1', def: 'core-workbench@1', in: { parent: 'e_house1', slot: 'kitchen' }, p: [0, 0, 1], r: 0 }, MAN = { id: 'h_0000000001', def: 'core/humanoid@1', in: { parent: 'world' }, p: [1, 0, 1] };
  const { l, apply } = layer([HOUSE, PATH, POND, COUNTER, MAN] as never);
  Object.assign(l.model, { worldPose: (e: { p?: number[]; r?: number }) => ({ x: e.p![0], y: e.p![1], z: e.p![2], yaw: e.r ?? 0, s: 1 }) });
  const g = { parent: 'g.1', pos: [0, 0, 0], rot: ID };
  const house = { ...g, id: 'n.1', kind: 'eden:townhouse@a', origin: 'e_house1', def: 'core-townhouse@1', pos: [20_000_000, 0, 0] }, counter = { ...g, id: 'n.4', kind: 'eden:workbench@a', origin: 'e_count1', def: 'core-workbench@1', pos: [0, 0, 1_000_000] };
  const path = (line: number[][], more: object = {}) => ({ ...g, id: 'n.2', kind: 'eden:footpath@a', origin: 'e_path1', def: 'core-footpath@1', line, ...more });
  const pond = (outline: number[][], def = 'core-pond@1') => ({ ...g, id: 'n.3', kind: 'eden:pond@a', origin: 'e_pond1', def, outline });
  const ws = new WorldState();
  ws.makes = () => ({ entities: [], defs: [{ ref: 'core-footpath@2' }] });
  const shows = (nodes: object[]) => ws.receive({ t: 'snapshot', s: { nodes: [{ id: 'w.1', kind: 'souls:world', parent: null }, { id: 'g.1', kind: 'eden:ground', parent: 'w.1', tiles: [], pos: [0, 0, 0], rot: ID }, ...nodes], removed: [] } } as never);
  return { ws, l, apply, shows, house, counter, path, pond, drawn: (id: string) => l.model.entities.get(id) as unknown as typeof PATH | undefined, was: { HOUSE, PATH, POND, COUNTER } };
}
const OLD_LINE = [[0, 0], [0, 10_000]], NEW_LINE = [[0, 0], [3000, 5000], [3000, 10_000]], OLD_RING = [[0, 0], [4000, 0], [4000, 4000]];

test('on a world with a captured scene, what was changed before the page opened is drawn as the world has it, in its own looks; the rest is left', () => {
  const { ws, l, apply, shows, house, counter, path, pond, drawn, was } = oldScene();
  shows([house, counter, path(NEW_LINE), pond([[0, 0], [6000, 0], [6000, 6000]], 'core-pond@2')]);
  const d = ws.diff(l, 0)!;
  assert.deepEqual((d.diff.upserts as { id: string }[]).map((e) => e.id).sort(), ['e_path1', 'e_pond1'], 'only what is another now');
  assert.deepEqual(d.diff.removes, []);
  apply(d);
  assert.deepEqual(drawn('e_path1'), { ...was.PATH, shape: { path: [[0, 0], [3, 5], [3, 10]] } }, 'its new line, still 4 m of stone');
  assert.deepEqual(drawn('e_pond1'), { ...was.POND, def: 'core-pond@2', shape: { area: [[0, 0], [6, 0], [6, 6]] } }, 'its new shore and the newer def its record names, its reeds as they were');
  assert.equal(drawn('e_house1'), was.HOUSE as unknown, 'the unchanged house is not touched');
  assert.equal(ws.diff(l, 0), null, 'once drawn, no diff again');
  // the layer loads its scene again (a gap in what it was sent): as the world has it again, not as the file does
  for (const e of [was.PATH, was.POND]) l.model.entities.set(e.id, e as never);
  apply(ws.diff(l, 0));
  assert.deepEqual(drawn('e_path1')!.shape, { path: [[0, 0], [3, 5], [3, 10]] });
  assert.equal(ws.diff(l, 0), null);
});

test('on such a world a path changed while the page is open is drawn so, and its undo gives the scene\'s own back', () => {
  const { ws, l, apply, shows, house, counter, path, pond, drawn, was } = oldScene();
  shows([house, counter, path(OLD_LINE), pond(OLD_RING)]);
  assert.equal(ws.diff(l, 0), null, 'nothing has changed: nothing is sent');
  ws.receive(part([path(NEW_LINE, { def: 'core-footpath@2', lineWidth: 2000 })]));
  const d = ws.diff(l, 0)!; apply(d);
  assert.deepEqual(d.diff.defs, [{ ref: 'core-footpath@2' }], 'with a def the page does not hold');
  assert.equal(d.tick, 500_000 / TICK_US, 'drawn when the picture reaches the part that says it');
  assert.equal(d.diff.upserts.length, 1);
  assert.deepEqual(drawn('e_path1'), { ...was.PATH, def: 'core-footpath@2', params: { width: 2, material: 'stone' }, shape: { path: [[0, 0], [3, 5], [3, 10]] } });
  ws.receive(part([path(NEW_LINE, { params: { width: 3, material: 'sand' } })])); apply(ws.diff(l, 0));
  assert.deepEqual(drawn('e_path1')!.params, { width: 3, material: 'sand' }, 'what its record says of its look wins');
  ws.receive(part([path(OLD_LINE)])); apply(ws.diff(l, 0));
  assert.deepEqual(drawn('e_path1'), was.PATH);
  assert.equal(ws.diff(l, 0), null);
});

test('on such a world a path taken away while the page is open goes, and is drawn as the world has it when it is back', () => {
  const { ws, l, apply, shows, house, counter, path, pond, drawn } = oldScene();
  shows([house, counter, path(NEW_LINE), pond(OLD_RING)]); apply(ws.diff(l, 0));
  ws.receive(part([], ['n.2'])); apply(ws.diff(l, 0));
  assert.equal(drawn('e_path1'), undefined);
  assert.equal(ws.diff(l, 0), null);
  ws.receive(part([{ ...path(NEW_LINE), id: 'n.9' }])); apply(ws.diff(l, 0)); apply(ws.diff(l, 0));
  assert.deepEqual(drawn('e_path1')!.shape, { path: [[0, 0], [3, 5], [3, 10]] }, 'an undo gives it another node');
  assert.equal(ws.diff(l, 0), null);
});

test('on such a world an edit\'s early rows and a line that breaks neither undo nor double a path', () => {
  const { ws, l, apply, shows, house, counter, path, pond, drawn } = oldScene(), LINE = { path: [[0, 0], [3, 5], [3, 10]] }, paths = () => [...l.model.entities.values()].filter((e) => (e as { def?: string }).def?.startsWith('core-footpath'));
  // its creator's own edit, seen before its part, also before the first picture of the world
  ws.receive({ t: 'early', e: { nodes: [path(NEW_LINE)], removed: [] } } as never); apply(ws.diff(l, 0));
  assert.deepEqual(drawn('e_path1')!.shape, LINE);
  shows([house, counter, path(NEW_LINE), pond(OLD_RING)]); assert.equal(ws.diff(l, 0), null, 'the world says the same: nothing again');
  const p = part([path(NEW_LINE)]) as { t: 'part'; p: object };
  ws.receive({ ...p, p: { ...p.p, early: { nodes: [], removed: [], settled: ['n.2'] } } } as never); assert.equal(ws.diff(l, 0), null, 'nor when its part has come');
  // the line breaks, and comes back with the whole world again
  ws.receive({ t: 'error', message: 'lost' } as never); assert.equal(ws.diff(l, 0), null);
  shows([house, counter, path(NEW_LINE), pond(OLD_RING)]); assert.equal(ws.diff(l, 0), null);
  assert.equal(paths().length, 1); assert.deepEqual(drawn('e_path1')!.shape, LINE);
});

test('on such a world what was taken away before the page opened is not drawn, and is again once it is back; a path taken away goes', () => {
  const { ws, l, apply, shows, house, counter, path, pond, drawn } = oldScene();
  // a thing the page itself has from the stream is not the scene's
  l.model.entities.set('e_v1abc', { id: 'e_v1abc', by: 'v2', in: { parent: 'world' }, p: [3, 0, 3] } as never);
  shows([house, pond(OLD_RING)]);
  const d = ws.diff(l, 0)!; apply(d);
  assert.deepEqual([...d.diff.removes].sort(), ['e_count1', 'e_path1'], 'not the house, the pond, the page\'s own or a body');
  assert.equal(ws.diff(l, 0), null);
  ws.receive(part([counter, path(NEW_LINE)])); apply(ws.diff(l, 0)); apply(ws.diff(l, 0));
  assert.ok(drawn('e_count1'), 'an undo: back');
  assert.deepEqual(drawn('e_path1')!.shape, { path: [[0, 0], [3, 5], [3, 10]] }, 'back as the world has it');
  ws.receive(part([], ['n.2'])); apply(ws.diff(l, 0));
  assert.equal(drawn('e_path1'), undefined, 'taken away while the page is open');
  assert.equal(ws.diff(l, 0), null);
});

test('what was taken away before goes unseen: under the arrival, or once the camera has turned from it', () => {
  const { ws, l, apply, shows, house, path, pond, drawn } = oldScene(); let covered = false, seen: (x: number, z: number) => boolean = () => true;
  ws.covered = () => covered;
  (l as LayerLike).viewer = { frustum: { intersectsSphere: ({ center }) => seen(center.x, center.z) } };
  shows([house, path(OLD_LINE), pond(OLD_RING)]);
  assert.equal(ws.diff(l, 0), null, 'the world is shown and the camera is on it: it stays');
  assert.ok(drawn('e_count1'));
  const view = (l as LayerLike).viewer; (l as LayerLike).viewer = null; assert.equal(ws.diff(l, 0), null, 'nobody knows where the camera looks: it stays'); (l as LayerLike).viewer = view;
  seen = (x) => x > 5; apply(ws.diff(l, 0)); assert.equal(drawn('e_count1'), undefined, 'the camera has turned');
  // in a small kitchen the camera stands 2.2 m from it and looks the other way: the thing's own box says it is out of view
  const k = oldScene(), nearest = (edge: number) => ({ frustum: { intersectsSphere: (o: { center: { x: number; z: number }; radius: number }) => o.center.z + o.radius > edge } });
  k.ws.covered = () => false; Object.assign(k.l.model, { resolvedDef: () => ({ size: { box: [1.77, 1.5, 0.795] } }) }); (k.l as LayerLike).viewer = nearest(2.5) as never;
  k.shows([k.house, k.path(OLD_LINE), k.pond(OLD_RING)]); assert.equal(k.ws.diff(k.l, 0), null, 'a part of it is still in view');
  (k.l as LayerLike).viewer = nearest(3.2) as never; k.apply(k.ws.diff(k.l, 0)); assert.equal(k.drawn('e_count1'), undefined);
  const b = oldScene(); (b.l as LayerLike).viewer = { frustum: { intersectsSphere: () => true } }; b.ws.covered = () => covered; covered = true;
  b.shows([b.house, b.path(OLD_LINE)]); b.apply(b.ws.diff(b.l, 0));
  assert.deepEqual([b.drawn('e_count1'), b.drawn('e_pond1')], [undefined, undefined], 'under the arrival at once, a pond too');
  // back before it was taken out: nothing happens to it
  const c = oldScene(); (c.l as LayerLike).viewer = { frustum: { intersectsSphere: () => true } }; c.ws.covered = () => false;
  c.shows([c.house, c.path(OLD_LINE), c.pond(OLD_RING)]); assert.equal(c.ws.diff(c.l, 0), null);
  c.ws.receive(part([c.counter])); c.ws.covered = () => true; c.ws.diff(c.l, 0); assert.ok(c.drawn('e_count1'));
});

test('a pond or a path taken away before is not seen to go either: the whole of its outline counts, and it lies on the ground', () => {
  const eyes = (eye: [number, number, number], to: [number, number, number]) => { const c = new THREE.PerspectiveCamera(50, 1.6, 0.1, 500); c.position.set(...eye); c.lookAt(...to); c.updateMatrixWorld(true);
    return { frustum: new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(c.projectionMatrix, c.matrixWorldInverse)) }; };
  const a = oldScene(); a.ws.covered = () => false; Object.assign(a.was.POND.shape, { area: [[0, 0], [80, 0], [80, 80], [0, 80]] });
  (a.l as LayerLike).viewer = eyes([40, 20, 40], [40, 0, 40.1]); // over its middle: none of its edges is in the picture
  a.shows([a.house, a.counter, a.path(OLD_LINE)]); assert.equal(a.ws.diff(a.l, 0), null);
  (a.l as LayerLike).viewer = eyes([40, 20, -30], [40, 18, -90]); a.apply(a.ws.diff(a.l, 0)); assert.equal(a.drawn('e_pond1'), undefined);
  const b = oldScene(); b.ws.covered = () => false; Object.assign(b.l.model, { terrain: { sample: () => 20 } });
  (b.l as LayerLike).viewer = eyes([-14, 21.7, 5], [0, 20, 5]); // the path lies 20 m up, in front of the camera
  b.shows([b.house, b.counter, b.pond(OLD_RING)]); assert.equal(b.ws.diff(b.l, 0), null);
  (b.l as LayerLike).viewer = eyes([-14, 21.7, 5], [-60, 20, 5]); b.apply(b.ws.diff(b.l, 0)); assert.equal(b.drawn('e_path1'), undefined);
});

test('nothing of a captured scene is taken for gone before the stream has shown the whole world', () => {
  const never = oldScene();
  assert.equal(never.ws.diff(never.l, 0), null, 'a line that says nothing: the scene stands');
  const { ws, l, apply, shows, house, path, pond, drawn } = oldScene(), all = [...l.model.entities.keys()], stands = (why: string) => { assert.equal(ws.diff(l, 0), null, why); assert.deepEqual([...l.model.entities.keys()], all, why); };
  ws.receive(part([house])); stands('a part says what changed, not what there is');
  ws.receive({ t: 'early', e: { nodes: [pond(OLD_RING)], removed: [] } } as never); stands('nor do an edit\'s early rows');
  ws.receive({ t: 'snapshot', s: { nodes: [], removed: [] } }); stands('nor a picture without its world');
  shows([house, pond(OLD_RING), path(OLD_LINE)]); apply(ws.diff(l, 0));
  assert.equal(drawn('e_count1'), undefined, 'the whole world, and no counter in it');
  ws.receive({ t: 'pointer' } as never); ws.receive({ t: 'error' } as never); assert.equal(ws.diff(l, 0), null, 'a line that breaks later changes nothing');
});

test('a scene made from the stream is left as it was: nothing is compared with it', () => {
  const b = oldScene(); (b.l as LayerLike).fromStream = true;
  b.shows([b.house, b.path(NEW_LINE)]); assert.equal(b.ws.diff(b.l, 0), null);
});
