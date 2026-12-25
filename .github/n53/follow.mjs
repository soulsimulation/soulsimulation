// Trial, never merged: a creator's edits on a local test world, followed in one open page (fake minds).
//   node follow.mjs <job.json> <out folder> <work folder>     job: { template, rounds, what, query }
import { spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { startOldPage } from '../playtest/arena/new-engine/old-page.mjs';
import { resolvePlaywright } from '../playtest/lib/platform.mjs';
import { shot, waitLive, watchConsole } from '../first-day/page.mjs';

const take = async () => ({ release: () => {} });
const job = JSON.parse(readFileSync(process.argv[2], 'utf8')), out = resolve(process.argv[3]), work = resolve(process.argv[4]);
const t0 = Date.now(), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const say = (...a) => console.log('      ' + ((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a);
const facts = { commit: job.commit, client: job.client, template: job.template, rows: [], floor: [], errors: [] };
const save = () => writeFileSync(join(out, 'table.json'), JSON.stringify(facts, null, 1));
const SRC = resolve(process.env.SOUL_CLIENT_SRC), GOD = join(SRC, 'creator/souls-god.mjs'), PKG = process.env.V2_REPLICA_PKG;
const home = join(work, 'home/.souls');
const env = { PATH: process.env.PATH, HOME: join(work, 'home'), SOULS_HOME: home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake', TMPDIR: process.env.TMPDIR,
  // job.profile: where the client's time goes (its commands and its background process), as Node writes it at their end
  ...(job.profile ? { NODE_OPTIONS: `--cpu-prof --cpu-prof-dir=${join(out, 'prof')}` } : {}) };
const lastJson = (t) => { for (const l of String(t).trim().split('\n').reverse()) { try { return JSON.parse(l); } catch { /* not JSON */ } } return null; };

function node(args, { timeoutMs = 200_000, onText } = {}) {
  return new Promise((ok) => {
    const start = Date.now(), p = spawn(process.execPath, args, { env, cwd: work, stdio: ['ignore', 'pipe', 'pipe'] });
    let o = '', e = '';
    const t = setTimeout(() => p.kill('SIGKILL'), timeoutMs);
    p.stdout.on('data', (d) => { o += d; onText?.(o); });
    p.stderr.on('data', (d) => { e += d; });
    p.on('close', (code) => { clearTimeout(t); ok({ code, start, end: Date.now(), out: o, err: e, answer: lastJson(o) }); });
  });
}
const god = (...words) => node([GOD, ...words.map(String)]);
const wants = (w) => !job.what || job.what.split(',').includes(w);

// ---- before the page's own code: every message of its stream reader is stamped as it reaches the page ----------------------
function early() {
  const now = () => performance.timeOrigin + performance.now(), F = window.__f = { told: [], earlies: [], sockets: 0, parts: [], diffs: [], frames: [], loaf: [], ptr: 0 };
  const Own = window.Worker;
  window.Worker = class extends Own {
    constructor(...a) {
      super(...a);
      this.addEventListener('message', (e) => {
        const m = e.data;
        if (m?.t === 'pointer') { F.ptr++; return; }
        if (m?.t === 'early') { F.earlies.push({ at: now(), n: m.e.nodes.length, gone: m.e.removed.length }); return; }
        if (m?.t !== 'part') return;
        F.parts.push({ at: now(), n: m.p.number, from: m.p.from, to: m.p.to, over: m.p.early && [m.p.early.nodes.length, m.p.early.removed.length], nodes: m.p.nodes.map((x) => x.id).slice(0, 80), count: m.p.nodes.length, removed: m.p.removed.slice(0, 80), bytes: m.p.bytes });
        if (F.parts.length > 400) F.parts.splice(0, 200);
      });
    }
  };
  const OwnS = window.WebSocket;
  window.WebSocket = class extends OwnS { constructor(...a) { super(...a); F.sockets++; this.addEventListener('message', (e) => { if (typeof e.data === 'string' && e.data.includes('"edited"')) F.told.push(now()); }); } };
  try { new PerformanceObserver((l) => { for (const e of l.getEntries()) F.loaf.push({ at: performance.timeOrigin + e.startTime, ms: Math.round(e.duration), render: Math.round(e.startTime + e.duration - e.renderStart), scripts: e.scripts?.map((x) => [x.invoker?.slice(0, 40), Math.round(x.duration)]) }); }).observe({ type: 'long-animation-frame', buffered: true }); } catch { /* not here */ }
}
// ---- once it is live: the layer's own steps -------------------------------------------------------------------------------
function hook() {
  const w = window, F = w.__f, now = () => performance.timeOrigin + performance.now(), s = w.__soulsEntity, L = s.layer;
  const own = L.applyDiff;
  L.applyDiff = function (d) {
    const t = now(), r = own.call(this, d);
    if (d.diff.upserts.length || d.diff.removes.length || d.diff.world || d.ground) F.diffs.push({ made: d.at, at: t, ms: now() - t, up: d.diff.upserts.length, gone: d.diff.removes.length, ids: d.diff.upserts.map((e) => e.id).slice(0, 60), goneIds: d.diff.removes.slice(0, 60), defs: d.diff.defs.length, ground: !!d.ground });
    return r;
  };
  const watch = () => {
    let prev = performance.now();
    const step = () => {
      const t = performance.now(), a = w.__arm;
      if (a) {
        a.frames++; if (t - prev > a.worst) { a.worst = t - prev; a.worstAt = now(); }
        const info = s.renderer.info;
        F.frames.push([Math.round(now()), +(t - prev).toFixed(1), info.render.calls, info.programs?.length ?? 0, L.staticRevision, w.__batches ? w.__batches() : null]);
        try {
          if (a.kind === 'land') { if (a.first === null && L.groundAt(...a.ground) !== null) a.first = a.done = now(); }
          else if (a.kind === 'ground') { const h = L.groundAt(...a.ground); if (a.first === null && Math.abs(h - a.was) > 0.3) a.first = a.done = now(); }
          else {
            const d = L.drawn;
            // drawn: in the layer's list with the edit's own look or place; done: where it belongs and full size
            const there = (id) => { const x = d.get(id); return !!x && !x.removing; }, rest = (id) => { const x = d.get(id); return !!x && !x.removing && t >= x.t0 + x.dur * 1000; };
            if (a.kind === 'gone') { if (a.first === null && a.ids.some((id) => !d.get(id) || d.get(id).removing)) a.first = now(); if (a.done === null && a.ids.every((id) => !d.get(id))) a.done = now(); }
            else if (a.kind === 'moved') { const x = d.get(a.ids[0]), p = x && [x.obj.position.x, x.obj.position.y, x.obj.position.z, x.obj.rotation.y]; if (p) { a.p0 ??= p; if (a.first === null && p.some((v, k) => Math.abs(v - a.p0[k]) > 0.02)) a.first = now(); if (a.done === null && a.first !== null && rest(a.ids[0])) a.done = now(); } }
            else if (a.kind === 'changed') { const x = d.get(a.ids[0]); a.o0 ??= x?.defHash; if (a.first === null && x && x.defHash !== a.o0) a.first = now(); if (a.done === null && a.first !== null && rest(a.ids[0])) a.done = now(); }
            else if (a.kind === 'added') { a.before ??= new Set(d.keys()); { const fresh = a.ids ?? [...d.keys()].filter((id) => !a.before.has(id)); if (a.first === null && fresh.some(there)) a.first = now(); if (a.all === undefined && fresh.length >= a.n && fresh.every(there)) a.all = now(); if (a.done === null && fresh.length >= a.n && fresh.every(rest)) { a.done = now(); a.fresh = fresh.slice(0, 60); } } }
          }
        } catch (e) { a.error = String(e).slice(0, 200); }
      }
      prev = t; requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  };
  watch();
}

let daemon = null, world = null, browser = null, turn = null, page = null, code = 0, con = null;
async function down(why) {
  const b = browser; browser = null;
  if (b) await Promise.race([b.close().catch(() => {}), sleep(15_000)]);
  turn?.release(why); turn = null;
  await Promise.race([node([GOD, 'quit'], { timeoutMs: 10_000 }), sleep(12_000)]).catch(() => {});
  if (daemon) await Promise.race([daemon, sleep(20_000)]);
  const w = world; world = null;
  if (w) await Promise.race([w.stop().catch((e) => say('stop', String(e))), sleep(30_000)]);
}
for (const s of ['SIGTERM', 'SIGINT', 'SIGHUP']) process.on(s, async () => { await down('stopped'); process.exit(143); });
/** 14 minutes at most from the browser's place on, 25 in all, whatever happens; the place goes back with it. */
const end = (min) => setTimeout(async () => { say('its time is over: ended'); facts.failed = 'time'; save(); await down('time'); process.exit(3); }, min * 60_000).unref();
end(80);

/** One edit, followed. `spec`: { kind, ids?, n?, ground? }; a page's own id of a placed thing is `v2n_...` (`pageId`). */
const pageId = (id) => page.evaluate((i) => window.__pageId(i), id);
let k = 0, lastPage = null;
async function edit(name, words, spec, { waitMs = 6000 } = {}) {
  await sleep(250 + Math.random() * 700);   // any moment of the stream's half second
  await page.evaluate((s) => { const F = window.__f; F.diffs.length = F.frames.length = F.loaf.length = F.told.length = F.earlies.length = 0; F.parts.splice(0, Math.max(0, F.parts.length - 2)); const L = window.__soulsEntity.layer;
    window.__arm = { ...s, first: null, done: null, frames: 0, worst: 0, was: s.ground ? L.groundAt(...s.ground) : null }; }, spec);
  await sleep(120);
  const mark = Math.max(0, asks.length - 3);
  const r = await god(...words), a = r.answer ?? {}, ok = r.code === 0 && a.ok !== false, until = r.end + (ok ? waitMs : 200);
  while (Date.now() < until && !(await page.evaluate(() => window.__arm.done))) await sleep(40);
  await sleep(name.includes('50') || name.includes('hill') ? 1500 : 700);   // the merged pictures made again
  const W = await page.evaluate(() => { const a = window.__arm, F = window.__f; window.__arm = null; delete a.before; return { ...a, told: F.told.slice(), earlies: F.earlies.slice(), parts: F.parts.slice(), diffs: F.diffs.slice(), frames: F.frames.slice(), loaf: F.loaf.slice(), after: { calls: window.__soulsEntity.renderer.info.render.calls } }; });
  lastPage = W;
  const tr = (await god('trace', '1')).answer?.rows?.[0];
  facts.rows.push({ k: k++, name, ok, words: words.join(' ').slice(0, 200), start: r.start, end: r.end, trace: tr, page: W, asks: asks.slice(mark).filter((x) => x.start < r.end + 2500), says: ok ? undefined : r.out.slice(0, 400), names: a.names, copies: undefined });
  save();
  say(name.padEnd(12), ok ? 'ok' : 'NO', `answered ${r.end - r.start}`, 'told', W.told[0] && Math.round(W.told[0] - r.end), 'early', W.earlies[0] && Math.round(W.earlies[0].at - r.end), 'first', W.first && Math.round(W.first - r.end), 'done', W.done && Math.round(W.done - r.end), 'worst frame', Math.round(W.worst), W.error ?? '', ok ? '' : r.out.slice(0, 300));
  return a;
}
const asks = [];
const fly = (x, y, z, distance) => page.evaluate((aim) => {
  const detail = { ...aim, taken: false };
  window.dispatchEvent(new CustomEvent('sim:fly-to', { detail }));
  if (!detail.taken) {
    const s = window.__soulsEntity;
    s.controls.target.set(aim.x, aim.y, aim.z);
    s.camera.position.set(aim.x - aim.distance * 0.6, aim.y + aim.distance * 0.5, aim.z + aim.distance * 0.6);
    s.controls.update?.();
  }
  return detail.taken;
}, { x, y, z, distance });

/** The creator's home, paired as an agent's is, approved by the test person the world is made by. */
async function pairHome() {
  const grant = `creator-${JSON.parse(readFileSync(join(world.world.dir, 'world/world.json'), 'utf8')).creator}`;
  let approved = false;
  const paired = await node([join(SRC, 'pair/pair.mjs'), '--directory', world.world.directory, '--world', world.slug, '--gateway', world.world.gateway, '--device', 'table', '--label', 'table', '--creator', grant], { onText: async (o) => {
    const asked = o.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.step === 'approve');
    if (!asked || approved) return;
    approved = true;
    const r = await fetch(new URL('/v1/pair/approve', world.world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'Ada' }) });
    if (r.status !== 200) say('approval', r.status, (await r.text()).slice(0, 200));
  } });
  if (paired.code !== 0) throw new Error(`pairing: ${paired.out.slice(-400)} ${paired.err.slice(-300)}`);
}


try {
  mkdirSync(join(work, 'world'), { recursive: true });
  mkdirSync(home, { recursive: true });
  process.env.STREAM_TRACE = '1'; process.env.STREAM_PROFILE = '1';
  world = await startOldPage({ template: resolve(job.template), dir: join(work, 'world'), pkg: PKG, bin: process.env.V2_BIN, timeoutMs: 580_000, log: (l) => { if (/fail|error|refus/i.test(l)) say('world:', String(l).slice(0, 200)); } });
  say('world stands');
  await pairHome();
  say('creator', JSON.stringify((await god('status')).answer).slice(0, 300));
  const map = (await god('map')).answer, D = (await god('describe')).answer, near = map?.arrives ?? [0, 0];
  const ground = D.nodes.find((n) => /:ground$/.test(n.kind.replace(/@.*/, '')))?.id;
  facts.nodes = D.nodes.length;
  if (!ground) throw new Error('no ground');
  const free = async (size) => { const f = await god('free', size, '--near', near.join(',')), a = f.answer; if (!a?.at) throw new Error(`free ${size}: ${JSON.stringify(a).slice(0, 300)}`); return a.at; };
  const A = await free('10x12'), H = await free('30x30').catch(() => free('20x20')), HILL = await free('44x44').catch(() => H);
  facts.spots = { A, H, HILL };
  say('spots', JSON.stringify(facts.spots), 'nodes', facts.nodes);

  turn = await take({ say }); end(65);
  browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist', '--disable-dev-shm-usage'] });
  const ctx = await browser.newContext({ viewport: { width: 640, height: 400 }, deviceScaleFactor: 1, locale: 'en-US' });
  page = await ctx.newPage();
  await page.addInitScript(early);
  const as = new URLSearchParams(job.query ?? '').get('as'); // the page is its creator's: the dev sign-in and the directory's test person
  if (as) await page.addInitScript((n) => { try { localStorage.setItem('sim.dev', n); } catch { /* storage off */ } }, as.toLowerCase());
  // the reader's own reads: its parts by number, and the pointer
  const seen = async (q, how) => {
    const u = new URL(q.url()), last = u.pathname.split('/').pop();
    if (!u.pathname.includes('/s/') || !(/^\d+(\.text)?$/.test(last) || last === 'pointer' || last === 'now')) return;
    const t = q.timing(), res = how === 'done' ? await q.response().catch(() => null) : null;
    asks.push({ what: last, start: Math.round(t.startTime), ms: Math.round(t.responseEnd), status: res?.status() ?? 0 });
  };
  page.on('requestfinished', (q) => void seen(q, 'done')); page.on('requestfailed', (q) => void seen(q, 'failed'));
  con = watchConsole(page); const url = new URL(world.page);
  page.on('pageerror', (e) => say('page error', String(e.stack ?? e).slice(0, 1200)));
  for (const [a, b] of new URLSearchParams(job.query ?? '')) url.searchParams.set(a, b);
  await page.goto(url.href);
  { const wrong = page.getByText('Something went wrong').waitFor({ timeout: 620_000 }).then(() => { throw new Error('the page says that something went wrong'); }, () => {});
    facts.liveS = await Promise.race([waitLive(page, 600), wrong.then(() => new Promise(() => {}))]); }
  await page.waitForFunction(() => window.__soulsEntity?.camera && window.__soulsEntity.layer?.model?.entities?.size, null, { timeout: 600_000 });
  await sleep(9000);
  if (as) { // as a creator who comes back: the page knows them then, and opens their socket at once
    await page.reload(); await waitLive(page, 600); await page.waitForFunction(() => window.__soulsEntity?.camera && window.__soulsEntity.layer?.model?.entities?.size, null, { timeout: 600_000 }); await sleep(9000);
    say('creator page', JSON.stringify(await page.evaluate(() => ({ god: !!document.querySelector('[data-god-open="owner"]'), sockets: window.__f.sockets }))));
  }
  await page.evaluate(hook);
  // the page's name of a node (apps/web/src/v2-engine/entity-id.ts)
  await page.evaluate(() => { window.__pageId = (id) => {
    if (!id || /^[eh]_[a-z0-9]{4,12}$/.test(id)) return id;
    id = id.replace(/-(\d+)$/, '.$1');
    let h = 2166136261; for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 16777619);
    let h2 = h ^ 0x9e3779b9; for (let i = id.length - 1; i >= 0; i--) h2 = Math.imul(h2 ^ id.charCodeAt(i), 16777619);
    return `e_v${((h >>> 0).toString(36) + (h2 >>> 0).toString(36)).slice(0, 11)}`;
  }; });
  say('flight taken', await fly(A[0], 1, A[1], 16));
  await sleep(4000);
  await shot(page, join(out, 'start.png'));
  const x = A[0], z = A[1] - 4;
  facts.page = await page.evaluate(() => ({ v2: { parts: window.__soulsV2?.parts, asks: window.__soulsV2?.directAsks, early: window.__soulsV2?.earlyAsks, delay: window.__soulsV2?.follow?.ticks }, frame: null }));
  // the picture's pace with nothing happening
  await page.evaluate(() => { window.__f.frames.length = 0; window.__arm = { kind: 'none', first: null, done: null, frames: 0, worst: 0 }; });
  await sleep(5000);
  facts.quiet = await page.evaluate(() => { const f = window.__f.frames.slice(); window.__arm = null; const d = f.map((x) => x[1]).sort((a, b) => a - b); return { frames: d.length, middle: d[d.length >> 1], p95: d[Math.floor(d.length * 0.95)], worst: d.at(-1), calls: f.at(-1)?.[2] }; });
  say('quiet', JSON.stringify(facts.quiet), JSON.stringify(facts.page));
  if (wants('one')) for (let n = 1; n <= (job.rounds ?? 3); n++) {
    say('round', n);
    const id = (await edit('place', ['place', 'eden:bench', '--in', ground, '--at', `${x - 2},${z + (n % 4)}`], { kind: 'added', n: 1 })).names?.['1'];
    if (!id) throw new Error('nothing placed');
    const pid = lastPage.fresh?.[0] ?? await pageId(id);
    if (n === 1) say('its name on the page', id, pid, await pageId(id));
    await edit('move', ['move', id, '--at', `${x},${z + (n % 4)}`], { kind: 'moved', ids: [pid] });
    await edit('recolour', ['recolor', id, '#c0392b'], { kind: 'changed', ids: [pid] });
    await edit('take away', ['remove', id], { kind: 'gone', ids: [pid] });
  }
  if (wants('fifty')) {
    await fly(H[0], 1, H[1], 34); await sleep(3000);
    const yard = [H[0] - 14, H[1] - 14, H[0] + 14, H[1] + 14].join(',');
    for (let n = 1; n <= Math.min(8, job.rounds ?? 3); n++) {
      const a = await edit('place 50', ['place', 'eden:stool', '--in', ground, '--at', `${H[0]},0,${H[1]}`, '--grid', '10x5', '--gap', '1.4'], { kind: 'added', n: 50 }, { waitMs: 9000 });
      if (n === 1) await shot(page, join(out, 'fifty.png'));
      if (a.ok === false) break;
      const ids = lastPage.fresh?.length ? lastPage.fresh : await page.evaluate((list) => list.map((i) => window.__pageId(i)).filter(Boolean), Object.values(a.names ?? {}));
      await edit('move 50', ['select', '--kind', 'eden:stool', '--area', yard, '--by', '0,1'], { kind: 'moved', ids }, { waitMs: 9000 });
      await edit('take 50', ['select', '--kind', 'eden:stool', '--area', yard, '--remove'], { kind: 'gone', ids }, { waitMs: 9000 });
    }
  }
  // where the page's time goes in the picture that shows fifty at once: the page's own CPU profile round each edit (page built without shortened names)
  if (job.what?.split(',').includes('prof')) {
    await fly(H[0], 1, H[1], 34); await sleep(4000);
    const yard = [H[0] - 14, H[1] - 14, H[0] + 14, H[1] + 14].join(','), cdp = await page.context().newCDPSession(page);
    await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 200 });
    const under = async (name, f) => { await cdp.send('Profiler.start'); const r = await f(); const { profile } = await cdp.send('Profiler.stop'); writeFileSync(join(out, `${name}.cpuprofile`), JSON.stringify(profile)); await sleep(1500); return r; };
    { // one standing bench at a time, plain (drawn from a pool) and painted (drawn on its own): each move in a profile of its own
      const ids = []; for (let i = 0; i < 4; i++) { const n = (await god('place', 'eden:bench', '--in', ground, '--at', `${H[0] - 6 + i * 3},${H[1] + 6}`)).answer?.names?.['1']; if (n) ids.push(n); }
      for (const n of ids.slice(2)) await god('recolor', n, '#c0392b'); await sleep(6000);
      for (const [i, n] of ids.entries()) for (const r of [1, 2]) { await under(`${i < 2 ? 'plain' : 'painted'}-${i}-${r}`, () => edit('move one', ['move', n, '--at', `${H[0] - 6 + i * 3 + r * 0.4},${H[1] + 6}`], { kind: 'moved', ids: [n] }, { waitMs: 2500 })); await sleep(3000); }
      for (const n of ids) await god('remove', n); await sleep(2000);
    }
    for (let n = 1; n <= 2; n++) {
      const a = await under(`place-${n}`, () => edit('place 50', ['place', 'eden:stool', '--in', ground, '--at', `${H[0]},0,${H[1]}`, '--grid', '10x5', '--gap', '1.4'], { kind: 'added', n: 50 }, { waitMs: 9000 }));
      const ids = lastPage.fresh?.length ? lastPage.fresh : await page.evaluate((list) => list.map((i) => window.__pageId(i)).filter(Boolean), Object.values(a.names ?? {}));
      await under(`move-${n}`, () => edit('move 50', ['select', '--kind', 'eden:stool', '--area', yard, '--by', '0,1'], { kind: 'moved', ids }, { waitMs: 9000 }));
      await under(`take-${n}`, () => edit('take 50', ['select', '--kind', 'eden:stool', '--area', yard, '--remove'], { kind: 'gone', ids }, { waitMs: 9000 }));
    }
  }
  // a visitor's pictures while somebody else moves one thing a second for a minute: near it, and from further off; a still time before each
  if (job.what?.split(',').includes('minute')) {
    facts.minute = [];
    // twelve benches that stand: each of them moves once in twelve seconds, so it has long been at rest when its turn comes
    const row = []; for (let i = 0; i < 12; i++) { const n = (await god('place', 'eden:bench', '--in', ground, '--at', `${x - 5 + (i % 4) * 3},${z + Math.floor(i / 4) * 3}`)).answer?.names?.['1']; if (n) row.push(n); }
    say('standing', row.length); if (row.length < 8) throw new Error('nothing placed');
    const during = async (name, distance, f) => {
      await page.evaluate(() => { const s = window.__soulsEntity; window.__batches = s.stats?.().batches ? () => { const b = s.stats().batches; return [b.usedLastRender, b.fallbackLastRender, b.batches]; } : null; const F = window.__f; F.frames.length = F.loaf.length = F.parts.length = F.diffs.length = 0; window.__arm = { kind: 'none', first: null, done: null, frames: 0, worst: 0 }; });
      const t = Date.now(), moves = await f(), r = await page.evaluate(() => { const F = window.__f; window.__arm = null; return { frames: F.frames.map((x) => x.slice(1)), loaf: F.loaf.map((x) => [Math.round(x.at), x.ms]), diffs: F.diffs.length, batches: F.frames.filter((x) => x[5]).map((x) => x[5]) }; });
      const d = r.frames.map((q) => q[0]).sort((p, q) => p - q), c = r.frames.map((q) => q[1]).sort((p, q) => p - q), over = (ms) => d.filter((v) => v > ms).length;
      const row = { name, distance, seconds: (Date.now() - t) / 1000, moves, diffs: r.diffs, frames: d.length, middle: d[d.length >> 1], p95: d[Math.floor(d.length * 0.95)], p99: d[Math.floor(d.length * 0.99)], worst: d.at(-1), over25: over(25), over33: over(33.4), over50: over(50), calls: [c[0], c[c.length >> 1], c.at(-1)], revisions: (r.frames.at(-1)?.[3] ?? 0) - (r.frames[0]?.[3] ?? 0), long: r.loaf.length, undone: r.batches.filter((b) => b[1] > 0).length, undoneMost: Math.max(0, ...r.batches.map((b) => b[1])), batches: r.batches.at(-1)?.[2] };
      facts.minute.push({ ...row, all: r.frames }); save(); say('minute', JSON.stringify(row));
    };
    for (const [distance, how] of job.what.split(',').includes('away') ? [[16, 'plain'], [16.5, 'painted'], [17, 'away']] : [[16, 'plain'], [16.5, 'painted']]) {
      if (how === 'painted') { for (const n of row) await god('recolor', n, '#c0392b'); await sleep(6000); }
      say(how, JSON.stringify(await page.evaluate(() => { const o = { pooled: 0, single: 0, frozen: 0 }; for (const d of window.__soulsEntity.layer.drawn.values()) { o[d.inst ? 'pooled' : 'single']++; if (!d.inst && d.frozen) o.frozen++; } return o; })));
      await fly(A[0], 1, A[1], distance); await sleep(5000); await shot(page, join(out, `minute-${distance}.png`));
      await during(`${how}, still`, distance, async () => { await sleep(20_000); return 0; });
      await during(`${how}, one a second`, distance, async () => {
        const from = Date.now(); let n = 0;
        for (; n < 60; n++) { const w = from + n * 1000 - Date.now(); if (w > 0) await sleep(w); const i = n % row.length, r = how === 'away' ? n % 2 ? await god('undo') : await god('remove', row[(n / 2) % row.length]) : await god('move', row[i], '--at', `${x - 5 + (i % 4) * 3 + (Math.floor(n / row.length) % 2 ? 0 : 0.8)},${z + Math.floor(i / 4) * 3}`); if (r.code !== 0) say('a move refused', r.out.slice(0, 200)); }
        return n;
      });
      await sleep(3000);
    }
    for (const n of row) await god('remove', n);
  }
  // what the open page holds after many changes: rounds of 500 that end as they began, a forced clearing between them, a still time first
  if (job.what?.split(',').includes('memory')) {
    facts.memory = []; const cdp = await page.context().newCDPSession(page); await cdp.send('HeapProfiler.enable');
    const kinds = ['eden:bench', 'eden:stool', 'eden:desk_lamp', 'eden:bench', 'eden:stool'], colours = ['#c0392b', '#2980b9', '#27ae60', '#f1c40f'], own = [];
    for (let i = 0; i < kinds.length; i++) { const r = await god('place', kinds[i], '--in', ground, '--at', `${x - 6 + i * 3},${z}`), n = r.answer?.names?.['1']; if (n) own.push([n, kinds[i], x - 6 + i * 3]); else say('not placed', kinds[i], r.out.slice(0, 200)); }
    const reads = async (what, changes, seconds) => {
      await sleep(12_000);
      await page.evaluate(() => { window.__arm = null; for (const v of Object.values(window.__f)) if (Array.isArray(v)) v.length = 0; performance.clearResourceTimings(); });
      for (let i = 0; i < 3; i++) { await cdp.send('HeapProfiler.collectGarbage'); await sleep(700); }
      const h = await cdp.send('Runtime.getHeapUsage'), dom = await cdp.send('Memory.getDOMCounters').catch(() => ({}));
      const row = { what, changes, seconds, heapMB: +(h.usedSize / 1048576).toFixed(1), buffersMB: +((h.backingStorageSize ?? 0) / 1048576).toFixed(1), listeners: dom.jsEventListeners, nodes: dom.nodes, ...await page.evaluate(() => {
        const e = window.__soulsEntity, s = e.stats(), L = e.layer; let objects = 0, meshes = 0, root = L.group; while (root.parent) root = root.parent; root.traverse((o) => { objects++; if (o.isMesh) meshes++; });
        return { geometries: s.geometries, textures: s.textures, draws: s.draws, programs: e.renderer.info.programs?.length, objects, meshes, drawn: L.drawn.size, entities: L.model.entities.size, defs: L.model.defs.size, batches: s.batches?.batches }; }) };
      facts.memory.push(row); save(); say('memory', JSON.stringify(row));
    };
    await reads('before', 0, 0); await page.evaluate(() => { window.__first = new Set(window.__soulsEntity.layer.model.entities.keys()); });
    await sleep(60_000); await reads('still for a minute', 0, 60);
    const began = Date.now();
    for (let r = 1; r <= 4 && Date.now() - began < 45 * 60_000; r++) {
      const from = Date.now(); let done = 0, refused = 0;
      const go = async (...w) => { const a = await god(...w); if (a.code === 0) done++; else { if (!refused++) say('refused', a.out.slice(0, 200)); } return a; };
      // each thing 20 times: there, two colours, one more beside it and away again
      await Promise.all(own.map(async ([n, kind, at], i) => { for (let c = 0; c < 20; c++) {
        await go('move', n, '--at', `${at},${z + 1 + (c % 2)}`); await go('recolor', n, colours[c % 4]); await go('recolor', n, colours[(c + 1) % 4]);
        const m = (await go('place', kind, '--in', ground, '--at', `${at},${z + 5}`)).answer?.names?.['1']; if (m) await go('remove', m);
      } }));
      await reads(`round ${r}`, done, Math.round((Date.now() - from) / 1000));
      say('not there before', JSON.stringify(await page.evaluate(() => [...window.__soulsEntity.layer.model.entities.values()].filter((e) => !window.__first.has(e.id)).map((e) => [e.id, e.def, e.p]))));
    }
    await shot(page, join(out, 'memory-after.png'));
    await page.reload(); await page.waitForFunction(() => (window.__soulsEntity?.layer?.drawn?.size ?? 0) > 100, null, { timeout: 240_000 }); await sleep(15_000); say('opened again', await page.evaluate(() => window.__soulsEntity.layer.model.entities.size));
    for (const [n] of own) await god('remove', n);
  }
  if (wants('hill')) {
    await fly(HILL[0], 1, HILL[1], 40); await sleep(3000);
    for (let n = 1; n <= Math.min(8, job.rounds ?? 3); n++) {
      const a = await edit('hill', ['land', 'hill', '--at', HILL.join(','), '--height', '5', '--radius', '20'], { kind: 'ground', ground: HILL });
      if (n === 1) await shot(page, join(out, 'hill.png'));
      if (a.ok === false) break;
      await edit('undo hill', ['undo'], { kind: 'ground', ground: HILL });
    }
  }
  // the moment itself: pictures one after another round one edit of its own, after all that is timed (taking them slows the page)
  if (job.what?.split(',').includes('moment')) {
    await fly(A[0], 1, A[1], 16); await sleep(4000);
    const pics = []; let on = true;
    const loop = (async () => { while (on) { const from = Date.now(), buf = await page.screenshot({ type: 'jpeg', quality: 82, clip: { x: 320, y: 200, width: 640, height: 400 } }).catch(() => null); if (buf) pics.push({ from, to: Date.now(), buf }); await sleep(10); } })();
    await sleep(700);
    const r = await god('place', 'eden:bench', '--in', ground, '--at', `${x},${z + 2}`); await sleep(3600); on = false; await loop;
    facts.moment = pics.filter((p) => p.to > r.end - 400).map((p, i) => { const at = Math.round((p.from + p.to) / 2 - r.end), file = `moment-${String(i).padStart(2, '0')}.jpg`; writeFileSync(join(out, file), p.buf); return { file, at, took: p.to - p.from }; });
    say('moment', JSON.stringify(facts.moment.map((m) => m.at)));
    const id = r.answer?.names?.['1']; if (id) await god('remove', id); await sleep(1500);
  }
  // part 3: the land grows while the page is open; is it seen, by its height, its extent and a picture; then the same after a reload
  if (job.what?.split(',').includes('grow')) {
    const [x0, z0, x1, z1] = await page.evaluate(() => window.__soulsEntity.layer.groundExtent()), at = [x1 + 40, Math.round((z0 + z1) / 2)];
    const state = () => page.evaluate((p) => { const L = window.__soulsEntity.layer; return { extent: L.groundExtent(), height: L.groundAt(...p), squares: L.sectors.size, seen: [...L.sectors.keys()].slice(-6) }; }, at);
    await fly(x1 - 20, 1, at[1], 120); await sleep(5000);
    facts.grow = { at, before: await state() }; await shot(page, join(out, 'grow-0-before.png'));
    const a = await edit('grow', ['land', 'extend', '--toward', 'e', '--metres', '128'], { kind: 'land', ground: at }, { waitMs: 15000 });
    facts.grow.answer = a.ok !== false; facts.grow.open = await state(); await shot(page, join(out, 'grow-1-open-page.png'));
    const b = await edit('place on new', ['place', 'eden:bench', '--in', ground, '--at', at.join(',')], { kind: 'added', n: 1 });
    facts.grow.placed = b.ok !== false; await shot(page, join(out, 'grow-2-bench-on-it.png'));
    await page.reload(); await waitLive(page, 600); await page.waitForFunction(() => window.__soulsEntity?.layer?.model?.entities?.size, null, { timeout: 600_000 }); await sleep(9000);
    await fly(x1 - 20, 1, at[1], 120); await sleep(5000);
    facts.grow.reloaded = await state(); await shot(page, join(out, 'grow-3-reloaded.png'));
    say('grow', JSON.stringify(facts.grow));
  }
  facts.errors.push(...con.errors.slice(0, 20));
  say('page errors', facts.errors.length);
} catch (e) {
  say('FAILED', String(e.stack ?? e).slice(0, 1500));
  facts.failed = String(e).slice(0, 500); code = 1; facts.errors.push(...(con?.errors ?? []).slice(0, 40)); say('page errors', JSON.stringify(facts.errors).slice(0, 3000));
  if (page) await shot(page, join(out, 'failed.png')).catch(() => {});
} finally {
  save();
  try { if (world) for (const [d, n] of [['world', 'health.json'], ['logs', 'worldd.log']]) { const f = join(world.world.dir, d, n); if (existsSync(f)) copyFileSync(f, join(out, n)); } } catch (e) { say('copy', String(e)); }
  await down(code ? 'failed' : 'done');
  say('all down');
}
process.exit(code);
