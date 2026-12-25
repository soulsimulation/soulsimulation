#!/usr/bin/env node
// A visitor's walk through the released worlds, live page beside this build, at four hours, as a computer and as a phone (#10238):
//   node tools/look-proof/visit.mjs --world eden --form computer --hours 12:00,17:10 --out <folder> [--survey]
// Ordinary pages at the real addresses, nobody signed in. Pictures to look at, and for each place how much the picture flickers while
// nothing moves. No frame times: they come from a machine with a visitor's own screen. Exit 4: a picture of this build was taken without
// the look, or with it where none belongs; exit 3: the time ran out.
import { mkdirSync, writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { browsersPath, resolvePlaywright } from '../playtest/lib/platform.mjs';
import { serveBuild } from './serve.mjs';
import { WALKS } from './visit-places.mjs';

const { values: o } = parseArgs({ options: { world: { type: 'string' }, form: { type: 'string', default: 'computer' }, hours: { type: 'string', default: '12:00,17:10,18:15,22:30' }, arms: { type: 'string', default: 'live,here' }, out: { type: 'string' }, limit: { type: 'string', default: '460' }, survey: { type: 'boolean', default: false }, once: { type: 'boolean', default: false } /* one load an hour and page: the arrival first, then every place in the same page */,
  address: { type: 'string' } /* another address for the same walk: a world of one's own */,
  keep: { type: 'string' } /* save there all that the live pages load */, kept: { type: 'string' } /* both arms from there: no live world is opened */ } });
const here = (p) => fileURLToPath(new URL(p, import.meta.url)), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a.map((x) => typeof x === 'string' ? x : JSON.stringify(x))), out = resolve(o.out), phone = o.form === 'phone'; mkdirSync(out, { recursive: true });
browsersPath(); const { chromium } = resolvePlaywright(); let browser = null;
const stop = setTimeout(async () => { say('time is up'); await browser?.close().catch(() => {}); process.exit(3); }, Number(o.limit) * 1000);
const FORMS = { computer: { viewport: { width: 1600, height: 900 }, deviceScaleFactor: 1 }, phone: { viewport: { width: 390, height: 844 }, screen: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true, userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1' } };
/** Twelve pictures one after the other, small: the share of the picture that changes by more than 12 of 255 from one to the next and back;
 *  over 1 %, the two that differ most come along to be looked at. */
const flicker = () => new Promise((res) => {
  const from = window.__soulsEntity.renderer.domElement, c = document.createElement('canvas'); c.width = 480; c.height = Math.round(480 * from.height / from.width); const g = c.getContext('2d', { willReadFrequently: true }), all = [], whole = [];
  const tick = () => { g.drawImage(from, 0, 0, c.width, c.height); const image = g.getImageData(0, 0, c.width, c.height), d = image.data, l = new Uint8Array(c.width * c.height); for (let i = 0; i < l.length; i++) l[i] = d[i * 4] * 0.3 + d[i * 4 + 1] * 0.59 + d[i * 4 + 2] * 0.11; all.push(l); whole.push(image); if (all.length < 12) return requestAnimationFrame(tick);
    let hot = 0, most = 0, where = null; for (let i = 0; i < all[0].length; i++) { let turns = 0, was = 0; for (let k = 1; k < all.length; k++) { const s = all[k][i] - all[k - 1][i]; if (Math.abs(s) > 12) { if (was && Math.sign(s) !== was) turns++; was = Math.sign(s); } } if (turns >= 2) { hot++; if (turns > most) { most = turns; where = [i % c.width / c.width, Math.floor(i / c.width) / c.height].map((v) => +v.toFixed(2)); } } }
    const share = +(100 * hot / all[0].length).toFixed(3); let pair = null;
    if (share > 1) { let far = -1, at = 1; for (let k = 1; k < all.length; k++) { let sum = 0; for (let i = 0; i < all[0].length; i++) sum += Math.abs(all[k][i] - all[k - 1][i]); if (sum > far) { far = sum; at = k; } } pair = [at - 1, at].map((k) => { g.putImageData(whole[k], 0, 0); return c.toDataURL('image/jpeg', 0.9); }); }
    res({ share, pair, where, dark: +(all[11].reduce((a, b) => a + b, 0) / all[11].length).toFixed(1) }); };
  requestAnimationFrame(tick); });
/** Has all of this view come? No model on its way, by the page's own word, nothing left to build near the camera, and no new file for 1.5 s. */
const loaded = () => { const now = performance.now(), n = performance.getEntriesByType('resource').filter((x) => !x.name.includes('/s/w/')).length /* not the world's own stream */, l = window.__soulsEntity.layer, was = window.__visitFiles; if (was?.n !== n) window.__visitFiles = { n, at: now };
  return !/Art loading/.test(document.body.innerText) && !l.streamQueue?.length && !l.streamPending?.size && now - window.__visitFiles.at > 1500; };
/** One lens for every place: the page keeps the one its last film shot had, wide on one visit and long on the next. */
const place = (p) => { const w = window.__soulsEntity; if (!window.__visitLens) { window.__visitLens = true; Object.defineProperty(w.camera, 'fov', { configurable: true, get: () => 50, set() {} }); w.camera.updateProjectionMatrix(); } w.camera.position.set(...p.eye); w.controls.target.set(...p.at); w.controls.update?.(); };
/** Where everything stands that the world says anything of, so that two pages can be told to show one state of the world. */
const stands = () => Object.fromEntries([...window.__soulsEntity.layer.model.entities.values()].filter((e) => !e.in?.parent).map((e) => { const p = window.__soulsEntity.layer.model.worldPose(e); return [e.id, [p.x, p.y, p.z].map((v) => +v.toFixed(2))]; }));
/** The page's film lets go of the camera as for any visitor: by the button beside it, else by a short pull at the picture. */
const free = async (tab) => { const mine = () => tab.evaluate(() => !document.querySelector('.camera-main')?.getAttribute('aria-label')?.includes('Switch to Free')); if (!phone) await tab.click('.camera-main', { timeout: 3000 }).catch(() => {});
  const v = tab.viewportSize(), x = v.width / 2, y = v.height * 0.55; await tab.mouse.move(x, y); await tab.mouse.down(); await tab.mouse.move(x + 12, y + 4, { steps: 4 }); await tab.mouse.up(); await tab.waitForTimeout(300); return mine(); };
const W = { ...WALKS[o.world], ...(o.address ? { address: o.address } : {}) }, notes = [], K = o.keep || o.kept ? await import('./kept.mjs') : null, store = o.kept ? K.Kept.open(resolve(o.kept)) : o.keep ? K.Kept.make(resolve(o.keep), W.address) : null; let before = null;
if (o.keep && o.arms !== 'live') throw Error('--keep fills from the live page: --arms live'); if (o.kept && store.index.world !== W.address) throw Error(`the kept world is ${store.index.world}`);
try {
  browser = await chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', '--use-gl=angle', '--use-angle=gl-egl'] });
  let first = true;
  for (const hour of o.hours.split(',')) for (const arm of o.arms.split(',')) {
    const ctx = await browser.newContext({ ...FORMS[o.form], serviceWorkers: 'block', colorScheme: 'light', reducedMotion: 'no-preference' }), k = o.kept ? await K.answerFrom(ctx, store) : o.keep ? { answer: await K.fillFrom(ctx, store) } : {} /* first, so that the build answers before it */,
      served = arm === 'here' ? await serveBuild(ctx, { world: W.address, dist: here('../../apps/web/dist'), ...(k.answer ? { ask: k.answer } : {}), ...(k.clock ? { clock: k.clock } : {}) }) : null, tab = await ctx.newPage(), errors = []; let loads = 0; tab.on('request', (q) => { if (q.isNavigationRequest() && q.frame() === tab.mainFrame()) loads++; }); tab.setDefaultTimeout(90_000); await tab.addInitScript(() => performance.setResourceTimingBufferSize(20_000));
    tab.on('pageerror', (e) => errors.push(`error ${String(e).slice(0, 200)}`)); tab.on('console', (m) => { if (m.type() === 'error') errors.push(m.text().slice(0, 200)); });
    // the look: on in this build on a computer; a phone gets what the build gives it by itself
    const q = { hour, weather: 'clear', ...(arm === 'here' && !phone ? { look: 'next' } : {}) }, began = Date.now(), open = async (more) => {
    await tab.goto(`${W.address}?${new URLSearchParams({ ...q, ...more })}`.replaceAll('%3A', ':').replaceAll('%2C', ','), { waitUntil: 'commit', timeout: 60_000 }); await tab.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0 && window.__soulsEntity, null, { polling: 100 });
      return tab.evaluate(() => Math.round(performance.getEntriesByName('sim:card-done')[0].startTime)); };
    const name = (p) => join(out, `${o.world}-${o.form}-${hour.replace(':', '')}-${p}-${arm}.jpg`), pic = (p) => tab.screenshot({ path: name(p), type: 'jpeg', quality: 88 }); let card = null; const shown = W.places.filter((p) => !p.hours || p.hours.includes(hour));
    if (o.once || first || o.survey || hour === o.hours.split(',').at(-1)) { card = await open({}); await tab.waitForTimeout(1200); await pic('0-first'); await tab.waitForTimeout(5000); await tab.waitForFunction(loaded, null, { timeout: 8000, polling: 250 }).catch(() => {}); await pic('1-arrival'); }
    if (o.survey) { say(o.world, 'camera', await tab.evaluate(() => { const w = window.__soulsEntity, r = (v) => v.toArray().map((x) => +x.toFixed(1)); return { eye: r(w.camera.position), at: r(w.controls.target), layer: Object.keys(w.layer).slice(0, 60) }; }));
      const list = await tab.evaluate(() => { const w = window.__soulsEntity, m = w.layer.model, all = []; for (const e of m.entities.values()) { const p = m.worldPose(e), d = m.resolvedDef(e.def); all.push([e.id, e.name ?? '', e.def, +p.x.toFixed(1), +p.y.toFixed(1), +p.z.toFixed(1), +(p.yaw ?? 0).toFixed(2), e.in?.parent ?? '', (d?.tags ?? []).slice(0, 4).join(' ')]); } return { extent: m.ground().extent, all }; });
      writeFileSync(join(out, `${o.world}-layout.json`), JSON.stringify(list)); say(o.world, 'things', list.all.length, 'extent', list.extent); }
    const row = { world: o.world, form: o.form, hour, arm, card, ready: Date.now() - began, places: {} };
    if (o.once) row.free = await free(tab); else row.placed = await open({ eye: shown[0].eye.join(','), at: shown[0].at.join(',') });
    if (o.once) await tab.evaluate(place, shown[0]); await tab.waitForTimeout(arm === 'here' && !phone ? 10_000 : 3000);   // the look's light is whole up to 9 s after the card
    for (const p of shown) { await tab.evaluate(place, p); await tab.waitForTimeout(700); const full = await tab.waitForFunction(loaded, null, { timeout: 5000, polling: 250 }).then(() => true, () => false); await pic(p.name); const { pair, ...seen } = await tab.evaluate(flicker); row.places[p.name] = seen; pair?.forEach((u, k) => writeFileSync(join(out, `flicker-${o.world}-${o.form}-${hour.replace(':', '')}-${p.name}-${arm}-${k + 1}.jpg`), Buffer.from(u.split(',')[1], 'base64'))); if (!full) row.places[p.name].loading = true; const off = await tab.evaluate((p) => Math.hypot(...window.__soulsEntity.camera.position.toArray().map((v, i) => v - p.eye[i])), p); if (off > 1) row.places[p.name].off = +off.toFixed(1); }
    Object.assign(row, await tab.evaluate(() => { const files = performance.getEntriesByType('resource').map((x) => x.name.split('/').at(-1)); return { look: files.some((n) => /^runtime-[\w-]+\.js$/.test(n)), page: files.find((n) => /^app-shared-.*\.js$/.test(n)) ?? null }; }));
    // the page beside it, of the same hour: a thing that stands elsewhere or in one of the two only makes the pair no pair
    const now = await tab.evaluate(stands), ids = Object.keys(now); if (before?.hour === hour) { const gone = Object.keys(before.now).filter((i) => !now[i]).length, fresh = ids.filter((i) => !before.now[i]).length, moved = ids.filter((i) => before.now[i] && Math.hypot(...now[i].map((v, k) => v - before.now[i][k])) > 0.5).length; row.beside = { things: ids.length, gone, fresh, moved }; } before = { hour, now };
    if (arm === 'here' && row.look === phone) { row.wrong = phone ? 'a phone fetched the look' : 'the look was not there'; process.exitCode = 4; }
    row.errors = [...new Set(errors)].slice(0, 6); if (served?.fromSite.length) row.fromSite = [...new Set(served.fromSite)].slice(0, 5); row.loads = loads; notes.push(row); writeFileSync(join(out, `${o.world}-${o.form}-${o.hours.replaceAll(/[:,]/g, '')}.json`), JSON.stringify(notes, null, 1)); say('VISIT', row, 'load', loadavg()[0].toFixed(0)); await ctx.close(); if (arm === o.arms.split(',').at(-1)) first = false;
  }
  if (o.keep) say(`${store.save()} answers kept${store.index.at ? '' : ': NOT WHOLE, the state of the world was never read'}`);
  if (o.kept) say(`${store.from.folder} answers from the kept world of ${new Date(store.index.at).toISOString()}, ${store.from.site} files from the site; not in it:`, [...store.missing].slice(0, 20));
} catch (e) { say('FAILED', String(e?.stack ?? e).slice(0, 900)); process.exitCode = 1; } finally { clearTimeout(stop); await browser?.close().catch(() => {}); }
