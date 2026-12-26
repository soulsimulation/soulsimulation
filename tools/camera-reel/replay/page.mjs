// camera-reel/replay/page.mjs: does the box film what the page films? The page writes down its seed, each frame it drew (its
// clock and the world's tick), when each part of the stream reached it, and its rundown; the box then runs on exactly those.
//
//   film:     node tools/camera-reel/replay/page.mjs film --url <the world's page> --seconds 600 --out <film.json> [--query 'director=stories'] [--gpu <device>]
//   compare:  node tools/camera-reel/replay/page.mjs compare --film <film.json> --rec <recording of the same minutes> [--even 10]
//
// Nothing of the page is changed: the seed and the arrivals are heard by a script that runs before the page's own.
import { readFileSync, writeFileSync } from 'node:fs';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { resolvePlaywright } from '../../playtest/lib/platform.mjs';
import { worldArrived } from '../../playtest/lib/arrival.mjs';

/** In the page, before its scripts. Broadcast's seed is `Date.now()` when it is made: each place in the code that asks for the
 *  date is kept once with its first answer (the place is found again in the file, `seedOf`). */
function listen() {
  const kept = (window.__replay = { dates: [], parts: [], frames: [], origin: performance.timeOrigin }), date = Date.now, seen = new Set();
  Date.now = () => {
    const v = date();
    if (performance.now() < 180_000) { const at = /((?:https?|blob):[^\s)]+):(\d+):(\d+)/.exec((new Error().stack ?? '').split('\n')[2] ?? ''); if (at && !seen.has(at[0])) { seen.add(at[0]); kept.dates.push({ v, url: at[1], line: +at[2], col: +at[3] }); } }
    return v;
  };
  const Real = window.Worker;
  window.Worker = class extends Real { constructor(...a) { super(...a); this.addEventListener('message', ({ data: m }) => { const p = m?.t === 'part' ? m.p : null; if (p && Number.isFinite(p.to)) kept.parts.push([performance.now(), p.to]); }); } };
  const raf = window.requestAnimationFrame.bind(window), each = () => { if (kept.frames.length < 20_000) { kept.frames.push(performance.now()); raf(each); } };
  raf(each);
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
    const got = await page.evaluate(() => ({ ...window.__replay, rundown: window.__soulsRundown, log: window.__soulsBroadcastLog ?? [], cuts: window.__soulsBroadcastCuts ?? [], search: location.search }));
    const seed = await seedOf(got.dates, (u) => page.evaluate((x) => fetch(x).then((r) => r.text()), u));
    writeFileSync(o.out, JSON.stringify({ format: 'broadcast-page/1', seed, start, rows, fields: frame, ...got, dates: got.dates.length }));
    console.log(`seed ${seed ?? 'NOT FOUND'}, ${rows.length} frames, ${got.parts.length} parts, ${got.rundown.length} framings${got.rundown.length >= 400 ? ' (THE LIST IS FULL: its first ones are gone)' : ''}`);
    if (seed === null) process.exitCode = 1;
    return { seed };
  } finally { await browser.close(); }
}

/** A film's clock: seconds from its first framing. The camera log begins a little after Broadcast; the frames before are the
 *  page's own animation frames, their ticks counted back at 20 a second from the first one logged. */
export function clockOf(f) {
  const open = f.rundown[0].t0 * 1000 - f.origin, rows = f.rows.map(([t, tick]) => [f.start + t, tick]).filter(([, k]) => Number.isFinite(k)), first = rows[0];
  const before = f.frames.filter((at) => at >= open - 1 && at < first[0] - 1).map((at) => [at, first[1] - (first[0] - at) / 50]);
  const frames = [...before, ...rows.filter(([at]) => at >= open - 1)].map(([at, tick]) => ({ t: (at - open) / 1000, tick })).filter((x, i, l) => !i || x.t > l[i - 1].t);
  if (frames[0]) frames[0].t = 0; // (the film opens with it)
  return { open, frames, arrived: f.parts.map(([at, to]) => ({ t: (at - open) / 1000, to })) };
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

export async function compare(o) {
  const f = JSON.parse(readFileSync(o.film, 'utf8')), { load } = await import('./recording.mjs'), { Shown, run } = await import('./box.mjs');
  const { open, frames, arrived } = clockOf(f), shown = new Shown(load(o.rec)), least = shown.rec.fromUs / 50_000, inside = frames.filter((x) => x.tick >= least && x.tick < shown.last - 1);
  if (inside[0] !== frames[0]) throw new Error('the recording begins after the page did: take it from an earlier moment');
  const seconds = inside.at(-1).t, page = pageShots(f, open), seed = Number(f.seed), search = f.search, box = await run(shown, { seed, search, frames: inside, arrived });
  const { share, first } = agree(page, box.shots, seconds), pct = (x) => (x * 100).toFixed(1) + ' %';
  console.log(`page against box, ${seconds.toFixed(0)} s, seed ${seed}: the same subject ${pct(share)} of the time (aim 90 %)`);
  if (first) { const near = f.log.filter((e) => { const t = e.t - (f.origin + open) / 1000; return t > first.t - 4 && t < first.t + 1; }).map((e) => `${(e.t - (f.origin + open) / 1000).toFixed(1)} s ${e.ev} ${e.key}`);
    console.log(`they part first at ${first.t.toFixed(1)} s: the page has ${lead(first.a)} (${first.a?.key}, ${first.a?.why}), the box ${lead(first.b)} (${first.b?.key}, ${first.b?.why})`);
    console.log(near.length ? `what the page's own log says just before: ${near.join('; ')}` : 'the page\'s own log says nothing then: no shot was turned down for its picture'); }
  const even = {}; for (const fps of [10, 20, 30, 60]) even[fps] = (await run(shown, { seed, search, fps, openS: (inside[0].tick - Math.ceil(least)) / 20, seconds })).shots;
  for (const fps of [10, 20, 30, 60]) console.log(`the box on the page's frames against itself at ${fps} even frames a second: ${pct(agree(box.shots, even[fps], seconds).share)}`);
  if (o.out) writeFileSync(o.out, JSON.stringify({ share, first, page, box: box.shots, even }));
  return { share, first };
}

if (process.argv[1]?.endsWith('replay/page.mjs')) {
  const [what, ...rest] = process.argv.slice(2), o = {}; for (let i = 0; i < rest.length; i += 2) o[rest[i].replace(/^--/, '')] = rest[i + 1];
  if (what === 'film' && o.url && o.out) await film(o); else if (what === 'compare' && o.film && o.rec) await compare(o);
  else { console.error('usage: page.mjs film --url <page> --out <film.json> [--seconds 600] [--query <switches>] [--gpu <device>] | compare --film <film.json> --rec <recording> [--out <json>]'); process.exit(2); }
  process.exit(process.exitCode ?? 0);
}
