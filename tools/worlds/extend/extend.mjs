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
//       sends it, one edit after the other, all under the build's name `<name>`; then reads the world again and says
//       whether what was there is the same. `--anyway`: also where something stands in the way
//   node tools/worlds/extend/extend.mjs undo <file> --home <home> --creator <c_...> [--yes <world>] [--on]
//       takes all of it back by the world's own undo, newest edit first, the land and its backdrop too: while the world
//       has not restarted and its creator's client has made no edit since. A Soul on the new land has to leave it first.
//       `--on`: where an undo was cut short after the 256 edits that the client remembers by the build's name
//   node tools/worlds/extend/extend.mjs back <file> --home <home> --creator <c_...> [--send [--yes <world>]] [--anyway]
//       takes the things away again after a restart, when no undo reaches them: what the extension brought is known by its
//       origins. The land stays, bare, with its backdrop: the world has no edit that takes tiles away. A thing that
//       somebody put in a house of the extension goes with the house, so it is listed first and nothing is sent
//       without --anyway
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline/promises';
import { pathToFileURL } from 'node:url';
import { isMain } from '../../lib/is-main.mjs';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { F, THINGS_MOST, arrived, bound, broughtBy, changesOf, compile, editsOf, groundOf, guard, inTheWay, kindsFor, landEdits, landOf, cameFrom, looksFor, plain, standing, textOf, thingsOf, tilesOf, underWay } from './extension.mjs';

/** A Soul in the way goes on, and the checker's line gets shorter; an edit refused for one is asked again so often, this long apart. */
const TRIES = 20, WAIT_MS = 3000;
const SOUL_THERE = new Set(['edit.terrain-under-soul', 'edit.would-bury', 'edit.in-use', 'edit.would-cut-off', 'edit.body-stale', 'edit.body-support-changed', 'edit.checker-busy']);
/** The answer was late: after `LATE_MS` the edit has been made whole, or it never will be. */
const NO_ANSWER = new Set(['act.timed-out', 'edit.unanswered', 'daemon-not-answering']), LATE_MS = 20_000;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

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

/** How many edits a plan takes, counted as `send` makes them. */
export function countOf(ext, live, plan, importOf) {
  const { file, target } = thingsOf(ext, live, plan.land.lift, plan.names), own = (is) => plan.changes.some((c) => (c.id === plan.ground) === is);
  return (plan.looks.length || own(true) ? 1 : 0) + (plan.defines.length ? 1 : 0) + plan.edits.length + (own(false) ? 1 : 0) + editsOf(importOf(file, target), ext.goes).length;
}

/** What would be sent, before anything is: the kinds the world lacks, the land, the old things that change, how many new ones, what is in the way. */
export function planOf(ext, live, pinned, library) {
  cameFrom(ext, live);
  const { names, defines } = kindsFor(ext, pinned, library), land = landOf(ext, live), ground = groundOf(live).id, { changes, kept } = changesOf(ext, live), edits = landEdits(ground, land.rows), there = broughtBy(ext, live), looks = looksFor(ext, live);
  return { ground, names, defines, land, edits, looks, changes, kept, there, inTheWay: inTheWay(ext, live, library), tops: ext.nodes.filter((n) => n.parent === 'ground') };
}
const list = (plan, ext) => ({
  extension: ext.name, kinds_of_its_own: plan.defines.map((d) => d.kind), land: { reaches_m: plan.land.box.map((v) => v * plan.land.tileM), was_m: plan.land.was.map((v) => v * plan.land.tileM), new_tiles: plan.land.rows.length, edits: plan.edits.length },
  ...(plan.looks.length ? { looks_of_its_own: plan.looks.map(([ref]) => textOf(ref)) } : {}), changes: plan.changes.map(({ id, kind, field }) => ({ id, kind, field })), ...(Object.keys(ext.left_out ?? {}).length ? { left_out: ext.left_out } : {}), ...(plan.kept.length ? { left_as_somebody_made_them: plan.kept } : {}),
  brings: { things: ext.nodes.length, on_the_ground: Object.fromEntries(Object.entries(Object.groupBy(plan.tops, (n) => n.kind)).map(([k, v]) => [k, v.length])) },
  ...(plan.there.length ? { already_there: plan.there.length } : {}), in_the_way: plan.inTheWay,
});

/** What an unanswered edit of new things came to, by the names the things carry: `{ number: id }` when all are there, 'none' when none is, undefined when that can't be told. */
export function came(ops, live) {
  const placed = ops.filter((o) => o.op === 'place'), origin = (f) => f?.[F.ORIGIN]?.hex ?? f?.[F.ORIGIN], at = new Map(live.nodes.map((n) => [JSON.stringify(origin(n.fields)), n.id]));
  if (!placed.length || placed.some((o) => origin(o.fields) === undefined)) return undefined;
  const ids = placed.map((o) => at.get(JSON.stringify(origin(o.fields)))).filter(Boolean);
  return ids.length === placed.length ? Object.fromEntries(placed.map((o, i) => [o.name, ids[i]])) : ids.length ? undefined : 'none';
}

/** Sends `ext` into the world behind `call` (one request of the creator's daemon). `importOf` is its client's; `after(k, ops, answer)` sees each edit. */
export async function send(ext, { call, importOf, yes = null, library = libraryKinds(), anyway = false, after = () => {}, lateMs = LATE_MS, waitMs = WAIT_MS }) {
  const live = await exported(call), plan = planOf(ext, live, await pinnedBy(call), library), stop = (code, detail, more = {}) => ({ ok: false, code, detail, ...more });
  const other = meant(live, yes); if (other) return { ...other, extension: ext.name, edits: countOf(ext, live, plan, importOf), brings: ext.nodes.length, on_the_ground: plan.tops.length, changes: plan.changes.map((c) => c.kind), in_the_way: plan.inTheWay.length };
  if (plan.there.length) return stop('extend.there', `${plan.there.length} things of ${ext.name} are in this world: take them back first (undo, or back)`);
  if (plan.inTheWay.length && !anyway) return stop('extend.in-the-way', `${plan.inTheWay.length} things stand where it would build: move them, or --anyway`, { in_the_way: plan.inTheWay });
  const lists = { ground: plan.ground, tiles: new Set(tilesOf(groundOf(live)).at.keys()), looks: new Set((groundOf(live).fields[F.LOOKS] ?? []).map(([ref]) => textOf(ref))), changes: plan.changes, made: new Set() };
  let k = 0;
  const one = async (ops, step) => {
    guard(ops, lists);
    for (let tries = 1; ; tries++) {
      const a = await call({ op: 'edit', ops, build: ext.name, step });
      if (a.ok) { for (const id of Object.values(a.names ?? {})) lists.made.add(id); await after(++k, ops, a, tries); return a; }
      // no answer in time says nothing of what became of it: the world is read, and what has arrived is not sent again
      if (NO_ANSWER.has(a.code) && tries < TRIES) {
        await sleep(lateMs); const names = came(ops, await exported(call));
        if (names === 'none') continue;
        if (names) { for (const id of Object.values(names)) lists.made.add(id); const late = { ok: true, names, late: true }; await after(++k, ops, late, tries); return late; }
      }
      // the copy it was planned on was behind by the edit before it; a change of an old thing only while that is as it was
      const to = ops.filter((o) => o.op === 'set' && typeof o.node !== 'number'), behind = a.code === 'edit.stale' && (!to.length || ((c) => to.every((o) => c.some((x) => x.id === o.node && x.field === o.field)))(changesOf(ext, await exported(call)).changes));
      // an edit is made whole or not at all: what stands after giving up are the edits before it
      if (!(behind || SOUL_THERE.has(a.code)) || tries === TRIES) throw Object.assign(new Error(`edit ${k + 1} (${step}): ${a.detail ?? a.code}; given up after ${tries} ${tries > 1 ? 'tries' : 'try'}, the ${k} edits before it stand`), { code: a.code, edits: k });
      await sleep(waitMs);
    }
  };
  const sets = (own) => plan.changes.filter((c) => (c.id === plan.ground) === own).map((c) => ({ op: 'set', node: c.id, field: c.field, value: c.to }));
  try {
    // the ground's looks and colours first: a palette this world's version has not is refused before anything stands
    const first = [...(plan.looks.length ? [{ op: 'rows', node: plan.ground, field: F.LOOKS, rows: plan.looks }] : []), ...sets(true)]; if (first.length) await one(first, 'ground');
    if (plan.defines.length) await one(plan.defines.map((entry, i) => ({ op: 'define', name: i + 1, entry: JSON.stringify(entry) })), 'kinds');
    for (const [i, ops] of plan.edits.entries()) await one(ops, `land-${i + 1}`);
    if (sets(false).length) await one(sets(false), 'backdrop');
    const { file, target } = thingsOf(ext, live, plan.land.lift, plan.names), ids = new Map();
    for (const [i, some] of editsOf(importOf(file, target), ext.goes).entries()) {
      const { names, ops } = bound(some, ids), a = await one(ops, `things-${i + 1}`);
      for (const [own, n] of names) { const id = a.names?.[n]; if (!id) throw Object.assign(new Error(`the world gave no id for ${own}`), { code: 'extend.unplaced' }); ids.set(own, id); }
    }
  } catch (e) { return stop(e.code ?? 'extend.failed', e.message, { edits: k, take_back: 'undo' }); }
  return { ok: true, world: live.world, extension: ext.name, edits: k, things: lists.made.size, ...await result(ext, live, plan, call, waitMs) };
}
async function result(ext, live, plan, call, waitMs) {
  let now = await exported(call); // a course is laid a moment after what it leads by
  for (let tries = 1; underWay(ext, now).stand.length && tries < 5; tries++) { await sleep(waitMs); now = await exported(call); }
  const { differ, ...rest } = unchanged(live, now, plan.changes), a = arrived(ext, now, { lift: plan.land.lift, names: plan.names });
  return { ...rest, changed_that_should_not: differ, new: a, on_the_way: underWay(ext, now) };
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

/** Undoes the extension's edits, newest first (the client's `undo --build`), asked again while a Soul is in the way. The
 *  client remembers the build of its newest 256 edits and the world keeps more, so the rest are undone one by one: after
 *  each the world is read, and one that took nothing of the extension back was somebody's own edit: it is put back by a
 *  `redo`, and nothing further is undone. `on`: begin with that, where an undo was cut short. */
export async function undo(ext, { call, yes = null, after = () => {}, waitMs = WAIT_MS, on = false }) {
  const live = await exported(call); let edits = 0, a;
  cameFrom(ext, live); const other = meant(live, yes); if (other) return { ...other, extension: ext.name, takes_back: { things: broughtBy(ext, live).length, and_its: 'land, looks, kinds and backdrop' } };
  for (let tries = 1; ; tries++) {
    a = await call({ op: 'undo', build: ext.name }); edits += a.steps ?? 0; if (a.steps) { tries = 1; await after(edits, null, a, tries); }
    // the client goes on with it after its answer is late; asked meanwhile, it says stale. `act.timed-out`: the world gave that step up and took nothing of it back.
    // `edit.unanswered` is not asked again: the step may have been taken back uncounted, and one more would reach past the extension
    if (a.ok || a.code === 'undo.not-the-build' || !(SOUL_THERE.has(a.code) || ['edit.stale', 'act.timed-out', 'daemon-not-answering'].includes(a.code)) || tries === TRIES) break;
    await sleep(waitMs);
  }
  const not = async (code, detail, more = {}) => ({ ok: false, code, detail: `${detail}; given up, ${edits} edits are taken back and ${broughtBy(ext, await exported(call)).length} things of ${ext.name} still stand: undo again, or back`, edits, ...more });
  const names = () => (a.changed?.names ? { souls: a.changed.names } : {});
  if (!a.ok && !(a.code === 'undo.not-the-build' && (edits || on))) return not(a.code, a.detail ?? a.code, names());
  let stand = standing(ext, await exported(call));
  while (stand > 0) {
    for (let tries = 1; !(a = await call({ op: 'undo' })).ok; tries++) {
      if (NO_ANSWER.has(a.code)) { await sleep(waitMs); if (standing(ext, await exported(call)) < stand) break; }
      if (!(SOUL_THERE.has(a.code) || a.code === 'edit.stale' || NO_ANSWER.has(a.code)) || tries === TRIES) return not(a.code, a.detail ?? a.code, names());
      await sleep(waitMs);
    }
    let now = standing(ext, await exported(call)); for (let k = 0; now >= stand && k < 3; k++) { await sleep(waitMs / 3); now = standing(ext, await exported(call)); }
    if (now < stand) { stand = now; await after(++edits, null, a, 1); continue; }
    if (!(a = await call({ op: 'redo' })).ok) return not(a.code, `an edit that is not the extension's was undone and could not be put back (${a.detail ?? a.code}): redo it by hand`);
    return not('undo.not-the-build', 'an edit that is not the extension\'s came between its own, and stands as it was');
  }
  const now = await exported(call), left = broughtBy(ext, now).length;
  return left ? { ok: false, code: 'extend.left', detail: `${left} things of ${ext.name} are still there: back takes them away`, edits } : { ok: true, world: live.world, edits, was: live.nodes.length, is: now.nodes.length };
}

/** Takes the things of `ext` out of the world again, once undo no longer reaches them. */
export async function back(ext, { call, yes = null, send: sending = false, anyway = false, after = () => {}, waitMs = WAIT_MS }) {
  const live = await exported(call); cameFrom(ext, live);
  const mine = broughtBy(ext, live), ids = new Set(mine.map((n) => n.id)), ground = groundOf(live).id;
  const tops = mine.filter((n) => n.parent === ground), others = live.nodes.filter((n) => !ids.has(n.id) && ids.has(n.parent)).map((n) => ({ id: n.id, kind: plain(n.kind), in: n.parent }));
  const said = { world: live.world, extension: ext.name, takes_away: tops.length, with_what_is_in_them: mine.length, put_there_by_others: others, stays: 'the land, its colours and its backdrop' };
  if (!mine.length) return { ok: false, code: 'extend.not-there', detail: `nothing of ${ext.name} is in this world` };
  if (!sending) return { ok: true, sent: false, ...said };
  const other = meant(live, yes); if (other) return { ...said, ...other, edits: Math.ceil(tops.length / THINGS_MOST) };
  if (others.length && !anyway) return { ok: false, code: 'extend.others-things', detail: `${others.length} things somebody put there would go with it: move them, or --anyway`, ...said };
  let edits = 0;
  for (let k = 0; k < tops.length; k += THINGS_MOST) for (let tries = 1; ; tries++) {
    const a = await call({ op: 'edit', ops: tops.slice(k, k + THINGS_MOST).map((n) => ({ op: 'remove', node: n.id })), build: `${ext.name}-back`, step: `back-${edits + 1}` });
    if (a.ok) { await after(++edits, null, a, tries); break; }
    // `edit.stale`: a train whose rails went in the edit before has just changed its course
    if (!(SOUL_THERE.has(a.code) || a.code === 'edit.stale') || tries === TRIES) return { ok: false, code: a.code, detail: a.detail, edits, ...said };
    await sleep(waitMs);
  }
  const gone = new Set([...ids, ...others.map((o) => o.id)]);
  return { ok: true, edits, ...said, ...unchanged({ nodes: live.nodes.filter((n) => !gone.has(n.id)) }, await exported(call)) };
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
      const home = opt('--home'), creator = opt('--creator'), from = opt('--client'), typedName = opt('--yes'), anyway = flag('--anyway'), sending = flag('--send'), on = flag('--on'), file = rest[0];
      if (!file || !home || !creator || !existsSync(home)) usage();
      const src = from ? resolve(from) : (await (await import('../../lib/pinned-client.mjs')).pinnedClient()).src, part = (f) => import(pathToFileURL(join(src, f)).href);
      const { call: ask } = await part('daemon/client.mjs'), { importOf } = await part('creator/genesis.mjs'), ext = read(file);
      const call = (req) => ask(resolve(home), creator, req, { ms: 600_000 }), after = (k, ops, a, tries) => console.error(`edit ${k}: ${ops ? `${ops.length} operations` : 'taken back'}${tries > 1 ? `, after ${tries} tries` : ''}`);
      const yes = typedName ?? null, go = (y) => (verb === 'send' ? send(ext, { call, importOf, yes: y, anyway, after }) : verb === 'undo' ? undo(ext, { call, yes: y, after, on }) : back(ext, { call, yes: y, send: sending, anyway, after }));
      let said;
      if (verb === 'list') { const live = await exported(call), plan = planOf(ext, live, await pinnedBy(call), libraryKinds()); said = { ok: true, sent: false, world: live.world, edits: countOf(ext, live, plan, importOf), ...list(plan, ext) }; } else said = await go(yes);
      if (said.code === 'extend.say-the-world' && process.stdin.isTTY) {
        console.log(JSON.stringify(said, null, 1)); const ask = createInterface({ input: process.stdin, output: process.stderr }), typed = (await ask.question(`${verb} in this world? Type its name to go on: `)).trim(); ask.close();
        if (typed) said = await go(typed);
      }
      console.log(JSON.stringify(said, null, 1)); if (!said.ok) process.exitCode = 1;
    } else usage();
  } catch (e) { console.log(JSON.stringify({ ok: false, code: e.code ?? 'extend.failed', detail: String(e.message ?? e).slice(0, 600) })); process.exitCode = 1; }
}
