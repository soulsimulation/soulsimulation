// Five loads of the real worlds with this build's page (R5, 25 Dec; private helper in a trial commit). One browser, signed out, reading only.
//   node tools/look-proof/five.mjs <list: 1,2,3,4,5> <out>
import { mkdirSync, writeFileSync } from 'node:fs'; import { fileURLToPath } from 'node:url';
import { browsersPath, resolvePlaywright } from '../playtest/lib/platform.mjs'; import { serveBuild } from './serve.mjs'; import { WALKS } from './visit-places.mjs';
const [list, out] = process.argv.slice(2); mkdirSync(out, { recursive: true }); const t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a.map((x) => typeof x === 'string' ? x : JSON.stringify(x)));
const at = (w, ...names) => WALKS[w].places.filter((p) => names.includes(p.name)), P = (name, eye, to) => ({ name, eye, at: to });
const JOBS = {
  1: { world: 'martians', hour: '22:30', shot: true, souls: 4, places: at('martians', 'hall', 'outside', 'plain'), tries: { 'a-asis': null, 'b-half': { tone: { nightColour: 0.5 } }, 'c-whole': { tone: { nightColour: 1 } }, 'd-off': 'off' } },
  2: { world: 'mars', hour: '22:30', shot: true, souls: 5, places: at('mars', 'yard', 'gallery', 'outside'), tries: { 'a-asis': null, 'b-none': { tone: { nightColour: 0 } }, 'c-whole': { tone: { nightColour: 1 } }, 'd-off': 'off' } },
  3: { world: 'mars', hour: '17:20', places: [...at('mars', 'outside', 'yard', 'patio', 'over'), P('horizon-east', [60, 1.7, 20], [400, 12, 20]), P('horizon-west', [-60, 1.7, 0], [-400, 12, 0]), P('horizon-north', [10, 1.7, -80], [10, 12, -400])] },
  4: { world: 'eden', hour: '17:20', places: [...at('eden', 'old-town', 'hill', 'canal', 'harbour', 'high'), P('roofs', [139, 9, 95], [118, 8, 40]), P('park', [18, 1.8, 60], [50, 3, 10])] },
  5: { world: 'martians', hour: '12:00', places: [...at('martians', 'high', 'over', 'plain'), P('higher', [-10, 700, 700], [0, 0, 0]), P('top', [0, 420, 30], [0, 0, 0])] },
};
browsersPath(); const { chromium } = resolvePlaywright(), browser = await chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', '--use-gl=angle', '--use-angle=gl-egl'] });
setTimeout(() => { say('TIME IS UP'); process.exit(3); }, 440_000).unref();
const rows = [], place = (p) => { const w = window.__soulsEntity; if (!window.__lens) { window.__lens = 1; Object.defineProperty(w.camera, 'fov', { configurable: true, get: () => 50, set() {} }); w.camera.updateProjectionMatrix(); }
  let { eye, at } = p; if (p.soul) { const s = w.residents().find((r) => r.id === p.soul)?.p; if (!s) return null; eye = [s[0] + 2, s[1] + 1.5, s[2] + 2.4]; at = [s[0], s[1] + 1, s[2]]; }
  w.camera.position.set(...eye); w.controls.target.set(...at); w.controls.update?.(); return eye; };
for (const n of list.split(',')) { const j = JOBS[n], address = WALKS[j.world].address, errors = []; let loads = 0;
  try {
    const ctx = await browser.newContext({ viewport: { width: 1600, height: 900 }, serviceWorkers: 'block', colorScheme: 'light' });
    await serveBuild(ctx, { world: address, dist: fileURLToPath(new URL('../../apps/web/dist', import.meta.url)) }); await ctx.route((u) => /goatcounter|gc\.zgo\.at/.test(u.hostname), (r) => r.abort());
    const tab = await ctx.newPage(); tab.setDefaultTimeout(90_000); tab.on('pageerror', (e) => errors.push(String(e).slice(0, 200))); tab.on('request', (q) => { if (q.isNavigationRequest() && q.frame() === tab.mainFrame()) loads++; });
    const p0 = j.places[0], shot = (name) => tab.screenshot({ path: `${out}/${n}-${name}.jpg`, type: 'jpeg', quality: 90 });
    await tab.goto(`${address}?hour=${j.hour}&weather=clear&look=next${j.shot ? '&shot=1' : ''}&eye=${p0.eye}&at=${p0.at}`, { waitUntil: 'commit', timeout: 60_000 });
    if (j.shot) await tab.waitForFunction(() => window.__soulsEntity && window.__soulsLookNext?.record, null, { polling: 200 }); else await tab.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0 && window.__soulsEntity, null, { polling: 100 });
    say(n, 'open'); await tab.waitForTimeout(10_000);
    if (!j.shot) { await tab.click('.camera-main', { timeout: 3000 }).catch(() => {}); await tab.mouse.move(800, 495); await tab.mouse.down(); await tab.mouse.move(812, 499, { steps: 4 }); await tab.mouse.up(); await tab.waitForTimeout(300); }
    const people = j.souls ? await tab.evaluate(() => { const names = new Map([...(window.__soulsV2?.souls?.values?.() ?? [])].map((s) => [s.id, s.name])); return (window.__soulsEntity?.residents?.() ?? []).filter((r) => r.p).map((r) => ({ id: r.id, name: names.get(r.id) ?? '', body: r.body, p: [...r.p] })); }) : []; if (j.souls) say(n, 'souls', people.map((x) => [x.name, x.body, x.p.map((v) => +v.toFixed(1))]));
    const all = [...people.slice(0, j.souls ?? 0).map((s, i) => ({ name: `soul${i}`, soul: s.id })), ...j.places], seen = {};
    for (const [t, patch] of Object.entries(j.tries ?? { '': null })) {
      if (j.shot) { await tab.evaluate(async (v) => { const L = window.__soulsLookNext; if (v === 'off') return void await L.set(false); await L.set(true); await L.values(null); if (v) await L.values(v); }, patch); await tab.waitForTimeout(3000); }
      for (const p of all) { await tab.evaluate(place, p); await tab.waitForTimeout(j.shot ? 500 : 4500); const eye = p.soul ? await tab.evaluate(place, p) : p.eye; if (p.soul) await tab.waitForTimeout(120); await shot([p.name, t].filter(Boolean).join('-')); const c = await tab.evaluate(() => window.__soulsEntity.camera.position.toArray().map((v) => +v.toFixed(1))); if (!eye || Math.hypot(...c.map((v, i) => v - eye[i])) > 1) seen[p.name] = [eye, c]; }
      say(n, 'taken', t || 'all');
    }
    rows.push({ n, loads, errors, movedCamera: seen, people }); say(n, 'loads', loads, 'errors', errors, 'camera elsewhere', seen); await ctx.close();
  } catch (e) { say(n, 'FAILED', String(e?.stack ?? e).slice(0, 700), 'loads', loads); process.exitCode = 1; break; }
}
writeFileSync(`${out}/five.json`, JSON.stringify(rows, null, 1)); await browser.close(); process.exit(process.exitCode ?? 0);
