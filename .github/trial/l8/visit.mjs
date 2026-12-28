// TRIAL, never merged. node visit.mjs <page before> <page after> <out>: a first visit to real worlds, signed out, with each built page by turns.
import { createRequire } from 'node:module'; import { mkdirSync, writeFileSync } from 'node:fs'; import { resolve } from 'node:path';
const root = process.cwd(), { chromium } = createRequire(root + '/apps/web/package.json')('@playwright/test'), { serveBuild } = await import(root + '/tools/look-proof/serve.mjs');
const [before, after, out] = process.argv.slice(2).map((x) => resolve(x)); mkdirSync(out, { recursive: true });
const rows = [], ROUNDS = 6, med = (a) => { const s = a.filter(Number.isFinite).sort((x, y) => x - y); return s.length ? s[s.length >> 1] : null; };
for (const world of ['https://soul.game/w/eden/', 'https://soul.game/w/verdelis-eden/', 'https://soul.game/w/mars-college-2027/'])
  for (let i = 0; i < ROUNDS * 2; i++) { const side = [0, 3].includes(i % 4) ? 'before' : 'after';
    const b = await chromium.launch({ channel: 'chromium', args: ['--ignore-gpu-blocklist', ...(process.platform === 'darwin' ? ['--use-angle=metal'] : [])] });
    try { const ctx = await b.newContext({ viewport: { width: 1280, height: 720 }, serviceWorkers: 'block' }), served = await serveBuild(ctx, { world, dist: side === 'before' ? before : after }), p = await ctx.newPage();
      const code = new Map(), draco = new Set(), errors = [];
      p.on('response', async (r) => { const u = new URL(r.url()); if (/draco/.test(u.pathname)) draco.add(`${u.pathname} ${r.status()}`); if (/\/assets\/.*\.(js|css|json|wasm)$/.test(u.pathname)) { try { code.set(u.pathname, (await r.body()).length); } catch { code.set(u.pathname, 0); } if (!r.ok()) errors.push(`${r.status()} ${u.pathname}`); } });
      p.on('pageerror', (e) => errors.push(String(e).slice(0, 200))); p.on('console', (m) => { if (m.type() === 'error') errors.push(m.text().slice(0, 200)); });
      await p.goto(world, { waitUntil: 'commit', timeout: 60000 }); await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 90000 }).catch(() => errors.push('card never went'));
      const marks = await p.evaluate(() => Object.fromEntries(performance.getEntriesByType('mark').filter((m) => m.name.startsWith('sim:')).map((m) => [m.name.slice(4), Math.round(m.startTime)])));
      await p.waitForTimeout(6000); if (i < 4) await p.screenshot({ path: `${out}/${world.split('/')[4]}-${side}-${i}.png` });
      rows.push({ world, side, i, marks, code: Object.fromEntries([...code].sort()), files: code.size, raw: [...code.values()].reduce((a, n) => a + n, 0), draco: [...draco].sort(), fromSite: [...new Set(served.fromSite)], errors });
      const r = rows.at(-1); console.log(world.split('/')[4], side, i, JSON.stringify(marks), 'files', r.files, 'raw', r.raw, 'draco', JSON.stringify(r.draco), r.fromSite.length ? 'FROM SITE ' + r.fromSite : '', errors.length ? 'errors ' + JSON.stringify([...new Set(errors)].slice(0, 4)) : '');
    } finally { await b.close(); } }
writeFileSync(`${out}/visits.json`, JSON.stringify(rows, null, 1));
for (const world of new Set(rows.map((r) => r.world))) for (const m of ['first-live-frame', 'card-done', 'entity-filled']) { const s = (side) => rows.filter((r) => r.world === world && r.side === side).map((r) => r.marks[m]); console.log('TIME', world.split('/')[4], m, 'before', med(s('before')), JSON.stringify(s('before')), 'after', med(s('after')), JSON.stringify(s('after'))); }
const a = rows.filter((r) => r.side === 'after'), bad = [];
if (!a.some((r) => r.draco.some((d) => d.startsWith('/mars-assets/draco/')))) bad.push('no visit loaded the model decoder');
if (a.some((r) => r.draco.some((d) => !d.startsWith('/mars-assets/draco/') || !d.endsWith(' 200')))) bad.push('a decoder came from another place or did not come');
if (a.some((r) => r.fromSite.length)) bad.push('a code file is not in the build');
if (bad.length) { console.error('NOT PROVEN: ' + bad.join('; ')); process.exit(1); } console.log('VISITS OK');
