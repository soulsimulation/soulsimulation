// Trial, never merged: how long the published client's `shoot` takes on a machine without a graphics card, with the new look and today's, first and second time.
//   node shoot-hosted.mjs <client folder> <template> <the world id whose entry of the look counts> <name to aim at> <looks, as off,on> <out> <work>
import { existsSync, mkdirSync, mkdtempSync, writeFileSync, statSync } from 'node:fs'; import { join, resolve } from 'node:path'; import { pathToFileURL } from 'node:url'; import { cpus, loadavg } from 'node:os';
const [client, template, id, name, looks, outArg, workArg] = process.argv.slice(2), out = resolve(outArg), work = resolve(workArg), of = (p) => import(pathToFileURL(resolve(p)).href), rows = []; mkdirSync(out, { recursive: true }); mkdirSync(join(work, 'world'), { recursive: true });
const t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a);
const { runShoot, findPlaywright } = await of(join(client, 'src/shoot/shoot.mjs')), real = findPlaywright(['.', 'apps/web', 'tools', 'v2/web'].map((d) => resolve(d))), { startOldPage } = await of('tools/playtest/arena/new-engine/old-page.mjs');
if (!real) throw new Error('no driver');
const inPage = ([path, id]) => { if (location.pathname !== path) return; addEventListener('sim-shot-ready', () => { window.__rdy = performance.now(); });
  Object.defineProperty(window, '__simConfig', { configurable: true, enumerable: true, get: () => undefined, set(c) { if (c && typeof c === 'object') c.worldId = id; Object.defineProperty(window, '__simConfig', { value: c, writable: true, configurable: true, enumerable: true }); } });
  const G = WebGL2RenderingContext.prototype, lp = G.linkProgram; window.__programs = 0; G.linkProgram = function (p) { window.__programs++; return lp.call(this, p); }; };
let world = null, code = 0;
try {
  world = await startOldPage({ template: resolve(template), dir: join(work, 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 580_000, log: () => {} }); say('the world stands;', cpus().length, 'processors');
  for (const look of looks.split(',')) { const home = mkdtempSync(join(work, 'home-'));
    for (const visit of ['first', 'second']) {
      const url = new URL(world.page); if (look === 'off') url.searchParams.set('look', 'off'); const row = { look, visit, load: +loadavg()[0].toFixed(1) }, errors = new Set();
      const pw = { chromium: { launchPersistentContext: async (profile, o) => {
        const ctx = await real.chromium.launchPersistentContext(profile, o); row.flags = o.args[0]; await ctx.addInitScript(inPage, [url.pathname, id]); ctx.pages()[0]?.on('pageerror', (e) => errors.add(String(e).slice(0, 160)));
        const close = ctx.close.bind(ctx); ctx.close = async () => { // before the client shuts it: what was drawn; and if it gave up, when the page would have been ready
          try { const p = ctx.pages()[0]; if (/^http/.test(p.url())) { row.gaveUpAt = await p.evaluate(() => (window.__rdy ? null : Math.round(performance.now()))); await p.waitForFunction(() => window.__rdy, null, { timeout: 120_000, polling: 250 }).catch(() => {});
            Object.assign(row, await p.evaluate(() => ({ readyMs: window.__rdy ? Math.round(window.__rdy) : null, atEndMs: Math.round(performance.now()), cardMs: Math.round(performance.getEntriesByName('sim:card-done')[0]?.startTime ?? 0) || null, lookOn: window.__soulsLookNext?.on ?? null, programs: window.__programs, gl: (() => { const g = document.createElement('canvas').getContext('webgl2'), x = g?.getExtension('WEBGL_debug_renderer_info'); return x ? g.getParameter(x.UNMASKED_RENDERER_WEBGL) : null; })(), names: window.v2?.capture?.where?.().filter((s) => !/^(kind|world) \d/.test(s.name)).slice(0, 14).map((s) => `${s.role} ${s.name}`) })));
            await p.screenshot({ path: join(out, `${look}-${visit}-page.png`), timeout: 60_000 }).catch(() => {}); } else row.page = p.url(); } catch (e) { row.after = String(e).slice(0, 200); }
          return close(); }; return ctx; } } };
      const file = join(out, `${look}-${visit}.png`), t = Date.now(); let a; try { a = await runShoot([name, '--page', url.href, '--out', file, '--size', '640x400'], { home, env: {}, pw }); } catch (e) { a = { ok: false, code: e.code, detail: String(e.message).slice(0, 200) }; }
      Object.assign(row, { ok: a.ok, code: a.code, why: a.why ?? a.detail, spot: a.spot?.name, clientMs: a.ms, kB: existsSync(file) ? Math.round(statSync(file).size / 1024) : 0, errors: [...errors].slice(0, 3) }); rows.push(row); writeFileSync(join(out, 'rows.json'), JSON.stringify(rows, null, 1)); say(JSON.stringify(row)); } }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 700)); code = 1; } finally { await world?.stop?.().catch(() => {}); say('all down'); }
process.exit(code);
