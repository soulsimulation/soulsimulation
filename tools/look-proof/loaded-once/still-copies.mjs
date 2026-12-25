// Copies of one model that stand still, with the look on: how many the sun's own shadow pass draws, before (?seen=32, as main) and after (?seen=64);
// and one copy pushed along, frame by frame: before and after must be the same picture. Trial only.
// node still-copies.mjs <template> <hour> <box> [count]   (inside looks.mjs --run; files into $LOOKS_OUT; count: no pushing, no pictures)
import { mkdirSync, writeFileSync } from 'node:fs'; import { join, resolve } from 'node:path';
import { startOldPage } from '../../playtest/arena/new-engine/old-page.mjs'; import { resolvePlaywright } from '../../playtest/lib/platform.mjs'; import { waitLive, watchConsole } from '../../first-day/page.mjs';
const [, , template, hour, boxText, only] = process.argv, out = process.env.LOOKS_OUT, sleep = (ms) => new Promise((r) => setTimeout(r, ms)), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1), ...a);
const box = boxText.split(',').map(Number), facts = { template, hour, box, arms: {} }, save = () => writeFileSync(join(out, 'still-copies.json'), JSON.stringify(facts, null, 1));
mkdirSync(join(out, 'world'), { recursive: true }); let world, browser; const down = async () => { await Promise.race([browser?.close().catch(() => {}), sleep(10_000)]); await Promise.race([world?.stop().catch(() => {}), sleep(20_000)]); }; process.on('SIGTERM', async () => { save(); await down(); process.exit(143); });
const settle = async (p, ms) => { const t = Date.now(); let was = '', since = t; while (Date.now() - t < ms) { const now = await p.evaluate(() => { const s = window.__soulsEntity, i = s.renderer.info.memory; return `${s.layer.drawn.size} ${i.geometries} ${i.textures}`; }); if (now !== was) { was = now; since = Date.now(); } if (Date.now() - since > 2500) return true; await sleep(200); } return false; };
/** In the page: counts what is drawn into the sun's own map, by three's own hook, which it calls for each thing it draws into a shadow map. */
const watch = () => {
  const S = window.__soulsEntity, C = (window.__copies = { on: false, passes: 0, frame: -1, groups: {}, all: { draws: 0, copies: 0, triangles: 0 } }); let proto = S.scene; while (!Object.hasOwn(proto, 'onBeforeShadow')) proto = Object.getPrototypeOf(proto);
  let sun = null; S.scene.traverse((o) => { if (o.isDirectionalLight && o.castShadow && !o.userData.shadowSource) sun = o; });
  if (!sun) throw Error('no sun');
  proto.onBeforeShadow = function (renderer, object, camera, shadowCamera, geometry) {
    if (!C.on || shadowCamera !== sun.shadow.camera) return;
    const f = renderer.info.render.frame; if (f !== C.frame) { C.frame = f; C.passes++; }
    const n = object.isInstancedMesh ? object.count : 1, t = Math.min(geometry.index?.count ?? geometry.attributes.position.count, geometry.drawRange.count) / 3 * n;
    C.all.draws++; C.all.copies += object.isInstancedMesh ? n : 0; C.all.triangles += t;
    if (object.name.startsWith('glb-instances:')) { const g = (C.groups[object.name] ??= { draws: 0, copies: n, triangles: 0 }); g.draws++; g.triangles += t; }
  };
};
try {
  world = await startOldPage({ template: resolve(template), dir: join(out, 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 300_000, log: () => {} }); say('world stands');
  browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage'] });
  let aimed = null;
  for (const seen of ['32', '64', '32again']) {
    const ctx = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1, locale: 'en-US', serviceWorkers: 'block', reducedMotion: 'reduce' });   // the clouds' shadows stand still
    await ctx.addInitScript({ path: new URL('../inpage.js', import.meta.url).pathname }); await ctx.addInitScript(() => { window.__portions = true; });
    const p = await ctx.newPage(), con = watchConsole(p), a = (facts.arms[seen] = { frames: [] });
    await p.goto(`${world.page}?shot=1&hour=${hour}&weather=clear&dpr=1&look=next&seen=${seen.slice(0, 2)}`); await waitLive(p, 90); await p.waitForFunction(() => window.__soulsEntity?.camera && window.__shotReady === true, null, { timeout: 90_000 }); await settle(p, 45_000);
    a.record = await p.evaluate(async (box) => { const r = await window.__soulsLookNext.values({ light: { wholeShadows: true }, subjects: { box } }); return { on: window.__soulsLookNext.on, whole: r?.light?.wholeShadows, box: r?.subjects?.box }; }, box);
    a.pools = await p.evaluate(() => { const r = []; for (const q of window.__glbPools) if (q.ready) q.members.forEach((m, i) => r.push({ key: q.key, i, of: q.members.length, at: m.holder.matrixWorld.elements.slice(12, 15), parts: q.parts.length, r: Math.max(...q.parts.map((x, k) => x.geometry.boundingSphere.radius * (m.locals[k]?.getMaxScaleOnAxis() ?? 1))) * m.holder.matrixWorld.getMaxScaleOnAxis(), cast: q.parts.some((x) => x.castShadow) })); return r; });
    a.clock = await p.evaluate(async () => { const P = window.__lookProof; P.scene(); P.gap = 8; await P.waitFrames(5); return P.align(600_000, 60); });
    // the highest standing copy that casts, of a size to be seen: the sky is most likely open above it
    aimed ??= a.pools.filter((m) => m.cast && m.r > 0.3 && m.r < 25).sort((x, y) => y.at[1] - x.at[1] || x.key.localeCompare(y.key))[0] ?? null; facts.aimed = aimed; if (!aimed) throw Error('no copy to push: ' + JSON.stringify(a.pools).slice(0, 300));
    const d = Math.max(3, aimed.r * 4); await p.evaluate(([at, d]) => window.__lookProof.aim({ eye: [at[0] + d * 0.7, at[1] + d * 0.7, at[2] + d], at, fov: 45 }), [[aimed.at[0], aimed.at[1] + aimed.r * 0.5, aimed.at[2]], d]); await settle(p, 20_000);
    await p.evaluate(watch); await p.evaluate(async () => { const P = window.__lookProof; await P.step(150, 1000 / 60); await P.waitFrames(4); });
    a.rest = await p.evaluate(async () => { const P = window.__lookProof, C = window.__copies, r0 = window.__stillSun?.(), was = r0 && { ...r0 }; const sends = () => { let n = 0, bytes = 0, of = 0; S.scene.traverse((o) => { if (o.isInstancedMesh && o.name.startsWith('glb-instances:')) { of++; n += o.instanceMatrix.version; bytes += o.instanceMatrix.version * o.count * 64; } }); return { n, bytes, of }; }, S = window.__soulsEntity, s0 = sends(); C.on = true; await P.step(120, 1000 / 60); await P.waitFrames(2); C.on = false; const now = window.__stillSun?.(); const s1 = sends(); return { sends: { groups: s1.of, n: s1.n - s0.n, bytes: s1.bytes - s0.bytes }, passes: C.passes, all: C.all, groups: C.groups, still: now && { ...now }, mapsAtRest: now && now.rounds - was.rounds }; });
    save(); if (seen === '32') say('chosen', JSON.stringify(aimed)); say(seen, 'at rest', JSON.stringify(a.rest).slice(0, 900));
    if (only === 'count') { a.errors = con.errors.slice(0, 10); save(); await ctx.close(); continue; }
    const shoot = async (name) => { const { png } = await p.evaluate(() => window.__lookProof.shot()); writeFileSync(join(out, `${name}-${seen}.png`), Buffer.from(png.split(',')[1], 'base64')); a.frames.push(name); };
    await shoot('rest');
    // pushed a tenth of its size (at most 30 cm) every frame for 40 frames, then left alone; pictures of some of these frames
    const r0 = await p.evaluate(() => window.__stillSun?.().rounds ?? 0);
    for (let k = 1; k <= 60; k++) {
      await p.evaluate(async ([key, i, by]) => { const m = [...window.__glbPools].find((q) => q.key === key).members[i], h = m.holder; if (by) { h.position.x += by; h.updateMatrix(); h.updateMatrixWorld(true); } const P = window.__lookProof; await P.step(1, 1000 / 60); }, [aimed.key, aimed.i, k <= 40 ? Math.min(aimed.r, 3) / 10 : 0]);
      if ([1, 2, 4, 8, 12, 16, 20, 30, 40, 41, 44, 50, 60].includes(k)) await shoot(`push-${String(k).padStart(2, '0')}`);
    }
    a.mapsWhilePushed = await p.evaluate(() => window.__stillSun?.().rounds ?? 0) - r0; await p.evaluate(async () => { const P = window.__lookProof; await P.step(260, 1000 / 60); }); await shoot('at-rest-again');
    a.where = await p.evaluate(([key, i]) => [...window.__glbPools].find((q) => q.key === key).members[i].holder.matrixWorld.elements.slice(12, 15), [aimed.key, aimed.i]); a.errors = con.errors.slice(0, 10); save(); say(seen, 'pushed', a.mapsWhilePushed, 'maps', JSON.stringify(a.where)); await ctx.close();
  }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 900)); facts.failed = String(e).slice(0, 300); process.exitCode = 1; } finally { save(); await down(); process.exit(); }
