// How much a live world would gain (#10595): opens it as a visitor with a branch's build laid over it (../serve.mjs), looks from its own
// first view and then from places all over it, lets the page pack without waiting, and counts. Reads only; nobody is signed in.
//   node tools/look-proof/packed/count.mjs --dist <build of apps/web> --out <folder> [--seconds 100] <world address> ...
import { mkdirSync, writeFileSync } from 'node:fs'; import { join, resolve } from 'node:path'; import { parseArgs } from 'node:util';
import { browsersPath, launchArgs, resolvePlaywright } from '../../playtest/lib/platform.mjs'; import { serveBuild } from '../serve.mjs';
const { values: o, positionals: worlds } = parseArgs({ allowPositionals: true, options: { dist: { type: 'string' }, out: { type: 'string' }, seconds: { type: 'string', default: '100' } } });
const out = resolve(o.out), sleep = (ms) => new Promise((r) => setTimeout(r, ms)), rows = {}; mkdirSync(out, { recursive: true }); browsersPath(); const browser = await resolvePlaywright().chromium.launch({ args: launchArgs().args });
for (const world of worlds) {
  const name = new URL(world).pathname.split('/').filter(Boolean).pop(), t0 = Date.now(), left = () => Number(o.seconds) * 1000 - (Date.now() - t0), ctx = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1, serviceWorkers: 'block' });
  try {
    await serveBuild(ctx, { world, dist: resolve(o.dist) }); const p = await ctx.newPage(); await ctx.addInitScript({ path: new URL('../inpage.js', import.meta.url).pathname });
    await p.addInitScript(() => { let s; Object.defineProperty(window, '__packedPictures', { get: () => s, set: (v) => { s = v; v.part = 1e7; } }); });
    await p.goto(`${world}?shot=1&weather=clear&hour=11:00&tex=packed&appcdn=0`, { waitUntil: 'commit', timeout: 60_000 }); await p.waitForFunction(() => window.__soulsEntity?.camera, null, { timeout: 60_000 });
    const state = () => p.evaluate(() => { const s = window.__packedPictures, i = window.__soulsEntity.renderer.info.memory; return { ...s, say: undefined, judged: s?.say.length, textures: i.textures, drawn: window.__soulsEntity.layer.drawn.size, ready: window.__shotReady === true }; });
    // rest: nothing new on the card and nothing left to pack
    const rest = async (ms) => { let was = '', since = Date.now(), s; const from = Date.now(); while (Date.now() - from < Math.min(ms, left())) { s = await state(); const now = `${s.textures} ${s.packed} ${s.drawn}`; if (now !== was || s.busy) { was = now; since = Date.now(); } if (Date.now() - since > 2500) break; await sleep(250); } return s; };
    const first = await rest(40_000); await p.screenshot({ path: join(out, `${name}-first.png`) }).catch(() => {});
    const half = await p.evaluate(() => { window.__lookProof.scene(); return window.__soulsEntity.layer.worldExtent?.() ?? 0; }), spots = []; for (const r of [0.12, 0.35, 0.65]) for (let i = 0; i < 6; i++) spots.push([Math.cos(i * Math.PI / 3) * r * half, Math.sin(i * Math.PI / 3) * r * half]);
    let all = first, seen = 0; for (const [x, z] of half ? spots : []) { if (left() < 6000) break; await p.evaluate(([x, z]) => { const eye = [x, 14, z], at = [0, 0, 0]; window.__lookProof.aim({ eye, at, fov: 75 }); window.__shotCamera = { eye, at, lifted: 0, closer: 0, raised: 0 }; }, [x, z]); await sleep(700); all = await rest(8000); seen++; }
    rows[name] = { extent: half, places: seen, first, all };
  } catch (e) { rows[name] = { failed: String(e).slice(0, 300) }; }
  const m = (s) => s && { pictures: s.packed + Object.values(s.left).reduce((a, b) => a + b, 0), nowMB: Math.round((s.freed * 4 / 3 + s.plain) / 1e6), packedMB: Math.round((s.freed / 3 + s.plain) / 1e6), left: s.left, drawn: s.drawn, waiting: s.waiting };
  console.log(name, JSON.stringify({ ...rows[name], first: m(rows[name].first), all: m(rows[name].all) })); writeFileSync(join(out, 'count.json'), JSON.stringify(rows, null, 1)); await ctx.close().catch(() => {});
}
await Promise.race([browser.close().catch(() => {}), sleep(8000)]); process.exit();
