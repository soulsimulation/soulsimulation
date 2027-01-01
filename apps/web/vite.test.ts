import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import ts from 'typescript';
import { build } from 'vite';
import { coreLibrary } from '@souls/world-compiler';
import { checkPhaseOne, grownSinceMain, kindBounds, kindModels, kitWords, phaseOne, PHASE_ONE_CEILING, withoutDracoDefaults } from './vite.config.ts';
import { LOOKS } from './src/creatures/looks.ts';
import { thingFront } from './src/camera/place-shot.ts';
import { movedLook } from './src/v2-engine/moved-bodies.ts';
import { hearLeftOut, loudCopy, marked, ofDrawing, withLeft } from './src/v2-engine/left-out.ts';
import { strikesOf } from './src/gen-mesh/struck.ts';
import { kindDef } from './src/v2-engine/creator-kinds.ts';
import { propOf } from './src/v2-engine/take-bodies.ts';
import { readsAt } from './src/people/at-a-thing.ts';
import { rideFacts, turningParts } from './src/v2-engine/seat-turns.ts';
import { slowestKind } from './src/v2-engine/things-then.ts';
import { sidesOf } from './src/v2-engine/rally-turns.ts';
import { floorRule } from './src/camera/floor.ts';
import { sampleTake } from './src/replay/take/replay.ts';
import type { Take } from './src/replay/take/types.ts';
import { WorldGames } from './src/things/WorldGames.ts';
import { V2Bridge } from './src/v2-engine/bridge.ts';
import { setKindEntries } from './src/v2-engine/kind-entries.ts';
import { KIND_BOUNDS, KIND_SLOTS } from './src/v2-engine/source/kind-bounds.ts';
import { TICK_US } from './src/v2-engine/takes.ts';
import { DT } from './src/v2-engine/tick.ts';

// #8653: 145 kinds declare the one point a hand holds them by; the page's copy dropped it, so a hand went to a thing's foot
// and the thing was drawn its grip's height inside the table it was taken from or put on.
test('#8653, #10973, #11938: a kind\'s grip, its contacts and its outlets go with its looks, with where a body stands, and no other point does', async () => {
  const plugin = kindBounds(), emitted = new Map<string, string>(), read: string[] = [];
  const context = { addWatchFile(f: string) { read.push(f); }, emitFile(a: { name: string; source: string }) { emitted.set(a.name, a.source); return a.name; } };
  (plugin.configResolved as (c: { command: string }) => void)({ command: 'build' });
  (plugin.transform as (this: typeof context, code: string, id: string) => unknown).call(context, '', '/src/v2-engine/source/kind-bounds.ts');
  type Points = Record<string, { role?: string }>;
  const looks = JSON.parse(emitted.get('kind-looks.json')!) as Record<string, { points?: Points }>;
  const kept = (p: Points | undefined) => Object.fromEntries(Object.entries(p ?? {}).filter(([, x]) => x.role === 'grip' || x.role === 'stand' || x.role === 'contact' || x.role === 'outlet'));
  let grips = 0;
  for (const f of read) { const e = JSON.parse(readFileSync(f, 'utf8')) as { kind: string; points?: Points }; if (!looks[e.kind]) continue;
    assert.deepEqual(looks[e.kind].points ?? {}, kept(e.points), e.kind); grips += Object.values(e.points ?? {}).filter((x) => x.role === 'grip').length; }
  assert.ok(grips > 100, `${grips} grips`);
});

// #10093: the page draws a car under the riders of a ride by what its entry says of the ride (seat-turns.ts needsCar); the page's
// copy of the entries dropped that.
test('#10093: what an entry says of its ride goes with its looks', () => {
  const plugin = kindBounds(), emitted = new Map<string, string>(), read: string[] = [];
  const context = { addWatchFile(f: string) { read.push(f); }, emitFile(a: { name: string; source: string }) { emitted.set(a.name, a.source); return a.name; } };
  (plugin.configResolved as (c: { command: string }) => void)({ command: 'build' });
  (plugin.transform as (this: typeof context, code: string, id: string) => unknown).call(context, '', '/src/v2-engine/source/kind-bounds.ts');
  const looks = JSON.parse(emitted.get('kind-looks.json')!) as Record<string, { ride?: object; points?: Record<string, object> }>; const rides: string[] = [];
  for (const f of read) { const e = JSON.parse(readFileSync(f, 'utf8')) as { kind: string; ride?: { ground: string; returns: boolean; stops?: string[]; seats?: string[] }; slots?: Record<string, { at_mm?: number[] }>; points?: Record<string, object> }; if (!looks[e.kind]) continue;
    // The page's copy is JSON: a ride without stops of its own (#10182: it calls at stops that stand in the world) has none there.
    assert.deepEqual(looks[e.kind].ride, e.ride && JSON.parse(JSON.stringify({ ground: e.ride.ground, returns: e.ride.returns, stops: e.ride.stops, ...(e.ride.seats?.length ? { seats_mm: e.ride.seats.map((s) => e.slots![s].at_mm) } : {}) })), e.kind);
    for (const s of e.ride?.stops ?? []) assert.deepEqual(looks[e.kind].points?.[s], e.points![s], `${e.kind}: where its stop ${s} is`); if (e.ride) rides.push(e.kind); }
  assert.ok(rides.length >= 4 && rides.includes('eden:open_bus'), `the rides: ${rides}`);
});

test('#10758: from which place a thing is driven goes with its looks', () => {
  const plugin = kindBounds(), emitted = new Map<string, string>(), read: string[] = [];
  const context = { addWatchFile(f: string) { read.push(f); }, emitFile(a: { name: string; source: string }) { emitted.set(a.name, a.source); return a.name; } };
  (plugin.configResolved as (c: { command: string }) => void)({ command: 'build' });
  (plugin.transform as (this: typeof context, code: string, id: string) => unknown).call(context, '', '/src/v2-engine/source/kind-bounds.ts');
  const looks = JSON.parse(emitted.get('kind-looks.json')!) as Record<string, { vehicle?: object }>, driven: string[] = [];
  for (const f of read) { const e = JSON.parse(readFileSync(f, 'utf8')) as { kind: string; vehicle?: { drive: string } }; if (!looks[e.kind]) continue;
    assert.deepEqual(looks[e.kind].vehicle, e.vehicle && { drive: e.vehicle.drive }, e.kind); if (e.vehicle) driven.push(e.kind); }
  assert.ok(driven.includes('eden:rowing_boat') && driven.includes('eden:open_car'), `the driven things: ${driven}`);
});

test('physical entries with roles retain their shape, state and declared slot posture; activities stay object-free', async () => {
  const plugin = kindBounds(), emitted = new Map<string, string>();
  const context = { addWatchFile() {}, emitFile(a: { name: string; source: string }) { emitted.set(a.name, a.source); return a.name; } };
  const resolved = plugin.configResolved as (c: {command: string}) => void;
  resolved({command: 'build'});
  const transform = plugin.transform as (this: typeof context, code: string, id: string) => {code: string};
  const out = transform.call(context, '', '/src/v2-engine/source/kind-bounds.ts').code;
  const table = (name: string) => JSON.parse(out.match(new RegExp(`export const ${name} = (.*);`))![1]);
  assert.deepEqual(table('KIND_BOUNDS')['eden:hall_lecture'], [1600, 1200, 1600]);
  assert.deepEqual(table('KIND_BOUNDS')['eden:screen_lecture'], [4200, 3400, 7000], '#5766: the screen lecture, its screen 3.2 m behind');
  assert.equal(table('KIND_BOUNDS')['eden:lecture'], undefined, 'a logical lecture has no physical bounds');
  assert.deepEqual(table('KIND_SLOTS')['eden:hall_lecture'], [{row: [1, 0, 0, -520, 0, 1], posture: 'stand'}]);
  assert.equal(table('KIND_SLOTS')['eden:chair'][0].posture, 'sit');
  const looks = JSON.parse(emitted.get('kind-looks.json')!);
  // #5508: what says a kind is a building plan goes with its size and its looks, and no other kind's places do
  const plans = table('KIND_PLANS'), KINDS = ['mars:deck_bay', 'mars:deck_row_2', 'mars:deck_row_2_storey_2', 'mars:deck_row_3', 'mars:deck_single', 'mars:rack_bay', 'mars:shade_site'];
  assert.deepEqual(Object.keys(plans).sort(), KINDS);
  assert.deepEqual(plans['mars:shade_site'], {bent_a: {}, bent_b: {}, rail_l: {joins: [{to: 'bent_a'}, {to: 'bent_b'}]}});
  assert.deepEqual(Object.keys(looks).filter(k => looks[k].slots).sort(), KINDS);
  for (const k of KINDS) assert.deepEqual(looks[k].slots, plans[k]);
  assert.ok(looks['eden:hall_lecture'].looks.shape.shapes.length);
  assert.equal(looks['eden:lecture'], undefined);
  assert.equal(JSON.parse(emitted.get('kind-state.json')!)['eden:hall_lecture'].phase[0], 28);
  // #8654: a kind with a board carries its links and only the words its board names; a kind without carries neither
  assert.deepEqual(Object.keys(looks['eden:card_table'].text).sort(), ['board_cards', 'board_idle', 'board_pile', 'board_players', 'board_turn']);
  assert.equal(looks['eden:card_table'].links.turn.most, 1);
  assert.equal(looks['eden:hall_lecture'].text, undefined);
  assert.equal(looks['eden:hall_lecture'].links, undefined);
});

test('#6514: the first phase is the early entry and its static imports; past the ceiling the build fails naming the largest modules', () => {
  const chunk = (fileName: string, bytes: number, imports: string[], modules: Record<string, number>) =>
    ({ fileName, name: fileName.replace(/-.*/, ''), code: 'x'.repeat(bytes), imports, modules: Object.fromEntries(Object.entries(modules).map(([id, n]) => [id, { renderedLength: n }])) });
  const chunks = [
    chunk('early-a.js', 100, ['vendor-b.js', 'layer-c.js'], { '/src/start/early-entry.ts': 120 }),
    chunk('vendor-b.js', 5_000, [], { '/node_modules/three/build/three.core.js': 4_000, '/node_modules/zod/index.js': 2_000 }),
    chunk('layer-c.js', 900, ['vendor-b.js'], { '/src/world/WorldEntityLayer.ts': 1_500 }),
    chunk('main-d.js', 70_000, ['vendor-b.js'], { '/src/hud/Shell.tsx': 90_000 }),   // phase two: not counted
  ];
  const p = phaseOne(chunks, 'early-a.js');
  assert.deepEqual(p.files.map((f) => f.file), ['early-a.js', 'vendor-b.js', 'layer-c.js']);
  assert.equal(p.total, 6_000, 'the total is the sum of the first phase files raw bytes');
  assert.deepEqual(p.modules.map((m) => m.id.split('/').pop()), ['three.core.js', 'index.js', 'WorldEntityLayer.ts', 'early-entry.ts']);
  assert.doesNotThrow(() => checkPhaseOne(p, 6_000));
  assert.throws(() => checkPhaseOne(p, 5_999), (e: Error) => /6000 raw bytes, over the ceiling of 5999/.test(e.message) && /three\/build\/three\.core\.js 4000 \(vendor-b\.js\); node_modules\/zod\/index\.js 2000/.test(e.message));
  assert.ok(PHASE_ONE_CEILING % 51_200 === 0, 'the ceiling is a whole number of 50 KB');
});

test('past the ceiling the build also names the first phase files that grew since main', () => {
  const m = (id: string) => ({ id, bytes: 1, file: 'layer-c.js' });
  const modules = [m('/r/apps/web/src/a.ts'), m('/r/apps/web/src/new.ts'), m('/r/apps/web/src/less.ts'), m('/r/apps/web/src/same.ts'), m('/r/node_modules/three/three.core.js')];
  const was: Record<string, string> = { 'apps/web/src/a.ts': '100', 'apps/web/src/less.ts': '500' };
  const git = (...a: string[]) => {
    if (a[0] === 'merge-base') return 'abc';
    if (a[0] === 'rev-parse') return '/r';
    if (a[0] === 'diff') return 'apps/web/src/a.ts\napps/web/src/less.ts\napps/web/src/late.ts';
    if (a[0] === 'ls-files') return 'apps/web/src/new.ts';
    const size = was[a[2].replace('abc:', '')]; if (!size) throw Error('no such file'); return size;
  };
  const grown = grownSinceMain(modules, git, () => 400);
  assert.deepEqual(grown, [{ path: 'apps/web/src/new.ts', by: 400 }, { path: 'apps/web/src/a.ts', by: 300 }], 'not the smaller, the unchanged or a file outside the first phase');
  assert.throws(() => checkPhaseOne({ total: 2, modules }, 1, () => grown), /Grown since main \(source bytes\): apps\/web\/src\/new\.ts \+400; apps\/web\/src\/a\.ts \+300\. Largest/);
  assert.equal(grownSinceMain(modules, () => { throw Error('no git'); }, () => 1), null);
  assert.throws(() => checkPhaseOne({ total: 2, modules }, 1), /Grown since main \(source bytes\): unknown/);
});

// #11008: the build kept the looks of things only, so a place put at a point (a bridge, a reed bed) stood as a box of its solids.
test('#11008: every thing and place whose entry says how it looks reaches the page with that look, and none of them is a box', async () => {
  const { kindDef } = await import('./src/v2-engine/creator-kinds.ts');
  const plugin = kindBounds(), emitted = new Map<string, string>(), read: string[] = [];
  const context = { addWatchFile(f: string) { read.push(f); }, emitFile(a: { name: string; source: string }) { emitted.set(a.name, a.source); return a.name; } };
  (plugin.configResolved as (c: { command: string }) => void)({ command: 'build' });
  const { code } = (plugin.transform as (this: typeof context, code: string, id: string) => { code: string }).call(context, '', '/src/v2-engine/source/kind-bounds.ts');
  const bounds = JSON.parse(code.match(/export const KIND_BOUNDS = (.*);/)![1]) as Record<string, number[]>;
  const looks = JSON.parse(emitted.get('kind-looks.json')!) as Record<string, { looks: object }>, enc = new TextEncoder(), places: string[] = [];
  for (const f of read) {
    const e = JSON.parse(readFileSync(f, 'utf8')) as { kind: string; owner?: string; geometry?: { bounds_mm?: unknown }; looks?: { shape?: { shapes?: unknown[] } } };
    if ((e.owner !== 'thing' && e.owner !== 'place') || !e.geometry?.bounds_mm || !e.looks?.shape?.shapes?.length) continue;
    assert.ok(looks[e.kind] && bounds[e.kind], `${e.kind} says how it looks, and the page is not told`); // a look without its size is never read (take-parts.ts `define`)
    const d = kindDef(`${e.kind}@1220${'a'.repeat(12)}`, enc.encode(JSON.stringify(looks[e.kind])));
    assert.ok(d && !d.def.name.endsWith('-box'), `${e.kind} would stand as a box`);
    if (e.owner !== 'place') continue;
    places.push(e.kind);
    const { shape, table } = e.looks as { shape: object; table?: unknown };
    assert.deepEqual(looks[e.kind].looks, { shape, ...(table ? { table } : {}) }, `${e.kind}: with what its state shows (wildflowers once picked)`);
  }
  assert.ok(places.length >= 10, `${places.length} places`);
});

// #12076: the page has the places of the kinds it is built with from here, not from their entries: without it whoever goes down a slide has the legs through it.
test('a place that slopes away reaches the page with where the feet go (#12076)', () => {
  const context = { addWatchFile() {}, emitFile: (a: { name: string }) => a.name }, plugin = kindBounds(); (plugin.configResolved as (c: { command: string }) => void)({ command: 'build' });
  const { code } = (plugin.transform as unknown as (this: typeof context, code: string, id: string) => { code: string }).call(context, '', '/src/v2-engine/source/kind-bounds.ts');
  const places = Object.entries(JSON.parse(code.match(/export const KIND_SLOTS = (.*);/)![1]) as Record<string, { row: number[]; down?: number[] }[]>).flatMap(([k, all]) => all.filter((p) => p.down).map((p) => [k, p.row[0], ...p.down!.map(Math.round)]));
  assert.deepEqual(places, [['eden:slide', 1, 816, -458, 330, -1640]], 'a kind that has come to slope away goes into this list, and is looked at from the side');
});

test('a kind whose entry names a look of its own is said with it: beside its shape, and to the workers (#10510)', () => {
  const emitted = new Map<string, string>(), context = { addWatchFile() {}, emitFile(a: { name: string; source: string }) { emitted.set(a.name, a.source); return a.name; } };
  const of = (plugin: ReturnType<typeof kindBounds>, id: string) => { (plugin.configResolved as ((c: { command: string }) => void) | undefined)?.({ command: 'build' }); return (plugin.transform as unknown as (this: typeof context, code: string, id: string) => { code: string } | null).call(context, '', id); };
  const models = JSON.parse(of(kindModels(), '/src/v2-engine/source/kind-models.ts')!.code.match(/export const KIND_MODELS = (.*);/)![1]) as Record<string, string>;
  assert.equal(models['eden:bugbot'], 'look:bugbot');
  // Hundreds of entries name a look the page has not: only what roams is said, and each of those the page has.
  for (const [kind, look] of Object.entries(models)) assert.ok(Object.hasOwn(LOOKS, look), `${kind}: ${look}`);
  assert.equal(of(kindModels(), '/src/v2-engine/source/worker.ts'), null);
  of(kindBounds(), '/src/v2-engine/source/kind-bounds.ts'); const looks = JSON.parse(emitted.get('kind-looks.json')!) as Record<string, { looks: { model?: string } }>;
  assert.deepEqual(Object.fromEntries(Object.entries(looks).flatMap(([k, e]) => e.looks.model ? [[k, e.looks.model]] : [])), Object.fromEntries(Object.entries(models).filter(([k]) => looks[k])));
});

// #10758: the page reads the build's shortened copy of an entry, and a field missing there makes what reads it do nothing, without a
// word. So whatever reads an entry on the page is asked here with the whole entry and with the copy. A new reader goes into this list.
test('what the page reads of an entry is the same in the build\'s copy of it', () => {
  const plugin = kindBounds(), emitted = new Map<string, string>(), read: string[] = [];
  const context = { addWatchFile(f: string) { read.push(f); }, emitFile(a: { name: string; source: string }) { emitted.set(a.name, a.source); return a.name; } };
  (plugin.configResolved as (c: { command: string }) => void)({ command: 'build' });
  (plugin.transform as (this: typeof context, code: string, id: string) => unknown).call(context, '', '/src/v2-engine/source/kind-bounds.ts');
  type Entry = { kind: string; vehicle?: { drive?: unknown }; points?: Record<string, { role?: string; at_mm?: number[] }> };
  const points = (e: Entry, role: string) => Object.entries(e.points ?? {}).filter(([, p]) => p.role === role).map(([k, p]) => [k, p.at_mm]);
  const drawn = (e: Entry) => {
    const d = kindDef(`${e.kind}@00000000000000000001`, new TextEncoder().encode(JSON.stringify(e))); if (!d) return null;
    const { make, size, palette, state, tags } = d.def as unknown as Record<string, unknown>;
    return { make, size, palette, state, tags, fields: d.fields, texts: d.texts, grips: Object.values(d.points ?? {}).filter((p) => p.role === 'grip') /* all the page reads of its points: in a hand, and lent to a kind with no entry (#11542) */ };
  };
  const readers: Record<string, (e: Entry) => unknown> = { drawn, strikes: (e) => strikesOf(e as never), front: (e) => thingFront(e as never, 0), ride: (e) => rideFacts(e as never),
    turning: (e) => { const t = turningParts(e as never); return t && { ...t, parts: [...t.parts] }; },
    drive: (e) => typeof e.vehicle?.drive === 'string', moved: (e) => movedLook(e.kind, new TextEncoder().encode(JSON.stringify(e))).size_mm, grips: (e) => points(e, 'grip'), contacts: (e) => points(e, 'contact'), rally: (e) => sidesOf(new TextEncoder().encode(JSON.stringify(e))), floor: (e) => floorRule(e) ?? null, slowest: (e) => slowestKind([{ kind: '', defines: e.kind, entry: new TextEncoder().encode(JSON.stringify(e)) } as never]), outlets: (e) => points(e, 'outlet'),
    reads: (e) => Object.keys(e.points ?? {}).map((contact) => readsAt({ name: 'souls:look@1', contact }, () => JSON.parse(JSON.stringify(e)), propOf)).filter(Boolean).length > 0 };
  const looks = JSON.parse(emitted.get('kind-looks.json')!) as Record<string, Entry>, lost: Record<string, string[]> = {};
  for (const f of read) { const e = JSON.parse(readFileSync(f, 'utf8')) as Entry, copy = looks[e.kind]; if (!copy) continue;
    for (const [name, ask] of Object.entries(readers)) if (JSON.stringify(ask(e)) !== JSON.stringify(ask(copy))) (lost[name] ??= []).push(e.kind); }
  assert.deepEqual(lost, {});
  // and a field that was left out is not even asked for: what a reader would do with it may only show in a world
  const gaps = [/^moved: looks\.model$/ /* only what roams has one: the test before */], asked = new Set<string>(), parse = JSON.parse;
  for (const f of read) { const e = parse(readFileSync(f, 'utf8')) as Entry & Record<string, unknown>, copy = looks[e.kind]; if (!copy) continue;
    const { left, ...rest } = withLeft(e, copy as unknown as Record<string, unknown>);
    for (const [name, ask] of Object.entries(readers)) { const said = (field: string) => { if (!(name === 'drawn' && ofDrawing(field)) && !gaps.some((g) => g.test(`${name}: ${field}`))) asked.add(`${e.kind}: ${name} asks for ${field}`); };
      const heard = loudCopy(rest, left as string[], said) as unknown as Entry;
      if (name !== 'drawn' && name !== 'moved' && name !== 'rally') { ask(heard); continue; }
      JSON.parse = (t: string, r?: Parameters<typeof parse>[1]) => { const v = parse(t, r); return v?.format === 'souls-entry/1' ? loudCopy(v, left as string[], said) : v; }; // these three read its bytes themselves
      try { ask(rest as unknown as Entry); } finally { JSON.parse = parse; } } }
  assert.deepEqual([...asked].slice(0, 12), [], 'the build\'s copy has left out what these ask for (kindBounds)');
});

// A reader that is not asked above can miss a field unseen, as the boat's, the wheel's and the chime's did.
test('whatever reads the build\'s copy of an entry is among the readers asked above', () => {
  const src = new URL('./src/', import.meta.url), found: Record<string, number> = {};
  for (const f of readdirSync(src, { recursive: true }) as string[]) { if (!/(?<!\.test)\.tsx?$/.test(f)) continue;
    const n = readFileSync(new URL(f, src), 'utf8').match(/\bkindEntry\(/g)?.length; if (n) found[f] = n; }
  assert.deepEqual(found, { 'world/LiveWorld.tsx': 1 /* front */, 'camera/world-facts.ts': 3 /* tune, strikes, floor */, 'v2-engine/bridge.ts': 3 /* contacts, outlets and grips, ride, drive, reads by one line; moved; whether there is one (#11542) */, 'v2-engine/creator-kinds.ts': 5 /* drawn, three times (its own; a stand without its thing, #11483; for a scene's own copy, #12009); whether there is one (#11542); whether there is one (#12109) */, 'v2-engine/rally-turns.ts': 1 /* rally */, 'v2-engine/struck-then.ts': 1 /* strikes */, 'v2-engine/things-then.ts': 1 /* slowest */ },
    'a new one goes into `readers` of the test above, then here');
});

test('a development build says which field its copy has left out, and the shipped one has none of it', async () => {
  const built = (mode: string) => { const plugin = kindBounds(), out = new Map<string, string>(), context = { addWatchFile() {}, emitFile(a: { name: string; source: string }) { out.set(a.name, a.source); return a.name; } };
    (plugin.configResolved as (c: { command: string; mode: string }) => void)({ command: 'build', mode }); (plugin.transform as (this: typeof context, code: string, id: string) => unknown).call(context, '', '/src/v2-engine/source/kind-bounds.ts');
    return JSON.parse(out.get('kind-looks.json')!) as Record<string, Record<string, unknown>>; };
  assert.ok(Object.values(built('production')).every((e) => !('left' in e)));
  const wheel = built('development')['eden:big_wheel'], said: string[] = [], parse = JSON.parse;
  const bytes = marked(new Map([['eden:big_wheel', new TextEncoder().encode(JSON.stringify(wheel))]])).get('eden:big_wheel')!;
  try {
    hearLeftOut((l) => { said.push(l); }); const e = JSON.parse(new TextDecoder().decode(bytes)) as { ride: Record<string, unknown>; howtos?: unknown };
    void e.ride.ground; void e.ride.seats; void e.ride.seats; void e.howtos; await Promise.resolve();
    assert.deepEqual(said.map((l) => l.split(' is read')[0]), ['eden:big_wheel: "ride.seats"', 'eden:big_wheel: "howtos"']);
    kindDef('eden:big_wheel@00000000000000000001', bytes); await Promise.resolve(); assert.equal(said.length, 2, `the drawing does without: ${said.slice(2)}`);
  } finally { JSON.parse = parse; }
});

// three's loader names five decoder files beside itself, and the build copied all of them (1.3 MB) into every release, though each
// loader of the page is told where its decoder is.
test('the build takes no copy of three\'s own model decoders, and every loader says where its decoder is', () => {
  const three = readFileSync(new URL('./node_modules/three/examples/jsm/loaders/DRACOLoader.js', import.meta.url), 'utf8');
  assert.match(three, /libs\/draco\//);
  const out = withoutDracoDefaults(three);
  assert.doesNotMatch(out, /libs\/draco\//);
  assert.equal(out.length < three.length && out.includes('setDecoderPath'), true);
  const files = (d: URL): URL[] => readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(new URL(`${e.name}/`, d)) : /\.tsx?$/.test(e.name) && !/\.test\./.test(e.name) ? [new URL(e.name, d)] : []));
  let made = 0;
  for (const f of files(new URL('./src/', import.meta.url))) for (const line of readFileSync(f, 'utf8').split('\n')) if (/new DRACOLoader\(/.test(line)) { made++; assert.match(line, /new DRACOLoader\(\w*\)\.setDecoderPath\(/, f.pathname.split('/src/')[1]); }
  assert.ok(made >= 2, `${made} loaders`);
});

// #11834: a world sends no entry of a content kind, the page has them in the build's shortened copy alone. A court known from that copy has
// its rally: every row on a whole entry was green while no page ever drew one. Nothing above has fetched the rally's code.
const COURT = 'eden:tennis_court', zero = 1_000_000_000_000;
/** The court as the shipped page has it: nothing here reads the whole entry. */
const copy = (() => {
  const built = new Map<string, string>(), context = { addWatchFile() {}, emitFile(a: { name: string; source: string }) { built.set(a.name, a.source); return a.name; } }, plugin = kindBounds();
  (plugin.configResolved as (c: { command: string }) => void)({ command: 'build' });
  const { code } = (plugin.transform as (this: typeof context, code: string, id: string) => { code: string }).call(context, '', '/src/v2-engine/source/kind-bounds.ts');
  const table = (name: string) => JSON.parse(new RegExp(`export const ${name} = (.*);`).exec(code)![1]) as Record<string, never>;
  KIND_SLOTS[COURT] = table('KIND_SLOTS')[COURT]; KIND_BOUNDS[COURT] = table('KIND_BOUNDS')[COURT];
  return (JSON.parse(built.get('kind-looks.json')!) as Record<string, { state: Record<string, { n: number }>; slots?: unknown; roles?: unknown }>)[COURT];
})();

/** Two who joined a side each, on a court of the seed's: side A serves at 1 s, B returns at 2.5 s. `link`: what the second one joined as. */
function play(link = 'side_b') {
  setKindEntries(new Map([[COURT, new TextEncoder().encode(JSON.stringify(copy))]]));
  const b = new V2Bridge({ rulesVersion: 'test/1' }), { turn, strokes } = copy.state;
  const node = (id: string, kind: string, extra: object) => ({ id, kind, parent: null, slot: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], at: null, ...extra });
  const court = (at: number, said: object) => node('w.1', 'core:tennis_court@1', { at, fields: { 27: `${COURT}@1`, ...said } });
  const player = (slot: number, as: string) => node(`b.${slot}`, 'souls:body@1', { parent: 'w.1', slot, at: zero, soul: `soul-${slot}`, links: [[`town:${as}`, 'w.1']] });
  b.receive({ t: 'snapshot', s: { nodes: [court(zero, {}), player(1, 'side_a'), player(3, link)], removed: [] } } as never);
  for (let n = 0; n < 12; n++) {
    const from = zero + n * 500_000, hit = n === 2 ? ['side_b', 1] : n === 5 ? ['side_a', 2] : null;
    b.receive({ t: 'part', p: { number: n, from, to: from + 500_000, nodes: hit ? [court(from, { [turn.n]: `town:${hit[0]}`, [strokes.n]: hit[1] })] : [], removed: [], samples: [] } } as never);
  }
  const games = new WorldGames();
  return (seconds: number) => {
    const tick = zero / TICK_US + seconds / DT, c = b.view.takes.chunks.find((x) => x.fromTick <= tick && x.toTick > tick)!;
    const { entities } = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT);
    games.update(entities, tick);
    return { balls: games.group.children.length, players: Object.values(entities).map((e) => e.state.exchange as { ready: boolean; count: number } | undefined) };
  };
}

test('the copy says which place is on which side, and has neither the slots nor the roles', () => {
  assert.deepEqual((copy as { rally?: unknown }).rally, ['side_a', 'side_a', 'side_b', 'side_b']);
  assert.ok(!copy.slots && !copy.roles, 'the whole entry would prove nothing');
});

test('two on a court the page knows from its build alone: they stand ready before the serve, and the ball flies', async () => {
  play()(1); // it sees two at a court, and asks for the rally's code itself
  for (let i = 0; i < 200 && !play()(0.5).players.some(Boolean); i++) await new Promise((r) => setTimeout(r, 20));
  const at = play();
  assert.deepEqual(at(0.5).players.map((x) => x?.ready), [true, false], 'before the serve: A has the ball, B waits for it');
  assert.equal(at(0.5).balls, 0);
  assert.ok([1.8, 2, 2.2].some((t) => at(t).balls === 1), 'the serve is in the air');
  assert.deepEqual(at(3).players.map((x) => x?.count), [2, 2]);
});

test('who only stands on the court without a ball is in no rally', () => {
  assert.deepEqual(play('player')(3).players.filter(Boolean), []);
});

test('the page\'s core library is the worlds\' own but for the words no page reads, and every def keeps its hash', async () => {
  const entry = new URL('../../packages/world-compiler/src/library.ts', import.meta.url).pathname;
  const built = async (plugins: object[]) => {
    const out = await build({ configFile: false, logLevel: 'silent', plugins, build: { write: false, minify: true, lib: { entry, formats: ['es'], fileName: 'library' } } }) as unknown as { output: { code: string }[] }[];
    assert.equal(out[0].output.length, 1, 'one file'); return out[0].output[0].code;
  };
  const code = await built([kitWords()]), whole = await built([]);
  const page = (await import(`data:text/javascript;base64,${Buffer.from(code).toString('base64')}`) as { coreLibrary: typeof coreLibrary }).coreLibrary(), own = coreLibrary();
  assert.equal(page.version, own.version);
  assert.equal(page.all().length, own.all().length);
  type Words = { description?: unknown; synonyms?: unknown; params?: Record<string, { doc?: unknown }> };
  const without = ({ description: _d, synonyms: _s, params, ...rest }: Words) => ({ ...rest, params: params && Object.fromEntries(Object.entries(params).map(([k, { doc: _doc, ...p }]) => [k, p])) });
  for (const d of own.all()) {
    const p = page.get(d.ref);
    assert.deepEqual(p && without(p as Words), without(d as Words), d.ref);
    assert.equal(page.get(`sha:${d.hash}`), p, `${d.ref} by its hash`);
  }
  const words = (lib: typeof own) => lib.all().reduce((n, d) => n + d.description.length, 0);
  assert.ok(words(page) < words(own) / 4, `${words(page)} of ${words(own)} letters of description are left`);
  assert.ok(gzipSync(code).length < gzipSync(whole).length * 0.95, 'a twentieth less to fetch');
});

// The build's kit has no words, development's has them: page code that read them would be right here and wrong in the live page.
test('no page code reads a word the build leaves out of the kit', () => {
  const root = new URL('../../', import.meta.url).pathname, config = `${root}apps/web/tsconfig.json`, asks = `${root}apps/web/src/asks-a-word.ts`;
  const { options, fileNames } = ts.parseJsonConfigFileContent(ts.readConfigFile(config, ts.sys.readFile).config, ts.sys, `${root}apps/web`);
  // a file that is not there, which reads each of them: the search must find it, or it finds nothing at all
  const reads = `import { coreLibrary } from '@souls/world-compiler';
const d = coreLibrary().get('core/bench@1')!, { synonyms } = d;
export const words = [d.description, synonyms, d['description'], Object.values(d.params)[0].doc];`;
  const host = ts.createCompilerHost(options), { fileExists, readFile, getSourceFile } = host;
  host.fileExists = (f) => f === asks || fileExists(f); host.readFile = (f) => (f === asks ? reads : readFile(f));
  host.getSourceFile = (f, v, ...more) => (f === asks ? ts.createSourceFile(f, reads, v, true) : getSourceFile(f, v, ...more));
  const program = ts.createProgram([...fileNames, asks], { ...options, noEmit: true }, host), types = program.getTypeChecker();
  const WORDS = new Set(['description', 'synonyms', 'doc']), said = [`${root}packages/world-compiler/src/`, `${root}packages/generators/src/fields.ts`], found: string[] = [];
  for (const file of program.getSourceFiles()) {
    // the kit makes its own families of other defs' words; the vocabulary is the tools' (the page does not import it, below)
    if (!file.fileName.startsWith(root) || /\/node_modules\/|\.test\.|\.d\.ts$|\/world-compiler\/src\/(?:core-kit|vocab)\//.test(file.fileName)) continue;
    const look = (node: ts.Node) => {
      let name = '', of: ts.Node | null = null;
      if (ts.isPropertyAccessExpression(node)) { name = node.name.text; of = node.expression; }
      else if (ts.isElementAccessExpression(node) && ts.isStringLiteralLike(node.argumentExpression)) { name = node.argumentExpression.text; of = node.expression; }
      else if (ts.isBindingElement(node) && ts.isObjectBindingPattern(node.parent)) { name = (node.propertyName ?? node.name).getText(file); of = node.parent; }
      if (of && WORDS.has(name) && types.getPropertyOfType(types.getNonNullableType(types.getTypeAtLocation(of)), name)?.declarations?.some((d) => said.some((s) => d.getSourceFile().fileName.startsWith(s))))
        found.push(`${file.fileName.slice(root.length)}:${file.getLineAndCharacterOfPosition(node.getStart(file)).line + 1} ${name}`);
      ts.forEachChild(node, look);
    };
    look(file);
  }
  const mine = 'apps/web/src/asks-a-word.ts';
  assert.deepEqual(found.filter((f) => f.startsWith(mine)).sort(), [`${mine}:2 synonyms`, `${mine}:3 description`, `${mine}:3 description`, `${mine}:3 doc`]);
  assert.deepEqual(found.filter((f) => !f.startsWith(mine)), [], 'the live page has no such word: leave it in (vite.config.ts kitWords), or read it elsewhere');
  const names = program.getSourceFiles().filter((f) => f.fileName.startsWith(`${root}apps/web/`) && !/\.test\./.test(f.fileName) && /\bimport\b[^;]*\b(?:vocab|signupNoun)\b[^;]*from\s*["']@souls\/world-compiler["']/.test(f.text));
  assert.deepEqual(names.map((f) => f.fileName), [], 'these read a def\'s words');
});
