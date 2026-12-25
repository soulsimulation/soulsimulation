// The extension of a running world (extension.mjs, extend.mjs), on small made-up worlds and a stand-in for the creator's client.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync, writeFileSync } from 'node:fs';
import { arrived, bound, editsOf, F, OUTSIDE, changesOf, compile, groundOf, guard, inTheWay, kindsFor, landEdits, landOf, originFor, outside, plain, THINGS_MOST, textOf, tilesOf, underWay } from './extension.mjs';
import { back, planOf, send, unchanged, undo } from './extend.mjs';

const N = 4, SIDE = 64_000, UP = [1073741824, 0, 0, 0];
const hex = (s) => ({ hex: Buffer.from(s).toString('hex') });
const bytes = (a) => ({ hex: Buffer.from(a.buffer).toString('hex') });
/** A world `[x0, z0, x1, z1]` tiles large, `height(x, z)` mm at x, z in samples, with `tops` on its ground. */
function world(prefix, box, tops, height = () => 0, words = {}) {
  let k = 1; const id = () => `${prefix}-${k++}`, root = id(), ground = id(), tiles = [], nodes = [];
  for (let tz = box[1]; tz < box[3]; tz++) for (let tx = box[0]; tx < box[2]; tx++) {
    const h = new Int32Array((N + 1) ** 2);
    for (let j = 0; j <= N; j++) for (let i = 0; i <= N; i++) h[j * (N + 1) + i] = height(tx * N + i, tz * N + j);
    tiles.push([tx, tz, bytes(h), bytes(new Uint8Array(N * N))]);
  }
  nodes.push({ id: root, kind: 'eden:world@1', parent: null, fields: {} });
  nodes.push({ id: ground, kind: 'eden:ground@1', parent: root, fields: { [F.TILE_SIZE]: SIDE, [F.TILES]: tiles } });
  const add = (t, parent) => {
    const me = id(), at = t.at ?? [0, 0, 0];
    nodes.push({ id: me, kind: `eden:${t.kind}@1`, parent, pose: { frame: parent, at: at.map((v) => v * 1e6), orientation: UP, support: { which: 1, node: parent, height: 0 } }, fields: { [F.ORIGIN]: hex(t.origin), ...t.fields } });
    for (const c of t.in ?? []) add(c, me);
  };
  for (const t of tops) add(t, ground);
  return { format: 'souls-world/1', world: 'dusty', nodes, words };
}
const chair = { kind: 'chair', origin: 'e_aaaa0001', at: [3, 0, 3], fields: { [F.DEF]: hex('core-chair@1') } };
const far = (params) => ({ kind: 'far_land', origin: 'e_aaaa0002', fields: { [F.DEF]: hex('core-far-land@1'), [F.PARAMS]: hex(params) } });
const road = { kind: 'road', origin: 'e_aaaa0001', fields: { [F.DEF]: hex('core-road@1'), [F.LINE]: [[-200_000, 10_000], [-60_000, 10_000]], [F.LINE_WIDTH]: 6000 }, in: [{ kind: 'floor', origin: 'e_aaaa0001/floor-0' }] };
const hut = { kind: 'hut', origin: 'e_bbbb0002', at: [-100, 0, 40], fields: { [F.DEF]: hex('core-hut@1'), [F.SOLIDS]: [[0, 0, 2000, 2000, 0]], [F.SLOTS]: [[3, 0, 0, 0, 0, 1]] }, in: [{ kind: 'floor', origin: 'e_bbbb0002/floor-0', in: [{ kind: 'bed', origin: 'e_bbbb0002/bed' }] }] };
const small = () => world('a', [-1, -1, 1, 1], [chair, far('{"a":1}')]), large = () => world('b', [-4, -1, 1, 1], [chair, far('{"a":2}'), road, hut]);
const ext = (more = {}) => compile({ name: 'big-town', from: small(), to: large(), about: [], ...more });
const library = new Map([['eden:bed', {}], ['eden:hut', { geometry: { bounds_mm: [4000, 3000, 4000] } }]]);
const PINNED = { 'eden:world@1': { admits: [] }, 'eden:floor@1': { admits: ['thing'] }, 'eden:bed@1': { admits: ['thing'] }, 'eden:hut@1': { admits: ['thing'] }, 'eden:chair@1': { admits: ['thing'] } };

/** The creator's client over a world held here: its edits, as the world takes them. */
function client(w, { refuse = () => null } = {}) {
  let k = 100; const kinds = { ...PINNED }, log = [], by = (id) => w.nodes.find((n) => n.id === id);
  const call = async (req) => {
    if (req.op === 'export') { writeFileSync(req.file, JSON.stringify(w)); return { ok: true }; }
    if (req.op === 'describe') return { ok: true, kinds };
    const no = refuse(req, log.length); if (no) return { ok: false, ...no };
    log.push(req); const names = {}, ref = (r) => names[r] ?? r;
    for (const o of req.ops) {
      if (o.op === 'define') { const e = JSON.parse(o.entry); kinds[`${e.kind}@1`] = { admits: Object.values(e.children).map((c) => c.kind) }; w.nodes.push({ id: `a-${k++}`, kind: 'souls:kind@1', parent: w.nodes[0].id, fields: { 1: `${e.kind}@1` } }); }
      else if (o.op === 'rows') (by(o.node).fields[o.field] ??= []).push(...o.rows);
      else if (o.op === 'set') by(ref(o.node)).fields[o.field] = o.value;
      else if (o.op === 'place' && o.fields[F.SCALE] !== undefined) return { ok: false, code: 'intent.words-not-bytes' };
      else if (o.op === 'place') {
        const id = names[o.name] = `a-${k++}`, parent = by(ref(o.in)), child = o.kind.includes('floor') ? 'eden:floor' : 'thing';
        if (parent.parent && plain(parent.kind) !== 'eden:ground' && !kinds[`${plain(parent.kind)}@1`]?.admits.includes(child)) return { ok: false, code: 'edit.child-not-admitted', detail: `${parent.kind} > ${o.kind}` };
        w.nodes.push({ id, kind: `${o.kind}@1`, parent: ref(o.in), pose: { frame: ref(o.in), at: o.atUm, orientation: UP, support: { which: 1, node: ref(o.in), height: 0 } }, fields: o.fields });
      } else if (o.op === 'remove') { const gone = new Set([o.node]); for (const n of w.nodes) if (gone.has(n.parent)) gone.add(n.id); w.nodes = w.nodes.filter((n) => !gone.has(n.id)); }
    }
    return { ok: true, names };
  };
  return { call, log, world: w };
}
/** Places a file's nodes, a parent before its children, two an edit. */
const importOf = (file, target) => {
  const ids = new Map([['root', target.nodes[0].id], ['ground', target.nodes[1].id]]), todo = file.nodes.slice(2); let waiting = [];
  return {
    next: () => { waiting = todo.filter((n) => ids.has(n.parent)).slice(0, 2); for (const n of waiting) todo.splice(todo.indexOf(n), 1); return waiting.length ? waiting.map((n, i) => ({ op: 'place', name: i + 1, kind: n.kind, in: ids.get(n.parent), atUm: n.pose.at, fields: n.fields, support: { which: 1, node: ids.get(n.parent) } })) : null; },
    took: (names) => waiting.forEach((n, i) => ids.set(n.id, names[i + 1])), left: () => todo.length,
  };
};

test('only what the larger world has more goes in, and never under an old thing\'s name', () => {
  const e = ext();
  assert.deepEqual(e.nodes.map((n) => n.kind), ['eden:road', 'eden:floor', 'eden:hut', 'eden:floor', 'eden:bed']);
  assert.equal(textOf(e.nodes[0].fields[F.ORIGIN]), originFor('big-town', 'e_aaaa0001'));
  assert.notEqual(textOf(e.nodes[0].fields[F.ORIGIN]), 'e_aaaa0001', 'the template gave the road the old chair\'s name');
  assert.match(textOf(e.nodes[1].fields[F.ORIGIN]), /^e_[0-9a-f]{8}\/floor-0$/);
  assert.deepEqual(e.changed.map((c) => [c.kind, c.field]), [['eden:far_land', F.PARAMS]]);
});
test('a larger world that has another thing where the old one has its own is refused', () => {
  const other = world('b', [-4, -1, 1, 1], [{ ...chair, at: [9, 0, 9] }, far('{"a":1}')]);
  assert.throws(() => compile({ name: 'big-town', from: small(), to: other }), { code: 'extend.old-differs' });
  const lower = world('b', [-4, -1, 1, 1], [chair, far('{"a":1}')], (x) => (x < 0 ? -500 : 0));
  assert.throws(() => compile({ name: 'big-town', from: small(), to: lower }), { code: 'extend.old-differs' });
});
test('an area that grew keeps the old one and gets the part outside it', () => {
  assert.deepEqual(outside([0, 0, 10, 10], [4, 4, 6, 6]).map(([a, b, c, d]) => (c - a) * (d - b)).reduce((s, v) => s + v, 0), 96);
  assert.deepEqual(outside([0, 0, 10, 10], [0, 0, 10, 10]), []);
  assert.deepEqual(outside([0, 0, 2, 2], [5, 5, 6, 6]), [[0, 0, 2, 2]]);
});
test('the land joins a shaped edge without a step, and no old tile is sent', () => {
  const shaped = world('a', [-1, -1, 1, 1], [], (x) => (x === -N ? 3000 : 0)), e = ext(), land = landOf(e, shaped), at = new Map(land.rows.map((r) => [`${r[0]},${r[1]}`, r]));
  const old = tilesOf(groundOf(shaped)); for (const k of at.keys()) assert.ok(!old.at.has(k), k);
  const h = (r) => new Int32Array(new Uint8Array(Buffer.from(r[2].hex, 'hex')).buffer), edge = h(at.get('-2,0'));
  for (let j = 0; j <= N; j++) { assert.equal(edge[j * (N + 1) + N], 3000); assert.equal(h(at.get('-4,0'))[j * (N + 1)], 0); }
  assert.equal(at.size, (land.box[2] - land.box[0]) * (land.box[3] - land.box[1]) - old.at.size, 'one whole square');
  assert.ok(land.lift(-64e6 - 1e6, 0) > 0, 'a thing beside the raised edge is lifted with it');
  assert.equal(land.lift(-250e6, 0), 0);
});
test('each land edit touches ground that is there, and carries new things\' whole reach', () => {
  const wide = large(); wide.nodes.find((n) => n.kind.startsWith('eden:road')).fields[F.LINE] = [[-300_000, 10_000], [-60_000, 70_000]];
  const e = compile({ name: 'big-town', from: small(), to: wide }), land = landOf(e, small()), have = new Set(tilesOf(groundOf(small())).at.keys());
  assert.deepEqual(land.box, [-5, -1, 1, 2]);
  for (const [x, z] of land.rows) { assert.ok([[1, 0], [-1, 0], [0, 1], [0, -1]].some(([a, b]) => have.has(`${x + a},${z + b}`)), `${x},${z}`); have.add(`${x},${z}`); }
  assert.equal(landEdits('g', land.rows).flatMap((o) => o[0].rows).length, land.rows.length);
  const outer = land.rows.find((r) => r[0] === -5); assert.ok(Buffer.from(outer[3].hex, 'hex').every((c) => c === OUTSIDE));
});
test('a kind that the world has not, or that holds no floor there, comes as the extension\'s own', () => {
  const pinned = new Map(Object.entries(PINNED).map(([k, v]) => [plain(k), v.admits])), { names, defines } = kindsFor(ext(), pinned, library);
  assert.deepEqual([...names], [['eden:road', 'bigtown:road'], ['eden:hut', 'bigtown:hut']]);
  assert.deepEqual(defines[1].geometry, { bounds_mm: [4000, 3000, 4000] });
  assert.deepEqual(Object.keys(defines[1].slots), ['s001', 's002', 's003']);
  assert.deepEqual(Object.values(defines[1].children).map((c) => c.kind), ['thing', 'eden:floor']);
  pinned.delete('eden:bed'); assert.throws(() => kindsFor(ext(), pinned, library), { code: 'extend.kind-missing' });
});
test('where the world pins two revisions of a kind, the new things take the one they are recorded with', () => {
  const x = ext(); x.kinds['eden:pane'] = { slots: 0, children: [] }; x.revisions = { 'eden:pane': 'eden:pane@1220abcdef' };
  const pinned = new Map([...Object.entries(PINNED).map(([k, v]) => [plain(k), v.admits]), ['eden:pane@122099', ['thing']], ['eden:pane@1220ab', ['thing']]]);
  assert.equal(kindsFor(x, pinned, library).names.get('eden:pane'), 'eden:pane@1220ab');
  x.revisions = {}; assert.throws(() => kindsFor(x, pinned, library), { code: 'extend.kind-missing' });
});
test('what a template has standing in each other is left out by its kind and what holds it, and counted', () => {
  const all = ext(), x = ext({ without: ['eden:floor/eden:bed'] }); assert.deepEqual(x.left_out, { 'eden:floor/eden:bed': all.nodes.filter((n) => n.kind === 'eden:bed').length });
  assert.ok(x.left_out['eden:floor/eden:bed'] > 0); assert.equal(x.nodes.some((n) => n.kind === 'eden:bed'), false); assert.equal(x.nodes.length, all.nodes.length - x.left_out['eden:floor/eden:bed']);
});
test('what a template draws by definitions of its own comes along, and the colours of the ground are an old thing that changes', async () => {
  const look = (ref, born) => [hex(ref), hex(JSON.stringify({ ref, born }))], on = (w, palette, ...looks) => { Object.assign(groundOf(w).fields, { [F.PALETTE]: palette, [F.LOOKS]: looks }); return w; };
  const from = () => on(small(), 'souls:playa', look('seat@1', 10)), to = () => on(large(), 'souls:clay', look('seat@1', 11), look('yard-hut@1', 11)), e = ext({ from: from(), to: to(), colours: true }), quiet = ext({ from: from(), to: to() });
  assert.deepEqual([quiet.changed.map((x) => x.kind), quiet.left_out], [['eden:far_land'], { 'eden:ground/palette': 1 }], 'not told to: the old ground keeps its look, and that is said');
  assert.deepEqual([e.looks, e.changed.map((c) => [c.kind, c.field, c.to]).at(-1)], [[look('yard-hut@1', 11)], ['eden:ground', F.PALETTE, 'souls:clay']]);
  const c = client(from()), before = structuredClone(c.world), said = await send(e, { yes: 'dusty', call: c.call, importOf, library }), g = groundOf(c.world);
  assert.deepEqual([said.ok, said.the_same, said.changed_that_should_not, g.fields[F.PALETTE], g.fields[F.LOOKS]], [true, 4, [], 'souls:clay', [look('seat@1', 10), look('yard-hut@1', 11)]], JSON.stringify(said));
  assert.deepEqual(planOf(e, c.world, new Map(Object.entries(PINNED).map(([k, v]) => [k, v.admits])), library).looks, [], 'and not a second time');
  assert.deepEqual(unchanged(before, c.world, []).differ.map((d) => d.what).sort(), [`field ${F.PALETTE}`, `field ${F.PARAMS}`].sort(), 'without the list both changes are seen');
  assert.deepEqual(c.log[0].ops.map((o) => o.op), ['rows', 'set'], 'both in the first edit');
  const older = client(from(), { refuse: (r) => (r.ops.some((o) => o.value === 'souls:clay') ? { code: 'edit.ground-palette-unknown', detail: 'no such palette' } : null) }), no = await send(e, { yes: 'dusty', call: older.call, importOf, library });
  assert.deepEqual([no.code, no.edits, older.log.length], ['edit.ground-palette-unknown', 0, 0], 'a version without that palette: nothing stands');
  g.fields[F.LOOKS][0] = look('seat@1', 12); assert.equal(unchanged(before, c.world, changesOf(e, before).changes).differ[0].what, 'its old definitions');
  assert.throws(() => guard([{ op: 'rows', node: 'g', field: F.LOOKS, rows: [look('seat@1', 11)] }], { ground: 'g', tiles: new Set(), looks: new Set(['seat@1']), changes: [], made: new Set() }), { code: 'extend.touches' });
  const painted = from(); groundOf(painted).fields[F.PALETTE] = 'souls:sand'; assert.deepEqual(changesOf(e, painted).kept.map((k) => k.kind), ['eden:ground'], 'colours somebody chose stay');
  const wide = to(); groundOf(wide).fields[31] = 1; assert.throws(() => ext({ from: from(), to: wide }), { code: 'extend.old-differs' });
});
test('an edit that would touch an old thing is not sent', () => {
  const lists = { ground: 'a-2', tiles: new Set(['0,0']), changes: [{ id: 'a-4', field: F.PARAMS, from: hex('1'), to: hex('2') }], made: new Set(['a-9']) };
  for (const o of [{ op: 'rows', node: 'a-2', field: F.TILES, rows: [[0, 0]] }, { op: 'set', node: 'a-3', field: 4, value: 1 }, { op: 'set', node: 'a-4', field: F.PARAMS, value: hex('3') }, { op: 'place', name: 1, in: 'a-3' }, { op: 'remove', node: 'a-9' }, { op: 'link', name: 1, ends: ['a-9', 'a-3'], owner: 0 }])
    assert.throws(() => guard([o], lists), { code: 'extend.touches' }, JSON.stringify(o));
  assert.equal(guard([{ op: 'rows', node: 'a-2', field: F.TILES, rows: [[5, 0]] }, { op: 'set', node: 'a-4', field: F.PARAMS, value: hex('2') }, { op: 'place', name: 1, in: 'a-2' }, { op: 'place', name: 2, in: 1 }], lists).length, 4);
});
test('it names the world and sends or takes back nothing until that name is given, and nothing at all into another world', async () => {
  const c = client(small()), before = JSON.stringify(c.world), e = ext(), opts = { call: c.call, importOf, library, waitMs: 0 };
  const asks = await send(e, opts); assert.deepEqual([asks.ok, asks.code, asks.world, asks.brings, asks.on_the_ground, asks.changes, asks.in_the_way], [false, 'extend.say-the-world', 'dusty', 5, 2, ['eden:far_land'], 0]);
  assert.equal((await send(e, { ...opts, yes: 'dusk' })).code, 'extend.other-world');
  assert.deepEqual([c.log.length, JSON.stringify(c.world)], [0, before], 'nothing was sent');
  const said = await send(e, { ...opts, yes: 'dusty' }); assert.deepEqual([said.ok, said.world, said.edits], [true, 'dusty', asks.edits], 'as many edits as it said');
  let undos = 0; const watched = { ...opts, call: async (r) => (r.op === 'undo' && undos++, c.call(r)) }, sent = c.log.length;
  for (const yes of [undefined, 'dusk']) {
    const code = yes ? 'extend.other-world' : 'extend.say-the-world';
    assert.equal((await undo(e, { ...watched, yes })).code, code); assert.equal((await back(e, { ...watched, yes, send: true })).code, code);
  }
  assert.deepEqual([undos, c.log.length], [0, sent]);
  // a world of another template: too small a ground, or none of the old things that change
  const bare = small(); bare.nodes = bare.nodes.filter((n) => plain(n.kind) !== 'eden:far_land'); const low = world('a', [-1, -1, 1, 0], [chair, far('{"a":1}')]);
  for (const w of [bare, low]) { const o = client(w); for (const f of [send, undo, back]) await assert.rejects(f(e, { ...opts, call: o.call, yes: 'dusty', send: true }), { code: 'extend.other-template' }); assert.equal(o.log.length, 0); }
  const own = small(); own.nodes.find((n) => plain(n.kind) === 'eden:far_land').fields[F.PARAMS] = hex('{"a":9}'); assert.equal((await send(e, { ...opts, call: client(own).call, yes: 'dusty' })).ok, true, 'a backdrop somebody made anew is no other template');
});
test('sent: what was there is the same in every field, the new things stand as planned, and a second time is refused', async () => {
  const c = client(small()), before = structuredClone(c.world), said = await send(ext(), { yes: 'dusty', call: c.call, importOf, library });
  assert.equal(said.ok, true, JSON.stringify(said));
  assert.deepEqual([said.was_there, said.the_same, said.changed_that_should_not], [4, 4, []]);
  assert.deepEqual(said.new, { brought: 5, as_planned: 5, to_bring: 5, differ: [] });
  assert.deepEqual(changesOf(ext(), c.world).changes, [], 'the backdrop is the new one');
  assert.ok(c.log.every((r) => r.build === 'big-town' && r.step), 'one build, so one undo takes all back');
  assert.equal(new Set(c.log.map((r) => r.step)).size, c.log.length);
  const floors = c.log.map((r) => r.ops.filter((o) => o.kind === 'eden:floor').length); assert.deepEqual(floors.filter(Boolean), [1, 1], 'one house\'s floors an edit');
  assert.ok(c.log.every((r) => r.ops.every((o) => ![o.in, o.support?.node].some((x) => String(x).startsWith('@')))), 'no name of the plan reaches the world');
  assert.equal((await send(ext(), { yes: 'dusty', call: c.call, importOf, library })).code, 'extend.there');
  c.world.nodes.find((n) => n.parent === null).fields[75] = 2; assert.deepEqual(unchanged(before, c.world, changesOf(ext(), before).changes).differ, [], 'the weather goes on');
  c.world.nodes[2].fields[4] = hex('x'); assert.deepEqual(unchanged(before, c.world, changesOf(ext(), before).changes).differ.map((d) => d.what), ['field 4']);
});
test('a thing with a size of its own gets it in the edit that places it, and that edit is sent again when the copy was behind or a Soul walked there', async () => {
  const big = { ...chair, origin: 'e_cccc0002', at: [-100, 0, -30], fields: { ...chair.fields, [F.SCALE]: 2_600_000 } }, e = ext({ to: world('b', [-4, -1, 1, 1], [chair, far('{"a":2}'), road, hut, big]) });
  const late = ['edit.stale', 'edit.body-support-changed'], c = client(small(), { refuse: (r) => (late.length && r.ops.some((o) => o.op === 'set' && o.field === F.SCALE) ? { code: late.shift(), detail: 'not now' } : null) });
  const said = await send(e, { yes: 'dusty', call: c.call, importOf, library, waitMs: 0 }); assert.equal(said.ok, true, JSON.stringify(said));
  assert.deepEqual([said.new.as_planned, late], [6, []]); assert.equal(c.world.nodes.find((n) => n.fields[F.SCALE])?.fields[F.SCALE], 2_600_000);
});
test('a door goes in the edit of the room or the fence it is written on, and one house\'s floors an edit', () => {
  const place = (name, kind, into, o = {}) => ({ op: 'place', name, kind, in: into, ...o }), hut = (n) => [place(n, 'eden:hut', 'g')], took = [];
  const steps = [() => [...hut(1), ...hut(2), place(3, 'eden:fence', 'g'), place(4, 'eden:fence', 'g')], ([a, b]) => [place(1, 'eden:floor', a), place(2, 'eden:floor', b)], (_, [a, b]) => [place(1, 'eden:room', a), place(2, 'eden:room', b)],
    ([,, f], _, [a]) => [{ op: 'link', name: 1, type: 'eden:doorway', ends: [a, 'g'], owner: 0 }, { op: 'link', name: 2, type: 'eden:doorway', ends: [f, 'g'], owner: 0 }]];
  const things = { next: () => steps[took.length]?.(...took) ?? null, took: (n) => took.push(Object.values(n)), left: () => 0, counts: { dropped: 0 } };
  const edits = editsOf(things), kinds = edits.map((e) => e.map((o) => (o.kind ?? o.op).replace('eden:', '')));
  assert.deepEqual(kinds, [['hut', 'hut'], ['floor'], ['floor'], ['room', 'link', 'room'], ['fence', 'link', 'fence']]);
  const { ops } = bound(edits[3], new Map([['@1:1', 'a-7'], ['@1:2', 'a-8']])); assert.deepEqual(ops.map((o) => [o.name, o.in ?? o.ends]), [[1, 'a-7'], [2, [1, 'g']], [3, 'a-8']]);
});
test('a train and a bus come whole in the last edit, whatever stands between them in the template', () => {
  const place = (name, kind) => ({ op: 'place', name, kind, in: 'g', fields: { [F.ORIGIN]: hex(`t-${name}`) } }), kinds = ['engine', ...Array(THINGS_MOST).fill('pole'), 'wagon', 'pole', 'bus']; let asked = 0;
  const things = { next: () => (asked++ ? null : kinds.map((k, i) => place(i + 1, `eden:${k}`))), took: () => {}, left: () => 0, counts: { dropped: 0 } };
  const edits = editsOf(things, kinds.flatMap((k, i) => (k === 'pole' ? [] : [`t-${i + 1}`]))).map((e) => e.map((o) => o.kind.slice(5)));
  assert.deepEqual(edits, [Array(THINGS_MOST).fill('pole'), ['pole'], ['engine', 'wagon', 'bus']]);
});
test('somebody\'s thing where a road or a house would go is listed, and nothing is sent; --anyway sends', async () => {
  const lived = world('a', [-1, -1, 1, 1], [chair, far('{"a":1}'), { ...chair, origin: 'e_cccc0001', at: [-61, 0, 10] }]), c = client(lived);
  assert.deepEqual(inTheWay(ext(), lived, library), [], 'a chair here has neither solids nor bounds');
  lived.nodes.at(-1).fields[F.SOLIDS] = [[0, 0, 300, 300, 0]];
  const no = await send(ext(), { yes: 'dusty', call: c.call, importOf, library });
  assert.deepEqual([no.code, no.in_the_way.map((w) => w.kind), c.log.length], ['extend.in-the-way', ['eden:chair'], 0]);
  assert.equal((await send(ext(), { yes: 'dusty', call: c.call, importOf, library, anyway: true })).ok, true);
});
test('a road or a pier of the extension\'s own kind has no box of its kind\'s bounds at the world\'s middle, and one that got it is told', async () => {
  const c = client(small()); await send(ext(), { yes: 'dusty', call: c.call, importOf, library });
  const [r, h] = ['road', 'hut'].map((k) => c.world.nodes.find((n) => n.kind === `bigtown:${k}@1`)); assert.deepEqual(r.fields[F.SOLIDS], []); assert.deepEqual(h.fields[F.SOLIDS], hut.fields[F.SOLIDS], 'what is solid stays so');
  assert.deepEqual([r, h].map((n) => n.fields[F.BORROWS]), ['eden:road', 'eden:hut'], 'a bus finds its road by the entry it borrows');
  r.fields[F.SOLIDS] = [[0, 0, 10000, 2000, 0, 0, 2000]]; const names = new Map([['eden:road', 'bigtown:road'], ['eden:hut', 'bigtown:hut']]);
  assert.match(arrived(ext(), c.world, { lift: () => 0, names }).differ.map((d) => d.what).join(), /field 12/);
});
test('what goes on a course in the larger world is told: whether it goes here, and why not', () => {
  const w = large(), bus = w.nodes.find((n) => n.kind === 'eden:hut@1'); bus.fields[F.COURSE] = { map: [[1, []]] }; const x = compile({ name: 'big-town', from: small(), to: w, about: [] });
  assert.equal(x.goes.length, 1); assert.equal(x.nodes.some((n) => n.fields[F.COURSE]), false);
  const now = small(), node = { id: 'a-9', kind: 'bigtown:hut@1', fields: { [F.ORIGIN]: hex(x.goes[0]), [F.CALLS]: { map: [[5, hex('line-no-way')], [6, hex('no way it goes along')]] } } }; now.nodes.push(node);
  assert.deepEqual(underWay(x, now), { to_go: 1, go: 0, stand: [{ id: 'a-9', kind: 'bigtown:hut', why: 'no way it goes along' }] });
  node.fields[F.COURSE] = {}; assert.deepEqual(underWay(x, now), { to_go: 1, go: 1, stand: [] });
});
test('an edit whose answer is late is looked for in the world: made, it is not sent again; not made, it is', async () => {
  for (const landed of [true, false]) {
    const c = client(small()); let late = 0;
    const call = async (r) => { if (r.step !== 'things-2' || late++) return c.call(r); if (landed) await c.call(r); return { ok: false, code: 'act.timed-out' }; };
    const said = await send(ext(), { yes: 'dusty', call, importOf, library, lateMs: 0 }); assert.equal(said.ok, true, JSON.stringify(said)); assert.deepEqual(said.new, { brought: 5, as_planned: 5, to_bring: 5, differ: [] });
    assert.deepEqual([late, c.log.filter((r) => r.step === 'things-2').length, said.edits], [landed ? 1 : 2, 1, c.log.length]);
  }
});
test('a refusal in the middle stops it and says how to take back what was sent', async () => {
  const c = client(small(), { refuse: (r) => (r.step === 'things-2' ? { code: 'edit.x', detail: 'no' } : null) }), said = await send(ext(), { yes: 'dusty', call: c.call, importOf, library });
  assert.deepEqual([said.ok, said.code, said.take_back], [false, 'edit.x', 'undo']); assert.match(said.detail, /given up after 1 try, the \d+ edits before it stand/);
  assert.equal(said.edits, c.log.length);
});
test('back takes away what the extension brought and nothing else; somebody\'s things in it are listed first', async () => {
  const c = client(small()), before = structuredClone(c.world); await send(ext(), { yes: 'dusty', call: c.call, importOf, library });
  const listed = await back(ext(), { yes: 'dusty', call: c.call }); assert.deepEqual([listed.sent, listed.takes_away, listed.put_there_by_others], [false, 2, []]);
  const hutNow = c.world.nodes.find((n) => n.kind === 'bigtown:hut@1'); c.world.nodes.push({ id: 'a-900', kind: 'eden:chair@1', parent: hutNow.id, fields: {} });
  assert.equal((await back(ext(), { yes: 'dusty', call: c.call, send: true })).code, 'extend.others-things');
  let stale = 1; const call = async (r) => (r.op === 'edit' && stale-- > 0 ? { ok: false, code: 'edit.stale', detail: 'the train changed its course' } : c.call(r)); // as its rails went
  const done = await back(ext(), { yes: 'dusty', call, send: true, anyway: true, waitMs: 0 }); assert.deepEqual([done.ok, done.edits], [true, 1]); assert.deepEqual(done.differ, []);
  assert.deepEqual(unchanged(before, c.world, changesOf(ext(), before).changes).differ, []);
  assert.equal(c.world.nodes.length, before.nodes.length + 2, 'the records of its own two kinds stay');
  assert.equal((await back(ext(), { yes: 'dusty', call: c.call })).code, 'extend.not-there');
  assert.equal(planOf(ext(), c.world, new Map(Object.entries(PINNED).map(([k, v]) => [plain(k), v.admits])), library).land.rows.length, 0, 'the land stays');
});
test('undo asks again while a Soul is in the way or the client still works on it, and says what stops it', async () => {
  const before = small(), full = client(small()); await send(ext(), { yes: 'dusty', call: full.call, importOf, library });
  const answers = [{ ok: false, code: 'daemon-not-answering' }, { ok: false, code: 'edit.body-stale', steps: 3 }, { ok: false, code: 'act.timed-out' }, { ok: true, steps: 2 }]; let now = full.world, asked = 0;
  const call = async (r) => { if (r.op !== 'undo') return client(now).call(r); assert.equal(r.build, 'big-town'); const a = answers[asked++]; if (a.ok) now = before; return a; };
  const said = await undo(ext(), { yes: 'dusty', call, waitMs: 0 }); assert.deepEqual([said.ok, said.edits, asked], [true, 5, 4]);
  const stuck = await undo(ext(), { yes: 'dusty', call: async (r) => (r.op === 'undo' ? { ok: false, code: 'edit.would-bury', detail: 'a Soul stands there', changed: { names: ['Birch'] } } : client(full.world).call(r)), waitMs: 0 });
  assert.deepEqual([stuck.ok, stuck.code, stuck.souls], [false, 'edit.would-bury', ['Birch']]); assert.match(stuck.detail, /0 edits are taken back and 5 things of big-town still stand/);
  let unsure = 0; const lost = await undo(ext(), { yes: 'dusty', call: async (r) => (r.op === 'undo' ? (unsure++, { ok: false, code: 'edit.unanswered' }) : client(full.world).call(r)), waitMs: 0 }); assert.deepEqual([lost.code, unsure], ['edit.unanswered', 1], 'one more might reach past the extension');
});
test('undo goes on past the edits that the client remembers, and gives back what somebody else edited in between', async () => {
  // a world that keeps every edit, behind a client that remembers the builds of its newest two
  const look = [hex('yard-hut@1'), hex('{}')], from = small(), to = large(); groundOf(from).fields[F.LOOKS] = []; groundOf(to).fields[F.LOOKS] = [look]; const e = ext({ from, to });
  const kept = async (between) => {
    const c = client(structuredClone(from)), done = [], undone = [], known = []; let sent = 0;
    const put = (w) => { c.world.nodes = structuredClone(w); }, plainUndo = () => { const last = done.pop(); if (!last) return { ok: false, code: 'undo.nothing' }; known.pop(); undone.push([last, structuredClone(c.world.nodes)]); put(last.was); return { ok: true }; };
    const call = async (r) => {
      if (r.op === 'redo') { const [last, now] = undone.pop(); done.push(last); put(now); return { ok: true }; }
      if (r.op === 'undo' && r.build) { if (known.at(-1) !== r.build) return { ok: false, code: 'undo.not-the-build' }; let steps = 0; while (known.at(-1) === r.build) { plainUndo(); steps++; } return { ok: true, steps }; }
      if (r.op === 'undo') return plainUndo();
      if (r.op !== 'edit') return c.call(r);
      if (r.build && ++sent === between) await call({ op: 'edit', ops: [{ op: 'set', node: 'a-3', field: F.NAME, value: hex('my chair') }] });
      const was = structuredClone(c.world.nodes), a = await c.call(r); if (a.ok) { done.push({ was, build: r.build }); known.push(r.build); known.splice(0, known.length - 2); } return a;
    };
    const said = await send(e, { yes: 'dusty', call, importOf, library, waitMs: 0 }); assert.equal(said.ok, true, JSON.stringify(said)); return { call, world: c.world, sent: said.edits, done };
  };
  const all = await kept(), back_ = await undo(e, { yes: 'dusty', call: all.call, waitMs: 0 });
  assert.ok(all.sent > 6, `${all.sent}`); assert.deepEqual([back_.ok, back_.edits, all.done.length, unchanged(from, all.world).differ, all.world.nodes.length], [true, all.sent, 0, [], from.nodes.length], JSON.stringify(back_));
  // somebody's own edit before each of the extension's in turn: whatever is under it, it is found, put back, and stands
  for (let k = 2; k <= all.sent; k++) {
    const mixed = await kept(k), no = await undo(e, { yes: 'dusty', call: mixed.call, waitMs: 0 }); assert.deepEqual([no.ok, no.code], [false, 'undo.not-the-build'], `${k}: ${JSON.stringify(no)}`);
    assert.equal(textOf(mixed.world.nodes.find((n) => n.id === 'a-3').fields[F.NAME]), 'my chair', `${k}: what somebody edited in between stands`);
    assert.deepEqual([mixed.done.length, mixed.done.at(-1).build], [k, undefined], `${k}: and nothing under it is undone`);
    assert.equal((await undo(e, { yes: 'dusty', call: mixed.call, waitMs: 0 })).edits, 0, 'asked again it undoes nothing');
  }
});
