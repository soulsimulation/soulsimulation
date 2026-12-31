#!/usr/bin/env node
// The controls gate: every main control in a world page's header, clicked in real headless Chromium, on every moved world.
// Time (Gene, 24 Nov): the header's one time control is the pill; every time control is pressed inside the panel it opens.
// A release once shipped with Sign in and "Back 1 min" broken on /w/eden/ and no gate noticed; this is the gate that would
// have. It only clicks: it never submits a form, never signs in and never changes a world, so it is safe against production.
//
//   node tools/test-harness/e2e-controls/controls.mjs [--origin https://soul.game] [--slugs eden,rna-studio]
//        [--out .local/e2e-controls/<time>] [--concurrency 2]
//
// Without --slugs it walks every listed world whose page config carries `v2Stream` (moved to the new engine).
// A world fails on any failed step, any console error on the page's own origin, or any 4xx/5xx answered by the page's own
// origin. The only exceptions: ALLOW below, the day indexes of still days (settleMisses), and a file of the world's own that its
// creator took away (settleUploads): a note. A moment of the past that came, but slowly, is a note too (notesOf).
// Per world: <out>/<slug>/verdict.json and one screenshot per step; <out>/summary.json for the run. Exit 0 = every world and site probe passed, 1 = something failed, 2 = usage.
// Playwright comes from apps/web (ship/browser.mjs; SHIP_PLAYWRIGHT_FROM overrides). SHIP_GPU=<label> uses the release
// eyes' hardware GL launch; unset, Playwright's own Chromium, headless.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isMain } from '../../lib/is-main.mjs';
import { chromium, launchOptions } from '../../world-launcher/deploy/ship/browser.mjs';
import { keepNodes, namesOf, sortErrors, uploadOf, within } from '../../world-launcher/deploy/ship/walk.mjs';
import { changelogAnchors, releaseAnchor } from '../../world-launcher/feed.mjs';
import { ARRIVAL_CATCH_MS } from '../../../apps/web/src/start/arrival-catching.ts';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');

/** Same-origin requests that answer 4xx/5xx BY DESIGN. Each entry needs a reason; keep it empty if at all possible.
 *  { method: 'GET', path: /^\/example$/, status: 404, why: '…' } */
export const ALLOW = [];

/** Should this same-origin error response fail the world? */
export function badResponse({ method, path, status }, allow = ALLOW) {
  if (status < 400) return false;
  return !allow.some((a) => (!a.method || a.method === method) && a.path.test(path) && (!a.status || a.status === status));
}

/** A world day's bundle index, as the page's history worker asks for it: `<history base>bundles/<day>/index`. */
export const DAY_INDEX = /^(.*\/history\/)bundles\/(\d{8})\/index$/;
/** A world day's event counts, as the time panel's bars ask for them (apps/web/src/v2-engine/history-activity.ts). */
export const DAY_COUNTS = /^(.*\/history\/)history\/everyone\/counts\/day\/(\d{8})$/;
const DAY_US = 86_400_000_000, TICK_US = 50_000;

/** #5144: the page's history walk (apps/web/src/v2-engine/history-keys.ts `walk`, v2/docs/archive.md rule 8) asks for a
 *  day's index and, when the day has none, goes on to the day before, back to the newest day that has one. A world still
 *  for days wrote no index for them, so each is a 404 the walk expects. A 404 for `day` is such a miss when:
 *  - the page found an index below it (`reads`, day -> the last status seen for this world: 200 on the nearest day read
 *    below it, every day between read and 404). A walk that found none ran past the world's first day: it fails;
 *  - the day is not after the world's own today (`nowDay`): no walk asks for one (#5140); and
 *  - the world had no public event that day (`eventful` false): a day with one wrote a bundle, so its index is real and
 *    missing. Its event index (`history/everyone/events/<day>`) is the check's own read of that, a lower bound: a day
 *    whose record was only motion has none, and its missing index passes. */
export function walkBackMiss(day, reads, { nowDay = Infinity, eventful = false } = {}) {
  if (day > nowDay || eventful) return false;
  for (let d = day - 1; d >= 0; d--) {
    const s = reads.get(d);
    if (s === 200) return true;
    if (s !== 404) return false;
  }
  return false;
}

/** The world day of a tick (50 ms) of world time. */
export const dayOfTick = (tick) => Math.floor((tick * TICK_US) / DAY_US);

/** #8042: how long the load step waits, from the first moment drawn, for the pill to read Live. A cold arrival says
 *  Catching up until its picture is at now, and never longer than ARRIVAL_CATCH_MS of drawing (arrival-catching.ts); the
 *  slack covers the page's own first-draw stamp, a little after ours. Release 0.184 read the pill once, 3 s after the
 *  first moment, and failed a world that reached Live later in the same run. */
export const LIVE_WAIT_MS = ARRIVAL_CATCH_MS + 5000;

/** How far a moved world's tick (world time, 50 ms each, since the epoch) is behind `nowMs`, in seconds. */
export const lagS = (tick, nowMs) => (nowMs - (tick * TICK_US) / 1000) / 1000;

/** The load step's arrival line: how long after the first moment the pill read Live (or that it never did within the
 *  wait), with the last drawn tick and how far it was behind the runner's clock then. `v` the last look ({pill, tick}),
 *  `waitedMs` since the first moment, `nowMs` the clock when `v` was read. */
export function arrivalLine(v, waitedMs, nowMs) {
  const at = v?.tick != null ? `last drawn tick ${v.tick}, ${lagS(v.tick, nowMs).toFixed(1)} s behind` : 'no tick drawn';
  const s = (waitedMs / 1000).toFixed(1);
  return v?.pill === 'Live' ? `Live ${s} s after the first moment (${at})` : `not Live ${s} s after the first moment: the pill reads "${v?.pill ?? ''}" (${at})`;
}

/** Whether a world's day had a public event, asked of its event list (`history/everyone/events/<day>`): only a 404 says no. A
 *  list that answers anything else, or nothing, counts as yes, so no missing file passes for want of an answer. Only a list
 *  that is there is remembered: one may come while the walk runs. */
export function eventfulDays(origin, get = fetch) {
  const there = new Set();
  return async (base, day) => {
    const url = `${origin}${base}history/everyone/events/${String(day).padStart(8, '0')}`;
    if (there.has(url)) return true;
    const status = await get(url).then((r) => r.status).catch(() => 0);
    if (status === 200) there.add(url);
    return status !== 404;
  };
}

/** The path of a day's own file on `host` that the browser's console line `text` about `url` says is not there, else null. Only
 *  a 404's line: a load that broke off has no response, so its line is its only sign and stays an error. */
export function dayMissing(text, url, host) {
  if (!/^Failed to load resource: the server responded with a status of 404\b/.test(text)) return null;
  try { const u = new URL(url); return u.host === host && (DAY_INDEX.test(u.pathname) || DAY_COUNTS.test(u.pathname)) ? u.pathname : null; } catch { return null; }
}

/** A step's held errors for a day's own files (`held`: [{path, line}], a 404 and its console line), settled at the step's end
 *  against the world's reads: the lines that still count. `eventful(base, day)` reads whether the day had a public event. A
 *  day's counts are written with its events: a day that has had none yet has neither, and the time panel draws no bars. */
export async function settleMisses(held, reads, { nowDay = Infinity, eventful }) {
  const out = [];
  for (const h of held) {
    const c = DAY_COUNTS.exec(h.path);
    if (c) {
      if (Number(c[2]) > nowDay) out.push(h.line);
      else if (await eventful(c[1], Number(c[2]))) out.push(`${h.line} (a day with public events, or its event list could not be read: its counts are missing)`);
      continue;
    }
    const m = DAY_INDEX.exec(h.path);
    const day = Number(m[2]), r = reads.get(m[1]) ?? new Map();
    if (!walkBackMiss(day, r, { nowDay })) { out.push(h.line); continue; }
    if (await eventful(m[1], day)) out.push(`${h.line} (a day with public events, or its event list could not be read: its index is missing)`);
  }
  return out;
}

/** A step's 404s for uploads of the world's own, and the browser's own lines about them (`met`: walk.mjs sortErrors), settled
 *  against the world as it is now: `ask(files)` says who names each of them there (walk.mjs namesOf). A file that nothing names
 *  any more was taken away by the world's creator: a moment of the past still asks for it, and there is nothing to mend in
 *  the page. It comes back in `retired`, a loud note. One that is still named, or that nobody could be asked about, stays an error.
 *  What this cannot tell apart: a file that was never there and that only the replayed moment names is a note as well.
 *  `noted`: the files noted so far in this world; the browser's own line about one of them may come a step after its 404. */
export async function settleUploads(all, ask, noted = new Set()) {
  const met = all.filter((x) => x.status || !noted.has(x.file)), files = [...new Set(met.filter((x) => x.status === 404).map((x) => x.file))];
  const r = sortErrors(met, files.length ? await ask(files).catch(() => null) : {});
  for (const f of r.retired) noted.add(f);
  return r;
}

/** The one limit of a question to the live world: opening its page, waiting until that is Live, and asking. */
export const ASK_MS = 170_000;

/** Who names `files` in the world as it is now (walk.mjs namesOf), or null when nobody could be asked within `limit`. The page
 *  opens from the world's last base state and is then told what changed since: it is asked once it is Live, and while a name
 *  stands, again for 30 s; the last answer counts. `open(ms)`, `live()`, `ask()` and `close()` are the page's; `now` and `wait`: a test's own clock. */
export async function askLive({ open, live, ask, close }, files, { limit = ASK_MS, now = Date.now, wait = sleep } = {}) {
  const end = now() + limit, left = (most) => Math.max(1, Math.min(most, end - now())); let names = null, over = false;
  const talk = async () => {
    try { await open(left(limit)); } finally { if (over) await close().catch(() => {}); }   // it opened after all: `close` below came too early
    while (!await live()) { if (now() >= end) return; await wait(250); }
    for (const till = Math.min(end, now() + 30000); now() < till;) {
      await wait(left(5000)); names = await within(ask().catch(() => null), left(20000)) ?? names;
      if (names && files.every((f) => !names[f].length)) return;
    }
  };
  try { await within(talk(), limit); return names; } finally { over = true; await within(close().catch(() => {}), 10000); }
}

/** Waits for a moment of the past on a page: `soft` ms, then on only while the page itself still says Loading, `hard` ms at
 *  most. Why: the page's reader checks the whole public state again after each change of a recorded minute, so one crowded
 *  minute of a big world takes it up to half a minute, after the download, with nothing new arriving; the page's pill is
 *  the only sign of it. Making the reader faster is a task of its own. Answers the view that `ok` takes, with `s`, the
 *  seconds it took, and `slow` where that is over `soft`; or `none`, what stood there instead; or `bad`, the page's own
 *  words that it could not load. `now` and `wait`: a test's own clock. */
export async function pastShown({ view, notLoaded, now = Date.now, wait = sleep }, ok, soft, hard) {
  const t0 = now();
  for (let quiet = 0; ;) {
    const bad = await notLoaded(); if (bad) return { bad };
    const v = await view(), ms = now() - t0, s = `${(ms / 1000).toFixed(1)} s`;
    if (ok(v)) return { ...v, s, slow: ms > soft };
    quiet = /Loading/.test(v.pill ?? '') ? 0 : quiet + 1;
    if (ms > hard || (ms > soft && quiet > 8)) return { none: `after ${s}: presentation ${v.pres}, tick ${v.tick}, pill "${v.pill}"` };
    await wait(250);
  }
}
const took = (v) => `, shown after ${v.s}${v.slow ? ' (slow)' : ''}`;
/** The note about a moment that came, but past the old limit. */
export const slowLine = (s) => `shown after ${s} (slow)`;

/** The note about files a creator took away, in one line. */
export const retiredLine = (files) => `${files.length} file(s) of the world's own not there (404) that the world as it is now names nowhere: ${files.join(', ')}`;

/** A world's notes: what passed, and whoever reads the run should know. In the log, in summary.json, and as the run's warnings. */
export const notesOf = (steps) => steps.flatMap((s) => [...(s.slow ? [slowLine(s.slow)] : []), ...(s.retired ? [retiredLine(s.retired)] : [])].map((n) => `${s.name}: ${n}`));

/** A world's line in summary.json, from its verdict: `notes` only where there are any. */
export const inSummary = ({ slug, ok, failures, steps = [] }) => { const notes = notesOf(steps); return { slug, ok, failures, ...(notes.length ? { notes } : {}) }; };

/** #6555: what a served asset manifest must not hold: a key named sourcePath or localPath, or a string value that
 *  starts with `/` or `~` (a folder path). Names what was found, never the value. */
export function manifestPathFindings(value) {
  const out = new Set();
  const visit = (v) => {
    if (typeof v === 'string') { if (/^[/~]/.test(v)) out.add('a string value that is a folder path'); }
    else if (Array.isArray(v)) v.forEach(visit);
    else if (v && typeof v === 'object') for (const [k, x] of Object.entries(v)) { if (k === 'sourcePath' || k === 'localPath') out.add(`key ${k}`); visit(x); }
  };
  visit(value);
  return [...out];
}

/** The site-level probes Sign in depends on: [{name, method, path, want, body?}]. `body(json)` → findings; any fails. */
export const siteProbes = (slugs) => [
  { name: 'view-token without a token', method: 'POST', path: '/v1/account/view-token', want: 401 },
  { name: 'static asset manifest', method: 'GET', path: '/mars-assets/static-manifest.json', want: 200, body: manifestPathFindings },
  { name: 'campus asset manifest', method: 'GET', path: '/mars-assets/campus-manifest.json', want: 200, body: manifestPathFindings },
  ...slugs.map((s) => ({ name: `${s} /v1/me unauthenticated`, method: 'GET', path: `/w/${s}/v1/me`, want: 401 })),
];

/** #6353: the feed's release items whose changelog link names no entry on the changelog page, by id and title. The net
 *  for the feed's own rule (feed.mjs shippedFrom), so a release only warns on it. */
export function feedGaps(items, changelogHtml) {
  const anchors = changelogAnchors(changelogHtml), releases = items.filter((i) => i?.kind === 'release');
  return { releases: releases.length, missing: releases.filter((i) => { const v = releaseAnchor(i); return v && !anchors.has(v); }).map((i) => `${i.id} ${i.title}`) };
}
export const feedLine = ({ releases, missing }) => `feed: ${releases} release items, ${missing.length} without a changelog entry${missing.length ? `: ${missing.join(', ')}` : ''}`;

/** The whole feed (following `next`) and the changelog page, read from `origin`: feedGaps of the two. */
export async function readFeedGaps(origin, get = fetch) {
  const items = [];
  for (let after = '', n = 0; n < 50; n++) {
    const d = await get(`${origin}/v1/feed?limit=100${after ? `&after=${after}` : ''}`).then((r) => (r.ok ? r.json() : Promise.reject(Error(`feed ${r.status}`))));
    items.push(...(d.items ?? []));
    if (!d.items?.length || !d.next || d.next === after) break;
    after = d.next;
  }
  const html = await get(`${origin}/changelog`, { headers: { accept: 'text/html' } }).then((r) => (r.ok ? r.text() : Promise.reject(Error(`changelog ${r.status}`))));
  return feedGaps(items, html);
}

/** Errors as printed: numbered paths collapsed (`/bundles/N/index` once, with a count), and a console "Failed to load
 *  resource" dropped where its response is already listed. verdict.json keeps every error as seen. */
export function brief(errors) {
  const counts = new Map();
  for (const e of errors) {
    if (/^console: Failed to load resource/.test(e)) continue;
    const k = e.replace(/\/\d+(?=\/|\s|$)/g, '/N'); counts.set(k, (counts.get(k) ?? 0) + 1);
  }
  return [...counts].map(([k, n]) => (n > 1 ? `${k} (x${n})` : k));
}

/** What a step not run because its world's `load` step failed is marked with. It is not a pass: the world fails. */
export const SKIPPED_AFTER_LOAD = 'skipped-after-load-failure';

/** 0.156: the GPU runner lost the page's WebGL context, and the world failed on search and follow timeouts that read as
 *  a code fault. A loss on a connected canvas (a canvas torn down on purpose is not one: client-errors.ts) now fails the
 *  world with this one line instead, so the release owner can tell a runner fault from a code fault. */
export const GL_LOST = 'the GPU runner lost the WebGL context';
export const SKIPPED_AFTER_GL_LOST = 'skipped-after-webgl-context-lost';
/** #7106: a page may release a context itself (`WEBGL_lose_context.loseContext()`, as three's forceContextLoss and the
 *  arrival light's end do, on a canvas still in the page). Chromium then fires the same `webglcontextlost` as for a GPU
 *  fault, so from the day this check began watching (#6319) every world "lost" its context as its arrival light ended. An init script (runs in the page, so
 *  self-contained): it notes each canvas whose context the page released, and calls `__controlsGlLost` only for a loss
 *  the page did not ask for on a connected canvas. `g` is the page's global (a stand-in in the tests). */
export function glLossWatch(g = globalThis) {
  const released = new WeakSet(), wrapped = new WeakSet();
  for (const P of [g.WebGLRenderingContext?.prototype, g.WebGL2RenderingContext?.prototype]) {
    if (!P) continue;
    const get = P.getExtension;
    P.getExtension = function (name) {
      const ext = get.call(this, name), canvas = this.canvas;
      if (ext && String(name).toLowerCase() === 'webgl_lose_context' && !wrapped.has(ext)) {
        wrapped.add(ext);
        const lose = ext.loseContext;
        ext.loseContext = function () { released.add(canvas); return lose.call(this); };
      }
      return ext;
    };
  }
  g.addEventListener('webglcontextrestored', (e) => released.delete(e.target), true);
  g.addEventListener('webglcontextlost', (e) => { if (e.target?.isConnected && !released.has(e.target)) g.__controlsGlLost?.(); }, true);
}
/** Calls `onLost` when any page of the Playwright context `ctx` loses a WebGL context on a connected canvas that the page
 *  did not release itself (glLossWatch). */
export async function watchGlLoss(ctx, onLost) {
  await ctx.exposeBinding('__controlsGlLost', () => onLost());
  await ctx.addInitScript(glLossWatch);
}

/** A world's verdict from its steps and the errors seen on its own origin. Steps skipped after a failed load are named
 *  in one line, after the load's own failure. `glLost`: the step during which the page lost its WebGL context; the
 *  world then fails with that one line, whatever the steps say. */
export function verdict(slug, steps, { glLost = null } = {}) {
  if (glLost) return { slug, ok: false, glLost, failures: [`${GL_LOST} (${slug}, during "${glLost}")`], steps };
  const failures = steps.filter((s) => !s.ok && !s.skipped).map((s) => `${s.name}: ${[s.detail, ...brief(s.errors)].filter(Boolean).join(' | ')}`);
  const skipped = steps.filter((s) => s.skipped);
  if (skipped.length) failures.push(`${skipped.length} step(s) ${SKIPPED_AFTER_LOAD}: ${skipped.map((s) => s.name).join(', ')}`);
  return { slug, ok: failures.length === 0 && skipped.length === 0, failures, steps };
}

/** What Follow a Soul says when the world's Explore lists no Soul. It passes, as Places does with no places: there is no
 *  control to press. A Soul listed that does not follow still fails. */
export const NO_SOUL_TO_FOLLOW = 'no Soul listed in Explore: nothing to follow';

/** Follow a Soul: open Explore (a place clicked closes it), click its first Soul, the camera follows it. A world whose
 *  Explore lists none (it lists only bodies a Soul drives, from the new engine's stream) gets NO_SOUL_TO_FOLLOW instead
 *  of a 10 s wait for a row that never comes. `camera()` reads the page's camera mode. */
export async function followSoul(page, { press, until, camera }) {
  const search = page.locator('input.explore-search');
  if (!await search.isVisible()) await press(page.locator('.explore-open').first());
  const soul = page.locator('.explore-soul').first();
  try { await soul.waitFor({ state: 'visible', timeout: 10000 }); } catch (e) {
    if (await search.isVisible() && !await page.locator('.explore-soul').count()) return NO_SOUL_TO_FOLLOW;
    throw e;
  }
  // Explore searches its locations again each time it opens. When they come, the centred dialog grows and its Soul rows
  // move up, so a click aimed before that lands where the row was (release 0.138 on Eden: Explore stayed open, the camera
  // free). Click once the search is done and the row has held still for 250 ms; a row that never settles is clicked anyway.
  const searching = page.locator('.explore-modal [aria-live=polite]').first();
  await until(async () => {
    if (/searching/i.test(await searching.textContent({ timeout: 1000 }).catch(() => '') ?? '')) return false;
    const a = await soul.boundingBox(); await sleep(250); const b = await soul.boundingBox();
    return !!a && !!b && a.x === b.x && a.y === b.y;
  }, 10000);
  const name = (await soul.locator('b').first().textContent())?.trim();
  await press(soul);
  if (!await until(async () => (await camera()) === 'follow', 20000)) throw Error(`clicking ${name} did not follow (camera ${await camera()})`);
  return `following ${name}`;
}

const arg = (argv, k, d) => { const i = argv.indexOf(`--${k}`); return i >= 0 ? argv[i + 1] : d; };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function movedSlugs(origin) {
  const list = await fetch(`${origin}/__sim/worlds.json`).then((r) => r.json());
  const out = [];
  for (const w of list.worlds ?? []) {
    if (w.unlisted || !w.slug) continue;
    const html = await fetch(`${origin}/w/${w.slug}/`).then((r) => r.text()).catch(() => '');
    if (/"v2Stream":"\/s\//.test(html)) out.push(w.slug);
  }
  return out;
}

export async function probeSite(origin, slugs) {
  const res = [];
  for (const p of siteProbes(slugs)) {
    const { status, findings } = await fetch(origin + p.path, { method: p.method, headers: p.method === 'POST' ? { 'content-type': 'application/json' } : {}, body: p.method === 'POST' ? '{}' : undefined })
      .then(async (r) => ({ status: r.status, findings: p.body && r.status === p.want ? await r.json().then(p.body, () => ['not JSON']) : [] }))
      .catch(() => ({ status: 0, findings: [] }));
    const { body: _, ...row } = p;
    res.push({ ...row, status, ...(findings.length ? { findings } : {}), ok: status === p.want && !findings.length });
  }
  return res;
}

async function walkWorld(browser, origin, slug, dir) {
  mkdirSync(dir, { recursive: true });
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  await ctx.grantPermissions(['clipboard-read', 'clipboard-write'], { origin });   // #9874: the link button says Copied only when the link was copied
  const host = new URL(origin).host;
  let errs = [], held = [], uploads = []; const noted = new Set();
  const ownUpload = (url) => uploadOf(url, `${origin}/w/${slug}/`);
  // Day indexes read, per history base: day -> the last status. A 404 for one, or for a day's counts, is held to the step's end.
  const reads = new Map(), eventful = eventfulDays(origin);
  const watch = (page) => {
    page.on('console', (m) => {
      if (m.type() !== 'error' || new URL(page.url()).host !== host) return;
      const line = `console: ${m.text().slice(0, 200)}${m.location()?.url ? ` (${m.location().url.replace(origin, '').slice(0, 120)})` : ''}`;
      const p = dayMissing(m.text(), m.location()?.url ?? '', host), file = ownUpload(m.location()?.url ?? '');
      if (p) held.push({ path: p, line }); else if (file) uploads.push({ say: line, console: m.text(), file }); else errs.push(line);
    });
    page.on('pageerror', (e) => { if (new URL(page.url()).host === host) errs.push(`pageerror: ${String(e?.message ?? e).slice(0, 200)}`); });
    page.on('response', (r) => {
      let u; try { u = new URL(r.url()); } catch { return; }
      if (u.host !== host) return;
      const x = { method: r.request().method(), path: u.pathname, status: r.status() };
      const d = DAY_INDEX.exec(x.path);
      if (d && (x.status === 200 || x.status === 404)) {
        if (!reads.has(d[1])) reads.set(d[1], new Map());
        reads.get(d[1]).set(Number(d[2]), x.status);
        if (x.status === 404) { held.push({ path: x.path, line: `${x.status} ${x.method} ${x.path}` }); return; }
      }
      if (x.status === 404 && DAY_COUNTS.test(x.path)) { held.push({ path: x.path, line: `${x.status} ${x.method} ${x.path}` }); return; }
      const file = x.method === 'GET' && x.status === 404 ? ownUpload(r.url()) : null;
      if (file) uploads.push({ say: `${x.status} ${x.method} ${x.path}`, status: x.status, file });
      else if (badResponse(x)) errs.push(`${x.status} ${x.method} ${x.path}`);
    });
  };
  ctx.on('page', watch);
  // GL_LOST: any of the world's pages losing its WebGL context on a connected canvas is noted with the step running then
  let current = 'load', glLost = null;
  await watchGlLoss(ctx, () => { glLost ??= current; });
  const page = await ctx.newPage();
  const steps = [];
  // The world's own today: the newest tick drawn, run on by the wall since (world time runs at the wall's pace).
  let seen = null;
  const nowDay = () => (seen ? dayOfTick(seen.tick + (Date.now() - seen.at) / 50) : Infinity);
  const look = (p = page) => p.evaluate(() => { const d = document.querySelector('.viewer-history')?.dataset ?? {}; return { pres: d.viewerPresentation ?? null, tick: d.viewerTick ? Number(d.viewerTick) : null, camera: document.querySelector('[data-camera]')?.dataset.camera ?? null, pill: document.querySelector('.time-pill')?.textContent?.trim() ?? null, clock: document.querySelector('.time-panel-clock')?.textContent?.trim() ?? null }; }).catch(() => ({}));
  const view = async (p = page) => { const v = await look(p); if (v.tick != null && (!seen || v.tick > seen.tick)) seen = { tick: v.tick, at: Date.now() }; return v; };
  const notLoaded = (p = page) => p.evaluate(() => [...document.querySelectorAll('.warn, [role=status], .explore-note')].map((e) => e.textContent?.trim() ?? '').find((t) => /could not be loaded|temporarily unavailable/i.test(t)) ?? null).catch(() => null);
  const until = async (fn, ms, every = 250) => { const end = Date.now() + ms; let v; while (Date.now() < end) { v = await fn(); if (v) return v; await sleep(every); } return null; };
  // Who names these files in the world as it is now: asked of a page of its own, opened live, for this one may show the past.
  const namedNow = (files) => {
    let c, now;
    return askLive({
      open: async (ms) => {
        const end = Date.now() + ms;
        c = await browser.newContext({ viewport: { width: 1440, height: 900 } });
        await c.addInitScript(keepNodes);
        now = await c.newPage(); await now.goto(`${origin}/w/${slug}/`, { waitUntil: 'domcontentloaded', timeout: Math.max(1, end - Date.now()) });
      },
      live: async () => { const v = await look(now); return v.pres === 'live' && v.pill === 'Live'; },
      ask: () => now.evaluate(namesOf, files),
      close: async () => { await c?.close(); },
    }, files);
  };
  // A world whose page never loaded has nothing to click: its remaining steps are skipped (and fail the world) instead
  // of each waiting out its own timeouts, so one stuck world costs its load step, not 20 minutes.
  let loadFailed = false, slow = null;   // slow: how long this step's moment took, where that was past the old limit
  const step = async (name, fn) => {
    if (loadFailed || glLost) {
      const why = glLost ? SKIPPED_AFTER_GL_LOST : SKIPPED_AFTER_LOAD;
      const s = { name, ok: false, skipped: why, ms: 0, detail: why, errors: [] };
      steps.push(s); console.log(`[${slug}] skip ${name}: ${why}`);
      return s;
    }
    current = name; errs = []; slow = null; const t0 = Date.now(); let detail = null, ok = true;
    try { detail = (await fn()) ?? null; } catch (e) { ok = false; detail = String(e?.message ?? e).split('\n')[0].slice(0, 240); }
    await sleep(300);
    const h = held; held = [];
    errs.push(...await settleMisses(h, reads, { nowDay: nowDay(), eventful }));
    const u = uploads; uploads = [];
    const { errors: missing, retired } = await settleUploads(u, namedNow, noted);
    errs.push(...missing);
    const shot = `${String(steps.length + 1).padStart(2, '0')}-${name.replace(/[^a-z0-9]+/gi, '-').toLowerCase()}.png`;
    await page.screenshot({ path: join(dir, shot) }).catch(() => {});
    const s = { name, ok: ok && errs.length === 0, ms: Date.now() - t0, detail, errors: [...new Set(errs)], ...(slow ? { slow } : {}), ...(retired.length ? { retired } : {}), shot };
    steps.push(s); const shown = brief(s.errors);
    console.log(`[${slug}] ${s.ok ? 'ok  ' : 'FAIL'} ${name}${detail ? `: ${detail}` : ''}${shown.length ? ` [${shown.join(' | ')}]` : ''}`);
    for (const n of notesOf([s])) console.log(`[${slug}] NOTE ${n}`);
    if (glLost === name) console.log(`[${slug}] ${GL_LOST} during "${name}"`);
    return s;
  };
  const fail = (m) => { throw Error(m); };
  // Controls are pressed with `force`: the bar re-renders every tick, so Playwright's "stable" wait can time out on a
  // working button. A press waits for the button to be shown and enabled (a busy page disables "Back 1 min" while it
  // loads) and is tried up to 3 times. Only the click is retried: each step then waits for its result (a menu, a
  // moment, a form), so a dead button still fails, and every 4xx/5xx and console error still counts.
  const press = async (loc, tries = 3) => {
    let last;
    for (let i = 0; i < tries; i++) {
      try {
        await loc.waitFor({ state: 'visible', timeout: 15000 });
        await until(() => loc.isEnabled().catch(() => false), 15000);
        await loc.click({ force: true, timeout: 10000 });
        return;
      } catch (e) { last = e; await sleep(1000); }
    }
    throw last;
  };
  const escape = async () => { await page.keyboard.press('Escape'); await sleep(300); };
  // The time panel: the pill opens it; every time control is a button inside it (none is in the header).
  const panel = page.locator('.time-panel');
  const openPanel = async () => {
    if (await panel.isVisible().catch(() => false)) return;
    await press(page.locator('.time-pill').first());
    if (!await until(() => panel.isVisible().catch(() => false), 5000)) fail('the time pill opened no panel');
  };
  const moment = async (name) => { await openPanel(); return panel.getByRole('button', { name, exact: true }); };
  // nothing time-related in the header but the pill
  const headerTime = () => page.evaluate(() => [...document.querySelectorAll('.hud-status button, .hud-status input, .viewer-status button, .viewer-status input')]
    .filter((e) => !e.classList.contains('time-pill')).map((e) => e.getAttribute('aria-label') || e.textContent?.trim() || e.tagName)).catch(() => []);
  const back = async (label) => {
    const before = await view();
    if (before.tick == null) fail('no moment shown before the click');
    const url = page.url();
    await press(await moment('Back 1 min'));
    const landed = await until(async () => { const v = await view(); const bad = await notLoaded(); if (bad) return { bad }; return v.pres === 'history' && v.tick < before.tick && !/Loading/.test(v.pill ?? '') ? v : null; }, 25000);
    if (!landed) fail(`${label}: never landed on an earlier moment (presentation ${(await view()).pres})`);
    if (landed.bad) fail(`${label}: "${landed.bad}"`);
    if (page.url() !== url) fail(`${label}: the page navigated (${url} -> ${page.url()})`);
    // 1 min = 60 s of world time; playback runs on between the two reads, so it lands a little under a minute back
    const back = (before.tick - landed.tick) * 0.05;
    if (back < 50 || back > 70) fail(`${label}: moved ${back.toFixed(1)} s, not about 60`);
    if (!/^(Earlier|Recorded) · /.test(landed.pill ?? '')) fail(`${label}: the pill reads "${landed.pill}"`);
    return `tick ${before.tick} -> ${landed.tick} (${back.toFixed(1)} s); clock ${landed.clock}; pill "${landed.pill}"`;
  };

  let arrival = null;
  const load = await step('load', async () => {
    await page.goto(`${origin}/w/${slug}/`, { waitUntil: 'domcontentloaded', timeout: 45000 });
    if (!await until(async () => (await view()).tick != null, 60000)) fail('no moment drawn in 60 s');
    // #8042: wait for the viewer's Live within the arrival bound, not a fixed pause; the Live step judges what is shown
    const t0 = Date.now();
    const v = await until(async () => { const x = await view(); return x.pill === 'Live' ? x : null; }, LIVE_WAIT_MS) ?? await view();
    arrival = arrivalLine(v, Date.now() - t0, Date.now());
    return `presentation ${v.pres}; ${arrival}`;
  });
  loadFailed = !load.ok;
  await step('Live', async () => {
    const extra = await headerTime();
    if (extra.some((t) => /back|link|start|live|pause|play|preview|×|range|moment/i.test(t))) fail(`time controls in the header: ${extra.join(', ')}`);
    const pill = (await view()).pill;
    if (pill !== 'Live') fail(`the pill reads "${pill}", not "Live"${arrival ? ` (load: ${arrival})` : ''}`);
    await openPanel();
    const shown = await panel.locator('button').allTextContents();
    if (await panel.locator('input[aria-label="Preview hour"]').count()) fail('the panel still has the time-of-day preview');
    await escape();
    if (await panel.isVisible().catch(() => false)) fail('Escape left the panel open');
    return `pill "${pill}"; panel: ${shown.join(', ')}`;
  });
  await step('Pause', async () => {
    await press(await moment('Pause'));
    const v = await until(async () => { const x = await view(); return x.pres === 'history' && /^(Earlier|Recorded) · /.test(x.pill ?? '') ? x : null; }, 25000);
    if (!v) fail(`Pause did not hold the moment (presentation ${(await view()).pres})`);
    await sleep(2500);
    const after = await view();
    if (after.tick !== v.tick) fail(`the clock moved while paused (tick ${v.tick} -> ${after.tick})`);
    return `held at ${after.clock}; pill "${after.pill}"`;
  });
  await step('Play', async () => {
    const before = await view();
    await press(await moment('Play'));
    const v = await until(async () => { const x = await view(); return x.tick > before.tick ? x : null; }, 10000);
    if (!v) fail('Play did not move the clock');
    return `${before.clock} -> ${v.clock}`;
  });
  await step('Back 1 min', () => back('Back 1 min'));
  await step('Back again', () => back('Back again'));
  await step('From the start', async () => {
    const before = await view();
    await press(await moment('From the start'));
    const landed = await pastShown({ view, notLoaded }, (v) => v.pres === 'history' && v.tick != null && v.tick < (before.tick ?? Infinity), 25000, 60000);
    if (landed.none) fail(`never landed on the first moment, ${landed.none}`);
    if (landed.bad) fail(`"${landed.bad}"`);
    if (landed.slow) slow = landed.s;
    return `tick ${landed.tick}${took(landed)}`;
  });
  await step('Link to this moment', async () => {
    const b = await moment('Link to this moment');
    await press(b);
    const link = await until(() => page.evaluate(() => document.querySelector('[data-moment-link]')?.getAttribute('data-moment-link') || null), 5000);
    if (!link) fail('no link was made');
    const said = await page.evaluate(() => document.querySelector('[data-moment-link]')?.textContent?.trim() ?? null);
    if (said !== 'Copied') fail(`the button says "${said}", not "Copied"`);
    const want = Math.floor(Number(new URLSearchParams(new URL(link).hash.slice(1)).get('t')) / 50000);
    const tab = await ctx.newPage();
    try {
      await tab.goto(link, { waitUntil: 'domcontentloaded', timeout: 45000 });
      const v = await pastShown({ view: () => view(tab), notLoaded: () => notLoaded(tab) }, (x) => x.tick != null && x.pres === 'history' && !/Loading/.test(x.pill ?? ''), 45000, 90000);
      if (v.none) fail(`the link's tab never showed the moment, ${v.none}`);
      if (v.bad) fail(`the link's tab: "${v.bad}"`);
      if (v.slow) slow = v.s;
      // it plays on from the moment: within a few seconds after it, never before
      const off = (v.tick - want) * 0.05;
      if (off < -1 || off > 15) fail(`the link's tab shows ${off.toFixed(1)} s from the linked moment`);
      await tab.screenshot({ path: join(dir, 'moment-link-tab.png') }).catch(() => {});
      return `new tab at tick ${v.tick} (${off.toFixed(1)} s after the link's ${want}); pill "${v.pill}"${took(v)}`;
    } finally { await tab.close().catch(() => {}); }
  });
  await step('Return to live', async () => {
    await press(await moment('Return to live'));
    const v = await until(async () => { const x = await view(); return x.pres === 'live' && x.pill === 'Live' ? x : null; }, 20000);
    if (!v) fail(`never back to live (pill "${(await view()).pill}")`);
    await escape();
    return `pill "${v.pill}"`;
  });
  await step('Broadcast menu', async () => {
    await press(page.locator('button[aria-label="Camera modes and help"]').first());
    await page.locator('[role=dialog][aria-label="Camera modes and help"]').waitFor({ state: 'visible', timeout: 5000 });
    await escape();
  });
  await step('Sound toggle', async () => {
    await press(page.locator('button[aria-label="Audio"]').first());
    const sw = page.locator('[role=dialog][aria-label="Audio"] [role=switch]').first();
    await sw.waitFor({ state: 'visible', timeout: 5000 });
    const a = (await sw.textContent())?.trim();
    await sw.click(); await sleep(300);
    const b = (await sw.textContent())?.trim();
    await sw.click(); await sleep(300);
    await escape();
    if (a === b) fail(`the switch did not change ("${a}")`);
    return `${a} -> ${b} -> back`;
  });
  await step('Search (Explore)', async () => {
    await press(page.locator('.explore-open').first());
    await page.locator('input.explore-search').waitFor({ state: 'visible', timeout: 5000 });
    return `${await page.locator('.explore-soul').count()} Souls listed`;
  });
  await step('Places', async () => {
    const bad = await until(() => notLoaded(), 3000);
    if (bad) fail(`"${bad}"`);
    const places = page.locator('.explore-locations button');
    const n = await places.count();
    if (!n) return 'no places listed';
    await press(places.first());
    return `${n} places; clicked the first`;
  });
  await step('Follow a Soul', () => followSoul(page, { press, until, camera: async () => (await view()).camera }));
  if (!loadFailed) await escape();
  await step('New Soul', async () => {
    await press(page.locator('.bring-agent-open').first());
    await page.locator('section.bring-agent').waitFor({ state: 'visible', timeout: 5000 });
    await escape();
  });
  await step('Sign in', async () => {
    const form = () => until(async () => {
      for (const f of page.frames()) {
        const n = await f.locator('input[type=email]:visible, input[name=identifier]:visible, input[name=emailAddress]:visible, input[autocomplete=username]:visible').count().catch(() => 0);
        if (n) return true;
      }
      return false;
    }, 15000, 500);
    await press(page.locator('.account-sign-in').first());
    if (await form()) { const u = new URL(page.url()); return `sign-in form at ${u.host}${u.pathname}`; }
    // the click may open the account panel first, with its own Sign in
    const again = page.locator('[role=dialog] button:has-text("Sign in"), dialog button:has-text("Sign in")').first();
    if (await again.count()) { await again.click({ timeout: 10000 }).catch(() => {}); if (await form()) { const u = new URL(page.url()); return `sign-in form at ${u.host}${u.pathname} (via the account panel)`; } }
    const u = new URL(page.url());
    fail(`no sign-in form; the page is ${u.host}${u.pathname}`);
  });
  await ctx.close().catch(() => {});
  const v = verdict(slug, steps, { glLost });
  writeFileSync(join(dir, 'verdict.json'), JSON.stringify({ ...v, origin, at: new Date().toISOString() }, null, 1) + '\n');
  return v;
}

export async function main(argv = process.argv.slice(2)) {
  const origin = arg(argv, 'origin', 'https://soul.game').replace(/\/$/, '');
  const out = resolve(arg(argv, 'out', join(ROOT, '.local/e2e-controls', new Date().toISOString().replace(/[:.]/g, '-'))));
  const concurrency = Math.max(1, Number(arg(argv, 'concurrency', 2)));
  const slugs = arg(argv, 'slugs', null)?.split(',').filter(Boolean) ?? await movedSlugs(origin);
  if (!slugs.length) { console.error('controls: no moved worlds found (--slugs a,b)'); return 2; }
  mkdirSync(out, { recursive: true });
  console.log(`controls: ${origin}, ${slugs.length} world(s): ${slugs.join(' ')}; out ${out}`);
  const site = await probeSite(origin, slugs);
  for (const p of site) console.log(`[site] ${p.ok ? 'ok  ' : 'FAIL'} ${p.method} ${p.path} -> ${p.status} (want ${p.want})${p.findings ? `: ${p.findings.join(', ')}` : ''}`);
  // #6353: a warning, never a failure: a served release item without a changelog entry announces a release that never shipped
  const feed = await readFeedGaps(origin).catch((e) => ({ error: String(e?.message ?? e) }));
  console.log(feed.error ? `feed: not read (${feed.error})` : feedLine(feed));
  if (process.env.GITHUB_ACTIONS && feed.missing?.length) console.log(`::warning::${feedLine(feed)}`);
  const browser = await chromium().launch(process.env.SHIP_GPU ? launchOptions([]) : { headless: true });
  const worlds = [], queue = [...slugs];
  await Promise.all(Array.from({ length: Math.min(concurrency, slugs.length) }, async () => {
    for (let s; (s = queue.shift());) {
      try { worlds.push(await walkWorld(browser, origin, s, join(out, s))); }
      catch (e) { worlds.push(verdict(s, [{ name: 'walk', ok: false, detail: String(e?.message ?? e).split('\n')[0], errors: [] }])); }
    }
  }));
  await browser.close().catch(() => {});
  worlds.sort((a, b) => slugs.indexOf(a.slug) - slugs.indexOf(b.slug));
  const ok = site.every((p) => p.ok) && worlds.every((w) => w.ok);
  const summary = { origin, at: new Date().toISOString(), ok, site, feed, worlds: worlds.map(inSummary) };
  writeFileSync(join(out, 'summary.json'), JSON.stringify(summary, null, 1) + '\n');
  console.log(`\ncontrols: ${ok ? 'PASS' : 'FAIL'}`);
  for (const p of site) if (!p.ok) console.log(`  site: ${p.method} ${p.path} -> ${p.status}, want ${p.want}`);
  for (const w of worlds) for (const f of w.failures) console.log(`  ${w.slug}: ${f}`);
  for (const w of summary.worlds) for (const n of w.notes ?? []) { console.log(`  NOTE ${w.slug}, ${n}`); if (process.env.GITHUB_ACTIONS) console.log(`::warning::${w.slug}, ${n}`); }
  // in the release run, the annotation says it in one line: a runner fault, not a code fault
  if (process.env.GITHUB_ACTIONS) for (const w of worlds) if (w.glLost) console.log(`::error::${w.failures[0]}`);
  console.log(`summary: ${join(out, 'summary.json')}`);
  return ok ? 0 : 1;
}

if (isMain(import.meta.url)) process.exit(await main());
