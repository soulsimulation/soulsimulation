// #9293: a game's pieces stand on their board where the world has them, from the entry and the published list alone.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { CreatorKinds, entityId, kindDef, laidOf } from './creator-kinds.ts';
import { laidGroup } from '../gen-mesh/kits/laid.mesh.ts';
import { laidAfter, laidHeld, pieceAt, SLIDE_MS, showLaid, forgetLaid, type LaidRow } from '../gen-mesh/kits/laid.ts';
import { wordsOf } from '../gen-mesh/kits/slide.ts';
import { meshFor, type MeshCtx } from '../gen-mesh/registry.ts';

// the sign mesh reads the page's address as it loads
(globalThis as { location?: unknown }).location ??= { pathname: '/', search: '', hash: '', origin: 'http://offline.invalid', href: 'http://offline.invalid/' };
await import('../gen-mesh/kits/sign.mesh.ts');

type Json = Record<string, unknown>;
const chess = JSON.parse(readFileSync(new URL('../../../../content/kinds/games/chess_table.json', import.meta.url), 'utf8')) as Json;
const Q = 1 << 30, E2 = 12, E4 = 28, D7 = 51, D5 = 35;
const OPENING: [number, number][] = [
  ...[4, 2, 3, 5, 6, 3, 2, 4].map((p, f): [number, number] => [f, p]), ...Array.from({ length: 8 }, (_, f): [number, number] => [8 + f, 1]),
  ...Array.from({ length: 8 }, (_, f): [number, number] => [48 + f, 9]), ...[12, 10, 11, 13, 14, 11, 10, 12].map((p, f): [number, number] => [56 + f, p]),
];
/** The field as the page's worker gives a list: each record its values in the entry's order. */
const list = (pieces: readonly [number, number][]) => pieces.map(([s, p]) => [s, p]);
const move = (pieces: readonly [number, number][], from: number, to: number) => pieces.filter(([s]) => s !== to).map(([s, p]): [number, number] => (s === from ? [to, p] : [s, p]));
const ctx = { materials: { get: () => new THREE.MeshStandardMaterial(), colorOf: () => '#ffffff' }, tint: (_k: string | undefined, d: string) => d } as unknown as MeshCtx;

/** The page's kinds, given the entry as the build's looks file has it, and one table (`origin`: the town's own). */
function page(origin?: string, build = chess) {
  const k = new CreatorKinds();
  k.addFollows({ 'eden:chess_table': build });
  const entities = new Map<string, Json>(origin ? [[origin, { id: origin, def: 'core-chess-table@1', p: [3, 0, 4], yaw: 1 }]] : []), defs = new Map<string, unknown>();
  const layer = { seq: 1, model: { entities, defs } };
  let seq = 1;
  const id = 'table', eid = origin ?? entityId(id);
  return { entities, eid, bind(entry: Json) {
    const kind = 'eden:chess_table@1220bb';
    k.appearances([{ kind, entry, sourceEntry: { kind, sha256: 'a'.repeat(64) }, entrySHA256: 'b'.repeat(64) }]);
  }, forget: () => k.apply([], [id]), feed(pieces: readonly [number, number][], winner = 'none', gone = false) {
    k.apply([{ id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null },
      { id, kind: 'eden:chess_table@1220bb', parent: 'root', pos: [3000, 0, 4000], rot: [Q, 0, 0, 0], slot: null, ...(origin ? { origin } : {}), gone, fields: { 30: 'eden:' + winner, 31: list(pieces) }, texts: { 44: winner } }] as unknown as Parameters<typeof k.apply>[0], []);
    const d = k.next(layer as never, seq++)?.diff as { defs: { ref: string }[]; upserts: Json[] } | undefined;
    for (const x of d?.defs ?? []) defs.set(x.ref, x);
    for (const x of d?.upserts ?? []) entities.set(x.id as string, x);
    return d;
  } };
}
/** What stands on the drawn table, by cell. */
const drawn = (g: THREE.Object3D) => new Map(g.children.map((o) => [o.userData.cell as number, o]));
const middle = (cell: number) => [0.245 - 0.07 * (cell % 8), 0.724, -0.245 + 0.07 * Math.floor(cell / 8)];
const near = (o: THREE.Object3D, at: number[], what: string) => assert.ok(o.position.distanceTo(new THREE.Vector3(...at)) < 1e-9, `${what}: ${o.position.toArray()}`);

test('#9293: the page draws the table by its entry, with the pieces of the world\'s list on their squares, and moves one', (t) => {
  let now = 1000, frame: (() => void) | null = null;
  t.mock.method(performance, 'now', () => now);
  (globalThis as { requestAnimationFrame?: unknown }).requestAnimationFrame = (f: () => void) => { frame = f; return 1; };
  t.after(() => { delete (globalThis as { requestAnimationFrame?: unknown }).requestAnimationFrame; });
  const p = page();
  p.feed(OPENING);
  const def = kindDef('eden:chess_table@1220bb', new TextEncoder().encode(JSON.stringify(chess)))!.def;
  assert.equal(p.entities.get(p.eid)!.def, def.ref, 'its own shape, never the older model of that name');
  const builder = meshFor(def)!, args = (def.make as { args: Json }).args;
  const g = builder.build({ ...ctx, def, entity: { id: p.eid, state: {} }, params: {}, args, preview: false, baked: { box: [1, 1, 1] } } as unknown as MeshCtx)!.getObjectByName('laid')!;
  assert.equal(g.children.length, 32);
  for (const [cell, o] of drawn(g)) near(o, middle(cell), `the piece on ${cell}`);
  assert.equal(drawn(g).get(3)!.userData.value, 5, 'the white queen on d1');
  p.feed(move(OPENING, E2, E4));
  const e4 = drawn(g).get(E4)!;
  assert.equal(drawn(g).has(E2), false, 'gone from its old square');
  near(e4, middle(E2), 'and on its way from there');
  assert.equal(e4.userData.value, 1);
  now += SLIDE_MS; frame!();
  near(e4, middle(E4), 'there');
  p.forget();
  assert.deepEqual(laidHeld(p.eid), []);
});

test('#9293: a move ends on its new square, a taken piece goes when the taker arrives, and a page that opens mid-game sees the board as it is', () => {
  const laid = laidOf(chess)!.laid, rows = (b: readonly [number, number][]): LaidRow[] => b.map(([cell, value]) => ({ cell, value }));
  const one = move(move(OPENING, E2, E4), D7, D5), two = move(one, E4, D5);
  const first = laidAfter(null, rows(one), 0);
  assert.ok(first.every((x) => x.from === undefined), 'opened mid-game: nothing moves');
  assert.equal(first.length, 32);
  const after = laidAfter(first, rows(two), 1000), taker = after.find((x) => x.cell === D5 && x.value === 1)!, taken = after.find((x) => x.cell === D5 && x.value === 9)!;
  assert.deepEqual(pieceAt(laid, taker, 1000)!.map((v) => v.toFixed(3)), middle(E4).map((v) => v.toFixed(3)));
  assert.ok(pieceAt(laid, taker, 1000 + SLIDE_MS / 2)![1] > 0.724, 'lifted over the others on the way');
  assert.deepEqual(pieceAt(laid, taker, 1000 + SLIDE_MS)!.map((v) => v.toFixed(3)), middle(D5).map((v) => v.toFixed(3)));
  assert.ok(pieceAt(laid, taken, 1000), 'still there while the other comes');
  assert.equal(pieceAt(laid, taken, 1000 + SLIDE_MS), null, 'and taken');
  assert.equal(laidAfter(after, rows(OPENING), 5000).length, 32, 'set out again: another board, drawn at once');
  assert.equal(laidAfter(after, [], 5000).filter((x) => x.gone === undefined).length, 0);
});

test('#9293: a castling moves both, a promotion and an en passant leave no piece behind', () => {
  const at = (b: readonly [number, number][]) => b.map(([cell, value]) => ({ cell, value })), left = (b: readonly { gone?: number; cell: number; value: number }[]) => b.filter((x) => x.gone === undefined).map((x) => [x.cell, x.value]).sort((a, c) => a[0] - c[0]);
  const castled = laidAfter(laidAfter(null, at([[4, 6], [7, 4]]), 0), at([[6, 6], [5, 4]]), 10);
  assert.deepEqual(castled.map((x) => [x.from, x.cell]).sort(), [[4, 6], [7, 5]]);
  assert.deepEqual(left(laidAfter(laidAfter(null, at([[52, 1], [4, 6]]), 0), at([[60, 5], [4, 6]]), 10)), [[4, 6], [60, 5]]);
  assert.deepEqual(left(laidAfter(laidAfter(null, at([[36, 1], [35, 9]]), 0), at([[43, 1]]), 10)), [[43, 1]]);
});

test('#9293: the town\'s own table is drawn by the entry too, where the layer has it', () => {
  const p = page('e_c0ffee01'), d = p.feed(OPENING)!;
  const e = p.entities.get('e_c0ffee01')!;
  assert.deepEqual([e.p, e.yaw], [[3, 0, 4], 1]);
  assert.notEqual(e.def, 'core-chess-table@1');
  assert.ok(d.defs.some((x) => x.ref === e.def));
  assert.equal(p.feed(OPENING), undefined, 'and not sent again');
  assert.equal(laidHeld('e_c0ffee01').length, 32);
  p.forget();
});

test('#9293: a board built again (its thing changed) shows what is held, and one that is not for everyone is never read', () => {
  const l = laidOf(chess)!.laid;
  showLaid('x', [{ cell: 0, value: 4 }, { cell: 9, value: 99 }]);
  assert.equal(laidGroup('x', l, ctx).children.length, 1, 'a number the entry does not list is not drawn');
  forgetLaid('x');
  const hidden = structuredClone(chess) as { state: { pieces: { audience: Json } } } & Json;
  hidden.state.pieces.audience = { rule: 'linked', link: 'white' };
  assert.equal(laidOf(hidden), null);
});

test('#9293: the bound board controls the pieces, winner and text of an existing town table', () => {
  const old = structuredClone(chess) as Json & { looks: { shape: { laid?: unknown } } };
  delete old.looks.shape.laid;
  const first = page('e_01234567');
  first.bind(old);
  first.feed(OPENING);
  assert.equal(first.entities.get(first.eid)!.def, 'core-chess-table@1', 'a new build cannot add a list to an old revision');
  assert.deepEqual(laidHeld(first.eid), []);
  first.forget();

  const current = structuredClone(chess) as Json & { looks: { shape: { faces: Json[] } }; state: Json };
  current.state.caption = { n: 44, type: 'text', audience: { rule: 'everyone' } };
  current.looks.shape.faces.push({ shows: 'caption', at: [0, 500, 0], width: 300, height: 100 });
  const p = page('e_76543210', old);
  p.bind(current);
  p.feed(OPENING);
  assert.equal(laidHeld(p.eid).length, 32, 'the world can supply a board missing in the build');
  const entity = () => p.entities.get(p.eid)!;
  assert.notEqual(entity().def, 'core-chess-table@1');
  for (const winner of ['black', 'white']) {
    p.feed(OPENING, winner);
    assert.equal((entity().state as Json).winner, winner);
    assert.equal(wordsOf(p.eid, 'caption'), winner);
    assert.deepEqual(entity().p, [3, 0, 4]);
  }
  p.feed(OPENING, 'white', true);
  assert.deepEqual(laidHeld(p.eid), [], 'gone without a remove');
  p.feed(OPENING);
  assert.equal(laidHeld(p.eid).length, 32);
  const hidden = structuredClone(chess) as Json & { state: { pieces: { audience: Json } } };
  hidden.state.pieces.audience = { rule: 'linked', link: 'black' };
  p.bind(hidden);
  p.feed(OPENING);
  assert.deepEqual(laidHeld(p.eid), [], 'a private replacement leaves no public pieces');
  assert.equal(entity().def, 'core-chess-table@1');
  p.forget();
});

test('#9293: a late appearance replaces the build mesh for the same revision and origin', () => {
  const p = page('e_b01dfe11');
  p.feed(OPENING);
  const first = p.entities.get(p.eid)!.def;
  const revised = structuredClone(chess) as Json & { looks: { shape: { laid: { first: number[] } } } };
  revised.looks.shape.laid.first[1] += 10;
  p.bind(revised);
  const d = p.feed(OPENING);
  const second = p.entities.get(p.eid)!.def;
  assert.notEqual(first, second);
  assert.ok(d?.defs.some(x => x.ref === second));
  assert.equal(p.feed(OPENING), undefined);
  assert.equal(laidHeld(p.eid).length, 32);
  p.forget();
});
