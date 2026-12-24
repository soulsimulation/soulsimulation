// TRIAL, never merged: the 1st, 2nd and 10th visitor of a fresh Eden and of a fork of it, on main's engine ("now") and
// with the first generation closed after its first part ("closed"), on a slow line and on a plain one, two runs each.
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, statSync, symlinkSync, writeFileSync, readFileSync, rmSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { loadavg, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { startOldPage } from '../tools/playtest/arena/new-engine/old-page.mjs';
import { creatorSeat, testOwner } from '../tools/playtest/rack-bay/staged.mjs';
const { chromium } = createRequire(new URL('../apps/web/package.json', import.meta.url))('@playwright/test');
const T0 = Date.now(), say = (...a) => console.log(((Date.now() - T0) / 1000).toFixed(0).padStart(5), ...a);
const root = mkdtempSync(join(tmpdir(), 'v-')), eden = resolve('worlds/templates/eden-2026.json'), was = process.env.V2_BIN, pkg = process.env.V2_REPLICA_PKG;
const mended = join(root, 'bin'); mkdirSync(mended);
for (const f of readdirSync(was)) if (statSync(join(was, f)).isFile() && f !== 'worldd') symlinkSync(join(was, f), join(mended, f));
const before = join(root, 'before'); mkdirSync(before); for (const f of readdirSync(was)) if (statSync(join(was, f)).isFile() && f !== 'worldd') symlinkSync(join(was, f), join(before, f));
writeFileSync(join(mended, 'worldd'), `#!/bin/sh\nexec ${join(was, 'worldd')} "$@"\n`); chmodSync(join(mended, 'worldd'), 0o755);
writeFileSync(join(before, 'worldd'), `#!/bin/sh\nSOULS_TRIAL_BEFORE=1 exec ${join(was, 'worldd')} "$@"\n`); chmodSync(join(before, 'worldd'), 0o755);
let n = 0;
const start = (bin, facts) => startOldPage({ template: eden, facts, dir: join(root, `w${++n}`), pkg, bin, timeoutMs: 400_000 });
const tree = (d, at = '') => existsSync(d) ? readdirSync(d, { withFileTypes: true }).flatMap((e) => e.isDirectory() ? tree(join(d, e.name), `${at}${e.name}/`) : [[`${at}${e.name}`, statSync(join(d, e.name)).size]]) : [];
const NET = { slow: { offline: false, latency: 40, downloadThroughput: 20e6 / 8, uploadThroughput: 5e6 / 8 } };
const kind = (u) => /\/pointer$/.test(u) ? 'pointer' : /baseline\.text$/.test(u) ? 'baseline.text' : /baseline$/.test(u) ? 'baseline' : /\/g\/[0-9a-f]+\/\d+$/.test(u) ? 'parts' : /\/g\/[0-9a-f]+\/\d+\.text$/.test(u) ? 'texts' : /\/s\/|\/views\//.test(u) ? 'stream, other' : /\.wasm/.test(u) ? 'reader' : 'page';
let browser;
const open = (base) => chromium.launch({ headless: true, args: ['--no-sandbox', '--enable-unsafe-swiftshader', `--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE ${new URL(base).hostname}`] });   // asks nothing but the world itself
async function visit(page, net) {
  const ctx = await browser.newContext({ viewport: { width: 640, height: 400 }, serviceWorkers: 'block' }), errors = [], reqs = [];
  try {
    const tab = await ctx.newPage(), cdp = await ctx.newCDPSession(tab); tab.on('pageerror', (e) => errors.push(String(e).slice(0, 120)));
    await cdp.send('Network.enable'); if (NET[net]) await cdp.send('Network.emulateNetworkConditions', NET[net]);
    tab.on('requestfinished', async (r) => { try { const t = r.timing(), z = await r.sizes(), a = await r.response(); reqs.push([r.url().replace(/^http:..[^/]*/, ''), t.startTime, t.responseEnd, z.responseBodySize, a?.headers()['content-encoding'] ?? '-', a?.status()]); } catch { /* closed */ } });
    await tab.goto(`${page}?appcdn=0&skipgc=1`, { waitUntil: 'commit', timeout: 60_000 });
    await tab.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 120_000, polling: 50 });
    const got = await tab.evaluate(() => ({ origin: performance.timeOrigin, marks: Object.fromEntries(performance.getEntriesByType('mark').filter((m) => m.name.startsWith('sim:')).map((m) => [m.name.slice(4), Math.round(m.startTime)])) }));
    const by = {}; for (const [u, , , b] of reqs) by[kind(u)] = (by[kind(u)] ?? 0) + b;
    const s = reqs.filter(([u]) => /\/s\/|\/views\/|wasm/.test(u)).map(([u, a, b, z, e, st]) => `${u.split('/').slice(-2).join('/').slice(-34)} ${Math.round(a - got.origin)}+${Math.round(b)} ${z} ${e} ${st}`);
    return { marks: got.marks, by, stream: s, errors, urls: reqs.filter(([u]) => /\/g\/[0-9a-f]+\//.test(u)).map(([u]) => u) };
  } finally { await ctx.close(); }
}
const rows = [];
try {
  // the fork: this Eden's own export, as its creator writes it, read as a copy's
  const first = await start(was, null); let fork = null;
  browser = await open(first.base);
  say('eden up', first.page, `${first.world.bootMs} ms`);
  await visit(first.page, 'plain').then((v) => say('warm-up', JSON.stringify(v.marks), JSON.stringify(v.by), v.errors.join(' | ')));
  try {
    const god = await creatorSeat(first.page, join(root, 'creator'), testOwner(first.base)), file = join(root, 'eden.souls.json');
    say('export', JSON.stringify(await god('export', file)).slice(0, 300)); await god.quit?.();
    const d = mkdtempSync(join(root, 'souls-copy.')), e = join(root, 'souls-copy.abcdef'); rmSync(d, { recursive: true }); mkdirSync(e); writeFileSync(join(e, 'copy'), 'world\n');
    execFileSync(process.execPath, ['v2/tools/dev/copy.mjs', 'read', e, file], { stdio: 'inherit' }); fork = join(e, 'facts.json');
    say('fork facts', statSync(fork).size, 'eden facts', statSync(first.world.facts).size, readFileSync(join(e, 'left'), 'utf8').trim().slice(0, 300), 'made kinds', readdirSync(join(e, 'kinds')).length);
  } catch (e) { say('NO FORK', String(e.message).slice(0, 600)); }
  await first.stop();
  for (const run of [1, 2]) for (const net of ['slow', 'plain']) for (const what of fork ? ['eden', 'fork'] : ['eden']) for (const [name, bin] of run === 1 ? [['now', before], ['closed', mended]] : [['closed', mended], ['now', before]]) {
    let w; const t = Date.now();
    try { w = await start(bin, what === 'fork' ? fork : null); } catch (e) { say('NOT UP', what, name, String(e.message).slice(0, 400)); continue; }
    say('--', what, name, net, 'run', run, 'world', w.world.bootMs, 'ms, all', Date.now() - t, 'ms, load', loadavg()[0].toFixed(1));
    try {
      let last;
      for (const v of [1, 2, 10]) {
        if (v === 10) for (let i = 3; i < 10; i++) for (const u of last.urls) await fetch(w.base + u, { headers: { 'accept-encoding': 'br, gzip' } }).then((r) => r.arrayBuffer(), () => null);
        const r = last = await visit(w.page, net); rows.push({ what, name, net, run, v, ...r });
        say('visitor', v, JSON.stringify(r.marks), JSON.stringify(r.by), r.errors.join(' | ')); if (v !== 2) for (const l of r.stream) console.log('        ', l);
      }
      if (run === 1 && net === 'slow') { const v = join(w.world.dir, 'world/views'); for (const [f, z] of tree(v).slice(0, 40)) console.log('         on disk', f, z); console.log(execFileSync('sh', ['-c', `grep -iE "stream|generation" ${join(w.world.dir, 'logs/worldd.log')} | tail -5 || true`], { encoding: 'utf8' })); }
    } catch (e) { say('FAILED', String(e.message).slice(0, 300)); }
    await w.stop(); rmSync(join(root, `w${n}`), { recursive: true, force: true });
  }
} finally { await browser?.close().catch(() => {}); }
const med = (a) => { a = a.filter(Number.isFinite).sort((x, y) => x - y); return a.length ? (a[(a.length - 1) >> 1] + a[a.length >> 1]) / 2 : NaN; };
console.log('\nTABLE  world visitor line | model ready now -> closed | drawn now -> closed | stream bytes now -> closed');
for (const net of ['slow', 'plain']) for (const what of ['eden', 'fork']) for (const v of [1, 2, 10]) {
  const of = (name, f) => rows.filter((r) => r.what === what && r.net === net && r.v === v && r.name === name).map(f), two = (f) => `${of('now', f).join('/')} -> ${of('closed', f).join('/')} (${Math.round(med(of('now', f)) - med(of('closed', f)))} less)`;
  console.log(what, v, net, '|', two((r) => r.marks['snapshot-model-ready']), '|', two((r) => r.marks['initial-first-frame'] ?? r.marks['card-done']), '|', two((r) => Object.entries(r.by).filter(([k]) => !['page', 'reader'].includes(k)).reduce((s, [, b]) => s + b, 0)));
}
if (!rows.length) process.exitCode = 1;
process.exit();
