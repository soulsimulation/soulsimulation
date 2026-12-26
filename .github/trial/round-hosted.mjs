// Trial, never merged: does the client's own test "is it drawn, and in the picture" refuse anything the page does draw? Every thing with a name, and some of each kind.
//   node round-hosted.mjs <client folder> <template> <world id> <name to shoot> <out> <work>
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'; import { join, resolve } from 'node:path'; import { pathToFileURL } from 'node:url'; import { cpus } from 'node:os';
const [client, template, id, name, outArg, workArg] = process.argv.slice(2), out = resolve(outArg), work = resolve(workArg), of = (p) => import(pathToFileURL(resolve(p)).href); mkdirSync(join(out, 'pics'), { recursive: true }); mkdirSync(join(work, 'world'), { recursive: true });
const t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a), sec = () => (Date.now() - t0) / 1000;
const { runShoot, findPlaywright, inPicture, settle } = await of(join(client, 'src/shoot/shoot.mjs')), real = findPlaywright(['.', 'apps/web', 'tools', 'v2/web'].map((d) => resolve(d))), { startOldPage } = await of('tools/playtest/arena/new-engine/old-page.mjs');
if (!real) throw new Error('no driver');
const inPage = ([path, id]) => { if (location.pathname !== path) return; addEventListener('sim-shot-ready', () => { window.__rdy = performance.now(); });
  Object.defineProperty(window, '__simConfig', { configurable: true, enumerable: true, get: () => undefined, set(c) { if (c && typeof c === 'object') c.worldId = id; Object.defineProperty(window, '__simConfig', { value: c, writable: true, configurable: true, enumerable: true }); } }); };
/** In the page: every spot, its kind, and how the page holds it. */
const every = () => { const w = v2.world; return v2.capture.where().map((s) => { const n = w.nodes.get(s.id); return { ...s, kind: String(n?.kind).replace(/@.*/, ''), parent: n?.parent, pos: w.frame(s.id).elements.slice(12, 15).map((v) => Math.round(v * 100) / 100) }; }); };
const stages = () => { const h = {}; for (const v of Object.values(globalThis.__assetStages ?? {})) h[v] = (h[v] ?? 0) + 1; return h; };
let world = null, code = 0;
async function round(p) {
  await p.waitForFunction(() => window.__rdy, null, { timeout: 900_000, polling: 500 }); say('ready after', await p.evaluate(() => Math.round(window.__rdy)), 'ms of the page; files', JSON.stringify(await p.evaluate(stages)));
  const all = await p.evaluate(every), named = all.filter((s) => !/ \d+$/.test(s.name)), by = new Map(), some = [];
  for (const s of all) if (/ \d+$/.test(s.name)) { const k = by.get(s.kind) ?? []; by.set(s.kind, k); k.push(s); }
  for (const k of by.values()) for (let i = 0; i < Math.min(4, k.length); i++) some.push(k[Math.floor(i * k.length / Math.min(4, k.length))]);
  say(all.length, 'things,', named.length, 'with a name of their own,', by.size, 'kinds without,', some.length, 'of them asked');
  // asked of every one at once, with the camera where it stands: "out of the picture" says that it is drawn
  const f = String(inPicture), still = await p.evaluate(`(() => { const f = ${f}; return v2.capture.where().map((s) => [s.id, f(s.id)]); })()`), byId = new Map(still); for (const s of all) s.still = byId.get(s.id);
  const [part, of_] = (process.env.PART ?? '1/1').split('/').map(Number), turns = new Map(); // one of each kind by turns, so that a round cut short has asked every kind
  for (const s of [...named, ...some]) { const k = turns.get(s.kind) ?? []; turns.set(s.kind, k); k.push(s); }
  const order = [...turns.values()].flatMap((k) => k.map((s, i) => [i, s])).sort((a, b) => a[0] - b[0]).map(([, s]) => s).filter((_, i) => i % of_ === part - 1), isNamed = new Set(named.map((s) => s.id));
  const rows = [], end = sec() + Number(process.env.ROUND_S ?? 1500), perKind = {}, most = of_ > 1 ? 1 : 3; let pics = 0;
  const pic = async (row) => { row.pic = `${String(++pics).padStart(3, '0')}-${row.said === true ? 'yes' : 'no'}-${row.kind.replace(/^.*:/, '')}.jpg`; await p.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))); await p.screenshot({ path: join(out, 'pics', row.pic), type: 'jpeg', quality: 80, timeout: 120_000 }); };
  for (let b = 0; b < order.length && sec() < end; b += 20) {
    const some20 = order.slice(b, b + 20), got = await p.evaluate(`(async (ids) => { const f = ${f}, out = []; for (const i of ids) { const a = v2.capture.aim(i); if (!a) { out.push('no camera for it'); continue; } await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); out.push(f(i)); } return out; })(${JSON.stringify(some20.map((s) => s.id))})`);
    for (const [i, s] of some20.entries()) { const row = { ...s, own: isNamed.has(s.id), said: got[i] }; rows.push(row);
      try {
        if (row.said !== true && row.said !== 'no camera for it') { // once more, as the client does it: aim, let it settle, aim, ask
          await p.evaluate((i) => { v2.capture.aim(i); }, s.id); await settle(p); await p.evaluate((i) => { v2.capture.aim(i); }, s.id); row.said = await p.evaluate(inPicture, s.id);
          const k = `${s.kind} ${row.own}`; perKind[k] = (perKind[k] ?? 0) + 1; if (row.said !== true && perKind[k] <= most) await pic(row);
        } else if (row.said === true && rows.length % 60 === 1 && pics < 60) { await p.evaluate((i) => { v2.capture.aim(i); }, s.id); await settle(p); await pic(row); }
      } catch (e) { row.error = String(e.message).slice(0, 160); } }
    if (b % 200 === 0) { say(rows.length, 'of', order.length, 'asked'); writeFileSync(join(out, 'round.json'), JSON.stringify(rows)); }
  }
  say(rows.length, 'of', order.length, 'asked with the camera on them, part', process.env.PART ?? '1/1');
  { const tally = {}; for (const s of all) { const k = `standing camera, ${isNamed.has(s.id) ? 'named' : 'plain'} | ${s.still === true || /out of the picture/.test(s.still) ? 'drawn' : s.still}`; (tally[k] ??= {})[s.kind] = (tally[k][s.kind] ?? 0) + 1; } for (const [k, v] of Object.entries(tally)) say(k, Object.values(v).reduce((a, b) => a + b, 0), JSON.stringify(Object.entries(v).sort((a, b) => b[1] - a[1])).slice(0, k.endsWith('drawn') ? 400 : 4000)); }
  writeFileSync(join(out, 'round.json'), JSON.stringify(rows)); writeFileSync(join(out, 'every.json'), JSON.stringify(all));
  const tally = {}; for (const r of rows) { const k = `${r.own ? 'named' : 'plain'} | ${r.said ?? r.error}`; (tally[k] ??= {})[r.kind] = (tally[k][r.kind] ?? 0) + 1; }
  for (const [k, v] of Object.entries(tally)) say(k, Object.values(v).reduce((a, b) => a + b, 0), JSON.stringify(Object.entries(v).sort((a, b) => b[1] - a[1])).slice(0, k.endsWith('true') ? 500 : 4000));
}
try {
  world = await startOldPage({ template: resolve(template), dir: join(work, 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 580_000, log: () => {} }); say('the world stands;', cpus().length, 'processors');
  const url = new URL(world.page), home = mkdtempSync(join(work, 'home-')), errors = new Set();
  const pw = { chromium: { launchPersistentContext: async (profile, o) => {
    const ctx = await real.chromium.launchPersistentContext(profile, o); await ctx.addInitScript(inPage, [url.pathname, id]); ctx.pages()[0]?.on('pageerror', (e) => errors.add(String(e).slice(0, 160)));
    const close = ctx.close.bind(ctx); ctx.close = async () => { try { const p = ctx.pages()[0]; if (/^http/.test(p.url())) { say('the client is through; files', JSON.stringify(await p.evaluate(stages))); await round(p); } } catch (e) { say('the round broke', String(e.stack ?? e).slice(0, 600)); code = 1; } return close(); }; return ctx; } } };
  let a; try { a = await runShoot([name, '--page', url.href, '--out', join(out, 'shoot.png'), '--size', '640x400'], { home, env: {}, pw }); } catch (e) { a = { ok: false, code: e.code, detail: String(e.message).slice(0, 400) }; }
  say('shoot', name, JSON.stringify(a).slice(0, 900)); say('page errors', JSON.stringify([...errors].slice(0, 5)));
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 700)); code = 1; } finally { await world?.stop?.().catch(() => {}); say('all down'); }
process.exit(code);
