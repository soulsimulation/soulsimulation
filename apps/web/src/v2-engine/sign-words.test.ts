// #9330: an act that writes words or switches a picture changes what the page draws, whichever model draws the thing.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { coreLibrary } from '@souls/world-compiler';
import { CreatorKinds, entityId, followKind, textFaces } from './creator-kinds.ts';
import { placedDef } from './source/stream-scene.ts';
import { hasTextFaces, saysAlready, signState, type SignDef } from './sign-words.ts';
import { writtenFields } from './written-fields.ts';
import { forgetText, wordsOf } from '../gen-mesh/kits/slide.ts';
import { signMediaPath } from '../gen-mesh/kits/sign.mesh.ts';
import { defLights } from '../light/WorldNightLights.ts';

type Json = Record<string, unknown>;
type Entry = Json & { kind: string; state?: Record<string, { n: number; type: string; values?: string[]; audience?: { rule?: string } }>; looks?: Json };
const dir = fileURLToPath(new URL('../../../../content/kinds', import.meta.url));
const ENTRIES = new Map<string, Entry>();
for (const f of readdirSync(dir, { recursive: true }) as string[]) {
  if (!f.endsWith('.json')) continue;
  const e = JSON.parse(readFileSync(join(dir, f), 'utf8')) as Entry;
  if (typeof e.kind === 'string' && !Array.isArray(e.kind)) ENTRIES.set(e.kind.split('@')[0], e);
}
const entry = (k: string) => ENTRIES.get(`eden:${k}`)!;
const LIB = coreLibrary().all() as unknown as (SignDef & { ref: string; name: string; components: Json })[];
const newest = (kind: string) => placedDef(kind) as unknown as typeof LIB[number];
const Q = 1 << 30;

/** The page with one thing of `kind`: `origin` for one of the world's own scene, drawn there by `def`. */
function page(kind: string, origin?: string, def = newest(`eden:${kind}`), params?: Json) {
  const k = new CreatorKinds(), e = entry(kind), id = `t.${kind}`, eid = origin ?? entityId(id);
  k.addFollows(Object.fromEntries(ENTRIES));
  const defs = new Map<string, unknown>([...LIB, def].map((d) => [d.ref, d]));
  const entities = new Map<string, Json>(origin ? [[origin, { id: origin, def: def.ref, p: [3, 0, 4], yaw: 1, ...(params ? { params } : {}) }]] : []);
  const layer = { seq: 1, model: { entities, defs, resolvedDef: (r: string) => defs.get(r) } };
  let seq = 1;
  return { eid, entity: () => entities.get(eid)!, def: () => defs.get(entities.get(eid)!.def as string) as typeof LIB[number],
    /** What the stream says of it: text fields and others by name. Returns the page's change. */
    feed(texts: Record<string, string | null>, fields: Record<string, unknown> = {}) {
      const by = (o: Record<string, unknown>) => Object.fromEntries(Object.entries(o).map(([f, v]) => [e.state![f].n, v]));
      k.apply([{ id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null },
        { id, kind: `eden:${kind}@1220aa`, parent: 'root', pos: [3000, 0, 4000], rot: [Q, 0, 0, 0], slot: null, ...(origin ? { origin } : {}), gone: false, fields: by(fields), texts: by(texts) }] as unknown as Parameters<typeof k.apply>[0], []);
      const d = k.next(layer as never, seq++)?.diff as { defs: { ref: string }[]; upserts: Json[] } | undefined;
      for (const x of d?.defs ?? []) defs.set(x.ref, x);
      for (const x of d?.upserts ?? []) entities.set(x.id as string, x);
      return d;
    }, forget: () => { k.apply([], [id]); forgetText(eid); } };
}

for (const origin of [undefined, 'e_0badcafe'] as const) {
  const where = origin ? 'the world\'s own' : 'a placed';
  test(`#9330: ${where} wall board shows what is written on it, and nothing once wiped`, () => {
    const p = page('wall_board', origin);
    p.feed({ words: 'Supper at six' });
    assert.ok(hasTextFaces(p.def()), 'drawn by a shape with a face for its words');
    assert.equal(wordsOf(p.eid, 'words'), 'Supper at six');
    p.feed({ words: 'Supper at seven' });
    assert.equal(wordsOf(p.eid, 'words'), 'Supper at seven');
    p.feed({});
    assert.ok(!wordsOf(p.eid, 'words'));
    p.forget();
  });
  test(`#9330: ${where} television shows its channel, lights the room only while on, and shows a slide`, () => {
    const p = page('television', origin), values = entry('television').state!.showing.values!, on = values.find((v) => v !== 'off')!;
    p.feed({}, { showing: `eden:off` });
    assert.equal((p.entity().state as Json).on, false);
    p.feed({}, { showing: `eden:${on}` });
    assert.equal((p.entity().state as Json).showing, on);
    assert.equal((p.entity().state as Json).on, true);
    assert.ok(defLights(p.def().components as never).length, 'it lights the room as the library\'s does');
    p.feed({ slide: 'Tonight' }, { showing: 'eden:off' });
    assert.ok(hasTextFaces(p.def()));
    assert.equal((p.entity().state as Json).on, false);
    p.forget();
  });
  test(`#9330: ${where} chalkboard has its written words in place of its printed ones, and is bare once wiped`, () => {
    const p = page('chalkboard', origin);
    p.feed({ words: 'Bread|Two left' });
    assert.equal((p.entity().state as Json).text, 'Bread\nTwo left');
    assert.equal(p.feed({ words: 'Bread|Two left' }), undefined, 'and is not sent again');
    p.feed({ words: null as unknown as string });
    assert.equal((p.entity().state as Json).text, 'Bread\nTwo left', 'words not here yet leave what is drawn');
    p.feed({});
    assert.deepEqual([(p.entity().state as Json).text, (p.entity().state as Json).blank], ['', true]);
    p.forget();
  });
}

for (const [variant, dark] of [['blackboard', true], ['corkboard', false]] as const) test(`#9330: a ${variant} of the scene stays one, with what is written on it on its own panel`, () => {
  const p = page('wall_board', 'e_0badcafe', undefined, { variant }), was = p.def();
  type Face = { at: number[]; bg: string; ink: string; shows: string };
  p.feed({});
  assert.equal(p.def(), was, 'an empty one is left as it was');
  p.feed({ words: 'Supper at six' });
  const args = (p.def().make as { args: { shapes: unknown[]; faces: Face[] } }).args, face = args.faces[0]!;
  assert.deepEqual(args.shapes, (was.make as { args: { shapes: unknown[] } }).args.shapes, 'its model');
  assert.equal(face.shows, 'words'); assert.equal(wordsOf(p.eid, 'words'), 'Supper at six');
  assert.equal(face.bg, (was as { palette?: Record<string, string> }).palette![dark ? 'black' : 'cork']); assert.equal(face.ink, dark ? '#f2efe6' : '#1d2a3a');
  assert.ok(face.at[2]! > 0.0315, 'in front of the lines and papers on it');
  assert.deepEqual((p.entity() as Json).params, { variant });
  p.feed({});
  assert.equal(p.def(), was, 'and so is a wiped one');
  p.forget();
});
test('#9330: a thing of the scene in another look than its model comes in keeps that look, whatever its kind', () => {
  type Shapes = { make: { args?: { shapes?: { when?: string }[] } }; params?: Record<string, { default?: unknown; values?: string[] }> };
  const looked: string[] = [];
  for (const kind of ENTRIES.keys()) {
    const lib = newest(kind) as (ReturnType<typeof newest> & Shapes) | undefined, name = kind.replace('eden:', '');
    for (const [key, of] of Object.entries(lib?.params ?? {})) for (const value of of.values ?? []) {
      if (value === of.default || !lib!.make.args?.shapes?.some((x) => x.when === `${key}=${value}`)) continue;
      const p = page(name, 'e_0badcafe', lib, { [key]: value }), texts = Object.keys(followKind(entry(name)).textFields ?? {});
      p.feed({});
      assert.equal(p.def(), lib, `${kind}, ${key} ${value}, without words`);
      p.feed(Object.fromEntries(texts.map((t) => [t, 'Tonight'])));
      assert.deepEqual((p.def() as unknown as Shapes).make.args!.shapes, lib!.make.args!.shapes, `${kind}, ${key} ${value}, with words`);
      assert.deepEqual((p.entity() as Json).params, { [key]: value });
      p.forget(); looked.push(`${name} ${value}`);
    }
  }
  for (const x of ['wall_board blackboard', 'wall_board corkboard', 'television flat']) assert.ok(looked.includes(x), x);
});

test('#9330: a television draws the picture its state names, with a face for words in the same mesh', async () => {
  (globalThis as { location?: unknown }).location ??= { pathname: '/', search: '', hash: '', origin: 'http://offline.invalid', href: 'http://offline.invalid/' };
  const THREE = await import('three'), { meshFor } = await import('../gen-mesh/registry.ts');
  await import('../gen-mesh/kits/sign.mesh.ts');
  const p = page('television'); p.feed({}, { showing: 'eden:off' });
  const def = p.def() as never as Parameters<typeof meshFor>[0] & { make: { args: Json } };
  const drawn = (showing: string) => { const tints: string[] = [], g = meshFor(def)!.build({ materials: { get: () => new THREE.MeshStandardMaterial(), colorOf: () => '#ffffff' }, tint: (k: string, d: string) => { tints.push(k); return d; }, def, entity: { id: 'tv', state: { showing } }, params: {}, args: def.make.args, preview: false, baked: { box: [1, 1, 1] } } as never); assert.ok(g); return tints; };
  const glass = drawn('off'), sea = drawn('sea');
  assert.ok(glass.includes('glass') && !glass.includes('p5'));
  assert.ok(sea.includes('p5') && !sea.includes('glass'));
  p.forget();
});

test('#9330: a long line is broken at its words where that makes it larger on the sign', () => {
  const def: SignDef = { tags: ['sign-text'], state: { text: { type: 'string' } }, make: { args: { faces: [{ w: 0.5, h: 0.7 }] } } }, kind = { textFields: { words: 1 }, written: ['words'] };
  assert.equal(signState(def, kind, { 1: 'Fresh bread at noon' })!.text, 'Fresh\nbread\nat noon');
  assert.equal(signState({ ...def, make: { args: { faces: [{ w: 0.5, h: 0.1, line: 0 }] } } }, kind, { 1: 'To the pond' })!.text, 'To the pond', 'an arm has one line');
});

test('#9330: a picture address an act can write is loaded only from this site; another is drawn as words', () => {
  const def: SignDef = { tags: ['sign-text'], state: { media: { type: 'string' }, text: { type: 'string' }, title: { type: 'string' } } };
  const kind = { textFields: { picture: 1, title: 2 }, written: ['picture'] };
  assert.equal(signState(def, kind, { 1: 'https://elsewhere.example/x.png', 2: 'T' })!.media, '');
  assert.equal(signState(def, kind, { 1: '//elsewhere.example/x.png' })!.media, '');
  // a browser reads these as //elsewhere.example too: what loads a picture (signMediaPath) gives no address for them
  for (const url of ['/\t/elsewhere.example/x.png', '/\n/elsewhere.example/x.png', '/\\elsewhere.example/x.png']) assert.equal(signMediaPath(signState(def, kind, { 1: url })!.media), null, JSON.stringify(url));
  assert.equal(signState(def, kind, { 1: '/media/x.png' })!.media, '/media/x.png');
  assert.equal(signState(def, { textFields: { picture: 1 } }, { 1: 'https://elsewhere.example/x.png' })!.media, 'https://elsewhere.example/x.png');
  const eleven = Array.from({ length: 11 }, (_, i) => `${'  '.repeat(i)}🟦`).join('\n');
  assert.deepEqual(signState(def, kind, { 1: eleven, 2: 'T' }), { media: '', text: eleven, blank: false, title: 'T' }, 'every row and every space of it');
  assert.equal(signState(def, kind, {})!.blank, true, 'nothing painted yet: an empty canvas, not a stand-in');
  assert.equal(signState(def, { textFields: { picture: 1 } }, {})!.blank, undefined, 'one no act can paint keeps the picture it came with');
});

/** The page with one thing of the world's scene of `kind` that borrows `entry` (field 27) and is drawn by `def`. */
function borrower(kind: string, borrows: string, def: typeof LIB[number]) {
  const k = new CreatorKinds(), id = 't.borrower', eid = 'e_0badcafe';
  k.addFollows(Object.fromEntries(ENTRIES));
  const defs = new Map<string, unknown>(LIB.map((d) => [d.ref, d])), entities = new Map<string, Json>([[eid, { id: eid, def: def.ref, p: [3, 0, 4], yaw: 1 }]]);
  let seq = 1;
  return (texts: Record<number, string | null>) => {
    k.apply([{ id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null },
      { id, kind: `${kind}@1220aa`, parent: 'root', pos: [3000, 0, 4000], rot: [Q, 0, 0, 0], slot: null, origin: eid, gone: false, fields: { 27: borrows }, texts }] as unknown as Parameters<typeof k.apply>[0], []);
    for (const x of (k.next({ seq: 1, model: { entities, defs, resolvedDef: (r: string) => defs.get(r) } } as never, seq++)?.diff as { upserts: Json[] } | undefined)?.upserts ?? []) entities.set(x.id as string, x);
    return entities.get(eid)!.state as Json | undefined;
  };
}
test('#11612: a thing with a part that hangs is drawn by its own shape where the older model has none that does, and by that model where it has', () => {
  type Shapes = { args: { shapes: { role?: string }[] } };
  const swinging = (d: { make?: unknown }) => (d.make as Shapes).args.shapes.some((s) => s.role === 'hang');
  // a town's swing of boxes that stand still (the world's own def), and one a creator puts down there beside it
  const boxes = { ...newest('eden:swings'), ref: 'sea-swing@1', name: 'sea-swing', make: { kind: 'gen', gen: 'kit/2', args: { v: 2, shapes: [{ kind: 'box', at: [0, 1.5, 0], size: [3, 3, 1], tint: 'pole' }] } } } as typeof LIB[number];
  const town = page('sea_swing', 'e_0badcafe', boxes); town.feed({});
  assert.notEqual(town.def().ref, boxes.ref); assert.ok(swinging(town.def())); assert.equal(town.feed({}), undefined, 'and it stays so');
  const put = page('sea_swing', undefined, boxes); put.feed({}); assert.ok(swinging(put.def()));
  for (const origin of ['e_0badcafe', undefined]) { const lib = newest('eden:swings'), p = page('swings', origin, lib); p.feed({}); assert.ok(swinging(lib)); assert.equal(p.def().ref, lib.ref, 'the library\'s swings go to and fro themselves'); }
});
test('a thing that borrows another kind\'s entry shows the words an act writes there; its own words always win', () => {
  const easel = LIB.find((d) => d.ref === 'core-easel@2') ?? LIB.find((d) => d.name === 'core-easel')!, f = entry('mural_panel').state!;
  assert.equal(ENTRIES.has('eden:garden_bed'), false, 'it has no entry of its own');
  const says = borrower('eden:garden_bed', 'eden:mural_panel', easel), work = '🟦　🟦\n　🟥';
  assert.deepEqual(says({}), { media: '', text: '', blank: true, title: '' }, 'empty until somebody paints on it');
  assert.deepEqual(says({ [f.picture.n]: work, [f.title.n]: 'Signal' }), { media: '', text: work, blank: false, title: 'Signal' });
  assert.deepEqual(says({ [f.picture.n]: null, [f.title.n]: null }), { media: '', text: work, blank: false, title: 'Signal' }, 'words not here yet leave what is drawn');
  assert.equal(says({ [f.picture.n]: '🟩\n🟩' })!.text, '🟩\n🟩', 'painted over');
  // one with words of its own that borrows as well: its own field is read, by its own number
  const board = borrower('eden:chalkboard', 'eden:mural_panel', newest('eden:chalkboard')), words = entry('chalkboard').state!.words.n;
  assert.equal(board({ [words]: 'Bread' })!.text, 'Bread');
  // and one that borrows an entry no act writes in keeps the pictures it came with
  const wall = borrower('eden:gallery_wall', 'eden:screen', easel);
  assert.equal(wall({}), undefined);
});

test('#11766: the easel shows what is painted on it by its own entry, and what was painted while it borrowed the wall panel\'s', () => {
  const easel = newest('eden:easel'), own = entry('easel').state!, was = entry('mural_panel').state!, work = '🟦　🟦\n　🟥';
  assert.deepEqual([own.picture.n, own.title.n], [was.picture.n, was.title.n], 'a painting is kept under the numbers it was saved by');
  for (const [goes, f] of [['eden:easel', own], ['eden:mural_panel', was]] as const) {
    const says = borrower('eden:easel', goes, easel);
    assert.deepEqual(says({}), { media: '', text: '', blank: true, title: '' }, `${goes}: empty until somebody paints on it`);
    assert.deepEqual(says({ [f.picture.n]: work, [f.title.n]: 'Signal' }), { media: '', text: work, blank: false, title: 'Signal' }, goes);
    assert.deepEqual(says({ [f.picture.n]: null, [f.title.n]: null }), { media: '', text: work, blank: false, title: 'Signal' }, `${goes}: words not here yet leave what is drawn`);
    assert.equal(says({ [f.picture.n]: '🟩\n🟩' })!.text, '🟩\n🟩', `${goes}: painted over`);
  }
});

/** Kinds whose entry has words for everyone and no face, with no library sign either: nothing on the page can show them
 *  until the entry has a face. A new kind belongs here only by a decision. */
const NO_FACE = ['book', 'conference_question', 'guestbook_line', 'intention_burner', 'journal_entry', 'lectern', 'letter', 'mural_panel', 'notebook_line', 'pinned_note', 'poll_option', 'sealed_letter', 'trail_sign', 'zine'].map((k) => `eden:${k}`);
test('#9330: every library kind with words for everyone shows them, or is listed as having no face', () => {
  const missing: string[] = [];
  for (const [kind, e] of ENTRIES) {
    const f = followKind(e), names = Object.keys(f.textFields ?? {});
    if (!names.length || !e.looks) continue;
    const faces = textFaces(e).some((x) => x.shows !== 'board'), lib = newest(kind);
    const texts = Object.fromEntries(names.map((n) => [f.textFields![n], n === 'picture' ? '/x.png' : `the ${n}`]));
    const says = signState(lib, f, texts);
    if (says) for (const n of writtenFields(e)) assert.ok(n === 'picture' || JSON.stringify(says).replaceAll('\\n', ' ').includes(`the ${n}`), `${kind}: a written ${n} is drawn`);
    if (says) assert.ok(saysAlready(says, says));
    if (!faces && !says) missing.push(kind);
  }
  assert.deepEqual(missing.sort(), NO_FACE);
});

test('#11624: a scene\'s drawing with words printed on it keeps them until others are written, and has them again once those are wiped', () => {
  const printed = { ref: 'town-board@1', name: 'town-board', version: 1, form: 'point', params: {}, components: {}, make: { kind: 'gen', gen: 'kit/2', args: { v: 2, shapes: [{ kind: 'box', at: [0, 1, 0], size: [2, 1, 0.1], faces: [{ side: 'front', text: ['Welcome'] }] }] } } };
  const p = page('welcome_board', 'e_0badcafe', printed as unknown as typeof LIB[number]);
  p.feed({});
  assert.equal(p.entity().def, 'town-board@1', 'as the scene drew it');
  p.feed({ words: 'Market on Sunday' });
  assert.ok(hasTextFaces(p.def()), 'drawn with a face for what was written');
  assert.equal(wordsOf(p.eid, 'words'), 'Market on Sunday');
  p.feed({});
  assert.equal(p.entity().def, 'town-board@1', 'its own words again');
  p.forget();
});
