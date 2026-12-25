#!/usr/bin/env node
// Trial, never merged: a visitor's walk through a world, in a real browser on a Linux machine's graphics card. Local throwaway
// worlds, scripted Souls, no thinking. The page is built as a release builds it: it loads the replica of the client its world pins.
//   node tools/look-proof/visit.mjs walk  --world eden|mars|lm [--look off,next]
//   node tools/look-proof/visit.mjs ride  --world camp|bombay [--client <dist>/release.json]
//   node tools/look-proof/visit.mjs crowd [--seconds 300] [--souls 10]
//   node tools/look-proof/visit.mjs first --world eden|mars|lm [--look off,next] [--opens 2]
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

const part = process.argv[2], S = { type: 'string' };
const { values: o } = parseArgs({ args: process.argv.slice(3), options: { world: { ...S, default: 'eden' }, look: { ...S, default: 'off,next' }, client: S, seconds: { ...S, default: '300' }, souls: { ...S, default: '10' }, opens: { ...S, default: '2' }, hour: { ...S, default: '' } } });
if (o.client) process.env.SOUL_CLIENT_RELEASE = resolve(o.client);
const { startOldPage } = await import('../playtest/arena/new-engine/old-page.mjs');
const { exportFacts } = await import('../playtest/arena/new-engine/world.mjs');
const { pairSeat } = await import('../playtest/arena/new-engine/seat.mjs');
const { worldOf } = await import('../launch-video/scene.mjs');
const { browsersPath, resolvePlaywright } = await import('../playtest/lib/platform.mjs');

const T0 = Date.now(), sleep = (ms) => new Promise((r) => setTimeout(r, ms)), say = (...a) => console.log(((Date.now() - T0) / 1000).toFixed(1).padStart(6), ...a);
const out = resolve(process.env.LOOKS_OUT ?? '.local/visit'); mkdirSync(out, { recursive: true });
const facts = { part, ...o, client: o.client ? JSON.parse(readFileSync(o.client, 'utf8')).version : 'pinned', steps: [], opens: [], pages: [] };
const save = () => writeFileSync(join(out, 'figures.json'), JSON.stringify(facts, null, 1));
const step = (name, ok, more = {}) => { facts.steps.push({ name, ok, ...more }); say(ok ? 'ok  ' : 'FAULT', name, JSON.stringify(more).slice(0, 500)); save(); };
const Q = Math.PI / 2, T = 'worlds/templates/', plainUrl = (s) => String(s).replace(/https?:\/\/[^/\s]+/g, '').slice(0, 260);

// ------------------------------------------------------------ a browser place on the line
const { take, idle } = process.env.LOOKS_ROOT ? await import(process.env.LOOKS_ROOT + '/bin/line.mjs') : { take: async () => ({ card: 0, release() {} }), idle: async () => null };
let browser = null, turn = null, world = null; const seats = {};
const shut = async () => { await browser?.close().catch(() => {}); browser = null; try { await turn?.release?.(); } catch { /* gone */ } turn = null; };
async function place(alone = false, most = 460) {
  await shut(); turn = await take({ who: 'R5', run: process.env.LOOKS_RUN, alone, ...(alone ? { limitS: Math.min(900, most) } : {}), say }); process.env.LOOKS_CARD = String(turn.card); facts.cards = [...(facts.cards ?? []), turn.card];
  browsersPath(); browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', '--use-gl=angle', '--use-angle=gl-egl'] });
  const mine = browser, late = setTimeout(() => { if (browser === mine) { say('TIME IS UP in this browser place'); facts.timeUp = true; save(); void shut(); } }, most * 1000); late.unref();
  const p = await browser.newPage(); facts.renderer = await p.evaluate(() => { const gl = document.createElement('canvas').getContext('webgl2'), x = gl?.getExtension('WEBGL_debug_renderer_info'); return x ? gl.getParameter(x.UNMASKED_RENDERER_WEBGL) : null; }); await p.close();
  if (!/NVIDIA/.test(facts.renderer ?? '')) throw new Error(`not on a graphics card: ${facts.renderer}`);
}
/** In the page, from its first moment: each frame's time and the world tick it draws; what was drawn too late is kept with what was being done. */
const REC = () => { const V = window.__visit = { stage: 'opening', gaps: [], stands: [], frames: 0, ms: [], live: false }; let was = performance.now(), tick = null, since = was;
  const f = () => { const t = performance.now(), d = t - was; was = t; V.frames++; if (V.live) V.ms.push(d); if (d > 250) V.gaps.push([V.stage, Math.round(t), Math.round(d)]);
    const n = window.__soulsEntity?.depictedTick; if (n !== tick) { if (V.live && tick !== null && t - since > 1000) V.stands.push([V.stage, Math.round(t), Math.round(t - since)]); tick = n; since = t; } requestAnimationFrame(f); }; requestAnimationFrame(f); };
async function visitor({ size = [1600, 900], tag = '' } = {}) {
  const c = await browser.newContext({ viewport: { width: size[0], height: size[1] }, deviceScaleFactor: 1, locale: 'en-US' }), p = await c.newPage(), r = { tag, errors: [], bad: [], failed: [], asked: 0, replica: [] };
  await p.addInitScript(REC);
  // the look's values go by the live world's id; this local copy of its template is told that id in its page's config, nothing else
  const id = WORLDS[part === 'crowd' ? 'eden' : o.world]?.id; if (id && world) await p.route((u) => u.pathname === `/w/${world.slug}/`, async (q) => { const a = await q.fetch(), t = await a.text(), n = t.replace(/("worldId"\s*:\s*)"[^"]*"/, `$1"${id}"`); r.config = n !== t; await q.fulfill({ response: a, body: n }); });
  p.on('console', (m) => { if (m.type() === 'error') r.errors.push(plainUrl(m.text())); }); p.on('pageerror', (e) => r.errors.push(`pageerror: ${plainUrl(e.stack ?? e)}`));
  p.on('request', (q) => { r.asked++; if (/\/assets\/runtime(-[\w-]+)?\.js/.test(q.url())) r.look = (r.look ?? 0) + 1; if (/replica(_bg)?\.(js|wasm)|\/client\//.test(q.url())) r.replica.push(plainUrl(q.url())); }); p.on('response', (q) => { if (q.status() >= 400) r.bad.push(`${q.status()} ${plainUrl(q.url())}`); }); p.on('requestfailed', (q) => { const w = q.failure()?.errorText ?? ''; r.failed.push(`${w} ${plainUrl(q.url())}`); });
  const count = (a) => Object.entries(a.reduce((m, x) => ({ ...m, [x]: (m[x] ?? 0) + 1 }), {})).map(([k, n]) => (n > 1 ? `${n}x ${k}` : k)).slice(0, 14);
  const end = async () => { const v = await p.evaluate(() => window.__visit).catch(() => null), s = (v?.ms ?? []).sort((a, b) => a - b), q = (k) => +(s[Math.min(s.length - 1, Math.floor(s.length * k))] ?? NaN).toFixed(1);
    const row = { tag, lookId: r.config ?? null, lookFetched: r.look ?? 0, errors: count(r.errors), bad: count(r.bad), failed: count(r.failed), asked: r.asked, replica: [...new Set(r.replica)].slice(0, 4), frameMs: { mid: q(0.5), p95: q(0.95), p99: q(0.99), most: q(1) }, gaps: v?.gaps.slice(0, 40), stands: v?.stands.slice(0, 20) }; facts.pages.push(row); say('PAGE', JSON.stringify(row)); save(); await c.close().catch(() => {}); return row; };
  return { p, r, end, stage: (n) => p.evaluate((n) => { window.__visit.stage = n; }, n).catch(() => {}), shot: async (n) => { const f = `${tag}-${n}.png`; await p.screenshot({ path: join(out, f), timeout: 20_000 }).catch((e) => say('no picture', f, String(e).slice(0, 120))); return f; } };
}
const info = (p) => p.evaluate(() => { const s = window.__soulsEntity, r = s?.renderer?.info; return { calls: r?.render.calls, tris: r?.render.triangles, geometries: r?.memory.geometries, textures: r?.memory.textures, drawn: s?.layer?.drawn?.size }; });
/** Until nothing more is drawn for `still` ms: when the last change was, from `from`. */
async function settle(p, ms, still = 3000, from = Date.now()) { const t = Date.now(); let was = '', since = t, i = {}; while (Date.now() - t < ms) { i = await info(p).catch(() => ({})); const now = `${i.drawn} ${i.geometries} ${i.textures}`; if (now !== was) { was = now; since = Date.now(); } if (Date.now() - since > still && i.geometries) break; await sleep(120); } return { wholeMs: since - from, stood: Date.now() - since > still, ...i }; }
async function live(p, ms = 90_000) { const ok = await p.waitForFunction(() => /^Live/.test(document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? '') && !!window.__soulsEntity?.camera, null, { timeout: ms, polling: 50 }).then(() => true, () => false); await p.evaluate(() => { window.__visit.live = true; }).catch(() => {}); return ok; }
const marks = (p) => p.evaluate(() => Object.fromEntries(performance.getEntriesByType('mark').filter((m) => m.name.startsWith('sim:')).map((m) => [m.name.slice(4), Math.round(m.startTime)])));
/** The person's own camera, then to a spot. */
async function free(p) { const b = p.locator('button.camera-main'); if (await p.locator('.viewer-camera-chip').getAttribute('data-camera').catch(() => '') === 'broadcast') await b.click({ timeout: 5000 }).catch(() => {}); await sleep(200); }
const go = (p, eye, at) => p.evaluate(([eye, at]) => { const s = window.__soulsEntity, c = s.camera; s.controls.target.set(...at); c.position.set(...eye); c.lookAt(...at); c.updateMatrixWorld(); s.controls.update?.(); }, [eye, at]);
const screen = (p, at) => p.evaluate((at) => { const c = window.__soulsEntity.camera, v = new c.position.constructor(...at).project(c), r = document.querySelector('canvas').getBoundingClientRect(); return { x: r.left + (v.x + 1) / 2 * r.width, y: r.top + (1 - v.y) / 2 * r.height, front: v.z < 1 }; }, at);
const souls = (p) => p.evaluate(() => (window.__soulsEntity?.residents?.() ?? []).map((r) => ({ id: r.id, body: r.body, p: [...r.p] })));
const eyePos = (p) => p.evaluate(() => window.__soulsEntity.camera.position.toArray());
async function shown(p, sel, ms = 4000) { return p.locator(sel).first().waitFor({ state: 'visible', timeout: ms }).then(() => true, () => false); }
async function signIn(p) { p.once('dialog', (d) => void d.accept('Ada')); await p.locator('button.account-sign-in').first().click({ timeout: 8000 }); return shown(p, 'summary.account-avatar', 15_000); }
const OFF = [[3, 2, 3.2], [-3, 2, 3.2], [3, 2, -3.2], [-3, 2, -3.2], [0.5, 4, 2]];
/** The camera goes beside `at` and the thing there is clicked, from another side when something is in the way. */
async function clickAt(p, at, up, want, how = OFF) { for (const [i, d] of how.entries()) { await go(p, [at[0] + d[0], at[1] + d[1], at[2] + d[2]], [at[0], at[1] + up, at[2]]); await sleep(1200); const s = await screen(p, [at[0], at[1] + up, at[2]]); await p.mouse.move(s.x - 30, s.y - 10); await p.mouse.move(s.x, s.y, { steps: 4 }); await sleep(250); await p.mouse.click(s.x, s.y); if (await shown(p, want, 1800)) return { side: i, text: (await p.locator(want).first().innerText().catch(() => '')).replace(/\s+/g, ' ').slice(0, 160) }; } return null; }

// ------------------------------------------------------------ worlds
const WORLDS = { eden: { id: 'eden-2026-1', template: `${T}eden-2026.json`, thing: /^cafe-terrace-\d|dining-chair|fire-bench/, sign: /signpost|notices|notice-board/ }, mars: { id: 'mars-2027-1', template: `${T}mars-two.json`, thing: /field-chair|folding-chair|dj-table/, sign: /sign|banner|board|poster/ }, lm: { id: 'verdelis-eden-1', template: `${T}littlemartians-two.json`, thing: /chair|table|crate|lamp|pot|tank/, sign: /sign|board|screen|panel/ } };
let things = [];
async function startWorld(opts) {
  const t = Date.now(); world = await startOldPage({ dir: join(out, 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 580_000, log: (l) => say('world:', plainUrl(l).slice(0, 160)), ...opts });
  things = JSON.parse(readFileSync(world.world.facts, 'utf8')).things.map((x) => ({ name: x.name, def: x.def, at: (x.world ?? x.pose).slice(0, 3).map((v) => v / 1000) }));
  facts.worldReadyS = Math.round((Date.now() - t) / 1000); facts.things = things.length; say('world ready', facts.worldReadyS, 's,', things.length, 'things'); save();
}
async function soul(label, at = null) {
  const s = seats[label] = await pairSeat({ world: world.world, dir: join(process.env.TMPDIR ?? join(out, 'world'), 's'), pkg: join(out, 'world/client'), label: label.toLowerCase(), name: label }); await s.cli('profile', 'name', label).catch(() => {});
  const j = await s.join(); s.body = j.body; if (!j.body) throw new Error(`${label} is not in the world: ${plainUrl(JSON.stringify(j)).slice(0, 1500)}`);
  if (at) await s.cli('walk', at.map((v) => v.toFixed(1)).join(','), '--wait').catch(() => {}); return s;
}
const did = (a) => (a?.ok === true ? 'ok' : `${a?.code ?? a?.reason ?? a?.phase ?? 'no'}: ${String(a?.detail ?? a?.message ?? a?.say ?? a?.raw ?? '').slice(0, 180)}`);
async function act(who, ...w) { const t = Date.now(), a = await seats[who].cli(...w).catch((e) => ({ ok: false, message: String(e) })); say(`${who}> ${w.join(' ')} -> ${did(a)} (${Date.now() - t} ms)`); (facts.acts ??= []).push([who, w.join(' '), did(a)]); return a; }
/** A step that fails says so and the walk goes on. */
async function attempt(name, v, f) { await v.stage(name); try { const r = await f(); if (r !== undefined) step(`${v.r.tag} ${name}`, !!r.ok, r); } catch (e) { step(`${v.r.tag} ${name}`, false, { why: String(e.message ?? e).split('\n')[0].slice(0, 260), shot: await v.shot(`${name.replace(/\W+/g, '-')}-fault`) }); } }

// ------------------------------------------------------------ 1: the walk
async function walkOnce(look) {
  const W = WORLDS[o.world], v = await visitor({ tag: `${o.world}-${look}` }), { p } = v, q = `?hour=16:00&weather=clear${look === 'next' ? '&look=next' : ''}`; let start = null;
  await attempt('home', v, async () => { const r = await p.goto(`${world.base}/`, { waitUntil: 'load', timeout: 40_000 }); await sleep(2500); const card = p.locator(`a[data-world="${world.slug}"]`).first(); await card.waitFor({ timeout: 10_000 }); await card.scrollIntoViewIfNeeded(); return { ok: r.status() === 200, shot: await v.shot('1-home') }; });
  if (look === 'off') await attempt('home to world', v, async () => { const t = Date.now(); await p.locator(`a[data-world="${world.slug}"]`).first().click(); const ok = await live(p); return { ok, liveMs: Date.now() - t, shot: await v.shot('2-from-home') }; });
  await attempt('world opens', v, async () => { const t = Date.now(); await p.goto(`${world.page}${q}`, { waitUntil: 'commit' });
    await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 90_000, polling: 50 }); const card = Date.now() - t; const ok = await live(p); await v.shot('2-as-it-opens'); const s = await settle(p, 60_000, 3000, t); await v.shot('3-stands'); return { ok, cardGoneMs: card, ...s, marks: await marks(p) }; });
  await attempt('camera', v, async () => { await free(p); start = await eyePos(p); await p.locator('canvas').first().focus().catch(() => {}); for (const [k, ms] of [['KeyW', 2500], ['KeyD', 1200], ['ArrowRight', 1200], ['KeyE', 700], ['KeyS', 900]]) { await p.keyboard.down(k); await sleep(ms); await p.keyboard.up(k); }
    const a = await eyePos(p); await p.mouse.move(800, 450); await p.mouse.down(); await p.mouse.move(1050, 500, { steps: 25 }); await p.mouse.up(); const b = await eyePos(p); for (let i = 0; i < 6; i++) { await p.mouse.wheel(0, -240); await sleep(120); } await sleep(900); const c = await eyePos(p), d = (x, y) => +Math.hypot(...x.map((n, i) => n - y[i])).toFixed(1);
    return { ok: d(start, a) > 1 && d(a, b) > 0.2 && d(b, c) > 0.2, keysMoved: d(start, a), dragMoved: d(a, b), wheelMoved: d(b, c), shot: await v.shot('4-walked') }; });
  await attempt('click a Soul', v, async () => { const s = (await souls(p)).find((r) => r.p); if (!s) throw new Error('no Soul is drawn'); const r = await clickAt(p, s.p, 1.1, 'article.soul-card', [[2.2, 1.6, 2.6], ...OFF]); const f = await v.shot('5-soul-card'); await p.keyboard.press('Escape'); await p.locator('#soul-panel button[aria-label*="lose" i], article.soul-card button[aria-label*="lose" i]').first().click({ timeout: 1500 }).catch(() => {}); return { ok: !!r, ...r, at: s.p.map((x) => +x.toFixed(2)), shot: f }; });
  const near = (re) => { const m = things.filter((t) => re.test(t.name ?? '')).sort((a, b) => Math.hypot(a.at[0], a.at[2]) - Math.hypot(b.at[0], b.at[2])); return m; };
  for (const [name, re, n] of [['click a thing', W.thing, 6], ['click a sign', W.sign, 7]]) await attempt(name, v, async () => { const all = near(re).slice(0, 2); if (!all.length) { say('none of', String(re), 'in this world'); return undefined; } await free(p); for (const t of all) { const r = await clickAt(p, t.at, name.endsWith('sign') ? 1.4 : 0.5, '.world-object-info, .world-place-card', OFF.slice(0, 3)); if (r) return { ok: true, thing: t.name, ...r, shot: await v.shot(`${n}-${name.split(' ').at(-1)}`) }; } return { ok: false, tried: all.map((t) => t.name), shot: await v.shot(`${n}-${name.split(' ').at(-1)}-nothing`) }; });
  await attempt('sign in', v, async () => ({ ok: await signIn(p), shot: await v.shot('8-signed-in') }));
  const god = async () => { if (await p.locator('dialog[data-god-modal][open]').count()) return void await p.locator('dialog[data-god-modal][open] [data-god-tools]').waitFor({ timeout: 12_000 }); await p.locator('[data-god-open], [aria-label^="God mode"]').first().click({ timeout: 10_000 }); await p.locator('dialog[data-god-modal][open] [data-god-tools]').waitFor({ timeout: 12_000 }); };
  const shutGod = async () => { for (let i = 0; i < 4 && await p.locator('dialog[data-god-modal][open]').count(); i++) { await p.keyboard.press('Escape'); await sleep(500); } };
  await attempt('god mode', v, async () => { await sleep(2500); const byItself = await p.locator('dialog[data-god-modal][open]').count() > 0; await god(); await sleep(1200); const f = await v.shot('9-god-mode'), tools = await p.locator('[data-god-tools] button').allInnerTexts(); await shutGod(); await god(); await shutGod(); return { ok: tools.length > 4, byItself, tools: tools.map((t) => t.trim()), shot: f }; });
  const note = async (since) => { for (let i = 0; i < 60; i++) { const n = p.locator('[data-build-note]').first(); if (await n.count()) { const t = await n.innerText().catch(() => ''); if (t && t !== since) return { kind: await n.getAttribute('data-build-note').catch(() => ''), text: t }; } await sleep(200); } return { kind: 'none', text: '' }; };
  await attempt('place, move, turn', v, async () => { const s0 = (await souls(p)).find((x) => x.p)?.p ?? [0, 0, 0], at = [s0[0] + 3, s0[1], s0[2] + 4]; await shutGod(); await free(p); await go(p, [at[0], at[1] + 5, at[2] + 8], at); await god(); await p.locator('[data-build-open="place"]').click(); await p.locator('[data-build-search]').waitFor({ timeout: 8000 }); await p.locator('[data-build-search]').fill('bench'); await sleep(1500); const pick = p.locator('[data-build-pick]').first(), kind = await pick.getAttribute('data-build-pick'); await pick.click();
    const c = await p.evaluate(() => { const r = document.querySelector('canvas').getBoundingClientRect(); return [r.left + r.width * 0.5, r.top + r.height * 0.55]; }); const t = Date.now(); await p.mouse.click(...c); const n1 = await note(''), placedMs = Date.now() - t; await sleep(1500); const f1 = await v.shot('10-placed');
    await p.locator('[data-build-mode="select"]').click(); await sleep(400); if (!await p.locator('[data-build-selected]').count()) await p.mouse.click(...c); await sleep(400); await p.locator('[data-build-mode="select"]').evaluate((b) => b.blur()); await p.keyboard.press('ArrowRight'); const n2 = await note(n1.text); await p.locator('[data-build-turn="left"]').click({ timeout: 4000 }); const n3 = await note(n2.text); await sleep(900); const f2 = await v.shot('11-moved');
    await p.locator('[data-build-close]').click().catch(() => {}); return { ok: [n1, n2, n3].every((n) => n.kind === 'done'), pick: kind, placedMs, notes: [n1.text, n2.text, n3.text], shots: [f1, f2] }; });
  await attempt('undo three times', v, async () => { const said = []; for (let i = 0; i < 3; i++) { if (!await p.locator('dialog[data-god-modal][open]').count()) await god(); const b = p.locator('[data-undo]').first(); await p.waitForFunction(() => { const b = document.querySelector('[data-undo]'); return b && !b.disabled; }, null, { timeout: 8000 }); await b.click(); await sleep(1500); said.push((await p.locator('.gm-note').first().innerText().catch(() => '')).slice(0, 120)); } await shutGod(); await sleep(800); return { ok: said.every((t) => t && !/not|cannot|refus/i.test(t)), said, shot: await v.shot('12-undone') }; });
  await attempt('time panel', v, async () => { await p.locator('button.time-pill').click({ timeout: 6000 }); const t = p.locator('[data-time-panel]'); await t.waitFor({ timeout: 5000 }); await sleep(500); const f1 = await v.shot('13-time-panel'), clock = () => p.locator('.time-panel-clock').first().innerText().catch(() => ''), c0 = await clock(); await t.getByRole('button', { name: 'Back 1 min' }).click();
    const back = await p.locator('[data-time-panel="recorded"]').waitFor({ timeout: 20_000 }).then(() => true, () => false); await sleep(4000); const c1 = await clock(), f2 = await v.shot('14-a-minute-back'); await t.getByRole('button', { name: 'Return to live' }).click({ timeout: 8000 }); const line = t.locator('.time-line'); let earlier = null; if (await line.count()) { const b = await line.boundingBox(); await p.mouse.click(b.x + b.width * 0.55, b.y + b.height / 2); await sleep(4000); earlier = await clock(); await v.shot('14b-timeline'); await t.getByRole('button', { name: 'Return to live' }).click({ timeout: 8000 }).catch(() => {}); } const now = await p.waitForFunction(() => /^Live/.test(document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? ''), null, { timeout: 20_000 }).then(() => true, () => false); await p.keyboard.press('Escape'); return { ok: back && now && c0 !== c1, clocks: [c0, c1, earlier], back, liveAgain: now, shots: [f1, f2] }; });
  let last = null; await attempt('back home', v, async () => { last = await p.evaluate(() => window.__visit); const a = p.locator('a[href="/"], a[aria-label*="home" i], a[title*="worlds" i]').first(); await a.click({ timeout: 6000 }); await p.waitForURL((u) => u.pathname === '/', { timeout: 15_000 }); const ok = await shown(p, `a[data-world="${world.slug}"]`, 10_000); return { ok, shot: await v.shot('15-home-again') }; });
  if (last) { const s = last.ms.sort((a, b) => a - b), q2 = (k) => +(s[Math.floor(s.length * k)] ?? NaN).toFixed(1); facts.inWorld = { ...(facts.inWorld ?? {}), [look]: { frames: s.length, mid: q2(0.5), p95: q2(0.95), p99: q2(0.99), gaps: last.gaps, stands: last.stands } }; say('IN THE WORLD', look, JSON.stringify(facts.inWorld[look]).slice(0, 1500)); }
  await v.end();
}
async function walk() { await startWorld({ template: WORLDS[o.world].template }); const s = await soul('Bo'); await act('Bo', 'look'); void s; for (const l of o.look.split(',')) { await place(); await walkOnce(l).catch((e) => step(`walk ${l}`, false, { why: String(e.stack ?? e).slice(0, 500) })); await shut(); } }

// ------------------------------------------------------------ 2: what moves
const pl = (def, name, p, r = 0, more = {}) => ({ op: 'place', def, name, p, r: +r.toFixed(4), ...more }), row = (def, entry) => ({ def, entry, forms: 'own' });
/** Pictures of what goes on around a body, from beside it, one after another; and how far it was drawn to go, frame by frame. */
async function track(v, id, name, { ms = 12_000, off = [5, 2.6, 6], shots = 3, up = 0.8 } = {}) {
  await v.stage(name); await v.p.evaluate(([id, off, up]) => { const X = window.__track = { on: true, rows: [] }; const f = () => { if (!X.on) return; const n = [...(window.__soulsV2?.souls?.values?.() ?? [])].find((x) => x.name === id)?.id, r = window.__soulsEntity.residents().find((x) => x.id === n); if (r?.p) { X.rows.push([performance.now(), ...r.p]); const s = window.__soulsEntity, a = [r.p[0], r.p[1] + up, r.p[2]]; s.controls.target.set(...a); s.camera.position.set(r.p[0] + off[0], r.p[1] + off[1], r.p[2] + off[2]); s.camera.lookAt(...a); s.controls.update?.(); } requestAnimationFrame(f); }; f(); }, [id, off, up]);
  const files = []; for (let i = 0; i < shots; i++) { await sleep(ms / shots); files.push(await v.shot(`${name}-${i + 1}`)); }
  const rows = await v.p.evaluate(() => { window.__track.on = false; return window.__track.rows; }); let way = 0, most = 0, back = 0; for (let i = 1; i < rows.length; i++) { const d = Math.hypot(rows[i][1] - rows[i - 1][1], rows[i][3] - rows[i - 1][3]); way += d; if (d > most) most = d; if (i > 1) { const a = [rows[i][1] - rows[i - 1][1], rows[i][3] - rows[i - 1][3]], b = [rows[i - 1][1] - rows[i - 2][1], rows[i - 1][3] - rows[i - 2][3]]; if (a[0] * b[0] + a[1] * b[1] < -1e-4) back++; } }
  return { drawn: rows.length, metres: +way.toFixed(1), mostInAFrame: +most.toFixed(2), turnedBack: back, height: rows.length ? [Math.min(...rows.map((r) => r[2])), Math.max(...rows.map((r) => r[2]))].map((x) => +x.toFixed(2)) : null, shots: files };
}
const idOf = async (who, words, re) => ((await seats[who].cli('find', ...words.split(' '))).found ?? []).find((r) => re.test(`${r.kind} ${r.name}`))?.id;
async function ride() {
  const old = !o.client, tag = `${o.world}-${old ? 'client-now' : 'client-next'}`;
  if (o.world === 'camp') {
    const t = JSON.parse(readFileSync(`${T}mars-camp.json`, 'utf8')); for (const b of t.batches) for (const x of b.ops ?? []) { if (x.name === 'desert-scatter-2') x.shape = { area: [[-90, 66], [0, 66], [20, 90], [-90, 90]] }; if (x.name === 'desert-scatter-4') x.shape = { area: [[34, -32], [90, -32], [90, 30], [34, 30]] }; }
    mkdirSync(join(out, 'world'), { recursive: true }); const file = join(out, 'world/template.json'); writeFileSync(file, JSON.stringify(t));
    const add = [{ op: 'place', def: 'core/railway@1', name: 'camp-railway', shape: { path: [[-95, 60], [0, 60], [50, 85], [115, 85]] } }, pl('core/locomotive@2', 'camp-engine', [-37, 60], Q), pl('core/rail-wagon@2', 'camp-wagon-1', [-43.345, 60], Q), pl('core/rail-wagon@2', 'camp-wagon-2', [-47.685, 60], Q), pl('core/tram-stop@1', 'camp-halt', [-45, 56.8], Q), pl('core/tram-stop@1', 'hill-halt', [90, 81.8], Q), pl('core/bicycle@1', 'camp-bicycle', [-8, 50], Q)];
    const w = worldOf({ template: file, map: 'content/worlds/mars/map.json', add, rows: [row('core/tram-stop@1', 'eden:tram_stop'), row('core/locomotive@2', 'eden:locomotive'), row('core/rail-wagon@2', 'eden:rail_wagon'), row('core/bicycle@1', 'eden:bicycle')] }, join(out, 'world/of')), f = JSON.parse(readFileSync(w.facts, 'utf8'));
    f.kinds.push({ ref: 'eden-bugbot@1', hash: Buffer.from('eden:bugbot').toString('hex').padEnd(64, '0').slice(0, 64), name: 'eden:bugbot', form: 'point' }); for (const [k, x, z] of [[1, -10.7, 46.4], [2, -9.1, 45.5]]) { const pose = [x * 1000, 0, z * 1000, 0].map(Math.round); f.things.push({ id: `e_roam${k}`, def: 'eden-bugbot@1', ref: 'eden-bugbot@1', parent: null, pose, world: pose, scale_ppm: 1_000_000, name: `bugbot ${k}`, slots: [] }); } writeFileSync(w.facts, JSON.stringify(f));
    await startWorld({ template: file, add, facts: w.facts });
    const [ada, bo] = [await soul('Ada', [-45, 57.9]), await soul('Bo', [-8, 48.2])]; const bike = await idOf('Bo', 'bicycle', /bicycle/), wagon = await idOf('Ada', 'wagon', /wagon/); facts.found = { bike, wagon }; await act('Bo', 'act', `ride:${bike}`, '--wait');
    await place(); const v = await visitor({ tag }), { p } = v; await p.goto(`${world.page}?hour=16:00&weather=clear`); step(`${tag} opens`, await live(p)); await settle(p, 40_000); await free(p); await v.shot('0-opens');
    await attempt('bugbots', v, async () => { await go(p, [-8.2, 1.3, 48.6], [-9.9, 0.15, 45.9]); await sleep(2000); const read = () => p.evaluate(() => { let q = [...(window.__soulsEntity?.layer?.drawn?.values?.() ?? [])][0]?.obj; while (q?.parent) q = q.parent; const g = q?.getObjectByName('moved-bodies'); return (g?.children ?? []).map((d) => { const m = d.children.find((x) => x.name === 'bugbot') ?? d.children[0]; return { id: d.id, look: m?.name, p: m?.position.toArray() }; }); }), a = await read(), f = [await v.shot('1-bugbots')]; for (let i = 2; i < 5; i++) { await sleep(3500); f.push(await v.shot(`${i}-bugbots`)); } const b = await read(), way = b.map((x) => { const y = a.find((z) => z.id === x.id); return y?.p && x.p ? +Math.hypot(x.p[0] - y.p[0], x.p[2] - y.p[2]).toFixed(2) : null; }); return { ok: old ? true : a.some((x) => x.look === 'bugbot') && way.some((m) => m > 0.05), bodies: a.map((x) => x.look), moved: way, shots: f }; });
    await attempt('bicycle', v, async () => { const go1 = act('Bo', 'act', `carrier:steer:${bike}`, 'x=20', 'z=48', '--wait'); await sleep(1200); const r = await track(v, 'Bo', 'bicycle', { ms: 7000, off: [3.2, 1.6, 4] }), a = await go1; return { ok: (a.ok === true && (old || r.metres > 8)), answer: did(a), ...r }; });
    await attempt('train', v, async () => { let on = null; for (let i = 0; i < 80 && on?.ok !== true; i++) { on = await seats.Ada.cli('act', `board:${wagon}`, '--wait').catch(() => null); if (on?.ok !== true) await sleep(2500); } say('Ada gets on', did(on)); for (let i = 0; i < 30; i++) { if (/under way|aboard/.test(JSON.stringify(await seats.Ada.cli('look').catch(() => '')))) break; await sleep(1000); } await sleep(3000); const r = await track(v, 'Ada', 'train', { ms: 24_000, off: [9, 4.5, 12], shots: 5 }); return { ok: on?.ok === true && (old || r.metres > 8), answer: did(on), ...r }; });
    await v.end();
  } else {
    const L = await import('../worlds/bombay-beach/layout.mjs'), along = (a, b, m) => { const l = Math.hypot(b[0] - a[0], b[1] - a[1]); return [a[0] + (b[0] - a[0]) * m / l, a[1] + (b[1] - a[1]) * m / l].map((x) => +x.toFixed(2)); }, lane = L.right(L.CAR_WAY.map(([x, z]) => [x, z]), 1.75), START = along(lane[0], lane[1], 14), yaw = Math.atan2(lane[1][0] - lane[0][0], lane[1][1] - lane[0][1]);
    const w = { template: `${T}mars-bombay-beach.json`, map: 'content/worlds/mars/map.json', rows: [row('core/open-car@1', 'eden:open_car')], add: [pl('core/open-car@1', 'camp-car', START, yaw)] }; mkdirSync(join(out, 'world'), { recursive: true }); const { add, facts: f } = worldOf(w, join(out, 'world/of')); await startWorld({ template: w.template, add, facts: f });
    await Promise.all([soul('Ada', [START[0] - 2.8, START[1]]), soul('Bo', [START[0] + 2.6, START[1] - 0.6]), soul('Cy', [START[0] - 2.6, START[1] + 1.6])]); const car = await idOf('Ada', 'car', /open.car/); facts.found = { car };
    await place(); const v = await visitor({ tag }), { p } = v; await p.goto(`${world.page}?hour=16:00&weather=clear`); step(`${tag} opens`, await live(p)); await settle(p, 40_000); await free(p);
    await attempt('three get in', v, async () => { const a = [await act('Ada', 'act', `ride:${car}`, '--wait'), await act('Bo', 'act', `board:${car}`, '--wait'), await act('Cy', 'act', `board:${car}`, '--wait')]; await sleep(1500); await go(p, [START[0] + 5, 2.6, START[1] + 5], [START[0], 0.8, START[1]]); await sleep(1500); return { ok: a.every((x) => x.ok === true), shot: await v.shot('1-in-the-car') }; });
    await attempt('car goes', v, async () => { const inn = old ? await act('Ada', 'act', `carrier:steer:${car}`, ...along(lane[0], lane[1], 150).map((n, i) => `${'xz'[i]}=${n}`)) : await act('Ada', 'act', 'drive:the inn'); await sleep(5000); const r = await track(v, 'Ada', 'car', { ms: 24_000, off: [7, 3.4, 8], shots: 5 }); return { ok: inn.ok !== false && (old || r.metres > 20), answer: did(inn), ...r }; });
    await attempt('they get out', v, async () => { await act('Bo', 'act', `carrier:stop:${car}`, '--wait'); await seats.Ada.cli('stop').catch(() => {}); let out1 = null; for (let i = 0; i < 30 && out1?.ok !== true; i++) { await sleep(2000); out1 = await seats.Bo.cli('act', 'rise', '--wait').catch(() => null); } const out2 = await act('Cy', 'act', 'rise', '--wait'); await sleep(2500); const s = await souls(p); const at = s[0]?.p ?? [0, 0, 0]; await go(p, [at[0] + 6, at[1] + 3, at[2] + 7], [at[0], at[1] + 0.8, at[2]]); await sleep(1500); return { ok: out1?.ok === true && out2?.ok === true, answers: [did(out1), did(out2)], at: s.map((x) => x.p.map((n) => +n.toFixed(2))), shot: await v.shot('7-out-of-the-car') }; });
    await v.end();
  }
  await shut();
}

// ------------------------------------------------------------ 3: ten Souls, two viewers
async function crowd() {
  await startWorld({ template: WORLDS.eden.template }); const N = Number(o.souls), names = ['Ada', 'Bo', 'Cy', 'Dee', 'Eli', 'Fay', 'Gus', 'Hal', 'Ivo', 'Jo', 'Kit', 'Lou'].slice(0, N); for (const n of names) await soul(n); say(N, 'Souls joined');
  let going = true; const pick = (a) => a[Math.floor(Math.random() * a.length)], tally = {}, spots = [[0, 20], [24, -6], [53, 4], [66, 5], [92, 20], [-20, 8], [10, -20], [14, 18], [40, 0], [-30, 118]];
  const mind = async (n) => { while (going) { const w = pick([['walk', pick(spots).map((x) => (x + Math.random() * 4 - 2).toFixed(1)).join(','), '--wait'], ['walk', pick(spots).join(','), '--wait'], ['act', 'sit:bench', '--wait'], ['act', 'sit:chair', '--wait'], ['act', 'dance', 'for=10s', '--wait'], ['act', 'wave', '--wait'], ['say', pick(['Good morning.', 'What a street.', 'Shall we sit?'])], ['act', 'rise', '--wait']]), a = await seats[n].cli(...w).catch((e) => ({ ok: false, code: `threw ${String(e).slice(0, 60)}` })), k = `${w.slice(0, w[0] === 'act' ? 2 : 1).join(' ')}: ${a?.ok === true ? 'ok' : a?.code ?? a?.reason ?? a?.phase ?? 'other'}`; tally[k] = (tally[k] ?? 0) + 1; await sleep(500 + Math.random() * 1500); } };
  const minds = names.map(mind); await place(); const seconds = Number(o.seconds), v = await visitor({ tag: 'crowd-a' }), b = await visitor({ tag: 'crowd-b', size: [1280, 800] });
  await v.p.goto(`${world.page}?hour=16:00&weather=clear`); await b.p.goto(`${world.page}?hour=16:00&weather=clear&look=next`); step('both open', (await live(v.p)) && (await live(b.p))); await free(b.p); await go(b.p, [40, 14, 34], [40, 1, 4]); await v.stage('crowd'); await b.stage('crowd');
  const odd = new Map(), last = new Map(), seen = []; for (const end = Date.now() + seconds * 1000, t0 = Date.now(); Date.now() < end && browser;) { const s = await souls(v.p).catch(() => []); for (const x of s) { if (!x.p) continue; const w = last.get(x.id), high = x.p[1] > 0.35 || x.p[1] < -0.35; last.set(x.id, x.p); if (high) { const q = odd.get(x.id) ?? { n: 0, y: x.p[1], at: x.p }; q.n++; q.at = x.p; odd.set(x.id, q); if (q.n === 5) { await go(b.p, [x.p[0] + 4, x.p[1] + 2, x.p[2] + 4], x.p); await sleep(1500); q.shot = await b.shot(`height-${odd.size}`); } } void w; } const m = Math.floor((Date.now() - t0) / 60_000); if (seen.length <= m) { seen.push(await v.shot(`minute-${m}`)); await b.shot(`minute-${m}`); } await sleep(1000); }
  going = false; step('five minutes', true, { odd: [...odd].map(([, q]) => q).slice(0, 12), tally }); 
  let i = 0; for (const s of (await souls(v.p).catch(() => [])).slice(0, N)) { if (!browser) break; await go(b.p, [s.p[0] + 3, s.p[1] + 2.2, s.p[2] + 3.4], [s.p[0], s.p[1] + 0.9, s.p[2]]); await sleep(900); await b.shot(`end-${++i}`); }
  await v.end(); await b.end(); await shut(); await Promise.race([Promise.all(minds), sleep(15_000)]);
}

// ------------------------------------------------------------ 4: first visits, alone on a card
async function first() {
  await startWorld({ template: WORLDS[o.world].template }); await soul('Bo'); await place(true, 235);
  for (let i = 0; i < Number(o.opens); i++) for (const look of i % 2 ? o.look.split(',').reverse() : o.look.split(',')) { const v = await visitor({ tag: `${o.world}-${look}-first${i + 1}`, size: [1920, 1080] }), { p } = v, free0 = await idle(2000), t = Date.now(); await p.goto(`${world.page}?hour=16:00&weather=clear${look === 'next' ? '&look=next' : ''}`, { waitUntil: 'commit' });
    const card = await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 90_000, polling: 50 }).then(() => Date.now() - t, () => null); await v.shot('card-gone'); await live(p); const s = await settle(p, 60_000, 4000, t); await v.shot('stands'); const r = { look, n: i + 1, cardGoneMs: card, ...s, marks: await marks(p), load: +loadavg()[0].toFixed(1), idleBefore: free0 && +free0.toFixed(2) }; facts.opens.push(r); say('OPEN', JSON.stringify(r)); save(); await v.end(); }
  await shut();
}

let code = 0; const down = async () => { await shut(); for (const s of Object.values(seats)) await s.stop().catch(() => {}); await world?.stop().catch((e) => say('stop', String(e))); };
for (const s of ['SIGTERM', 'SIGINT']) process.on(s, async () => { await down(); process.exit(143); });
try { facts.commit = execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim(); } catch { /* an archive */ }
try { await ({ walk, ride, crowd, first })[part](); } catch (e) { say('FAILED', plainUrl(String(e.stack ?? e)).slice(0, 1500)); facts.failed = plainUrl(e).slice(0, 500); code = 1; } finally { save(); await down(); say('everything down'); }
process.exit(code);
