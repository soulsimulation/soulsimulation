// #9942, trial only: plates of rock in the ground, off (0) and on (1), and off with a little more of the ground's own relief (more). One page an hour,
// clock and clouds held. The places are found by the program: where plates change the picture most, by the dome and out on the plain.
// node plates.mjs <template> <hours>    (inside looks.mjs --run; files into $LOOKS_OUT)
import { createRequire } from 'node:module'; import { writeFileSync } from 'node:fs'; import { join, resolve } from 'node:path';
const need = createRequire(new URL('../../../apps/web/package.json', import.meta.url)), { chromium } = need('@playwright/test'), { PNG } = need('pngjs'), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1), ...a), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const [, , template, hours] = process.argv, out = process.env.LOOKS_OUT, R = { template, places: [], found: [], hours: {} }, save = () => writeFileSync(join(out, 'plates.json'), JSON.stringify(R, null, 1));
const ARMS = { 0: { bedrock: 0 }, 1: { bedrock: 1 }, more: { bedrock: 0, lumps: 1.3, grains: 1.35, crust: 1.15, lowSun: 0.5 } };
let world, browser;
const set = (p, arm, frames) => p.evaluate(async ([g, n]) => { const L = window.__soulsLookNext; await L.values(null); const r = await L.values({ ground: g }); await window.__lookProof.waitFrames(n); return { on: L.on, bedrock: r?.ground?.bedrock, of: r?.ground?.of?.length }; }, [ARMS[arm], frames]);
const look = (p, v, frames) => p.evaluate(async ([v, n]) => { const P = window.__lookProof, l = window.__soulsEntity.layer, up = (q) => [q[0], q[1] + l.groundAt(q[0], q[2]), q[2]]; P.aim({ eye: up(v.eye), at: up(v.at), fov: 45 }); await P.waitFrames(n); }, [v, frames]);
const shot = async (p) => Buffer.from((await p.evaluate(async () => (await window.__lookProof.shot()).png)).split(',')[1], 'base64');
const share = (a, b) => { const x = PNG.sync.read(a), y = PNG.sync.read(b); let n = 0; for (let i = 0; i < x.data.length; i += 4) if (Math.max(Math.abs(x.data[i] - y.data[i]), Math.abs(x.data[i + 1] - y.data[i + 1]), Math.abs(x.data[i + 2] - y.data[i + 2])) > 8) n++; return n / (x.width * x.height); };
try {
  const { startOldPage } = await import('../../playtest/arena/new-engine/old-page.mjs'); world = await startOldPage({ template: resolve(template), dir: join(out, 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 300_000, log: () => {} }); say('world stands');
  browser = await chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage'] });
  for (const hour of hours.split(',')) {
    const ctx = await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1, locale: 'en-US', serviceWorkers: 'block', reducedMotion: 'reduce' }); await ctx.addInitScript({ path: new URL('../inpage.js', import.meta.url).pathname });
    const p = await ctx.newPage(), errors = []; p.on('pageerror', (e) => errors.push(String(e).slice(0, 200))); p.on('console', (m) => { if (m.type() === 'error' || /^look:/.test(m.text())) errors.push(m.text().slice(0, 200)); });
    await p.goto(`${world.page}?shot=1&merged&hour=${hour}&weather=clear&dpr=1&look=next`, { waitUntil: 'commit', timeout: 60_000 }); await p.waitForFunction(() => window.__soulsEntity?.camera && window.__shotReady === true, null, { timeout: 150_000 }); await sleep(3000);
    await p.evaluate(async () => { const P = window.__lookProof; P.scene(); P.gap = 8; await P.waitFrames(5); return P.align(600_000, 60); }); const rec = await set(p, '0', 20); say(hour, 'open', JSON.stringify(rec)); if (!rec.on || !rec.of) throw Error('the look or its ground is not on in this world: ' + JSON.stringify(rec));
    if (!R.places.length) {   // one look at each of 24 places, 3 m off
      for (const [where, radii] of [['dome', [118, 126]], ['plain', [190, 260]]]) for (let k = 0; k < 12; k++) {
        const a = (k / 12) * Math.PI * 2 + 0.13, r = radii[k % 2], at = [Math.cos(a) * r, 0.1, Math.sin(a) * r], t = a + Math.PI / 2 + 0.4, v = { where, at, dir: [Math.cos(t), Math.sin(t)] };
        const near = { eye: [at[0] - v.dir[0] * 3, 1.6, at[2] - v.dir[1] * 3], at }; await look(p, near, 10); await set(p, '0', 10); const a0 = await shot(p); await set(p, '1', 10); v.share = share(a0, await shot(p)); R.found.push(v);
      }
      for (const where of ['dome', 'plain']) R.places.push(...R.found.filter((v) => v.where === where).sort((a, b) => b.share - a.share).slice(0, 2)); say('places', JSON.stringify(R.found.map((v) => [v.where, +v.share.toFixed(3)]))); save();
    }
    const h = (R.hours[hour] = { errors, shares: {} });
    for (const [i, v] of R.places.entries()) for (const d of [3, 15]) {
      const eye = [v.at[0] - v.dir[0] * d, 1.6, v.at[2] - v.dir[1] * d]; await look(p, { eye, at: [v.at[0], d === 3 ? 0.1 : 0.4, v.at[2]] }, 60); const got = {};
      for (const arm of ['0', '1', 'more']) { await set(p, arm, 40); got[arm] = await shot(p); writeFileSync(join(out, `${hour.replace(':', '')}-${v.where}${i % 2 + 1}-${d}m-${arm}.png`), got[arm]); }
      h.shares[`${v.where}${i % 2 + 1} ${d} m`] = { one: share(got[0], got[1]), more: share(got[0], got.more) }; say(hour, v.where, d, JSON.stringify(h.shares[`${v.where}${i % 2 + 1} ${d} m`])); save();
    }
    await ctx.close();
  }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 900)); process.exitCode = 1; } finally { save(); await Promise.race([browser?.close().catch(() => {}), sleep(10_000)]); await Promise.race([world?.stop?.().catch(() => {}), sleep(20_000)]); process.exit(); }
