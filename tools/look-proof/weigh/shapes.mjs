// The shapes a page holds, by thing: corners, equal corners, kinds of numbers. node shapes.mjs <template;template...>   (inside looks.mjs --run; files into $LOOKS_OUT)
import { writeFileSync } from 'node:fs'; import { join, resolve, basename } from 'node:path';
import { startOldPage } from '../../playtest/arena/new-engine/old-page.mjs'; import { resolvePlaywright } from '../../playtest/lib/platform.mjs'; import { waitLive } from '../../first-day/page.mjs';
const out = process.env.LOOKS_OUT, sleep = (ms) => new Promise((r) => setTimeout(r, ms)), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1), ...a); let world, browser;
const down = async () => { await Promise.race([browser?.close().catch(() => {}), sleep(8000)]); await Promise.race([world?.stop().catch(() => {}), sleep(15_000)]); browser = world = null; }; process.on('SIGTERM', async () => { await down(); process.exit(143); });
const count = () => {
  const L = window.__soulsEntity.layer, S = window.__soulsEntity.scene, owner = new Map(), rows = [];
  for (const [id, d] of L.drawn) d.obj?.traverse?.((o) => { if (o.geometry && !owner.has(o.geometry)) owner.set(o.geometry, { id: String(d.entity?.def ?? d.def ?? d.obj.name ?? id).slice(0, 60), mesh: o.name }); });
  S.traverse((o) => { if (o.geometry && !owner.has(o.geometry)) { let p = o; while (p.parent && p.parent !== S && !p.name) p = p.parent; owner.set(o.geometry, { id: 'scene:' + String(p.name || p.type).slice(0, 60), mesh: String(o.name).slice(0, 40), pool: o.count }); } });
  const all = new Set([...owner.keys(), ...(L.geoRefs?.keys?.() ?? [])]), f = new Float32Array(1), u = new Uint32Array(f.buffer);
  for (const g of all) { const names = Object.keys(g.attributes), p = g.attributes.position; if (!p?.array || p.isInterleavedBufferAttribute) continue; let bytes = g.index?.array?.byteLength ?? 0; for (const n of names) bytes += g.attributes[n].array?.byteLength ?? 0; if (bytes < 60_000) continue;
    const r = { ...(owner.get(g) ?? { id: 'only kept' }), kept: L.geoRefs?.has?.(g) ?? false, corners: p.count, index: g.index ? g.index.array.constructor.name + ' ' + g.index.count : null, attrs: names.map((n) => `${n}:${g.attributes[n].array.constructor.name.replace('Array', '')}x${g.attributes[n].itemSize}`).join(' '), MB: bytes / 1e6 };
    if (p.array.length >= p.count * 3) { const seen = new Set(), arrs = names.map((n) => [g.attributes[n].array, g.attributes[n].itemSize]); for (let i = 0; i < p.count; i++) { let h = 2166136261, k = 5381; for (const [a, s] of arrs) for (let c = 0; c < s; c++) { f[0] = a[i * s + c]; h = Math.imul(h ^ u[0], 16777619); k = (Math.imul(k, 33) ^ u[0] ^ (u[0] >>> 15)) | 0; } seen.add((h >>> 0) * 2097152 + ((k >>> 0) % 2097152)); } r.different = seen.size; }
    const c = g.attributes.color; if (c?.array?.length) { let hi = 0, tints = new Set(); for (let i = 0; i < c.array.length; i += 3) { hi = Math.max(hi, c.array[i], c.array[i + 1], c.array[i + 2]); if (tints.size < 5000) tints.add(c.array[i] * 1e6 + c.array[i + 1] * 1e3 + c.array[i + 2]); } r.highest = hi; r.tints = tints.size; }
    rows.push(r); }
  return rows.sort((a, b) => b.MB - a.MB); };
for (const template of process.argv[2].split(';')) { const name = basename(template, '.json'); try {
  world = await startOldPage({ template: resolve(template), dir: join(out, 'world-' + name), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 300_000, log: () => {} }); browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage'] });
  const p = await (await browser.newContext({ viewport: { width: 1920, height: 1080 }, serviceWorkers: 'block' })).newPage(); await p.goto(world.page); await waitLive(p, 90);
  let was = '', since = Date.now(); const T = Date.now(); while (Date.now() - T < 60_000) { const now = await p.evaluate(() => { const s = window.__soulsEntity; return `${s?.layer?.drawn?.size} ${s?.renderer?.info.memory.geometries}`; }); if (now !== was) { was = now; since = Date.now(); } if (Date.now() - since > 8000 && !/undefined/.test(now)) break; await sleep(500); }
  const rows = await p.evaluate(count); writeFileSync(join(out, `${name}.shapes.json`), JSON.stringify(rows)); say(name, was, 'shapes over 60 kB', rows.length, 'MB', rows.reduce((n, r) => n + r.MB, 0).toFixed(1));
} catch (e) { say(name, 'FAILED', String(e.stack ?? e).slice(0, 500)); process.exitCode = 1; } await down(); }
process.exit();
