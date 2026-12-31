import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { ALLOW, ASK_MS, GL_LOST, askLive, inSummary, notesOf, LIVE_WAIT_MS, arrivalLine, lagS, NO_SOUL_TO_FOLLOW, SKIPPED_AFTER_GL_LOST, SKIPPED_AFTER_LOAD, badResponse, brief, dayMissing, dayOfTick, eventfulDays, feedGaps, feedLine, readFeedGaps, followSoul, glLossWatch, manifestPathFindings, pastShown, settleMisses, settleUploads, siteProbes, verdict, walkBackMiss } from './controls.mjs';
import { keepNodes, namesOf, uploadOf, within } from '../../world-launcher/deploy/ship/walk.mjs';

test('the allow-list is empty: every same-origin 4xx/5xx fails', () => {
  assert.deepEqual(ALLOW, []);
  assert.equal(badResponse({ method: 'GET', path: '/w/eden/v1/world/seq', status: 404 }), true);
  assert.equal(badResponse({ method: 'GET', path: '/w/eden/', status: 200 }), false);
  assert.equal(badResponse({ method: 'GET', path: '/x', status: 404 }, [{ method: 'GET', path: /^\/x$/, status: 404, why: 'test' }]), false);
  assert.equal(badResponse({ method: 'GET', path: '/x', status: 500 }, [{ method: 'GET', path: /^\/x$/, status: 404, why: 'test' }]), true);
});

test('site probes: view-token 401, both asset manifests 200 with a body check, each world /v1/me 401', () => {
  const p = siteProbes(['eden', 'rna-studio']);
  assert.deepEqual(p.map((x) => `${x.method} ${x.path} ${x.want}`), ['POST /v1/account/view-token 401', 'GET /mars-assets/static-manifest.json 200', 'GET /mars-assets/campus-manifest.json 200', 'GET /w/eden/v1/me 401', 'GET /w/rna-studio/v1/me 401']);
  assert.deepEqual(p.filter((x) => x.body).map((x) => x.path), ['/mars-assets/static-manifest.json', '/mars-assets/campus-manifest.json']);
});

test('#6555: a served manifest fails on a sourcePath or localPath key or a string that starts with / or ~', () => {
  const committed = (n) => JSON.parse(readFileSync(new URL(`../../assets/mars-web/${n}`, import.meta.url), 'utf8'));
  assert.deepEqual(manifestPathFindings(committed('static-manifest.json')), []);
  assert.deepEqual(manifestPathFindings(committed('campus-manifest.json')), []);
  assert.deepEqual(manifestPathFindings({ sha256: 'ab', sourcePath: 'x' }), ['key sourcePath']);
  assert.deepEqual(manifestPathFindings({ files: [{ name: 'a', localPath: 'a' }] }), ['key localPath']);
  assert.deepEqual(manifestPathFindings({ files: [{ name: 'a', from: '/srv/a' }] }), ['a string value that is a folder path']);
  assert.deepEqual(manifestPathFindings({ note: '~/example' }), ['a string value that is a folder path']);
  assert.deepEqual(manifestPathFindings({ source: 'existing published campus derivative', renderAt: [40, 0.16, -30] }), []);
});

test('a world fails on any failed step and names it', () => {
  const v = verdict('eden', [{ name: 'Live', ok: true, errors: [] }, { name: 'Back 1 min', ok: false, detail: 'never landed', errors: ['404 GET /s/x'] }]);
  assert.equal(v.ok, false);
  assert.deepEqual(v.failures, ['Back 1 min: never landed | 404 GET /s/x']);
  assert.equal(verdict('eden', [{ name: 'Live', ok: true, errors: [] }]).ok, true);
});

test('steps skipped after a failed load fail the world, named in one line after the load failure', () => {
  const skip = (name) => ({ name, ok: false, skipped: SKIPPED_AFTER_LOAD, detail: SKIPPED_AFTER_LOAD, errors: [] });
  const v = verdict('eden', [{ name: 'load', ok: false, detail: 'no moment drawn in 60 s', errors: [] }, skip('Live'), skip('Pause')]);
  assert.equal(v.ok, false);
  assert.deepEqual(v.failures, ['load: no moment drawn in 60 s', '2 step(s) skipped-after-load-failure: Live, Pause']);
  // a skipped step is never a pass, even alone
  assert.equal(verdict('eden', [{ name: 'load', ok: true, errors: [] }, { ...skip('Live'), ok: true }]).ok, false);
});

test('a lost WebGL context fails the world with one line naming the runner fault and the world, not the timeouts', () => {
  const skip = (name) => ({ name, ok: false, skipped: SKIPPED_AFTER_GL_LOST, detail: SKIPPED_AFTER_GL_LOST, errors: [] });
  const steps = [{ name: 'load', ok: true, errors: [] }, { name: 'Search (Explore)', ok: false, detail: 'locator.waitFor: Timeout 5000ms exceeded', errors: [] }, skip('Follow a Soul')];
  const v = verdict('little-martians-arium', steps, { glLost: 'Search (Explore)' });
  assert.equal(v.ok, false);
  assert.deepEqual(v.failures, [`${GL_LOST} (little-martians-arium, during "Search (Explore)")`]);
  assert.equal(GL_LOST, 'the GPU runner lost the WebGL context');
  // no loss: the steps decide, as before
  assert.deepEqual(verdict('eden', steps.slice(0, 2)).failures, ['Search (Explore): locator.waitFor: Timeout 5000ms exceeded']);
});

test('#7106: a context the page releases itself is no GPU loss; one it did not ask for still is', () => {
  // a stand-in page: two GL context kinds whose getExtension hands out one WEBGL_lose_context per context
  const listeners = {}, lost = [];
  const g = { addEventListener: (t, f) => { (listeners[t] ??= []).push(f); }, __controlsGlLost: () => lost.push(1) };
  const fire = (t, target) => listeners[t].forEach((f) => f({ target }));
  for (const k of ['WebGLRenderingContext', 'WebGL2RenderingContext']) {
    g[k] = class { constructor(canvas) { this.canvas = canvas; this.ext = { loseContext: () => fire('webglcontextlost', canvas) }; } getExtension(n) { return n === 'WEBGL_lose_context' ? this.ext : null; } };
  }
  glLossWatch(g);
  const light = { isConnected: true }, world = { isConnected: true }, gone = { isConnected: false };
  // the arrival light's end: loseContext on a canvas still in the page (fetched twice: wrapped once)
  const gl = new g.WebGL2RenderingContext(light);
  gl.getExtension('WEBGL_lose_context'); gl.getExtension('WEBGL_lose_context').loseContext();
  assert.equal(lost.length, 0);
  // three's forceContextLoss on a WebGL1 context: also the page's own
  new g.WebGLRenderingContext(world).getExtension('WEBGL_lose_context').loseContext();
  assert.equal(lost.length, 0);
  // restored, then lost without the page asking: a GPU loss
  fire('webglcontextrestored', light); fire('webglcontextlost', light);
  assert.equal(lost.length, 1);
  // a GPU loss on a canvas the page never released, and none on a canvas no longer in the page
  fire('webglcontextlost', { isConnected: true }); fire('webglcontextlost', gone);
  assert.equal(lost.length, 2);
  assert.equal(gl.getExtension('OES_texture_float'), null);
});

test('release.yml: the controls job runs on the GPU runner with a hardware SHIP_GPU', () => {
  const y = readFileSync(new URL('../../../.github/workflows/release.yml', import.meta.url), 'utf8');
  const job = y.slice(y.indexOf('\n  controls:\n'), y.indexOf('\n  # feed_only:'));
  assert.match(job, /runs-on: \[self-hosted, souls-timed\]/);
  assert.match(job, /pickHardwareGl/);
  assert.match(job, /SHIP_GPU=/);
});

test('printed errors collapse numbered paths and drop the console copy of a listed response', () => {
  assert.deepEqual(brief(['404 GET /s/w/dev/history/bundles/00020780/index', 'console: Failed to load resource: 404 ()', '404 GET /s/w/dev/history/bundles/00020779/index', '404 GET /w/eden/v1/world/seq']),
    ['404 GET /s/w/dev/history/bundles/N/index (x2)', '404 GET /w/eden/v1/world/seq']);
});

// A page as followSoul reads it: Explore open or not, the Soul rows it lists, the camera a click leaves.
// `ys`: where the first row is at each read (Explore's dialog grows when its location search comes in).
function fakePage({ open = true, souls = [], follows = true, ys = [], searching = 0 } = {}) {
  const st = { open, camera: 'free', pressed: [], y: 0, clickedAt: null };
  const loc = (sel) => ({
    sel,
    first: () => loc(sel),
    locator: () => ({ first: () => ({ textContent: async () => souls[0] }) }),
    isVisible: async () => (sel === 'input.explore-search' ? st.open : false),
    count: async () => (sel === '.explore-soul' && st.open ? souls.length : 0),
    waitFor: async () => { if (!(sel === '.explore-soul' && st.open && souls.length)) throw Error('locator.waitFor: Timeout 10000ms exceeded.'); },
    boundingBox: async () => { if (ys.length) st.y = ys.shift(); return { x: 10, y: st.y }; },
    textContent: async () => (searching-- > 0 ? 'Searching locations…' : '100 of 340 locations'),
  });
  const press = async (l) => {
    st.pressed.push(l.sel);
    if (l.sel === '.explore-open') st.open = true;
    if (l.sel === '.explore-soul') { st.clickedAt = st.y; if (follows) st.camera = 'follow'; }
  };
  const until = async (fn, ms) => { for (let i = 0; i < 50; i++) { const v = await fn(); if (v) return v; } return null; };
  return { st, page: { locator: loc }, helpers: { press, until, camera: async () => st.camera } };
}

test('Follow a Soul: a listed Soul is followed by its name; none listed passes and says so; a dead row fails', async () => {
  let f = fakePage({ open: false, souls: ['Fern'] });
  assert.equal(await followSoul(f.page, f.helpers), 'following Fern');
  assert.deepEqual(f.st.pressed, ['.explore-open', '.explore-soul']);
  // release run of 26 Nov: six worlds whose Explore lists no Soul failed on a 10 s wait for a row
  f = fakePage({ open: false, souls: [] });
  assert.equal(await followSoul(f.page, f.helpers), NO_SOUL_TO_FOLLOW);
  assert.deepEqual(f.st.pressed, ['.explore-open']);
  // Explore never opened: still the timeout, not a pass
  f = fakePage({ open: false, souls: [] });
  await assert.rejects(followSoul(f.page, { ...f.helpers, press: async () => {} }), /Timeout 10000ms/);
  f = fakePage({ souls: ['Fern'], follows: false });
  await assert.rejects(followSoul(f.page, f.helpers), /clicking Fern did not follow \(camera free\)/);
});

test('Follow a Soul clicks the row once Explore has its locations and the row holds still (release 0.138 on Eden)', async () => {
  // the dialog grows as the locations come and the row moves up: the click waits for it to stop
  const f = fakePage({ souls: ['Fern'], searching: 2, ys: [410, 300, 300] });
  assert.equal(await followSoul(f.page, f.helpers), 'following Fern');
  assert.equal(f.st.clickedAt, 300);
});

test('release.yml: publish needs the controls job, which runs after the engine move', () => {
  const y = readFileSync(new URL('../../../.github/workflows/release.yml', import.meta.url), 'utf8');
  assert.match(y, /needs: \[preflight, ship, v2-move, eyes, eden-check, controls, look\]/);
  assert.match(y, /needs\.controls\.result == 'success'/);
  assert.match(y, /controls:\n    needs: \[preflight, ship, v2-move\]/);
  assert.match(y, /node tools\/test-harness\/e2e-controls\/controls\.mjs/);
});

// #5144's walk-back: a world still for days has no index for them, and the page's walk asks each on its way back.
const BASE = '/s/w/x/history/';
const ix = (day) => `${BASE}bundles/${String(day).padStart(8, '0')}/index`;
const held = (...days) => days.map((d) => ({ path: ix(d), line: `404 GET ${ix(d)}` }));
const reads = (o) => new Map([[BASE, new Map(Object.entries(o).map(([d, s]) => [Number(d), s]))]]);
const noEvents = async () => false;

test('a world still for several days: the walk-back misses before the first found day pass', async () => {
  // Back 1 min on day 20790: 20790, 20789 and 20788 have no index (still), 20787 has one (its last bundle)
  const r = reads({ 20790: 404, 20789: 404, 20788: 404, 20787: 200 });
  assert.deepEqual(await settleMisses(held(20790, 20789, 20788), r, { nowDay: 20790, eventful: noEvents }), []);
  // a later step reads only today's again (the worker keeps the days before): still a miss over the same still days
  assert.deepEqual(await settleMisses(held(20790), r, { nowDay: 20790, eventful: noEvents }), []);
  // a created world, in its own day 3 after two still days (world time from its start, v2/docs/time.md rule 1)
  assert.deepEqual(await settleMisses(held(3, 2), reads({ 3: 404, 2: 404, 1: 200 }), { nowDay: 3, eventful: noEvents }), []);
  assert.equal(walkBackMiss(20789, reads({ 20790: 404, 20789: 404, 20788: 404, 20787: 200 }).get(BASE)), true);
});

test('a real day\'s index missing still fails', async () => {
  const r = reads({ 20790: 404, 20789: 404, 20788: 404, 20787: 200 });
  // 20789 had public events: it wrote bundles, so its index is real and missing
  const busy = async (base, day) => base === BASE && day === 20789;
  assert.deepEqual(await settleMisses(held(20790, 20789, 20788), r, { nowDay: 20790, eventful: busy }),
    [`404 GET ${ix(20789)} (a day with public events, or its event list could not be read: its index is missing)`]);
  assert.equal(walkBackMiss(20789, r.get(BASE), { eventful: true }), false);
  // the walk found no index at all: it ran past the world's first day
  assert.deepEqual(await settleMisses(held(2, 1, 0), reads({ 2: 404, 1: 404, 0: 404 }), { eventful: noEvents }), held(2, 1, 0).map((h) => h.line));
  // a day after the world's own today (#5140: a created world in day 0 asked for day 1)
  assert.deepEqual(await settleMisses(held(1), reads({ 0: 200, 1: 404 }), { nowDay: 0, eventful: noEvents }), [`404 GET ${ix(1)}`]);
  // a day between the found day and the miss never read: not the walk
  assert.deepEqual(await settleMisses(held(5), reads({ 5: 404, 3: 200 }), { nowDay: 5, eventful: noEvents }), [`404 GET ${ix(5)}`]);
});

test('#10682: a day that has had no event yet has no counts; a day with events has', async () => {
  const at = (day) => `${BASE}history/everyone/counts/day/${String(day).padStart(8, '0')}`;
  // the response's line and the browser's own about it, as a step holds them
  const miss = (day) => [`404 GET ${at(day)}`, `console: Failed to load resource (${at(day)})`].map((line) => ({ path: at(day), line }));
  // day 5 has just begun and nothing has happened in it; no index was read, for the panel asks for the counts alone
  assert.deepEqual(await settleMisses(miss(5), new Map(), { nowDay: 5, eventful: noEvents }), []);
  const asked = [], busy = async (base, day) => { asked.push([base, day]); return day === 4; };
  assert.deepEqual(await settleMisses([...miss(5), ...miss(4)], new Map(), { nowDay: 5, eventful: busy }),
    miss(4).map((h) => `${h.line} (a day with public events, or its event list could not be read: its counts are missing)`));
  assert.deepEqual(asked[0], [BASE, 5], 'asked of the world\'s own history');
  assert.deepEqual(await settleMisses(miss(6), new Map(), { nowDay: 5, eventful: noEvents }), miss(6).map((h) => h.line), 'a day after the world\'s own today');
});

test('#10682: only a 404 of the event list says that a day had no event', async () => {
  const path = `${BASE}history/everyone/counts/day/00000005`, miss = [{ path, line: `404 GET ${path}` }], asked = [];
  const quiet = async (...answers) => {
    const eventful = eventfulDays('https://x.test', async (url) => { asked.push(url); const a = answers.length > 1 ? answers.shift() : answers[0]; if (!a) throw Error('no answer'); return { status: a }; });
    return [await settleMisses(miss, new Map(), { nowDay: 5, eventful }), await settleMisses(miss, new Map(), { nowDay: 5, eventful })].map((x) => x.length === 0);
  };
  assert.deepEqual(await quiet(404), [true, true]);
  assert.deepEqual(await quiet(200), [false, false]);
  assert.deepEqual(await quiet(500), [false, false], 'a list that could not be read');
  assert.deepEqual(await quiet(0), [false, false], 'no answer at all');
  assert.deepEqual(await quiet(404, 200), [true, false], 'the list came while the walk ran');
  assert.deepEqual(await quiet(500, 404), [false, true], 'a failed read is not remembered');
  assert.equal(asked[0], `https://x.test${BASE}history/everyone/events/00000005`);
});

test('#10682: the browser\'s line about a day\'s file is held for a 404 alone; a load that broke off stays an error', () => {
  const at = (path) => `https://x.test${path}`, counts = `${BASE}history/everyone/counts/day/00000005`, gone = 'Failed to load resource: the server responded with a status of 404 ()';
  assert.equal(dayMissing(gone, at(counts), 'x.test'), counts);
  assert.equal(dayMissing(gone, at(ix(5)), 'x.test'), ix(5));
  assert.equal(dayMissing('Failed to load resource: net::ERR_CONNECTION_RESET', at(counts), 'x.test'), null);
  assert.equal(dayMissing('Failed to load resource: the server responded with a status of 500 ()', at(counts), 'x.test'), null);
  assert.equal(dayMissing(gone, at(counts), 'other.test'), null, 'another site');
  assert.equal(dayMissing(gone, at(`${BASE}history/everyone/counts/year/0000`), 'x.test'), null, 'a year\'s counts');
  assert.equal(dayMissing(gone, '', 'x.test'), null);
});

test('a tick is 50 ms of world time', () => {
  assert.equal(dayOfTick(0), 0);
  assert.equal(dayOfTick(86_400 * 20 - 1), 0);
  assert.equal(dayOfTick(86_400 * 20), 1);
});

test('#6353: the feed check names each release item whose changelog link has no entry, following `next`', async () => {
  const rel = (id, v) => ({ id, kind: 'release', title: `Soul ${v}`, url: `https://soul.test/changelog#v${v}` });
  const html = '<h2 id="v0.157">0.157</h2><h3 id="v0.157-h">x</h3><h2 id="v0.156">0.156</h2>';
  const pages = { '': { items: [rel('f1', '0.131'), { id: 'f2', kind: 'service', title: 'Hello', url: 'https://soul.test/changelog#v0.1' }], next: 'f2' },
    f2: { items: [rel('f3', '0.156'), rel('f4', '0.157')], next: 'f4' }, f4: { items: [], next: 'f4' } };
  const get = async (url) => {
    const u = new URL(url);
    if (u.pathname === '/changelog') return { ok: true, text: async () => html };
    return { ok: true, json: async () => pages[u.searchParams.get('after') ?? ''] };
  };
  const gaps = await readFeedGaps('https://soul.test', get);
  assert.deepEqual(gaps, { releases: 3, missing: ['f1 Soul 0.131'] });
  assert.equal(feedLine(gaps), 'feed: 3 release items, 1 without a changelog entry: f1 Soul 0.131');
  assert.equal(feedLine(feedGaps([rel('f4', '0.157')], html)), 'feed: 1 release items, 0 without a changelog entry');
});

test('#8042: the load waits for Live within the arrival bound and records the last tick and its lag', async () => {
  const { ARRIVAL_CATCH_MS } = await import('../../../apps/web/src/start/arrival-catching.ts');
  assert.ok(LIVE_WAIT_MS >= ARRIVAL_CATCH_MS && LIVE_WAIT_MS <= ARRIVAL_CATCH_MS + 10000);
  const now = 1_800_000_000_000, tick = (now - 2500) / 50;
  assert.equal(lagS(tick, now), 2.5);
  assert.equal(arrivalLine({ pill: 'Live', tick }, 12_300, now), `Live 12.3 s after the first moment (last drawn tick ${tick}, 2.5 s behind)`);
  const behind = (now - 95_000) / 50;
  assert.equal(arrivalLine({ pill: 'Catching up', tick: behind }, 65_000, now), `not Live 65.0 s after the first moment: the pill reads "Catching up" (last drawn tick ${behind}, 95.0 s behind)`);
  assert.equal(arrivalLine({ pill: null, tick: null }, 65_000, now), 'not Live 65.0 s after the first moment: the pill reads "" (no tick drawn)');
});

// A moment of the past asks for the models it was made of. The world's creator may have taken some of them away since.
const WORLD = 'https://sim.stub/w/camp/', fileOf = (c) => `1220${c.repeat(64)}`, asked = (c, status = 404, page = WORLD) => { const url = `${page}v2/uploads/${fileOf(c)}`; return { say: `${status} GET ${new URL(url).pathname}`, status, file: uploadOf(url, WORLD) }; };
const lineOf = (c) => { const console = 'Failed to load resource: the server responded with a status of 404 ()'; return { say: `console: ${console}`, console, file: fileOf(c) }; };
/** The world as it is now, on a page opened live: it opens from the last base state (`tent`, `couch`), and `tent` was taken away since. */
function liveNow() {
  const kind = (id, c) => ({ id, kind: 'souls:kind', defines: `camp:${id}@1`, entry: new TextEncoder().encode(JSON.stringify({ kind: `camp:${id}`, looks: { model: `upload:${fileOf(c)}` } })) });
  const host = { Worker: class extends EventTarget {}, __simConfig: {}, __soulsEntity: { layer: { model: { entities: new Map([['t', { id: 't', def: 'tree@1' }]]), resolvedDef: () => undefined } } } };
  keepNodes(host);
  const reader = new host.Worker('reader.js');
  for (const data of [{ t: 'snapshot', s: { nodes: [kind('tent', 'a'), kind('couch', 'b')], removed: [] } }, { t: 'part', p: { nodes: [], removed: ['tent'] } }]) reader.dispatchEvent(Object.assign(new Event('message'), { data }));
  return (files) => namesOf(files, host);
}

test('a moment of the past asks for a file its creator took away: a note, with the browser\'s own line about it', async () => {
  assert.deepEqual(await settleUploads([asked('a'), lineOf('a')], liveNow()), { errors: [], retired: [fileOf('a')] });
  const noted = new Set(); await settleUploads([asked('a')], liveNow(), noted);
  const late = await settleUploads([lineOf('a'), lineOf('b')], liveNow(), noted);
  assert.deepEqual(late.errors.length, 1, 'the line that comes a step late is not an error; one about a file never noted is');
});

test('a file the world still names now fails the step, and says who names it', async () => {
  const r = await settleUploads([asked('a'), lineOf('a'), asked('b'), lineOf('b')], liveNow());
  assert.deepEqual(r.retired, [fileOf('a')]);
  assert.deepEqual(r.errors.map((e) => e.slice(0, 40)), [`404 GET /w/camp/v2/uploads/${fileOf('b')}`.slice(0, 40), lineOf('b').say.slice(0, 40)]);
  assert.match(r.errors[0], /still named by camp:couch@1/);
});

test('a file that was never there and that only the replayed moment names is a note too: the live world cannot tell it from one taken away', async () => {
  assert.deepEqual(await settleUploads([asked('c')], liveNow()), { errors: [], retired: [fileOf('c')] });
});

test('a world that cannot be asked, another status and another world\'s file: each stays an error', async () => {
  for (const ask of [async () => null, async () => { throw new Error('the page closed'); }]) {
    const r = await settleUploads([asked('a')], ask);
    assert.deepEqual(r.retired, []); assert.match(r.errors[0], /could not be asked/);
  }
  assert.deepEqual((await settleUploads([asked('a', 503)], liveNow())).retired, []);
  assert.equal(asked('a', 404, 'https://sim.stub/w/eden/').file, null, 'not this world\'s: never held back, it fails as every other 404');
  assert.deepEqual(await settleUploads([], () => assert.fail('nothing to ask')), { errors: [], retired: [] });
});

/** A page that asks for a moment of the past, on a clock of its own: `at(ms)` is what it shows then. */
function pastPage(at, notice = () => null) {
  let t = 0;
  return { view: async () => at(t), notLoaded: async () => notice(t), now: () => t, wait: async (ms) => { t += ms; } };
}
const LOADING = { pres: 'live', tick: 900, pill: 'Loading…' }, SHOWN = { pres: 'history', tick: 10, pill: 'Recorded · 1:12:00 AM' }, past = (v) => v.pres === 'history';

test('a moment of the past is waited for past the old limit while the page says Loading', async () => {
  assert.deepEqual(await pastShown(pastPage((t) => (t < 3000 ? LOADING : SHOWN)), past, 25000, 60000), { ...SHOWN, s: '3.0 s', slow: false });
  assert.deepEqual(await pastShown(pastPage((t) => (t < 40000 ? LOADING : SHOWN)), past, 25000, 60000), { ...SHOWN, s: '40.0 s', slow: true });
});

test('a page that is not loading fails at the old limit, and one that stops loading without the moment soon after', async () => {
  const live = { ...LOADING, pill: 'Live' };
  assert.equal((await pastShown(pastPage(() => live), past, 25000, 60000)).none, 'after 25.3 s: presentation live, tick 900, pill "Live"');
  assert.equal((await pastShown(pastPage((t) => (t < 30000 ? LOADING : live)), past, 25000, 60000)).none, 'after 32.0 s: presentation live, tick 900, pill "Live"');
});

test('a page that loads for ever fails at the upper end, and one that says it could not load fails at once', async () => {
  assert.equal((await pastShown(pastPage(() => LOADING), past, 25000, 60000)).none, 'after 60.3 s: presentation live, tick 900, pill "Loading…"');
  assert.deepEqual(await pastShown(pastPage(() => LOADING, (t) => (t < 30000 ? null : 'This moment could not be loaded')), past, 25000, 60000), { bad: 'This moment could not be loaded' });
});

test('a moment that came late and a file taken away are notes: in the summary, and the world still passes', () => {
  const steps = [{ name: 'load', ok: true, errors: [] }, { name: 'From the start', ok: true, errors: [], slow: '40.0 s' }, { name: 'Link to this moment', ok: true, errors: [], slow: '61.5 s', retired: [fileOf('a')] }];
  const notes = ['From the start: shown after 40.0 s (slow)', 'Link to this moment: shown after 61.5 s (slow)', `Link to this moment: 1 file(s) of the world's own not there (404) that the world as it is now names nowhere: ${fileOf('a')}`];
  assert.deepEqual(notesOf(steps), notes);
  assert.deepEqual(inSummary(verdict('camp', steps)), { slug: 'camp', ok: true, failures: [], notes });
  assert.deepEqual(inSummary(verdict('camp', steps.slice(0, 1))), { slug: 'camp', ok: true, failures: [] }, 'no notes: no word of them');
});

/** The live world's page on a clock of its own: opens in `opens` ms, is Live at `liveAt`, and answers `ask(ms)`. */
function livePage({ opens = 0, liveAt = 0, ask }) {
  let t = 0; const seen = { asked: [], closed: 0 };
  return { seen, page: { open: async () => { t += opens; }, live: async () => t >= liveAt, ask: async () => { seen.asked.push(t); return ask(t); }, close: async () => { seen.closed++; } },
    clock: { now: () => t, wait: async (ms) => { t += ms; } } };
}

test('the live world is asked once it is Live, again while a name stands, and all of it within one limit', async () => {
  const f = fileOf('a'), named = { [f]: ['camp:tent@1'] }, free = { [f]: [] };
  const at = async (o, more) => { const p = livePage(o); return { names: await askLive(p.page, [f], { ...p.clock, ...more }), ...p.seen }; };
  assert.equal(ASK_MS, 170_000);
  assert.deepEqual(await at({ opens: 60000, liveAt: 100000, ask: (t) => (t < 112000 ? named : free) }), { names: free, asked: [105000, 110000, 115000], closed: 1 }, 'slow to open, then Live: there is time to ask');
  const still = await at({ ask: () => named });
  assert.deepEqual([still.names, still.asked.at(-1), still.closed], [named, 30000, 1], 'a name that stands: 30 s of asking');
  assert.deepEqual(await at({ opens: 100000, liveAt: Infinity, ask: () => free }), { names: null, asked: [], closed: 1 }, 'never Live');
  let n = 0;
  assert.deepEqual((await at({ ask: () => (n++ ? null : named) })).names, named, 'a question without an answer: the last answer counts');
  const late = await at({ opens: 100000, liveAt: 160000, ask: () => named });
  assert.deepEqual([late.names, late.asked.at(-1), late.closed], [named, 170000, 1], 'Live just before the end: no asking past the limit');
});

test('a live page that hangs, or fails, is given up at the limit and closed', async () => {
  const f = fileOf('a'), never = () => new Promise(() => {}); let closed = 0;
  const page = { open: async () => {}, live: async () => true, ask: async () => ({ [f]: [] }), close: async () => { closed++; } }, clock = { limit: 30, wait: async () => {} };
  for (const hung of [{ open: never }, { live: never }, { ask: never }]) assert.equal(await askLive({ ...page, ...hung }, [f], clock), null);
  await assert.rejects(askLive({ ...page, open: async () => { throw new Error('no such page'); } }, [f], clock), /no such page/);
  assert.equal(closed, 4);
  // it opens only after the limit, and then fails: it is closed all the same
  let there = false, left = 0, opened;
  const slow = { ...page, open: () => new Promise((_, no) => { opened = () => { there = true; no(new Error('too late')); }; }), close: async () => { if (there) left++; } };
  assert.equal(await askLive(slow, [f], clock), null); assert.equal(left, 0);
  opened(); await new Promise((yes) => setTimeout(yes, 5)); assert.equal(left, 1);
});

test('within: the answer, or null at the limit; its timer goes with the answer', async () => {
  const timers = () => process.getActiveResourcesInfo().filter((x) => x === 'Timeout').length, before = timers();
  assert.equal(await within(Promise.resolve('here'), 20_000), 'here');
  await assert.rejects(within(Promise.reject(new Error('gone')), 20_000), /gone/);
  assert.equal(timers(), before);
  assert.equal(await within(new Promise(() => {}), 5), null);
});
