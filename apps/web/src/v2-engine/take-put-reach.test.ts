// #8364: a take or a put is one tick in the world (its transfer record: the thing into the hand, or out of it, at that
// time). The page draws the hand at the thing where it rests, the world's place: at a take the hand reaches the thing's
// grip where the thing lies, and the hand holds it from the take's own time; at a put the hand carries it to where the
// world sets it, to the put's own time. A take and a put of a thing that is not food: a cup, on a table's slots.
import test from 'node:test';
import assert from 'node:assert/strict';
import { V2Bridge } from './bridge.ts';
import { setKindEntries } from './kind-entries.ts';
import { entityWithLook, defaultLookOf, seededLooksReady } from './take-bodies.ts';
import { REACH, REACH_HOLD, REACH_IN, REACH_OUT } from './take-gestures.ts';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
await seededLooksReady();

const Q = 2 ** 30, T0 = 1_000_000_000_000, HALF = Math.round(Math.SQRT1_2 * Q), E = entityWithLook('v2_b_7', defaultLookOf('b.7'));
const CUP = 'fixture:cup@1', TABLE = 'fixture:table@1', enc = (v: unknown) => new TextEncoder().encode(JSON.stringify(v));
/** The cup's grip, 60 mm up its side; the table's two places for things, 750 mm up, 0.8 m apart. */
const CUP_ENTRY = { owner: 'thing', points: { grip: { role: 'grip', at_mm: [40, 60, 0] }, rim: { role: 'contact', at_mm: [0, 95, 0] }, over: { role: 'hand_over', at_mm: [-40, 20, 0] } } };
/** Whose hand slot 5 is: a reach is told by its hand (`takenAt`). */
const FAMILY = { kind: 'souls:body@1', resources: [{ name: 'souls:hand-left', class: 2 as const, slot: 4 }, { name: 'souls:hand-right', class: 2 as const, slot: 5 }] };
const TAKE = T0 + 1_300_000, PUT = T0 + 3_200_000, IN_HAND: [number, number, number] = [0, 0, 100_000];

/** `lent`: the cup is of a kind with no entry of its own and borrows that one (field 27). */
function play(lent?: string) {
  const b = new V2Bridge({ rulesVersion: 'take-put/1' });
  const node = (id: string, parent: string | null, kind: string, pos: number[], extra = {}) => ({ id, parent, kind, pos: pos as [number, number, number], slot: null as number | null, rot: [Q, 0, 0, 0] as [number, number, number, number], at: null, ...extra });
  const cup = node('c.1', 't.1', lent ? 'fixture:mars_cup@2' : CUP, [0, 0, 0], { slot: 1, ...(lent ? { fields: { 27: lent } } : {}) });
  b.receive({ t: 'snapshot', s: { nodes: [node('w.0', null, 'souls:place@1', [0, 0, 0], { family: FAMILY }),
    node('k.1', null, 'souls:kind@1', [0, 0, 0], { defines: CUP, entry: enc(CUP_ENTRY) }),
    node('t.1', 'w.0', TABLE, [0, 0, 0], { slots: [[1, -400, 750, 0, 0, 1], [2, 400, 750, 0, 0, 1]] }),
    // the body stands at the table's side, turned a quarter about +y (its +z along the world's +x)
    node('b.7', 'w.0', 'souls:body@1', [0, 0, 600_000], { soul: 'fixture-soul', rot: [HALF, 0, HALF, 0], at: T0 }), cup], removed: [] } as never });
  for (let n = 0; n < 16; n++) b.receive({ t: 'part', p: { number: n, from: T0 + n * 500_000, to: T0 + (n + 1) * 500_000, removed: [], samples: [],
    nodes: n === 2 ? [{ ...cup, parent: 'b.7', slot: 5, pos: IN_HAND }] : n === 6 ? [{ ...cup, slot: 2 }] : [],
    carryChanges: n === 2 ? [{ at: TAKE, node: 'c.1', pose: { parent: 'b.7', slot: 5, pos: IN_HAND, rot: [Q, 0, 0, 0] } }]
      : n === 6 ? [{ at: PUT, node: 'c.1', pose: { parent: 't.1', slot: 2, pos: [0, 0, 0], rot: [Q, 0, 0, 0] } }] : [],
    // the form that takes or puts ends on that tick (its run's end), as a take or a put at a form's end does
    runEnds: n === 2 ? [{ body: 'b.7', at: TAKE }] : n === 6 ? [{ body: 'b.7', at: PUT }] : [] } as never });
  const takes = b.view.takes.chunks.map((c) => c.take as unknown as Take);
  return (us: number) => {
    const tick = Math.round(us / 50_000), t = takes.find((x) => x.startTick <= tick && tick < x.startTick + x.ticks)!;
    assert.ok(t, `a chunk holds ${(us - T0) / 1e6} s`);
    const e = sampleTake(t, (tick - t.startTick) * 0.05).entities[E]!;
    return { activity: e.activity, ...(e.state as Record<string, unknown>) } as Record<string, unknown> & { activity?: string };
  };
}
const near = (p: unknown, want: number[], what: string) => {
  assert.ok(Array.isArray(p) && p.length === 3 && p.every((v, i) => Math.abs(v - want[i]) < 1e-6), `${what}: ${JSON.stringify(p)}, not ${JSON.stringify(want)}`);
};
const held = (s: Record<string, unknown>) => ((s.heldEntries as { entries?: { id: string }[] } | undefined)?.entries ?? []).map((e) => e.id);

test('#8364: at a take the hand reaches the cup\'s grip where it rests, and holds it from the world\'s moment of the take', () => {
  const at = play();
  assert.notEqual(at(TAKE - REACH_IN - 50_000).activity, REACH, 'no reach before it begins');
  assert.equal(at(TAKE - REACH_IN).activity, REACH, 'the reach begins REACH_IN before the take');
  // the grip [0.04, 0.06, 0] on the table's slot 1 [-0.4, 0.75, 0], less the cup's place in the hand (0.1 m along the
  // body's +z, the world's +x)
  for (const t of [TAKE - REACH_IN, TAKE, TAKE + REACH_HOLD]) near(at(t).handAt, [-0.46, 0.81, 0], `the hand's point at ${(t - T0) / 1e6} s`);
  assert.equal(at(TAKE + REACH_HOLD).activity, REACH, 'the hand stays at the cup past the take, though the form ends on it');
  assert.deepEqual(held(at(TAKE - 50_000)), [], 'not in the hand before the take');
  assert.deepEqual(held(at(TAKE)), ['c.1'], 'in the hand from the take\'s own tick, not its part\'s end');
  const taken = at(TAKE).takenAt as { right?: unknown; given?: object } | undefined;
  assert.ok(taken?.right && !taken.given, 'and from a table is no give (#11242)');
  assert.notEqual(at(TAKE + REACH_HOLD + REACH_OUT).activity, REACH, 'and the reach is over');
});

test('#11542: a cup that borrows its entry is reached for at the borrowed grip, as it is held', () => {
  setKindEntries(new Map([['fixture:cup', enc(CUP_ENTRY)]]));
  try {
    const at = play('fixture:cup');
    for (const t of [TAKE - REACH_IN, TAKE]) near(at(t).handAt, [-0.46, 0.81, 0], `the hand's point at ${(t - T0) / 1e6} s`);
  } finally { setKindEntries(new Map()); }
});

test('#8364: at a put the hand carries the cup to where the world sets it, and holds it to the world\'s moment of the put', () => {
  const at = play();
  assert.equal(at(PUT - REACH_IN).activity, REACH);
  // the grip on slot 2 [0.4, 0.75, 0], less the cup's place in the hand as it was
  for (const t of [PUT - REACH_IN, PUT, PUT + REACH_HOLD]) near(at(t).handAt, [0.34, 0.81, 0], `the hand's point at ${(t - T0) / 1e6} s`);
  assert.equal(at(PUT + REACH_HOLD).activity, REACH, 'the hand stays where it set the cup, though the form ends on the put');
  for (const t of [PUT - REACH_IN, PUT - 50_000]) assert.deepEqual(held(at(t)), ['c.1'], `in the hand at ${(t - T0) / 1e6} s`);
  assert.deepEqual(held(at(PUT)), [], 'and let go on the put\'s own tick, not its part\'s start');
});

test('#11237: a thing given from one Soul to another: the hands meet halfway between the two at the height of a hand, and nobody goes down', () => {
  const CHAIR = 'fixture:chair@1';
  type Who = { parent?: string; slot?: number; pos?: number[]; m?: number };
  const give = (giver: Who, taker: Who) => {
    const b = new V2Bridge({ rulesVersion: 'take-put/1' });
    const node = (id: string, parent: string | null, kind: string, pos: number[], extra = {}) => ({ id, parent, kind, pos: pos as [number, number, number], slot: null as number | null, rot: [Q, 0, 0, 0] as [number, number, number, number], at: null, ...extra });
    const body = (id: string, w: Who, at: number[]) => node(id, w.parent ?? 'w.0', 'souls:body@1', w.pos ?? at, { slot: w.slot ?? null, soul: `soul-${id}`, at: T0, look: JSON.stringify({ height: w.m ?? 1.75 }) });
    const cup = node('c.1', 'b.7', CUP, IN_HAND, { slot: 5 });
    b.receive({ t: 'snapshot', s: { nodes: [node('w.0', null, 'souls:place@1', [0, 0, 0], { family: FAMILY }),
      node('k.1', null, 'souls:kind@1', [0, 0, 0], { defines: CUP, entry: enc(CUP_ENTRY) }), node('h.1', 'w.0', CHAIR, [0, 0, 1_400_000], { slots: [[1, 0, 450, 0, 180, 1]] }),
      body('b.7', giver, [0, 0, 0]), body('b.8', taker, [0, 0, 1_400_000]), cup], removed: [] } as never });
    for (let n = 0; n < 16; n++) b.receive({ t: 'part', p: { number: n, from: T0 + n * 500_000, to: T0 + (n + 1) * 500_000, removed: [], samples: [], runEnds: [],
      nodes: n === 2 ? [{ ...cup, parent: 'b.8', slot: 5, pos: IN_HAND }] : [],
      carryChanges: n === 2 ? [{ at: TAKE, node: 'c.1', pose: { parent: 'b.8', slot: 5, pos: IN_HAND, rot: [Q, 0, 0, 0] } }] : [] } as never });
    const tick = Math.round(TAKE / 50_000), t = b.view.takes.chunks.map((c) => c.take as unknown as Take).find((x) => x.startTick <= tick && tick < x.startTick + x.ticks)!;
    const all = Object.entries(sampleTake(t, (tick - t.startTick) * 0.05).entities);
    return ['v2_b_7', 'v2_b_8'].map((id) => { const e = all.find(([k]) => k.startsWith(id))![1]!; return { activity: e.activity, ...(e.state as Record<string, unknown>) } as Record<string, unknown> & { activity?: string }; });
  };
  for (const [what, giver, taker, up] of [
    ['one standing to one standing', {}, {}, 1.05],
    // the seat is 0.45 m up, a sitter's hand 0.45 m over it: 0.9 m, and the giver's 1.05 m
    ['one standing to one sitting', {}, { parent: 'h.1', slot: 1, pos: [0, 0, 0] }, 0.975],
    ['a small one to a small one', { m: 1.5 }, { m: 1.5 }, 0.9],
    ['a small one to a tall one', { m: 1.5 }, { m: 2 }, 1.05],
  ] as [string, Who, Who, number][]) {
    const [a, c] = give(giver, taker);
    for (const [s, who, z] of [[a, 'giver', 0.66], [c, 'taker', 0.74]] as const) {
      assert.equal(s.activity, REACH, `${what}: the ${who} reaches`);
      near(s.handAt, [0, up, z], `${what}: the hand of the ${who}`);
      assert.ok(!s.lows, `${what}: the ${who} stays up`);
      // #11242: and the drawing is told that no surface is in it, for the hand that reaches
      assert.deepEqual((s.takenAt as { given?: Record<string, number> } | undefined)?.given, { right: TAKE }, `${what}: the ${who}'s reach is one of a give`);
    }
  }
});

// The layer draws a thing out of a hand. Its records reach the page about a second before the picture reaches them; a
// thing a hand takes stays where it rests until the picture reaches the take, and one a hand puts down is not drawn
// where it is set until the picture reaches the put (CarriedParts, as use-v2-souls.ts runs it five times a second, a
// picture-hands.ts on each frame). Each diff that hands it over says so (`handed`): the layer lets go of it, or draws it on
// its place, at once.
const node2 = (id: string, kind: string, parent: string | null, pos: [number, number, number], extra: object = {}) =>
  ({ id, kind, parent, slot: null as number | null, pos, rot: [Q, 0, 0, 0] as [number, number, number, number], at: null, ...extra });
const ROLL = 'fixture:roll@1', ROLL_ENTRY = { format: 'souls-entry/1', kind: 'fixture:roll', owner: 'thing',
  geometry: { bounds_mm: [120, 75, 120], parts: [{ kind: 'box', at: [0, 37, 0], size: [120, 75, 120], tint: 'crust' }], palette: { crust: '#c08040' } }, points: { grip: { role: 'grip', at_mm: [0, 40, 0] } } };
const hands = [node2('w.0', 'souls:place@1', null, [0, 0, 0]), node2('t.1', TABLE, 'w.0', [0, 0, 0], { slots: [[1, -400, 750, 0, 0, 1], [2, 400, 750, 0, 0, 1]] }),
  node2('b.7', 'souls:body@1', 'w.0', [0, 0, 600_000], { soul: 'fixture-soul' })];
const handPart = (n: number, nodes: object[], carry: object[]) => ({ t: 'part', p: { number: n, from: T0 + n * 500_000, to: T0 + (n + 1) * 500_000, nodes, removed: [], samples: [], carryChanges: carry } });
const into = (id: string, at: number, parent: string, slot: number) => ({ at, node: id, pose: { parent, slot, pos: [0, 0, 0], rot: [Q, 0, 0, 0] } });

test('#8364: a made roll stays drawn where it rests until the picture reaches its take, and is drawn where it is put from the put', async () => {
  const { CreatorKinds, entityId } = await import('./creator-kinds.ts'), { CarriedParts } = await import('./take-parts.ts');
  const kinds = new CreatorKinds(), parts = new CarriedParts(kinds), eid = entityId('r.1');
  const layer = { seq: 1, model: { entities: new Map<string, { id: string; p?: number[] }>(), defs: new Map<string, unknown>() } };
  const read = (m: object) => { const c = (m as { p?: { nodes: never[] }; s?: { nodes: never[] } }); kinds.apply((c.p ?? c.s)!.nodes, []); parts.receive(m as never); };
  /** The frame of the picture at `s` s: what the layer is given, and what it then draws. */
  const draw = (s: number) => {
    const due = parts.handsAt(T0 + s * 1e6);
    if (!due) kinds.apply(parts.frames(T0 + s * 1e6) as never, []); // the page's timer
    const d = due ? kinds.hand(layer as never, due.nodes as never, due.removed) : kinds.next(layer as never, 0);
    if (d) { layer.seq = d.seq; for (const id of d.diff.removes) layer.model.entities.delete(id); for (const e of d.diff.upserts as { id: string }[]) layer.model.entities.set(e.id, e); for (const x of d.diff.defs as { ref: string }[]) layer.model.defs.set(x.ref, x); }
    return { handed: d?.handed ?? [], at: layer.model.entities.get(eid)?.p ?? null };
  };
  const roll = node2('r.1', ROLL, 't.1', [0, 0, 0], { slot: 1 });
  read({ t: 'snapshot', s: { nodes: [...hands, node2('k.1', 'souls:kind@1', null, [0, 0, 0], { defines: ROLL, entry: enc(ROLL_ENTRY) }), roll], removed: [] } });
  assert.deepEqual(draw(0).at, [-0.4, 0.75, 0], 'on the table');
  // the take at 1.3 s, read at 0.2 s (the part ending at 1.5 s, about a second before the picture reaches it)
  read(handPart(2, [{ ...roll, parent: 'b.7', slot: 5 }], [into('r.1', TAKE, 'b.7', 5)]));
  for (const s of [0.2, 0.8, 1.2, 1.29]) assert.deepEqual(draw(s).at, [-0.4, 0.75, 0], `still where it rests at ${s} s`);
  const taken = draw(1.3);
  assert.equal(taken.at, null, 'in the hand from the take: not the layer\'s');
  assert.deepEqual(taken.handed, [eid], 'and handed over: the layer lets go of it at once');
  // the put at 3.2 s, onto slot 2, read at 2.0 s
  read(handPart(6, [{ ...roll, slot: 2 }], [into('r.1', PUT, 't.1', 2)]));
  for (const s of [2.0, 2.6, 3.19]) assert.equal(draw(s).at, null, `still in the hand at ${s} s`);
  const put = draw(3.2);
  assert.deepEqual(put.at, [0.4, 0.75, 0], 'where the world sets it, from the put');
  assert.deepEqual(put.handed, [eid], 'drawn there at once');
  assert.deepEqual(draw(4).handed, [], 'and only once');
});

test('#8364: a cup of the captured world goes into the hand at the take\'s time, and back onto the table at the put\'s', async () => {
  const { WorldState } = await import('./world-state.ts'), { CarriedParts } = await import('./take-parts.ts');
  const ws = new WorldState(), parts = new CarriedParts({ apply: () => {} });
  const entities = new Map<string, { id: string; p?: number[]; in?: { parent: string } }>([['e_cup', { id: 'e_cup', in: { parent: 'world' }, p: [-0.4, 0.75, 0], r: 0 } as never]]);
  const layer = { seq: 1, model: { entities } };
  const read = (m: object) => { parts.receive(m as never); ws.receive(m as never); };
  const draw = (s: number) => {
    const due = parts.handsAt(T0 + s * 1e6);
    if (!due) ws.frames(parts.frames(T0 + s * 1e6) as never);
    const d = due ? ws.hand(layer as never, due.nodes as never, due.removed) : ws.next(layer as never, 0);
    if (d) { layer.seq = d.seq; for (const id of d.diff.removes) entities.delete(id); for (const e of d.diff.upserts as { id: string }[]) entities.set(e.id, e as never); }
    return { handed: d?.handed ?? [], at: entities.get('e_cup')?.p ?? null };
  };
  const cup = node2('c.1', 'eden:cup@1', 't.1', [0, 0, 0], { slot: 1, origin: 'e_cup' });
  read({ t: 'snapshot', s: { nodes: [...hands, cup], removed: [] } });
  assert.deepEqual(draw(0).at, [-0.4, 0.75, 0]);
  read(handPart(2, [{ ...cup, parent: 'b.7', slot: 5 }], [into('c.1', TAKE, 'b.7', 5)]));
  for (const s of [0.2, 1.2]) assert.deepEqual(draw(s).at, [-0.4, 0.75, 0], `on the table at ${s} s`);
  const taken = draw(1.3);
  assert.equal(taken.at, null, 'in the hand from the take');
  assert.deepEqual(taken.handed, ['e_cup']);
  read(handPart(6, [{ ...cup, slot: 2 }], [into('c.1', PUT, 't.1', 2)]));
  for (const s of [2.0, 3.0]) assert.equal(draw(s).at, null, `in the hand at ${s} s`);
  const put = draw(3.2);
  assert.deepEqual(put.at, [0.4, 0.75, 0], 'on the table\'s other place, from the put');
  assert.deepEqual(put.handed, ['e_cup']);
});

test('two takes, or a put and a take, in one part: each thing is in the hand from its own time', () => {
  const cup = (id: string, slot: number) => node2(id, CUP, 't.1', [0, 0, 0], { slot }), inHand = (id: string, slot: number, x: object = {}) => ({ ...cup(id, 1), parent: 'b.7', slot, ...x });
  const spoon = node2('s.1', CUP, 'c.1', [0, 20_000, 0]);
  const b = new V2Bridge({ rulesVersion: 'take-put/1' }), take = (first: number, then: number) => handPart(2, [inHand('c.1', 5), inHand('c.2', 6)], [into('c.1', T0 + first, 'b.7', 5), into('c.2', T0 + then, 'b.7', 6)]);
  /** What is in the hands from when, s after T0. */
  const sets = (x: V2Bridge) => ((x as unknown as { tracks: Map<string, { heldEntries?: { observedAt: number; entries: { id: string; slot: number | null }[] }[] }> }).tracks.get('b.7')!.heldEntries ?? []).slice(1)
    .map((h) => [(h.observedAt - T0) / 1e6, h.entries.map((e) => e.id).join(' ')]);
  const start = (x: V2Bridge) => { x.receive({ t: 'snapshot', s: { nodes: [...hands, cup('c.1', 1), spoon, cup('c.2', 2)], removed: [] } } as never); return x; };
  start(b).receive(take(1_100_000, 1_400_000) as never);
  assert.deepEqual(sets(b), [[1.1, 'c.1 s.1'], [1.4, 'c.1 c.2 s.1']], 'the first with what lies on it from 1.1 s, not from 1.4');
  // a put at 1.6 s and a take at 1.9 s, the put first or last in the part's list
  for (const swap of [false, true]) {
    const x = start(new V2Bridge({ rulesVersion: 'take-put/1' })), l = [into('c.1', T0 + 1_600_000, 't.1', 1), into('c.2', T0 + 1_900_000, 'b.7', 6)];
    x.receive(handPart(2, [inHand('c.1', 5)], [into('c.1', T0 + 1_200_000, 'b.7', 5)]) as never);
    x.receive(handPart(3, [cup('c.1', 1), inHand('c.2', 6)], swap ? l.reverse() : l) as never);
    assert.deepEqual(sets(x), [[1.2, 'c.1 s.1'], [1.6, ''], [1.9, 'c.2']]);
  }
  // both at once are one change
  const x = start(new V2Bridge({ rulesVersion: 'take-put/1' }));
  x.receive(take(1_300_000, 1_300_000) as never);
  assert.deepEqual(sets(x), [[1.3, 'c.1 c.2 s.1']]);
});

test('two changes in one part, one thing on the other: until the last of them each is in the set once, and on what is there', () => {
  const at = (s: number) => T0 + s * 1e6, thing = (id: string, parent: string, slot: number | null) => node2(id, CUP, parent, [0, 0, 0], { slot });
  /** The hands hold `was`; then `now`, by the changes `carry`. What is on what from when, s after T0. */
  const sets = (was: object[], now: object[], carry: object[]) => {
    const b = new V2Bridge({ rulesVersion: 'take-put/1' });
    b.receive({ t: 'snapshot', s: { nodes: [...hands, ...was], removed: [] } } as never);
    b.receive(handPart(2, now, carry) as never);
    return (b as unknown as { tracks: Map<string, { heldEntries: { observedAt: number; entries: { id: string; parent: string }[] }[] }> }).tracks.get('b.7')!.heldEntries.slice(1)
      .map((h) => [(h.observedAt - T0) / 1e6, h.entries.map((e) => `${e.id}@${e.parent}`).join(' ')]);
  };
  assert.deepEqual(sets([thing('c.1', 'b.7', 5), thing('y.1', 't.1', 1)], [thing('c.1', 'y.1', null), thing('y.1', 'b.7', 6)], [into('y.1', at(1.1), 'b.7', 6), into('c.1', at(1.4), 'y.1', 1)]),
    [[1.1, 'c.1@b.7 y.1@b.7'], [1.4, 'c.1@y.1 y.1@b.7']], 'a tray is taken, then the cup in the other hand is put on it');
  assert.deepEqual(sets([thing('c.1', 'y.1', null), thing('y.1', 'b.7', 5), thing('z.1', 't.1', 1)], [thing('c.1', 'z.1', null), thing('y.1', 't.1', 2), thing('z.1', 'b.7', 6)],
    [into('z.1', at(1.1), 'b.7', 6), into('c.1', at(1.2), 'z.1', 1), into('y.1', at(1.4), 't.1', 2)]),
  [[1.1, 'c.1@y.1 y.1@b.7 z.1@b.7'], [1.4, 'c.1@z.1 z.1@b.7']], 'a cup goes from one held tray to another, and the first is put down');
  assert.deepEqual(sets([thing('c.1', 'b.7', 5), thing('y.1', 't.1', 1)], [thing('c.1', 'y.1', null), thing('y.1', 'b.7', 6)], [into('c.1', at(1.1), 'y.1', 1), into('y.1', at(1.4), 'b.7', 6)]),
    [[1.1, ''], [1.4, 'c.1@y.1 y.1@b.7']], 'a cup is put on a tray on the table, then the tray is taken');
});
