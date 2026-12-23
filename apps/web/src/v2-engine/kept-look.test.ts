// #9681: a look is kept while all it is read from is the same, and made anew when any of it changes. What every part gets
// is held against a look made with nothing kept, and the page may only read it: every look here is frozen.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { V2Bridge } from './bridge.ts';
import type { KeptLook } from './kept-look.ts';
import { lookBodyOf, seededLookOf, seededLooksReady, type CatalogueBody } from './take-bodies.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, KIND = 'souls:humanoid@1';
const PIP = 'ab'.repeat(32), WISP = 'cd'.repeat(32), PUNK = '{"preset":"punk"}', MINE = '{"frame":"fem","hair":"bob","skin":"#a0785a"}';
const row = (hash: string, model: string, more: object = {}) => ({ hash, legacy: [{ family: 'floater', model }], ...more }) as CatalogueBody;
const familyOf = (left: number, right: number) => ({ kind: KIND, resources: [{ name: 'souls:hand-left', class: 2 as const, slot: left }, { name: 'souls:hand-right', class: 2 as const, slot: right }] });
const node = (id: string, kind: string, parent: string | null, extra: object = {}) =>
  ({ id, kind, parent, slot: null as number | null, pos: [0, 0, 0] as [number, number, number], rot: [Q, 0, 0, 0] as [number, number, number, number], at: null, ...extra });
const world = (extra: object = {}) => node('w.0', 'souls:place@1', null, extra);
const body = (extra: object = {}, id = 'b.7') => node(id, KIND, 'w.0', { soul: 'soul-abc-7', name: 'Ada', at: T0, ...extra });

type Drawn = { node: string; entity: string; soul: string; look?: Record<string, unknown>; size?: string };
type Inside = { bodies(): Drawn[]; tracks: Map<string, { drawn?: KeptLook }> };
const freeze = (v: unknown): void => { if (v && typeof v === 'object' && !Object.isFrozen(v)) { Object.freeze(v); Object.values(v).forEach(freeze); } };
const plain = (list: Drawn[]) => list.map(({ node, entity, soul, look, size }) => ({ node, entity, soul, look, size }));

/** A bridge that is fed parts; after each one, every look it gives is what one made with nothing kept would be. */
function live(...nodes: object[]) {
  const b = new V2Bridge({ rulesVersion: 'test/1' }), inside = b as unknown as Inside;
  let n = 0;
  const check = () => {
    const given = inside.bodies(), tracks = [...inside.tracks.values()], kept = tracks.map((t) => t.drawn);
    given.forEach((g) => freeze(g.look));
    for (const t of tracks) t.drawn = undefined;
    assert.deepEqual(plain(given), plain(inside.bodies()), 'the same as made with nothing kept');
    tracks.forEach((t, i) => { t.drawn = kept[i]; });
    return given;
  };
  b.receive({ t: 'snapshot', s: { nodes, removed: [] } as never });
  const part = (changed: object[] = [], removed: string[] = [], samples: unknown[] = []) => {
    b.receive({ t: 'part', p: { number: n, from: T0 + n * 500_000, to: T0 + ++n * 500_000, nodes: changed, removed, samples } } as never);
    return check();
  };
  const one = (...a: Parameters<typeof part>) => part(...a).find((g) => g.node === 'b.7')!;
  return { b, inside, part, one };
}

test('while the looks picked from an id are loading none is kept; once they are in, the Soul has its own', async () => {
  const w = live(world(), body());
  assert.equal(w.one().look, undefined, 'the default person meanwhile');
  assert.equal(w.inside.tracks.get('b.7')!.drawn, undefined, 'and nothing kept');
  await seededLooksReady();
  const { look } = w.one();
  assert.deepEqual(look, seededLookOf('s_abc-7'));
  assert.equal(w.one().look, look, 'kept from then on');
});

test('a look is kept while the body moves or is named anew, and while the world\'s record comes with new weather', async () => {
  await seededLooksReady();
  for (const mine of [{}, { look: MINE }, { body: PIP }]) {
    const w = live(world({ family: familyOf(1, 2) }), body(mine)); w.b.looks([row(PIP, 'pip')]);
    const { look } = w.one();
    assert.ok(look);
    assert.equal(w.one([], [], [['b.7', 'w.0', null, T0 + 700_000, 1_000_000, 0, 0]]).look, look, 'moved');
    assert.equal(w.one([body({ ...mine, pos: [2_000_000, 0, 0], name: 'Bea', description: 'New here' })]).look, look, 'a new record with the same look');
    assert.equal(w.one([world({ family: familyOf(1, 2), sky: { 60: 1 } })]).look, look, 'the same family in a new record');
  }
});

test('each thing a look is read from brings it anew when it changes', async () => {
  await seededLooksReady();
  const w = live(world(), body());
  const first = w.one();
  const own = w.one([body({ look: MINE })]);
  assert.deepEqual(own.look, lookBodyOf(MINE), 'its own look');
  assert.notEqual(own.entity, first.entity, 'and the entity that goes with it');
  assert.deepEqual(w.one([body({ look: PUNK })]).look, lookBodyOf(PUNK), 'another look of its own');
  assert.deepEqual(w.one([body()]).look, first.look, 'and none again');
  const other = w.one([body({ soul: 'soul-def-9' })]);
  assert.deepEqual([other.soul, other.look], ['s_def-9', seededLookOf('s_def-9')], 'another Soul');
  assert.equal(w.one([body({ soul: null })]).look, undefined, 'no Soul');
  w.one([body()]);

  assert.deepEqual(w.one([world({ family: familyOf(1, 2) })]).look?.nativeResources, [['souls:hand-left', 2, 1], ['souls:hand-right', 2, 2]], 'the world names the hands');
  assert.deepEqual(w.one([world({ family: familyOf(2, 1) })]).look?.nativeResources, [['souls:hand-left', 2, 2], ['souls:hand-right', 2, 1]], 'and names them otherwise');
  assert.equal(w.one([{ ...body(), kind: 'souls:humanoid@2' }]).look?.nativeResources, undefined, 'a body of another kind, which the family does not speak for');
  assert.ok(w.one([body()]).look?.nativeResources, 'and of the first kind again');
  assert.equal(w.one([world()]).look?.nativeResources, undefined, 'the world names no hands any more');

  assert.equal(w.one([body({ body: PIP })]).look, undefined, 'a catalogue body, the catalogue not in');
  w.b.looks([row(PIP, 'pip', { size: 'small' }), row(WISP, 'wisp')]);
  const pip = w.one();
  assert.deepEqual([pip.look, pip.size], [{ family: 'floater', model: 'pip' }, 'small'], 'the catalogue');
  const wisp = w.one([body({ body: WISP })]);
  assert.deepEqual([wisp.look, wisp.size], [{ family: 'floater', model: 'wisp' }, undefined], 'another body from it');
  w.b.looks([row(WISP, 'wisp', { resources: [['souls:hand-left', 2, 4]] })]);
  assert.deepEqual(w.one().look, { family: 'floater', model: 'wisp', nativeResources: [['souls:hand-left', 2, 4]], nativeKindHash: WISP, nativeBody: 'b.7' }, 'its hands, read later');
});

test('two bodies with the same look have each their own; a body that has gone keeps none', async () => {
  await seededLooksReady();
  const w = live(world({ family: familyOf(1, 2) }), body(), body({}, 'b.8'));
  const [a, b] = w.part();
  assert.deepEqual([a.look!.nativeBody, b.look!.nativeBody], ['b.7', 'b.8']);
  w.part([], ['b.8']);
  for (let i = 0; i < 200; i++) w.part();
  assert.deepEqual([...w.inside.tracks.keys()], ['b.7'], 'its look went with its track');
  assert.deepEqual(w.part([body({ look: PUNK }, 'b.8')]).find((x) => x.node === 'b.8')!.look?.nativeBody, 'b.8', 'and back, in another look');
});

test('a long made-up stretch: whatever changes, in whatever order, each part gives what nothing kept would', async () => {
  await seededLooksReady();
  let seed = 7;
  const pick = <T,>(list: readonly T[]): T => { seed = (seed * 48271) % 2147483647; return list[seed % list.length]; };
  const w = live(world(), body()), kinds = [KIND, 'souls:humanoid@2'];
  for (let i = 0; i < 600; i++) {
    const id = pick(['b.7', 'b.8', 'b.9']), what = pick([0, 1, 1, 1, 2, 3, 4]);
    if (what === 0) w.part();
    if (what === 1) w.part([{ ...body({ soul: pick(['soul-abc-7', 'soul-def-9', null]), ...pick([{}, { look: MINE }, { look: PUNK }, { look: 'no look' }, { body: PIP }, { body: WISP }]) }, id), kind: pick(kinds) }]);
    if (what === 2) w.part([world(pick([{}, { family: familyOf(1, 2) }, { family: familyOf(1, 2) }, { family: familyOf(2, 1) }]))]);
    if (what === 3) w.part([], [id]);
    if (what === 4) { w.b.looks(pick([[], [row(PIP, 'pip')], [row(PIP, 'pip', { size: 'small' }), row(WISP, 'wisp')]])); w.part(); }
  }
});
