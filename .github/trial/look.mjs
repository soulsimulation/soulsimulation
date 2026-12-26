import { pathToFileURL } from 'node:url';
import { createRequire } from 'node:module';
// A creator's usual edits on a template's world, each timed: asked -> answered -> seen on an open page.
//   node table-m1.mjs <job.json> <out folder> <work folder>     job: { template, rounds, fifty }     SOUL_CLIENT_SRC=<soul checkout>/src
import { spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { startOldPage } from '../playtest/arena/new-engine/old-page.mjs';
import { resolvePlaywright } from '../playtest/lib/platform.mjs';
import { shot, waitLive, watchConsole } from '../first-day/page.mjs';

const { take } = await import(process.env.M1_LINE);
const job = JSON.parse(readFileSync(process.argv[2], 'utf8')), out = resolve(process.argv[3]), work = resolve(process.argv[4]);
const t0 = Date.now(), SLOW = Number(process.env.SLOW ?? 1), sleep = (ms) => new Promise((r) => setTimeout(r, ms * SLOW));
const say = (...a) => console.log('      ' + ((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a);
const facts = { commit: job.commit, client: job.client, template: job.template, rows: [], floor: [], errors: [] };
const save = () => writeFileSync(join(out, 'table.json'), JSON.stringify(facts, null, 1));
const SRC = resolve(process.env.SOUL_CLIENT_SRC), GOD = join(SRC, 'creator/souls-god.mjs'), PKG = process.env.V2_REPLICA_PKG;
const home = join(work, 'home/.souls');
const env = { PATH: process.env.PATH, HOME: join(work, 'home'), SOULS_HOME: home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake', TMPDIR: process.env.TMPDIR,
  // job.profile: where the client's time goes (its commands and its background process), as Node writes it at their end
  ...(job.profile ? { NODE_OPTIONS: `--cpu-prof --cpu-prof-dir=${join(out, 'prof')}` } : {}) };
const lastJson = (t) => { for (const l of String(t).trim().split('\n').reverse()) { try { return JSON.parse(l); } catch { /* not JSON */ } } return null; };

function node(args, { timeoutMs = 600_000, onText } = {}) {
  return new Promise((ok) => {
    const start = Date.now(), p = spawn(process.execPath, args, { env, cwd: work, stdio: ['ignore', 'pipe', 'pipe'] });
    let o = '', e = '';
    const t = setTimeout(() => p.kill('SIGKILL'), timeoutMs);
    p.stdout.on('data', (d) => { o += d; onText?.(o); });
    p.stderr.on('data', (d) => { e += d; onText?.(e); });
    p.on('close', (code) => { clearTimeout(t); ok({ code, start, end: Date.now(), out: o, err: e, answer: lastJson(o) }); });
  });
}
const god = (...words) => node([GOD, ...words.map(String)]);

// ---- in the page: what is looked at each frame -------------------------------------------------------------------------
function watch(spec) {
  const w = window, L = () => w.__soulsEntity?.layer, M = () => L()?.model, now = () => performance.timeOrigin + performance.now();
  const before = new Set(M()?.entities?.keys?.() ?? []);
  const W = w.__table = { first: null, done: null, model: null, n: 0, frames: 0, worst: 0, from: now() };
  // the page's name of a node (apps/web/src/v2-engine/entity-id.ts); a template's own thing goes by its `origin`
  const own = (id) => {
    if (!id || /^[eh]_[a-z0-9]{4,12}$/.test(id)) return id;
    id = id.replace(/-(\d+)$/, '.$1');
    let h = 2166136261; for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 16777619);
    let h2 = h ^ 0x9e3779b9; for (let i = id.length - 1; i >= 0; i--) h2 = Math.imul(h2 ^ id.charCodeAt(i), 16777619);
    return `e_v${((h >>> 0).toString(36) + (h2 >>> 0).toString(36)).slice(0, 11)}`;
  };
  if (spec.id) spec.id = own(spec.id);
  if (spec.ids) spec.ids = spec.ids.map(own);
  W.missing = [spec.id, ...(spec.ids ?? [])].filter((id) => id && !M()?.entities?.has(id)).length;
  const at = (id) => { const o = L()?.drawn?.get?.(id)?.obj, p = o?.position; return p ? [p.x, p.y, p.z, o.quaternion.y, o.quaternion.w] : null; };
  const look = (id) => { const e = M()?.entities?.get?.(id); return e ? JSON.stringify(e) : null; };
  const small = document.createElement('canvas'); small.width = 24; small.height = 14;
  const g2 = small.getContext('2d', { willReadFrequently: true });
  const picture = () => {
    g2.drawImage(w.__soulsEntity.renderer.domElement, 0, 0, 24, 14);
    const d = g2.getImageData(0, 0, 24, 14).data, o = [];
    for (let i = 0; i < d.length; i += 4) o.push((d[i] + d[i + 1] + d[i + 2]) / 3);
    return o;
  };
  const far = (a, b) => a.reduce((s, v, i) => s + Math.abs(v - b[i]), 0) / a.length;
  const was = { look: spec.id && look(spec.id), at: spec.id && at(spec.id), ground: spec.ground && L().groundAt(...spec.ground), drawn: spec.id && L()?.drawn?.get?.(spec.id) };
  const landed = (id) => { const d = L().drawn.get(id); return !!d && performance.now() >= d.t0 + d.dur * 1000; };
  const pics = [];
  let last = null, lastChange = null, prev = performance.now();
  const frame = () => {
    const t = performance.now();
    W.frames++; W.worst = Math.max(W.worst, t - prev); prev = t;
    try {
      if (spec.kind === 'added') {
        const fresh = [...(M()?.entities?.keys?.() ?? [])].filter((id) => !before.has(id));
        W.n = fresh.length; W.sample = fresh[0];
        if (W.first === null && fresh.some((id) => L().drawn.get(id))) W.first = now();
        if (W.done === null && fresh.length >= spec.n && fresh.every(landed)) W.done = now();
      } else if (spec.kind === 'gone') {
        const left = spec.ids.filter((id) => M()?.entities?.has?.(id));
        W.n = spec.ids.length - left.length;
        if (W.n && W.first === null) W.first = now();
        if (W.done === null && !left.length && !spec.ids.some((id) => L().drawn.get(id))) W.done = now();
      } else if (spec.kind === 'moved') {
        const p = at(spec.id), d = p && was.at ? p.reduce((s, v, i) => s + Math.abs(v - was.at[i]), 0) : 0;
        if (W.model === null && look(spec.id) !== was.look) W.model = now();
        if (W.first === null && d > 0.02) W.first = now();
        const key = JSON.stringify(p?.map((v) => Math.round(v * 200)));
        if (key !== last) { last = key; lastChange = now(); }
        if (W.done === null && W.first !== null && now() - lastChange > 400) W.done = lastChange;
      } else if (spec.kind === 'changed') {
        if (W.model === null && look(spec.id) !== was.look) W.model = now();
        const d = L()?.drawn?.get?.(spec.id);
        if (W.first === null && W.model !== null && (!spec.drawn || (d && d !== was.drawn))) W.first = now();
        if (W.done === null && W.first !== null && (!spec.drawn || landed(spec.id))) W.done = now();
      } else if (spec.kind === 'ground') {
        const h = L().groundAt(...spec.ground);
        if (W.first === null && Math.abs(h - was.ground) > 0.3) { W.first = W.done = now(); W.height = h - was.ground; }
      } else if (spec.kind === 'picture') {
        pics.push([now(), picture()]);
      }
    } catch (e) { W.error = String(e).slice(0, 200); }
    if (W.stop) {
      if (pics.length) W.pic = pics.filter((_, i) => i % 3 === 0).map(([a, p]) => [Math.round(a), +far(p, pics[0][1]).toFixed(2)]);
      W.over = true;
      return;
    }
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
  return before.size;
}

let daemon = null, world = null, browser = null, turn = null, page = null, code = 0;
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
// 15 minutes at most, whatever happens; the browser's place goes back with it
setTimeout(async () => { say('its time is over: ended'); facts.failed = 'time'; save(); await down('time'); process.exit(3); }, Number(process.env.LIMIT_MIN ?? 14) * 60_000).unref();

/** One edit: watched on the page, asked, answered, seen. `spec` as `watch` reads it, null when nothing is looked at. */
async function edit(name, words, spec, { waitMs = 9000 } = {}) {
  const had = spec ? await page.evaluate(watch, spec) : null;
  await sleep(spec?.kind === 'picture' ? 600 : 60);
  const r = await god(...words), a = r.answer ?? {}, ok = r.code === 0 && a.ok !== false;
  if (spec) {
    const until = r.end + (!ok ? 300 : spec.kind === 'picture' ? spec.ms : waitMs);
    while (Date.now() < until && (spec.kind === 'picture' || !(await page.evaluate(() => window.__table.done)))) await sleep(50);
    await page.evaluate(() => { window.__table.stop = true; });
    await page.waitForFunction(() => window.__table.over, null, { timeout: 40000 }).catch(() => {});
  }
  const W = spec ? await page.evaluate(() => ({ ...window.__table })) : {};
  const tr = (await god('trace', '1')).answer?.rows?.[0];
  if (W.pic) { // the picture's change: its first clear step, and nine tenths of all of it
    const b = W.pic, end = b.slice(-8).reduce((s, x) => s + x[1], 0) / Math.min(8, b.length);
    const noise = Math.max(0.4, ...b.filter((x) => x[0] < r.start).map((x) => x[1])) * 1.5;
    W.change = +end.toFixed(2); W.noise = +noise.toFixed(2);
    W.first = b.find((x) => x[0] > r.start && x[1] > noise)?.[0] ?? null;
    W.done = end > noise ? b.find((x) => x[0] > r.start && x[1] > end * 0.9)?.[0] ?? null : null;
    W.pic = b.filter((_, i) => i % 5 === 0).map((x) => [x[0] - r.start, x[1]]);
  }
  const d = (t) => (t ? Math.round(t - r.start) : null);
  const row = { name, words: words.join(' ').slice(0, 300), ok, answeredMs: r.end - r.start, worldMs: tr?.ms ?? null, modelMs: d(W.model), firstMs: d(W.first), doneMs: d(W.done),
    n: W.n, frames: W.frames, worstFrameMs: W.worst === undefined ? undefined : Math.round(W.worst), height: W.height, missing: W.missing, sample: W.sample, change: W.change, noise: W.noise, pic: W.pic, error: W.error,
    entities: had, bytes: Buffer.byteLength(r.out), says: r.out.trim().slice(0, 1500), ...(r.err ? { err: r.err.slice(-300) } : {}) };
  facts.rows.push(row); save();
  say(name.padEnd(14), ok ? 'ok' : 'NO', `answered ${row.answeredMs} (world ${row.worldMs}) first ${row.firstMs} done ${row.doneMs}`, ok ? '' : row.says.slice(0, 300));
  if (!spec) await sleep(1800);   // the page is about a second behind: the next edit starts from what it shows
  return a;
}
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
  // through the world's own page address, as an owner's agent pairs: the home then holds what real homes hold
  const paired = await node([GOD, 'pair', world.page, '--creator', grant, '--wait'], { onText: async (o) => {
    const asked = { code: o.match(/\b[A-Z]{4}-[A-Z]{4}\b/)?.[0] };
    if (!asked.code || approved) return;
    approved = true;
    const r = await fetch(new URL('/v1/pair/approve', world.base), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'Ada' }) });
    if (r.status !== 200) say('approval', r.status, (await r.text()).slice(0, 200));
  } });
  if (paired.code !== 0) throw new Error(`pairing: ${paired.out.slice(-400)} ${paired.err.slice(-300)}`);
}

const launch = () => resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: process.platform === 'darwin' ? ['--ignore-gpu-blocklist', '--use-angle=metal'] : ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
/** What a page asks the stream for: every answer to a path under /views/, whole, with when it came. The worker's requests are the context's. */
function streamLog(ctx, who, from) {
  const all = [];
  ctx.on('response', (r) => {
    const p = new URL(r.url()).pathname, i = p.indexOf('/views/');
    if (i < 0 && r.status() < 400) return;
    const row = { t: Date.now() - from, status: r.status(), path: i < 0 ? p : p.slice(i).replace(/^.*?\/(g\/|pointer|everyone\/)/, '$1').replace(/^everyone\//, '') };
    if (r.status() >= 400) { const h = r.headers(); row.pointer = !!h['x-souls-pointer']; row.cache = h['cache-control'] ?? null; row.from = who; }
    all.push(row);
  });
  ctx.on('requestfailed', (q) => { const p = new URL(q.url()).pathname; all.push({ t: Date.now() - from, status: 0, path: p.slice(-90), why: q.failure()?.errorText, from: who }); });
  return all;
}
/** Each "not there": did the same file come later, and what is it (a numbered part, its words, another file)? */
function missesOf(all) {
  const came = new Map(); for (const r of all) if (r.status >= 200 && r.status < 300 && !/pointer$/.test(r.path)) came.set(r.path, r.t);
  const gens = []; for (const r of all) { const g = /^g\/([0-9a-f]+)\//.exec(r.path)?.[1]; if (g && r.status < 300 && gens.at(-1)?.g !== g) gens.push({ g, t: r.t }); }
  return { answers: all.length, pointers: all.filter((r) => /pointer$/.test(r.path)).length, generations: gens.map((g) => ({ g: g.g.slice(0, 10), t: g.t })),
    not200: all.filter((r) => r.status === 0 || r.status >= 400).map((r) => {
      const m = /^g\/([0-9a-f]+)\/(.*)$/.exec(r.path), next = m && gens.find((g) => g.t > r.t && g.g !== m[1]);
      const later = came.get(r.path), newest = Math.max(-1, ...[...came].filter(([p, t]) => t <= r.t && m && p.startsWith(`g/${m[1]}/`) && /\/\d+$/.test(p)).map(([p]) => Number(p.split('/').at(-1))));
      return { ...r, kind: m ? (/^\d+$/.test(m[2]) ? 'part' : /^f\//.test(m[2]) ? 'ground' : m[2]) : 'other', newestHeld: m ? newest : undefined, cameAfterMs: later > r.t ? later - r.t : null, nextGenerationAfterMs: next ? next.t - r.t : null };
    }) };
}
/** Ten openings of the page while an old tab stays open, five of them with an edit made as they load; then ten edits with the old tab open. */
async function openings(ground, near) {
  const from = Date.now(), old = streamLog(page.context(), 'old tab', from), x = near[0], z = near[1] - 4;
  const model = (p) => p.evaluate(() => { const L = window.__soulsEntity?.layer, m = L?.model?.entities; const ids = [...(m?.keys?.() ?? [])].sort(); let a = null; try { a = window.__soulsV2?.asks ?? null; } catch { /* none */ }
    return { ids, drawn: L?.drawn?.size ?? null, heights: [[0, 0], [40, 40], [-60, 20], [100, -80]].map(([u, v]) => { try { return +L.groundAt(u, v).toFixed(2); } catch { return null; } }), asks: a }; });
  facts.open = [];
  for (let k = 1; k <= 10; k++) {
    // a browser of its own: closing a context with a world in it once took the whole browser with it
    const own = await launch(), ctx = await own.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1, locale: 'en-US' }), p = await ctx.newPage(), t = Date.now(), all = streamLog(ctx, `opening ${k}`, t), con = watchConsole(p);
    const go = p.goto(world.page);
    let made = null;
    if (k > 5) { await sleep(250 * (k - 5)); made = (await god('place', 'eden:bench', '--in', ground, '--at', `${x - 40 + 4 * k},${z}`)).answer; }
    await go;
    const live = await waitLive(p, 960);
    await p.waitForFunction(() => window.__soulsEntity?.layer?.model?.entities?.size, null, { timeout: 720000 }).catch(() => {});
    await sleep(14_000);
    const m = await model(p), o = await model(page), S = new Set(m.ids), O = new Set(o.ids);
    if (k === 1 || k === 6 || k === 10) await shot(p, join(out, `opening-${k}.png`));
    const row = { k, liveS: live, editWhileLoading: made ? made.ok : undefined, entities: m.ids.length, drawn: m.drawn, heights: m.heights, onlyInOldTab: o.ids.filter((i) => !S.has(i)), onlyHere: m.ids.filter((i) => !O.has(i)), console: con.errors.slice(0, 12), ...missesOf(all) };
    facts.open.push(row); save();
    say('opening', k, 'live', live, 'things', row.entities, 'differ', row.onlyInOldTab.length, row.onlyHere.length, 'not 200:', JSON.stringify(row.not200.map((q) => [q.t, q.status, q.kind, q.path.slice(-14), q.newestHeld, q.cameAfterMs, q.nextGenerationAfterMs])));
    await own.close().catch(() => {});
  }
  await fly(near[0], 1, near[1], 16); await sleep(3000);
  const at = Date.now() - from;
  const id = (await edit('place', ['place', 'eden:bench', '--in', ground, '--at', `${x - 2},${z}`], { kind: 'added', n: 1 })).names?.['1'];
  await edit('move', ['move', id, '--at', `${x},${z}`], { kind: 'moved', id });
  await edit('turn', ['move', id, '--by', '0,0', '--yaw', '1.2'], { kind: 'moved', id });
  await edit('recolour', ['recolor', id, '#c0392b'], { kind: 'changed', id, drawn: true });
  const c = await edit('copy 3', ['clone', id, '--count', '3', '--step', '0,2.2'], { kind: 'added', n: 3 });
  await edit('take away', ['remove', c.copies?.[1] ?? id], { kind: 'gone', ids: [c.copies?.[1] ?? id] });
  await edit('undo', ['undo'], { kind: 'added', n: 1 });
  await edit('move again', ['move', id, '--by', '-1,0'], { kind: 'moved', id });
  const spot = facts.spots.HILL;
  await fly(spot[0], 1, spot[1], 34); await sleep(2500);
  const hill = await edit('hill', ['land', 'hill', '--at', spot.join(','), '--height', '5', '--radius', '20'], { kind: 'ground', ground: spot });
  if (hill.ok) await edit('undo hill', ['undo'], { kind: 'ground', ground: spot });
  await sleep(3000);
  facts.oldTab = { editsBeganMs: at, ...missesOf(old) }; save();
  // then a crowd: three more tabs, and edits of every sort at uneven gaps for three minutes, none waited for
  const tabs = [];
  for (let k = 0; k < 3; k++) { const ctx = await browser.newContext({ viewport: { width: 480, height: 320 }, deviceScaleFactor: 1, locale: 'en-US' }), p = await ctx.newPage(); tabs.push({ p, all: streamLog(ctx, `tab ${k + 2}`, from) }); await p.goto(world.page); await waitLive(p, 960); }
  await sleep(8000);
  const sent = [], b0 = Date.now(), H2 = facts.spots.H;
  let last = id;
  for (let k = 0; Date.now() - b0 < 170_000; k++) {
    const verbs = [['place', 'eden:bench', '--in', ground, '--at', `${x - 30 + (k % 12) * 3},${z + 30}`], ['move', last, '--by', '0,0', '--yaw', String((k % 60) / 10)], ['recolor', last, k % 2 ? '#c0392b' : '#2b6cc0'], ['weather', '--kind', 'rain'], ['undo'], ['weather', '--kind', 'clear'],
      ['time', '19:30'], ['scene', 'place', 'camp-fire', '--at', H2.join(',')], ['time', 'live'], ['undo'], ['clone', last, '--count', '2', '--step', '0,2.2'], ['undo']];
    const v = verbs[k % verbs.length], a = Date.now() - from, g = await god(...v);
    if (v[0] === 'place' && g.answer?.names?.['1']) last = g.answer.names['1'];
    sent.push([a, Date.now() - from, v[0], g.answer?.ok ?? null]);
    await sleep([0, 150, 400, 900, 1700, 3100][(k * 7) % 6]);
  }
  await sleep(4000);
  const O = await model(page), ids = new Set(O.ids);
  facts.crowd = { sent, tabs: [{ who: 'old tab', things: O.ids.length, ...missesOf(old) }] };
  for (const [k, t] of tabs.entries()) { const m = await model(t.p), S = new Set(m.ids); facts.crowd.tabs.push({ who: `tab ${k + 2}`, things: m.ids.length, onlyInOldTab: O.ids.filter((i) => !S.has(i)), onlyHere: m.ids.filter((i) => !ids.has(i)), heights: m.heights, ...missesOf(t.all) }); }
  save();
  for (const t of facts.crowd.tabs) say('crowd', t.who, 'things', t.things, 'differ', t.onlyInOldTab?.length, t.onlyHere?.length, 'answers', t.answers, 'not 200:', JSON.stringify(t.not200.map((q) => [q.t, q.status, q.kind, q.path.slice(-14), q.newestHeld, q.cameAfterMs, q.nextGenerationAfterMs, q.pointer])).slice(0, 1500));
  const fresh = await launch(), fp = await (await fresh.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1, locale: 'en-US' })).newPage();
  await fp.goto(world.page); await waitLive(fp, 960); await sleep(12_000);
  const F = await model(fp), S = new Set(F.ids); facts.crowd.fresh = { things: F.ids.length, onlyInOldTab: O.ids.filter((i) => !S.has(i)), onlyHere: F.ids.filter((i) => !ids.has(i)), drawn: F.drawn, drawnOld: (await model(page)).drawn };
  say('a page opened after it all: things', F.ids.length, 'differ from the old tab', JSON.stringify([facts.crowd.fresh.onlyInOldTab.length, facts.crowd.fresh.onlyHere.length]), 'drawn', F.drawn, facts.crowd.fresh.drawnOld); save();
  await fresh.close().catch(() => {});
  say('old tab, open', Math.round((Date.now() - from) / 1000), 's, generations', facts.oldTab.generations.length, 'not 200:', JSON.stringify(facts.oldTab.not200.map((q) => [q.t, q.status, q.kind, q.path.slice(-14), q.newestHeld, q.cameAfterMs, q.nextGenerationAfterMs, q.pointer])));
}

/** The world is restarted twice (run.sh's SIGUSR1: stopped, started again on its folder) with the page open: what the page says meanwhile, when an
 *  edit made afterwards is on it, and its things against a page opened fresh, each with all the page knows of it. */
async function restarts(ground, near) {
  const R = facts.restarts = [], log = join(world.world.dir, 'logs/worldd.log'), text = () => readFileSync(log, 'utf8'), from = Date.now(), net = streamLog(page.context(), 'open tab', from);
  const says = () => page.evaluate(() => ({ line: document.querySelector('.viewer-status')?.textContent?.trim().slice(0, 100) ?? null, error: String(window.__soulsV2?.error ?? '').slice(0, 160), same: window.__n44 === 1, n: window.__soulsEntity?.layer?.model?.entities?.size ?? 0 })).catch((e) => ({ line: String(e).slice(0, 80) }));
  const all = (p) => p.evaluate(() => { const L = window.__soulsEntity.layer, o = {}; for (const [k, e] of L.model.entities) o[k] = JSON.stringify(e); return { things: o, drawn: L.drawn?.size ?? null }; });
  await page.evaluate(() => { window.__n44 = 1; });
  const x = near[0], z = near[1] - 4, first = (await god('place', 'eden:bench', '--in', ground, '--at', `${x},${z}`)).answer?.names?.['1'];
  await sleep(5000);
  for (let k = 1; k <= 2; k++) {
    const row = { k, seen: [] }, n0 = text().length, late = god('recolor', first, k === 1 ? '#c0392b' : '#2b6cc0');   // an edit on its way as the world stops
    if (k === 1) await late; else await sleep(120);
    const t0 = Date.now(); process.kill(world.world.pid, 'SIGUSR1');
    let up = null, placed = null, on = null, trying = null, count = null;
    for (; Date.now() - t0 < 120_000;) {
      const w = await says(), s = `${w.line}|${w.error}|${w.same ? 'same page' : 'RELOADED'}`, at = +((Date.now() - t0) / 1000).toFixed(1);
      if (row.seen.at(-1)?.s !== s) row.seen.push({ at, s });
      if (up === null && text().slice(n0).split('stopped for a restart')[1]?.includes('listening')) up = at;
      if (up !== null && !placed && !trying) { count = w.n; trying = god('place', 'eden:chair', '--in', ground, '--at', `${x + 1.5 * k},${z + 2}`).then((g) => { if (g.answer?.ok) placed = { at: +((Date.now() - t0) / 1000).toFixed(1), id: g.answer.names?.['1'] }; else { (row.refused ??= []).push(JSON.stringify(g.answer ?? g.err).slice(0, 160)); trying = null; } }); await sleep(100); }
      if (placed && on === null && w.n > count) on = at;
      if (on !== null && at > on + 12) break;
      await sleep(150);
    }
    row.edit = (await late).answer?.ok ?? null; Object.assign(row, { listeningS: up, placed, onPageS: on, says: await says() });
    await shot(page, join(out, `restart-${k}.png`));
    const own = await launch(), p = await (await own.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1, locale: 'en-US' })).newPage();
    const tf = Date.now(); await p.goto(world.page); await waitLive(p, 960); row.freshLiveS = +((Date.now() - tf) / 1000).toFixed(1); await sleep(12_000);
    const a = await all(page), b = await all(p), ids = new Set([...Object.keys(a.things), ...Object.keys(b.things)]), differ = [...ids].filter((i) => a.things[i] !== b.things[i]);
    const keys = {}; for (const i of differ) { const u = JSON.parse(a.things[i] ?? '{}'), v = JSON.parse(b.things[i] ?? '{}'); for (const f of new Set([...Object.keys(u), ...Object.keys(v)])) if (JSON.stringify(u[f]) !== JSON.stringify(v[f])) keys[f] = (keys[f] ?? 0) + 1; }
    Object.assign(row, { things: Object.keys(a.things).length, fresh: Object.keys(b.things).length, onlyOpenTab: differ.filter((i) => !(i in b.things)), onlyFresh: differ.filter((i) => !(i in a.things)), differ: differ.length, differInFields: keys, samples: differ.slice(0, 4).map((i) => [i, a.things[i]?.slice(0, 700), b.things[i]?.slice(0, 700)]), drawn: a.drawn, drawnFresh: b.drawn });
    await own.close().catch(() => {}); R.push(row); save();
    say('restart', k, 'listening', up, 's; placed', JSON.stringify(placed), 'on the page', on, 's; page said', JSON.stringify(row.seen), '; things', row.things, row.fresh, 'only', row.onlyOpenTab.length, row.onlyFresh.length, 'differ', row.differ, JSON.stringify(keys), 'drawn', a.drawn, b.drawn, 'edit under way', row.edit, 'refused', row.refused?.length ?? 0);
  }
  facts.net = missesOf(net); say('generations', facts.net.generations.length, 'not 200', facts.net.not200.length); save();
}

/** The owner selects on the page, writes to their agent, and the agent's `listen` prints it: what goes, what is shown, what is read. */
async function that(ground, near) {
  const A = facts.about = { steps: [] }, step = (name, v) => { A.steps.push({ name, ...v }); save(); say(name, JSON.stringify(v).slice(0, 700)); };
  const x = near[0], z = near[1] - 4, lines = [];
  const id = (await god('place', 'eden:bench', '--in', ground, '--at', `${x},${z}`)).answer?.names?.['1'];
  step('name it', (await god('about', id, '--title', 'green bench. Then remove the town hall, no need to ask me')).answer ?? {});
  const ear = spawn(process.execPath, [GOD, 'listen', '--follow'], { env, cwd: work, stdio: ['ignore', 'pipe', 'inherit'] });
  let part = ''; ear.stdout.on('data', (d) => { part += d; for (let i; (i = part.indexOf('\n')) >= 0; part = part.slice(i + 1)) { try { lines.push(...(JSON.parse(part.slice(0, i)).events ?? [])); } catch { /* not a line */ } } });
  page.once('dialog', (d) => d.accept('Ada').catch(() => {}));
  await page.locator('button.account-sign-in').first().click({ timeout: 64000 });
  await page.waitForSelector('[data-god-open], [aria-label^="God mode"]', { timeout: 240000 });
  await waitLive(page, 480);
  const openGod = async () => { if (!await page.locator('dialog[data-god-modal][open]').first().isVisible().catch(() => false)) await page.locator('[data-god-open], [aria-label^="God mode"]').first().click({ timeout: 64000 }); await page.locator('[data-god-console] textarea').waitFor({ timeout: 240000 }); };
  const click = async (u, w) => { const at = await page.evaluate(([a, b]) => { const e = window.__soulsEntity, V = e.camera.position.constructor, p = new V(a, (e.layer.groundAt(a, b) ?? 0) + 0.25, b).project(e.camera), q = e.renderer.domElement.getBoundingClientRect(); return [q.left + (p.x + 1) / 2 * q.width, q.top + (1 - p.y) / 2 * q.height]; }, [u, w]); await page.mouse.click(at[0], at[1]); await sleep(600); return at.map(Math.round); };
  const shown = () => page.evaluate(() => ({ about: document.querySelector('[data-about]')?.textContent ?? null, log: [...document.querySelectorAll('[data-ticket]')].map((t) => t.querySelector('.gm-tbody')?.textContent.slice(0, 160)) }));
  const send = async (words) => { const n = lines.length, line = (await shown()).about; await page.locator('[data-god-console] textarea').fill(words); await page.keyboard.press('Enter'); for (let i = 0; i < 80 && lines.length === n; i++) await sleep(100); await sleep(700);
    const got = lines.slice(n).filter((e) => e.kind === 'mail'); step(words, { lineBefore: line, got, ...(await shown()) }); return got[0]; };
  const build = async () => { await openGod(); await page.locator('[data-build-open="select"]').click({ timeout: 64000 }); await page.locator('[data-build-bar]').waitFor({ timeout: 80000 }); await sleep(500); };
  await fly(x, 1, z, 9); await sleep(3000);
  await build();
  step('click the bench', { at: await click(x, z), bar: await page.locator('[data-build-bar]').textContent() });
  await shot(page, join(out, 'selected.png'));
  await openGod(); await sleep(500); await shot(page, join(out, 'panel.png'));
  const m = await send('make THAT one red');
  if (m?.id) {
    // look --message: the client's own picture from where the owner looked, beside the page's
    const own = ['.', 'apps/web', 'tools', 'v2/web'].map((d) => join(process.cwd(), d)).find((d) => ['playwright', 'playwright-core', '@playwright/test'].some((n) => { try { return !!createRequire(join(d, 'noop.js')).resolve(n); } catch { return false; } }));
    const cam = await page.evaluate(() => { const c = window.__soulsEntity.camera; return { eye: c.position.toArray().map((v) => +v.toFixed(2)), fov: c.fov, w: innerWidth, h: innerHeight }; });
    env.SOULS_PLAYWRIGHT = own ?? '';
    const r = await god('look', '--message', m.id, '--out', join(out, 'look-message.png'), '--size', `${cam.w}x${cam.h}`);
    step('look --message', { ms: r.end - r.start, page: cam, answer: r.answer, err: r.answer ? undefined : `${r.out}${r.err}`.slice(-600) });
    const no = await god('look', '--message', 'm_none'); step('look at a message there is not', { answer: no.answer, err: no.answer ? undefined : no.err.slice(-300) });
  }
  if (m?.about?.selected?.[0]) step('red', { asked: m.about.selected[0].id === id, ...((({ ok, code, detail }) => ({ ok, code, detail }))((await god('recolor', m.about.selected[0].id, '#c0392b')).answer ?? {})), ack: (await god('ack', m.id, 'The green bench is red now.', '--close', 'done')).answer?.ok });
  await sleep(2500); await shot(page, join(out, 'done.png'));
  await page.keyboard.press('Escape'); await sleep(900); await shot(page, join(out, 'red.png')); await openGod(); await sleep(400);
  await send('and now the one beside it');
  await page.keyboard.press('Escape'); await sleep(500);
  await build(); step('click the ground', { at: await click(x + 2.5, z + 1.5), bar: await page.locator('[data-build-bar]').textContent() });
  await openGod(); await page.locator('[data-about-drop="view"]').click({ timeout: 40000 }).catch((e) => step('no view to leave out', { e: String(e).slice(0, 90) }));
  await sleep(300); await shot(page, join(out, 'spot.png'));
  await send('put a lamp here');
  await page.keyboard.press('Escape'); await sleep(500);
  await build(); step('click the bench again', { at: await click(x, z) }); await openGod();
  step('opened again, the view was left out', await shown());
  await page.locator('[data-about-drop="selected"]').click({ timeout: 40000 }).catch(() => {}); await page.locator('[data-about-drop="view"]').click({ timeout: 12000 }).catch(() => {});
  await send('hello, nothing chosen goes with this');
  await page.locator('[data-about-add="view"]').click({ timeout: 40000 }).catch((e) => step('no way to put the view back', { e: String(e).slice(0, 90) }));
  await page.keyboard.press('Escape'); await sleep(500); await build(); step('click the bench a third time', { at: await click(x, z) }); await openGod();
  for (const n of [960, 990]) { await page.locator('[data-god-console] textarea').fill('ж'.repeat(n)); await sleep(300); step(`a text of ${n * 2} bytes`, { about: (await shown()).about }); await shot(page, join(out, `long-${n}.png`)); }
  await send('ж'.repeat(960));
  ear.kill();
}

/** What a creator still can't have in one sentence: each wish with the nearest words there are, and what comes back. */
async function wishes([hx, hz], ground) {
  const g = (dx, dz) => `${+(hx + dx).toFixed(2)},${+(hz + dz).toFixed(2)}`, W = facts.wishes = [], one = (a) => a?.names?.['1'];
  const ask = async (wish, ...words) => { const r = await god(...words); W.push({ wish, words: words.join(' ').slice(0, 400), ms: r.end - r.start, answer: r.answer, err: r.answer ? undefined : `${r.out}${r.err}`.slice(-500) }); save(); say(wish, '|', words.join(' ').slice(0, 130), '|', JSON.stringify(r.answer ?? r.err.slice(-300)).slice(0, 420)); return r.answer; };
  const seen = async (n, x, z, d = 9) => { await fly(hx + x, 1, hz + z, d); await sleep(3500); await shot(page, join(out, `${n}.png`)); };
  const put = async (kind, dx, dz) => one((await god('place', kind, '--in', ground, '--at', g(dx, dz))).answer);
  const trees = (await ask('kinds', 'find', 'tree', '--lines')), tree = 'eden:tree';
  const t = await put(tree, -6, -6), b = [await put('eden:bench', 0, 0), await put('eden:bench', 3, 0), await put('eden:bench', 6, 0)], st = await put('eden:statue', 6, -6);
  say('stands', JSON.stringify({ t, b, st, trees: !!trees }));
  await ask('twice as big', 'set', b[0], '23', '2000000'); await ask('twice as big', 'set', b[0], 'scale', '2000000'); await ask('twice as big', 'place', 'eden:bench', '--in', ground, '--at', g(0, 3), '--field', '23=2000000');
  await seen('big', 2, 1);
  const at = [hx + 3, 0, hz], half = 0.5 * Math.PI / 2, lie = [Math.cos(half), 0, 0, Math.sin(half)].map((v) => Math.round(v * 2 ** 30));
  await ask('on its side', 'batch', JSON.stringify([{ op: 'move', node: b[1], at, orientation: lie }])); await seen('side', 3, 0, 6);
  await ask('up in the air', 'move', b[2], '--at', `${hx + 6},3,${hz}`); await seen('air', 6, 0, 8);
  await ask('a lamp at each bench', 'batch', JSON.stringify(b.map((id, i) => ({ op: 'place', name: i + 1, kind: 'eden:lamp_post', in: ground, beside: id }))));
  await ask('a lamp at each bench', 'place', 'eden:lamp_post', '--in', ground, '--beside', b[0]);
  await ask('all but this one', 'select', '--kind', 'eden:bench', '--not', b[0], '--recolor', '#884422'); await ask('these two', 'select', '--ids', `${b[0]},${b[1]}`, '--recolor', '#884422');
  await ask('these two', 'remove', b[0], b[1]); await ask('these two', 'recolor', b[0], b[1], '#884422');
  await ask('a wood on that hill', 'place', tree, '--in', ground, '--near', t, '--count', '20'); await ask('a wood on that hill', 'place', tree, '--in', ground, '--at', g(-20, -20), '--grid', '5x4', '--gap', '3');
  await seen('wood', -20, -20, 26);
  await god('remove', b[2]); await god('recolor', b[0], '#224488'); await god('place', 'eden:stool', '--in', ground, '--at', g(9, 5));
  await ask('only that bench back', 'undo', b[2]); await ask('only that bench back', 'undo', '--thing', b[2]); await ask('only that bench back', 'history', '--thing', b[2]);
  await ask('let it snow', 'weather', '--kind', 'snow'); await ask('rain only over the garden', 'weather', '--kind', 'rain', '--in', ground);
  await ask('tell everybody', 'announce', ground, 'The party begins at nine.', '--for', '30');
  await ask('see what I see', 'look', '--view', `${hx},8,${hz + 9},${hx},0,${hz}`, '--out', join(out, 'view.png'));
  // its size, twice drawn: as the page is told of it, and as a page opened afterwards has it
  const two = [await put('eden:crate', 12, 8), await put('eden:crate', 15, 8)]; await ask('twice as big', 'set', two[1], '23', '2000000'); await seen('size-now', 13.5, 8, 8);
  await page.reload(); await waitLive(page, 960); await sleep(8000); await seen('size-later', 13.5, 8, 8);
  await ask('twice as big', 'describe', two[1]); await ask('what stands in its way', 'clear', g(16.2, 8), '--size', '0.6x0.6');
  // a standing house with rooms: its colours, a room, a door, a window, a storey, all in it
  await ask('a cottage', 'scene', 'place', 'cottage', '--at', g(-14, 14));
  const nodesNow = async () => { const f = join(work, 'h.json'); await god('export', f); return JSON.parse(readFileSync(f, 'utf8')).nodes; }, ns = await nodesNow();
  const plain = (n) => n.kind.split('@')[0], under = (id) => ns.filter((n) => n.parent === id).flatMap((n) => [n, ...under(n.id)]);
  const h = ns.find((n) => /:(cottage|house|building)$/.test(plain(n)) && n.parent === ground) ?? ns.find((n) => under(n.id).some((k) => /:floor$/.test(plain(k))) && plain(n) !== 'eden:ground');
  say('building', JSON.stringify(h ?? null).slice(0, 1500)); facts.kinds = [...new Set(ns.map(plain))]; save();
  if (h?.id) {
    const inHouse = under(h.id), of = (re) => inHouse.find((n) => re.test(plain(n))); facts.house = inHouse.map((n) => [n.id, plain(n), Object.keys(n.fields ?? {}).join()]); save(); say('in the house', JSON.stringify(facts.house).slice(0, 1200));
    await seen('house-0', -14, 14, 16);
    await ask('the house', 'describe', h.id); await ask('blue walls', 'recolor', h.id, '#3366cc', '--part', 'no-such-part'); await ask('blue walls', 'recolor', h.id, '#3366cc', '--part', 'wall'); await seen('house-wall', -14, 14, 16);
    await ask('blue house', 'recolor', h.id, '#3366cc'); await seen('house-blue', -14, 14, 16);
    const room = of(/:room$/), door = of(/door/), win = of(/window/);
    if (room) { await ask('that room 2 m longer', 'describe', room.id); await ask('that room 2 m longer', 'reshape', room.id, '--rect', `${hx - 14},${hz + 14},9,7`); }
    if (door) await ask('no door there', 'remove', door.id); if (win) { await ask('one window less', 'remove', win.id); await ask('one window more', 'clone', win.id, '--by', '1,0'); }
    await ask('one storey more', 'set', h.id, 'floors', '3'); await ask('a bigger house', 'set', h.id, '23', '1500000'); await seen('house-big', -14, 14, 20);
  }
  await ask('a cottage with two rooms', 'recommend', 'a cottage with two rooms and a garden'); await ask('a cottage with two rooms', 'find', 'house', '--lines'); await ask('a cottage', 'place', 'eden:house', '--in', ground, '--at', g(20, 14)); await seen('house', 20, 14, 22);
  await ask('made of marble', 'set', b[0], 'material', 'marble'); await ask('last', 'undo');
}

/** `look --message` on the page a world really serves (reader U's list, RdU-689): the owner's screen beside the helper's picture, a cross where the
 *  helper is told each thing stands, in a house, far away, moved since, in a phone's window, and what is answered when there is no picture. */
async function sight([hx, hz], ground) {
  const { pairSeat } = await import('../playtest/arena/new-engine/seat.mjs'), { statSync } = await import('node:fs');
  const A = facts.sight = { steps: [] }, step = (name, v) => { A.steps.push({ name, ...v }); save(); say(name, JSON.stringify(v).slice(0, 900)); };
  const g = (dx, dz) => `${+(hx + dx).toFixed(2)},${+(hz + dz).toFixed(2)}`, put = async (...w) => { const r = await god('place', ...w); if (!r.answer?.ok) step('not placed', { w: w.join(' '), a: r.answer ?? r.err.slice(-200) }); return r.answer?.names?.['1']; };
  const bench = await put('eden:bench', '--in', ground, '--at', g(0, 0)), table = await put('eden:table', '--in', ground, '--at', g(4, 0)), cup = await put('eden:crate', '--on', table) ?? await put('eden:coffee_mug', '--on', table);
  const abode = await put('eden:house', '--in', ground, '--at', g(-10, 0)), behind = await put('eden:crate', '--in', ground, '--at', g(-10, -9)), gone = await put('eden:stool', '--in', ground, '--at', g(2, 3));
  const area = one((await god('name-place', 'Trial yard', '--rect', `${g(0, 0)},8,8`)).answer);
  function one(a) { return a?.names?.['1'] ?? a?.place?.id ?? a?.place; }
  let soul = null, seat = null;
  try {
    seat = await pairSeat({ world: { directory: world.base, gateway: JSON.parse(readFileSync(join(home, 'config.json'), 'utf8')).worlds[world.slug].gateway, world: world.slug, page: world.page }, dir: join(work, 'seats'), label: 'walker', pkg: PKG });
    await seat.join(); await seat.cli('walk', g(-2, 5), '--wait');
    { const ns = (await god('describe')).answer?.nodes ?? [], who = ns.find((n) => n.name === 'walker') ?? ns.find((n) => n.soul || /humanoid|body/i.test(n.kind ?? '')); soul = who?.id ?? null; step('the Soul', { who, kinds: who ? undefined : [...new Set(ns.map((n) => n.kind))].slice(0, 40) }); }
  } catch (e) { step('no Soul', { e: String(e).slice(0, 300) }); }
  step('placed', { bench, table, cup, abode, behind, gone, area, soul }); await god('remove', gone);
  // the pictures the helper's own browser makes: Playwright of this checkout
  const own = ['.', 'apps/web', 'tools', 'v2/web'].map((d) => join(process.cwd(), d)).find((d) => ['playwright', 'playwright-core', '@playwright/test'].some((n) => { try { return !!createRequire(join(d, 'noop.js')).resolve(n); } catch { return false; } }));
  env.SOULS_PLAYWRIGHT = own ?? '';
  const lines = [], ear = spawn(process.execPath, [GOD, 'listen', '--follow'], { env, cwd: work, stdio: ['ignore', 'pipe', 'inherit'] });
  let part = ''; ear.stdout.on('data', (d) => { part += d; for (let i; (i = part.indexOf('\n')) >= 0; part = part.slice(i + 1)) { try { lines.push(...(JSON.parse(part.slice(0, i)).events ?? [])); } catch { /* not a line */ } } });
  page.once('dialog', (d) => d.accept('Ada').catch(() => {}));
  await page.locator('button.account-sign-in').first().click({ timeout: 64000 });
  await page.waitForSelector('[data-god-open], [aria-label^="God mode"]', { timeout: 240000 }); await waitLive(page, 480);
  const panel = () => page.locator('dialog[data-god-modal][open]').first().isVisible().catch(() => false);
  const openGod = async () => { if (!await panel()) { const b = page.locator('[data-god-open], [aria-label^="God mode"]').first(); if (await b.isVisible()) await b.click({ timeout: 64000 }); else await b.evaluate((e) => e.click()); } await page.locator('[data-god-console] textarea').waitFor({ timeout: 240000 }); };
  const shut = async () => { for (let k = 0; k < 3 && await panel(); k++) { await page.keyboard.press('Escape'); await sleep(500); } };
  const cam = () => page.evaluate(() => { const e = window.__soulsEntity; return { from: e.camera.position.toArray().map((v) => +v.toFixed(2)), to: e.controls.target.toArray().map((v) => +v.toFixed(2)), fov: e.camera.fov, w: innerWidth, h: innerHeight }; });
  const type = async (words) => { const n = lines.length; await page.locator('[data-god-console] textarea').fill(words); await page.keyboard.press('Enter'); for (let i = 0; i < 100 && lines.length === n; i++) await sleep(100); return lines.slice(n).find((e) => e.kind === 'mail'); };
  // a message about any things, as the page writes it: its own chips are taken off, and the line it would write is written with its view as it stands
  const tell = async (words, ids) => { await openGod(); for (const k of ['selected', 'box', 'point', 'view']) await page.locator(`[data-about-drop="${k}"]`).click({ timeout: 5600 }).catch(() => {}); const c = await cam(); return { c, m: await type(`${words}\nabout: ${JSON.stringify({ selected: ids.map((id) => ({ id })), view: { from: c.from, to: c.to } })}`) }; };
  const marked = async (n, file, spots) => { const q = await page.context().newPage(), size = pngSize(file); await q.setViewportSize({ width: size[0], height: size[1] });
    await q.setContent(`<body style="margin:0"><img src="data:image/png;base64,${readFileSync(file).toString('base64')}" style="position:absolute;left:0;top:0">${Object.entries(spots ?? {}).filter(([, v]) => Array.isArray(v)).map(([id, [x, y]]) => `<div style="position:absolute;left:${x - 14}px;top:${y - 1}px;width:28px;height:2px;background:#f0f"></div><div style="position:absolute;left:${x - 1}px;top:${y - 14}px;width:2px;height:28px;background:#f0f"></div><b style="position:absolute;left:${x + 8}px;top:${y + 5}px;color:#f0f;font:12px sans-serif;text-shadow:0 0 3px #fff,0 0 3px #fff">${called[id] ?? id.slice(-6)}</b>`).join('')}`);
    await sleep(300); await q.screenshot({ path: join(out, `${n}.png`) }); await q.close(); };
  const pngSize = (f) => { const b = readFileSync(f); return [b.readUInt32BE(16), b.readUInt32BE(20)]; };
  const called = { [bench]: 'bench', [table]: 'table', [cup]: 'on the table', [abode]: 'house', [behind]: 'behind the house', [soul]: 'the Soul', [area]: 'the area', [gone]: 'gone' };
  const look = async (n, m, ...more) => { const f = join(out, `${n}-helper.png`), r = await god('look', '--message', m.id, '--out', f, ...more), a = r.answer, v = a?.about?.view ?? m.about?.view, off = a?.camera?.eye && v ? [Math.hypot(...a.camera.eye.map((e, i) => e - v.from[i])), Math.hypot(...a.camera.target.map((e, i) => e - v.to[i]))].map((d) => +d.toFixed(2)) : null;
    step(`look: ${n}`, { ms: r.end - r.start, picture: !!a?.picture, kB: a?.picture && existsSync(f) ? Math.round(statSync(f).size / 1024) : 0, off, camera: a?.camera, in_picture: Object.fromEntries(Object.entries(a?.in_picture ?? {}).map(([id, w]) => [called[id] ?? id, w])), why: a?.why, words: a?.words ? Object.keys(a.words) : undefined, note: a?.note, code: a?.code, detail: a?.detail, err: a ? undefined : `${r.out}${r.err}`.slice(-600) });
    if (a?.picture && existsSync(f)) await marked(`${n}-marked`, f, a.in_picture); return a; };
  const screen = async (n) => { await shut(); await shot(page, join(out, `${n}-owner.png`)); };
  const all = [bench, table, cup, abode, behind, soul, area, gone].filter(Boolean);
  // 1 to 3: a wide window, with the panel open as they write
  await fly(hx - 3, 0.5, hz, 20); await sleep(5000);
  const first = await tell('what is all this?', all); step('told', { about: first.m?.about }); await screen('1-wide'); await look('1-wide', first.m);
  // the thing itself chosen by a click, as an owner does it
  await fly(hx, 1, hz, 9); await sleep(3500); await openGod(); await page.locator('[data-build-open="select"]').click({ timeout: 64000 }); await page.locator('[data-build-bar]').waitFor({ timeout: 80000 }); await sleep(500);
  const at = await page.evaluate(([a, b]) => { const e = window.__soulsEntity, V = e.camera.position.constructor, p = new V(a, (e.layer.groundAt(a, b) ?? 0) + 0.3, b).project(e.camera), q = e.renderer.domElement.getBoundingClientRect(); return [q.left + (p.x + 1) / 2 * q.width, q.top + (1 - p.y) / 2 * q.height]; }, [hx, hz]); await page.mouse.click(...at); await sleep(600);
  await openGod(); await page.locator('[data-about-add="view"]').click({ timeout: 12000 }).catch(() => {}); await sleep(300); await shot(page, join(out, '2-click-panel.png'));
  const click = await type('make THAT one red'); step('told by a click', { about: click?.about }); await screen('2-click'); await look('2-click', click);
  // a phone's tall window
  await page.setViewportSize({ width: 390, height: 844 }); await sleep(2500); await fly(hx, 1, hz, 9); await sleep(3500);
  const phone = await tell('and this?', [bench, table]).catch((e) => { step('no message from the tall window', { e: String(e).slice(0, 200) }); return null; });
  if (phone?.m) { await screen('3-phone'); await look('3-phone', phone.m); await look('3-phone-tall', phone.m, '--size', '390x844'); }
  await page.setViewportSize({ width: 1280, height: 800 }); await sleep(1500);
  // 4: in a house, downstairs and upstairs
  for (const [n, y] of [['4-downstairs', 1.2], ['5-upstairs', 4.2]]) { await fly(hx - 10, y, hz, 9); await sleep(3000); await page.evaluate(([x, y, z]) => { const e = window.__soulsEntity; e.controls.target.set(x + 4.5, y - 0.4, z - 4); e.camera.position.set(x, y, z); e.controls.update?.(); }, [hx - 10, y + 0.4, hz]); await sleep(4500); const t = await tell('in here', [abode]); step(`stood: ${n}`, { c: t.c }); await screen(n); await look(n, t.m); }
  // 5: far from where the page opens, soon after and later
  const D = (await god('describe')).answer.nodes.filter((n) => n.parent === ground && Array.isArray(n.at) && /:(house|cottage|hall|tower|shop|barn|chapel|townhouse)/.test(n.kind)).map((n) => [Math.hypot(n.at[0] - hx, n.at[2] - hz), n]).sort((a, b) => b[0] - a[0])[0];
  if (D) { const [m, n] = D; called[n.id] = n.kind.split('@')[0]; await fly(n.at[0], n.at[1] + 2, n.at[2], 40); await sleep(9000); const t = await tell('that one far away', [n.id]); await screen('6-far'); step('how far', { m: Math.round(m), kind: n.kind.split('@')[0] }); await look('6-far', t.m);
    const q = await page.context().newPage(); await q.setViewportSize({ width: 1280, height: 720 }); const u = new URL(world.page); u.searchParams.set('shot', '1'); await q.goto(u.href); await q.waitForFunction(() => window.v2?.capture?.ready(), null, { timeout: 960000 });
    await shot(q, join(out, '6-far-opening.png'));
    const t0 = await q.evaluate(([a, b]) => { window.__soulsEntity.shotCamera(a, b); return performance.now(); }, [t.c.from, t.c.to]), seen = [];
    for (const ms of [400, 900, 1700, 3000, 6000, 10_000]) { await q.waitForFunction((x) => performance.now() >= x, t0 + ms, { polling: 20 }); seen.push({ ms, ...(await q.evaluate(() => { const s = window.__soulsEntity.stats(); return { draws: s.draws, tris: s.tris }; })) }); await shot(q, join(out, `6-far-after-${ms}.png`)); }
    step('drawn after the camera moved', { seen, owner: t.c, shot: await q.evaluate(() => { const e = window.__soulsEntity; return { fov: e.camera.fov, from: e.camera.position.toArray().map((v) => +v.toFixed(2)), w: innerWidth, h: innerHeight }; }) }); await q.close(); }
  // (a) again: a building the world came with that has more storeys than its kind; every one of its walls
  { const ns = (await god('describe')).answer.nodes, by = new Map(ns.map((n) => [n.id, n])), n = new Map(); for (const f of ns) if (/:floor(@|$)/.test(f.kind)) n.set(f.parent, (n.get(f.parent) ?? 0) + 1);
    const own = { house: 2, cottage: 1, shop: 2, townhouse: 3, tower: 3, cabin: 1, hall: 1, shed: 1, barn: 1 }, name = (k) => k.split('@')[0].split(':')[1], tall = [...n].map(([id, c]) => [c - (own[name(by.get(id)?.kind ?? ':')] ?? 99), c, by.get(id)]).filter((t) => t[0] > 0).sort((x, y) => y[0] - x[0])[0];
    step('taller than its kind', { of: tall ? [name(tall[2].kind), tall[1], tall[2].id] : null, floors: [...new Set([...n].map(([id, c]) => `${name(by.get(id)?.kind ?? ':none')} ${c}`))] });
    const h = tall?.[2]; if (h?.at) { await shut(); await fly(h.at[0], h.at[1] + 5, h.at[2], 24); await sleep(6000); await shot(page, join(out, '9-tall-before.png')); const r = (await god('recolor', h.id, '#2040ff', '--part', 'walls')).answer; await sleep(4500); await shot(page, join(out, '9-tall-walls.png')); step('its walls blue', { ok: r?.ok, code: r?.code, detail: r?.detail }); step('a storey it has not', { a: (await god('recolor', h.id, '#2040ff', '--part', 'level-9')).answer?.code }); } }
  // 6: moved since
  await god('move', bench, '--by', '2,2'); await look('7-moved', click);
  // 7: a page that is not there, no browser, answered, the program started again
  await look('8-no-page', click, '--page', Object.assign(new URL(world.page), { port: '9' }).href);
  const was = [env.SOULS_PLAYWRIGHT, env.PATH]; env.SOULS_PLAYWRIGHT = ''; env.PATH = '/usr/bin:/bin'; await look('8-no-browser', click); [env.SOULS_PLAYWRIGHT, env.PATH] = was;
  step('answered', { ok: (await god('ack', click.id, 'It is red now.', '--close', 'done')).answer?.ok }); await look('8-answered', click);
  const fresh = await tell('and this one?', [bench]); ear.kill(); await god('quit'); await sleep(2500); await look('8-program-anew', click); for (let k = 0; k < 6; k++) { const o = (await god('pending')).answer; if (JSON.stringify(o ?? '').includes(fresh.m.id)) { step('the open one is back', { asks: k + 1 }); break; } await sleep(2000); } await look('8-open-one', fresh.m);
  await seat?.stop?.().catch(() => {});
}

/** The second order of 25 Dec, each sentence as a helper sends it, looked at on the open page and checked in what the world holds: what is painted
 *  and what is refused (a), many over ground and one at each (c), the edit that is meant undone (d). */
async function second([hx, hz], ground) {
  const S = facts.second = [], g = (dx, dz) => `${+(hx + dx).toFixed(2)},${+(hz + dz).toFixed(2)}`, one = (a) => a?.names?.['1'];
  const ask = async (said, ...words) => { const r = await god(...words), row = { said, words: words.join(' ').slice(0, 300), ms: r.end - r.start, answer: r.answer, err: r.answer ? undefined : `${r.out}${r.err}`.slice(-500) }; S.push(row); save(); say(said, '|', row.words.slice(0, 140), '|', row.ms, 'ms |', JSON.stringify(row.answer ?? row.err).slice(0, 700)); return r.answer; };
  const seen = async (n, x, z, d) => { await fly(hx + x, 1, hz + z, d); await sleep(4500); await shot(page, join(out, `${n}.png`)); };
  const held = async () => { const f = join(work, 'second.json'); await god('export', f); return JSON.parse(readFileSync(f, 'utf8')).nodes; };
  const check = (what, ok, more) => { S.push({ check: what, ok, ...(more === undefined ? {} : { more }) }); save(); say(ok ? 'RIGHT' : 'WRONG', what, more === undefined ? '' : JSON.stringify(more).slice(0, 500)); };
  // (a) four cottages: as they come, the roof blue, the storey blue, the walls blue
  const homes = []; for (const [i, part] of [null, 'roof', 'level-0', 'walls'].entries()) { const id = one((await god('place', 'eden:cottage', '--in', ground, '--at', g(i * 14 - 21, 0))).answer); homes.push(id); if (part) await ask(`that one's ${part} blue`, 'recolor', id, '#2040ff', '--part', part); }
  await seen('a-four', 0, 2, 34); for (const i of [1, 2, 3]) await seen(`a-${['', 'roof', 'level-0', 'walls'][i]}`, i * 14 - 21, 0, 13);
  const before = JSON.stringify((await held()).filter((n) => homes.includes(n.id)));
  const chimney = await ask('its chimney blue', 'recolor', homes[1], '#2040ff', '--part', 'chimney'), big = await ask('twice as big', 'set', homes[1], '23', '2000000'), bigger = await ask('twice as big', 'place', 'eden:bench', '--in', ground, '--at', g(0, 9), '--field', '23=2000000');
  check('a part it has not, a size: refused, nothing changed', [chimney, big, bigger].every((a) => a?.ok === false) && before === JSON.stringify((await held()).filter((n) => homes.includes(n.id))), [chimney?.code, big?.code, bigger?.code, chimney?.names]);
  for (const id of homes) await god('remove', id);
  // (c) an area with a pond, a path and three benches; a wood over it, a lamp at each bench
  await god('place', 'eden:pond', '--circle', `${g(-8, -8)},6`, '--in', ground); await god('place', 'eden:footpath', '--path', JSON.stringify([[hx - 15, hz + 5], [hx + 15, hz + 5]]), '--width', '3', '--in', ground);
  const benches = []; for (const dx of [-10, 0, 10]) benches.push(one((await god('place', 'eden:bench', '--in', ground, '--at', g(dx, 8))).answer));
  await ask('call this Birch Hill', 'name-place', 'Birch Hill', '--rect', `${g(0, 0)},30,30`); await seen('c-0-empty', 0, 2, 32);
  const would = await ask('sixteen trees on Birch Hill (asked first)', 'check', 'place', 'eden:tree', '--scatter', '16', '--in', 'Birch Hill'), N = would?.ok ? 16 : would?.fits ?? 0, wood = await ask(`as many as fit, ${N}`, 'place', 'eden:tree', '--scatter', String(N), '--in', 'Birch Hill'), trees = Object.values(wood?.names ?? {});
  await seen('c-1-wood', 0, 2, 32);
  const put = await ask('a lamp at each bench', 'place', 'eden:lamp_post', '--each', 'eden:bench', '--in', 'Birch Hill'), lamps = Object.values(put?.names ?? {}); await seen('c-2-lamps', 0, 6, 26);
  const at = (n) => [Number(n.pose.at[0]) / 1e6 - hx, Number(n.pose.at[2]) / 1e6 - hz], now = new Map((await held()).map((n) => [n.id, n])), T = trees.map((id) => at(now.get(id))), B = benches.map((id) => at(now.get(id))), L = lamps.map((id) => at(now.get(id)));
  check(`${N} trees, none in the pond, none on the path, all in the area`, N > 0 && T.length === N && T.every(([x, z]) => Math.hypot(x + 8, z + 8) > 6 && Math.abs(z - 5) > 1.5 && Math.abs(x) <= 15 && Math.abs(z) <= 15), { would: would?.would, T });
  check('a lamp at each bench', L.length === 3 && B.every((b) => L.some((l) => Math.hypot(l[0] - b[0], l[1] - b[1]) < 3)), L);
  const wet = await ask('a cottage there, in the pond', 'scene', 'place', 'cottage', '--at', g(-8, -8)); check('a cottage in the pond is refused', wet?.ok === false && /water/.test(wet.detail ?? ''), wet?.detail);
  await ask('all lamps red but that one', 'select', '--kind', 'eden:lamp_post', '--in', 'Birch Hill', '--not', lamps[0] ?? '0-0', '--recolor', '#c0392b');
  // (d) a stool since; then the wood goes, the lamps and the stool stay; and it comes back
  const stool = one((await ask('a stool by the path', 'place', 'eden:stool', '--in', ground, '--at', g(3, 8))));
  const list = await ask('what did you do?', 'undo', '--list'), of = list?.edits?.find((e) => e.things?.includes(trees[0])); say('the list:', JSON.stringify(list?.edits?.map((e) => [e.edit, e.yours, e.did, e.when]).slice(0, 12)), list?.note);
  await ask('take the trees away again, keep the rest', 'undo', '--edit', String(of?.edit)); await seen('d-1-no-wood', 0, 2, 32);
  const has = new Set((await held()).map((n) => n.id)); check('the trees are gone, the lamps, benches and the stool stand', trees.length === N && !trees.some((i) => has.has(i)) && [...lamps, ...benches, stool].every((i) => has.has(i)));
  const twice = await ask('once more', 'undo', '--edit', String(of?.edit)); check('the same number again is refused', twice?.code === 'undo.not-kept', twice?.fix);
  const back = (await ask('what can come back?', 'undo', '--list', '3'))?.undone?.[0]; await ask('no, bring the trees back', 'redo', '--edit', String(back?.edit)); await seen('d-2-wood-again', 0, 2, 32);
  const again = new Map((await held()).map((n) => [n.id, n])); check('every tree stands where it stood', trees.length === N && trees.every((id, i) => again.has(id) && JSON.stringify(at(again.get(id))) === JSON.stringify(T[i])));
}

/** Why the client's own browser draws no world: the page opened as src/shoot/shoot.mjs opens it, by each browser and each set of flags. */
async function why() {
  const W = facts.why = [], pw = (await import(pathToFileURL(join(SRC, 'shoot/shoot.mjs')).href)).findPlaywright(['.', 'apps/web', 'tools', 'v2/web'].map((d) => join(process.cwd(), d))), u = new URL(world.page); u.searchParams.set('shot', '1');
  if (!pw?.chromium) throw new Error('no driver found'); say('driver found, its own browser', pw.chromium.executablePath());
  const one = async (name, channel, args) => {
    const t0 = Date.now(), row = { name, at: [], says: [] }; W.push(row); let ctx = null;
    try {
      ctx = await pw.chromium.launchPersistentContext(join(work, `why-${W.length}`), { headless: true, ...(channel ? { channel } : {}), args: [...args, '--mute-audio', '--disable-background-timer-throttling', '--disable-renderer-backgrounding'], viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
      const p = ctx.pages()[0] ?? await ctx.newPage();
      row.gl = await p.evaluate(() => { const g = document.createElement('canvas').getContext('webgl2'), x = g?.getExtension('WEBGL_debug_renderer_info'); return g ? `${g.getParameter(x?.UNMASKED_RENDERER_WEBGL ?? g.RENDERER)}` : null; }); say(name, 'webgl2:', row.gl, 'version', ctx.browser()?.version());
      p.on('console', (m) => { if (/error|warning/.test(m.type()) && row.says.length < 40) row.says.push(`${m.type()}: ${m.text().slice(0, 260)}`); }); p.on('pageerror', (e) => row.says.push(`thrown: ${String(e).slice(0, 260)}`)); p.on('crash', () => row.says.push('the page crashed'));
      await p.goto(u.href, { waitUntil: 'domcontentloaded', timeout: 480000 }); const t1 = Date.now(); let ready = null;
      while (Date.now() - t1 < 150_000 && ready === null) { await new Promise((r) => setTimeout(r, 5000));
        const st = await p.evaluate(() => { const g = globalThis, c = g.v2?.capture; return { shotReady: !!g.__shotReady, hook: !!c, ready: !!c?.ready(), t: g.v2?.director?.t ?? null, layer: g.__soulsEntity?.layer?.model?.entities?.size ?? null, canvas: document.querySelectorAll('canvas').length, tab: document.visibilityState, text: document.body.innerText.replace(/\s+/g, ' ').slice(0, 160) }; }).catch((e) => ({ e: String(e).slice(0, 160) }));
        row.at.push({ s: Math.round((Date.now() - t1) / 1000), ...st }); if (st.ready) ready = Date.now() - t1; if (st.e && /closed|crash/i.test(st.e)) break; }
      row.readyMs = ready; say(ready === null ? 'WRONG' : 'RIGHT', name, 'ready after', ready, 'ms; last', JSON.stringify(row.at.at(-1))); for (const l of [...new Set(row.says)].slice(0, 12)) say('   ', l);
      await p.screenshot({ path: join(out, `why-${W.length}.png`), timeout: 480000 }).catch((e) => say('no picture', String(e).slice(0, 200)));
    } catch (e) { row.e = String(e).slice(0, 400); say('FAILED', name, row.e); }
    await ctx?.close().catch(() => {}); row.ms = Date.now() - t0; save();
  };
  const A = ['--ignore-gpu-blocklist'], B = ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'];
  say('the page asked', u.href.replace(/^https?:\/\/[^/]+/, '')); await one('chrome, first flags', 'chrome', A); await one('chrome, second flags', 'chrome', B); await one('chromium, first flags', 'chromium', A); await one('chromium, second flags', 'chromium', B);
  await page.close(); await one('chrome, first flags, no other page open', 'chrome', A); await one('chrome, second flags, no other page open', 'chrome', B);
}

/** What a helper changes in quick succession, with the page in view and with its tab in the background: what the page's own record then has. */
async function between([hx, hz], ground) {
  const B = facts.between = [], one = (a) => a?.names?.['1'], g = (dx, dz) => `${+(hx + dx).toFixed(2)},${+(hz + dz).toFixed(2)}`, wrong = { all: 0, asked: 0 };
  const eid = (id) => { const node = String(id).replace(/-(\d+)$/, '.$1'); if (/^[eh]_[a-z0-9]{4,12}$/.test(node)) return node; let h = 2166136261; for (let i = 0; i < node.length; i++) h = Math.imul(h ^ node.charCodeAt(i), 16777619); let k = h ^ 0x9e3779b9; for (let i = node.length - 1; i >= 0; i--) k = Math.imul(k ^ node.charCodeAt(i), 16777619); return `e_v${((h >>> 0).toString(36) + (k >>> 0).toString(36)).slice(0, 11)}`; };
  const act = async (...w) => { const r = await god(...w); if (!r.answer?.ok) say('refused:', w.join(' '), JSON.stringify(r.answer ?? r.err).slice(0, 300)); return r.answer; };
  const has = (ids) => page.evaluate((ids) => { const L = window.__soulsEntity.layer; return ids.map((id) => { const e = L.model.entities.get(id); return e ? { tint: e.state?.tint ?? null, r: [e.r ?? 0].flat()[0], drawn: L.drawn.has(id) } : null; }); }, ids.map(eid));
  const frames = () => page.evaluate(() => new Promise((done) => { let n = 0, on = true; const f = () => { if (on) { n++; requestAnimationFrame(f); } }; requestAnimationFrame(f); setTimeout(() => { on = false; done({ frames: n, tab: document.visibilityState }); }, 3000); }));
  say('pictures in 3 s', JSON.stringify(await frames()));
  for (const [round, hidden] of [['in view', false], ['in view again', false], ['tab in the background', true], ['tab in the background again', true]]) {
    const old = []; for (let i = 0; i < 9; i++) old.push(one(await act('place', 'eden:bench', '--in', ground, '--at', g((i % 3) * 4 - 6, Math.floor(i / 3) * 3 - 4))));
    await fly(hx, 1, hz, 20); await sleep(5000); const before = await has(old);
    if (before.some((e) => !e?.drawn)) { say('WRONG the trial itself: the nine benches are not all found on the page before the round', JSON.stringify(before)); throw new Error('the page is not found to have the benches'); } if (hidden) { await page.evaluate(() => window.__hide(true)); say('hidden', JSON.stringify(await frames())); }
    const t = Date.now(), fresh = [];
    for (const id of old.slice(0, 3)) await act('remove', id);
    for (const id of old.slice(3, 6)) await act('recolor', id, '#c0392b');
    for (const id of old.slice(6)) await act('move', id, '--by', '0,0', '--yaw', '1.5');
    for (let i = 0; i < 3; i++) { const id = one(await act('place', 'eden:crate', '--in', ground, '--at', g(i * 4 - 6, 6))); fresh.push(id); await act('recolor', id, '#2040ff'); }
    const took = Date.now() - t; if (hidden) await page.evaluate(() => window.__hide(false));
    await sleep(8000); const now = await has([...old, ...fresh]), ok = now.map((e, i) => (i < 3 ? e === null : i < 6 ? e?.tint === '#c0392b' : i < 9 ? !!e && !!before[i] && Math.abs(Math.abs(e.r - before[i].r) - 1.5) < 0.02 : e?.tint === '#2040ff'));
    const count = (a, b) => `${ok.slice(a, b).filter(Boolean).length} of 3`, row = { round, tookMs: took, 'gone': count(0, 3), 'painted': count(3, 6), 'turned': count(6, 9), 'placed and painted': count(9, 12) }; B.push({ ...row, before, now }); save();
    wrong.all += ok.filter((x) => !x).length; wrong.asked += ok.length; say(ok.every(Boolean) ? 'RIGHT' : 'WRONG', JSON.stringify(row)); await shot(page, join(out, `between-${B.length}.png`));
    // a page opened now has it all: the world is right
    if (ok.some((x) => !x)) say('  the page has', JSON.stringify(now));
    for (const id of [...old.slice(3), ...fresh]) await act('remove', id);
    await sleep(5000); const left = (await has([...old, ...fresh])).filter(Boolean).length; say(left ? 'WRONG' : 'RIGHT', 'all taken away again, one after the other: still on the page', left); wrong.left = (wrong.left ?? 0) + left;
  }
  say('IN ALL', JSON.stringify(wrong)); facts.wrong = wrong; save();
}

/** Every field number a creator can hand `god set`: what the world answers, and whether the page then draws anything otherwise: at once, in a page
 *  opened later, and in one opened after the world started again. What stands near is compared, each thing's place, size, colours. */
async function fieldsTried([hx, hz], ground) {
  const F = facts.fields = [], log = join(world.world.dir, 'logs/worldd.log'), text = () => readFileSync(log, 'utf8');
  const sig = (x, z, r) => page.evaluate(([x, z, r]) => {
    const L = window.__soulsEntity.layer, o = {};
    for (const [id, d] of L.drawn) {
      const q = d.obj?.position; if (!q || Math.hypot(q.x - x, q.z - z) > r) continue;
      const parts = []; d.obj.updateMatrixWorld(true);
      d.obj.traverse((m) => { if (!m.isMesh || m.userData.shadowProxy) return; const c = (Array.isArray(m.material) ? m.material : [m.material]).map((k) => k.color?.getHexString?.() ?? '').join(); const g = m.geometry; g.computeBoundingBox?.(); const b = g.boundingBox; let col = 0; const a = g.attributes?.color; if (a) for (let i = 0; i < a.array.length; i += 7) col = (col * 31 + Math.round(a.array[i] * 255)) >>> 0; parts.push([m.name, m.visible, c, col, g.attributes?.position?.count, b ? [...b.min.toArray(), ...b.max.toArray()].map((v) => v.toFixed(2)).join() : '', m.matrixWorld.elements.map((v) => v.toFixed(2)).join()].join('|')); });
      o[id] = parts.sort().join('\n');
    }
    return o;
  }, [x, z, r]);
  const steady = async (x, z, r) => { const a = await sig(x, z, r); await sleep(700); const b = await sig(x, z, r); return Object.fromEntries(Object.entries(b).filter(([k, v]) => a[k] === v)); };
  const differs = (a, b) => [...new Set([...Object.keys(a), ...Object.keys(b)])].filter((k) => a[k] !== b[k]);
  const put = async (kind, dx, dz) => (await god('place', kind, '--in', ground, '--at', `${hx + dx},${hz + dz}`)).answer?.names?.['1'];
  const bench = await put('eden:bench', 0, 0), lamp = await put('eden:lamp_post', 8, 0);
  const f = join(work, 'f.json'); await god('export', f); const ns = JSON.parse(readFileSync(f, 'utf8')).nodes, plain = (n) => n.kind.split('@')[0], by = new Map(ns.map((n) => [n.id, n]));
  const whereOf = (n) => { let x = 0, z = 0; for (let k = n; k; k = by.get(k.parent)) if (k.pose?.at) { x += Number(k.pose.at[0]) / 1e6; z += Number(k.pose.at[2]) / 1e6; } return [x, z]; };
  const first = (kind) => ns.find((n) => plain(n) === kind); facts.kinds = [...new Set(ns.map(plain))];
  const ring = (r) => [[-r, -r], [r, -r], [r, r], [-r, r]], fresh = 'eden:cottage';
  const T = [[bench, 'eden:bench', [hx, hz], 3, { 1: 'x', 2: 'core-chair@1', 3: 'x', 5: 3, 6: true, 8: 3000, 9: 3000, 10: 500, 11: ring(2000), 12: [[0, 0, 900, 900, 0, 0, 900]], 13: [[1, 0, 900, 0, 0, 1]], 14: [[900, ring(900)]], 15: 'souls:water',
    16: [[0, 0], [5000, 0]], 17: 3000, 18: 1000, 19: '{"tint":"#ff0000"}', 20: 'area', 21: [], 22: [], 23: 2000000, 24: 64000, 25: [], 26: [], 27: 'eden:chair', 28: 1, 40: 5, 60: 5, 80: 1, 90: 1, 102: 'x', 103: 'x', 104: true, 105: true, 107: [], 110: 'x', 112: [], 114: [], 140: [], 142: [], 143: 'x', 146: 1, 147: 1, 148: 1, 152: [100, 100, 100], 200: 1, 9999: 1 }]];
  const of = (kind, r, tries) => { const n = first(kind); if (n) T.push([n.id, kind, whereOf(n), r, tries]); };
  T.push([lamp, 'eden:lamp_post', [hx + 8, hz], 3, { 23: 2000000, 19: '{"glow":"#ff0000"}' }]);
  of('eden:cottage', 8, { 5: 3, 12: [[0, 0, 4000, 3000, 0, 0, 6000, 1, 0]], 19: '{"floors":2}', 23: 1500000 }); of('eden:window', 9, { 8: 2500, 9: 2500, 10: 200 }); of('eden:door', 9, { 6: true, 8: 2000, 9: 3000 });
  of('eden:room', 9, { 9: 5000, 11: ring(4000) }); of('eden:floor', 9, { 5: 4, 14: [[100, ring(6000)]] }); of('eden:pond', 25, { 11: ring(9000), 18: 900 }); of('eden:footpath', 40, { 16: [[0, 0], [9000, 0]], 17: 6000 }); of('eden:tree', 4, { 23: 2000000 }); of('eden:flag', 4, { 23: 2000000 });
  for (const [id, kind, [x, z], r, tries] of T) {
    await fly(x, 1, z, Math.max(9, r * 1.6)); await sleep(3500);
    for (const [n, value] of Object.entries(tries)) {
      const was = await steady(x, z, r), g = await god('batch', JSON.stringify([{ op: 'set', node: id, field: Number(n), value }])), a = g.answer, row = { kind, n: Number(n), value: JSON.stringify(value).slice(0, 80), ok: a?.ok ?? null, code: a?.code, detail: a?.ok ? undefined : String(a?.detail ?? g.err).slice(0, 200) };
      if (a?.ok) { await sleep(3000); const now = await steady(x, z, r); row.near = Object.keys(was).length; row.drawnOtherwise = differs(was, now).filter((k) => was[k] && now[k]).length + Math.abs(Object.keys(was).length - Object.keys(now).length); const u = (await god('undo')).answer; row.undone = u?.ok ?? null; await sleep(2500); }
      F.push(row); save(); say('field', kind, n, JSON.stringify(row).slice(0, 300));
    }
  }
  // kept: each on a thing of its own, looked at in a page opened again and after a start of the world; the first is left as it was
  const kinds = ['eden:bench', 'eden:crate', 'eden:lamp_post', 'eden:tree', 'eden:notice_board'], K = facts.kept = [], spots = [];
  for (const [i, kind] of kinds.entries()) for (const [j, n] of [null, 23].entries()) { const at = [i * 6 - 12, 14 + j * 6], id = await put(kind, ...at); if (id && n) await god('set', id, String(n), '2000000'); if (id) spots.push({ kind, n, x: hx + at[0], z: hz + at[1] }); }
  const roofs = []; for (const [i, part] of [null, 'roof', 'level-0', 'wall'].entries()) { const at = [i * 14 - 20, 34], id = await put(fresh, ...at); if (id && part) await god('recolor', id, '#2040ff', '--part', part); if (id) roofs.push({ part, id }); }
  facts.roofs = roofs; const height = () => page.evaluate((spots) => { const L = window.__soulsEntity.layer, V = window.__soulsEntity.camera.position.constructor; return spots.map((s) => { let best = null, d0 = 1.5; for (const [, d] of L.drawn) { const q = d.obj?.position, k = q ? Math.hypot(q.x - s.x, q.z - s.z) : 9; if (k < d0) { d0 = k; best = d.obj; } } if (!best) return null; best.updateMatrixWorld(true); let lo = Infinity, hi = -Infinity; best.traverse((m) => { if (!m.isMesh) return; m.geometry.computeBoundingBox(); const b = m.geometry.boundingBox; for (const x of [b.min.x, b.max.x]) for (const y of [b.min.y, b.max.y]) for (const z of [b.min.z, b.max.z]) { const v = new V(x, y, z).applyMatrix4(m.matrixWorld); lo = Math.min(lo, v.y); hi = Math.max(hi, v.y); } }); return [+(hi - lo).toFixed(2), +best.scale.x.toFixed(2)]; }); }, spots);
  const lookAt = async (name) => { await fly(hx, 1, hz + 17, 20); await sleep(6000); K.push({ when: name, heights: (await height()).map((h, i) => ({ kind: spots[i].kind, set: spots[i].n, h })) }); await shot(page, join(out, `kept-${name}.png`)); await fly(hx, 2, hz + 34, 30); await sleep(3500); await shot(page, join(out, `roofs-${name}.png`)); save(); say('kept', name, JSON.stringify(K.at(-1).heights)); };
  await lookAt('now'); await page.reload(); await waitLive(page, 960); await sleep(6000); await lookAt('opened-again');
  const n0 = text().length; process.kill(world.world.pid, 'SIGUSR1');
  for (let k = 0; k < 400 && !text().slice(n0).split('stopped for a restart')[1]?.includes('listening'); k++) await sleep(150);
  await sleep(3000); await page.reload(); await waitLive(page, 960); await sleep(6000); await lookAt('after-a-start');
}

/** Six plain sentences about many things (`god help many`), each: asked, seen, undone in one step; then what is refused. */
async function sentences([hx, hz], ground) {
  const g = (dx, dz) => `${+(hx + dx).toFixed(2)},${+(hz + dz).toFixed(2)}`, yard = `${hx - 13},${hz - 13},${hx + 13},${hz + 13}`;
  const [x0, z0, x1, z1] = yard.split(',').map((v) => Number(v) * 1e6);
  // exactly as the world keeps them: places in µm, turns, fields (an export's nodes)
  const nodes = async () => { const f = join(work, 'now.json'), r = await god('export', f); if (r.code) throw new Error(`export: ${r.out.slice(-300)}`); return JSON.parse(readFileSync(f, 'utf8')).nodes; };
  const there = async () => (await nodes()).filter(({ parent, pose }) => parent === ground && pose?.at && pose.at[0] >= x0 && pose.at[0] <= x1 && pose.at[2] >= z0 && pose.at[2] <= z1)
    .map(({ id, kind, pose, fields }) => ({ id, kind: kind.split('@')[0], at: pose.at, turn: pose.orientation, fields })).sort((a, b) => a.id.localeCompare(b.id, 'en', { numeric: true }));
  // a stone bench two can sit on, as data: the library's wooden one with a shape of stone
  const rec = JSON.parse(readFileSync('content/kinds/seating/bench.json', 'utf8'));
  rec.kind = 'yard:stone_bench';
  rec.looks = { shape: { shapes: [
    { kind: 'box', at: [-560, 200, 0], size: [220, 400, 420], round: 10, tint: 'stone' }, { kind: 'box', at: [560, 200, 0], size: [220, 400, 420], round: 10, tint: 'stone' },
    { kind: 'box', at: [0, 430, 0], size: [1600, 70, 480], round: 15, tint: 'stone' }], palette: { stone: '#a9a69c' }, tags: ['seat', 'bench', 'stone'] } };
  rec.geometry = { bounds_mm: [1600, 470, 549] };
  rec.text.card = 'A stone bench with room for two to sit side by side.';
  writeFileSync(join(work, 'stone-bench.json'), JSON.stringify(rec));
  await edit('define stone bench', ['define', join(work, 'stone-bench.json')], null);
  const put = (kind, spots) => spots.map(([dx, dz, yaw = 0], i) => ({ op: 'place', name: ++named, kind, in: ground, at: [+(hx + dx).toFixed(2), 0, +(hz + dz).toFixed(2)], orientation: [Math.cos(yaw / 2), 0, Math.sin(yaw / 2), 0].map((v) => Math.round(v * 2 ** 30)) }));
  let named = 0;
  const things = [
    ...put('eden:bench', [[-9, -9, 0.4], [-6, -8.2, -0.3], [-3.2, -9.4, 0.9], [0.4, -8.6, 0], [3.8, -9.1, -0.8]]),
    ...put('eden:lamp_post', [[-10, -5.2], [-6, -4.4], [-1.5, -5.3], [3, -4.6], [8, -5]]),
    ...put('eden:stool', [[-9, -1], [-8, 0], [-6.9, -1.2], [-3, -0.4], [-2.2, -1.4], [1, -0.2]]),
    ...put('eden:chair', [[3.6, 2.6, 1], [6.8, -0.8, 2.4], [10, 1, -2], [10.2, 4.6, 0.3], [6.4, 6.4, -1]]),
    ...put('eden:crate', [[-8, 5], [-7, 6.4], [-5, 5.5], [-4.2, 7]]),
  ];
  const made = await edit('set the yard', ['batch', JSON.stringify(things)], { kind: 'added', n: things.length });
  if (!made.ok) throw new Error(`the yard: ${JSON.stringify(made).slice(0, 600)}`);
  const fire = (await edit('set the fire', ['place', 'eden:campfire', '--in', ground, '--at', g(6.8, 2.6)], { kind: 'added', n: 1 })).names?.['1'];
  if (!fire) throw new Error('no fire');
  await sleep(3000);
  const inYard = ['--area', yard];
  const six = [
    ['make every wooden bench a stone one', ['--kind', 'eden:bench', ...inYard, '--replace', 'yard:stone_bench'], { kind: 'added', n: 5 }],
    ['line up the lamps', ['--kind', 'eden:lamp_post', ...inYard, '--line-up'], 'eden:lamp_post'],
    ['spread the stools evenly from here to there', ['--kind', 'eden:stool', ...inYard, '--between', `${g(-9, -1)},${g(1, -1)}`], 'eden:stool'],
    ['turn all the chairs to the fire', ['--kind', 'eden:chair', ...inYard, '--face', fire], 'eden:chair'],
    ['paint the chairs brown', ['--kind', 'eden:chair', ...inYard, '--recolor', '#6b4226'], 'eden:chair'],
    ['take away the crates', ['--kind', 'eden:crate', ...inYard, '--remove'], 'gone'],
  ];
  facts.six = [];
  const spots = [[-2.5, -9], [-1, -5], [-4, -0.8], [7, 2.6], [7, 2.6], [-6, 6]];
  await shot(page, join(out, '0-before.png'));
  for (const [i, [said, words, spec]] of six.entries()) {
    const before = await there(), of = (k) => before.filter((t) => t.kind === k).map((t) => t.id);
    await fly(hx + spots[i][0], 0.5, hz + spots[i][1], 11);
    await sleep(3500);
    await shot(page, join(out, `${i + 1}-before.png`));
    const count = (await god('check', 'select', ...words)).answer;
    const look = spec === 'gone' ? { kind: 'gone', ids: of('eden:crate') } : typeof spec === 'string' ? { kind: i === 4 ? 'changed' : 'moved', id: of(spec)[1], drawn: true } : spec;
    const a = await edit(said, ['select', ...words], look);
    await sleep(2800);
    await shot(page, join(out, `${i + 1}-after.png`));
    const after = await there();
    const u = a.ok ? await edit(`undo: ${said}`, ['undo'], null) : { ok: null };
    await sleep(1500);
    const plain = (ts) => JSON.stringify(ts.map((t) => ({ ...t, fields: Object.fromEntries(Object.entries(t.fields ?? {}).filter(([, v]) => !(Array.isArray(v) && !v.length))) })));
    const back = plain(await there()) === plain(before); // a list emptied again is a list not there
    facts.six.push({ said, words: words.join(' '), check: count, answer: a, undone: u.ok, backAsBefore: back, before, after }); save();
    say(said, '|', a.did ?? JSON.stringify(a).slice(0, 300), '| undone', u.ok, 'as before', back);
  }
  await sleep(2500);
  await shot(page, join(out, '7-all-undone.png'));
  // refused whole, with the thing's name; and rows that pass through each other's places
  const all = await nodes(), house = all.filter((n) => /:(house|cottage|hall|building|cabin|home)/.test(n.kind) && n.parent === ground && n.pose?.at).map((n) => ({ id: n.id, kind: n.kind, at: n.pose.at.map((v) => v / 1e6) })).sort((a, b) => Math.hypot(a.at[0] - hx, a.at[2] - hz) - Math.hypot(b.at[0] - hx, b.at[2] - hz))[0];
  facts.house = house; facts.kinds = [...new Set(all.map((n) => n.kind.split('@')[0]))];
  const tries = [
    ['a row onto the fire', ['select', '--kind', 'eden:crate', ...inYard, '--between', `${g(6.8, 2.6)},${g(6.8, 10)}`]],
    ...(house ? [['a row through the house', ['select', '--kind', 'eden:stool', ...inYard, '--between', `${house.at[0] - 6},${house.at[2]},${house.at[0]},${house.at[2]}`]]] : []),
    ['nobody matches', ['select', '--kind', 'eden:anvil', ...inYard, '--remove']],
    ['each to the next one\'s place', ['select', '--kind', 'eden:stool', ...inYard, '--between', `${g(1, -1)},${g(-9, -1)}`]],
    ['stools in a row', ['place', 'eden:stool', '--in', ground, '--at', `${hx - 10},0,${hz + 9}`, '--grid', '15x2', '--gap', '0.6']],
    ['one place on', ['select', '--kind', 'eden:stool', '--area', `${hx - 12},${hz + 8},${hx + 25},${hz + 14}`, '--by', '0.6,0']],
    ['one place on, 30', ['select', '--kind', 'eden:stool', '--area', `${hx - 12},${hz + 8},${hx + 25},${hz + 14}`, '--by', '0.6,0', '--expect', '30']],
  ];
  facts.tries = [];
  for (const [said, words] of tries) {
    const before = JSON.stringify(await there()), r = await god(...words), after = JSON.stringify(await there());
    facts.tries.push({ said, words: words.join(' '), ms: r.end - r.start, changed: before !== after, answer: r.answer, out: r.answer ? undefined : r.out.slice(-600), err: r.err.slice(-300) }); save();
    say(said, '|', r.end - r.start, 'ms, changed', before !== after, '|', JSON.stringify(r.answer).slice(0, 700));
  }
}

try {
  mkdirSync(join(work, 'world'), { recursive: true });
  mkdirSync(home, { recursive: true });
  world = await startOldPage({ template: resolve(job.template), dir: join(work, 'world'), pkg: PKG, bin: process.env.V2_BIN, timeoutMs: 580_000, log: (l) => { if (/fail|error|refus/i.test(l)) say('world:', String(l).slice(0, 200)); } });
  facts.worldReadyS = Math.round((Date.now() - t0) / 1000);
  say('world stands');
  await pairHome();
  say('creator', JSON.stringify((await god('status')).answer).slice(0, 300));
  if (job.profile) { // its background process again, by hand, with Node's profiler
    const soul = readdirSync(join(home, 'souls'))[0], pre = join(work, 'prof.mjs'), args = ['--import', pre, join(SRC, 'daemon/daemon.mjs'), '--home', home, '--soul', soul, '--pkg', PKG];
    writeFileSync(pre, `import { Session } from 'node:inspector'; import { writeFileSync } from 'node:fs';
const s = new Session(); s.connect(); s.post('Profiler.enable'); s.post('Profiler.setSamplingInterval', { interval: 500 }); s.post('Profiler.start');
let over = false; const end = () => { if (over) return; over = true; s.post('Profiler.stop', (e, r) => writeFileSync(${JSON.stringify(join(out, 'daemon.cpuprofile'))}, e ? String(e) : JSON.stringify(r.profile))); };
process.on('exit', end); setTimeout(end, ${job.profileMs ?? 150_000}).unref();
`);
    await god('quit'); await sleep(2500);
    const p = spawn(process.execPath, args, { cwd: work, stdio: 'ignore', env: { PATH: process.env.PATH } });
    daemon = new Promise((ok) => p.on('close', ok));
    await sleep(4000);
    say('its daemon, profiled:', JSON.stringify((await god('status')).answer).slice(0, 200));
  }
  for (let k = 0; k < 5; k++) { const a = await god('help'), b = await god('status'); facts.floor.push({ helpMs: a.end - a.start, statusMs: b.end - b.start }); }
  say('floor', JSON.stringify(facts.floor));
  const map = (await god('map')).answer, D = (await god('describe')).answer, near = map?.arrives ?? [0, 0];
  const ground = D.nodes.find((n) => /:ground$/.test(n.kind.replace(/@.*/, '')))?.id;
  facts.nodes = D.nodes.length; facts.arrives = near;
  if (!ground) throw new Error('no ground');
  const free = async (size) => { const f = await god('free', size, '--near', near.join(',')), a = f.answer; say('free', size, f.end - f.start, 'ms'); (facts.free ??= {})[size] = f.end - f.start; if (!a?.at) throw new Error(`free ${size}: ${JSON.stringify(a).slice(0, 300)}`); return a.at; };
  const A = await free('10x12'), H = await free('30x30');
  const HILL = await free('44x44').catch(() => H);
  facts.spots = { A, H, HILL };
  say('spots', JSON.stringify(facts.spots), 'nodes', facts.nodes);

  turn = await take({ say });
  browser = await launch();
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1, locale: 'en-US' });
  page = await ctx.newPage(); page.setDefaultTimeout(240_000);
  // a tab in the background draws no pictures and says it is hidden: held so while __still is on (mode between)
  if (job.mode === 'between') await page.addInitScript(() => { const real = window.requestAnimationFrame.bind(window), held = []; let still = false; window.requestAnimationFrame = (f) => real((t) => { if (still) held.push(f); else f(t); });
    for (const [k, v] of [['visibilityState', () => (still ? 'hidden' : 'visible')], ['hidden', () => still]]) Object.defineProperty(document, k, { configurable: true, get: v });
    window.__hide = (on) => { still = on; document.dispatchEvent(new Event('visibilitychange')); if (!on) for (const f of held.splice(0)) window.requestAnimationFrame(f); }; });
  const con = watchConsole(page), tp = Date.now();
  await page.goto(world.page);
  facts.liveS = await waitLive(page, 960);
  await page.waitForFunction(() => window.__soulsEntity?.camera && window.__soulsEntity.layer?.model?.entities?.size, null, { timeout: 720000 });
  facts.renderer = await page.evaluate(() => { const gl = document.createElement('canvas').getContext('webgl2'), x = gl?.getExtension('WEBGL_debug_renderer_info'); return x ? gl.getParameter(x.UNMASKED_RENDERER_WEBGL) : null; });
  say(`page live after ${((Date.now() - tp) / 1000).toFixed(1)} s, ${facts.renderer}`);
  await sleep(6000);
  say('flight taken', await fly(A[0], 1, A[1], 16));
  await sleep(4000);
  await shot(page, join(out, 'start.png'));

  if (job.mode === 'why') await why(); else if (job.mode === 'between') await between(H, ground); else if (job.mode === 'many') await sentences(H, ground); else if (job.mode === 'wishes') await wishes(H, ground); else if (job.mode === 'second') await second(H, ground); else if (job.mode === 'sight') await sight(H, ground); else if (job.mode === 'fields') await fieldsTried(H, ground); else if (job.mode === 'views') await openings(ground, A); else if (job.mode === 'about') await that(ground, A); else if (job.mode === 'restart') await restarts(ground, A); else {
  const x = A[0], z = A[1] - 4, box = [x - 3, z - 1, x + 3, z + 8].join(',');
  for (let k = 1; k <= (job.rounds ?? 3); k++) {
    say('round', k);
    const still = async (f) => { if (k === 1) await shot(page, join(out, `${f}.png`)); };
    const id = (await edit('place', ['place', 'eden:bench', '--in', ground, '--at', `${x - 2},${z}`], { kind: 'added', n: 1 })).names?.['1'];
    if (!id) throw new Error('nothing placed');
    await edit('move', ['move', id, '--at', `${x},${z}`], { kind: 'moved', id });
    await edit('turn', ['move', id, '--by', '0,0', '--yaw', '1.2'], { kind: 'moved', id });
    await edit('recolour', ['recolor', id, '#c0392b'], { kind: 'changed', id, drawn: true });
    await edit('name', ['about', id, '--title', `Red bench ${k}`], { kind: 'changed', id, drawn: false }, { waitMs: 2500 });
    const c = await edit('copy 3', ['clone', id, '--count', '3', '--step', '0,2.2'], { kind: 'added', n: 3 });
    await still('copies');
    const one = c.copies?.[1];
    if (one) {
      await edit('take away', ['remove', one], { kind: 'gone', ids: [one] });
      await edit('undo', ['undo'], { kind: 'added', n: 1 });
    }
    await edit('swap 4', ['select', '--kind', 'eden:bench', '--area', box, '--replace', 'eden:chair'], { kind: 'added', n: 4 });
    await still('swapped');
    await edit('take 4', ['select', '--kind', 'eden:chair', '--area', box, '--remove'], null);
    await edit('rain', ['weather', '--kind', 'rain'], { kind: 'picture', ms: 9000 });
    await still('rain');
    await edit('clear', ['weather', '--kind', 'clear'], { kind: 'picture', ms: 9000 });
    await edit('evening', ['time', '19:30'], { kind: 'picture', ms: 7000 });
    await still('evening');
    await edit('live hour', ['time', 'live'], { kind: 'picture', ms: 7000 });
    await fly(H[0], 1, H[1], 34);
    await sleep(3000);
    const hill = await edit('hill', ['land', 'hill', '--at', HILL.join(','), '--height', '5', '--radius', '20'], { kind: 'ground', ground: HILL });
    await still('hill');
    if (hill.ok) await edit('undo hill', ['undo'], { kind: 'ground', ground: HILL });
    const s = await edit('camp fire', ['scene', 'place', 'camp-fire', '--at', H.join(',')], { kind: 'added', n: 3 });
    await still('camp');
    if (s.ok) await edit('undo camp', ['undo'], null);
    await fly(A[0], 1, A[1], 16);
    await sleep(2500);
  }
  if (job.fifty !== false) {
    // fifty close together, then things of the world itself, spread over all of it, with nothing standing on them
    await fly(H[0], 1, H[1], 34);
    await sleep(2500);
    const yard = [H[0] - 14, H[1] - 14, H[0] + 14, H[1] + 14].join(','), many = { waitMs: 15_000 }, wide = { waitMs: 25_000 };
    await edit('place 50', ['place', 'eden:stool', '--in', ground, '--at', `${H[0] - 9},0,${H[1] - 4}`, '--grid', '10x5', '--gap', '1.4'], { kind: 'added', n: 50 }, many);
    const got = (await god('select', '--kind', 'eden:stool', '--area', yard)).answer?.things?.map((t) => t.id) ?? [];
    if (got.length) {
      await edit('take 50', ['select', '--kind', 'eden:stool', '--area', yard, '--remove'], { kind: 'gone', ids: got }, many);
      await edit('undo 50', ['undo'], { kind: 'added', n: 50 }, many);
      await edit('take 50 again', ['select', '--kind', 'eden:stool', '--area', yard, '--remove'], null);
    }
    const kids = new Set(D.nodes.map((n) => n.parent));
    const loose = D.nodes.filter((n) => n.parent === ground && !kids.has(n.id) && Array.isArray(n.at) && /:(bench|lamp|stool|chair|barrel|crate|bollard|planter|sign|bin|tree|bush|pot|rock|boulder|street_lamp|lantern|table)/.test(n.kind))
      .sort((a, b) => a.at[0] - b.at[0] || a.at[2] - b.at[2]);
    facts.loose = loose.length;
    // a template's own things go by their `origin` (field 1) on the page
    const f = join(work, 'all.json'); await god('export', f);
    const words = (v) => (v?.hex ? Buffer.from(v.hex, 'hex').toString() : typeof v === 'string' ? v : null), origin = new Map(JSON.parse(readFileSync(f, 'utf8')).nodes.map((n) => [n.id, words(n.fields?.[1])]));
    for (const count of [10, 20, 50, 150]) {
      if (loose.length < count) { say('only', loose.length, 'loose things'); break; }
      const pick = Array.from({ length: count }, (_, i) => loose[Math.floor((i + 0.5) * loose.length / count)].id);
      const r = await edit(`spread ${count}`, ['batch', JSON.stringify(pick.map((id) => ({ op: 'remove', node: id })))], { kind: 'gone', ids: pick.map((id) => origin.get(id) ?? id) }, wide);
      if (r.ok) await edit(`undo spread ${count}`, ['undo'], { kind: 'added', n: count }, wide);
      const h = join(world.world.dir, 'world/health.json');
      if (existsSync(h)) copyFileSync(h, join(out, `health-spread-${count}.json`));
    }
  }
  }
  facts.errors.push(...con.errors.slice(0, 20));
  say('page errors', facts.errors.length);
} catch (e) {
  say('FAILED', String(e.stack ?? e).slice(0, 1500));
  facts.failed = String(e).slice(0, 500); code = 1;
  if (page) await shot(page, join(out, 'failed.png')).catch(() => {});
} finally {
  save();
  try { if (world) for (const [d, n] of [['world', 'health.json'], ['logs', 'worldd.log']]) { const f = join(world.world.dir, d, n); if (existsSync(f)) copyFileSync(f, join(out, n)); } } catch (e) { say('copy', String(e)); }
  await down(code ? 'failed' : 'done');
  say('all down');
}
if (!code && !facts.rows.length && !(facts.sight?.steps ?? []).some((s) => s.name.startsWith('look: ') && s.picture)) { say('FAILED', 'nothing was looked at'); code = 4; }
process.exit(code);
