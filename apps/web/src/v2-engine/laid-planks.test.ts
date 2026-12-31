import { test } from 'node:test';
import assert from 'node:assert/strict';
import { isLaid, planksOf } from './laid-planks.ts';
import { placedOf } from './world-state.ts';
import { CreatorKinds } from './creator-kinds.ts';

const floor = { surfaces: [[0, [[0, 1500], [0, -1500], [1000, -1500], [1000, 1500]]], [150, [[1000, 1500], [1000, -1500], [2000, -1500], [2000, 1500]]]] as [number, number[][]][], fields: { 173: 1 } };

test('#11070: the world\'s own floor of a laid thing, and no other, is drawn as its planks, where the floor lies', () => {
  assert.equal(isLaid(floor), true);
  for (const other of [undefined, {}, { fields: { 173: 1 } }, { ...floor, fields: {} }, { ...floor, surfaces: [] }]) assert.equal(isLaid(other), false);
  assert.deepEqual(planksOf(floor, { p: [-68, 0.12, 60], yaw: 0 }), [{ y: 0.12, ring: [[-68, 61.5], [-68, 58.5], [-67, 58.5], [-67, 61.5]] }, { y: 0.27, ring: [[-67, 61.5], [-67, 58.5], [-66, 58.5], [-66, 61.5]] }]);
  assert.equal(planksOf(floor, null), undefined);
  assert.equal(planksOf(floor, { p: [0, 0, 0], yaw: 0, tilt: [0.1, 0] }), undefined);
});

test('#11070: a thing turned about its place: the same points as the world\'s own frames give (within 1 mm)', () => {
  const Q = 2 ** 30, half = 0.31, rot: [number, number, number, number] = [Math.round(Math.cos(half) * Q), 0, Math.round(Math.sin(half) * Q), 0], still: [number, number, number, number] = [Q, 0, 0, 0];
  const node = (id: string, parent: string | null, pos: number[], r = still) => [id, { id, kind: 'eden:thing', parent, pos, rot: r }] as const;
  const nodes = new Map([node('ground', null, [0, 0, 0]), node('thing', 'ground', [3_210_000, 0, -1_230_000], rot), node('floor', 'thing', [-70_000_000, 120_000, 40_000_000])]) as never;
  const planks = planksOf(floor, placedOf(nodes, 'floor'))!;
  floor.surfaces.forEach(([y, ring], i) => ring.forEach(([x, z], k) => {
    const at = placedOf(new Map([...(nodes as Map<string, object>), node('corner', 'floor', [x * 1000, y * 1000, z * 1000])]) as never, 'corner')!.p;
    const [px, pz] = planks[i].ring[k];
    assert.ok(Math.hypot(px - at[0], planks[i].y - at[1], pz - at[2]) < 0.001, `${[px, planks[i].y, pz]} for ${at}`);
  }));
});

// ---- on the page: what the layer is sent
type Up = { id: string; def: string; shape: unknown; params?: { planks?: { y: number }[] } };
const S = 2 ** 30, still = { pos: [0, 0, 0] as [number, number, number], rot: [S, 0, 0, 0] as [number, number, number, number] };
const root = { id: 'r.1', kind: 'eden:world@1220ab', parent: null, ...still };
const bridge = (kind = 'eden:bridge@1220ab') => ({ id: 'ee.1', kind, parent: 'r.1', ...still, line: [[-68000, 60000], [-66000, 60000]] });
const laid = (up = 0, id = 'ee.2') => ({ id, kind: 'eden:floor@1220ab', parent: 'ee.1', pos: [-68_000_000, 120_000 + up, 60_000_000] as [number, number, number], rot: still.rot, ...floor });
function page() {
  const k = new CreatorKinds(), layer = { seq: 1, model: { entities: new Map<string, Up>(), defs: new Map<string, unknown>() } };
  let at = 0;
  const draw = () => {
    const d = k.next(layer as never, ++at) as { diff: { upserts: Up[]; defs: { ref: string }[]; removes: string[] } } | null;
    for (const x of d?.diff.defs ?? []) layer.model.defs.set(x.ref, x);
    for (const u of d?.diff.upserts ?? []) layer.model.entities.set(u.id, u);
    return d?.diff.upserts ?? [];
  };
  return { k, draw };
}
const heights = (u: Up | undefined) => u?.params?.planks?.map((p) => p.y);

test('#11070: a laid bridge is drawn as its planks; again when the world lays them anew, and as before once they are taken away', () => {
  const { k, draw } = page();
  k.apply([root, bridge(), laid()], []);
  const [first, ...more] = draw();
  assert.match(first.def, /^core-bridge@/); assert.deepEqual(more, [], 'its floor is no thing of its own');
  assert.deepEqual([heights(first), first.shape], [[0.12, 0.27], { path: [[-68, 60], [-66, 60]] }]);
  assert.deepEqual(draw(), [], 'drawn already');
  k.apply([laid(400_000)], []); // the ground under it raised: the floor's part alone
  assert.deepEqual(draw().map(heights), [[0.52, 0.67]]);
  k.apply([], ['ee.2']);
  const [bare] = draw();
  assert.equal(bare.params, undefined); assert.deepEqual(bare.shape, first.shape);
});

test('#11070: a bridge that has no floor is sent as it always was, and a creator\'s own kind that is walked is drawn', () => {
  const { k, draw } = page();
  k.apply([root, bridge()], []);
  assert.deepEqual(draw().map((u) => Object.keys(u).sort()), [['by', 'def', 'id', 'in', 'shape']]);
  const own = page(), entry = new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: 'way:planks', owner: 'thing', geometry: { bounds_mm: [2000, 500, 3000], deck: { width_mm: 3000 } } }));
  own.k.apply([root, { id: 'k.1', kind: 'souls:kind@1220ab', parent: 'r.1', ...still, defines: 'way:planks@1220cd', entry }, bridge('way:planks@1220cd'), laid()], []);
  const up = own.draw().find((u) => u.shape);
  assert.match(up!.def, /^core-bridge@/); assert.deepEqual(heights(up), [0.12, 0.27]);
});

test('#11070: at a moment of the past the thing is put right with its floor alone (`hand`)', () => {
  const { k, draw } = page();
  k.apply([root, bridge(), laid()], []); const [now] = draw();
  const layer = { seq: 2, model: { entities: new Map([[now.id, now]]), defs: new Map([[now.def, {}]]) } };
  const d = k.hand(layer as never, [laid(-100_000)] as never, []) as { diff: { upserts: Up[] } } | null;
  assert.deepEqual(d?.diff.upserts.map(heights), [[0.02, 0.17]]);
});
