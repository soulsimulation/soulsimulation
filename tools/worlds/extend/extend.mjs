#!/usr/bin/env node
// Gives a world that already runs the land, roads, places and vehicles that a larger template has round the same middle,
// through its creator's own client, as ordinary edits: nothing restarts, and what was there is not placed again.
//
//   node tools/worlds/extend/extend.mjs make --name <name> --from <export> --to <export> [--about <batch>] [--without <kind>/<kind>]... [--colours] --out <file>
//       what the larger template has that the smaller has not (extension.mjs says how), from the exports a creator wrote
//       (`god export`) of a throwaway world of each: v2/tools/dev/run.sh --facts <file>. `--without eden:cafe_terrace/
//       eden:chair` leaves out the chairs that stand in a terrace: a template may hold things that stand in each other,
//       and an edit may not place those (`edit.overlaps-thing`). `--colours`: also the colours of the larger one's ground;
//       a world's ground has one palette, so the old ground changes its look with it
//   node tools/worlds/extend/extend.mjs list <file> --home <the creator's home> --creator <c_...>
//       what would be sent to that creator's world, and what stands in its way; sends nothing
//   `send`, `undo` and `back --send` first name the world and say what they would do, and do it only once the world's name is
//   typed, or given with `--yes <world>`. Another name, or a world that did not come from the smaller template: nothing is sent.
//   node tools/worlds/extend/extend.mjs send <file> --home <home> --creator <c_...> [--yes <world>] [--anyway]
//       sends it, one edit after the other, and writes down beside <file> which edits were its own (record.mjs); then reads
//       the world again and says whether what was there is the same. Cut short, by Ctrl-C too, `send` goes on where it was.
//       `--anyway`: also where something stands in the way, or where no undo would reach it
//   node tools/worlds/extend/extend.mjs undo <file> --home <home> --creator <c_...> [--yes <world>]
//       takes its own edits back, each by its name, the land and its backdrop too, and no other edit: while the world has
//       not started again. First it says what somebody has changed, moved or put there since. That stays, with what holds
//       it and the land under it, and is named at the end; all the rest goes. It waits for a Soul in the way
//   node tools/worlds/extend/extend.mjs back <file> --home <home> --creator <c_...> [--send [--yes <world>]]
//       does the same after the world has started again, when no undo reaches those edits: the things, known by their
//       origins, then the land, backdrop, kinds, colours and looks, known by the record, each only while it is still
//       exactly what was sent. What somebody changed or put there stays here too, with the land under it, and is named.
//       Without the record, or in a world that can't take rows out of its ground yet, only the things go
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline/promises';
import { pathToFileURL } from 'node:url';
import { isMain } from '../../lib/is-main.mjs';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { F, THINGS_MOST, anyOf, arrived, bound, broughtBy, cameFrom, changesOf, compile, editsOf, groundOf, guard, heldIn, inTheWay, kindsFor, kindsToGo, laidBy, landed, landEdits, landOf, landToGo, looksFor, looksToGo, nameOf, onNewLand, overTheEdge, ownSeen, placedBy, plain, rowName, rowsOut, sealsOf, sealsSent, textOf, thingsOf, tilesOf, underWay } from './extension.mjs';
import { begun, inMemory, onDisk, runName } from './record.mjs';

/** A Soul in the way goes on, and the checker's line gets shorter; an edit refused for one is asked again so often, this long apart. */
const TRIES = 20, FEW = 3, WAIT_MS = 3000;
const SOUL_THERE = new Set(['edit.terrain-under-soul', 'edit.would-bury', 'edit.in-use', 'edit.would-cut-off', 'edit.body-stale', 'edit.body-support-changed', 'edit.checker-busy']);
/** The answer was late, or the world was away: `LATE_MS` after the client is with the world again the edit has been made whole, or it never will be. */
const NO_ANSWER = new Set(['act.timed-out', 'edit.unanswered', 'daemon-not-answering', 'world.restarting']), LATE_MS = 20_000;
/** What a world from before its ground was kept in blocks lets one edit make of the whole ground (`replica::edit::WRITTEN_MOST`). */
const IN_ONE = 16 << 20;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)), same = (a, b) => JSON.stringify(a) === JSON.stringify(b), no = (code, detail) => Object.assign(new Error(detail), { code });
/** Records of runs whose file nobody keeps. */
const UNKEPT = inMemory();

/** The library's kinds: plain name -> entry, from this checkout. */
export function libraryKinds(dir = join(REPO_ROOT, 'content/kinds')) {
  const out = new Map();
  for (const f of readdirSync(dir, { recursive: true })) if (String(f).endsWith('.json')) { const e = JSON.parse(readFileSync(join(dir, String(f)), 'utf8')); if (typeof e?.kind === 'string') out.set(plain(e.kind), e); }
  return out;
}

/** The running world as its creator's client has it now; one that has only just connected has no copy yet. */
export async function exported(call) {
  const dir = mkdtempSync(join(tmpdir(), 'extend-')), file = join(dir, 'world.json');
  try {
    let a; for (let tries = 1; !(a = await call({ op: 'export', file })).ok && a.code === 'edit.no-copy' && tries < TRIES; tries++) await sleep(WAIT_MS);
    if (!a.ok) throw Object.assign(new Error(a.detail ?? 'no export'), { code: a.code });
    return JSON.parse(readFileSync(file, 'utf8'));
  } finally { rmSync(dir, { recursive: true, force: true }); }
}

/** The kinds the running world pins, as its creator's client names them (two revisions of one with a piece of their hash) -> what each admits as children. */
export async function pinnedBy(call) { const a = await call({ op: 'describe' }); if (!a.ok) throw Object.assign(new Error(a.detail ?? 'no describe'), { code: a.code }); return new Map(Object.entries(a.kinds).map(([k, v]) => [k, v.admits])); }

/** Whether this is the world that is meant: `yes` is its name as somebody typed it, null while nobody has. */
export function meant(live, yes) {
  if (yes === live.world) return null;
  return yes === null ? { ok: false, code: 'extend.say-the-world', sent: false, world: live.world, detail: `this is the world ${live.world}; nothing was sent. To go on: --yes ${live.world}` } : { ok: false, code: 'extend.other-world', sent: false, world: live.world, detail: `this is the world ${live.world}, not ${yes}: nothing was sent` };
}

/** Every edit that the world keeps for its creator's undo, the undone ones first, then the newest first: `[{ first, state, build, step }]`. A client that
 *  can't ask this knows no undo by name either, and would take one for a plain undo: nothing here undoes anything before this has answered. */
export async function keptBy(call, waitMs = WAIT_MS) {
  const all = new Map(); let before;
  for (;;) {
    let a; for (let tries = 1; !(a = await call({ op: 'kept', ...(before === undefined ? {} : { before }) })).ok; tries++) {
      if (a.code === 'unknown-op' || a.code === 'kept.cannot-say') throw no('extend.old-client', 'this creator\'s client or world can\'t say which edits it keeps for an undo: both need a later release');
      if (tries === TRIES) throw no(a.code, a.detail ?? a.code);
      await sleep(waitMs);
    }
    for (const e of a.edits) all.set(e.first, e);
    const last = a.edits.at(-1); if (!a.older || !last || last.first === before) return [...all.values()];
    before = last.first;
  }
}
/** Whether the world can be told which edit an undo means: asked for one that no edit is. */
async function undoesByName(call, waitMs) {
  try { await keptBy(call, waitMs); } catch (e) { if (e.code === 'extend.old-client') return false; throw e; }
  return (await call({ op: 'undo', of: 0 })).code !== 'undo.cannot-name';
}
/** Null when the client can say which look at the world an edit was made of (`at`), else why nothing goes. One from before drops the word without a sign, and what somebody puts into a house in the
 *  moment before it goes would go with it. Asked by the check of an edit of nothing, made of a look there never was: a client that knows the word refuses it by itself. */
async function cantSayWhichLook(call, waitMs) {
  for (let k = 0; k < 3; k++) { if (k) await sleep(waitMs); const { code } = await call({ op: 'edit', check: true, at: -1, ops: [] }); if (!NO_ANSWER.has(code)) return code === 'edit.at-unknown' ? null : OLD_LOOK; }
  return NO_LOOK;
}
const NO_LOOK = ['extend.no-answer', 'this creator\'s client did not say whether it can tell the world which look at it an edit was made of; nothing is sent, ask again'];
const OLD_LOOK = ['extend.old-client', 'this creator\'s client can\'t tell the world which look at it an edit was made of, so what somebody puts into a house just before it goes would go with it: update the client. Nothing is taken away'];
/** Waits until the creator's client is with the world again, and then for what it held back meanwhile: it sends that on when it is. */
async function settled(call, lateMs, waitMs) {
  for (let tries = 1; tries < TRIES && !(await call({ op: 'status' })).connected; tries++) await sleep(waitMs);
  await sleep(lateMs);
}
/** Edits of `rows` that tell a ground in blocks from one in one piece of `had` bytes, each a list of rows, or null: the second write of a field in one
 *  edit counts the whole field in any world, the first only where the field is in one piece. So together they are under `IN_ONE` in blocks, and over it in one. */
export function probeOf(rows, had, size) {
  const spare = 64 << 10; // what the sizes reckoned here may be off by
  for (let first = 1; first < rows.length; first++) {
    const ops = [rows.slice(0, first)]; let sum = ops[0].reduce((n, r) => n + size(r), 0), whole = had + sum;
    for (let k = first; ; k++) {
      if (sum + spare > IN_ONE) break;
      if (sum + had - spare > IN_ONE) return ops;
      if (k === rows.length) break;
      ops.push([rows[k]]); whole += size(rows[k]); sum += whole;
    }
  }
  return null;
}
/** Why this world's ground can't take the new land, or null. A world from before the ground was kept in blocks holds it as one value, which no edit
 *  makes larger than 16 MiB: half of the land would go in. Only the world knows which it is, not the client's copy: it is asked to check an edit, and makes none. */
export async function groundRefuses(live, plan, call, waitMs = WAIT_MS) {
  const size = (r) => (r[2].hex.length + r[3].hex.length) / 2 + 16, sum = (rows) => rows.reduce((n, r) => n + size(r), 0), old = groundOf(live).fields[F.TILES], is = new Set(old.map(([x, z]) => `${x},${z}`));
  const rows = plan.land.rows.filter(([x, z]) => !is.has(`${x},${z}`)), had = sum(old), all = had + sum(rows);
  if (all < IN_ONE || had > IN_ONE) return null; // one piece takes it all; or it is larger than one may be
  const probe = probeOf(rows, had, size); if (!probe) return null;
  let a; for (let tries = 1; ; tries++) {
    a = await call({ op: 'edit', check: true, ops: probe.map((r) => ({ op: 'rows', node: plan.ground, field: F.TILES, rows: r })) });
    if (a.ok || tries === TRIES || !(SOUL_THERE.has(a.code) || NO_ANSWER.has(a.code))) break;
    await sleep(waitMs);
  }
  if (a.ok) return null;
  return a.code === 'edit.too-large' ? { code: 'extend.ground-in-one', detail: `this world keeps its ground in one piece, which may be 16 MiB; with the new land it would be ${Math.ceil(all / (1 << 20))} MiB. It has to be put into blocks first, by a step of its own. Nothing was sent` }
    : { code: a.code, detail: `asked whether its ground can take the new land, the world said: ${a.detail ?? a.code}. Nothing was sent` };
}

/** How many edits a plan takes, counted as `send` makes them. */
export function countOf(ext, live, plan, importOf) {
  const { file, target } = thingsOf(ext, live, plan.land.lift, plan.names), own = (is) => plan.changes.some((c) => (c.id === plan.ground) === is);
  return (plan.looks.length || own(true) ? 1 : 0) + (plan.defines.length ? 1 : 0) + plan.edits.length + (own(false) ? 1 : 0) + editsOf(importOf(file, target), ext.goes).length;
}

/** What would be sent, before anything is: the kinds the world lacks, the land, the old things that change, how many new ones, what is in the way. */
export function planOf(ext, live, pinned, library, core = null, landBytes = undefined) {
  cameFrom(ext, live);
  const { names, defines } = kindsFor(ext, pinned, library), land = landOf(ext, live, core), ground = groundOf(live).id, { changes, kept } = changesOf(ext, live), edits = landEdits(ground, land.rows, landBytes), there = broughtBy(ext, live), looks = looksFor(ext, live);
  return { ground, names, defines, land, edits, looks, changes, kept, there, inTheWay: inTheWay(ext, live, library), tops: ext.nodes.filter((n) => n.parent === 'ground') };
}
const list = (plan, ext) => ({
  extension: ext.name, kinds_of_its_own: plan.defines.map((d) => d.kind), land: { reaches_m: plan.land.box.map((v) => v * plan.land.tileM), was_m: plan.land.was.map((v) => v * plan.land.tileM), new_tiles: plan.land.rows.length, edits: plan.edits.length },
  ...(plan.looks.length ? { looks_of_its_own: plan.looks.map(([ref]) => textOf(ref)) } : {}), changes: plan.changes.map(({ id, kind, field }) => ({ id, kind, field })), ...(Object.keys(ext.left_out ?? {}).length ? { left_out: ext.left_out } : {}), ...(plan.kept.length ? { left_as_somebody_made_them: plan.kept } : {}),
  brings: { things: ext.nodes.length, on_the_ground: Object.fromEntries(Object.entries(Object.groupBy(plan.tops, (n) => n.kind)).map(([k, v]) => [k, v.length])) },
  ...(plan.there.length ? { already_there: plan.there.length } : {}), in_the_way: plan.inTheWay,
});

/** The record that a `send` goes on from: one of which something is still in `live`. */
const goesOn = (rec, ext, live) => (rec && anyOf(ext, live, rec) ? rec : null);

/** Sends `ext` into the world behind `call` (one request of the creator's daemon). `importOf` is its client's; `after(k, ops, answer)` sees each edit;
 *  `records` (record.mjs) keeps which edits were its own; once `stop()` says so no further edit is sent. */
export async function send(ext, { call, importOf, yes = null, library = libraryKinds(), anyway = false, after = () => {}, records = UNKEPT, stop = () => false, lateMs = LATE_MS, waitMs = WAIT_MS, landBytes }) {
  const all = await exported(call), known = records.read(all.world), live = ownSeen(ext, all, known);
  const was = goesOn(known, ext, live), plan = planOf(ext, live, await pinnedBy(call), library, was?.core ?? null, landBytes), not = (code, detail, more = {}) => ({ ok: false, code, detail, ...more });
  const on = was && !was.whole && !was.taken_back, path = records.path(live.world), where = path ? { record: path } : {};
  if (plan.there.length && !on) return not('extend.there', `${plan.there.length} things of ${ext.name} are in this world: take them back first (undo, or back)`);
  const cant = await groundRefuses(live, plan, call, waitMs); if (cant) return not(cant.code, cant.detail, { world: live.world });
  const other = meant(live, yes); if (other) return { ...other, extension: ext.name, ...(on ? { goes_on: `${was.edits.length} edits of it were sent before` } : {}), edits: countOf(ext, live, plan, importOf), brings: ext.nodes.length, on_the_ground: plan.tops.length, changes: plan.changes.map((c) => c.kind), in_the_way: plan.inTheWay.length };
  if (plan.inTheWay.length && !anyway) return not('extend.in-the-way', `${plan.inTheWay.length} things stand where it would build: move them, or --anyway`, { in_the_way: plan.inTheWay });
  const blind = anyway ? null : await cantSayWhichLook(call, waitMs); if (blind === NO_LOOK) return not(...NO_LOOK);
  if (!anyway && (blind || !await undoesByName(call, waitMs))) return not('extend.no-way-back', 'this creator\'s client or world can\'t name the edit an undo means, or which look at the world an edit was made of, so taking this back could take what is somebody\'s own: both need a later release, or --anyway');
  const had = { world: live.world, extension: ext.name, ground: plan.ground, core: plan.land.was, looks: (groundOf(live).fields[F.LOOKS] ?? []).map(([ref]) => textOf(ref)), had: live.nodes.map((n) => n.id), over: overTheEdge(live, plan.land.was, library), old: plan.changes.map(({ id, kind, field, from, to }) => ({ id, kind, field, from, to })) };
  const rec = was ? { ...was, run: runName(), whole: false, taken_back: null, old: [...was.old, ...had.old.filter((c) => !was.old.some((o) => o.id === c.id && o.field === c.field))], copies: [...new Set([...(was.copies ?? []), ...(live.copies ?? [])])] } : begun(had);
  const seen = async () => ownSeen(ext, await exported(call), rec);
  const lists = { ground: plan.ground, tiles: new Set(tilesOf(groundOf(live)).at.keys()), looks: groundOf(live).fields[F.LOOKS] === undefined ? null : new Set(had.looks), changes: plan.changes, made: new Set(plan.there.map((n) => n.id)) };
  const { file, target } = thingsOf(ext, live, plan.land.lift, plan.names), tilesIn = (ops) => ops.flatMap((o) => (o.op === 'rows' && o.field === F.TILES ? o.rows.map(([x, z]) => `${x},${z}`) : []));
  /** An edit is made: which things came of it, and how each was sent. */
  const made = (e, ops, names) => { e.state = 'made'; e.made = Object.values(names); for (const id of e.made) lists.made.add(id); rec.seals = { ...rec.seals, ...sealsSent(ext, file, ops, names) }; records.write(rec); };
  let k = 0, n = rec.edits.length;
  const one = async (ops, what, at) => {
    if (on) { // what an earlier run sent does not go a second time
      const here = landed(ops, live); if (here === null) throw no('extend.part-there', `a part of what was sent before was changed or taken away since (${what}): undo, then send again`);
      // one whose answer never came is known by now: it was made, or it never was
      const open = rec.edits.find((e) => e.state === 'sent' && same(e.placed, placedBy(ops)) && same(e.tiles, tilesIn(ops)));
      if (open && here === 'none') rec.edits.splice(rec.edits.indexOf(open), 1); else if (open) made(open, ops, here);
      if (here !== 'none') return { names: here };
    }
    if (stop()) throw no('extend.stopped', `stopped; the ${k} edits sent stand: send goes on from here, undo takes them back`);
    guard(ops, lists);
    const step = `${what}-${++n}-${rec.run}`, mine = { step, state: 'sent', placed: placedBy(ops), made: [], laid: laidBy(ops), tiles: tilesIn(ops) };
    const done = async (a, tries) => { made(mine, ops, a.names ?? {}); await after(++k, ops, a, tries); return a; };
    rec.edits.push(mine); records.write(rec);
    for (let tries = 1; ; tries++) {
      const a = await call({ op: 'edit', ops, build: ext.name, step, ...(at === undefined || tries > 1 ? {} : { at }) });
      if (a.ok) return done(a, tries);
      // no answer in time says nothing of what became of it: the world is read, and what has arrived is not sent again
      if (NO_ANSWER.has(a.code)) {
        await settled(call, lateMs, waitMs); const names = landed(ops, await seen());
        if (names && names !== 'none') return done({ ok: true, names, late: true }, tries);
        if (names === 'none' && tries < TRIES) continue;
      }
      // the copy it was planned on was behind by the edit before it; a change of an old thing only while that is as it was
      const to = ops.filter((o) => o.op === 'set' && typeof o.node !== 'number'), behind = a.code === 'edit.stale' && (!to.length || ((c) => to.every((o) => c.some((x) => x.id === o.node && x.field === o.field)))(changesOf(ext, await seen()).changes));
      if (!(behind || SOUL_THERE.has(a.code)) || tries === TRIES) {
        // an edit is made whole or not at all: what stands after giving up are the edits before it
        if (!NO_ANSWER.has(a.code)) { rec.edits.pop(); records.write(rec); }
        throw no(a.code, `edit ${k + 1} (${step}): ${a.detail ?? a.code}; given up after ${tries} ${tries > 1 ? 'tries' : 'try'}, the ${k} edits before it stand`);
      }
      await sleep(waitMs);
    }
  };
  const sets = (own) => plan.changes.filter((c) => (c.id === plan.ground) === own).map((c) => ({ op: 'set', node: c.id, field: c.field, value: c.to }));
  try {
    // the ground's looks and colours first: a palette this world's version has not is refused before anything stands
    // rows go into a field that is there: a ground that has no looks yet gets the field itself
    const looks = groundOf(live).fields[F.LOOKS] === undefined ? { op: 'set', node: plan.ground, field: F.LOOKS, value: plan.looks } : { op: 'rows', node: plan.ground, field: F.LOOKS, rows: plan.looks };
    const first = [...(plan.looks.length ? [looks] : []), ...sets(true)]; if (first.length) await one(first, 'ground');
    if (plan.defines.length) await one(plan.defines.map((entry, i) => ({ op: 'define', name: i + 1, entry: JSON.stringify(entry) })), 'kinds');
    for (const ops of plan.edits) await one(ops, 'land');
    if (sets(false).length) { // the land took minutes: what somebody has made of the backdrop meanwhile stays theirs
      const w = await seen(), { changes } = changesOf(ext, w), is = (o) => changes.some((c) => c.id === o.node && c.field === o.field) || same(w.nodes.find((n) => n.id === o.node)?.fields[o.field], o.value), ops = sets(false).filter(is);
      if (ops.length < sets(false).length) { rec.old = rec.old.filter((c) => c.id === plan.ground || ops.some((o) => o.node === c.id && o.field === c.field)); plan.changes = plan.changes.filter((c) => c.id === plan.ground || ops.some((o) => o.node === c.id && o.field === c.field)); records.write(rec); }
      if (ops.length) await one(ops, 'backdrop', w.at);
    }
    const ids = new Map();
    for (const some of editsOf(importOf(file, target), ext.goes)) {
      const { names, ops } = bound(some, ids), a = await one(ops, 'things');
      for (const [own, n] of names) { const id = a.names?.[n]; if (!id) throw no('extend.unplaced', `the world gave no id for ${own}`); ids.set(own, id); }
    }
  } catch (e) { return not(e.code ?? 'extend.failed', e.message, { edits: k, take_back: 'undo', ...where }); }
  const { now, ...said } = await result(ext, live, plan, seen, waitMs);
  // what it is called can be read only now; what somebody has changed or moved meanwhile keeps the seal it was sent with
  for (const [id, seal] of Object.entries(sealsOf(ext, now))) if (same(rec.seals[id], seal.slice(0, 2))) rec.seals[id] = seal;
  rec.whole = true; records.write(rec);
  return { ok: true, world: live.world, extension: ext.name, edits: k, things: lists.made.size, ...where, ...said };
}
async function result(ext, live, plan, seen, waitMs) {
  let now = await seen(); // a course is laid a moment after what it leads by
  for (let tries = 1; underWay(ext, now).stand.length && tries < 5; tries++) { await sleep(waitMs); now = await seen(); }
  const { differ, ...rest } = unchanged(live, now, plan.changes), a = arrived(ext, now, { lift: plan.land.lift, names: plan.names });
  return { ...rest, changed_that_should_not: differ, new: a, on_the_way: underWay(ext, now), now };
}

/** The world's light, date and weather, which go on while anything else is done (`v2/crates/replica/src/sky.rs`). */
const SKY = [70, 79];
/** What was there before and what is there now: how many nodes are the same in every field (the sky of the whole world left out), and those that are not. */
export function unchanged(before, after, changes = []) {
  const now = new Map(after.nodes.map((n) => [n.id, n])), differ = [], listed = new Set(changes.map((c) => c.id));
  const rows = (n, f) => new Map((n.fields[f] ?? []).map((r) => [JSON.stringify(f === F.TILES ? r.slice(0, 2) : r[0]), JSON.stringify(r)])), kept = new Map([[F.TILES, 'its old tiles'], [F.LOOKS, 'its old definitions']]);
  let same = 0;
  for (const n of before.nodes) {
    const m = now.get(n.id);
    if (!m) { differ.push({ id: n.id, kind: plain(n.kind), what: 'gone' }); continue; }
    const what = ['kind', 'parent', 'pose', 'links'].filter((k) => JSON.stringify(n[k]) !== JSON.stringify(m[k]));
    for (const f of new Set([...Object.keys(n.fields), ...Object.keys(m.fields)])) {
      if (listed.has(n.id) && changes.some((c) => c.id === n.id && String(c.field) === f)) continue;
      if (n.parent === null && Number(f) >= SKY[0] && Number(f) <= SKY[1]) continue;
      if (kept.has(Number(f))) { const a = rows(n, Number(f)), b = rows(m, Number(f)); if ([...a].some(([k, v]) => b.get(k) !== v)) what.push(kept.get(Number(f))); continue; }
      if (JSON.stringify(n.fields[f]) !== JSON.stringify(m.fields[f])) what.push(`field ${f}`);
    }
    if (what.length) differ.push({ id: n.id, kind: plain(n.kind), what: what.join(', ') }); else same++;
  }
  return { was_there: before.nodes.length, the_same: same, differ };
}

/** The things of `free` that go, the tops of them: each with all that is in it. */
const topsOf = (free) => { const ids = new Set(free.map((n) => n.id)); return free.filter((n) => !ids.has(n.parent)); };
/** Edits of the way back, one after the other: `one(what, ops)` sends one until it is answered and gives null, or its last refusal `{ code, detail }`. `ops(world)` makes
 *  it of the world as it is, anew for each asking, and gives none when there is nothing left to do: so one whose answer never came is not made twice. The world is told
 *  which export it was made of (`at`), and refuses it (`edit.stale`) where somebody has changed what it touches or put something into it since, by a moment too. */
function waysBack(ext, { call, seen, after, stop, waitMs, lateMs, k = 0 }) {
  const run = runName(), said = { edits: 0 };
  said.one = async (what, ops, world = null) => {
    for (let tries = 1, live = world; ; tries++) {
      if (stop()) return { code: 'extend.stopped', detail: 'stopped; back goes on from here' };
      const w = live ?? await seen(), now = ops(w); if (!now.length) return null;
      const a = await call({ op: 'edit', ops: now, at: w.at, build: `${ext.name}-back`, step: `${what}-${said.edits + 1}-${run}` }); live = null;
      if (a.ok) { await after(k + ++said.edits, null, a, tries); return null; }
      if (NO_ANSWER.has(a.code)) { await settled(call, lateMs, waitMs); if (!ops(await seen()).length) { await after(k + ++said.edits, null, a, tries); return null; } }
      // `edit.stale` also for a train whose rails went in the edit before: it has just changed its course
      if (!(SOUL_THERE.has(a.code) || NO_ANSWER.has(a.code) || ['edit.stale', 'edit.at-unknown'].includes(a.code)) || tries === TRIES) return { code: a.code, detail: a.detail ?? a.code };
      await sleep(waitMs);
    }
  };
  return said;
}
/** Removes what `goes(world)` says, THINGS_MOST tops an edit: null, or the refusal that ended it. The world is read again for each: somebody may have put something down there meanwhile. */
async function takeAway(way, goes) {
  for (let before = -1; before < way.edits;) { before = way.edits; const bad = await way.one('back', (w) => topsOf(goes(w)).slice(0, THINGS_MOST).map((n) => ({ op: 'remove', node: n.id }))); if (bad) return bad; }
  return null;
}
/** `live` without what the extension brought, its ground no larger than it was: what was there before, and what somebody else has put there since. */
function withoutIt(ext, live, rec) {
  const mine = new Set(broughtBy(ext, live).map((n) => n.id)), g = groundOf(live), own = new Set((ext.looks ?? []).map(([ref]) => textOf(ref)).filter((ref) => !rec.looks.includes(ref))), kind = `${ext.name.replaceAll('-', '')}:`;
  const [x0, z0, x1, z1] = rec.core, fields = { ...g.fields, [F.TILES]: g.fields[F.TILES].filter(([x, z]) => x >= x0 && x < x1 && z >= z0 && z < z1), ...(g.fields[F.LOOKS] ? { [F.LOOKS]: g.fields[F.LOOKS].filter(([ref]) => !own.has(textOf(ref))) } : {}) };
  return { nodes: live.nodes.filter((n) => !mine.has(n.id) && !(plain(n.kind) === 'souls:kind' && plain(textOf(n.fields[1]) ?? '').startsWith(kind))).map((n) => (n.id === g.id ? { ...n, fields } : n)) };
}

/** Takes back the edits that the record of this world holds, each by its name, the things first and the land last. What somebody has changed, moved, put
 *  there or built since stays, with what holds it and the land it stands on, and is named; no other edit is ever undone. */
export async function undo(ext, { call, yes = null, library = libraryKinds(), after = () => {}, records = UNKEPT, stop = () => false, lateMs = LATE_MS, waitMs = WAIT_MS }) {
  const all = await exported(call), not = (code, detail, more = {}) => ({ ok: false, code, detail, ...more }), rec = records.read(all.world), path = records.path(all.world), live = ownSeen(ext, all, rec), seen = async () => ownSeen(ext, await exported(call), rec); cameFrom(ext, live);
  if (!rec) return not('extend.no-record', `what send did in ${live.world} is not written down${path ? ` at ${path}` : ''}: without it an undo could take somebody's own edit, so nothing is undone. back takes the things away`);
  const mine = new Map(rec.edits.map((e) => [e.step, e])), read = async () => (await keptBy(call, waitMs)).filter((e) => e.build === ext.name && mine.has(e.step));
  let kept = await read(); const todo = kept.filter((e) => e.state !== 'undone'), known = new Set(kept.map((e) => e.step)), unkept = rec.edits.filter((e) => e.state !== 'undone' && !known.has(e.step));
  const there = broughtBy(ext, live), had = new Set(rec.had), own = (w) => { const ids = new Set(broughtBy(ext, w).map((n) => n.id)); return (n) => ids.has(n.id); }, mineNow = own(live);
  const since = { stays_since_somebody_changed_it: heldIn(ext, live, rec.seals).stays, others_on_the_new_land: onNewLand(live, rec.core, library, had, rec.over).filter((n) => !mineNow(n)).map(({ tiles, ...n }) => n) };
  if (!todo.length) return there.length ? not('undo.before-start', `the world has started again since ${ext.name} came, or keeps none of its edits any more: back takes it out`) : not('extend.not-there', `nothing of ${ext.name} is left to take back in this world`);
  const blind = await cantSayWhichLook(call, waitMs); if (blind) return not(...blind);
  const other = meant(live, yes); if (other) return { ...other, extension: ext.name, takes_back: { edits: todo.length, things: there.length, and_its: 'land, looks, kinds and backdrop' }, ...since, ...(unkept.length ? { from_before_the_world_started_again: unkept.length } : {}) };
  let edits = 0, over = null; const waits = [], refused = [], said = new Map();
  /** One edit by its name, asked `most` times: the answer once it is taken back, the last refusal, or null when nothing further can be (`over`). */
  const turn = async ({ step }, most) => {
    for (let tries = 1; ; tries++) {
      if (stop()) { over = { code: 'extend.stopped', detail: 'stopped; undo goes on from here' }; return null; }
      const e = kept.find((x) => x.step === step && x.state !== 'undone'), done = async (a) => { mine.get(step).state = 'undone'; records.write(rec); for (const s of a.stays ?? []) said.set(s.thing, s.why); await after(++edits, null, a, tries); return { ...a, ok: true }; };
      if (!e && kept.some((x) => x.step === step)) return done({ late: true });
      if (!e) { over = { code: 'undo.before-start', detail: 'the world has started again meanwhile and keeps none of the edits before: back takes the rest out' }; return null; }
      const a = await call({ op: 'undo', of: e.first });
      // where all of it stays the world does not undo it, and it can be asked once more when what holds it is gone
      if (a.ok && a.stays?.length) { kept = await read(); if (kept.some((x) => x.first === e.first && x.state !== 'undone')) { for (const s of a.stays) said.set(s.thing, s.why); return { ...a, held: true }; } }
      if (a.ok) return done(a);
      if (a.code === 'undo.cannot-name') { over = { code: a.code, detail: 'this world can\'t be told which edit an undo means: it needs a later release' }; return null; }
      if (NO_ANSWER.has(a.code)) await settled(call, lateMs, waitMs);
      const unsure = NO_ANSWER.has(a.code) || ['undo.not-kept', 'undo.nothing', 'undo.before-start'].includes(a.code);
      if (unsure) { kept = await read(); if (tries < TRIES) continue; }
      if (!(SOUL_THERE.has(a.code) || a.code === 'edit.stale') || tries >= most) return { ok: false, step, code: a.code, detail: a.detail ?? a.code, ...(a.changed?.names ? { souls: a.changed.names } : {}) };
      await sleep(waitMs);
    }
  };
  const of = (what) => todo.filter((e) => e.step.startsWith(`${what}-`));
  let full = [];
  for (const e of of('things')) { if (over) break; const a = await turn(e, FEW); if (a?.held) full.push(e); else if (a && !a.ok) waits.push(e); }
  // somebody sat in one, or walked by: the others went first, and now it is waited for
  for (const e of waits) { if (over) break; const a = await turn(e, TRIES); if (a?.held) full.push(e); else if (a && !a.ok) refused.push(a); }
  // a house stays while a chair of it is still sat in: asked again as long as that takes one more away
  full.sort((a, b) => todo.indexOf(a) - todo.indexOf(b));
  for (let before = Infinity; !over && full.length && full.length < before;) { before = full.length; const still = []; for (const e of full) { if (over) break; const a = await turn(e, TRIES); if (a?.held) still.push(e); else if (a && !a.ok) refused.push(a); } full = still; }
  // what an edit left that is empty by now, and what came before the world's last start, is in no undo
  if (!refused.length && (!over || over.code === 'undo.before-start')) {
    const way = waysBack(ext, { call, seen, after, stop, waitMs, lateMs, k: edits }), bad = await takeAway(way, (w) => heldIn(ext, w, rec.seals).free.filter((n) => said.get(n.id) !== 'changed')); edits += way.edits; if (bad) refused.push(bad);
  }
  // the land, the last that was laid first: down to the first piece that something stands on, which stays with all within it
  let now = await seen(), left = broughtBy(ext, now); const on = onNewLand(now, rec.core, library, had, rec.over), held = new Set(on.flatMap((n) => n.tiles)), pieces = of('land'), first = pieces.findIndex((e) => mine.get(e.step).tiles.some((t) => held.has(t)));
  let bare = !over && !refused.length;
  for (const e of bare ? pieces.slice(0, first < 0 ? pieces.length : first) : []) { const a = await turn(e, TRIES); if (a && !a.ok) refused.push(a); if (!a?.ok || a.stays?.some((s) => s.thing === rec.ground)) { bare = false; break; } }
  bare &&= first < 0 && !unkept.some((e) => e.step.startsWith('land-'));
  // the colours came with the looks, in one edit: it stays while anybody's thing is drawn by one of them
  const looks = new Set((ext.looks ?? []).map(([ref]) => textOf(ref)).filter((ref) => !rec.looks.includes(ref))), drawnBy = (w) => w.nodes.filter((n) => n.fields?.[F.DEF] && looks.has(textOf(n.fields[F.DEF])));
  const users = bare && !left.length ? drawnBy(await seen()) : [];
  for (const e of bare && !left.length ? ['backdrop', 'kinds', ...(users.length ? [] : ['ground'])].flatMap(of) : []) { if (over) break; const a = await turn(e, TRIES); if (a && !a.ok) refused.push(a); }
  now = await seen(); left = broughtBy(ext, now); const why = new Map(heldIn(ext, now, rec.seals).stays.map((x) => [x.id, x]));
  const stays = left.map((n) => why.get(n.id) ?? { id: n.id, kind: plain(n.kind), ...nameOf(now, n), why: said.get(n.id) === 'changed' ? 'somebody changed it' : said.get(n.id) ?? (refused.length ? 'an undo was refused' : 'no undo reaches it') });
  const beyond = tilesOf(groundOf(now)).at.size - withoutIt(ext, now, rec).nodes.find((n) => n.id === rec.ground).fields[F.TILES].length;
  const old = rec.old.filter((c) => JSON.stringify(now.nodes.find((n) => n.id === c.id)?.fields[c.field] ?? null) !== JSON.stringify(c.from)).map(({ id, kind, field }) => ({ id, kind, field }));
  if (!over && !refused.length) { rec.taken_back = new Date().toISOString(); records.write(rec); }
  // the things of an edit that is no longer kept went by an edit of their own
  const lost = unkept.filter((e) => left.length || !e.step.startsWith('things-'));
  const { was_there, the_same, differ } = unchanged(withoutIt(ext, live, rec), withoutIt(ext, now, rec), rec.old), bad = over ?? refused[0];
  return { ...(bad ? { ok: false, code: bad.code, detail: `${bad.detail}; ${edits} edits are taken back and ${left.length} things of ${ext.name} still stand` } : { ok: true }), world: live.world, edits, things_left: left.length,
    ...(left.length ? { stays } : {}), ...(beyond ? { land_stays: { tiles: beyond, under: on.map(({ tiles, ...n }) => n) } } : {}), ...(users.length ? { looks_stay: users.map((n) => ({ id: n.id, kind: plain(n.kind), ...nameOf(now, n) })) } : {}), ...(old.length ? { not_as_it_was: old } : {}), ...(refused.length ? { refused } : {}),
    ...(lost.length ? { and: `the world keeps ${lost.length} of its edits no longer (${[...new Set(lost.map((e) => e.step.split('-')[0]))].join(', ')}), so no undo reaches them: back takes out what is left of them` } : {}), was_there, the_same, changed_that_should_not: differ };
}

/** Whether this creator's client and then the world know how to take rows out of a field: each checks it for one tile, and nothing is changed. Null when the world gives no answer. */
async function takesRowsOut(call, live) {
  const ground = groundOf(live), r = ground.fields[F.TILES]?.[0]; if (!r) return false;
  const ops = [rowsOut(ground.id, F.TILES, [r])]; if ((await call({ op: 'check', ops })).code === 'edit.batch') return false;
  for (let k = 0; k < 3; k++) { const a = await call({ op: 'edit', check: true, ops }); if (!NO_ANSWER.has(a.code)) return !['edit.batch', 'edit.check-unavailable', 'edit.cannot-take-out'].includes(a.code); }
  return null;
}

/** Takes `ext` out of the world again once undo no longer reaches its edits: its things by their origins, the rest by the record of this world, in the order
 *  that `undo` keeps and by its rule. What somebody changed or put there stays, with the land it stands on, and is named. */
export async function back(ext, { call, yes = null, library = libraryKinds(), send: sending = false, after = () => {}, records = UNKEPT, stop = () => false, lateMs = LATE_MS, waitMs = WAIT_MS }) {
  const all = await exported(call), rec = records.read(all.world), live = ownSeen(ext, all, rec), seen = async () => ownSeen(ext, await exported(call), rec ?? { copies: live.copies }); cameFrom(ext, live);
  const mine = broughtBy(ext, live), { free, stays } = heldIn(ext, live, rec?.seals), tops = topsOf(free), taken = new Set(free.map((n) => n.id));
  const can = !!rec && await takesRowsOut(call, live), then = { ...live, nodes: live.nodes.filter((n) => !taken.has(n.id)) }, land = can ? landToGo(then, rec, library) : null;
  const own = (w, ground) => rec.old.filter((c) => (c.id === rec.ground) === ground && c.from !== null && c.to !== undefined && JSON.stringify(w.nodes.find((n) => n.id === c.id)?.fields[c.field]) === JSON.stringify(c.to));
  const rest = rec ? { ...(land?.stays ? { land_stays: land.stays } : {}), ...(land?.edge ? { edge_stays: land.edge } : {}), and: can ? 'the land that nothing stands on; when all of it goes, the backdrop, kinds, colours and looks too' : 'the land, its colours and its backdrop stay: this creator\'s client or world can\'t take rows out of the ground yet, both need a later release' } : { and: 'the land, its colours and its backdrop stay: what was laid is not written down' };
  const said = { world: live.world, extension: ext.name, takes_away: tops.length, with_what_is_in_them: free.length, ...(land ? { takes_land: land.pieces.reduce((n, p) => n + p.rows.length, 0) } : {}), stays, ...rest, ...(rec?.seals ? {} : { not_known: 'whether somebody has changed, moved or copied a thing since it came: all that is named as one of them goes, a copy only if its original is gone' }) };
  if (can === null) return { ok: false, code: 'extend.no-answer', detail: 'the world did not say whether it can take rows out of its ground; nothing is sent, ask again' };
  if (!mine.length && !(rec && anyOf(ext, live, rec))) return { ok: false, code: 'extend.not-there', detail: `nothing of ${ext.name} is in this world` };
  if (!sending) return { ok: true, sent: false, ...said };
  const blind = await cantSayWhichLook(call, waitMs); if (blind) return { ok: false, code: blind[0], detail: blind[1] };
  const other = meant(live, yes); if (other) return { ...said, ...other, edits: Math.ceil(tops.length / THINGS_MOST) + (land?.pieces.length ?? 0) };
  const way = waysBack(ext, { call, seen, after, stop, waitMs, lateMs }), ground = groundOf(live).id;
  let bad = await takeAway(way, (w) => heldIn(ext, w, rec?.seals).free), now = await seen(), bare = false;
  if (!bad && can) {
    const { pieces } = landToGo(now, rec, library);
    for (const { step } of pieces) {
      // read again for each: somebody may have come to stand there while the ones before it went
      bad = await way.one('land', (w) => { const p = landToGo(w, rec, library).pieces.find((x) => x.step === step); return p ? [rowsOut(ground, F.TILES, p.rows)] : []; }, now); now = await seen();
      if (bad) break;
    }
    const left = landToGo(now, rec, library), there = new Set(groundOf(now).fields[F.TILES].map((r) => rowName(F.TILES, r)));
    bare = !bad && !left.stays && !left.pieces.length && !broughtBy(ext, now).length;
    for (const e of rec.edits) if (e.tiles?.length && !e.tiles.some((t) => there.has(t))) e.state = 'undone'; records.write(rec);
  }
  const back_ = (w, on) => own(w, on).map((c) => ({ op: 'set', node: c.id, field: c.field, value: c.from }));
  for (const [what, ops] of bare ? [['backdrop', (w) => back_(w, false)], ['kinds', (w) => kindsToGo(ext, w).map((n) => ({ op: 'remove', node: n.id }))], ['ground', (w) => { const looks = looksToGo(w, rec); return [...back_(w, true), ...(looks.length ? [rowsOut(ground, F.LOOKS, looks)] : [])]; }]] : []) bad ??= await way.one(what, ops);
  now = await seen(); const left = broughtBy(ext, now), end = can ? landToGo(now, rec, library) : null, why = new Map(heldIn(ext, now, rec?.seals).stays.map((x) => [x.id, x]));
  const old = rec ? rec.old.filter((c) => JSON.stringify(now.nodes.find((n) => n.id === c.id)?.fields[c.field] ?? null) !== JSON.stringify(c.from)).map(({ id, kind, field }) => ({ id, kind, field })) : [];
  if (rec && !bad) { rec.taken_back = new Date().toISOString(); records.write(rec); }
  const { was_there, the_same, differ } = rec ? unchanged(withoutIt(ext, live, rec), withoutIt(ext, now, rec), rec.old) : unchanged(then, now), beyond = end ? (end.stays?.tiles ?? 0) + end.pieces.reduce((n, p) => n + p.rows.length, 0) : 0;
  return { ...(bad ? { ok: false, code: bad.code, detail: `${bad.detail}; ${way.edits} edits are made, ${left.length} things of ${ext.name} still stand` } : { ok: true }), world: live.world, extension: ext.name, edits: way.edits, things_left: left.length,
    ...(left.length ? { stays: left.map((n) => why.get(n.id) ?? { id: n.id, kind: plain(n.kind), ...nameOf(now, n) }) } : {}), ...(beyond ? { land_stays: { ...end.stays, tiles: beyond } } : {}), ...(end?.edge ? { edge_stays: end.edge } : {}), ...(can ? {} : { and: said.and }), ...(said.not_known ? { not_known: said.not_known } : {}), ...(old.length ? { not_as_it_was: old } : {}), was_there, the_same, changed_that_should_not: differ };
}

if (isMain(import.meta.url)) {
  const [verb, ...rest] = process.argv.slice(2), read = (f) => JSON.parse(readFileSync(resolve(f), 'utf8'));
  const opt = (k) => { const i = rest.indexOf(k); return i < 0 ? undefined : rest.splice(i, 2)[1]; }, flag = (k) => { const i = rest.indexOf(k); return i >= 0 && !!rest.splice(i, 1); };
  const usage = () => { console.error(readFileSync(new URL(import.meta.url), 'utf8').split('\n').filter((l, i, all) => i && all.slice(1, i + 1).every((x) => x.startsWith('//'))).map((l) => l.replace(/^\/\/ ?/, '')).join('\n')); process.exit(2); };
  try {
    if (verb === 'make') {
      const without = [], colours = flag('--colours'); for (let w; (w = opt('--without'));) without.push(w);
      const [name, from, to, about, out] = ['--name', '--from', '--to', '--about', '--out'].map(opt);
      if (!name || !from || !to || !out) usage();
      const ext = compile({ name, from: read(from), to: read(to), ...(about ? { about: read(about).ops } : {}), library: libraryKinds(), without, colours });
      writeFileSync(resolve(out), JSON.stringify(ext));
      console.log(JSON.stringify({ ok: true, out, tiles: ext.tiles.length, things: ext.nodes.length, changes: ext.changed.map((c) => `${c.def ?? c.kind} field ${c.field}`), looks: ext.looks.length, left_out: ext.left_out }));
    } else if (['list', 'send', 'undo', 'back'].includes(verb)) {
      const home = opt('--home'), creator = opt('--creator'), from = opt('--client'), typedName = opt('--yes'), anyway = flag('--anyway'), sending = flag('--send'), file = rest[0];
      if (!file || !home || !creator || !existsSync(home)) usage();
      const src = from ? resolve(from) : (await (await import('../../lib/pinned-client.mjs')).pinnedClient()).src, part = (f) => import(pathToFileURL(join(src, f)).href);
      const { call: ask } = await part('daemon/client.mjs'), { importOf } = await part('creator/genesis.mjs'), ext = read(file);
      const call = (req) => ask(resolve(home), creator, req, { ms: 600_000 }), after = (k, ops, a, tries) => console.error(`edit ${k}: ${ops ? `${ops.length} operations` : 'taken back'}${tries > 1 ? `, after ${tries} tries` : ''}`);
      // Ctrl-C: the edit that is on its way is waited for, then it says what stands and how to go on; a second one ends it at once
      let asked = 0; const stop = () => asked > 0, records = onDisk(resolve(file)); process.on('SIGINT', () => { if (asked++) process.exit(130); console.error('stopping after this edit; once more to end at once'); });
      const yes = typedName ?? null, more = { call, after, records, stop }, go = (y) => (verb === 'send' ? send(ext, { ...more, importOf, yes: y, anyway }) : verb === 'undo' ? undo(ext, { ...more, yes: y }) : back(ext, { ...more, yes: y, send: sending }));
      let said;
      if (verb === 'list') {
        const all = await exported(call), rec = records.read(all.world), live = ownSeen(ext, all, rec), plan = planOf(ext, live, await pinnedBy(call), libraryKinds(), goesOn(rec, ext, live)?.core ?? null), cant = await groundRefuses(live, plan, call);
        said = { ok: true, sent: false, world: live.world, ...(cant ? { cannot_go_in: cant } : {}), edits: countOf(ext, live, plan, importOf), ...list(plan, ext) };
      } else said = await go(yes);
      if (said.code === 'extend.say-the-world' && process.stdin.isTTY) {
        console.log(JSON.stringify(said, null, 1)); const ask = createInterface({ input: process.stdin, output: process.stderr }), typed = (await ask.question(`${verb} in this world? Type its name to go on: `)).trim(); ask.close();
        if (typed) said = await go(typed);
      }
      console.log(JSON.stringify(said, null, 1)); if (!said.ok) process.exitCode = 1;
    } else usage();
  } catch (e) { console.log(JSON.stringify({ ok: false, code: e.code ?? 'extend.failed', detail: String(e.message ?? e).slice(0, 600) })); process.exitCode = 1; }
}
