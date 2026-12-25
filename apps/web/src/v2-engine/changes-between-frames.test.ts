// What a helper changes in quick succession reaches the owner's page whole, also when the page draws no picture in between (a
// slow machine, a tab in the background): the 200 ms step makes the diffs, a drawn frame applies them, and of two that carry
// one sequence the layer takes the first (WorldEntityLayer applyEdge). Here the page's own step and log, and a layer that does so.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { CreatorKinds, entityId } from './creator-kinds.ts';
import { EdgeLog } from './world-state.ts';

const Q = 2 ** 30, BLUE: [string, number][] = [['tint:whole', 0x2040ff]], ONE = 'aa11.3', TWO = 'aa11.4';
type Rec = { id: string; def: string; p?: number[]; r?: number | number[]; state?: Record<string, unknown>; shape?: unknown; params?: Record<string, unknown> };
type Diff = { seq: number; diff: { upserts: Rec[]; removes: string[]; defs: { ref: string }[] } };
const node = (id: string, kind: string, pos: number[], extra = {}) => ({ id, kind, parent: 'root', pos, rot: [Q, 0, 0, 0], slot: null, ...extra });
const root = { ...node('root', 'souls:world', [0, 0, 0]), parent: null };

function page() {
  const kinds = new CreatorKinds((h) => `/${h}`, () => {}), log = new EdgeLog<Diff>(), entities = new Map<string, Rec>(), defs = new Map<string, unknown>();
  const layer = { seq: 7, model: { entities, defs } }, counts = { drawn: 0, made: 0 };
  /** What the world says next, and the page's step after it: a diff into the log, where there is one; `beside`: after one of the
   *  world's own things (world-state.ts), which has the step's first sequence. */
  const says = (nodes: unknown[] = [], removed: string[] = [], beside = false) => {
    kinds.apply(nodes as never, removed);
    const own: Diff | null = beside ? { seq: layer.seq + 1, diff: { upserts: [], removes: [], defs: [] } } : null;
    if (own) log.step([], own);
    const d = kinds.next(layer as never, 1, own?.seq) as Diff | null;
    if (d) counts.made++;
    log.step([], d);
  };
  /** A picture of the page: the log's diffs, each once and in order, but none at or before the layer's own sequence. */
  const frame = () => { for (const { seq, diff } of log.edge as Diff[]) if (seq > layer.seq) {
    layer.seq = seq; counts.drawn += diff.upserts.length;
    for (const id of diff.removes) entities.delete(id);
    for (const d of diff.defs) defs.set(d.ref, d);
    for (const e of diff.upserts) entities.set(e.id, e);
  } };
  const settle = () => { for (let i = 0; i < 4; i++) { frame(); says(); } };
  says([root, toy]);
  return { says, frame, settle, counts, of: (id: string) => entities.get(entityId(id)) };
}

/** A kind whose picture reads its state (`strip`, field 28). */
const TOY = 'eden:zoetrope@1220aa', toy = node('entry:eden:zoetrope@1220aa', 'souls:kind', [0, 0, 0], { defines: TOY, entry: readFileSync(new URL('../../../../content/kinds/optical_toys/zoetrope.json', import.meta.url)) });
const turned = [Math.round(Q * Math.SQRT1_2), 0, Math.round(Q * Math.SQRT1_2), 0], area = (w: number) => [[0, 0], [w, 0], [w, 4000], [0, 4000]];
const THEN: [string, object, object, (e: Rec) => unknown, unknown][] = [
  ['painted', node(ONE, 'eden:bench@1', [2_000_000, 0, 0]), { tint: BLUE }, (e) => e.state?.tint, '#2040ff'],
  ['turned', node(ONE, 'eden:bench@1', [2_000_000, 0, 0]), { rot: turned }, (e) => Math.round(Math.abs([e.r ?? 0].flat()[0]) * 100), 157],
  ['moved', node(ONE, 'eden:bench@1', [2_000_000, 0, 0]), { pos: [5_000_000, 0, 0] }, (e) => e.p?.[0], 5],
  ['switched', node(ONE, TOY, [2_000_000, 0, 0], { fields: { 28: 0, 29: 0 } }), { fields: { 28: 2, 29: 1 } }, (e) => e.state?.strip, 2],
  ['made wider', node(ONE, 'eden:lawn@1', [0, 0, 0], { outline: area(4000) }), { outline: area(9000) }, (e) => JSON.stringify(e.shape ?? e.params).includes('9'), true],
];
for (const [what, first, then, read, want] of THEN) for (const between of [true, false]) {
  test(`a thing ${what} right after it was placed, ${between ? 'a picture' : 'no picture'} in between`, () => {
    const p = page(), q = page();
    p.says([first]); if (between) p.frame();
    p.says([{ ...first, ...then }]); p.settle();
    q.says([{ ...first, ...then }]); q.settle(); // the same world, on a page opened afterwards
    assert.deepEqual(p.of(ONE), q.of(ONE), 'as a page opened later has it');
    assert.equal(read(p.of(ONE)!), want);
    assert.ok(p.counts.drawn <= 2, `drawn ${p.counts.drawn} times: once as placed, once as it is`);
    const made = p.counts.made; p.settle();
    assert.equal(p.counts.made, made, 'and then nothing more');
  });
}

test('beside the world\'s own changes, a thing is drawn once as it is, whichever step they fall in', () => {
  for (const [what, first, then] of THEN) for (const steps of [[true, false], [false, true], [true, true]]) {
    const p = page(), q = page();
    p.says([first], [], steps[0]); p.says([{ ...first, ...then }], [], steps[1]); p.settle();
    q.says([{ ...first, ...then }]); q.settle();
    assert.deepEqual(p.of(ONE), q.of(ONE), `${what}, ${steps}`);
    assert.ok(p.counts.drawn <= 2, `${what}, ${steps}: drawn ${p.counts.drawn} times`);
  }
});

for (const pictures of [2, 1, 0]) test(`two things removed one after the other are both gone, ${pictures} pictures in between`, () => {
  const p = page();
  p.says([node(ONE, 'eden:bench@1', [2_000_000, 0, 0]), node(TWO, 'eden:bench@1', [5_000_000, 0, 0])]); p.settle();
  p.says([], [ONE]); if (pictures > 0) p.frame();
  p.says([], [TWO]); if (pictures > 1) p.frame();
  p.settle();
  assert.deepEqual([p.of(ONE), p.of(TWO)], [undefined, undefined]);
  const made = p.counts.made; p.settle();
  assert.equal(p.counts.made, made, 'and nothing is taken out again');
});

// the tab in the background draws nothing; while one looks back, the log waits (applyEdge): for longer than it keeps its diffs
for (const [away, steps] of [['with the tab in the background', 0], ['while one looks back for two minutes', 600]] as const) test(`a scene changed all over ${away} is right in the first pictures after it`, () => {
  const p = page(), q = page(), ids = Array.from({ length: 12 }, (_, i) => `aa11.${20 + i}`), at = (id: string, i: number, extra = {}) => node(id, 'eden:bench@1', [i * 3_000_000, 0, 0], extra);
  p.says(ids.slice(0, 9).map((id, i) => at(id, i))); p.settle();
  ids.slice(0, 3).forEach((id) => p.says([], [id])); // three taken away, three painted, three turned, three new ones painted
  ids.slice(3, 6).forEach((id, i) => p.says([at(id, i + 3, { tint: BLUE })])); ids.slice(6, 9).forEach((id, i) => p.says([at(id, i + 6, { rot: turned })]));
  ids.slice(9).forEach((id, i) => { p.says([at(id, i + 9)]); p.says([at(id, i + 9, { tint: BLUE })]); });
  for (let i = 0; i < steps; i++) p.says();
  p.settle();
  q.says(ids.slice(3).map((id, i) => at(id, i + 3, i < 3 || i >= 6 ? { tint: BLUE } : { rot: turned }))); q.settle();
  assert.deepEqual(ids.map((id) => p.of(id)), ids.map((id) => q.of(id)));
});
