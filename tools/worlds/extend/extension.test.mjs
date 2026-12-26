// The extension of a running world (extension.mjs, extend.mjs), on small made-up worlds and a stand-in for the creator's client.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { arrived, bound, editsOf, F, OUTSIDE, changesOf, compile, groundOf, guard, inTheWay, kindsFor, landEdits, landOf, onNewLand, originFor, outside, plain, rowHash, THINGS_MOST, textOf, tilesOf, underWay } from './extension.mjs';
import { back, groundRefuses, planOf, probeOf, send, unchanged, undo } from './extend.mjs';
import { inMemory, onDisk } from './record.mjs';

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

/** The creator's client over a world held here: its edits and its undos by name as the world takes them, and the list of those it keeps, two a page.
 *  `by.edit(ops)` is an edit of the creator's own from another window, `by.act(id, change)` what a Soul does to a thing, `by.put(node)` what one puts down. */
function client(w, { refuse = () => null, names = true, asks = true, out = true, looks = true } = {}) {
  let k = 100, first = 1, kept = []; const kinds = { ...PINNED }, log = [], undos = [], by = (id) => w.nodes.find((n) => n.id === id), touched = new Set(), stamps = new Map(); let version = 1;
  const stamp = (...ids) => { version++; for (const id of ids) stamps.set(id, version); };
  const within = (id) => { const all = new Set([id]); for (const n of w.nodes) if (all.has(n.parent)) all.add(n.id); return all; };
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b), standsOn = (tiles) => w.nodes.find((n) => n.parent === w.nodes[1].id && n.pose && !n.fields[F.LINE] && tiles.has(JSON.stringify([0, 2].map((i) => Math.floor(n.pose.at[i] / 1000 / SIDE)))));
  // as the engine: no ground is taken out from under an area, wherever it is drawn; only an undo passes over what lay so before
  const outlined = (tiles) => w.nodes.find((n) => n.parent === w.nodes[1].id && Array.isArray(n.fields[F.OUTLINE]) && ((o) => { const [x0, x1, z0, z1] = [0, 1].flatMap((k) => [Math.min(...o.map((p) => p[k])), Math.max(...o.map((p) => p[k]))]); return [...tiles].some((t) => { const [a, b] = t.split(',').map((v) => v * SIDE); return x0 < a + SIDE && x1 > a && z0 < b + SIDE && z1 > b; }); })(n.fields[F.OUTLINE].map((p) => p.map(Number))));
  const edit = (ops, { at: said, ...more } = {}) => {
    const at = looks ? said : undefined; // a client from before drops the word without a sign
    // made of an export: refused where what it touches, or anything in what it takes away, is another since
    const later = at !== undefined && ops.flatMap((o) => (o.op === 'remove' ? [...within(o.node)] : o.op === 'set' ? [o.node] : [])).find((id) => (stamps.get(id) ?? 0) > at); if (later) return { ok: false, code: 'edit.stale', detail: `${later} is another since` };
    // rows go out all or none: each as it was laid, and no tile from under what stands on it
    for (const o of ops.filter((x) => x.op === 'rows-out')) {
      if (!out) return { ok: false, code: 'edit.batch', detail: 'op is place, move, set, remove, doorway, link or rows' };
      const rows = by(o.node).fields[o.field] ?? [], bad = o.rows.find(([a, b, hash]) => !rows.some((r) => same(r.slice(0, 2), [a, b]) && rowHash(r) === hash.hex)); if (bad) return { ok: false, code: 'edit.rows-changed', detail: `the row (${bad[0]}, ${bad[1]}) is another by now than the one named` };
      const on = o.field === F.TILES && (standsOn(new Set(o.rows.map(([a, b]) => JSON.stringify([a, b])))) ?? outlined(new Set(o.rows.map(([a, b]) => `${a},${b}`)))); if (on) return { ok: false, code: 'edit.terrain-stands-on', detail: `${on.id} stands on ground that is taken out` };
    }
    const names_ = {}, ref = (r) => names_[r] ?? r, e = { first: first++, state: 'made', ...more, placed: [], sets: [], rows: [], gone: [] };
    for (const o of ops) {
      if (o.op === 'define') { const x = JSON.parse(o.entry), id = `a-${k++}`; kinds[`${x.kind}@1`] = { admits: Object.values(x.children).map((c) => c.kind) }; w.nodes.push({ id, kind: 'souls:kind@1', parent: w.nodes[0].id, fields: { 1: `${x.kind}@1` } }); e.placed.push(id); }
      else if (o.op === 'rows') { const f = by(o.node).fields; if (!f[o.field]) return { ok: false, code: 'edit.rows', detail: 'rows go into a field of rows' }; f[o.field].push(...structuredClone(o.rows)); e.rows.push({ node: o.node, field: o.field, rows: o.rows }); }
      else if (o.op === 'rows-out') { const f = by(o.node).fields, gone = new Set(o.rows.map((r) => JSON.stringify(r.slice(0, 2)))); f[o.field] = f[o.field].filter((r) => !gone.has(JSON.stringify(r.slice(0, 2)))); }
      else if (o.op === 'set') { const f = by(ref(o.node)).fields; e.sets.push({ node: ref(o.node), field: o.field, was: structuredClone(f[o.field]) }); f[o.field] = structuredClone(o.value); }
      else if (o.op === 'move') { const n = by(o.node); e.sets.push({ node: o.node, field: 'pose', was: n.pose }); n.pose = { ...n.pose, at: o.at }; }
      else if (o.op === 'place' && o.fields[F.SCALE] !== undefined) return { ok: false, code: 'intent.words-not-bytes' };
      else if (o.op === 'place') {
        const id = names_[o.name] = `a-${k++}`, parent = by(ref(o.in)), child = o.kind.includes('floor') ? 'eden:floor' : 'thing';
        if (parent.parent && plain(parent.kind) !== 'eden:ground' && !kinds[`${plain(parent.kind)}@1`]?.admits.includes(child)) return { ok: false, code: 'edit.child-not-admitted', detail: `${parent.kind} > ${o.kind}` };
        w.nodes.push({ id, kind: `${o.kind}@1`, parent: ref(o.in), pose: { frame: ref(o.in), at: o.atUm, orientation: UP, support: { which: 1, node: ref(o.in), height: 0 } }, fields: { ...o.fields } }); e.placed.push(id);
      } else if (o.op === 'remove') { const gone = within(o.node); e.gone.push(...w.nodes.filter((n) => gone.has(n.id))); w.nodes = w.nodes.filter((n) => !gone.has(n.id)); }
    }
    kept.push(e); stamp(...e.placed, ...e.sets.map((x) => x.node)); return { ok: true, names: names_ };
  };
  /** The one edit named, taken back: what a newer edit or a Soul has changed since stays, and what holds something, and land that something stands on. One of which all stays is not undone. */
  const undoOf = (of) => {
    const e = kept.find((x) => x.first === of && x.state !== 'undone'), stays = []; let took = 0; if (!e) return { ok: false, code: kept.some((x) => x.state !== 'undone') ? 'undo.not-kept' : kept.length ? 'undo.nothing' : 'undo.before-start' };
    const later = kept.filter((x) => x.first > of && x.state !== 'undone'), wrote = (id, field) => touched.has(id) || later.some((x) => x.sets.some((c) => c.node === id && (field === undefined || c.field === field)));
    for (const c of e.sets.filter((x) => !e.placed.includes(x.node) && by(x.node)).toReversed()) { if (wrote(c.node, c.field)) { stays.push({ thing: c.node, why: 'changed' }); continue; } took++; const f = by(c.node).fields; if (c.field === 'pose') by(c.node).pose = c.was; else if (c.was === undefined) f[c.field] = []; else f[c.field] = c.was; }
    for (const x of e.rows) {
      const key = (q) => JSON.stringify(x.field === F.TILES ? q.slice(0, 2) : q[0]), mine = new Set(x.rows.map(key)), g = by(x.node), land = x.field === F.TILES;
      const on = land && standsOn(mine);
      if (on || later.some((y) => y.rows.some((z) => z.field === x.field && land))) { stays.push({ thing: g.id, why: on ? 'taken' : 'changed', ...(on ? { other: on.id } : {}) }); continue; }
      g.fields[x.field] = g.fields[x.field].filter((q) => !mine.has(key(q))); took++;
    }
    for (const id of e.placed.toReversed()) {
      const n = by(id); if (!n) { stays.push({ thing: id, why: 'gone' }); continue; } const kind = plain(n.kind) === 'souls:kind' && n.fields[1];
      const why = wrote(id) ? 'changed' : w.nodes.some((x) => x.parent === id) ? 'holds' : kind && w.nodes.some((x) => x.kind === kind) ? 'in-use' : null;
      if (why) stays.push({ thing: id, why }); else { w.nodes = w.nodes.filter((x) => x.id !== id); took++; if (kind) delete kinds[kind]; }
    }
    w.nodes.push(...e.gone); took += e.gone.length; if (took || !stays.some((s) => s.why !== 'gone')) e.state = 'undone'; undos.push(e.step ?? null); return { ok: true, undone: true, ...(stays.length ? { stays } : {}) };
  };
  const call = async (req) => {
    if (req.op === 'export') { writeFileSync(req.file, JSON.stringify({ ...w, at: version })); return { ok: true }; }
    if (req.op === 'describe') return { ok: true, kinds };
    if (req.op === 'status') return { ok: true, connected: true };
    if (req.op === 'check' && req.ops[0].op === 'rows-out') return out === false ? { ok: false, code: 'edit.batch' } : { ok: true, local: true };
    if (req.op === 'edit' && looks && req.at !== undefined && !(req.at > 0 && req.at <= version)) return { ok: false, code: 'edit.at-unknown' };
    if (req.op === 'edit' && !req.ops.length) return { ok: false, code: 'edit.batch' };
    if (req.op === 'edit' && req.check && req.ops[0].op === 'rows') return { ok: true, sent: false };
    if (req.op === 'edit' && req.check) return out === 'late' ? { ok: false, code: 'edit.unanswered' } : out === 'old world' ? { ok: false, code: 'edit.cannot-take-out' } : { ok: false, code: 'edit.terrain-stands-on' };
    if (req.op === 'check') return { ok: true, local: true }; // the copy can't tell
    if (req.op === 'kept') {
      if (!asks) return { ok: false, code: 'unknown-op' };
      const all = [...kept.filter((e) => e.state === 'undone').toReversed(), ...kept.filter((e) => e.state !== 'undone').toReversed()], from = req.before === undefined ? 0 : all.findIndex((e) => e.first === req.before) + 1;
      return { ok: true, edits: all.slice(from, from + 2).map(({ first: f, state, build, step }) => ({ first: f, state, ...(build ? { build, step } : {}) })), older: from + 2 < all.length };
    }
    if (req.op === 'undo') {
      assert.equal(typeof req.of, 'number', 'an undo that does not name its edit is never sent'); if (!names) return { ok: false, code: 'undo.cannot-name' };
      const no = req.of && refuse(req, undos.length); return no ? { ok: false, ...no } : undoOf(req.of);
    }
    assert.equal(req.op, 'edit'); const no = refuse(req, log.length); if (no) return { ok: false, ...no };
    const a = edit(req.ops, { at: req.at, build: req.build, step: req.step }); if (a.ok) log.push(req); return a;
  };
  return { call, log, undos, get world() { return w; }, records: inMemory(), restart: () => { kept = []; }, forget: (n) => { kept = kept.slice(n); }, standing: () => kept.filter((e) => e.state !== 'undone'), find: (kind) => w.nodes.find((n) => plain(n.kind) === kind),
    by: { edit, act: (id, change) => { touched.add(id); stamp(id); change(by(id)); }, put: (n) => { const id = `a-${k++}`; stamp(id); w.nodes.push({ id, fields: {}, ...n }); return id; } } };
}
/** What each call gets in these tests. */
const go = (c, more = {}) => ({ call: c.call, records: c.records, importOf, library, yes: 'dusty', lateMs: 0, waitMs: 0, ...more });
/** A chair on the ground of `c`'s world, as somebody puts it down there. */
const chairAt = (c, x, z) => { const parent = c.world.nodes[1].id; return { kind: 'eden:chair@1', parent, pose: { frame: parent, at: [x * 1e6, 0, z * 1e6], orientation: UP, support: { which: 1, node: parent, height: 0 } } }; };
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
  const c = client(from()), before = structuredClone(c.world), said = await send(e, go(c)), g = groundOf(c.world);
  assert.deepEqual([said.ok, said.the_same, said.changed_that_should_not, g.fields[F.PALETTE], g.fields[F.LOOKS]], [true, 4, [], 'souls:clay', [look('seat@1', 10), look('yard-hut@1', 11)]], JSON.stringify(said));
  assert.deepEqual(planOf(e, c.world, new Map(Object.entries(PINNED).map(([k, v]) => [k, v.admits])), library).looks, [], 'and not a second time');
  assert.deepEqual(unchanged(before, c.world, []).differ.map((d) => d.what).sort(), [`field ${F.PALETTE}`, `field ${F.PARAMS}`].sort(), 'without the list both changes are seen');
  assert.deepEqual(c.log[0].ops.map((o) => o.op), ['rows', 'set'], 'both in the first edit');
  const older = client(from(), { refuse: (r) => (r.ops.some((o) => o.value === 'souls:clay') ? { code: 'edit.ground-palette-unknown', detail: 'no such palette' } : null) }), no = await send(e, go(older));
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
  const c = client(small()), before = JSON.stringify(c.world), e = ext(), { yes: _, ...opts } = go(c);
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
  for (const w of [bare, low]) { const o = client(w); for (const f of [send, undo, back]) await assert.rejects(f(e, go(o, { send: true })), { code: 'extend.other-template' }); assert.equal(o.log.length, 0); }
  const own = small(); own.nodes.find((n) => plain(n.kind) === 'eden:far_land').fields[F.PARAMS] = hex('{"a":9}'); assert.equal((await send(e, go(client(own)))).ok, true, 'a backdrop somebody made anew is no other template');
});
test('sent: what was there is the same in every field, the new things stand as planned, and a second time is refused', async () => {
  const c = client(small()), before = structuredClone(c.world), said = await send(ext(), go(c));
  assert.equal(said.ok, true, JSON.stringify(said));
  assert.deepEqual([said.was_there, said.the_same, said.changed_that_should_not], [4, 4, []]);
  assert.deepEqual(said.new, { brought: 5, as_planned: 5, to_bring: 5, differ: [] });
  assert.deepEqual(changesOf(ext(), c.world).changes, [], 'the backdrop is the new one');
  assert.ok(c.log.every((r) => r.build === 'big-town' && r.step), 'one build, so one undo takes all back');
  assert.equal(new Set(c.log.map((r) => r.step)).size, c.log.length);
  const floors = c.log.map((r) => r.ops.filter((o) => o.kind === 'eden:floor').length); assert.deepEqual(floors.filter(Boolean), [1, 1], 'one house\'s floors an edit');
  assert.ok(c.log.every((r) => r.ops.every((o) => ![o.in, o.support?.node].some((x) => String(x).startsWith('@')))), 'no name of the plan reaches the world');
  assert.equal((await send(ext(), go(c))).code, 'extend.there');
  c.world.nodes.find((n) => n.parent === null).fields[75] = 2; assert.deepEqual(unchanged(before, c.world, changesOf(ext(), before).changes).differ, [], 'the weather goes on');
  c.world.nodes[2].fields[4] = hex('x'); assert.deepEqual(unchanged(before, c.world, changesOf(ext(), before).changes).differ.map((d) => d.what), ['field 4']);
});
test('a thing with a size of its own gets it in the edit that places it, and that edit is sent again when the copy was behind or a Soul walked there', async () => {
  const big = { ...chair, origin: 'e_cccc0002', at: [-100, 0, -30], fields: { ...chair.fields, [F.SCALE]: 2_600_000 } }, e = ext({ to: world('b', [-4, -1, 1, 1], [chair, far('{"a":2}'), road, hut, big]) });
  const late = ['edit.stale', 'edit.body-support-changed'], c = client(small(), { refuse: (r) => (late.length && r.ops.some((o) => o.op === 'set' && o.field === F.SCALE) ? { code: late.shift(), detail: 'not now' } : null) });
  const said = await send(e, go(c)); assert.equal(said.ok, true, JSON.stringify(said));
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
  const no = await send(ext(), go(c));
  assert.deepEqual([no.code, no.in_the_way.map((w) => w.kind), c.log.length], ['extend.in-the-way', ['eden:chair'], 0]);
  assert.equal((await send(ext(), go(c, { anyway: true }))).ok, true);
});
test('a road or a pier of the extension\'s own kind has no box of its kind\'s bounds at the world\'s middle, and one that got it is told', async () => {
  const c = client(small()); await send(ext(), go(c));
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
/** Whether `r` is the edit that brings the hut's floor, the second of the things here. */
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const bringsFloor = (r) => r.op === 'edit' && r.ops.some((o) => o.kind === 'eden:floor' && !String(o.in).startsWith('@'));
test('an edit whose answer is late is looked for in the world: made, it is not sent again; not made, it is', async () => {
  for (const [made, code] of [[true, 'act.timed-out'], [false, 'act.timed-out'], [false, 'world.restarting']]) {
    const c = client(small()); let late = 0, step;
    const call = async (r) => { if (!bringsFloor(r) || late++) return c.call(r); step = r.step; if (made) await c.call(r); return { ok: false, code }; };
    const said = await send(ext(), go(c, { call })); assert.equal(said.ok, true, JSON.stringify(said)); assert.deepEqual(said.new, { brought: 5, as_planned: 5, to_bring: 5, differ: [] });
    assert.equal(c.log.filter((r) => r.step === step).length, 1); assert.equal(said.edits, c.log.length);
    const back_ = await undo(ext(), go(c)); assert.deepEqual([back_.ok, back_.things_left], [true, 0], 'and it is in the record like the others');
  }
});
test('an edit that never gets an answer is given up after so many tries, whole or not at all, and said so', async () => {
  const c = client(small()); let asked = 0; const call = async (r) => (bringsFloor(r) ? (asked++, { ok: false, code: 'act.timed-out' }) : c.call(r));
  const said = await send(ext(), go(c, { call })); assert.deepEqual([said.ok, said.code, asked], [false, 'act.timed-out', 20]);
  assert.match(said.detail, /given up after 20 tries, the \d+ edits before it stand/); assert.equal(said.edits, c.log.length);
  const all = await undo(ext(), go(c)); assert.deepEqual([all.ok, all.things_left, unchanged(small(), c.world).differ], [true, 0, []], 'what stood is taken back all the same');
});
test('a refusal in the middle stops it and says how to take back what was sent', async () => {
  const c = client(small(), { refuse: (r) => (bringsFloor(r) ? { code: 'edit.x', detail: 'no' } : null) }), said = await send(ext(), go(c));
  assert.deepEqual([said.ok, said.code, said.take_back], [false, 'edit.x', 'undo']); assert.match(said.detail, /given up after 1 try, the \d+ edits before it stand/);
  assert.equal(said.edits, c.log.length);
});
test('cut short after any edit, it goes on from there: every edit is made once, and undo takes back those of both runs', async () => {
  const whole = client(small()), all = (await send(ext(), go(whole))).edits; assert.ok(all > 5);
  for (let k = 1; k < all; k++) {
    const c = client(small()); let n = 0;
    const cut = await send(ext(), go(c, { after: () => { n++; }, stop: () => n >= k })); assert.deepEqual([cut.ok, cut.code, cut.edits], [false, 'extend.stopped', k]);
    const asks = await send(ext(), go(c, { yes: null })); assert.match(asks.goes_on, new RegExp(`^${k} edits`));
    const rest = await send(ext(), go(c)); assert.deepEqual([rest.ok, rest.edits, rest.new.as_planned, rest.changed_that_should_not], [true, all - k, 5, []], JSON.stringify(rest));
    assert.equal(groundOf(c.world).fields[F.TILES].length, groundOf(whole.world).fields[F.TILES].length); assert.deepEqual(landOf(ext(), c.world).rows, []);
    assert.deepEqual(groundOf(c.world).fields[F.TILES].map((t) => t[2].hex).sort(), groundOf(whole.world).fields[F.TILES].map((t) => t[2].hex).sort(), 'the same land as in one run');
    const back_ = await undo(ext(), go(c)); assert.deepEqual([back_.ok, back_.edits, back_.things_left, unchanged(small(), c.world).differ, c.world.nodes.length], [true, all, 0, [], small().nodes.length], `${k}: ${JSON.stringify(back_)}`);
    assert.equal((await send(ext(), go(c))).ok, true, 'and it can come once more');
  }
});
test('nothing is sent where the world can\'t name the edit an undo means, or keeps its ground in one piece', async () => {
  for (const [old, code] of [[{ asks: false }, 'extend.old-client'], [{ names: false }, 'undo.cannot-name']]) {
    const c = client(small(), old), no = await send(ext(), go(c)); assert.deepEqual([no.ok, no.code, c.log.length], [false, 'extend.no-way-back', 0]);
    assert.equal((await send(ext(), go(c, { anyway: true }))).ok, true); const u = await undo(ext(), go(c)).catch((e) => e); assert.equal(u.code, code); assert.deepEqual(c.undos, [], 'no plain undo is ever sent');
  }
  // what a real one is asked: the world itself, by an edit that it checks and doesn't make; counted here as the engine counts it, for grounds of 1 to 1023 tiles of 21 KB
  const MOST = 16 << 20, TILE = 21_005, tile = (k) => [k, 0, { hex: { length: 2 * 16_900 } }, { hex: { length: 2 * 4_096 } }], live = small(), many = Array.from({ length: 1600 }, (_, k) => tile(k)), told = [];
  const world = (had, blocks) => async (r) => {
    assert.deepEqual([r.op, r.check], ['edit', true]); let now = had, written = 0; r.ops.forEach((o, k) => { now += o.rows.length; written += (blocks && k === 0 ? o.rows.length : now) * TILE; }); told.push(r.ops.flatMap((o) => o.rows).length);
    return written > MOST ? { ok: false, code: 'edit.too-large' } : { ok: true, sent: false };
  };
  for (let had = 100; had < 795; had += 3) {
    groundOf(live).fields[F.TILES] = many.slice(0, had); const plan = { ground: 'a-2', land: { rows: many.slice(0, had + 800) } };
    assert.equal((await groundRefuses(live, plan, world(had, false), 0)).code, 'extend.ground-in-one', `${had} tiles in one piece`); assert.equal(await groundRefuses(live, plan, world(had, true), 0), null, `${had} tiles in blocks`);
  }
  assert.ok(Math.max(...told) < 60, `a small edit asks it: ${Math.max(...told)} tiles`);
  groundOf(live).fields[F.TILES] = many.slice(0, 400); const plan = { ground: 'a-2', land: { rows: many.slice(400, 1200) } }, says = [{ ok: false, code: 'edit.checker-busy' }, { ok: false, code: 'edit.refused-so', detail: 'why' }];
  assert.deepEqual(await groundRefuses(live, plan, async () => says.shift(), 0), { code: 'edit.refused-so', detail: 'asked whether its ground can take the new land, the world said: why. Nothing was sent' }); assert.equal(probeOf(many.slice(0, 1), 1, () => 1), null);
  assert.equal(await groundRefuses(small(), planOf(ext(), small(), new Map(Object.entries(PINNED).map(([k, v]) => [plain(k), v.admits])), library), async () => assert.fail('asked')), null, 'a small ground needs no asking');
});
test('a row\'s hash is the engine\'s own', () => {
  // the same row and hash as in `v2/crates/replica/src/edit/mod.rs`
  assert.equal(rowHash([-10, 300, { hex: '00010000' }, { hex: '04' }]), '3d241dd36871d4e5bc0aa9d8835f748255e707f04a3880a06b47820ba84a6138'); assert.equal(rowHash([hex('yard@1'), hex('x'.repeat(300))]).length, 64);
});
/** A town whose looks came with it, in a world that has been asked for them, and the world as it was before. */
const townIn = async (more = {}, opts = {}) => {
  const from = small(), to = large(), look = (ref) => [hex(ref), hex(`{"ref":"${ref}"}`)]; for (const [w, all] of [[from, ['core-chair@1']], [to, ['core-chair@1', 'core-hut@1', 'core-road@1']]]) groundOf(w).fields[F.LOOKS] = all.map(look);
  const e = ext({ from, to }), c = client(structuredClone(from), opts), pieces = { landBytes: 300 }; c.by.edit([{ op: 'set', node: 'a-3', field: F.NAME, value: hex('my chair') }]);
  const said = await send(e, go(c, { ...pieces, ...more })); assert.equal(said.ok, true, JSON.stringify(said)); const before = structuredClone(from); before.nodes[2].fields[F.NAME] = hex('my chair'); return { c, e, before, sent: said.edits };
};
const asBefore = (c, before) => { assert.deepEqual(c.world.nodes, before.nodes, 'the world as it was, to the bit'); };
test('after the world has started again, back takes all of it out, and what was there is the same to the bit', async () => {
  const { c, e, before } = await townIn(); c.restart(); assert.equal((await undo(e, go(c))).code, 'undo.before-start');
  const sent = c.log.length, listed = await back(e, go(c)); assert.deepEqual([listed.sent, listed.takes_away, listed.takes_land, listed.stays, listed.land_stays, c.log.length], [false, 2, 6, [], undefined, sent], JSON.stringify(listed));
  const asks = await back(e, go(c, { yes: null, send: true })); assert.deepEqual([asks.code, c.log.length], ['extend.say-the-world', sent]);
  const done = await back(e, go(c, { send: true })); assert.deepEqual([done.ok, done.things_left, done.stays, done.land_stays, done.not_as_it_was, done.changed_that_should_not], [true, 0, undefined, undefined, undefined, []], JSON.stringify(done)); asBefore(c, before);
  const steps = c.log.slice(sent).map((r) => r.step.split('-')[0]); assert.deepEqual(steps, ['back', 'land', 'land', 'land', 'backdrop', 'kinds', 'ground'], 'the things, the land from outside in, then the rest');
  assert.equal((await back(e, go(c, { send: true }))).code, 'extend.not-there'); assert.equal((await send(e, go(c))).ok, true, 'and it can come once more'); c.restart(); assert.equal((await back(e, go(c, { send: true }))).ok, true); asBefore(c, before);
});
test('cut short after any edit, or halfway through an undo when the world starts again, back goes on from there; a late answer is not asked twice', async () => {
  const all = await (async () => { const { c, e } = await townIn(); c.restart(); return (await back(e, go(c, { send: true }))).edits; })(); assert.equal(all, 7);
  for (let k = 1; k < all; k++) {
    const { c, e, before } = await townIn(); c.restart(); let n = 0; const cut = await back(e, go(c, { send: true, after: () => { n++; }, stop: () => n >= k })); assert.deepEqual([cut.ok, cut.code, cut.edits], [false, 'extend.stopped', k]);
    const rest = await back(e, go(c, { send: true })); assert.deepEqual([rest.ok, rest.edits], [true, all - k], `${k}: ${JSON.stringify(rest)}`); asBefore(c, before);
  }
  const { sent } = await townIn();
  for (let k = 1; k < sent; k++) {
    const { c, e, before } = await townIn(); let n = 0; await undo(e, go(c, { after: () => { n++; }, stop: () => n >= k })); c.restart();
    const rest = await back(e, go(c, { send: true })); assert.equal(rest.ok, true, `${k}: ${JSON.stringify(rest)}`); asBefore(c, before);
  }
  for (const [made, code] of [[true, 'act.timed-out'], [false, 'act.timed-out'], [false, 'world.restarting']]) for (let k = 0; k < all; k++) {
    const { c, e, before } = await townIn(); c.restart(); let n = 0; const call = async (r) => { if (r.op !== 'edit' || r.check || n++ !== k) return c.call(r); if (made) await c.call(r); return { ok: false, code }; };
    const done = await back(e, go(c, { call, send: true })); assert.deepEqual([done.ok, done.edits], [true, all], `${k} ${made} ${code}: ${JSON.stringify(done)}`); asBefore(c, before);
  }
});
test('back leaves what somebody changed, shaped, built or put there since, with the land that leads to it, and names it; once that is gone the rest goes', async () => {
  const tile = (c, x) => groundOf(c.world).fields[F.TILES].find((t) => t[0] === x), shape = (c, x) => { const t = tile(c, x), was = t[2]; t[2] = bytes(new Int32Array((N + 1) ** 2).fill(700)); return () => { t[2] = was; }; };
  const cases = {
    'a chair on the land': [(c) => { const id = c.by.put(chairAt(c, -100, -20)); return () => c.by.edit([{ op: 'remove', node: id }]); }, (s) => s.land_stays.under.length === 1],
    'a tile shaped': [(c) => shape(c, -3), (s) => s.land_stays.shaped[0].startsWith('-3,') && !s.land_stays.under.length],
    'somebody\'s own land beside it': [(c) => { const g = groundOf(c.world).fields, t = structuredClone(tile(c, -4)); t[0] = -5; g[F.TILES].push(t); return () => { g[F.TILES] = g[F.TILES].filter((x) => x !== t); }; }, (s) => s.land_stays.beside.length === 1 && s.land_stays.tiles === 6],
    'a chair in the hut': [(c) => { const id = c.by.put({ kind: 'eden:chair@1', parent: c.find('bigtown:hut').id }); return () => c.by.edit([{ op: 'remove', node: id }]); }, (s) => s.things_left === 1 && s.stays[0].with.length === 1 && s.land_stays.under.length === 1],
  };
  for (const [what, [does, is]] of Object.entries(cases)) {
    const { c, e, before } = await townIn(); c.restart(); const undoes = does(c), was = structuredClone(c.world.nodes.filter((n) => !before.nodes.some((b) => b.id === n.id))), far_ = c.world.nodes[3].fields[F.PARAMS];
    const listed = await back(e, go(c)); assert.ok(listed.land_stays, what);
    const some = await back(e, go(c, { send: true })); assert.deepEqual([some.ok, some.changed_that_should_not], [true, []], `${what}: ${JSON.stringify(some)}`); assert.ok(is(some), `${what}: ${JSON.stringify(some)}`);
    assert.deepEqual([c.world.nodes[3].fields[F.PARAMS], some.not_as_it_was.length > 0], [far_, true], `${what}: the backdrop stands beyond the land that stays`);
    if (what.includes('chair')) assert.ok(c.world.nodes.some((n) => n.kind === 'eden:chair@1' && same(n, was.find((x) => x.id === n.id))), `${what}: just as they left it`);
    undoes(); const rest = await back(e, go(c, { send: true })); assert.deepEqual([rest.ok, rest.things_left, rest.land_stays], [true, 0, undefined], `${what}: ${JSON.stringify(rest)}`); asBefore(c, before);
  }
  // the creator's own backdrop and look, chosen since, stay theirs; a thing of somebody's that is drawn by a look or is of a kind of the town keeps those
  const { c, e, before } = await townIn(); c.restart(); c.by.edit([{ op: 'set', node: before.nodes[3].id, field: F.PARAMS, value: hex('{"mine":1}') }]); const mine = c.by.put({ ...chairAt(c, 4, 4), kind: c.find('bigtown:hut').kind, fields: { [F.DEF]: hex('core-hut@1') } });
  const done = await back(e, go(c, { send: true })); assert.deepEqual([done.ok, done.not_as_it_was.map((x) => x.kind), textOf(c.world.nodes[3].fields[F.PARAMS])], [true, ['eden:far_land'], '{"mine":1}'], JSON.stringify(done));
  assert.deepEqual([groundOf(c.world).fields[F.LOOKS].map(([ref]) => textOf(ref)), c.world.nodes.filter((n) => n.kind === 'souls:kind@1').map((n) => n.fields[1]), c.world.nodes.some((n) => n.id === mine)], [['core-chair@1', 'core-hut@1'], ['bigtown:hut@1'], true]);
});
test('what back left can be grown again: send brings back the land and the things that went, and no more', async () => {
  const { c, e, before } = await townIn(); c.restart(); const full = groundOf(c.world).fields[F.TILES].map((t) => t.slice(0, 2).join()).toSorted(), n = c.world.nodes.length, id = c.by.put(chairAt(c, -100, -20));
  const some = await back(e, go(c, { send: true })); assert.deepEqual([some.ok, some.things_left], [true, 0]); assert.ok(groundOf(c.world).fields[F.TILES].length < full.length, 'some of the land went');
  const again = await send(e, go(c, { landBytes: 300 })); assert.equal(again.ok, true, JSON.stringify(again)); assert.deepEqual([groundOf(c.world).fields[F.TILES].map((t) => t.slice(0, 2).join()).toSorted(), c.world.nodes.length], [full, n + 1]);
  c.restart(); c.by.edit([{ op: 'remove', node: id }]); assert.equal((await back(e, go(c, { send: true }))).ok, true); asBefore(c, before);
});
test('back sends nothing while the world does not say whether it can take rows out', async () => {
  const { c, e } = await townIn({}, { out: 'late' }); c.restart(); const n = c.log.length, a = await back(e, go(c, { send: true })); assert.deepEqual([a.ok, a.code, c.log.length], [false, 'extend.no-answer', n]);
});
test('back waits for a Soul on the land, says who is in the way, and goes on when they have left', async () => {
  let asked = 0; const { c, e, before } = await townIn({}, { refuse: (r) => (r.ops?.some((o) => o.op === 'rows-out' && o.field === F.TILES) && asked++ < 3 ? { code: 'edit.terrain-under-soul', detail: 'Birch stands at (-100000, 0) mm, where the ground changes' } : null) }); c.restart();
  assert.equal((await back(e, go(c, { send: true }))).ok, true); assert.equal(asked, 6); asBefore(c, before);
  let there = true; const held = await townIn({}, { refuse: (r) => (there && r.ops?.some((o) => o.op === 'rows-out') ? { code: 'edit.terrain-under-soul', detail: 'Birch stands there' } : null) }); held.c.restart();
  const stuck = await back(held.e, go(held.c, { send: true })); assert.deepEqual([stuck.ok, stuck.code, stuck.things_left, stuck.land_stays.tiles], [false, 'edit.terrain-under-soul', 0, 6]); assert.match(stuck.detail, /^Birch stands there; 1 edits are made, 0 things of big-town still stand/);
  there = false; assert.equal((await back(held.e, go(held.c, { send: true }))).ok, true); asBefore(held.c, held.before);
});
test('back takes only the things where the record is missing or the world can\'t take rows out, and says so; what somebody put in one stays with it, by name', async () => {
  for (const [opts, lost] of [[{ out: false }, false], [{ out: 'old world' }, false], [{}, true]]) {
    const { c, e, before } = await townIn({}, opts); c.restart(); const more = lost ? { records: inMemory() } : {}, land = structuredClone(groundOf(c.world).fields[F.TILES]);
    const listed = await back(e, go(c, more)); assert.deepEqual([listed.sent, listed.takes_away, listed.takes_land, listed.stays], [false, 2, undefined, []]); assert.match(listed.and, lost ? /not written down/ : /later release/);
    const hutNow = c.find('bigtown:hut'), mine = c.by.put({ kind: 'eden:chair@1', parent: hutNow.id });
    let stale = 1; const call = async (r) => (r.op === 'edit' && !r.check && stale-- > 0 ? { ok: false, code: 'edit.stale', detail: 'the train changed its course' } : c.call(r)); // as its rails went
    const some = await back(e, go(c, { ...more, call, send: true })); assert.deepEqual([some.ok, some.stays.map((x) => [x.kind, x.with.map((w) => w.id)]), some.changed_that_should_not], [true, [['bigtown:hut', [mine]]], []], JSON.stringify(some));
    assert.equal(/copied/.test(some.not_known ?? ''), lost, 'without the record it says at the end too what it can\'t know');
    assert.ok(c.find('bigtown:hut') && !c.find('bigtown:road')); c.by.edit([{ op: 'remove', node: mine }]);
    const done = await back(e, go(c, { ...more, send: true })); assert.deepEqual([done.ok, done.edits, done.changed_that_should_not], [true, 1, []], JSON.stringify(done)); assert.match(done.and, /its backdrop stay/);
    assert.deepEqual(groundOf(c.world).fields[F.TILES], land); assert.equal(c.world.nodes.length, before.nodes.length + 2, 'the records of its own two kinds stay');
  }
});
test('undo asks again while a Soul is in the way or the client still works on it, and says what stops it', async () => {
  const answers = ['daemon-not-answering', 'world.restarting', 'edit.body-stale', 'act.timed-out', 'edit.stale'], c = client(small(), { refuse: (r) => (r.op === 'undo' && answers.length ? { code: answers.shift() } : null) }); await send(ext(), go(c));
  const said = await undo(ext(), go(c)); assert.deepEqual([said.ok, said.edits, said.things_left, answers, unchanged(small(), c.world).differ], [true, c.log.length, 0, [], []], JSON.stringify(said));
  let there = true; const held = client(small(), { refuse: (r) => (there && r.op === 'undo' ? { code: 'edit.would-bury', detail: 'a Soul stands there', changed: { names: ['Birch'] } } : null) }); await send(ext(), go(held));
  const stuck = await undo(ext(), go(held)); assert.deepEqual([stuck.ok, stuck.code, stuck.edits, stuck.refused[0].souls], [false, 'edit.would-bury', 0, ['Birch']]); assert.match(stuck.detail, /0 edits are taken back and 5 things of big-town still stand/);
  there = false; assert.equal((await undo(ext(), go(held))).ok, true, 'and later it goes on');
});
test('an undo whose answer is late takes back one edit, also when it is made after the wait', async () => {
  for (const made of ['before', 'after', 'never']) {
    const c = client(small()); await send(ext(), go(c)); const mine = c.by.edit([{ op: 'set', node: 'a-3', field: F.NAME, value: hex('my chair') }]); assert.ok(mine.ok); let late = 0, held = null;
    const call = async (r) => { if (r.op === 'kept' && held) { const h = held; held = null; await c.call(h); } if (r.op !== 'undo' || !r.of || late++) return c.call(r); if (made === 'before') await c.call(r); if (made === 'after') held = r; return { ok: false, code: 'act.timed-out' }; };
    const said = await undo(ext(), go(c, { call })); assert.deepEqual([said.ok, said.edits, new Set(c.undos).size, c.undos.length], [true, c.log.length, c.log.length, c.log.length], `${made}: ${JSON.stringify(said)}`);
    assert.equal(textOf(c.world.nodes.find((n) => n.id === 'a-3').fields[F.NAME]), 'my chair'); assert.equal(c.standing().length, 1);
  }
});
test('two undos at once take back each edit once, and nothing of anybody else', async () => {
  const c = client(small()); c.by.edit([{ op: 'set', node: 'a-3', field: F.NAME, value: hex('my chair') }]); await send(ext(), go(c));
  const both = await Promise.all([undo(ext(), go(c)), undo(ext(), go(c))]); assert.equal(new Set(c.undos).size, c.undos.length); assert.equal(c.undos.length, c.log.length);
  assert.deepEqual([both.map((x) => x.things_left), c.standing().length, c.world.nodes.length], [[0, 0], 1, small().nodes.length], JSON.stringify(both)); assert.equal(textOf(c.world.nodes[2].fields[F.NAME]), 'my chair');
});
test('an edit from another window, at any moment, stands: no undo is ever sent for it', async () => {
  const look = [hex('yard-hut@1'), hex('{}')], from = small(), to = large(); groundOf(to).fields[F.LOOKS] = [look]; const e = ext({ from, to }), name = { op: 'set', node: 'a-3', field: F.NAME, value: hex('my chair') };
  const count = (await send(e, go(client(structuredClone(from))))).edits; assert.ok(count > 6);
  for (let k = 0; k <= count; k++) {
    const c = client(structuredClone(from)); if (!k) c.by.edit([name]);
    const said = await send(e, go(c, { after: (n) => { if (n === k) c.by.edit([name]); } })); assert.equal(said.ok, true, JSON.stringify(said));
    assert.deepEqual([c.log[0].ops[0].op, groundOf(c.world).fields[F.LOOKS]], ['set', [look]], 'a ground without looks gets the field');
    let undone = 0; const call = async (r) => { if (r.op === 'undo' && r.of && ++undone === 2) c.by.edit([{ op: 'place', name: 1, kind: 'eden:chair', in: 'a-2', atUm: [2e6, 0, 2e6], fields: {}, support: { which: 1, node: 'a-2' } }]); return c.call(r); };
    const back_ = await undo(e, go(c, { call })); assert.deepEqual([back_.ok, back_.edits, back_.things_left, back_.changed_that_should_not], [true, count, 0, []], `${k}: ${JSON.stringify(back_)}`);
    assert.deepEqual([textOf(c.world.nodes.find((n) => n.id === 'a-3').fields[F.NAME]), c.undos.includes(null), c.standing().length, c.world.nodes.length], ['my chair', false, 2, from.nodes.length + 1], `${k}: both of the creator's own stand`);
    assert.deepEqual(groundOf(c.world).fields[F.TILES], groundOf(from).fields[F.TILES]); assert.deepEqual(groundOf(c.world).fields[F.LOOKS], [], 'none again');
    assert.equal((await undo(e, go(c))).code, 'extend.not-there');
  }
});
test('what somebody changed, moved or put there since stays, with what holds it and its land, and is named before and after; the rest goes', async () => {
  // a chair in the hut, on the ground of the new land, or the town's own bed carried off into the old camp
  const cases = {
    'in the hut': (c) => c.by.put({ kind: 'eden:chair@1', parent: c.find('bigtown:hut').id }), 'on the land': (c) => c.by.put(chairAt(c, -100, -20)),
    'carried off': (c) => { const id = c.find('eden:bed').id; c.by.act(id, (n) => Object.assign(n, { parent: 'a-2', pose: chairAt(c, 5, 5).pose })); return id; },
  };
  for (const [what, put] of Object.entries(cases)) {
    const c = client(small()), pieces = { landBytes: 300 }; c.by.edit([{ op: 'set', node: 'a-3', field: F.NAME, value: hex('my chair') }]); await send(ext(), go(c, pieces)); assert.equal(c.log.filter((r) => r.step.startsWith('land-')).length, 3); const id = put(c), was = structuredClone(c.world.nodes.find((n) => n.id === id));
    const asks = await undo(ext(), go(c, { yes: null })); assert.equal(asks.code, 'extend.say-the-world'); assert.ok(JSON.stringify([asks.stays_since_somebody_changed_it, asks.others_on_the_new_land]).includes(`"${id}"`), `${what}: ${JSON.stringify(asks)}`);
    const said = await undo(ext(), go(c)); assert.deepEqual([said.ok, said.changed_that_should_not], [true, []], `${what}: ${JSON.stringify(said)}`);
    assert.deepEqual(c.world.nodes.find((n) => n.id === id), was, `${what}: just as they left it`); assert.ok(!c.find('bigtown:road')); assert.equal(!!c.find('bigtown:hut'), what === 'in the hut');
    assert.deepEqual([said.things_left, !!said.land_stays], [{ 'in the hut': 1, 'on the land': 0, 'carried off': 1 }[what], what !== 'carried off'], `${what}: ${JSON.stringify(said)}`); if (said.things_left) assert.equal(said.stays.length, 1);
    if (said.land_stays) assert.ok(said.land_stays.tiles < landOf(ext(), small()).rows.length, `${what}: ${said.land_stays.tiles}, the land further out goes`);
    assert.equal(textOf(c.world.nodes.find((n) => n.id === 'a-3').fields[F.NAME]), 'my chair'); assert.ok(!c.undos.includes(null), 'nothing older than the extension is undone');
    if (what === 'carried off') continue;
    // taken away by its owner, the rest of it goes at the next asking
    c.by.edit([{ op: 'remove', node: id }]); const rest = await undo(ext(), go(c)); assert.deepEqual([rest.ok, rest.things_left, rest.land_stays, groundOf(c.world).fields[F.TILES].length], [true, 0, undefined, 4], `${what}: ${JSON.stringify(rest)}`); assert.equal(c.world.nodes.length, small().nodes.length);
  }
});
test('without its record nothing is undone, and a record is whole or not there', async () => {
  const c = client(small()), dir = mkdtempSync(join(tmpdir(), 'extend-test-')), file = join(dir, 'big-town.json');
  try {
    const records = onDisk(file); assert.equal((await send(ext(), go(c, { records }))).ok, true); assert.deepEqual(readdirSync(dir), ['big-town.dusty.record.json']);
    const no = await undo(ext(), go(c, { records: inMemory() })); assert.deepEqual([no.code, c.undos.length], ['extend.no-record', 0]);
    const text = readFileSync(records.path('dusty'), 'utf8'), rec = JSON.parse(text); assert.deepEqual([rec.edits.length, rec.whole, rec.edits.every((e) => e.state === 'made')], [c.log.length, true, true]);
    writeFileSync(records.path('dusty'), text.slice(0, 50)); await assert.rejects(undo(ext(), go(c, { records })), { code: 'extend.record' }); assert.equal(c.undos.length, 0);
    writeFileSync(records.path('dusty'), text); assert.equal((await undo(ext(), go(c, { records }))).ok, true);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});
test('any square ground takes the land: its size, tiles and heights at the seam come from the world itself', async () => {
  // a template 1,280 m a side whose ground is waved, and the larger one; worlds of 1,280 and 1,024 m, and one of 7 tiles off the middle, each raised by somebody along its edge
  const wave = (x, z) => Math.round(400 * Math.sin(x / 7) + 300 * Math.cos(z / 5)), from = world('a', [-10, -10, 10, 10], [chair, far('{"a":1}')], wave), to = world('b', [-14, -10, 10, 12], [chair, far('{"a":2}')], wave);
  for (const w of [from, to]) for (const t of groundOf(w).fields[F.TILES]) t[3] = bytes(new Uint8Array(N * N).map((_, k) => 1 + ((((t[0] * N + (k % N)) ^ (t[1] * N + Math.floor(k / N))) & 3))));
  const e = ext({ from, to }), theirs = new Map(groundOf(to).fields[F.TILES].map((t) => [`${t[0]},${t[1]}`, t[3].hex]));
  for (const box of [[-10, -10, 10, 10], [-8, -8, 8, 8], [-3, -3, 4, 4]]) {
    const edge = (v, k) => v === box[k] * N || v === box[k + 2] * N, w = world('a', box, [chair, far('{"a":1}')], (x, z) => wave(x, z) + (edge(x, 0) || edge(z, 1) ? 2000 : 0)); for (const t of groundOf(w).fields[F.TILES]) t[3] = { hex: theirs.get(`${t[0]},${t[1]}`) };
    const c = client(w), before = structuredClone(w), said = await send(e, go(c)); assert.deepEqual([said.ok, said.changed_that_should_not], [true, []], `${box}: ${JSON.stringify(said)}`);
    const { at, box: now } = tilesOf(groundOf(c.world)); assert.deepEqual(now, [-14, -10, 10, 12]); assert.equal(at.size, 24 * 22, 'one whole square, no tile twice'); assert.equal(groundOf(c.world).fields[F.TILES].length, 24 * 22);
    let steep = 0; for (const { tx, tz, h } of at.values()) { // every seam: two tiles share their edge's heights, and the ground is no steeper outside than the raised rim was inside
      const right = at.get(`${tx + 1},${tz}`)?.h, down = at.get(`${tx},${tz + 1}`)?.h; for (let k = 0; k <= N; k++) { if (right) assert.equal(h[k * (N + 1) + N], right[k * (N + 1)], `${box}: ${tx},${tz}`); if (down) assert.equal(h[N * (N + 1) + k], down[k], `${box}: ${tx},${tz}`); }
      if (tx < box[0] || tx >= box[2] || tz < box[1] || tz >= box[3]) for (let j = 0; j <= N; j++) for (let i = 0; i < N; i++) steep = Math.max(steep, Math.abs(h[j * (N + 1) + i + 1] - h[j * (N + 1) + i]));
    }
    assert.ok(steep <= 2100, `${box}: ${steep} mm between two samples of the new land`);
    for (const t of groundOf(c.world).fields[F.TILES]) assert.equal(t[3].hex, theirs.get(`${t[0]},${t[1]}`), `${box}: the colours at ${t[0]},${t[1]} go on over the seam as the larger template has them`);
    const back_ = await undo(e, go(c)); assert.equal(back_.ok, true, JSON.stringify(back_)); assert.deepEqual(groundOf(c.world), groundOf(before), `${box}: the old ground, to the bit`);
  }
  const holed = world('a', [-8, -8, 8, 8], [chair, far('{"a":1}')]); groundOf(holed).fields[F.TILES].splice(5, 1); const c = client(holed); await assert.rejects(send(e, go(c)), { code: 'extend.ground' }); assert.equal(c.log.length, 0);
});
test('a definition that the running world lacks comes along when a new thing is drawn by it, though the old template had it', () => {
  const look = (ref) => [hex(ref), hex(`{"ref":"${ref}"}`)], from = small(), to = large(); groundOf(from).fields[F.LOOKS] = [look('core-hut@1'), look('seat@1')]; groundOf(to).fields[F.LOOKS] = [look('core-hut@1'), look('seat@1'), look('yard@1')];
  const e = ext({ from, to }); assert.deepEqual(e.looks.map(([ref]) => textOf(ref)), ['core-hut@1', 'yard@1']);
});
test('an undo leaves the looks while somebody\'s own thing is drawn by one of them, says whose, and takes them once it is gone', async () => {
  const { c, e, before } = await townIn(), id = c.by.put({ ...chairAt(c, 4, 4), fields: { [F.DEF]: hex('core-hut@1') } }), looks = () => groundOf(c.world).fields[F.LOOKS].map(([ref]) => textOf(ref));
  const some = await undo(e, go(c)); assert.deepEqual([some.ok, some.things_left, some.land_stays, some.looks_stay], [true, 0, undefined, [{ id, kind: 'eden:chair' }]], JSON.stringify(some)); assert.ok(looks().includes('core-hut@1'));
  c.by.edit([{ op: 'remove', node: id }]); const rest = await undo(e, go(c)); assert.deepEqual([rest.ok, rest.looks_stay], [true, undefined], JSON.stringify(rest)); asBefore(c, before);
});
test('an old area that ends at the old edge does not hold the new land; one that goes past it does', () => {
  const live = large(), g = groundOf(live), area = (id, x) => ({ id, kind: 'eden:place@1', parent: g.id, fields: { [F.OUTLINE]: [[x, -64_000], [64_000, -64_000], [64_000, 64_000], [x, 64_000]] } }); live.nodes = live.nodes.slice(0, 2);
  live.nodes.push(area('ends', -64_000), area('past', -64_001)); const on = onNewLand(live, [-1, -1, 1, 1], library, new Set(['ends', 'past']));
  assert.deepEqual(on.map((n) => [n.id, n.tiles]), [['past', ['-2,-1', '-2,0']]]);
});

/** The town in a world whose own area is drawn wider than its ground was, as Mars College 2027's scrub is. */
const wideIn = async () => {
  const e = ext(), from = small(), g = groundOf(from), c = client(from), wide = c.by.put({ kind: 'eden:place@1', parent: g.id, fields: { [F.OUTLINE]: [[-70_000, -60_000], [70_000, -60_000], [70_000, 60_000], [-70_000, 60_000]] } });
  const before = structuredClone(c.world), said = await send(e, go(c, { landBytes: 300 })); assert.equal(said.ok, true, JSON.stringify(said)); return { c, e, before, wide };
};
test('an old area that is wider than the old ground was: undo takes all the land, back all but the square out to its corners', async () => {
  const u = await wideIn(), all = await undo(u.e, go(u.c)); assert.deepEqual([all.ok, all.things_left, all.land_stays], [true, 0, undefined], JSON.stringify(all)); asBefore(u.c, u.before);
  const { c, e, before, wide } = await wideIn(); c.restart(); const said = await back(e, go(c, { send: true }));
  assert.deepEqual([said.ok, said.things_left, said.land_stays, said.edge_stays, said.not_as_it_was], [true, 0, undefined, { tiles: 2, under: [{ id: wide, kind: 'eden:place' }] }, undefined], JSON.stringify(said));
  const g = groundOf(c.world).fields, old = new Set(groundOf(before).fields[F.TILES].map((t) => t.slice(0, 2).join())), isOld = (t) => old.has(t.slice(0, 2).join());
  assert.deepEqual(g[F.TILES].filter((t) => !isOld(t)).map((t) => t.slice(0, 2).join()).toSorted(), ['-2,-1', '-2,0']); g[F.TILES] = g[F.TILES].filter(isOld); asBefore(c, before);
});
test('back takes in one call all the land that can go, also when some has to stay', async () => {
  const left = []; for (const calls of [1, 3]) { const { c, e } = await townIn(); c.restart(); c.by.put(chairAt(c, -70, -20)); for (let k = 0; k < calls; k++) assert.equal((await back(e, go(c, { send: true }))).ok, true); left.push(groundOf(c.world).fields[F.TILES].length); }
  assert.equal(left[0], left[1], 'a second and a third call find nothing more'); assert.ok(left[0] < 10, `${left[0]}`);
});
test('once somebody has reshaped that area, it holds the land that it lies on, and is named', async () => {
  const { c, e, wide } = await wideIn(); c.by.edit([{ op: 'set', node: wide, field: F.OUTLINE, value: [[-120_000, -60_000], [70_000, -60_000], [70_000, 60_000], [-120_000, 60_000]] }]);
  c.restart(); const said = await back(e, go(c, { send: true })); assert.deepEqual(said.land_stays?.under.map((n) => n.id), [wide], JSON.stringify(said));
});

// ---- whose a thing is: by the edits, not by the origin that a copy has too
/** The creator's own copy of the town's hut, set down in the old camp: `clone` keeps where the original came from. */
const copied = (c) => { const { id: _, ...n } = structuredClone(c.find('bigtown:hut')); return c.by.put({ ...n, pose: chairAt(c, 5, 5).pose }); };
const has = (c, id) => c.world.nodes.some((n) => n.id === id);
test('a creator\'s own copy of a thing of the town is theirs: undo and back leave it, and the town can come again beside it', async () => {
  for (const [way, wake] of [[undo, false], [back, true]]) {
    const { c, e, before } = await townIn(), id = copied(c); if (wake) c.restart();
    const a = await way(e, go(c, { send: true })); assert.deepEqual([a.ok, a.things_left, a.changed_that_should_not], [true, 0, []]); assert.ok(has(c, id)); assert.equal(c.world.nodes.length, before.nodes.length + 2, 'the copy, and the kind it is of');
    const again = await send(e, go(c, { landBytes: 300, anyway: true })); assert.equal(again.ok, true, JSON.stringify(again)); c.restart();
    const gone = await back(e, go(c, { send: true })); assert.deepEqual([gone.ok, gone.things_left, has(c, id)], [true, 0, true]);
  }
});
test('without the record the first made of two is the town\'s, also once it is gone', async () => {
  const { c, e } = await townIn(), id = copied(c); c.restart(); const a = await back(e, go(c, { send: true, records: inMemory() })); assert.deepEqual([a.ok, a.things_left, has(c, id)], [true, 0, true]); assert.match((await back(e, go(c, { records: inMemory() }))).not_known ?? '', /copied/);
});
test('send goes on into its own hut, not into the creator\'s copy of it, and an edit whose answer never came is known again', async () => {
  const c = client(small()), e = ext(); assert.equal((await send(e, go(c, { stop: () => !!c.find('bigtown:hut') }))).code, 'extend.stopped'); const own = c.find('bigtown:hut').id, id = copied(c);
  assert.equal((await send(e, go(c))).ok, true); const kids = (p) => c.world.nodes.filter((n) => n.parent === p).length; assert.deepEqual([kids(own), kids(id)], [1, 0]); assert.equal((await undo(e, go(c))).things_left, 0); assert.ok(has(c, id));
  // the hut came, its answer did not, and the tool was gone before it could look; the creator copies it, and the same command goes on
  const d = client(small()); let lost = false; const call = async (r) => { if (lost) throw new Error('gone'); const a = await d.call(r); if (r.op === 'edit' && !r.check && d.find('bigtown:hut')) { lost = true; throw new Error('gone'); } return a; };
  await assert.rejects(async () => { const a = await send(e, go(d, { call })); if (!a.ok) throw new Error(a.detail); }); const mine = d.find('bigtown:hut').id, theirs = copied(d);
  const on = await send(e, go(d)); assert.equal(on.ok, true, JSON.stringify(on)); assert.equal(d.world.nodes.filter((n) => plain(n.kind) === 'bigtown:hut').length, 2, 'the hut is not sent twice'); assert.ok(d.records.read('dusty').edits.every((x) => x.state === 'made')); d.restart();
  assert.equal((await back(e, go(d, { send: true }))).things_left, 0); assert.deepEqual([has(d, mine), has(d, theirs)], [false, true]);
});
test('what somebody moves or changes while the town still comes, or before it was whole, stays', async () => {
  const c = client(small()), e = ext(); let id = null; const said = await send(e, go(c, { after: () => { const b = c.find('eden:bed'); if (b && !id) { id = b.id; c.by.act(id, (n) => { n.parent = 'a-2'; n.pose = chairAt(c, 5, 5).pose; }); } } })); assert.equal(said.ok, true); c.restart();
  const a = await back(e, go(c, { send: true })); assert.deepEqual([a.ok, a.stays.map((s) => [s.id, s.why]), has(c, id)], [true, [[id, 'somebody moved it']], true]);
  for (const [change, why] of [[(n) => { n.pose = chairAt(c, 5, 5).pose; }, 'somebody moved it'], [(n) => { n.fields[F.TINT] = [1, 2, 3]; }, 'somebody changed it']]) {
    const d = client(small()); await send(e, go(d, { stop: () => !!d.find('bigtown:hut') })); const hut_ = d.find('bigtown:hut').id; d.by.act(hut_, change); d.restart();
    const cut = await back(e, go(d, { send: true })); assert.deepEqual([cut.ok, cut.stays.map((s) => [s.id, s.why]), has(d, hut_)], [true, [[hut_, why]], true]);
  }
});
test('what is put into a house a moment before it goes keeps the house, and is not taken with it', async () => {
  for (const [way, wake] of [[back, true], [undo, false]]) {
    const { c, e } = await townIn(); let id = null, held = null; if (wake) c.restart(); else { held = c.by.put(chairAt(c, 5, 5)); c.by.act(held, (n) => { n.parent = c.find('bigtown:hut').id; }); }
    // the undo leaves the hut for the chair in it; that gone, the tool takes the hut away itself, by an edit
    const call = async (r) => { if (held && r.op === 'kept') { const all = c.standing(); if (!all.some((x) => x.step?.startsWith('things'))) { held = null; } } if (r.op === 'edit' && !r.check && r.ops.some((o) => o.op === 'remove') && !id) id = c.by.put({ kind: 'eden:basket@1', parent: c.find('bigtown:hut').id }); return c.call(r); };
    const a = await way(e, go(c, { call, send: true })); if (id) { assert.ok(has(c, id), 'the basket'); assert.ok(a.stays.some((s) => s.kind === 'bigtown:hut' && s.with.some((w) => w.id === id)), JSON.stringify(a.stays)); } else assert.equal(wake, false);
  }
});
test('a client that can\'t say which look an edit was made of is asked first: nothing goes in or out', async () => {
  const c = client(small(), { looks: false }), e = ext(), n = () => c.world.nodes.length, was = n(); assert.deepEqual([(await send(e, go(c))).code, c.log.length, n()], ['extend.no-way-back', 0, was]);
  assert.equal((await send(e, go(c, { anyway: true }))).ok, true); const full = n(), sent = c.log.length;
  for (const [f, wake] of [[undo, false], [back, true]]) { if (wake) c.restart(); const a = await f(e, go(c, { send: true })); assert.deepEqual([a.ok, a.code, c.log.length, c.undos.length, n()], [false, 'extend.old-client', sent, 0, full]); }
  assert.deepEqual([(await back(e, go(c))).ok, n()], [true, full], 'what would go is said all the same');
});
test('a client that does not answer whether it can say so is no old one: nothing goes in or out, and it is asked again when it only was slow', async () => {
  const late = (c, most) => { let n = 0; return async (r) => (r.op === 'edit' && r.check && r.at === -1 && n++ < most ? { ok: false, code: 'daemon-not-answering' } : c.call(r)); };
  const c = client(small()), e = ext(), n = c.world.nodes.length; assert.deepEqual([(await send(e, go(c, { call: late(c, 9) }))).code, c.log.length, c.world.nodes.length], ['extend.no-answer', 0, n]);
  assert.equal((await send(e, go(c, { call: late(c, 2) }))).ok, true); const sent = c.log.length;
  for (const [f, wake] of [[undo, false], [back, true]]) { if (wake) c.restart(); const a = await f(e, go(c, { call: late(c, 9), send: true })); assert.deepEqual([a.ok, a.code, c.log.length, c.undos.length], [false, 'extend.no-answer', sent, 0]); }
});
test('an edit made of a look that the client has forgotten is made of a new one, at any moment of the way back', async () => {
  for (let k = 0; k < 7; k++) {
    const { c, e, before } = await townIn(); c.restart(); let n = 0; const call = (r) => c.call(r.op === 'edit' && !r.check && n++ === k ? { ...r, at: 1e9 } : r);
    const a = await back(e, go(c, { call, send: true })); assert.deepEqual([a.ok, a.edits, n], [true, 7, 8], `${k}: ${JSON.stringify(a)}`); asBefore(c, before);
  }
});
test('what came with edits that the world keeps no longer stays after an undo, which says so; back takes it out', async () => {
  for (const [n, what, land] of [[2, 'ground', false], [3, 'ground, kinds', false], [4, 'ground, kinds, land', true], [7, 'ground, kinds, land, backdrop', true], [9, 'ground, kinds, land, backdrop', true]]) {
    const { c, e, before } = await townIn(); c.forget(n); const a = await undo(e, go(c)); assert.deepEqual([a.ok, a.things_left, !!a.land_stays], [true, 0, land], JSON.stringify(a));
    assert.match(a.and, new RegExp(`^the world keeps \\d of its edits no longer \\(${what}\\), .*: back takes out`)); if (land) assert.deepEqual(a.land_stays.under, []);
    const b = await back(e, go(c, { send: true })); assert.deepEqual([b.ok, b.land_stays, b.and], [true, undefined, undefined], JSON.stringify(b)); asBefore(c, before);
  }
  const { c, e, before } = await townIn(), a = await undo(e, go(c)); assert.equal(a.and, undefined, 'all of it was kept'); asBefore(c, before);
});
test('a thing of the town that somebody has joined to their own stays with what it is joined to, whichever of them owns the link', async () => {
  for (const owner of [0, 1]) {
    const { c, e } = await townIn(); c.restart(); const hut_ = c.find('bigtown:hut'), id = c.by.put(chairAt(c, 5, 5)), ends = [id, hut_.id];
    c.world.nodes.find((n) => n.id === ends[owner]).links = [{ id: 'l-1', type: 'joint', ends, owner }];
    const a = await back(e, go(c, { send: true })); assert.deepEqual([a.ok, has(c, hut_.id), a.stays.find((s) => s.id === hut_.id)?.with.map((w) => w.id)], [true, true, [id]]);
  }
});
test('what somebody makes of the backdrop while the land comes, or a moment before its own edit, is theirs, there and on the way back', async () => {
  for (const late of [false, true]) {
    const c = client(small()), e = ext(), far_ = () => c.world.nodes.find((n) => plain(n.kind) === 'eden:far_land'), mine = hex('{"mine":1}'); let done = false;
    const theirs = () => { done = true; c.by.edit([{ op: 'set', node: far_().id, field: F.PARAMS, value: mine }]); };
    const call = async (r) => { if (late && !done && r.op === 'edit' && !r.check && r.ops[0].op === 'set' && r.ops[0].node === far_().id) theirs(); return c.call(r); };
    const a = await send(e, go(c, { call, after: (k, ops) => { if (!late && !done && ops[0].op === 'rows' && ops[0].field === F.TILES) theirs(); } })); assert.deepEqual([done, far_().fields[F.PARAMS]], [true, mine]);
    // a moment before: the edit is refused whole and says so; the same command goes on
    if (late) { assert.deepEqual([a.ok, a.code], [false, 'edit.stale']); const on = await send(e, go(c)); assert.deepEqual([on.ok, on.changed_that_should_not.map((d) => d.what)], [true, []], JSON.stringify(on)); }
    else assert.deepEqual([a.ok, a.changed_that_should_not.map((d) => d.what)], [true, [`field ${F.PARAMS}`]]);
    c.restart(); const b = await back(e, go(c, { send: true })); assert.deepEqual([b.ok, b.things_left, far_().fields[F.PARAMS]], [true, 0, mine]);
  }
});
test('an edit is written down before it is sent', async () => {
  const c = client(small()), e = ext(); let seen = 0; const call = async (r) => { if (r.op === 'edit' && !r.check) { const last = c.records.read('dusty').edits.at(-1); assert.deepEqual([last.step, last.state], [r.step, 'sent']); seen++; } return c.call(r); }; assert.equal((await send(e, go(c, { call }))).ok, true); assert.ok(seen > 3);
});
