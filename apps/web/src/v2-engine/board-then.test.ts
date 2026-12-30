// #12209: looking back, a board says whose turn it was and what the score was, and pieces lie where they lay, at the moment
// shown; back in the present they are today's. From the recorded stream of board-words.test.ts.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { WorldModel } from '@souls/world-compiler';
import { faceShows, forgetText, wordsOf, type Slide } from '../gen-mesh/kits/slide.ts';
import * as THREE from 'three';
import { forgetLaid, laidThen, piecesOf, watchLaid } from '../gen-mesh/kits/laid.ts';
import { laidGroup } from '../gen-mesh/kits/laid.mesh.ts';
import { CreatorKinds, entityId, laidOf } from './creator-kinds.ts';
import { ThingsPast, type PastWindow, type ThenHost } from './things-then.ts';

const read = (f: string) => JSON.parse(readFileSync(new URL(f, import.meta.url), 'utf8'));
type Row = { id: string; kind: string; links?: [string, string][]; fields?: Record<number, unknown>; soul?: string; name?: string };
const steps = read('./board-words.fixture.json').steps as { label: string; rows: Row[] }[];
const Q = 1 << 30, LIST = 31, KINDS = ['card_table', 'chess_table', 'wall_display'];
// a wall display whose one face shows the board of what it follows
const wall = read('../../../../content/kinds/signage/wall_display.json');
const display = { ...wall, looks: { ...wall.looks, shape: { ...wall.looks.shape, faces: [{ ...wall.looks.shape.faces[0], shows: { link: 'follows', field: 'board' } }] } } };
const node = (r: Row) => ({ parent: 'root', pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null, ...r, kind: `${r.kind}@1220aa` });
const root = { id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null };
const defs = [root, ...KINDS.map((name) => ({ id: `entry:eden:${name}@1220aa`, kind: 'souls:kind', parent: 'root', pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null, defines: `eden:${name}@1220aa`,
  entry: new TextEncoder().encode(JSON.stringify(name === 'wall_display' ? display : read(`../../../../content/kinds/games/${name}.json`))) }))];
/** Every record of the recorded stream as it stood after the step `label`. */
const world = (label: string, more: Row[] = []) => {
  const out = new Map<string, unknown>([['root', root]]);
  for (const s of steps) { for (const r of s.rows) out.set(r.id, node(r)); if (s.label === label) break; }
  for (const r of more) out.set(r.id, node(r));
  return out;
};
const ofKind = (kind: string) => steps[0].rows.find((r) => r.kind === kind)!.id;
const CARDS = entityId(ofKind('eden:card_table')), CHESS = entityId(ofKind('eden:chess_table'));

/** The page in the present, after `today`; and looking back over a window whose records are `then` of the moment. */
function page(today: string, changes: number[], then: (us: number) => Map<string, unknown>, gone?: string) {
  const made: (string | null)[] = [];
  const k = new CreatorKinds(), layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  let seq = 1, now = new Map<string, unknown>();
  const live = (label: string) => { now = world(label); if (gone) now.delete(gone); k.apply([...(seq === 1 ? defs : []), ...now.values()] as Parameters<typeof k.apply>[0], []); k.next(layer, seq++); };
  live(today);
  const model = new WorldModel({ constants: { ground: 'land' }, seed: 'then' });
  const host: ThenHost = { worldNow: () => model as never, draws: (id) => !gone || id !== entityId(gone), near: () => true,
    pictureThen: (p) => { made.push(wordsOf(p.e.id, 'board')?.split('\n')[0] ?? null); return { object: { userData: {} } as never, dispose() {} }; } };
  const from = { changes, parts: { recorded: { *nodesAt(us: number) { yield* then(us).values(); }, hasSamples: () => false, nodeAt: () => undefined } } } as unknown as PastWindow;
  const past = new ThingsPast(() => new Map([...defs.map((d) => [d.id, d] as const), ...now]) as never, () => k);
  return { made, live, at: (us: number | null) => { for (let i = 0; i < 3; i++) past.at(us, host, us === null ? null : from, {}, {}, () => 0); } };
}
const title = (e: string) => wordsOf(e, 'board')?.split('\n')[0];
const clean = () => { for (const e of [CARDS, CHESS]) { forgetText(e); forgetLaid(e); } };

test('a board looks back with the moment: whose turn it was, the score of then; and today\'s again in the present', (t) => {
  t.after(clean);
  const p = page('cards left', [5e6], (us) => world(us < 5e6 ? 'cards dealt' : 'cards first play'));
  const faces: (string | undefined)[] = [];
  faceShows(CARDS, 'board', 0, { redraw: (s: Slide | null) => faces.push(s?.title), dispose() {} });
  assert.equal(wordsOf(CARDS, 'board'), 'No round on\nPile: 2\nPack: 50');
  p.at(1e6);
  assert.equal(wordsOf(CARDS, 'board'), 'Ada\'s turn\nPile: 0\nPack: 42\nPlayers: ▸ Ada, Basil');
  p.at(6e6);
  assert.equal(wordsOf(CARDS, 'board'), 'Basil\'s turn\nPile: 1\nPack: 42\nPlayers: Ada, ▸ Basil');
  // what the world says meanwhile is kept, and not shown over the past
  p.live('cards second play');
  assert.equal(title(CARDS), 'Basil\'s turn');
  p.at(2e6);
  p.at(null);
  assert.equal(title(CARDS), 'Ada\'s turn');
  assert.equal(wordsOf(CARDS, 'board')!.includes('Pile: 2'), true, 'today\'s pile');
  assert.deepEqual(faces, ['No round on', 'Ada\'s turn', 'Basil\'s turn', 'Ada\'s turn', 'Ada\'s turn'], 'the face is drawn again when its words are others, and only then');
});

test('a table that is gone today is made with the board of then on it, once for each thing it said', (t) => {
  t.after(clean);
  const table = ofKind('eden:card_table'), p = page('cards left', [5e6], (us) => world(us < 5e6 ? 'cards dealt' : 'cards first play'), table);
  for (const at of [1e6, 6e6, 2e6, 7e6]) p.at(at);
  assert.deepEqual(p.made, ['Ada\'s turn', 'Basil\'s turn']);
});

test('pieces lie where they lay, and a move of then goes its way', (t) => {
  t.after(clean);
  const moved = (us: number) => { const w = world('chess begun'), n = w.get(ofKind('eden:chess_table')) as Row; const rows = [[12, 1], [52, 9]].map(([c, v]) => [us >= 5e6 && c === 12 ? 28 : c, v]);
    w.set(n.id, { ...n, fields: { ...n.fields, [LIST]: rows } }); return w; };
  const p = page('start', [5e6], moved);
  let drawn = 0; watchLaid(CHESS, { redraw: () => drawn++, dispose() {} });
  const cells = () => piecesOf(CHESS).filter((x) => x.gone === undefined).map((x) => [x.cell, x.value, x.from ?? null]);
  const today = cells();
  p.at(1e6); assert.deepEqual(cells(), [[12, 1, null], [52, 9, null]]);
  p.at(6e6); assert.deepEqual(cells().sort((a, b) => a[0]! - b[0]!), [[28, 1, 12], [52, 9, null]], 'from e2 to e4');
  p.at(null); assert.deepEqual([cells(), drawn], [today, 3]);
});

test('a picture made in the very frame of a move has each piece where it lay, and none that was taken', (t) => {
  t.after(() => laidThen());
  const l = laidOf(read('../../../../content/kinds/games/chess_table.json'))!.laid;
  const ctx = { materials: { get: () => new THREE.MeshStandardMaterial(), colorOf: () => '#ffffff' }, tint: (_k: string | undefined, d: string) => d } as never;
  const lies = (rows: [number, number][]) => { laidThen(new Map([[CHESS, rows.map(([cell, value]) => ({ cell, value }))]]));
    return laidGroup(CHESS, l, ctx, false).children.map((o) => [o.userData.cell, ...o.position.toArray().map((x) => Math.round(x * 1000))]); };
  const before = lies([[12, 1], [35, 9]]), after = lies([[35, 1]]);
  assert.equal(before.length, 2);
  assert.deepEqual(after, before.filter(([cell]) => cell === 35), 'the one that took it stands in its cell, alone');
});

test('a display that follows a board shows the board of then; one that shows words of its own is left alone', () => {
  const k = new CreatorKinds(undefined, undefined, () => {}, () => {}), table = ofKind('eden:card_table');
  k.apply([...defs, ...world('cards left').values()] as Parameters<typeof k.apply>[0], []);
  const show = (links: [string, string][] | undefined) => { const then = world('cards dealt', [{ id: 'd.1', kind: 'eden:wall_display', ...(links ? { links } : {}) }]); return k.saidThen(then as never).words.filter(([e]) => e === entityId('d.1')); };
  assert.deepEqual(show([['eden:follows', table]]).map(([, key, w]) => [key, w?.split('\n')[0]]), [['follows.board', 'Ada\'s turn']]);
  assert.deepEqual(show(undefined), [[entityId('d.1'), 'follows.board', null]], 'it followed nothing: off');
});
