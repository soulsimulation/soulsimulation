// A creator's usual edits by command and by hand, each timed: asked, answered, seen on an open page.
import { spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { startOldPage } from '../playtest/arena/new-engine/old-page.mjs';
import { resolvePlaywright } from '../playtest/lib/platform.mjs';
import { shot, waitLive, watchConsole } from '../first-day/page.mjs';

const { take } = await import(process.env.M1_LINE);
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

// ---- in the page: what is looked at each frame -------------------------------------------------------------------------
function watch(spec) {
  const w = window, L = () => w.__soulsEntity?.layer, M = () => L()?.model, now = () => performance.timeOrigin + performance.now();
  const before = new Set(M()?.entities?.keys?.() ?? []);
  const W = w.__table = { first: null, done: null, model: null, n: 0, frames: 0, worst: 0, from: now(), pressed: null, box: null, boxGone: null, note: null, noteWas: document.querySelector('[data-build-note]')?.textContent ?? '' };
  const press = () => { W.pressed = now(); };
  if (spec.press) window.addEventListener(spec.press, press, { capture: true, once: true });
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
    { const b = w.__soulsEntity.scene.getObjectByName('edit-preview'), asked = !!b && b.visible && b.userData.state === 'asked';
      if (asked && W.box === null && (!spec.press || W.pressed !== null)) W.box = now();
      if (W.box !== null && W.boxGone === null && !(b && b.visible && b.userData.state !== 'aim')) W.boxGone = now(); 
      const n = document.querySelector('[data-build-note]')?.textContent ?? ''; if (W.note === null && n && n !== W.noteWas) { W.note = now(); W.noteSays = n.slice(0, 200); } }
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
setTimeout(async () => { say('its time is over: ended'); facts.failed = 'time'; save(); await down('time'); process.exit(3); }, 19 * 60_000).unref();

/** One edit: watched on the page, asked, answered, seen. `spec` as `watch` reads it, null when nothing is looked at. */
async function edit(name, words, spec, { waitMs = 9000 } = {}) {
  const had = spec ? await page.evaluate(watch, spec) : null;
  await sleep(spec?.kind === 'picture' ? 600 : 60);
  const r = await god(...words), a = r.answer ?? {}, ok = r.code === 0 && a.ok !== false;
  if (spec) {
    const until = r.end + (!ok ? 300 : spec.kind === 'picture' ? spec.ms : waitMs);
    while (Date.now() < until && (spec.kind === 'picture' || !(await page.evaluate(() => window.__table.done)))) await sleep(50);
    await page.evaluate(() => { window.__table.stop = true; });
    await page.waitForFunction(() => window.__table.over, null, { timeout: 5000 }).catch(() => {});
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
  const row = { name, start: r.start, words: words.join(' ').slice(0, 300), ok, answeredMs: r.end - r.start, worldMs: tr?.ms ?? null, modelMs: d(W.model), firstMs: d(W.first), doneMs: d(W.done),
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
  const paired = await node([join(SRC, 'pair/pair.mjs'), '--directory', world.world.directory, '--world', world.slug, '--gateway', world.world.gateway, '--device', 'table', '--label', 'table', '--creator', grant], { onText: async (o) => {
    const asked = o.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.step === 'approve');
    if (!asked || approved) return;
    approved = true;
    const r = await fetch(new URL('/v1/pair/approve', world.world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'Ada' }) });
    if (r.status !== 200) say('approval', r.status, (await r.text()).slice(0, 200));
  } });
  if (paired.code !== 0) throw new Error(`pairing: ${paired.out.slice(-400)} ${paired.err.slice(-300)}`);
}

const launch = () => resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
/** What a page asks the stream for: every answer to a path under /views/, whole, with when it came. The worker's requests are the context's. */

// ---- by hand, in Build ----------------------------------------------------------------------------------------------
const openGod = async () => { if (!await page.locator('dialog[data-god-modal][open]').first().isVisible().catch(() => false)) await page.locator('[data-god-open], [aria-label^="God mode"]').first().click({ timeout: 8000 }); await page.locator('[data-build-open]').first().waitFor({ timeout: 30_000 }); };
const build = async (mode) => {
  if (!await page.locator('[data-build-bar]').isVisible().catch(() => false)) { await openGod(); await page.locator(`[data-build-open="${mode}"]`).click({ timeout: 8000 }); await page.locator('[data-build-bar]').waitFor({ timeout: 10_000 }); }
  await page.locator(`[data-build-mode="${mode}"]`).click(); await sleep(250);
};
const pickKind = async (kind) => {
  await page.locator('[data-build-search]').fill(kind.split(':').pop().replace(/_/g, ' '));
  await page.waitForFunction((k) => [...document.querySelectorAll('[data-build-pick]')].some((b) => b.dataset.buildPick.split('@')[0] === k), kind, { timeout: 30_000 });
  await page.evaluate((k) => { [...document.querySelectorAll('[data-build-pick]')].find((b) => b.dataset.buildPick.split('@')[0] === k).click(); }, kind);
  await sleep(200);
};
/** Where a point of the world is on the screen. */
const onScreen = (x, y, z) => page.evaluate(([a, b, c]) => { const e = window.__soulsEntity, V = e.camera.position.constructor, p = new V(a, b ?? (e.layer.groundAt(a, c) ?? 0), c).project(e.camera), q = e.renderer.domElement.getBoundingClientRect(); return [q.left + (p.x + 1) / 2 * q.width, q.top + (1 - p.y) / 2 * q.height]; }, [x, y ?? null, z]);
/** One edit by hand: `act` presses; timed from the press itself. */
async function hand(name, spec, act, { waitMs = 9000 } = {}) {
  const had = await page.evaluate(watch, spec);
  await sleep(120);
  await act();
  const until = Date.now() + waitMs;
  while (Date.now() < until && !(await page.evaluate(() => window.__table.done && (window.__table.note || window.__table.quiet)))) await sleep(50);
  await sleep(700);
  await page.evaluate(() => { window.__table.stop = true; });
  await page.waitForFunction(() => window.__table.over, null, { timeout: 5000 }).catch(() => {});
  const W = await page.evaluate(() => ({ ...window.__table })), d = (t) => (t && W.pressed ? Math.round(t - W.pressed) : null);
  const row = { by: 'hand', name, start: Math.round(W.pressed ?? 0), ok: !!W.done, answeredMs: d(W.note), boxMs: d(W.box), firstMs: d(W.first), doneMs: d(W.done), boxGoneMs: d(W.boxGone), n: W.n, frames: W.frames, worstFrameMs: Math.round(W.worst), says: W.noteSays, sample: W.sample, error: W.error, entities: had };
  facts.rows.push(row); save(); say('hand ', name.padEnd(14), row.ok ? 'ok' : 'NO', `answered ${row.answeredMs} box ${row.boxMs} first ${row.firstMs} done ${row.doneMs} box gone ${row.boxGoneMs}`, row.says ?? '');
  return row;
}

// ---- a film: every picture the browser shows, with its time -----------------------------------------------------------
let film = null;
async function roll(name) {
  const cdp = await page.context().newCDPSession(page), dir = join(out, name); mkdirSync(dir, { recursive: true });
  film = { cdp, dir, n: 0, at: [] };
  cdp.on('Page.screencastFrame', (f) => { void cdp.send('Page.screencastFrameAck', { sessionId: f.sessionId }).catch(() => {}); if (!film) return; const file = `${String(film.n++).padStart(5, '0')}.jpg`; film.at.push([f.metadata.timestamp, file]); writeFileSync(join(dir, file), Buffer.from(f.data, 'base64')); });
  await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 84, everyNthFrame: 1 });
}
async function cut() { const f = film; film = null; await f.cdp.send('Page.stopScreencast').catch(() => {}); writeFileSync(join(f.dir, 'times.json'), JSON.stringify(f.at)); say('film', f.dir.split('/').pop(), f.n, 'pictures in', (f.at.at(-1)[0] - f.at[0][0]).toFixed(1), 's'); }
/** The mouse, seen: a headless browser draws none. */
const pointer = () => page.evaluate(() => { if (document.getElementById('trial-mouse')) return; const m = document.createElement('div'); m.id = 'trial-mouse'; m.style.cssText = 'position:fixed;z-index:99999;pointer-events:none;left:0;top:0;width:22px;height:22px'; m.innerHTML = '<svg width="22" height="22" viewBox="0 0 22 22"><path d="M3 2l14 8-6 1.4L8 18z" fill="#fff" stroke="#111" stroke-width="1.4"/></svg>'; document.body.append(m); addEventListener('pointermove', (e) => { m.style.transform = `translate(${e.clientX - 3}px,${e.clientY - 2}px)`; }, true); });
let mouse = [640, 300];
const glide = async (to, ms = 900) => { const from = mouse, n = Math.max(2, Math.round(ms / 16)), t = Date.now(); for (let i = 1; i <= n; i++) { const k = i / n, s = k * k * (3 - 2 * k); await page.mouse.move(from[0] + (to[0] - from[0]) * s, from[1] + (to[1] - from[1]) * s); const left = t + ms * k - Date.now(); if (left > 1) await sleep(left); } mouse = to; };


// ---- the twelve edits by command (the same words, order and waits) and the ones by hand, page signed in or not, boxes on or off
const ready = async () => { await waitLive(page, 120); await page.waitForFunction(() => window.__soulsEntity?.camera && window.__soulsEntity.layer?.model?.entities?.size, null, { timeout: 90_000 }); };
const url = (q) => world.page + (q ? `${world.page.includes('?') ? '&' : '?'}${q}` : '');
async function open(q) { const tp = Date.now(); await page.goto(url(q)); await ready(); say(`page ${q || 'plain'} live after ${((Date.now() - tp) / 1000).toFixed(1)} s`); }
async function signIn() {
  if (await page.locator('[data-god-open], [aria-label^="God mode"]').first().isVisible().catch(() => false)) return;
  page.once('dialog', (d) => d.accept('Ada').catch(() => {}));
  await page.locator('button.account-sign-in').first().click({ timeout: 8000 });
  await page.waitForSelector('[data-god-open], [aria-label^="God mode"]', { timeout: 30_000 });
  await ready(); say('signed in as the creator');
}
const mark = (way) => { for (const r of facts.rows) r.way ??= way; save(); };
const { idle } = await import(process.env.M1_LINE);

async function twelve(way, rounds, { A, H, HILL, ground }) {
  const x = A[0], z = A[1] - 4, box = [x - 3, z - 1, x + 3, z + 8].join(',');
  await fly(A[0], 1, A[1], 16); await sleep(4000);
  for (let k = 1; k <= rounds; k++) {
    say(way, 'round', k, 'idle', (await idle(1500)).toFixed(2));
    const still = async (f) => { if (k === 1) await shot(page, join(out, `${way}-${f}.png`)); };
    const id = (await edit('place', ['place', 'eden:bench', '--in', ground, '--at', `${x - 2},${z}`], { kind: 'added', n: 1 })).names?.['1'];
    if (!id) throw new Error('nothing placed');
    await edit('move', ['move', id, '--at', `${x},${z}`], { kind: 'moved', id });
    await edit('turn', ['move', id, '--by', '0,0', '--yaw', '1.2'], { kind: 'moved', id });
    await edit('recolour', ['recolor', id, '#c0392b'], { kind: 'changed', id, drawn: true });
    await edit('name', ['about', id, '--title', `Red bench ${k}`], { kind: 'changed', id, drawn: false }, { waitMs: 2500 });
    const c = await edit('copy 3', ['clone', id, '--count', '3', '--step', '0,2.2'], { kind: 'added', n: 3 });
    await still('copies');
    const one = c.copies?.[1];
    if (one) { await edit('take away', ['remove', one], { kind: 'gone', ids: [one] }); await edit('undo', ['undo'], { kind: 'added', n: 1 }); }
    await edit('swap 4', ['select', '--kind', 'eden:bench', '--area', box, '--replace', 'eden:chair'], { kind: 'added', n: 4 });
    await still('swapped');
    await edit('take 4', ['select', '--kind', 'eden:chair', '--area', box, '--remove'], null);
    await edit('rain', ['weather', '--kind', 'rain'], { kind: 'picture', ms: 9000 });
    await edit('clear', ['weather', '--kind', 'clear'], { kind: 'picture', ms: 9000 });
    if (k === 1) { await edit('evening', ['time', '19:30'], { kind: 'picture', ms: 7000 }); await edit('live hour', ['time', 'live'], { kind: 'picture', ms: 7000 }); }
    await fly(H[0], 1, H[1], 34); await sleep(3000);
    const hill = await edit('hill', ['land', 'hill', '--at', HILL.join(','), '--height', '5', '--radius', '20'], { kind: 'ground', ground: HILL });
    await still('hill');
    if (hill.ok) await edit('undo hill', ['undo'], { kind: 'ground', ground: HILL });
    const s = await edit('camp fire', ['scene', 'place', 'camp-fire', '--at', H.join(',')], { kind: 'added', n: 3 });
    await still('camp');
    if (s.ok) await edit('undo camp', ['undo'], null);
    await fly(A[0], 1, A[1], 16); await sleep(2500);
  }
  mark(way);
}
async function byHand(way, rounds, { A }) {
  const [x, z] = A;
  for (let k = 1; k <= rounds; k++) {
    say(way, 'round', k, 'idle', (await idle(1500)).toFixed(2));
    await god('select', '--kind', 'eden:bench', '--area', [x - 7, z - 7, x + 7, z + 7].join(','), '--remove'); await sleep(1500);
    await fly(x, 1, z, 16); await sleep(k === 1 ? 4000 : 2000);
    await build('place'); await pickKind('eden:bench');
    const p = await onScreen(x - 2, null, z); await page.mouse.move(p[0] - 30, p[1] - 10); await page.mouse.move(p[0], p[1]); await sleep(150);
    const placed = await hand('place', { kind: 'added', n: 1, press: 'pointerup' }, () => page.mouse.click(p[0], p[1]));
    if (k === 1) await shot(page, join(out, `${way}-placed.png`));
    const at = async () => page.evaluate((id) => { const q = window.__soulsEntity.layer.drawn.get(id)?.obj.position; return q ? [q.x, q.y, q.z] : null; }, placed.sample);
    await build('select');
    const b = await at(); if (!b) throw new Error('the bench is not drawn');
    const s = await onScreen(b[0], b[1] + 0.35, b[2]), to = await onScreen(b[0] + 3, null, b[2] + 1);
    await page.mouse.click(s[0], s[1]); await sleep(400);
    if (!await page.locator('[data-build-selected]').isVisible().catch(() => false)) say('NOT selected');
    await page.mouse.move(s[0], s[1]); await page.mouse.down(); for (let i = 1; i <= 12; i++) { await page.mouse.move(s[0] + (to[0] - s[0]) * i / 12, s[1] + (to[1] - s[1]) * i / 12); await sleep(16); }
    if (k === 1) await shot(page, join(out, `${way}-drag.png`));
    await hand('drag', { kind: 'moved', id: placed.sample, press: 'pointerup' }, () => page.mouse.up()); await sleep(400);
    await hand('turn', { kind: 'moved', id: placed.sample, press: 'keydown' }, () => page.keyboard.press(']')); await sleep(400);
    await hand('remove', { kind: 'gone', ids: [placed.sample], press: 'keydown' }, () => page.keyboard.press('Delete'));
    await openGod(); await sleep(300);
    await hand('undo', { kind: 'added', n: 1, press: 'pointerup' }, () => page.locator('[data-undo]').first().click(), { waitMs: 4000 });
    await page.keyboard.press('Escape'); await sleep(500);
  }
  mark(way);
}

try {
  mkdirSync(join(work, 'world'), { recursive: true }); mkdirSync(home, { recursive: true });
  world = await startOldPage({ template: resolve(job.template), dir: join(work, 'world'), pkg: PKG, bin: process.env.V2_BIN, timeoutMs: 580_000, log: (l) => { if (/fail|error|refus/i.test(l)) say('world:', String(l).slice(0, 200)); } });
  say('world stands'); await pairHome();
  for (let k = 0; k < 5; k++) { const a = await god('help'), b = await god('status'); facts.floor.push({ helpMs: a.end - a.start, statusMs: b.end - b.start }); }
  say('floor', JSON.stringify(facts.floor));
  const map = (await god('map')).answer, D = (await god('describe')).answer, near = map?.arrives ?? [0, 0];
  const ground = D.nodes.find((n) => /:ground$/.test(n.kind.replace(/@.*/, '')))?.id; if (!ground) throw new Error('no ground');
  facts.nodes = D.nodes.length;
  const free = async (size) => { const f = await god('free', size, '--near', near.join(',')), a = f.answer; say('free', size, f.end - f.start, 'ms'); (facts.free ??= {})[size] = f.end - f.start; if (!a?.at) throw new Error(`free ${size}: ${JSON.stringify(a).slice(0, 300)}`); return a.at; };
  const A = await free('14x14'), H = await free('30x30'), HILL = await free('44x44').catch(() => H), S = { A, H, HILL, ground };
  facts.spots = S; say('nodes', facts.nodes, 'spots', JSON.stringify(S)); save();
  turn = await take({ say }); browser = await launch();
  const size = job.size ?? [1280, 800], ctx = await browser.newContext({ viewport: { width: size[0], height: size[1] }, deviceScaleFactor: 1, locale: 'en-US' });
  page = await ctx.newPage(); const con = watchConsole(page);
  // what the page was told and what it read, with when: each edit's row then carries its own
  const net = []; ctx.on('response', (r) => { const p = new URL(r.url()).pathname; if (/\/views\//.test(p)) net.push([Date.now(), r.status(), p.split('/').slice(-3).join('/').slice(-46)]); });
  page.on('websocket', (ws) => ws.on('framereceived', (f) => { const t = String(f.payload); if (t.includes('"edited"')) net.push([Date.now(), 0, t.slice(0, 60)]); }));
  facts.netOf = net;
  for (const [i, w] of job.ways.entries()) { // { way, does: 'twelve'|'hand', as: 'visitor'|'creator', query, rounds }
    try {
    if (!i || w.query !== job.ways[i - 1].query) await open(w.query);
    if (w.as === 'creator') await signIn();
    await sleep(6000);
    if (w.does === 'twelve') await twelve(w.way, w.rounds, S); else await byHand(w.way, w.rounds, S);
    } catch (e) { code = 1; (facts.broke ??= []).push([w.way, String(e.stack ?? e).slice(0, 600)]); say('BROKE', w.way, String(e.stack ?? e).slice(0, 600)); mark(w.way); await shot(page, join(out, `${w.way}-broke.png`)).catch(() => {}); await page.keyboard.press('Escape').catch(() => {}); }
  }
  facts.errors.push(...con.errors.slice(0, 20)); say('page errors', facts.errors.length, JSON.stringify(facts.errors.slice(0, 3)).slice(0, 500));
} catch (e) {
  say('FAILED', String(e.stack ?? e).slice(0, 1500)); facts.failed = String(e).slice(0, 500); code = 1;
  if (page) await shot(page, join(out, 'failed.png')).catch(() => {});
} finally { save(); await down(code ? 'failed' : 'done'); say('all down'); }
process.exit(code);
