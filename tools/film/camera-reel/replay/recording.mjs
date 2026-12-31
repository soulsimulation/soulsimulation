// camera-reel/replay/recording.mjs: a world's public recording, read into what a viewer's page had while it happened:
//
// - `chunks`: the pictures' data, made by the page's own player of the past (v2-engine/history.ts: "a past chunk is made exactly
//   as a live one"), thinned to the fields a camera reads;
// - `first` and `parts`: the world's records as the live reader hands them on, half a second a part, with the links
//   (reservations, memberships), the gestures and the named events (`told`) that the player of the past leaves out;
// - `records`: who and what each drawn thing is.
//
// Only public files are read, from a folder (`<world>/history`, or one keep.mjs made) or an address. What a recording does not
// hold, so nothing here has it: the words of a line (only how long it takes to say), and what the page drew.
//
//   node tools/film/camera-reel/replay/recording.mjs --history <folder or address> --from <ISO time or world s> --minutes 10
//        [--pkg <replica package>] [--bodies <bodies.json>] [--quiet: says only `done` or `failed`] --out <file>
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { deserialize, serialize } from 'node:v8';
import { gunzipSync, gzipSync, inflateRawSync } from 'node:zlib';
import { isMain } from '../../../lib/is-main.mjs';
import { decode } from '../../../../apps/web/src/v2-engine/source/profile.ts';
import { nativeId } from '../../../../apps/web/src/v2-engine/source/carry-fields.ts';
import { ToldRows, toldIn } from '../../../../apps/web/src/v2-engine/source/told-record.ts';
import { publicLinks, wayRows } from '../../../../apps/web/src/v2-engine/source/source.ts';
import { DAY_US, dayIndexKey, dayIndexOf, headerKey } from '../../../../apps/web/src/v2-engine/history-keys.ts';
import { TICK_US } from '../../../../apps/web/src/v2-engine/tick.ts';
import { hookOnce } from '../../../playtest/observer/new-engine/stream.mjs';
import { REPLICA_PKG } from '../../../playtest/arena/new-engine/seat.mjs';
import { needed } from './keep.mjs';
import { pageAt } from './env.mjs';

export const FORMAT = 'broadcast-recording/2';
/** A part of the live stream is half a second (v2-engine/source/clock.ts). */
export const PART_US = 500_000;
const num = (v) => (typeof v === 'bigint' ? Number(v) : v), isMap = (v) => v instanceof Map;
const text = new TextDecoder();

/** The links of a world over time, from its bundles: those its state begins with, each one made and each one cut. `at(id)`: a
 *  node's public links now, read by the page's own `publicLinks`, as the live reader puts them on a record. */
export class Links {
  all = new Map(); by = new Map();
  add(id, type, ends, audience) {
    if (!Array.isArray(ends) || ends.length !== 2) return [];
    const l = { type, ends, audience, keys: ends.map((e) => nativeId(e)) };
    this.cut(id); this.all.set(id, l);
    for (const k of l.keys) { const s = this.by.get(k) ?? new Set(); s.add(id); this.by.set(k, s); }
    return l.keys;
  }
  cut(id) {
    const l = this.all.get(id);
    if (!l) return [];
    this.all.delete(id);
    for (const k of l.keys) this.by.get(k)?.delete(id);
    return l.keys;
  }
  at(node) {
    const rows = [...this.by.get(node) ?? []].map((id) => { const l = this.all.get(id); return [null, l.type, l.ends[l.keys[0] === node ? 1 : 0], l.audience]; });
    return rows.length ? publicLinks(rows, nativeId) : undefined;
  }
  /** The state a bundle begins with. */
  state(b) { this.all.clear(); this.by.clear(); for (const [id, l] of b.get(5)?.get(2) ?? []) if (isMap(l)) this.add(nativeId(id), l.get(1), l.get(2), l.get(4)); }
  /** One change of an entry (effects.rs `Change`): 5 a link made, 6 a link cut. The nodes whose links are others now. */
  change(c) { const k = num(c.get(1)); return k === 5 ? this.add(nativeId(c.get(2)), c.get(3), c.get(4), c.get(6)) : k === 6 ? this.cut(nativeId(c.get(2))) : []; }
}

/** Every bundle of a span, inflated and decoded, with its start. */
async function bundles(base, fromUs, toUs) {
  const get = async (key) => { const r = await fetch(new URL(key, base)); if (r.status === 404) return null; if (!r.ok) throw new Error(`${r.status} for ${key}`); return new Uint8Array(await r.arrayBuffer()); };
  const out = [];
  for (let day = Math.floor(fromUs / DAY_US); day <= Math.floor(toUs / DAY_US); day++) {
    const ix = await get(dayIndexKey(day));
    if (ix) for (const [start, key, sha] of needed(dayIndexOf(decode(ix)), fromUs, toUs)) { const b = await get(key); if (b) { const bytes = new Uint8Array(inflateRawSync(b)); out.push({ start, sha, bytes, b: decode(bytes) }); } }
  }
  return { bundles: out, header: await get(headerKey()) };
}

/** What the live reader (v2-engine/source/worker.ts) reads of a thing for the camera's map and the page's reader of the past leaves
 *  out: its solids, doorways, stairs, whether it is the world's bounds, the ground's heights. Without them no wall stands. */
export function standing(f) {
  const rows = (v) => v.map((r) => r.map(num)), o = {};
  if (Array.isArray(f.get(12))) o.solids = rows(f.get(12));
  const ways = wayRows(f.get(21), nativeId); if (ways) o.ways = ways;
  if (Array.isArray(f.get(22))) o.doorways = f.get(22).flatMap((r) => Array.isArray(r) && r.length >= 7 ? [r.slice(2, 7).map(num)] : []);
  if (f.get(20) === 'eden:extent') o.bounds = true;
  if (f.has(24)) o.tileSize = num(f.get(24));
  const t = f.get(25);
  if (Array.isArray(t)) o.tiles = t.map((x) => [num(x[0]), num(x[1]), x[2], x[3]]);
  else if (isMap(t) && t.get(1) === 1 && Array.isArray(t.get(3))) o.farBox = t.get(3).map(num);
  return o;
}
/** Puts that on every thing of a bundle as the page read it (`seek`), from the replica's own timeline of the same bundle. */
function stand(seek, timeline) {
  const of = (v) => standing(v.get(6) ?? new Map()), first = new Map((timeline.get(2) ?? []).map((v) => [nativeId(v.get(1)), v])), later = new Map();
  for (const t of timeline.get(3) ?? []) for (const v of t.get(2)) later.set(`${num(t.get(1))} ${nativeId(v.get(1))}`, v);
  const put = (n, v) => { if (!v) throw new Error(`the page read ${n.id}, and the replica's timeline does not have it`); Object.assign(n, of(v)); };
  for (const n of seek.nodes) put(n, first.get(n.id));
  for (const t of seek.timeline?.transitions ?? []) for (const n of t.nodes) put(n, later.get(`${t.at} ${n.id}`));
}

/** The page's worker for the past, in this process. */
async function reader() {
  const port = { onmessage: null, postMessage: (m) => queueMicrotask(() => out.onmessage?.({ data: m })) };
  globalThis.self = port;
  await import('../../../../apps/web/src/v2-engine/history-worker.ts');
  const out = { onmessage: null, postMessage: (m) => port.onmessage({ data: m }), terminate() {} };
  return out;
}

const KEEP = new Set(['present', 'activity', 'level', 'body', 'inSlot', 'speed']);
/** What a camera reads of a chunk's take, and what each thing in it is (LiveWorld's `records`). */
export function thin(c) {
  const t = c.take, records = {};
  for (const [id, e] of Object.entries({ ...t.entities0, ...t.finalState?.entities })) records[id] = {
    id, kind: e.kind, ...(e.def ? { def: e.def } : {}), ...(e.carrier ? { carrier: e.carrier } : {}), ...(e.body ? { body: e.body } : {}), ...(e.human ? { human: { soul: e.human.soul, ...(e.human.empty ? { empty: true } : {}) } } : {}) };
  return { chunk: { fromTick: c.fromTick, toTick: c.toTick, take: { dt: t.dt, ticks: t.ticks, startTick: t.startTick, tracks: t.tracks, changes: t.changes.filter((x) => KEEP.has(x[2])) } }, records };
}

/** Records of a span, put into the live stream's half-second parts (`from` < a record's time <= `to`). `seeks`: the bundles as the
 *  page's worker reads them, `raw`: the same ones decoded. */
export function partsOf(seeks, raw, fromUs, toUs) {
  const links = new Links(), cur = new Map(), parts = new Map(), told = [], sleeps = [];
  let first = null;
  const part = (at) => { const k = Math.ceil(at / PART_US) - 1; let p = parts.get(k); if (!p) parts.set(k, p = { from: k * PART_US, to: (k + 1) * PART_US, nodes: new Map(), removed: new Set(), samples: [], moves: [], runEnds: [], told: [] }); return p; };
  const linked = (n) => { const l = links.at(n.id), { links: _, ...rest } = n; return l ? { ...rest, links: l } : rest; };
  seeks.forEach((s, i) => {
    const b = raw.find((r) => r.start === s.start)?.b;
    if (!b) throw new Error(`no decoded bundle for ${s.start}`);
    links.state(b);
    const steps = [];
    if (!first) { for (const n of s.nodes) cur.set(n.id, n); first = { nodes: s.nodes.map(linked), removed: [] }; }
    else { // (what the bundle before did not tell: nothing, unless minutes between them are gone)
      const here = new Set(s.nodes.map((n) => n.id)), fresh = s.nodes.filter((n) => !cur.has(n.id)), gone = [...cur.keys()].filter((id) => !here.has(id));
      if (fresh.length || gone.length) steps.push({ at: s.timeline.from, o: 0, nodes: fresh, removed: gone, samples: [] });
    }
    for (const t of s.timeline?.transitions ?? []) steps.push({ ...t, o: 1 });
    for (const e of b.get(6)?.get(8) ?? []) if (isMap(e)) for (const c of e.get(7) ?? []) if (isMap(c) && (num(c.get(1)) === 5 || num(c.get(1)) === 6)) steps.push({ at: num(e.get(2)), o: 2, link: c });
    steps.sort((x, y) => x.at - y.at || x.o - y.o);
    for (const t of steps) {
      const p = part(t.at);
      if (t.link) { for (const id of links.change(t.link)) if (cur.has(id)) p.nodes.set(id, linked(cur.get(id))); continue; }
      for (const id of t.removed) { cur.delete(id); p.nodes.delete(id); p.removed.add(id); }
      for (const n of t.nodes) { cur.set(n.id, n); p.removed.delete(n.id); p.nodes.set(n.id, linked(n)); }
      p.samples.push(...t.samples);
    }
    for (const g of s.gestures ?? []) { const p = part(g.at); p.moves.push(...g.moves); p.runEnds.push(...g.runEnds); }
    for (const e of b.get(6)?.get(8) ?? []) if (isMap(e) && e.has(8)) { for (const ev of e.get(8)) { const w = /^souls:(asleep|awake|idle|zombie)$/.exec(String(ev.get(1))); if (w) sleeps.push({ at: num(e.get(2)), body: nativeId(e.get(6)), asleep: w[1] === 'asleep' }); } const p = part(num(e.get(2))); (p.log ??= []).push(e); }
    if (s.courses && Object.keys(s.courses).length) for (const [id, flat] of Object.entries(s.courses)) for (let k = 0; k < flat.length; k += 4) { const c = part(flat[k]).courses ??= {}; (c[id] ??= []).push(...flat.slice(k, k + 4)); }
  });
  // what the world tells of starts and ends, part by part, as the page's worker passes it on (told-record.ts `ToldRows`)
  const rows = new ToldRows(), kinds = new Map(first.nodes.map((n) => [n.id, n.kind]));
  for (const p of [...parts.values()].sort((a, b) => a.from - b.from)) { p.told = toldIn(p.log, rows, [...p.nodes.values()], (id) => kinds.get(id), p.to); delete p.log; told.push(...p.told); for (const n of p.nodes.values()) kinds.set(n.id, n.kind); }
  const list = [...parts.values()].sort((a, b) => a.from - b.from).filter((p) => p.from < toUs).map((p, k) => ({ number: k + 1, hash: null, ...p, nodes: [...p.nodes.values()], removed: [...p.removed] }));
  return { first, parts: list, sleeps: sleeps.sort((a, b) => a.at - b.at), told: told.filter((r) => r.at >= fromUs && r.at < toUs) };
}

export async function readRecording({ history, fromUs, toUs, pkg = REPLICA_PKG, bodies = null, name = '' }) {
  hookOnce(resolve(pkg));
  pageAt();
  const base = /^https?:/.test(history) ? new URL(history).href : pathToFileURL(resolve(history) + '/').href;
  if (base.startsWith('file:') && !existsSync(new URL('header', base))) throw new Error(`no history at ${history}`);
  const worker = await reader(), { V2History } = await import('../../../../apps/web/src/v2-engine/history.ts');
  // the bundles, as the page's worker reads them and as they are written
  const { bundles: raw, header } = await bundles(base, fromUs, toUs), { historyTimeline } = await import('replica'), seeks = [], ask = (at, seq) => new Promise((ok, no) => { worker.onmessage = ({ data: m }) => m.t === 'seeked' ? ok(m.s) : no(new Error(m.message)); worker.postMessage({ base, seq, at, now: toUs, until: toUs }); });
  for (const { start, sha, bytes, b } of raw) {
    const s = await ask(start, seeks.length + 1), at = num(b.get(3)); seeks.push(s);
    stand(s, decode(historyTimeline(header, bytes, sha, BigInt(at), BigInt(at + num(b.get(4))))));
  }
  const world = partsOf(seeks, raw, fromUs, toUs);
  // the pictures' data, a minute at a time
  const past = new V2History(base, () => worker, { rulesVersion: 'souls-v2/1' });
  if (bodies) { const { catalogueOf } = await import('../../../../apps/web/src/v2-engine/take-bodies.ts'); const rows = catalogueOf(JSON.parse(readFileSync(bodies, 'utf8'))); if (rows) past.looks(rows); }
  const chunks = [], records = []; let last = '';
  const from = Math.ceil(fromUs / TICK_US / 20) * 20, to = Math.floor(toUs / TICK_US); // (whole seconds: a past chunk is one)
  for (let a = from; a < to; a += 1200) for (const c of await past.chunks(a, Math.min(to, a + 1200), 80, undefined, to)) {
    if (chunks.length && c.fromTick < chunks.at(-1).toTick) continue;
    const t = thin(c), key = JSON.stringify(t.records); chunks.push(t.chunk);
    if (key !== last) { records.push({ tick: c.fromTick, records: t.records }); last = key; }
  }
  const r = { format: FORMAT, name, fromUs, toUs, chunks, records, ...world };
  return { ...r, stands: standsIn(r) };
}

/** How many of a recording's things (at the start and told later) have solids, doorways, the ground's heights. */
export function standsIn(r) {
  const o = { solids: 0, doorways: 0, ground: 0 };
  for (const l of [r.first.nodes, ...r.parts.map((p) => p.nodes)]) for (const n of l) { if (n.solids?.length) o.solids++; if (n.doorways?.length) o.doorways++; if (n.tiles?.length || n.farBox) o.ground++; }
  return o;
}
/** Refuses a recording without solids, and one that has fewer or more of what stands than it was made with: the camera would go through what is missing. */
export function solid(r, what = 'the recording') {
  const has = standsIn(r), say = (o) => `${o.solids} things with solids, ${o.doorways} with doorways, ${o.ground} with the ground's heights`;
  if (!has.solids) throw new Error(`${what}: none of its ${r.first.nodes.length} things has solids, so no wall would stand in the camera's way`);
  if (!r.stands) throw new Error(`${what} does not say how much stood there when it was made: make it anew from the world's history (recording.mjs)`);
  if (Object.keys(has).some((k) => has[k] !== r.stands[k])) throw new Error(`${what} has ${say(has)}, and was made with ${say(r.stands)}`);
  return r;
}
const STANDS = ['solids', 'ways', 'doorways', 'bounds', 'tileSize', 'tiles', 'farBox'];
/** The sum of what stands and where, at the start and part by part: each thing with its place, turn and all that `standing` reads, what it is in or on (it stands where that stands), and what is gone. */
export function standsSum(r) {
  const h = createHash('sha256'), plain = (_, v) => v instanceof Uint8Array ? Buffer.from(v.buffer, v.byteOffset, v.byteLength).toString('base64') : typeof v === 'bigint' ? Number(v) : v;
  const all = [r.first, ...r.parts].flatMap((p) => p.nodes), up = new Map(), counts = new Set(); for (const n of all) up.set(n.id, (up.get(n.id) ?? new Set()).add(n.parent));
  const add = (id) => { if (!id || counts.has(id)) return; counts.add(id); for (const p of up.get(id) ?? []) add(p); }; for (const n of all) if (STANDS.some((k) => n[k] !== undefined)) add(n.id);
  const put = (at, { nodes, removed = [] }) => { const l = nodes.filter((n) => counts.has(n.id)); if (l.length || removed.length) h.update(JSON.stringify([at, l.map((n) => [n.id, n.parent, n.slot, n.pos, n.rot, n.slots, ...STANDS.map((k) => n[k] ?? null)]).sort((a, b) => a[0] < b[0] ? -1 : 1), [...removed].sort()], plain)); };
  put('start', r.first); for (const p of r.parts) put(p.to ?? null, p);
  return h.digest('hex').slice(0, 16);
}
/** Refuses to set beside each other two recordings that are not of the same time with the same things standing (a director from another checkout may bring its own). */
export function sameWorld(a, b, what) {
  if (a.fromUs !== b.fromUs || a.toUs !== b.toUs) throw new Error(`${what}: its recording is of another time than the contest's`);
  if (JSON.stringify(a.stands) !== JSON.stringify(b.stands)) throw new Error(`${what}: in its recording stand other things than in the contest's (${JSON.stringify(b.stands)}, not ${JSON.stringify(a.stands)})`);
  if (standsSum(a) !== standsSum(b)) throw new Error(`${what}: as many things stand in its recording as in the contest's, but not the same ones in the same places and sizes`);
}
export const save = (file, r) => writeFileSync(file, gzipSync(serialize(r), { level: 1 }));
export function load(file) { const r = deserialize(gunzipSync(readFileSync(file))); if (r.format === 'broadcast-recording/1') throw new Error(`${file} has no solids, so no wall would stand in the camera's way: make it anew from the world's history (recording.mjs)`); if (r.format !== FORMAT) throw new Error(`${file} is not a ${FORMAT}`); solid(r, file); return r; }

if (isMain(import.meta.url)) {
  // (a recording nobody may know anything of before its turn: only whether it was made, not what is in it)
  if (process.argv.includes('--quiet')) {
    const say = console.log.bind(console), exit = process.exit.bind(process); for (const k of ['log', 'info', 'warn', 'error', 'debug']) console[k] = () => {};
    process.exit = (code = 0) => { say(code ? 'failed' : 'done'); exit(code); }; for (const e of ['uncaughtException', 'unhandledRejection']) process.on(e, () => process.exit(1));
  }
  const args = process.argv.slice(2), opt = (k) => { const i = args.indexOf(`--${k}`); return i >= 0 ? args[i + 1] : undefined; };
  const from = opt('from'), fromUs = /^\d+(\.\d+)?$/.test(from ?? '') ? Number(from) * 1e6 : Date.parse(from ?? '') * 1000, minutes = Number(opt('minutes') ?? 10);
  if (!opt('history') || !opt('out') || !Number.isFinite(fromUs)) { console.error('usage: recording.mjs --history <folder or address> --from <ISO time | world seconds> [--minutes 10] [--pkg <dir>] [--bodies <bodies.json>] [--quiet] --out <file>'); process.exit(2); }
  const r = await readRecording({ history: opt('history'), fromUs, toUs: fromUs + minutes * 60e6, pkg: opt('pkg') ?? REPLICA_PKG, bodies: opt('bodies') ?? null, name: opt('name') ?? '' });
  solid(r); save(opt('out'), r);
  const people = Object.values(r.records.at(-1)?.records ?? {}).filter((x) => x.kind === 'human');
  console.log(`${r.chunks.length} s of picture, ${r.parts.length} parts, ${r.told.length} named events, ${people.length} bodies (${people.filter((p) => p.human?.soul).length} with a Soul)`);
  process.exit(0);
}
