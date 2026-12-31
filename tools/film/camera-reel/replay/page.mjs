// camera-reel/replay/page.mjs: does the box decide what the page decides? The page writes down its seed, the exact time of each frame it drew
// and the world's tick, each part of the stream with the moment it came, and its rundown; the box then runs on exactly those times. Asked is
// (README.md, "Page against box"): are the facts the same, are the decisions the same, and would missing facts be noticed.
//
//   film:     node tools/film/camera-reel/replay/page.mjs film --url <the world's page> --seconds 600 --out <film.json> [--query 'director=stories'] [--gpu <device>]
//   compare:  node tools/film/camera-reel/replay/page.mjs compare --film <film.json> --rec <recording of the same minutes> [--even 10]
//
// Nothing of the page is changed: the seed and the arrivals are heard by a script that runs before the page's own.
import { readFileSync, writeFileSync } from 'node:fs';
import { WorldFacts } from '../../../../apps/web/src/camera/world-facts.ts';
import { REPO_ROOT } from '../../../lib/paths.mjs';
import { resolvePlaywright } from '../../../playtest/lib/platform.mjs';
import { worldArrived } from '../../../playtest/lib/arrival.mjs';

/** In the page, before its scripts. Broadcast's seed is `Date.now()` when it is made: each place in the code that asks for the
 *  date is kept once with its first answer (the place is found again in the file, `seedOf`). */
function listen() {
  const kept = (window.__replay = { dates: [], parts: [], stream: [], lost: 0, loops: [], origin: performance.timeOrigin }), date = Date.now, seen = new Set();
  Date.now = () => {
    const v = date();
    if (performance.now() < 180_000) { const at = /((?:https?|blob):[^\s)]+):(\d+):(\d+)/.exec((new Error().stack ?? '').split('\n')[2] ?? ''); if (at && !seen.has(at[0])) { seen.add(at[0]); kept.dates.push({ v, url: at[1], line: +at[2], col: +at[3] }); } }
    return v;
  };
  const Real = window.Worker, keep = (at, t, x) => { try { kept.stream.push([at, t, JSON.stringify(x)]); } catch { kept.lost++; } };
  window.Worker = class extends Real { constructor(...a) { super(...a); this.addEventListener('message', ({ data: m }) => {
    const at = performance.now();
    if (m?.t === 'snapshot' && m.s?.nodes) keep(at, 's', { nodes: m.s.nodes, removed: m.s.removed ?? [] });
    const p = m?.t === 'part' ? m.p : null; if (!p || !Number.isFinite(p.to)) return;
    kept.parts.push([at, p.to]); keep(at, 'p', { from: p.from, to: p.to, nodes: p.nodes ?? [], removed: p.removed ?? [], samples: p.samples ?? [], told: p.told ?? [] });
  }); } };
  // each animation loop's frames by the first time it asks for: the world's loop hands exactly that to Broadcast
  const now = performance.now.bind(performance), raf = window.requestAnimationFrame.bind(window), ids = new WeakMap(); let first = null, inside = false;
  performance.now = () => { const v = now(); if (inside && first === null) first = v; return v; };
  window.requestAnimationFrame = (f) => raf((ts) => { inside = true; first = null; try { f(ts); } finally { inside = false; if (first !== null) { let k = ids.get(f); if (k === undefined) { ids.set(f, k = kept.loops.length); kept.loops.push([]); } if (kept.loops[k].length < 100_000) kept.loops[k].push(first); } } });
}
/** The seed among the dates asked: the one asked where Broadcast is made. */
export async function seedOf(dates, read) {
  const files = new Map();
  for (const d of dates) {
    if (!files.has(d.url)) files.set(d.url, await read(d.url).catch(() => ''));
    const l = files.get(d.url).split('\n')[d.line - 1] ?? '';
    if (/^.{0,160}lookMs/.test(l.slice(Math.max(0, d.col - 12)))) return d.v;
  }
  return null;
}

export async function film(o) {
  const { gpuArgs } = await import('../take.mjs'), pw = resolvePlaywright({ serverRoot: REPO_ROOT }), url = new URL(o.url);
  for (const [k, v] of [['camera-log', '1'], ...new URLSearchParams(o.query ?? '')]) url.searchParams.set(k, v);
  const browser = await pw.chromium.launch({ headless: true, args: gpuArgs(o.gpu) }), quit = () => browser.close().catch(() => {}); o.signal?.addEventListener('abort', quit);
  try {
    const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 } })).newPage(), rows = []; let frame = null;
    await page.addInitScript(listen);
    await page.goto(url.href, { waitUntil: 'domcontentloaded', timeout: 180_000 });
    await page.waitForFunction(worldArrived, null, { timeout: 180_000 });
    await page.waitForFunction(() => window.__soulsCameraLog && window.__soulsRundown?.length, null, { timeout: 120_000 });
    const start = await page.evaluate(() => window.__soulsCameraLog.start), until = o.until ?? Date.now() + Number(o.seconds ?? 600) * 1000;
    const drain = async () => { const d = await page.evaluate(() => window.__soulsCameraLog.drain()), t = d.frame.indexOf('t'), k = d.frame.indexOf('tick'); frame = d.frame; for (const r of d.rows) rows.push([r[t], r[k]]); };
    while (Date.now() < until) { await page.waitForTimeout(Math.min(20_000, Math.max(0, until - Date.now()))); await drain(); }
    const got = await page.evaluate(() => ({ ...window.__replay, loops: window.__replay.loops.filter((l) => l.length > 5), rundown: window.__soulsRundown, log: window.__soulsBroadcastLog ?? [], cuts: window.__soulsBroadcastCuts ?? [], search: location.search }));
    const seed = await seedOf(got.dates, (u) => page.evaluate((x) => fetch(x).then((r) => r.text()), u));
    writeFileSync(o.out, JSON.stringify({ format: 'broadcast-page/1', seed, start, rows, fields: frame, ...got, dates: got.dates.length }));
    console.log(`seed ${seed ?? 'NOT FOUND'}, ${rows.length} frames, ${got.parts.length} parts, ${got.rundown.length} framings${got.rundown.length >= 400 ? ' (THE LIST IS FULL: its first ones are gone)' : ''}`);
    if (seed === null) process.exitCode = 1;
    return { seed };
  } finally { await browser.close(); }
}

/** A film's clock: seconds from its first framing, exact. The world's loop is the one whose frames hold every framing of the rundown (its times
 *  are the frame's own, moved by one constant). A frame's tick is the camera log's, written at that frame's end; the log begins a little after
 *  Broadcast, and the frames before it are counted back at 20 ticks a second. */
export function clockOf(f) {
  const gaps = f.rundown.map((r) => (r.t0 - f.rundown[0].t0) * 1000), near = (l, x) => { let a = 0, b = l.length; while (a < b) { const m = (a + b) >> 1; if (l[m] < x - .004) a = m + 1; else b = m; } return a < l.length && Math.abs(l[a] - x) <= .004; };
  let loop = null, open = null; for (const l of f.loops) for (const w of l) if (open === null && Math.abs(w - f.rundown[0].t0 * 1000 + f.origin) < 100 && gaps.every((g) => near(l, w + g))) { loop = l; open = w; }
  if (!loop) throw new Error('no loop of the page holds all its framings: its frames are not known');
  const rows = f.rows.map(([t, tick]) => [f.start + t, tick]).filter(([, k]) => Number.isFinite(k)); let i = 0;
  const frames = loop.filter((w) => w >= open).map((w, k, l) => { while (i < rows.length && rows[i][0] < w) i++; const r = rows[i], own = r && (k + 1 >= l.length || r[0] < l[k + 1]); return { w, tick: own ? r[1] : null }; });
  const k0 = frames.findIndex((x) => x.tick !== null); if (k0 < 0) throw new Error('the camera log has none of the page\'s frames');
  frames.forEach((x, k) => { if (x.tick === null) x.tick = k < k0 ? frames[k0].tick - (frames[k0].w - x.w) / 50 : frames[k - 1].tick + (x.w - frames[k - 1].w) / 50; });
  return { open, frames: frames.map((x) => ({ t: (x.w - open) / 1000, tick: x.tick })), arrived: f.parts.map(([at, to]) => ({ t: (at - open) / 1000, to })) };
}
/** Of two lists of decisions, `{ t, key, souls, cut }`, the share of the longer one that the other makes too: the same choice, the same Souls,
 *  a cut or not, within 20 ms. A town view has two names. And the first that differs. */
export function sameDecisions(a, b) {
  const name = (d) => JSON.stringify([d.key.replace(/^(view|landmark):/, ''), d.souls, !!d.cut]); let j = 0, same = 0, first = null;
  for (const d of a) { while (j < b.length && b[j].t < d.t - .02) j++; let k = j; while (k < b.length && b[k].t <= d.t + .02 && name(b[k]) !== name(d)) k++; if (k < b.length && b[k].t <= d.t + .02) { same++; j = k + 1; } else first ??= { t: d.t, a: d, b: [...b].reverse().find((x) => x.t <= d.t + .02) ?? null }; }
  return { share: a.length || b.length ? same / Math.max(a.length, b.length) : 1, same, of: Math.max(a.length, b.length), first };
}
/** A director made for this check alone. It lives on starts and ends: it cuts to what has just begun, 6 s after its last cut at the
 *  soonest, and away from what has just ended to what began last. Without the world's facts it films nothing. */
export function listener(snapshot, parts, frames) {
  const facts = new WorldFacts(), h = facts.happenings, out = []; facts.snapshot(snapshot);
  let i = 0, before = frames[0].tick * 50_000, on = null, since = -Infinity;
  const kinds = new Set(['act', 'talk', 'activity', 'give', 'walk']), go = (t, x) => { on = x; since = t; out.push({ t, key: x ? `${x.what} ${x.name ?? ''} ${x.target ?? ''}` : 'nothing', souls: x ? [...x.who] : [], cut: true }); };
  for (const f of frames) {
    while (i < parts.length && parts[i].t <= f.t) facts.part(parts[i++].p);
    const us = f.tick * 50_000, new_ = h.begun(before, us).filter((x) => kinds.has(x.what)), over = on && h.over(before, us).some((x) => x.happening === on);
    if (over) go(f.t, h.now(us).filter((x) => kinds.has(x.what) && x !== on).sort((x, y) => (y.since ?? 0) - (x.since ?? 0) || (x.id < y.id ? -1 : 1))[0] ?? null);
    else if (new_.length && f.t - since >= 6) go(f.t, new_[0]);
    before = us;
  }
  return out;
}
/** Two streams' rows of starts and ends: how many of each the other has too. */
export function sameFacts(a, b) {
  const count = new Map(), k = (r) => JSON.stringify(Object.entries(r).sort(([x], [y]) => x < y ? -1 : 1)); for (const r of b) count.set(k(r), (count.get(k(r)) ?? 0) + 1);
  let both = 0; for (const r of a) { const n = count.get(k(r)) ?? 0; if (n) { both++; count.set(k(r), n - 1); } }
  return { both, share: a.length || b.length ? both / Math.max(a.length, b.length) : 1, onlyA: a.length - both, onlyB: b.length - both };
}
const lead = (s) => s?.souls?.[0] ?? s?.key ?? null;
/** The share of half seconds with the same first Soul (a town view: the same view), and where the two part first for a second or more. */
export function agree(a, b, seconds) {
  const view = (k) => k?.replace(/^(view|landmark):/, '') ?? null; // (the rundown and the choice name a town view differently)
  const at = (l, t) => l.find((s) => t >= s.from && t < s.to), on = (s, t) => { let x = s?.souls; for (const q of s?.beats ?? []) if (q.at <= t && q.souls) x = q.souls; return x?.[0] ?? view(s?.key); };
  let same = 0, n = 0, run = 0, first = null;
  for (let t = .25; t < seconds; t += .5, n++) { const x = at(a, t), y = at(b, t), eq = on(x, t) === on(y, t) || (!!x && view(x.key) === view(y?.key)); if (eq) { same++; run = 0; } else if (++run === 2 && !first) first = { t: t - .5, a: x, b: y }; }
  return { share: same / n, first };
}
/** The page's rundown as shots, on the film's clock. */
export function pageShots(f, open) {
  const out = [], s = (epoch) => +(epoch - (f.origin + open) / 1000).toFixed(2);
  for (const r of f.rundown) { const last = out.at(-1), beat = { at: s(r.t0), souls: r.souls, scale: r.scale, beat: r.beat ?? r.why }; if (last && !r.cut && last.key === r.key) { last.to = s(r.t1); last.beats.push(beat); } else out.push({ from: s(r.t0), to: s(r.t1), key: r.key, souls: r.souls, why: r.why, beats: [beat] }); }
  for (let i = 1; i < out.length; i++) out[i - 1].to = out[i].from;
  return out;
}

/** The bars: of the facts, of the decisions; and what the listener without facts must stay under, or the check is blind. */
export const BARS = { facts: .99, decisions: .9, blind: .5 };
export async function compare(o) {
  const f = JSON.parse(readFileSync(o.film, 'utf8')), { load } = await import('./recording.mjs'), { Shown, run, stateAt } = await import('./box.mjs');
  const { open, frames, arrived } = clockOf(f), shown = new Shown(load(o.rec)), least = shown.rec.fromUs / 50_000, inside = frames.filter((x) => x.tick >= least && x.tick < shown.last - 1);
  if (inside[0] !== frames[0]) throw new Error('the recording begins after the page did: take it from an earlier moment');
  const seconds = inside.at(-1).t, seed = Number(f.seed), pct = (x) => (x * 100).toFixed(1) + ' %', says = (ok) => ok ? 'PASSES' : 'FAILS';
  // 1. the facts: the page's rows of starts and ends against the recording's
  const stream = f.stream.map(([at, t, x]) => ({ t: (at - open) / 1000, what: t, p: JSON.parse(x) })), snap = stream.findLastIndex((x) => x.what === 's' && x.t <= 0), start = snap >= 0 ? stream[snap] : null, parts = stream.slice(snap + 1).filter((x) => x.what === 'p');
  if (!start || !parts.length) throw new Error('the page heard no snapshot, or no part, of the stream');
  const a = parts[0].p.from, b = Math.min(parts.at(-1).p.to, shown.rec.toUs), within = (r) => r.at > a && r.at <= b, facts = sameFacts(parts.flatMap((x) => x.p.told).filter(within), shown.rec.told.filter(within)), factsOk = facts.share >= BARS.facts;
  console.log(`page against box, ${seconds.toFixed(0)} s, seed ${seed}`);
  console.log(`the facts ${says(factsOk)}: ${facts.both} starts and ends told to both, ${facts.onlyA} to the page alone, ${facts.onlyB} in the recording alone${f.lost ? `; ${f.lost} messages could not be written down` : ''} (bar ${pct(BARS.facts)})`);
  // 2. the decisions of the page's own director
  const page = f.rundown.map((r) => ({ t: r.t0 - f.rundown[0].t0, key: r.key, souls: r.souls, cut: r.cut })).filter((d) => d.t <= seconds), box = await run(shown, { seed, search: f.search, frames: inside, arrived, openMs: open }), d = sameDecisions(page, box.framings), dOk = d.share >= BARS.decisions;
  console.log(`the decisions ${says(dOk)}: ${d.same} of ${d.of} framings the same, at the same frame (bar ${pct(BARS.decisions)}); the same subject ${pct(agree(pageShots(f, open), box.shots, seconds).share)} of the time (no bar: two different seeds reach 90 % too)`);
  if (d.first) { const near = f.log.filter((e) => { const t = e.t - (f.origin + open) / 1000; return t > d.first.t - 4 && t < d.first.t + 1; }).map((e) => `${(e.t - (f.origin + open) / 1000).toFixed(1)} s ${e.ev} ${e.key}`);
    console.log(`they part first at ${d.first.t.toFixed(2)} s: the page goes to ${d.first.a.key}, the box is on ${d.first.b ? `${d.first.b.key} since ${d.first.b.t.toFixed(2)} s` : 'nothing'}; ${near.length ? `the page's own log says just before: ${near.join('; ')}` : 'the page\'s own log says nothing then: no shot was turned down for its picture'}`); }
  // 3. a director that lives on starts and ends: on the page's facts, on the recording's, and with none
  const s = stateAt(shown.rec, a), told = new Map(parts.map((x) => [x.p.to, x.t])); let last = parts[0].t;
  const mine = shown.rec.parts.slice(s.next).map((p) => { last = told.get(p.to) ?? last; return { t: last, p }; }), heard = listener(start.p, parts, inside), read = listener({ nodes: s.nodes, removed: s.removed }, mine, inside), deaf = listener(start.p, parts.map((x) => ({ ...x, p: { ...x.p, told: [] } })), inside);
  const l = sameDecisions(heard, read), none = sameDecisions(read, deaf), sees = none.share < BARS.blind, lOk = sees && l.share >= BARS.decisions;
  console.log(`the listener ${sees ? says(lOk) : 'SAYS NOTHING HERE (too few starts and ends, or they came after the picture)'}: ${l.same} of ${l.of} decisions the same on the page's facts and on the recording's (bar ${pct(BARS.decisions)}); with the facts withheld ${none.same} of ${none.of} (must stay under ${pct(BARS.blind)})`);
  if (o.out) writeFileSync(o.out, JSON.stringify({ passes: factsOk && dOk && lOk, facts, decisions: d, listener: l, withheld: none, page, box: box.framings }));
  if (!(factsOk && dOk && lOk)) process.exitCode = 1;
  return { passes: factsOk && dOk && lOk, facts, decisions: d, listener: l, withheld: none };
}

if (process.argv[1]?.endsWith('replay/page.mjs')) {
  const [what, ...rest] = process.argv.slice(2), o = {}; for (let i = 0; i < rest.length; i += 2) o[rest[i].replace(/^--/, '')] = rest[i + 1];
  if (what === 'film' && o.url && o.out) await film(o); else if (what === 'compare' && o.film && o.rec) await compare(o);
  else { console.error('usage: page.mjs film --url <page> --out <film.json> [--seconds 600] [--query <switches>] [--gpu <device>] | compare --film <film.json> --rec <recording> [--out <json>]'); process.exit(2); }
  process.exit(process.exitCode ?? 0);
}
