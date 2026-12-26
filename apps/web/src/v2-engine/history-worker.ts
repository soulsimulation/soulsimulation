// R2 (0.133): the history worker the old page seeks a moved world's past with, copied from the v2 page's
// (v2/web/src/history/worker.ts, V9 #2719), not imported. A seek is V4's two requests, the day's bundle index and the
// bundle that holds the moment, inflated and validated by the replica's historyTimeline, so the page's thread
// only turns the records into takes (history.ts). Only the WASM module, the header, the day indexes read and the last
// minute read are kept between seeks, and none of them once its read failed (#6357). The node records are read as the stream worker reads them, the fields the bridge reads.
import init, { historyTimeline } from 'replica';
import * as replica from 'replica';
import { decode } from './source/profile.ts';
import { gesturesOf, lateWords, nodesOf, type GesturesAt } from './history-nodes.ts';
import { coursesOver, type CoursePlaces } from './course-samples.ts';
import { rowsKept, type MovedRows } from './source/moving.ts';
import {nativeId as key,bundleCarryChanges,type CarryChange} from './source/carry-fields.ts';
import type {NodeRec} from './source/source.ts';
import { DAY_US, dayIndexKey, dayIndexOf, headerKey, walk, type DayIndex } from './history-keys.ts';
import { dayKeeper, lastKept, named, once } from './history-keep.ts';
import { GroundSender, buffersOf, groundsOf, type GroundNews } from './ground-versions.ts';

/** A node record, the fields the bridge reads (v2/web/src/source/source.ts NodeRec). */
export type HistoryNode = NodeRec;
export type HistoryTransition = {at:number;nodes:HistoryNode[];removed:string[];samples:HistorySample[]};
/** The unchanged motion prefix plus complete Q30 orientation (source.ts SampleRec). */
export type HistorySample = [string, string, number | null, number, number, number, number, [number,number,number,number]?];
/** What one seek gives the page: the moment's state, its bundle's samples, and where the next bundle starts. */
export type Seeked = { seq: number; at: number; start: number; length: number; next: number | null; nodes: HistoryNode[]; samples: HistorySample[]; carryChanges?:CarryChange[]; timeline?:{from:number;transitions:HistoryTransition[]};
  /** #10286: what the bodies did with themselves over the bundle. */
  gestures?: GesturesAt[];
  /** K4 (0.135): where each node on a course is over the bundle, worked out here so the page never loads the replica. */
  courses?: CoursePlaces;
  /** #10179: where each thing the world itself moved was over the bundle, and on through a quiet after it, up to `until`. */
  moved?: MovedRows;
  /** The open ground over the bundle, as what changed in it since the last one sent (ground-time.ts). */
  ground?: GroundNews;
  /** #10378: the world no longer keeps what happened between this bundle and the next (history-keys.ts `thinned`). */
  thinned?: true };
export type HistoryMsg = { t: 'seeked'; s: Seeked } | { t: 'error'; seq: number; message: string };

const post = (m: HistoryMsg, transfer: ArrayBuffer[] = []) => (self as unknown as Worker).postMessage(m, transfer);
const num = (v: unknown): number => (typeof v === 'bigint' ? Number(v) : (v as number));
type IdValue = [Uint8Array, number];

/** #6357: how long a read may take before it fails. A bundle is about 1.8 MB whole, 512 KB a part: a connection that
 *  needs longer is too slow to play the past at all. */
const READ_MS = 30_000;
/** A file of the export, or null when it is not there (404). Any other answer that is not ok, a network error or a read
 *  past the time limit is a failure and throws, so it is never kept as "none". */
async function get(url: URL, begun?: () => void): Promise<Uint8Array | null> {
  const res = await fetch(url, { signal: AbortSignal.timeout(READ_MS) });
  if (res.ok) begun?.();
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`history: ${res.status} reading ${url.pathname}`);
  return new Uint8Array(await res.arrayBuffer());
}

/** The host that has the world's public files near the viewer (stream-cdn.ts `nearHost`), when the page names one. */
let near: string | null = null;
/** How long it may take to begin its answer before the world's own host is asked beside it. */
const NEAR_MS = 2_000;
/** A bundle named by its hash, so any copy of it is it (one the world rewrites has no hash in its name). */
const NAMED = /-[0-9a-f]{64}$/;
/** A bundle's file, read near the viewer first: 1.8 MB took 0.4 to 0.8 s there and 6 to 7 s from the world's own host. The world's
 *  own host is asked when the near one fails or has not begun its answer in time; the first whole answer counts. Where the
 *  world's own host had it first, the near one is not asked again. */
function nearest(own: URL, read: (url: URL, begun?: () => void) => Promise<Uint8Array | null>): Promise<Uint8Array | null> {
  if (!near || !NAMED.test(own.pathname)) return read(own);
  const from = new URL(own.pathname, near);
  let come = false, late: ReturnType<typeof setTimeout> | undefined;
  const first = read(from, () => clearTimeout(late)).then((b) => { if (!b) throw new Error(`not at ${from.host}`); come = true; return b; });
  const second = new Promise<Uint8Array | null>((ok, no) => {
    let asked = false;
    const ask = () => { if (asked || come) return; asked = true; clearTimeout(late); read(own).then((b) => { if (b && !come) near = null; ok(b); }, no); };
    late = setTimeout(ask, NEAR_MS);
    first.then(() => clearTimeout(late), ask);
  });
  return Promise.any([first, second]).catch(() => second);
}

async function inflate(b: Uint8Array): Promise<Uint8Array> {
  const s = new Blob([b as BlobPart]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
  return new Uint8Array(await new Response(s).arrayBuffer());
}

// #6357: kept until they fail (history-keep.ts); the next seek reads a failed one again
const header = once((base: URL) => get(new URL(headerKey(), base)).then((b) => b ?? Promise.reject(new Error('no header'))));
const ready = once(async () => { await init(); });
ready().catch(() => null);

/** A day's bundle index, `[[start µs, key, SHA-256], ...]`, or null when the day has none. Kept while the worker
 *  lives, but `today`'s (the day of the world's now, still being written) only five seconds (#3358): a seek reads the
 *  bundles written since, and one just after a read ahead asks nothing again. */
const days = dayKeeper((day: number, base: URL): Promise<DayIndex | null> => get(new URL(dayIndexKey(day), base)).then((b) => b && dayIndexOf(decode(b) as Map<number, unknown>)), Date.now);
const dayIndex = (base: URL, day: number, today: number) => days(day, today, base);
/** #3358: the stored bytes of the bundles read last (a bundle's key names it for good), so a bundle read ahead, or
 *  read by the seek before, is not fetched again. A failed read is not kept. */
const bundles = new Map<string, Promise<Uint8Array>>();
function bundle(base: URL, key: string, load = () => nearest(new URL(key, base), get)): Promise<Uint8Array> {
  let b = bundles.get(key);
  if (!b) {
    bundles.set(key, (b = load().then((x) => x ?? Promise.reject(new Error(`no bundle ${key}`)))));
    b.catch(() => bundles.delete(key));
    while (bundles.size > 4) bundles.delete(bundles.keys().next().value!);
  }
  return b;
}
/** #3358: read aheads (history.ts prepare) fetch what a seek they foresee will read and keep the bundle, applying
 *  nothing, one at a time in the order asked. A seek drops those not begun (`round`); the one under way it either
 *  wants (its bundle holds the seek's moment: the rest comes in one request) or stops after the part it is reading.
 *  It reads in parts because a stopped fetch does not free the line: measured on soul.game, the bytes of a 1.8 MB
 *  bundle already sent drained first and held a seek's 9 KB index 1.2 to 1.8 s. */
const PART = 512 * 1024;
type Under = { key: string; from: number; to: number; wanted: boolean; stopped: boolean };
let reading: Promise<unknown> = Promise.resolve(), round = 0, under: Under | null = null;
async function parts(url: URL, u: Under, begun?: () => void): Promise<Uint8Array> {
  const got: Uint8Array[] = [];
  let have = 0, total = Infinity;
  while (have < total) {
    if (u.stopped) throw new Error('read ahead stopped');
    const rest = u.wanted, res = await fetch(url, { headers: { Range: `bytes=${have}-${rest ? '' : have + PART - 1}` }, signal: AbortSignal.timeout(READ_MS) });
    if (res.ok) begun?.();
    if (res.status === 200 && !have) return new Uint8Array(await res.arrayBuffer()); // no parts served: the whole
    if (res.status === 416 && have) break; // the part before was the last one, and full
    const size = /\/(\d+)$/.exec(res.headers.get('content-range') ?? '')?.[1], b = new Uint8Array(await res.arrayBuffer());
    if (res.status !== 206 || !b.length) throw new Error(`no bundle ${u.key}`);
    got.push(b); have += b.length;
    total = size ? Number(size) : rest || b.length < PART ? have : Infinity; // another host's answer does not say its size to the page
  }
  const out = new Uint8Array(have);
  got.reduce((o, b) => (out.set(b, o), o + b.length), 0);
  return out;
}
function readAhead(base: URL, at: number, now: number, floor?: number) {
  const r = round, today = Math.floor(now / DAY_US);
  reading = reading.then(async () => {
    const f = r === round ? await walk(at, now, floor, (day) => dayIndex(base, day, today)) : null;
    const to = f && r === round ? await f.later() : null;
    if (!f || r !== round) return;
    const u: Under = (under = { key: f.key, from: at, to: to ?? Infinity, wanted: false, stopped: false });
    await bundle(base, f.key, () => nearest(new URL(f.key, base), (url, begun) => parts(url, u, begun))).finally(() => { under = null; });
  }).catch(() => null);
}

const saidLate = new Set<string>();
/** A bundle's minute, read whole: all of it that is the same for every moment in it. */
async function readMinute(found: { key: string; sha: Uint8Array }, stored: Uint8Array, head: Promise<Uint8Array>) {
  await ready();
  const inflated=await inflate(stored);
  // Read the extent only to request the validated API. No node/effect is exposed before it validates the entire batch.
  const extent=decode(inflated) as Map<number,unknown>,from=num(extent.get(3)),to=from+num(extent.get(4));
  if(!Number.isSafeInteger(from)||!Number.isSafeInteger(to)||to<from)throw Error('history: invalid bundle extent');
  if(typeof historyTimeline!=='function')throw Error('history: served replica lacks validated node timeline');
  const out=decode(historyTimeline(await head,inflated,found.sha,BigInt(from),BigInt(to))) as Map<number,unknown>;
  const late=lateWords(saidLate,found.key,out.get(8));if(late)console.warn(late);
  const read=nodesOf(extent,replica.roamAt),nodes=(out.get(2) as Map<number,unknown>[]).map(read);
  const motion=(nodes:HistoryNode[],at:number):HistorySample[]=>nodes.flatMap(n=>n.parent&&n.at===at?[[n.id,n.parent,n.slot,at,...n.pos,n.rot] as HistorySample]:[]);
  const transitions:HistoryTransition[]=(out.get(3) as Map<number,unknown>[]).map(t=>{const at=num(t.get(1)),nodes=(t.get(2) as Map<number,unknown>[]).map(read);return{at,nodes,removed:(t.get(3) as IdValue[]).map(key),samples:motion(nodes,at)};});
  const start=num(out.get(4)),length=num(out.get(5));
  const courses=replica.courseAt?coursesOver(replica.courseAt,nodes,transitions,start,start+length):{};
  return {grounds:groundsOf(out),shown:{start,length,nodes,samples:motion(nodes,from),timeline:{from:num(out.get(1)),transitions},carryChanges:bundleCarryChanges(extent),gestures:gesturesOf(extent),...(Object.keys(courses).length?{courses}:{})}};
}
/** The last minute read: a second step into it reads nothing. It is let go a minute after the last step into the past,
 *  or with the worker: nobody tells the worker when the viewer goes back to now. */
const minutes = lastKept<Awaited<ReturnType<typeof readMinute>>>(60_000);
async function seek(base: URL, seq: number, at: number, now: number, floor?: number, until = 0) {
  round++;
  if (under && under.from <= at && at < under.to) under.wanted = true;
  else if (under) under.stopped = true;
  const head = header(base);
  // V4's walk (history-keys.ts): back over days with no index (a still world's) to the newest that has one, asking for
  // no day after the world's own today (`now`, the page's world time) nor before its first (`floor`)
  const today = Math.floor(now / DAY_US);
  // read again when a read ahead stopped before the seek knew it wanted that bundle, or the copy it names has gone
  const got = await named(() => walk(at, now, floor, (day) => dayIndex(base, day, today)), async (key, found) => {
    const id = `${key} ${found.sha}`, kept = minutes(id);
    if (kept) return () => kept;
    if (under?.key === key) Object.assign(under, { stopped: false, wanted: true });
    const stored = await bundle(base, key);
    return () => minutes(id, () => readMinute(found, stored, head));
  }, days.forget);
  if (!got) throw new Error(`no history in the year before ${at} µs`);
  const { found, read } = got, { grounds, shown } = await read(), { start, length, nodes, timeline } = shown;
  const later=await found.later(),since=Math.max(timeline.from,at),last=Math.max(start+length,Math.min(later??until,until));
  const moved=rowsKept(replica.roamAt,nodes,timeline.transitions,since,last,found.thinned?start+length:last);
  const ground=sender.news(grounds);
  post({t:'seeked',s:{...shown,...(ground?{ground}:{}),seq,at,next:later,...(found.thinned?{thinned:true as const}:{}),...(moved?{moved}:{})}},buffersOf(ground));
}
const sender = new GroundSender();

type Asked = { base: string; seq: number; at: number; now: number; floor?: number; ahead?: true; until?: number };
self.onmessage = (e: MessageEvent<Asked | { near: string }>) => {
  if ('near' in e.data) { near = e.data.near; return; }
  const { base, seq, at, now, floor, ahead, until } = e.data;
  if (ahead) return readAhead(new URL(base), at, now, floor);
  seek(new URL(base), seq, at, now, floor, until).catch((err) => post({ t: 'error', seq, message: String(err?.message ?? err) }));
};
