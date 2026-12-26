#!/usr/bin/env node
// Trial, never merged: the basic Bombay Beach, looked at and lived in, on a machine with a graphics card. A local throwaway
// world of the made facts (.local/bb1/make.mjs), its world program under a 2 GB limit as a hosted one is, scripted Souls,
// no thinking. The page loads the replica of the client its world pins.
//   node .local/bb1/check.mjs pictures   how long it takes to open, and pictures: above, camp, highway, town, beach, day and night, a phone
//   node .local/bb1/check.mjs stay       eight Souls join at once and live there, two of them drive to the town and back; memory for 30 minutes, then a restart while everybody goes on
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { appendFileSync, chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const part = process.argv[2], N = Number(process.env.BB1_SOULS ?? 8), STAY = Number(process.env.BB1_MINUTES ?? 30), T0 = Date.now(), MADE = resolve(process.env.BB1_MADE ?? '.local/bb1-out');
const out = resolve(process.env.LOOKS_OUT ?? '.local/bb1-look'), scratch = mkdtempSync(join(process.env.TMPDIR ?? tmpdir(), 'bb1-')); mkdirSync(out, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)), say = (...a) => console.log(((Date.now() - T0) / 1000).toFixed(1).padStart(7), ...a), plain = (s) => String(s).replace(/https?:\/\/[^/\s]+/g, '').slice(0, 300);
const read = (f) => { try { return readFileSync(f, 'utf8'); } catch { return ''; } };
const facts = { part, souls: N, minutes: STAY, steps: [], opens: [], pages: [], pictures: [], memory: {} }, save = () => writeFileSync(join(out, 'figures.json'), JSON.stringify(facts, null, 1));
const step = (name, ok, more = {}) => { facts.steps.push({ at: +((Date.now() - T0) / 1000).toFixed(1), name, ok, ...more }); say(ok ? 'ok   ' : 'FAULT', name, JSON.stringify(more).slice(0, 700)); save(); };

const MINE = `bb1own-${process.pid}`; // this run's own world only: another run's beside it is neither measured nor stopped
const LIMIT = Number(process.env.BB1_LIMIT_GB ?? 2);
// the world program under the limit its unit has; everything else as it is
const real = resolve(process.env.V2_BIN), bin = join(scratch, 'bin'); mkdirSync(bin);
for (const f of readdirSync(real)) if (f !== 'worldd') try { execFileSync('ln', ['-s', join(real, f), join(bin, f)]); } catch { /* there */ }
writeFileSync(join(bin, 'worldd'), `#!/bin/bash\nexport MALLOC_ARENA_MAX=2\nexec systemd-run --user --scope --quiet --collect --unit="${MINE}-$(date +%s%N)" -p MemoryMax=${LIMIT}G -p MemorySwapMax=0 "${join(real, 'worldd')}" "$@"\n`); chmodSync(join(bin, 'worldd'), 0o755);
process.env.V2_BIN = bin;

const { startOldPage } = await import('../../tools/playtest/arena/new-engine/old-page.mjs');
const { pairSeat } = await import('../../tools/playtest/arena/new-engine/seat.mjs');
const { browsersPath, resolvePlaywright } = await import('../../tools/playtest/lib/platform.mjs');
const { take } = process.env.LOOKS_ROOT ? await import(process.env.LOOKS_ROOT + '/bin/line.mjs') : { take: async () => ({ card: 0, release() {} }) };
let world = null, browser = null, turn = null, going = true, sampler = null; const seats = {};

// ------------------------------------------------------------ the world program's memory, five times a second
const under = () => { const all = new Map(); for (const d of readdirSync('/proc')) if (/^\d+$/.test(d)) { const s = read(`/proc/${d}/stat`), k = s.lastIndexOf(') '); if (k > 0) all.set(+d, [s.slice(s.indexOf('(') + 1, k), +s.slice(k + 2).split(' ')[1]]); }
  const mine = (d) => { for (let n = d, i = 0; i < 14 && all.has(n); i++) { if (n === world?.world?.pid) return true; n = all.get(n)[1]; } return false; }; return [...all].filter(([d]) => mine(d)).map(([d, [n]]) => [d, n]); };
let wpid = null, group = null, stage = 'starts'; const mb = (n) => Math.round(n / 1048576);
function memory() {
  // before run.sh is ready its pid is not known here: the one worldd whose group carries this run's name
  if (!wpid || !existsSync(`/proc/${wpid}`)) { wpid = null; for (const d of readdirSync('/proc')) if (/^\d+$/.test(d) && read(`/proc/${d}/comm`).trim() === 'worldd') { const g = read(`/proc/${d}/cgroup`).trim().split('::')[1] ?? ''; if (g.includes(`/${MINE}-`) && read(`/proc/${d}/cmdline`).includes('serve')) { wpid = +d; group = g; } } if (!wpid) return; }
  const G = `/sys/fs/cgroup${group}`, now = Number(read(`${G}/memory.current`)), stat = read(`${G}/memory.stat`), anon = Number(/^anon (\d+)/m.exec(stat)?.[1] ?? 0); if (!now) return;
  const m = facts.memory[stage] ??= { most: 0, anonMost: 0, last: 0, anonLast: 0, n: 0 }; m.n++; m.last = mb(now); m.anonLast = mb(anon); m.most = Math.max(m.most, mb(now)); m.anonMost = Math.max(m.anonMost, mb(anon));
  m.kills = Number(/^oom_kill (\d+)/m.exec(read(`${G}/memory.events`))?.[1] ?? 0); m.limit = mb(Number(read(`${G}/memory.max`)) || 0);
  if (m.n % 25 === 1) appendFileSync(join(out, 'memory.tsv'), `${((Date.now() - T0) / 1000).toFixed(0)}\t${stage}\t${mb(now)}\t${mb(anon)}\n`);
}
const now = (name) => { stage = name; say('--', name, JSON.stringify(Object.fromEntries(Object.entries(facts.memory).map(([k, v]) => [k, `${v.most}/${v.anonMost}`])))); save(); };

// ------------------------------------------------------------ a browser place, a page
const shut = async () => { await browser?.close().catch(() => {}); browser = null; try { await turn?.release?.(); } catch { /* gone */ } turn = null; };
async function place(most = 460, timed = false) {
  await shut(); turn = await take({ who: 'BB1', run: process.env.LOOKS_RUN, say, alone: timed }); process.env.LOOKS_CARD = String(turn.card); browsersPath();
  browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', env: { ...process.env }, args: ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', '--use-gl=angle', '--use-angle=gl-egl', '--enable-precise-memory-info', ...(timed ? ['--disable-frame-rate-limit', '--disable-gpu-vsync'] : [])] });
  const mine = turn, late = setTimeout(() => { if (turn === mine) { say('TIME IS UP in this browser place'); facts.timeUp = true; save(); void shut(); } }, most * 1000); late.unref();
}
const PHONE = { viewport: { width: 390, height: 844 }, deviceScaleFactor: 3, isMobile: true, hasTouch: true, locale: 'en-US', userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1' };
const misses = new Map(), missed = () => { const a = [...misses.values()], n = (f) => a.filter(f).length; return { addresses: a.length, ofTheStream: n((m) => m.stream), carryTheState: n((m) => m.state), servedLater: n((m) => m.later), neither: [...misses].filter(([, m]) => !(m.stream && m.state)).slice(0, 5).map(([u]) => plain(u)) }; };
async function page(tag, ask, ctx = { viewport: { width: 1600, height: 900 }, deviceScaleFactor: 1, locale: 'en-US' }) {
  const c = await browser.newContext(ctx); if (part === 'lamps') await c.addInitScript({ path: process.env.LOOKS_ROOT + '/bin/inpage.js' }); const p = await c.newPage(), r = { tag, ask, errors: [], bad: [] };
  p.on('console', (m) => { if (m.type() === 'error') r.errors.push(plain(m.text())); }); p.on('pageerror', (e) => r.errors.push(`pageerror: ${plain(e.stack ?? e)}`)); p.on('response', (q) => { const u = q.url(), gone = misses.get(u); if (gone && q.ok()) gone.later = true; if (q.status() === 404) { const m = misses.get(u) ?? { n: 0, state: true, later: false, stream: /\/views\/.*\/\d+$/.test(u) }; m.n++; m.state &&= !!q.headers()['x-souls-pointer']; misses.set(u, m); } if (q.status() >= 400) r.bad.push(`${q.status()} ${plain(q.url())}`); });
  const t = Date.now(); await p.goto(`${world.page}?weather=clear&${ask}`, { waitUntil: 'commit' });
  r.cardGoneMs = await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 90_000, polling: 50 }).then(() => Date.now() - t, () => null);
  r.liveMs = await p.waitForFunction(() => /^Live/.test(document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? '') && !!window.__soulsEntity?.camera, null, { timeout: 90_000, polling: 50 }).then(() => Date.now() - t, () => null);
  r.stream = await p.evaluate(() => String(window.__soulsV2?.error ?? '') || null).catch(() => null);
  const s = await settle(p, 60_000, 4000, t); r.wholeMs = s.wholeMs; r.stood = s.stood; r.drawn = s.drawn; r.tris = s.tris; r.calls = s.calls;
  facts.opens.push(r); step(`${tag} opens`, r.liveMs !== null && !r.stream, { cardGoneMs: r.cardGoneMs, liveMs: r.liveMs, wholeMs: r.wholeMs, drawn: r.drawn, tris: r.tris, stream: r.stream });
  return { p, r, async shot(n) { const f = `${tag}-${n}.png`; await p.screenshot({ path: join(out, f), timeout: 25_000 }).then(() => facts.pictures.push(f), (e) => say('no picture', f, plain(e))); return f; },
    async end() { r.page = await weight(p).catch(() => null); r.errors = [...new Set(r.errors)].slice(0, 10); r.bad = [...new Set(r.bad)].slice(0, 10); say('PAGE', tag, JSON.stringify({ page: r.page, errors: r.errors, bad: r.bad }).slice(0, 1500)); save(); await c.close().catch(() => {}); } };
}
const info = (p) => p.evaluate(() => { const s = window.__soulsEntity, r = s?.renderer?.info; return { calls: r?.render.calls, tris: r?.render.triangles, geometries: r?.memory.geometries, textures: r?.memory.textures, drawn: s?.layer?.drawn?.size }; });
/** The page's memory: its own heap, and what its browser processes hold (each shared page counted once). */
async function weight(p) { const heap = await p.evaluate(() => Math.round((performance.memory?.usedJSHeapSize ?? 0) / 1048576)); let pss = 0, big = 0, n = 0; const up = new Map(), marked = (d) => { for (let i = 0; i < 12 && d > 1; i++) { if (read(`/proc/${d}/environ`).includes(scratchMark) && /chrom|headless/i.test(read(`/proc/${d}/comm`))) return true; d = up.get(d) ?? 0; } return false; };
  for (const d of readdirSync('/proc')) if (/^\d+$/.test(d)) { const q = read(`/proc/${d}/stat`), k = q.lastIndexOf(') '); if (k > 0) up.set(+d, +q.slice(k + 2).split(' ')[1]); }
  for (const d of up.keys()) if (/chrom|headless/i.test(read(`/proc/${d}/comm`)) && marked(d)) { const k = Number(/^Pss:\s+(\d+)/m.exec(read(`/proc/${d}/smaps_rollup`))?.[1] ?? 0) / 1024; pss += k; n += k > 0; big = Math.max(big, k); } return { heapMB: heap, browserMB: Math.round(pss), largestProcessMB: Math.round(big), processes: n, ...(await info(p)) }; }
const scratchMark = `BB1_MARK=${scratch}`; process.env.BB1_MARK = scratch;
async function settle(p, ms, still = 3000, from = Date.now()) { const t = Date.now(); let was = '', since = t, i = {}; while (Date.now() - t < ms) { i = await info(p).catch(() => ({})); const n = `${i.drawn} ${i.geometries} ${i.textures}`; if (n !== was) { was = n; since = Date.now(); } if (Date.now() - since > still && i.geometries) break; await sleep(120); } return { wholeMs: since - from, stood: Date.now() - since > still, ...i }; }
const free = async (p) => { const b = p.locator('button.camera-main'); if (await p.locator('.viewer-camera-chip').getAttribute('data-camera').catch(() => '') === 'broadcast') await b.click({ timeout: 5000 }).catch(() => {}); await sleep(200); };
const go = (p, eye, at, far = 0) => p.evaluate(([eye, at, far]) => { const s = window.__soulsEntity, c = s.camera; if (far) { s.controls.maxDistance = 9000; c.far = far; c.near = 1; c.updateProjectionMatrix(); } s.controls.target.set(...at); c.position.set(...eye); c.lookAt(...at); c.updateMatrixWorld(); s.controls.update?.(); }, [eye, at, far]);

// ------------------------------------------------------------ the world and its Souls
async function start() {
  const dir = MADE; sampler = setInterval(() => { try { memory(); } catch { /* between two programs */ } }, 200); const t = Date.now();
  world = await startOldPage({ template: 'worlds/templates/mars-bombay-beach.json', facts: resolve(dir, 'facts.json'), dir: join(scratch, 'w'), pkg: process.env.V2_REPLICA_PKG, bin, timeoutMs: 580_000, log: (l) => say('world:', plain(l).slice(0, 160)) });
  facts.worldReadyS = Math.round((Date.now() - t) / 1000); await sleep(500); step('the world runs under its limit', facts.memory.starts?.limit === LIMIT * 1024, { readyS: facts.worldReadyS, memory: facts.memory.starts });
}
const NAMES = ['Ada', 'Bo', 'Cy', 'Dee', 'Eli', 'Fay', 'Gus', 'Hal', 'Ivo', 'Jo'].slice(0, N), did = (a) => (a?.ok === true ? 'ok' : `${a?.code ?? a?.reason ?? a?.phase ?? 'no'}: ${String(a?.detail ?? a?.message ?? a?.say ?? a?.raw ?? '').slice(0, 180)}`);
async function soul(label) { const s = seats[label] = await pairSeat({ world: world.world, dir: join(scratch, 's'), pkg: process.env.V2_REPLICA_PKG, label: label.toLowerCase(), name: label }); const j = await s.join(); s.body = j.body; if (!j.body) throw new Error(`${label} is not in the world: ${plain(JSON.stringify(j))}`); return label; }
const tally = {};
async function act(who, ...w) { const t = Date.now(), a = await seats[who].cli(...w).catch((e) => ({ ok: false, message: String(e) })); appendFileSync(join(out, 'commands.jsonl'), JSON.stringify([+((t - T0) / 1000).toFixed(1), Date.now() - t, who, w.join(' '), did(a)]) + '\n'); const k = `${w.slice(0, w[0] === 'act' ? 2 : 1).join(' ')}: ${a?.ok === true ? 'ok' : a?.code ?? a?.reason ?? a?.phase ?? 'other'}`; tally[k] = (tally[k] ?? 0) + 1; return a; }
/** One who lives there: walks about where they are, sits, waves, speaks. */
async function lives(who, spots) { const pick = (a) => a[Math.floor(Math.random() * a.length)]; while (going) { const near = pick(spots).map((x) => (x + Math.random() * 6 - 3).toFixed(1)).join(','); await act(who, ...pick([['walk', near, '--wait'], ['walk', near, '--wait'], ['act', 'sit:chair', '--wait'], ['act', 'wave', '--wait'], ['say', pick(['Good morning.', 'It is quiet out here.', 'Shall we sit?'])], ['act', 'rise', '--wait']])); await sleep(800 + Math.random() * 2000); } }
/** To a place by name, as the client answers it: a drive that goes on is waited for by its receipt; one that stops short is asked again. */
async function drive(who, to) { const t = Date.now(); for (let k = 0; k < 8 && going; k++) { let a = await act(who, 'act', `drive:${to}`, '--wait'); for (let i = 0; i < 20 && a.sequence && (a.stillRunning || a.phase === 'running'); i++) a = { sequence: a.sequence, ...(await act(who, 'receipt', String(a.sequence), '--wait')) }; say(`${who} drives to ${to}:`, did(a), a.reason ?? ''); if (a.reason === 'completed') return { ok: true, tries: k + 1, seconds: Math.round((Date.now() - t) / 1000) }; if (!a.sequence) return { ok: false, answer: did(a), seconds: Math.round((Date.now() - t) / 1000) }; await sleep(8000); } return { ok: false, seconds: Math.round((Date.now() - t) / 1000) }; }
const where = async (who) => { const a = await seats[who].cli('look').catch(() => null), p = a?.at ?? a?.you?.at ?? a?.self?.at ?? null; return p ? JSON.stringify(p).slice(0, 80) : plain(JSON.stringify(a)).slice(0, 160); };

// ------------------------------------------------------------ pictures
const VIEWS = [['above', [-1100, 900, 1900], [-900, 0, 350], 6000], ['camp', [40, 14, 34], [-20, 1, -20]], ['camp-car', [-88.2, 1.9, 34.6], [-93.2, 0.7, 29]], ['highway', [-1098, 2.4, -112], [-980, 0.5, -209], 4000], ['highway-above', [-1040, 60, -40], [-1000, 0, -190], 4000], ['road-to-town', [-985, 6, 760], [-1100, 0, 830], 4000], ['town-above', [-1290, 95, 1330], [-1540, 0, 1060], 4000], ['town-street', [-1570, 1.8, 980], [-1570, 1.6, 1100]], ['the-inn', [-1874, 1.8, 846], [-1842, 2.8, 861]], ['the-drive-in', [-1466, 1.8, 1084], [-1530, 3, 1110]], ['beach', [-1580, 5, 1660], [-1520, 0, 1800], 4000], ['the-sea', [-1500, 2, 1740], [-1700, 0, 1900], 4000]];
async function again() {
  await start(); for (const n of ['Ada', 'Bo', 'Cy']) await soul(n); const car = (await seats.Ada.cli('find', 'car')).found?.find((f) => /open.car/.test(`${f.kind} ${f.name}`))?.id;
  await place(); const v = await page('second', 'hour=15:00'); await free(v.p); const see = async (n, eye, at, far) => { await go(v.p, eye, at, far); await settle(v.p, 12_000, 2000); await go(v.p, eye, at, far); await sleep(500); await v.shot(n); };
  for (const [n, eye, at, far] of VIEWS.filter(([n]) => /camp-car|highway/.test(n))) await see(n, eye, at, far);
  const a = await act('Ada', 'act', `ride:${car}`, '--wait'), b = await act('Bo', 'act', `board:${car}`, '--wait'); step('two get into the car', a.ok === true && b.ok === true, { answers: [did(a), did(b)] }); await see('in-the-car', [-88.2, 1.9, 34.6], [-93.2, 0.7, 29]);
  await v.end(); await shut();
}
// the camera beside one Soul, set anew for each picture drawn; its place and pace from the page's own drawn body
const beside = (p, name, [back, up, side]) => p.evaluate(([name, back, up, side]) => {
  let was = null, dir = [0, 1]; const id = [...(window.__soulsV2?.souls?.values?.() ?? [])].find((x) => x.name === name)?.id; window.__bb1 = (window.__bb1 ?? 0) + 1; const mine = window.__bb1;
  const turn = () => { if (window.__bb1 !== mine) return; const s = window.__soulsEntity, r = s?.residents?.().find((x) => x.id === id)?.p; if (r) { const at = [...r]; if (was) { const d = [at[0] - was[0], at[2] - was[2]], l = Math.hypot(...d); if (l > 0.02) { dir = [dir[0] * 0.95 + (d[0] / l) * 0.05, dir[1] * 0.95 + (d[1] / l) * 0.05]; const k = Math.hypot(...dir) || 1; dir = dir.map((x) => x / k); } } was = at; const c = s.camera, to = [at[0] + dir[0] * 2, at[1] + 0.9, at[2] + dir[1] * 2]; s.controls.maxDistance = 9000; c.far = 4000; c.updateProjectionMatrix(); s.controls.target.set(...to); c.position.set(at[0] - dir[0] * back - dir[1] * side, at[1] + up, at[2] - dir[1] * back + dir[0] * side); c.lookAt(...to); c.updateMatrixWorld(); window.__bb1At = at; } requestAnimationFrame(turn); };
  turn(); return id ?? null; }, [name, back, up, side]);
async function restart(k, v) {
  now(`restart ${k}, everybody going on`); const log = join(world.world.dir, 'logs/worldd.log'), heard = () => read(log).split('listening ').length, was = heard(), old = wpid, t = Date.now();
  const sh = under().find(([d]) => read(`/proc/${d}/cmdline`).includes('run.sh'))?.[0] ?? world.world.pid; process.kill(sh, 'SIGUSR1');
  while (heard() <= was && Date.now() - t < 300_000) await sleep(100); const up = Date.now() - t; let live = null; const end = Date.now() + 60_000; await sleep(2000);
  while (v && live === null && Date.now() < end) { if (/^Live/.test(await v.p.evaluate(() => document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? '').catch(() => ''))) live = Date.now() - t; else await sleep(300); }
  await sleep(45_000); step(`restart ${k}`, wpid !== old && facts.memory[stage].kills === 0, { servesAfterMs: up, pageLiveAfterMs: live, memory: facts.memory[stage] });
}
// the drive as a visitor sees it, then what the world holds with everybody in it, then restarts in a row
async function ride() {
  await start(); now(`${N} Souls join at once`); const got = await Promise.allSettled(NAMES.map(soul)); step(`${N} Souls join at once`, got.every((x) => x.status === 'fulfilled'), { why: got.filter((x) => x.reason).map((x) => plain(x.reason)).slice(0, 3) });
  now(`${N} Souls live there`); const CAMP = [[0, -20], [-12, -22], [-4, -46], [20, 10], [-60, 20], [-30, 25]], minds = NAMES.slice(2).map((n) => lives(n, CAMP));
  const car = (await seats.Ada.cli('find', 'car')).found?.find((f) => /open.car/.test(`${f.kind} ${f.name}`))?.id, a = await act('Ada', 'act', `ride:${car}`, '--wait'), b = await act('Bo', 'act', `board:${car}`, '--wait'); step('two get into the car', a.ok === true && b.ok === true, { answers: [did(a), did(b)] });
  await place(); const v = await page('drive', 'hour=15:00'); await free(v.p); let there = false; const trip = drive('Ada', 'Bombay Beach').then((e) => { there = true; return e; });
  await sleep(6000); facts.beside = !!(await beside(v.p, 'Ada', [9, 3.2, 5])); const at = [];
  for (let i = 1; !there && browser; i++) { if (i % 3 === 0) await beside(v.p, 'Ada', [-9, 2.4, -6]); else await beside(v.p, 'Ada', i % 2 ? [9, 3.2, 5] : [16, 9, 3]); await sleep(4000); at.push(await v.p.evaluate(() => window.__bb1At?.map((x) => Math.round(x)) ?? null).catch(() => null)); await v.shot(`${String(i).padStart(2, '0')}`); await sleep(9000); }
  const e = await trip; step('drives from the camp to Bombay Beach, seen on the page', e.ok, { ...e, at }); await beside(v.p, 'Ada', [9, 3, 6]); await sleep(3000); await v.shot('arrived');
  for (const n of ['Bo', 'Ada']) await act(n, 'act', 'rise', '--wait'); minds.push(...['Ada', 'Bo'].map((n) => lives(n, [[-1570, 1000], [-1560, 1040], [-1540, 1010]]))); await beside(v.p, 'Ada', [5, 2.2, 3]); await sleep(12_000); await v.shot('in-the-town'); facts.misses = missed(); step('every 404 is the piece the stream has not written yet', facts.misses.neither.length === 0, facts.misses); await v.end(); await shut();
  now(`${N} Souls, settled`); await sleep(6 * 60_000); step('settled', true, { memory: facts.memory[stage] });
  for (let k = 1; k <= 4; k++) await restart(k, null);
  going = false; await Promise.race([Promise.all(minds), sleep(60_000)]); const again = []; for (const n of NAMES) again.push(`${n} ${did(await act(n, 'walk', n === 'Ada' || n === 'Bo' ? '-1560,1010' : '10,-10', '--wait'))}`); step('everybody can still walk after four restarts', again.every((x) => / ok$/.test(x)), { again, memory: facts.memory[stage], tally });
}
// what the first visitor sees: nobody has joined yet; then somebody does
async function empty() {
  await start(); await place(); for (const [tag, ctx] of [['empty', undefined], ['empty-phone', PHONE]]) { const v = await page(tag, 'hour=15:00', ctx); await v.shot('0-as-it-opens'); await sleep(15_000); await v.shot('1-after-15-s'); say(tag, plain(await v.p.evaluate(() => document.body.innerText.slice(0, 400)).catch(() => ''))); if (tag === 'empty') { await soul('Ada'); await sleep(12_000); await v.shot('2-somebody-joined'); } await v.end(); }
  await shut();
}
// a try, not what is online (made by `make.mjs <folder> night`): is "the camp" a place to drive to, and what do lamps and lit homes give at night
async function night() {
  await start(); for (const n of NAMES.slice(0, 3)) await soul(n); const names = async (w) => ((await seats.Cy.cli('find', w)).found ?? []).slice(0, 5).map((f) => `${f.kind} ${f.name}`);
  facts.finds = { camp: await names('camp'), 'the camp': await names('the camp'), 'street lamp': await names('street lamp') }; say('finds', JSON.stringify(facts.finds));
  const trip = (async () => { const car = (await seats.Ada.cli('find', 'car')).found?.find((f) => /open.car/.test(`${f.kind} ${f.name}`))?.id, a = await act('Ada', 'act', `ride:${car}`, '--wait'); step('gets into the car', a.ok === true, { answer: did(a) });
    const o = await drive('Ada', '-300,165'); step('drives out on the road', o.ok, { ...o, at: await where('Ada') }); const h = await drive('Ada', 'the camp'); step('drives to "the camp"', h.ok, { ...h, at: await where('Ada') }); await act('Ada', 'act', 'rise', '--wait');
    const w = await act('Bo', 'act', 'walk:the camp', '--wait'); step('walks to "the camp"', w.ok === true, { answer: did(w), at: await where('Bo') }); })().catch((e) => step('the drive', false, { why: plain(e.stack ?? e) }));
  await place(); const seen = [...VIEWS, ['cafe', [-1562, 1.8, 916], [-1545, 2.2, 938]], ['camp-low', [30, 2.2, 30], [-20, 1.2, -16]]];
  for (const [tag, hour, which] of [['lit', '22:30', /^camp$|camp-low|town-street|the-inn|town-above|drive-in|cafe/], ['lit-day', '15:00', /town-street|cafe|camp-low/], ['lit-evening', '18:30', /town-street|cafe/]]) { if (!browser) break;
    const v = await page(tag, `hour=${hour}`); await free(v.p); for (const [n, eye, at, far] of seen.filter(([n]) => which.test(n))) { if (!browser) break; await go(v.p, eye, at, far); await settle(v.p, 12_000, 2000); await go(v.p, eye, at, far); await sleep(500); await v.shot(n); const i = await info(v.p).catch(() => null); (facts.views ??= []).push([tag, n, i]); } await v.end(); }
  await shut(); await Promise.race([trip, sleep(300_000)]); step('memory', true, facts.memory[stage]);
}
/** Two worlds side by side, without and with the lamps: their exports, what the page takes to open and to draw each, by turns, and pictures at night. */
const both = {};
async function lamps() {
  const run = (args, o) => new Promise((ok) => { const c = spawn(process.execPath, args, { ...o, stdio: ['ignore', 'pipe', 'pipe'] }); let text = '', err = ''; const late = setTimeout(() => c.kill('SIGKILL'), 120_000); c.stdout.on('data', (d) => { text += d; o.on?.(text); }); c.stderr.on('data', (d) => { err += d; }); c.on('close', (code) => { clearTimeout(late); ok({ code, text, err }); }); });
  const seat = await import('../../tools/playtest/arena/new-engine/seat.mjs'), client = await seat.seatClient(), daemon = await import(join(client.src, 'daemon/client.mjs')), pkg = process.env.V2_REPLICA_PKG;
  await Promise.all(['a', 'b'].map(async (k, i) => { await sleep(i * 4000); const t = Date.now();
    both[k] = await startOldPage({ template: 'worlds/templates/mars-bombay-beach.json', facts: resolve(MADE, k, 'facts.json'), dir: join(scratch, `w-${k}`), pkg, bin, timeoutMs: 400_000, log: (l) => say(k, plain(l).slice(0, 120)) }); step(`world ${k} runs`, true, { s: Math.round((Date.now() - t) / 1000) }); }));
  for (const k of ['a', 'b']) { // its creator's own export
    const w = both[k].world, folder = join(scratch, `god-${k}`), home = join(folder, '.souls'); mkdirSync(folder, { recursive: true }); const env = seat.seatEnv(home, pkg);
    const person = read(join(w.dir, 'creator-name')).trim() || 'Ada'; let asked = null;
    const asking = run([client.pair, ...seat.pairArgs(w, 'creator'), '--creator', `creator-${read(join(w.dir, 'creator')).trim()}`], { cwd: folder, env, on: (t) => { asked ??= t.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.step === 'approve') ?? null; } });
    for (let n = 0; n < 600 && !asked; n++) await sleep(100); if (!asked) throw new Error(`no code for the creator: ${plain(JSON.stringify(await asking))}`);
    await fetch(new URL('/v1/pair/approve', w.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: person }) });
    const id = seat.lastJson((await asking).text)?.soul; let a = null; for (let n = 0; n < 20; n++) { a = await daemon.call(home, id, { op: 'export', file: join(out, `${k}.world.json`) }, { pkg, ms: 120_000 }).catch((e) => ({ ok: false, why: plain(e) })); if (a.ok) break; await sleep(1500); }
    step(`export ${k}`, a?.ok === true, { answer: plain(JSON.stringify(a)).slice(0, 160) }); await daemon.stopSoul(home, id).catch(() => null);
  }
  const V = { street: [[-1570, 1.8, 980], [-1570, 1.6, 1100]], above: [[-1290, 95, 1330], [-1540, 0, 1060], 4000], 'turn-off-town': [[-1770, 2, 398], [-1875, 1.5, 456], 4000], 'way-in': [[-1874, 1.8, 505], [-1871, 1.6, 640], 4000], 'avenue-a': [[-1870, 1.8, 845], [-1870, 1.6, 1000]], '2nd-street': [[-1690, 1.8, 925], [-1560, 1.8, 925]], cafe: [[-1562, 1.8, 916], [-1545, 2.2, 938]], 'turn-off-camp': [[-448, 2, -570], [-486, 1, -612], 4000], 'town-entry-above': [[-1800, 60, 330], [-1875, 0, 560], 4000] };
  const at = async (v, n) => { const [eye, to, far] = V[n]; await go(v.p, eye, to, far); await settle(v.p, 9000, 1500); await go(v.p, eye, to, far); await sleep(400); };
  const mid = (a, q = 0.5) => +(a.slice().sort((x, y) => x - y)[Math.floor(a.length * q)] ?? NaN).toFixed(2);
  const timed = process.env.BB1_TIMED !== '0'; await place(330, timed); facts.times = [];
  for (const [n, k] of timed ? [['1', 'a'], ['1', 'b'], ['2', 'b'], ['2', 'a']] : [['2', 'b'], ['2', 'a']]) { if (!browser) break; world = both[k]; const v = await page(`${k}${n}`, 'hour=22:30'); await free(v.p);
    for (const at1 of ['street', 'above', 'turn-off-town']) { if (!browser) break; await at(v, at1); if (!timed) { await v.shot(at1); continue; } const r = await v.p.evaluate(() => window.__lookProof.time(240)).catch((e) => ({ why: plain(e) })), i = await info(v.p).catch(() => null);
      const row = r.interval ? { k, n, at: at1, frameMs: mid(r.interval), frame95: mid(r.interval, 0.95), scriptMs: mid(r.cpu), cardMs: mid(r.gpu), tris: i?.tris, calls: i?.calls } : { k, n, at: at1, why: r.why }; facts.times.push(row); say('TIME', JSON.stringify(row)); save(); if (n === '1') await v.shot(at1); }
    if (n === '2') for (const at1 of k === 'b' ? ['way-in', 'avenue-a', '2nd-street', 'cafe', 'turn-off-camp', 'town-entry-above'] : ['way-in', 'turn-off-camp']) { if (!browser) break; await at(v, at1); await v.shot(at1); }
    await v.end(); }
  await shut();
}
async function pictures() {
  await start(); for (const n of NAMES.slice(0, 3)) await soul(n); step('three Souls are in it', true);
  await place();
  for (const look of ['off', 'next']) { const v = await page(`day-${look}`, `hour=15:00&look=${look}`); await v.shot('0-as-it-opens'); await free(v.p); for (const [n, eye, at, far] of VIEWS) { if (!browser) break; await go(v.p, eye, at, far); await settle(v.p, 12_000, 2000); await go(v.p, eye, at, far); await sleep(500); await v.shot(n); } await v.end(); }
  await place();
  { const v = await page('night', 'hour=22:30'); await v.shot('0-as-it-opens'); await free(v.p); for (const [n, eye, at, far] of VIEWS.filter(([n]) => !/road|camp-car|sea/.test(n))) { await go(v.p, eye, at, far); await settle(v.p, 12_000, 2000); await go(v.p, eye, at, far); await sleep(500); await v.shot(n); } await v.end(); }
  { const v = await page('evening', 'hour=18:30'); await free(v.p); for (const [n, eye, at, far] of VIEWS.filter(([n]) => /town|beach|sea/.test(n))) { await go(v.p, eye, at, far); await settle(v.p, 10_000, 2000); await go(v.p, eye, at, far); await sleep(500); await v.shot(n); } await v.end(); }
  { const v = await page('phone', 'hour=15:00', PHONE); await v.shot('0-as-it-opens'); for (const [n, eye, at, far] of VIEWS.filter(([n]) => /^camp$|town-street|beach/.test(n))) { await go(v.p, eye, at, far); await settle(v.p, 12_000, 2000); await go(v.p, eye, at, far); await sleep(500); await v.shot(n); } await v.end(); }
  await shut(); now('three Souls, pages closed'); await sleep(5000);
}

// ------------------------------------------------------------ thirty minutes, and a restart
async function stay() {
  await start(); now(`${N} Souls join at once`); const t = Date.now(), got = await Promise.allSettled(NAMES.map(soul)); step(`${N} Souls join at once`, got.every((x) => x.status === 'fulfilled'), { seconds: Math.round((Date.now() - t) / 1000), why: got.filter((x) => x.reason).map((x) => plain(x.reason)).slice(0, 3) });
  now(`${N} Souls live there`); const from = Date.now(), CAMP = [[0, -20], [-12, -22], [-4, -46], [20, 10], [-60, 20], [-30, 25]], first = wpid;
  const minds = NAMES.slice(2).map((n) => lives(n, CAMP));
  const car = (await seats.Ada.cli('find', 'car')).found?.find((f) => /open.car/.test(`${f.kind} ${f.name}`))?.id; facts.car = !!car;
  const trip = (async () => {
    const a = await act('Ada', 'act', `ride:${car}`, '--wait'), b = await act('Bo', 'act', `board:${car}`, '--wait'); step('two get into the car at the camp', a.ok === true && b.ok === true, { answers: [did(a), did(b)] });
    const e = await drive('Ada', 'Bombay Beach'); step('drives from the camp to Bombay Beach by name', e.ok, { ...e, at: await where('Ada') });
    for (const n of ['Bo', 'Ada']) await act(n, 'act', 'rise', '--wait'); await act('Ada', 'say', 'So this is Bombay Beach.'); await sleep(20_000);
    const c = await act('Ada', 'act', `ride:${car}`, '--wait'), d = await act('Bo', 'act', `board:${car}`, '--wait'); step('two get in again in the town', c.ok === true && d.ok === true, { answers: [did(c), did(d)] });
    const camp = (await seats.Ada.cli('find', 'camp')).found ?? []; facts.camp = camp.slice(0, 8).map((f) => `${f.kind} ${f.name}`);
    const made = JSON.parse(readFileSync(join(MADE, 'made.json'), 'utf8')).add[0].p; let h = { ok: false }, by = null;
    for (by of ['the camp', 'bus-stop-camp', made.join(',')]) { h = await drive('Ada', by); if (h.ok || h.seconds > 60) break; }
    step('drives back to the camp', h.ok, { by, ...h, at: await where('Ada'), findCamp: facts.camp });
  })().catch((e) => step('the drive', false, { why: plain(e.stack ?? e) }));
  // the page beside it: the ride seen, and what half an hour does to an open page is read in two visits
  await place(); { const v = await page('ride', 'hour=15:00'); await free(v.p); for (let i = 0; i < 6 && browser; i++) { const at = await v.p.evaluate(() => { const s = [...(window.__soulsV2?.souls?.values?.() ?? [])].find((x) => x.name === 'Ada')?.id, r = window.__soulsEntity?.residents?.().find((x) => x.id === s)?.p; return r ? [...r] : null; }).catch(() => null); if (at) { await go(v.p, [at[0] + 8, at[1] + 4, at[2] + 9], [at[0], at[1] + 0.8, at[2]], 4000); await sleep(1500); } await v.shot(`${i + 1}`); if (i === 0) facts.rideFirst = await weight(v.p); await sleep(50_000); } await v.end(); } await shut();
  await trip; while (Date.now() - from < STAY * 60_000) await sleep(2000);
  step(`${STAY} minutes, the same world process from first to last`, !!first && wpid === first && existsSync(`/proc/${first}`), { memory: facts.memory[stage], tally: { ...tally } });
  // the restart, everybody going on: run.sh stops and starts the world program on SIGUSR1
  await place(300); const v = await page('restart', 'hour=15:00'); now('the restart, everybody going on'); const log = join(world.world.dir, 'logs/worldd.log'), heard = () => read(log).split('listening ').length, was = heard(), old = wpid, t1 = Date.now();
  const sh = under().find(([d]) => read(`/proc/${d}/cmdline`).includes('run.sh'))?.[0] ?? world.world.pid; process.kill(sh, 'SIGUSR1');
  while (heard() <= was && Date.now() - t1 < 300_000) await sleep(100); const up = Date.now() - t1; const line = () => v.p.evaluate(() => document.querySelector('[data-viewer-status]')?.textContent?.trim().slice(0, 120)); const seen = []; let back = null;
  for (const end = Date.now() + 90_000; Date.now() < end;) { const s = await line().catch(() => null); if (s !== seen.at(-1)?.[1]) seen.push([Math.round((Date.now() - t1) / 1000), s]); await sleep(500); }
  back = seen.at(-1)?.[1]; await v.shot('after'); step('the world comes back after a restart', wpid !== old && /^Live/.test(back ?? ''), { servesAfterMs: up, page: seen.slice(0, 12), memory: facts.memory[stage] }); await v.end(); await shut();
  now('after the restart'); const w0 = Object.values(tally).reduce((a, b) => a + b, 0); await sleep(60_000);
  const again = []; going = false; await Promise.race([Promise.all(minds), sleep(60_000)]); for (const n of NAMES) again.push(`${n} ${did(await act(n, 'walk', '10,-10', '--wait'))}`); step('everybody can still walk', again.every((x) => / ok$/.test(x)), { again, commandsSince: Object.values(tally).reduce((a, b) => a + b, 0) - w0, memory: facts.memory[stage], tally });
}

let code = 0; const down = async () => { going = false; clearInterval(sampler); await shut(); for (const s of Object.values(seats)) await s.stop().catch(() => {}); const g = group; for (const w of Object.values(both)) if (w !== world) await w.stop().catch((e) => say('stop', plain(e))); await world?.stop().catch((e) => say('stop', plain(e))); try { if (world) spawnSync('cp', ['-R', join(world.world.dir, 'logs'), join(out, 'world-logs')]); } catch { /* none */ } if (g && existsSync(`/sys/fs/cgroup${g}`)) spawnSync('systemctl', ['--user', 'stop', g.split('/').pop()]); spawnSync('rm', ['-rf', scratch]); };
for (const s of ['SIGTERM', 'SIGINT']) process.on(s, async () => { await down(); process.exit(143); });
try { await ({ pictures, again, stay, ride, empty, night, lamps })[part](); } catch (e) { say('FAILED', plain(e.stack ?? e).slice(0, 300), String(e.stack ?? '').split('\n').slice(1, 5).join(' ').slice(0, 500)); facts.failed = plain(e); code = 1; } finally { save(); await down(); say('everything down', facts.steps.filter((s) => !s.ok).length, 'faults'); }
process.exit(code || Number(facts.steps.some((s) => !s.ok)));
