// TRIAL, never merged (#11186): the disk of a world's public stream takes nothing for 8 s, then for 34 s, while two Souls
// walk: what a visitor's page draws and says, beside a plain reader, and what the world says itself.
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startOldPage } from '../../tools/playtest/arena/new-engine/old-page.mjs';
import { pairSeat } from '../../tools/playtest/arena/new-engine/seat.mjs';
import { clientKey, closeViewers, streamViewer } from '../../tools/playtest/observer/new-engine/stream.mjs';
const { chromium } = createRequire(process.cwd() + '/apps/web/package.json')('@playwright/test');
const dir = resolve('.local/pause'), OUT = process.env.LATE_OUT; rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true }); mkdirSync(OUT, { recursive: true });
const t0 = Date.now(), facts = [], say = (note, f = {}) => { const o = { at: +((Date.now() - t0) / 1000).toFixed(1), note, ...f }; facts.push(o); console.log('PAUSE ' + JSON.stringify(o).slice(0, 1500)); writeFileSync(join(OUT, 'facts.json'), JSON.stringify(facts, null, 1)); };
let bad = 0, page, b, going = true; const seats = [], marks = [], mark = (w) => marks.push([w, Date.now()]);
const root = (...a) => { const r = spawnSync('sudo', a, { encoding: 'utf8' }); if (r.status) throw Error(`${a.join(' ')}: ${r.stderr}`); };
try {
  page = await startOldPage({ template: 'worlds/templates/hello-hamlet.json', dir: join(dir, 'world'), pinnedArtifacts: true, timeoutMs: 900_000, log: (s) => say('start', { s: String(s).slice(0, 200) }) });
  const world = join(page.world.dir, 'world'), views = readFileSync('/tmp/frozen-at', 'utf8').trim(); say('the world runs', { ownDisk: /views$/.test(views) });
  const viewer = await streamViewer({ world: page.world }); await viewer.until((v) => v.nodes.size > 5, 60_000);
  const seat = async (name) => { const s = await pairSeat({ world: page.world, dir: join(dir, 'seats'), label: name.toLowerCase(), name }); seats.push(s); await s.cli('profile', 'name', name); s.is = (await s.join()).body; say(`${name} joined`, { body: !!s.is }); return s; };
  const people = [await seat('Sol'), await seat('Mia')], read = [], inner = globalThis.self, post = inner.postMessage;
  inner.postMessage = (m) => {
    if (m.t === 'part') { for (const [id, , , at, x, , z] of m.p.samples ?? []) { const n = people.findIndex((s) => clientKey(s.is) === clientKey(id)); if (n >= 0) read.push([Date.now(), n, at, x / 1e6, z / 1e6]); } read.push([Date.now(), -1, m.p.to]); }
    post(m);
  };
  b = await chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const c = await b.newContext({ viewport: { width: 854, height: 480 }, serviceWorkers: 'block', recordVideo: { dir: join(OUT, 'video'), size: { width: 854, height: 480 } } }), p = await c.newPage(), heard = [];
  p.on('console', (m) => { if (['error', 'warning'].includes(m.type())) heard.push([Date.now(), m.text().replace(/\w+:\/\/\S+/g, '<url>').slice(0, 200)]); }); p.on('pageerror', (e) => heard.push([Date.now(), 'pageerror ' + String(e.message).slice(0, 300)]));
  await p.goto(`${page.page}?hour=12:00&weather=clear`, { waitUntil: 'domcontentloaded' });
  await p.waitForFunction(() => window.__soulsEntity?.residents?.().length >= 2 && window.__soulsEntity.worldSeconds, null, { timeout: 240_000 });
  const at = await p.evaluate(() => window.__soulsEntity.residents().map((r) => [r.body, ...r.p])); say('a page is open', { at });
  const home = at[0].slice(1);
  await p.evaluate((h) => { const s = window.__soulsEntity; s.controls.target.set(h[0], h[1] + 0.8, h[2]); s.camera.position.set(h[0], h[1] + 5, h[2] + 11); s.camera.lookAt(h[0], h[1] + 0.8, h[2]); s.controls.update?.(); }, home);
  const walks = people.map((s, n) => (async () => { let ok = 0; for (let k = 0; going; k++) { const a = await s.cli('act', `walk:${(home[0] + (k % 2 ? 5 : -5)).toFixed(1)},${(home[2] + n * 1.6 - 0.8).toFixed(1)}`, '--wait').catch((e) => ({ why: String(e).slice(0, 200) })); if (a?.ok === true) ok++; else await sleep(1000); if (k < 3) say('a walk', { n, a: a?.ok === true ? 'ok' : JSON.stringify(a).slice(0, 300) }); } return ok; })());
  await p.evaluate(() => {
    const s = window.__soulsEntity, rec = window.__rec = { rows: [], origin: performance.timeOrigin }; let drew = s.renderer.info.render.frame, last = 0;
    const words = () => (document.querySelector('.viewer-reason')?.innerText ?? '') + ((document.body.innerText.match(/[^\n]*(not available right now|Catching up|out of step|Waiting for this world|Reconnecting)[^\n]*/g) ?? []).length > 1 ? ' (twice)' : '');
    const step = () => { requestAnimationFrame(step); const now = Date.now(); if (now - last < 100) return; last = now; const f = s.renderer.info.render.frame; rec.rows.push([now, s.worldSeconds, window.__soulsV2?.newestTo ?? null, f - drew, words(), s.residents().map((r) => [r.body, +r.p[0].toFixed(3), +r.p[2].toFixed(3)])]); drew = f; };
    requestAnimationFrame(step);
  });
  const health = []; const looks = (async () => { while (going) { try { const h = readFileSync(join(world, 'health.json'), 'utf8'), m = /"stream_pause":\{[^}]*\}/.exec(h); if (m && m[0] !== health.at(-1)?.[1]) health.push([Date.now(), m[0]]); } catch { /* being written */ } await sleep(250); } })();
  const still = (n) => p.screenshot({ path: join(OUT, `${n}.jpg`), type: 'jpeg', quality: 85 }).catch(() => {});
  await sleep(20_000); await still('0-before');
  for (const hold of [8, 34]) {
    if (hold === 34) await p.setViewportSize({ width: 1280, height: 560 }); await sleep(3000); mark('frozen' + hold); const f = Date.now(); root('fsfreeze', '-f', views);
    try { for (const s of hold === 8 ? [6.8] : [7, 10, 13, 24, 32]) { if (hold === 34) await p.setViewportSize(s === 10 || s === 24 ? { width: 390, height: 760 } : { width: 1280, height: 560 }); await sleep(Math.max(0, f + s * 1000 - Date.now())); await still(`${hold}-frozen-${s}s`); } await sleep(Math.max(0, f + hold * 1000 - Date.now())); } finally { root('fsfreeze', '-u', views); }
    mark('thawed' + hold); const t = Date.now(); for (const s of [1.5, 5, 12, 25, 40]) { await sleep(Math.max(0, t + s * 1000 - Date.now())); await still(`${hold}-after-${s}s`); }
  }
  mark('end'); const rec = await p.evaluate(() => window.__rec); going = false; say('walks done', { n: await Promise.race([Promise.all(walks), sleep(30_000)]) }); await looks;
  say('the same document', { same: rec.origin === await p.evaluate(() => performance.timeOrigin) });
  writeFileSync(join(OUT, 'rows.json'), JSON.stringify({ marks, heard, health, read, rows: rec.rows, ids: people.map((s) => s.is), errors: viewer.errors }));
  const T = Object.fromEntries(marks), lag = (r) => r[0] / 1000 - r[1], all = rec.rows; let base = all.filter((r) => r[0] < T.frozen8).slice(-60).map(lag).sort((x, y) => x - y); base = base[base.length >> 1];
  for (const h of [8, 34]) {
    const f = T['frozen' + h], t = T['thawed' + h], til = h === 8 ? T.frozen34 : T.end, w = [], in_ = rec.rows.filter((r) => r[0] >= f && r[0] < til); for (const r of in_) if (r[4] !== w.at(-1)?.[1]) w.push([+((r[0] - f) / 1000).toFixed(1), r[4]]);
    const after = in_.filter((r) => r[0] >= t), level = after.find((r, i) => after.slice(i, i + 20).every((q) => lag(q) - base < 1)), drawn = in_.reduce((n, r) => n + r[3], 0);
    say('a pause', { hold: h, usualLag: +(base ?? NaN).toFixed(2), mostLag: +(Math.max(...in_.map(lag)) - base).toFixed(1), levelAfterThaw: level ? +((level[0] - t) / 1000).toFixed(1) : null, words: w, picturesASecond: +(drawn / ((til - f) / 1000)).toFixed(1) });
  }
  say('the world said', { health: health.map(([a, x]) => [+((a - T.frozen8) / 1000).toFixed(1), x]), log: readFileSync(join(page.world.dir, 'logs/worldd.log'), 'utf8').split('\n').filter((l) => /public stream/.test(l)) });
  copyFileSync(join(page.world.dir, 'logs/worldd.log'), join(OUT, 'worldd.log.txt')); say('heard', { heard: heard.slice(0, 20), read: viewer.errors }); await c.close();
} catch (e) { bad = 1; say('failed', { why: String(e.stack ?? e).slice(0, 1500) }); }
finally { going = false; try { spawnSync('sudo', ['fsfreeze', '-u', readFileSync('/tmp/frozen-at', 'utf8').trim()]); } catch { /* never mounted */ } await b?.close().catch(() => {}); for (const s of seats) await s.stop().catch(() => {}); closeViewers(); await Promise.race([page?.stop().catch(() => {}), sleep(30_000)]); }
process.exit(bad);
