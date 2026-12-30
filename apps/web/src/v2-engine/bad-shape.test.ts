// #10091: a creator's kind whose shape the page cannot build is a box of its size; everything else is drawn as if nothing
// had happened, whether the kind is there when the page opens or comes later.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { WorldModel } from '@souls/world-compiler';
import { CreatorKinds, entityId, kindDef } from './creator-kinds.ts';
import { setKindEntries } from './kind-entries.ts';

const Q = 2 ** 30, bytes = (v: unknown) => new TextEncoder().encode(JSON.stringify(v));
const root = { id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0] as [number, number, number], rot: [Q, 0, 0, 0] as [number, number, number, number], slot: null };
const node = (id: string, kind: string, extra = {}) => ({ id, kind, parent: 'root', pos: [1_000_000, 0, 0] as [number, number, number], rot: [Q, 0, 0, 0] as [number, number, number, number], slot: null, ...extra });
const box = { kind: 'box', at: [0, 500, 0], size: [400, 1000, 400] }, sq = [[-100, -100], [100, -100], [100, 100], [-100, 100]];
const record = (kind: string, shapes: unknown, more = {}) => ({ format: 'souls-entry/1', kind, owner: 'thing', geometry: { bounds_mm: [400, 1000, 600] }, looks: { shape: { shapes, palette: { iron: '#333333' } } }, text: { card: 'A thing.' }, ...more });
const GOOD = record('mine:good', [box]);
const BAD: Record<string, unknown> = {
  'a well of 40 sides': record('mine:bad', [box, { kind: 'cyl', at: [0, 0, 0], r: 600, h: 900, segments: 40 }]),
  'a loft': record('mine:bad', [{ kind: 'loft', at: [0, 0, 0], polygon: sq, top: sq, h: 100 }]),
  'a hole': record('mine:bad', [{ kind: 'extrude', at: [0, 0, 0], polygon: sq, holes: [sq.map((p) => p.map((v) => v / 2))], h: 100 }]),
  'a colour of the palette as material': record('mine:bad', [{ ...box, material: 'iron' }]),
  'too many shapes': record('mine:bad', Array.from({ length: 600 }, () => box)),
  'a shape that is none': record('mine:bad', [box, null, 7, 'cyl']),
  'an outline to sweep': record('mine:bad', [{ kind: 'sweep', at: [0, 0, 0], path: [[0, 0, 0], [0, 100, 0]], profile: sq }]),
  'kit parts of 40 sides': record('mine:bad', undefined, { looks: undefined, geometry: { bounds_mm: [400, 1000, 600], parts: [{ kind: 'cyl', at: [0, 0, 0], r: 60, h: 90, segments: 40 }] } }),
  'kit parts with no place': record('mine:bad', undefined, { looks: undefined, geometry: { bounds_mm: [400, 1000, 600], parts: [{ kind: 'cyl', r: 60, h: 90 }, { kind: 'box', from: 3, to: [1] }] } }),
  'a state with no values': record('mine:bad', [box], { state: { mood: { n: 30, type: 'enum' } } }),
  'a looks table of odds': record('mine:bad', [box], { state: { on: { n: 30, type: 'bool', default: true } }, looks: { shape: { shapes: [box] }, table: [null, 3, { field: 'on', part: 5 }, { field: 'nosuch' }] } }),
};
const quiet = <T,>(f: () => T): { got: T; said: string[] } => { const said: string[] = [], warn = console.warn; console.warn = (m: unknown) => { said.push(String(m)); }; try { return { got: f(), said }; } finally { console.warn = warn; } };

test('each is a definition the world model builds, of its own size, and the page says so once', () => {
  let n = 0;
  for (const [what, entry] of Object.entries(BAD)) {
    const e = { ...(entry as object), kind: `mine:bad_${++n}` }, full = `${e.kind}@1220${String(n).padStart(12, '0')}`;
    const { got: d, said } = quiet(() => { kindDef(full, bytes(e)); return kindDef(full, bytes(e)); });
    assert.ok(d, `${what}: is drawn`);
    const m = new WorldModel({ constants: { ground: 'land' }, seed: 'bad-shape' });
    m.defs.set(d.def.ref, d.def);
    const baked = m.bake(m.resolvedDef(d.def.ref)!, {}, 0);
    if (!said.length) continue; // the kit draws this one after all
    assert.equal(said.length, 1, `${what}: said once`);
    assert.match(said[0], new RegExp(`^mine:bad_${n} is drawn as a plain box, its shape cannot be built: .`), what);
    assert.deepEqual(baked.box, [0.4, 1, 0.6], what);
  }
});

test('what the kit refuses is boxed, and only that', () => {
  const boxed = Object.entries(BAD).filter(([, e]) => quiet(() => kindDef('mine:bad@12200000000000aa', bytes(e))!).got.def.name.endsWith('-box')).map(([what]) => what);
  // a loft and a hole are drawn (#11565); one that asks for the old look has neither
  const drawn = ['a loft', 'a hole'], old = (e: any) => ({ ...e, looks: { shape: { ...e.looks.shape, v: 1 } } });
  assert.deepEqual(boxed.slice(0, 3), Object.keys(BAD).slice(0, 5).filter((what) => !drawn.includes(what)));
  for (const what of drawn) { assert.ok(!boxed.includes(what), what); assert.ok(quiet(() => kindDef('mine:bad@12200000000000aa', bytes(old(BAD[what])))!).got.def.name.endsWith('-box'), what); }
  assert.ok(!kindDef('mine:good@12200000000000ab', bytes(GOOD))!.def.name.endsWith('-box'));
});

test('a thing of it, and those placed before and after it, reach the picture: there from the start, or defined while it is open', () => {
  for (const [what, entry] of Object.entries(BAD)) for (const later of [false, true]) {
    const k = new CreatorKinds((h) => `/v2/uploads/${h}`), layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
    const good = [root, node('kg', 'souls:kind', { defines: 'mine:good@aa', entry: bytes(GOOD) }), node('aa11.1', 'mine:good@aa')], bad = [node('kb', 'souls:kind', { defines: 'mine:bad@bb', entry: bytes(entry) }), node('aa11.2', 'mine:bad@bb')], last = [node('aa11.3', 'mine:good@aa')];
    const got: string[] = [], next = () => { const d = k.next(layer, 2); for (const e of (d?.diff.upserts ?? []) as { id: string }[]) { got.push(e.id); layer.model.entities.set(e.id, e); } for (const x of (d?.diff.defs ?? []) as { ref: string }[]) layer.model.defs.set(x.ref, x); };
    quiet(() => { if (later) { k.apply(good, []); next(); k.apply(bad, []); next(); k.apply(last, []); next(); } else { k.apply([...good, ...bad, ...last], []); next(); } });
    assert.deepEqual(got.sort(), ['aa11.1', 'aa11.2', 'aa11.3'].map(entityId).sort(), `${what}, ${later ? 'later' : 'from the start'}`);
  }
});

test('a kind is drawn whatever the length of its name, and two whose long names begin alike stay two; one that cannot be drawn is named', () => {
  const at = '@1220' + '7'.repeat(12), long = 'mine:painters_house_with_a_wide_window_to_the_north_', drawn = (kind: string, e: object = GOOD) => quiet(() => kindDef(kind + at, bytes({ ...e, kind })));
  for (let n = 1; n <= 64; n++) { const { got, said } = drawn(`mine:${'a'.repeat(n)}`); assert.deepEqual([got?.def.name.endsWith('-box'), said], [false, []], `${n} letters`); }
  assert.equal(drawn('mine:good').got!.def.name, 'v2-mine-good-777777777777', 'a short one keeps its name');
  const two = ['garden', 'street'].map((end) => drawn(long + end).got!.def), m = new WorldModel({ constants: { ground: 'land' }, seed: 'long-names' });
  for (const d of two) { m.defs.set(d.ref, d); assert.ok(m.bake(m.resolvedDef(d.ref)!, {}, 0).colliders.length); }
  assert.equal(m.defs.size, 2, two.map((d) => d.ref).join());
  assert.equal(drawn(`${long}box`, BAD['too many shapes'] as object).got!.def.name.endsWith('-box'), true, 'its box has room for its name too');
  const none = quiet(() => kindDef(`mine:torn${at}`, new TextEncoder().encode('{torn')));
  assert.deepEqual([none.got, none.said], [null, []], 'its record alone says nothing yet');
});

test('#12109: a thing with nothing to draw is named, once for its kind; one the library or its solids draw, or a kind the page knows, is not', () => {
  const k = new CreatorKinds((h) => `/v2/uploads/${h}`), layer = { seq: 1, model: { entities: new Map<string, { id: string }>(), defs: new Map<string, unknown>() } };
  const kind = (id: string, name: string, entry: Uint8Array) => node(id, 'souls:kind', { defines: `${name}@bb`, entry }), none = new Uint8Array(0), torn = new TextEncoder().encode('{torn');
  const next = () => (k.next(layer, 2)?.diff.upserts ?? []) as { id: string }[];
  const early = quiet(() => {
    k.apply([root, kind('k1', 'eden:birdbath', none), kind('k2', 'mine:lost', torn), kind('k3', 'mine:solid', none), kind('k4', 'mine:late', none), kind('k5', 'mine:unused', torn), kind('k6', 'eden:newer', none), kind('k7', 'eden:spot', none),
      node('aa11.1', 'eden:birdbath@bb'), node('aa11.2', 'mine:lost@bb'), node('aa11.3', 'mine:lost@bb'), node('aa11.4', 'mine:solid@bb', { solids: [[0, 0, 300, 300, 0, 0, 900]] }), node('aa11.6', 'eden:newer@bb'), node('aa11.7', 'eden:spot@bb')], []);
    k.apply([kind('k4', 'mine:late', bytes(GOOD)), node('aa11.5', 'mine:late@bb')], []);
    return next();
  });
  assert.deepEqual(early.got.map((e) => e.id).sort(), ['aa11.1', 'aa11.4', 'aa11.5'].map(entityId).sort());
  assert.equal(early.said.length, 1, early.said.join('\n')); assert.match(early.said[0], /^mine:lost is not drawn, its record cannot be read: ./);
  // the page's own list of kinds is here: what is on it draws nothing on purpose
  setKindEntries(new Map([['eden:spot', bytes({ format: 'souls-entry/1', kind: 'eden:spot' })]]));
  const late = quiet(() => { k.apply([kind('entry:eden:spot', 'eden:spot', bytes({ format: 'souls-entry/1', kind: 'eden:spot' }))], []); next(); next(); });
  assert.deepEqual(late.said, ['eden:newer is not drawn, its record cannot be read: the world sent none']);
});
