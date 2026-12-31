// A chair, a crate, a pot in a Soul's hand was drawn as a hammer, a loaf as a slice of bread: the page had a picture in the hand
// only of a kind with one grip whose entry was bound to its revision, which no thing of a kind the library draws has. Every kind
// a body can take is drawn as itself, and held where its kind says, one put in the world since or one of its first scene.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { CreatorKinds, setHeldKinds } from './creator-kinds.ts';
import { CarriedParts } from './take-parts.ts';
import { entryLooks, libraryDef } from './source/stream-scene.ts';
import { setKindEntries } from './kind-entries.ts';
import { heldKindOf, isBox } from './held-kind.ts';
import { holdOf } from '../../../../mars/viewer/app/engine-view/held-hold.ts';
import '../gen-mesh/kit.mesh.ts';

const Q = 2 ** 30, HASH = 'ab'.repeat(32), at = new URL('../../../../content/kinds/', import.meta.url), enc = new TextEncoder();
type Entry = { kind: string; owner?: string; motion?: { how?: string }; geometry?: { bounds_mm?: number[] }; points?: Record<string, { role: string }>; looks?: { shape?: { shapes?: unknown[] } };
  forms?: Record<string, { effects?: { what?: unknown; into?: unknown }[] }> };
const all = readdirSync(at, { recursive: true, encoding: 'utf8' }).filter((f) => f.endsWith('.json')).map((f) => JSON.parse(readFileSync(new URL(f, at), 'utf8')) as Entry);
/** The kinds one body can have in its hands: those it carries by hand, and those a form hands it. */
const taken = all.filter((e) => e.owner === 'thing' && (['one_hand', 'two_hands'].includes(e.motion?.how ?? '')
  || Object.values(e.forms ?? {}).some((f) => (f.effects ?? []).some((x) => String(x.into ?? '').startsWith('actor_hand') && (x.what ?? 'this') === 'this'))));
const looks = new Map(all.map((e) => [e.kind, enc.encode(JSON.stringify(e))]));
const bounds = Object.fromEntries(all.flatMap((e) => (e.geometry?.bounds_mm ? [[e.kind, e.geometry.bounds_mm]] : [])));

const body = { id: 'b.1', kind: 'souls:humanoid@1', parent: null, soul: 's', pos: [0, 0, 0], rot: [Q, 0, 0, 0], slot: null };
const inHand = (kind: string, extra: object = {}) => ({ id: 'w.1', kind: `${kind}@1220${HASH}`, parent: 'b.1', slot: 1, pos: [0, 0, 0] as const, rot: [Q, 0, 0, 0] as const, ...extra });
/** The page with that thing in a hand: `entries`, whether its looks file has come. */
function page(thing: ReturnType<typeof inHand>, entries = true) {
  const kinds = new CreatorKinds(), release = setHeldKinds(kinds), parts = new CarriedParts(kinds, entryLooks(bounds));
  setKindEntries(entries ? looks : new Map());
  parts.receive({ t: 'snapshot', s: { nodes: [body, thing], removed: [] } } as never);
  kinds.apply([body, thing] as never, []);
  if (entries) parts.addLooks(looks);
  return { parts, release };
}

test('every kind a body can take is drawn as itself in the hand, and held by its own points', () => {
  assert.ok(taken.length >= 180, `${taken.length} kinds`);
  const lost: string[] = [], held: string[] = [];
  for (const e of taken) for (const first of [false, true]) {
    const def = first ? libraryDef(e.kind) : undefined;
    if (first && !def) continue; // (its kind's own shape is what draws it then, as one put there since)
    const thing = inHand(e.kind, first ? { origin: 'e_thing001', def: def!.ref } : {}), { release } = page(thing);
    try {
      const kind = heldKindOf(thing as never), grips = Object.values(kind?.points ?? {}).filter((p) => p.role === 'grip'), named = Object.values(e.points ?? {}).filter((p) => p.role === 'grip');
      if (!kind || (isBox(kind.def) && e.looks?.shape?.shapes?.length)) lost.push(`${e.kind}${first ? ' (first scene)' : ''}`);
      if (grips.length !== named.length) held.push(`${e.kind}: ${grips.length} of its ${named.length} grips`);
      const [w, h, d] = bounds[e.kind].map((v) => v / 1000), hold = holdOf(grips.map((p) => p.at), { min: [-w / 2, 0, -d / 2], max: [w / 2, h, d / 2] });
      const byOne = grips.some((p) => p.at.every((v, k) => v === hold.grip[k])); // the one it names, or the one left beside the two ends that a crew holds (#12181)
      if (![hold.grip, ...(hold.pair ?? [])].every((p) => p.every(Number.isFinite)) || (!byOne && hold.turn === undefined)) held.push(`${e.kind}: held nowhere`);
      if (hold.pair && Math.hypot(...hold.pair[0].map((v, k) => v - hold.pair![1][k])) > 1.01) held.push(`${e.kind}: no arms are that wide`);
    } finally { release(); }
  }
  assert.deepEqual(lost, [], 'drawn as another thing, or as a box');
  assert.deepEqual(held, []);
});

test('a lamp, a tool and a box are held as they were; a mug brings its rim along, for the sip that names it', async () => {
  (globalThis as { location?: unknown }).location ??= new URL('https://world.example/w/test/');
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, context, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export {meshFor} from './registry.ts';" } : next(url, context); } });
  const { WorldEntityLayer } = await import('../WorldEntityLayer.ts').finally(() => hook.deregister());
  const layer = new WorldEntityLayer((p) => p), model = new WorldModel({ constants: { ground: 'land' }, seed: 'held' });
  model.library = coreLibrary(); (layer as unknown as { model: WorldModel }).model = model;
  try {
    for (const [kind, contacts] of [['eden:oil_lantern', false], ['eden:hammer', false], ['eden:crate', false], ['eden:cup', true]] as const) {
      const thing = inHand(kind), { release } = page(thing);
      try {
        const { object, bounds, dispose, contacts: touched, ...hold } = layer.heldPicture(thing as never)!, points = Object.values(heldKindOf(thing as never)!.points);
        assert.deepEqual(hold, holdOf(points.filter((p) => p.role === 'grip').map((p) => p.at), bounds), `${kind}: in the hand by its grips and its size alone`);
        assert.equal(!!touched?.rim, contacts, kind); dispose();
      } finally { release(); }
    }
  } finally { layer.dispose(); }
});

test('a thing whose kind has no entry is held by the grip of the one it borrows (field 27), and its long name spoils nothing', () => {
  const grip = (thing: ReturnType<typeof inHand>) => { const { release } = page(thing); try { return Object.values(heldKindOf(thing as never)?.points ?? {}).filter((p) => p.role === 'grip').map((p) => p.at); } finally { release(); } };
  const first = (def: string) => ({ origin: 'e_thing001', def }), lent = (entry: string, def: string) => ({ ...first(def), fields: { 27: entry } });
  const kettle = [[-0.135, 0.15, 0]], cup = [[0.062, 0.048, 0]];
  assert.deepEqual(grip(inHand('eden:core_mars_fridge_top_electric_kettle', lent('eden:kettle', 'core-mars-fridge-top-electric-kettle@2'))), kettle);
  assert.deepEqual(grip(inHand('eden:kettle', first('core/kettle@1'))), kettle);
  assert.deepEqual(grip(inHand('eden:core_mars_table_cup', lent('eden:cup', 'core-mars-table-cup@2'))), cup);
  assert.deepEqual(grip(inHand('eden:cup', lent('eden:kettle', 'core/cup@2'))), cup, 'its own entry goes first');
  assert.deepEqual(grip(inHand('eden:core_mars_table_cup', first('core-mars-table-cup@2'))), [], 'it borrows none');
  assert.deepEqual(grip(inHand('eden:core_mars_folding_chair', lent('eden:chair', 'core-mars-folding-chair@2'))), [], 'one hand at its back does not carry a broad thing: by its two sides');
});

test('a thing whose look has not come is held as its box, and drawn anew once the look is here', async () => {
  (globalThis as { location?: unknown }).location ??= new URL('https://world.example/w/test/');
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, context, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export {meshFor} from './registry.ts';" } : next(url, context); } });
  const { WorldEntityLayer } = await import('../WorldEntityLayer.ts').finally(() => hook.deregister());
  const own = taken.find((e) => !libraryDef(e.kind) && e.looks?.shape?.shapes?.length)!, thing = inHand(own.kind), { parts, release } = page(thing, false);
  const layer = new WorldEntityLayer((p) => p), model = new WorldModel({ constants: { ground: 'land' }, seed: 'held' });
  model.library = coreLibrary(); (layer as unknown as { model: WorldModel }).model = model;
  try {
    const box = layer.heldPicture(thing as never)!;
    assert.ok(box && isBox(heldKindOf(thing as never)!.def), 'its box, till its look is here');
    assert.equal(box.current!(), true);
    setKindEntries(looks); parts.addLooks(looks);
    assert.equal(box.current!(), false, 'its look is here');
    box.dispose();
    const itself = layer.heldPicture(thing as never)!;
    assert.ok(!isBox(heldKindOf(thing as never)!.def)); assert.equal(itself.current, undefined);
    itself.dispose();
  } finally { release(); layer.dispose(); setKindEntries(new Map()); }
});
