// TRIAL, never merged: a visitor's walk over the page, desktop and phone size, one picture at each step.
//   LOOKS_OUT=<folder> node .github/trial/walk.mjs
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startOldPage } from '../../tools/playtest/arena/new-engine/old-page.mjs';
import { pairSeat } from '../../tools/playtest/arena/new-engine/seat.mjs';
import { browsersPath, resolvePlaywright } from '../../tools/playtest/lib/platform.mjs';

const OUT = resolve(process.env.LOOKS_OUT ?? '.local/walk-out'), dir = resolve('.local/walk');
rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true }); mkdirSync(OUT, { recursive: true });
const t0 = Date.now(), facts = [];
const say = (note, more = {}) => { const o = { at: +((Date.now() - t0) / 1000).toFixed(1), note, ...more }; facts.push(o); console.log(JSON.stringify(o).slice(0, 1500)); writeFileSync(join(OUT, 'facts.json'), JSON.stringify(facts, null, 1)); };
const brief = (a) => (a?.ok === true ? 'ok' : JSON.stringify(a ?? null).slice(0, 260));
/** One step of the walk: what fails is written down and the walk goes on. */
const step = async (name, f) => { const a = Date.now(); try { const r = await f(); say(name, { ms: Date.now() - a, ...(r ?? {}) }); return r; } catch (e) { say(`${name}: FAILED`, { ms: Date.now() - a, why: String(e?.message ?? e).split('\n').slice(0, 3).join(' | ').slice(0, 400) }); return null; } };

const page = await startOldPage({ template: `worlds/templates/${process.env.WALK_WORLD ?? 'eden-2026'}.json`, dir: join(dir, 'world'), timeoutMs: 600_000, log: () => {} });
say('the world and its page run');
const seats = {};
for (const label of ['june', 'ali', 'mia', 'sol', 'tom']) await step(`${label} arrives`, async () => {
  const Name = label[0].toUpperCase() + label.slice(1), s = await pairSeat({ world: page.world, dir: join(dir, 'seats'), label, name: Name });
  await s.cli('profile', 'name', Name); const j = await s.join(); s.is = j.body; seats[label] = s; return { body: !!j.body };
});
// what they do while somebody looks: two talk, one walks to and fro, one sits, one wanders
let on = true;
const life = (async () => {
  const { june, ali, mia, sol, tom } = seats, LINES = ['Good morning! Did you sleep well?', 'I did. The light over the lake was lovely today.', 'Shall we paint something before lunch?', 'Yes. You choose the colours, I bring the easel.'];
  await Promise.all([june?.cli('act', 'walk:66,-24', '--wait'), ali?.cli('act', 'walk:67.4,-24', '--wait'), mia?.cli('act', 'walk:60,-10', '--wait'), tom?.cli('act', '?bench', '--wait')].map((p) => p?.catch(() => null)));
  say('they have gone to their places');
  const talk = (async () => { for (let k = 0; on; k++) { await (k % 2 ? ali : june)?.cli('say', LINES[k % 4]).catch(() => null); await sleep(9000); } })();
  const pace = (async () => { for (let k = 0; on; k++) await mia?.cli('act', k % 2 ? 'walk:60,-10' : 'walk:76,-30', '--wait').catch(() => sleep(2000)); })();
  const roam = (async () => { for (let k = 0; on; k++) await sol?.cli('act', ['walk:50,-30', 'walk:80,-6', 'walk:62,8'][k % 3], '--wait').catch(() => sleep(2000)); })();
  await Promise.all([talk, pace, roam]);
})();
await sleep(20_000);

browsersPath();
const browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--ignore-gpu-blocklist', '--enable-gpu', '--use-angle=metal', '--autoplay-policy=user-gesture-required'] });
const SIZES = {
  desktop: { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 },
  phone: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true, userAgent: 'Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36' },
};
const go = (p, eye, at) => p.evaluate(({ eye, at }) => { const s = window.__soulsEntity, c = s.camera; s.controls.target.set(...at); c.position.set(...eye); c.lookAt(...at); c.updateProjectionMatrix(); s.controls.update?.(); }, { eye, at });
/** Pictures' times over `sec` seconds, ms: middle, 95 %, longest. */
const pace = (p, sec = 4) => p.evaluate((ms) => new Promise((done) => { const d = []; let last = performance.now(); const end = last + ms, f = (t) => { d.push(t - last); last = t; if (t < end) requestAnimationFrame(f); else { d.shift(); d.sort((a, b) => a - b); done({ frames: d.length, middle: +(d[d.length >> 1] ?? 0).toFixed(1), p95: +(d[Math.floor(d.length * 0.95)] ?? 0).toFixed(1), longest: +(d.at(-1) ?? 0).toFixed(1) }); } }; requestAnimationFrame(f); }), sec * 1000);
const buttons = (p) => p.evaluate(() => [...document.querySelectorAll('button,a,[role=slider],[role=switch],input,select')].filter((b) => { const r = b.getBoundingClientRect(); return r.width > 1 && r.height > 1 && r.bottom > 0 && r.top < innerHeight && getComputedStyle(b).visibility !== 'hidden'; }).map((b) => { const r = b.getBoundingClientRect(); return `${(b.getAttribute('aria-label') ?? b.textContent ?? '').trim().slice(0, 50)} @${Math.round(r.left)},${Math.round(r.top)} ${Math.round(r.width)}x${Math.round(r.height)}${b.disabled ? ' off' : ''}`; }));
const texts = (p) => p.evaluate(() => (document.body?.innerText ?? '').replace(/\s*\n\s*/g, ' / ').slice(0, 700));
const cam = (p) => p.evaluate(() => { const c = document.querySelector('.viewer-camera-chip'), s = window.__soulsEntity?.camera; return { chip: c?.dataset.camera ?? null, text: c?.textContent?.trim() ?? null, eye: s ? s.position.toArray().map((x) => +x.toFixed(1)) : null, pill: document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? null }; });

async function walk(size) {
  const phone = size === 'phone', c = await browser.newContext({ ...SIZES[size], locale: 'en-US' });
  let p = await c.newPage(); const errors = [];
  const watch = (q) => { q.on('console', (m) => { if (m.type() === 'error') errors.push(m.text().slice(0, 240)); }); q.on('pageerror', (e) => errors.push(`pageerror ${String(e.message).slice(0, 240)}`)); q.on('response', (r) => { if (r.status() >= 400) errors.push(`${r.status()} ${new URL(r.url()).pathname.slice(0, 140)}`); }); }; watch(p);
  let n = 0; const still = async (name, q = p) => { await q.screenshot({ path: join(OUT, `${size}-${String(++n).padStart(2, '0')}-${name}.jpg`), type: 'jpeg', quality: 82, timeout: 60_000 }).catch((e) => say(`no picture ${name}`, { why: String(e.message).slice(0, 120) })); };
  const press = async (loc) => { await loc.waitFor({ state: 'visible', timeout: 12_000 }); await (phone ? loc.tap({ timeout: 12_000 }) : loc.click({ timeout: 12_000 })); };
  const s = (name, f) => step(`${size}: ${name}`, f);

  await s('start page', async () => { await p.goto(`${page.base}/`, { waitUntil: 'load', timeout: 60_000 }); await sleep(4000); await still('home'); await p.mouse.wheel(0, 700).catch(() => {}); await sleep(1500); await still('home-lower'); return { buttons: await buttons(p), text: await texts(p) }; });
  await s('a world is opened from its card', async () => {
    const card = p.locator('[data-world]').first(); const has = await card.count(); const a = Date.now();
    if (has) { await card.scrollIntoViewIfNeeded().catch(() => {}); await Promise.all([p.waitForURL(/\/w\//, { timeout: 30_000 }), press(card)]); } else await p.goto(page.page, { waitUntil: 'commit' });
    for (const at of [1500, 4000, 8000, 14_000]) { await sleep(Math.max(0, at - (Date.now() - a))); await still(`arrive-${at / 1000}s`); }
    const live = await p.waitForFunction(() => /^Live/.test(document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? ''), null, { timeout: 120_000 }).then(() => +((Date.now() - a) / 1000).toFixed(1), () => null);
    await sleep(8000); await still('arrived'); return { fromCard: !!has, liveAfterS: live, camera: await cam(p), frames: await pace(p), buttons: await buttons(p) };
  });
  await s('Broadcast', async () => {
    const seen = []; for (let k = 0; k < (phone ? 7 : 14); k++) { await still(`broadcast-${k}`); seen.push(await cam(p)); await sleep(3500); }
    return { cameras: seen.map((x) => `${x.chip} ${x.eye}`), frames: await pace(p) };
  });
  await s('sound on', async () => {
    const menu = p.locator('button.hud-menu'); if (await menu.isVisible().catch(() => false)) { await press(menu); await sleep(700); await still('menu'); const row = p.locator('.hud-menu-row', { hasText: /sound|music|audio/i }).first(); if (await row.count()) await press(row); }
    else await press(p.locator('button[aria-label*="ound"], button[aria-label*="usic"], button[aria-label*="udio"]').first());
    await sleep(900); await still('sound'); const sw = p.locator('button[role=switch]', { hasText: 'Music' }).first(), before = await sw.textContent().catch(() => null);
    if (await sw.count() && (await sw.getAttribute('aria-checked')) !== 'true') await press(sw); await sleep(6000); await still('sound-on');
    const r = { before, after: await sw.textContent().catch(() => null), music: await sw.getAttribute('data-music').catch(() => null), text: await p.locator('.audio-track').first().textContent().catch(() => null) };
    await p.keyboard.press('Escape'); await sleep(400); return r;
  });
  const souls = await p.evaluate(() => [...(window.__soulsV2?.souls?.values?.() ?? [])].map((x) => ({ id: x.id, name: x.name }))).catch(() => []), who = (name) => souls.find((x) => x.name === name) ?? souls[0];
  say(`${size}: the Souls it knows`, { souls: souls.map((x) => x.name) });
  await s('a Soul is met and followed', async () => {
    const id = who('June')?.id; await p.evaluate((id) => { location.hash = `soul/${encodeURIComponent(id)}`; }, id); await sleep(2500); await still('card');
    const f = p.locator('button.soul-follow').first(); if ((await f.getAttribute('aria-pressed')) !== 'true') await press(f); for (const k of [0, 1, 2]) { await sleep(1500); await still(`follow-talk-${k}`); }
    return { camera: await cam(p), text: await texts(p), frames: await pace(p) };
  });
  await s('up close and from afar', async () => {
    await p.keyboard.press('Escape'); const mid = phone ? [195, 380] : [640, 380];
    if (!phone) { await p.mouse.move(...mid); for (let k = 0; k < 8; k++) { await p.mouse.wheel(0, -240); await sleep(120); } await sleep(1800); await still('close'); await sleep(1500); await still('close-2'); for (let k = 0; k < 26; k++) { await p.mouse.wheel(0, 260); await sleep(90); } await sleep(2000); await still('far'); }
    return { camera: await cam(p) };
  });
  await s('one who walks is followed', async () => {
    const id = who('Mia')?.id; await p.evaluate((id) => { location.hash = `soul/${encodeURIComponent(id)}`; }, id); await sleep(2000);
    const f = p.locator('button.soul-follow').first(); if ((await f.getAttribute('aria-pressed')) !== 'true') await press(f); await sleep(2500); await p.keyboard.press('Escape'); for (let k = 0; k < 6; k++) { await still(`walks-${k}`); await sleep(500); }
    return { camera: await cam(p), frames: await pace(p) };
  });
  await s('Free camera', async () => {
    const main = p.locator('button.camera-main').first(); if ((await cam(p)).chip !== 'yours') { if ((await cam(p)).chip === 'follow') await press(main).catch(() => {}); await sleep(800); if ((await cam(p)).chip === 'broadcast') await press(main).catch(() => {}); } await sleep(1200);
    await go(p, [92, 14, 8], [62, 1, -20]); await sleep(2500); await still('free-0'); const a = await cam(p);
    if (!phone) { await p.mouse.move(640, 420); await p.mouse.down(); for (let k = 0; k < 12; k++) { await p.mouse.move(640 + k * 14, 420 + k * 3); await sleep(30); } await p.mouse.up(); await sleep(900); await still('free-dragged'); const b = await cam(p);
      await p.mouse.dblclick(620, 470); await sleep(3500); await still('free-double-click-ground'); const g = await cam(p);
      await p.mouse.dblclick(760, 330); await sleep(4500); await still('free-double-click-2'); return { before: a, dragged: b, landed: g, second: await cam(p) }; }
    await p.touchscreen.tap(190, 520); await sleep(120); await p.touchscreen.tap(190, 520); await sleep(3500); await still('free-double-tap'); return { before: a, landed: await cam(p) };
  });
  await s('the time panel', async () => {
    const pill = p.locator('button.time-pill').first(); if (await pill.isVisible().catch(() => false)) await press(pill); else { await press(p.locator('button.hud-menu')); await sleep(600); await press(p.locator('.hud-menu-row', { hasText: /time|live/i }).first()); }
    await sleep(2500); await still('time'); const panel = p.locator('.time-panel').first(), first = await panel.innerText().catch(() => null), a = Date.now();
    await press(p.locator('button[aria-label="Back 1 min"]').first()); await sleep(400); await still('time-asked');
    const shown = await p.waitForFunction(() => { const q = document.querySelector('.time-panel'); return q?.dataset.timePanel === 'recorded' && !/loading|finding/.test(q.textContent ?? ''); }, null, { timeout: 45_000 }).then(() => +((Date.now() - a) / 1000).toFixed(1), () => null);
    await sleep(700); await still('time-back-1min'); const then = await panel.innerText().catch(() => null);
    const b = Date.now(); await press(p.locator('button[aria-label="Last scene"]').first()).catch(() => {}); await sleep(5000); await still('time-last-scene'); const scene = await panel.innerText().catch(() => null);
    await sleep(6000); await still('time-plays'); await press(p.locator('button.time-panel-live').first()); await sleep(5000); await still('time-live-again');
    return { first, shownAfterS: shown, then, scene, sceneMs: Date.now() - b, camera: await cam(p) };
  });
  await s('fixed places', async () => {
    const views = { street: [[70, 2.2, -4], [62, 1.2, -20]], lawn: [[96, 7, 22], [60, 0, -20]], lake: [[-112, 3.4, 30], [-134, 0, 18]], green: [[-60, 3, -92], [-78, 1, -106]], high: [[150, 90, 120], [20, 0, -20]] };
    for (const [hour, tag] of phone ? [['13:00', 'noon']] : [['13:00', 'noon'], ['22:00', 'night']]) {
      const q = await c.newPage(); watch(q); await q.goto(`${page.page}?shot=1&hour=${hour}&weather=clear`, { waitUntil: 'commit' }); await q.waitForFunction(() => window.__soulsEntity?.camera && /^Live/.test(document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? ''), null, { timeout: 120_000 }).catch(() => {}); await sleep(5000);
      for (const [name, [eye, at]] of Object.entries(views)) { await go(q, eye, at); await sleep(3500); await go(q, eye, at); await sleep(300); await still(`fixed-${tag}-${name}`, q); say(`${size}: ${tag} ${name}`, { frames: await pace(q, 3) }); }
      await q.close();
    }
  });
  await s('God Mode', async () => {
    await p.evaluate(() => localStorage.setItem('sim.dev', 'Ada')); await p.goto(page.page, { waitUntil: 'commit' }); await p.waitForFunction(() => /^Live/.test(document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? ''), null, { timeout: 120_000 }).catch(() => {}); await sleep(5000); await still('signed-in');
    const g = p.locator('[data-god-open], [aria-label^="God mode"]').first(); if (await g.isVisible().catch(() => false)) await press(g); else { await press(p.locator('button.hud-menu')); await sleep(600); await still('menu-signed-in'); await press(p.locator('.hud-menu-row', { hasText: /god/i }).first()); }
    await sleep(3500); await still('god'); const b = await buttons(p), t = await p.locator('dialog[data-god-modal][open]').innerText().catch(() => null);
    const plan = p.locator('dialog[data-god-modal] button, dialog[data-god-modal] [role=tab]', { hasText: /plan/i }).first(); if (await plan.count()) { await press(plan); await sleep(2500); await still('god-plan'); }
    const build = p.locator('dialog[data-god-modal] button', { hasText: /^\s*build/i }).first(); if (await build.count()) { await press(build); await sleep(3000); await still('god-build'); const q = p.locator('[data-build-search]').first(); if (await q.count()) { await q.fill('bench'); await sleep(900); await q.press('Enter'); await sleep(800); await still('god-build-kind'); if (phone) await p.touchscreen.tap(195, 420); else { await p.mouse.move(700, 480); await sleep(700); await still('god-build-preview'); await p.mouse.click(700, 480); } await sleep(3500); await still('god-build-placed'); } }
    return { buttons: b, text: t?.slice(0, 900), plan: await plan.count(), build: await build.count(), after: await p.locator('[data-build-bar]').innerText().catch(() => null) };
  });
  await s('the way home', async () => {
    await p.keyboard.press('Escape'); await p.keyboard.press('Escape'); await sleep(500); const mark = p.locator('a.eden-mark').first(); if (await mark.isVisible().catch(() => false)) await press(mark); else { await press(p.locator('button.hud-menu')); await sleep(600); await press(p.locator('a.hud-menu-worlds').first()); }
    await p.waitForURL((u) => u.pathname === '/', { timeout: 20_000 }); await sleep(3500); await still('home-again'); return { text: await texts(p) };
  });
  say(`${size}: errors on the page`, { count: errors.length, errors: [...new Set(errors)].slice(0, 25) });
  await c.close();
}
for (const size of ['desktop', 'phone']) await step(`the walk, ${size}`, () => walk(size));
on = false; await browser.close().catch(() => {}); await Promise.race([life, sleep(15_000)]);
await Promise.all(Object.values(seats).map((x) => x.stop())); await page.stop(); say('end'); process.exit(0);
