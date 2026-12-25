// What the page's download worker asks for on a slow line, first and second visit, in a real browser with a kept cache.
//   node requests.mjs --repo <checkout> --out <folder> --src before=<file.js> [--src after=<file.js>] [--only own-h1/late]
// The worker's own source (SRC of gen-mesh/asset-fetch.ts, printed into a file) gets 40 files, 3 MB, all at once.
// The servers write down every request, how many bytes went out and whether it was cut off. No world, no model.
import http from 'node:http'; import http2 from 'node:http2';
import { createHash, X509Certificate } from 'node:crypto'; import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'; import { join, resolve } from 'node:path'; import { parseArgs } from 'node:util';
import { line } from './line.mjs';
const { values: o } = parseArgs({ options: { repo: { type: 'string', default: '.' }, out: { type: 'string' }, src: { type: 'string', multiple: true }, only: { type: 'string' } } });
const { browsersPath, resolvePlaywright } = await import(resolve(o.repo, 'tools/playtest/lib/platform.mjs'));
const out = resolve(o.out), sleep = (ms) => new Promise((r) => setTimeout(r, ms)); mkdirSync(out, { recursive: true });
let seed = 7; const rnd = () => { seed = (seed + 0x6D2B79F5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32; };
const FILES = Array.from({ length: 40 }, () => { const b = Buffer.alloc(Math.round(15_000 * Math.exp(rnd() * 2.7))); for (let k = 0; k < b.length; k++) b[k] = rnd() * 256; return { b, sha: createHash('sha256').update(b).digest('hex') }; });
const total = FILES.reduce((n, f) => n + f.b.length, 0);
// a line, and what the server does with file i on its n-th request: ms until the answer begins, or never
const now = () => 0, hung = (i) => i % 10 === 3, LINES = {
  'slow-3g': { kbit: 400, rtt: 2000, wait: now }, 'slow-4g': { kbit: 1440, rtt: 562, wait: now }, 'fast-4g': { kbit: 8100, rtt: 165, wait: now },
  'slow-late': { kbit: 1440, rtt: 562, wait: () => 4500 },
  late: { kbit: 20_000, rtt: 60, wait: () => 5000 }, busy: { kbit: 20_000, rtt: 60, wait: (i) => (i % 3 ? 300 + i * 40 : 4200 + i * 95) },
  hang: { kbit: 20_000, rtt: 60, wait: (i, n) => (hung(i) && n === 0 ? Infinity : 50) }, 'hang-slow': { kbit: 1440, rtt: 562, wait: (i, n) => (hung(i) && n === 0 ? Infinity : 0) } };
const HOSTS = { 'own-h1': {}, 'own-h2': { h2: true }, 'two-h2': { h2: true, cdn: true } };
const pem = join(out, 'c.pem'), key = join(out, 'k.pem'); let spki = '';
try { execFileSync('openssl', ['req', '-x509', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes', '-days', '9', '-subj', '/CN=127.0.0.1', '-addext', 'subjectAltName=IP:127.0.0.1', '-keyout', key, '-out', pem], { stdio: 'ignore' }); spki = createHash('sha256').update(new X509Certificate(readFileSync(pem)).publicKey.export({ type: 'spki', format: 'der' })).digest('base64'); } catch (e) { console.log('no certificate, only http/1.1:', String(e).slice(0, 100)); }
const serve = async (h2, host, wait) => { // 'own': the browser asks again each time (no-cache), as /asset-view; 'cdn': kept for a year
  const log = [], seen = new Map(); let t0 = performance.now();
  const on = (req, res) => {
    const m = /^\/m\/(\d+)\.glb/.exec(req.url); if (!m) { res.setHeader('content-type', 'text/html'); res.setHeader('cache-control', 'no-store'); res.end('<!doctype html><title>line</title>'); return; }
    const i = +m[1], f = FILES[i], n = seen.get(i) ?? 0, w = wait(i, n), row = { host, i, n, at: Math.round(performance.now() - t0), status: 0, sent: 0, cut: false }; seen.set(i, n + 1); log.push(row);
    let over = false; res.on('close', () => { if (!over) row.cut = true; }); if (w === Infinity) return;
    setTimeout(() => {
      if (row.cut) return; row.head = Math.round(performance.now() - t0); const tag = `"${f.sha}"`; res.setHeader('access-control-allow-origin', '*'); res.setHeader('etag', tag); res.setHeader('cache-control', host === 'cdn' ? 'public, max-age=31536000, immutable' : 'public, no-cache');
      if (req.headers['if-none-match'] === tag) { row.status = res.statusCode = 304; over = true; res.end(); return; }
      row.status = 200; res.setHeader('content-type', 'model/gltf-binary'); res.setHeader('content-length', f.b.length); let p = 0;
      const more = () => { while (!row.cut && p < f.b.length) { const c = f.b.subarray(p, (p += 16_384)); row.sent += c.length; if (!res.write(c)) { res.once('drain', more); return; } } if (!row.cut) { over = true; res.end(); } }; more();
    }, w);
  };
  const server = h2 ? http2.createSecureServer({ key: readFileSync(key), cert: readFileSync(pem) }, on) : http.createServer(on); server.on('error', () => {}); server.on('sessionError', () => {});
  await new Promise((r) => server.listen(0, '127.0.0.1', r)); return { port: server.address().port, log, again: () => { log.length = 0; t0 = performance.now(); }, close: () => { server.close(); server.closeAllConnections?.(); } };
};
const pw = resolvePlaywright(); browsersPath(); const profile = join(out, 'profile'); rmSync(profile, { recursive: true, force: true });
const ctx = await pw.chromium.launchPersistentContext(profile, { headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', ...(spki ? [`--ignore-certificate-errors-spki-list=${spki}`] : [])] });
const visit = async (base, cdn, src) => {
  const p = await ctx.newPage(); await p.goto(base, { timeout: 60_000 });
  const got = await p.evaluate(async ({ src, files, cdn }) => {
    const w = new Worker(URL.createObjectURL(new Blob([src], { type: 'text/javascript' }))), t0 = performance.now(), rows = files.map(() => ({}));
    await new Promise((done) => { let left = files.length; w.onmessage = ({ data: m }) => { const r = rows[m.id - 1]; if (!r) return; r.first ??= Math.round(performance.now() - t0); if (m.buffer || m.error) { r.ms = Math.round(performance.now() - t0); r.cdn = !!m.cdn; if (m.error) r.error = m.error; else r.bytes = m.buffer.byteLength; if (!--left) done(); } };
      files.forEach((f, i) => w.postMessage({ id: i + 1, url: `${location.origin}/m/${i}.glb`, images: false, ...(cdn ? { cdn: { url: `${cdn}/m/${i}.glb`, sha256: f.sha, bytes: f.bytes } } : {}) })); setTimeout(done, 170_000); });
    return rows;
  }, { src, cdn, files: FILES.map((f) => ({ sha: f.sha, bytes: f.b.length })) });
  await sleep(1500); await p.close(); return got;
};
const results = [];
const one = async (host, name, arm, src) => {
  const H = HOSTS[host], L = LINES[name]; if (H.h2 && !spki) return; const l = line(L), own = await serve(H.h2, 'own', H.cdn && name.startsWith('hang') ? () => 50 : L.wait), cdn = H.cdn ? await serve(true, 'cdn', L.wait) : null, s = H.h2 ? 'https' : 'http';
  try {
    const base = `${s}://127.0.0.1:${await l.through(own.port)}/`, far = cdn ? `${s}://127.0.0.1:${await l.through(cdn.port)}` : null, visits = [];
    for (let v = 0; v < 2; v++) { own.again(); cdn?.again(); l.bytes = 0; const rows = await visit(base, far, src), log = [...own.log, ...(cdn?.log ?? [])].map((r) => ({ ...r })), per = new Map(); for (const r of log) per.set(r.i, (per.get(r.i) ?? 0) + 1);
      visits.push({ requests: log.length, twice: [...per.values()].filter((n) => n > 1).length, cut: log.filter((r) => r.cut).length, full: log.filter((r) => r.status === 200 && !r.cut).length, asked: log.filter((r) => r.status === 304).length, MB: +(l.bytes / 1e6).toFixed(2), s: +(Math.max(...rows.map((r) => r.ms ?? 1e6)) / 1000).toFixed(1), late: rows.filter((r) => (r.first ?? 1e9) > 4000).length, errors: rows.filter((r) => r.error || !r.ms).length, ...(name.startsWith('hang') && !v ? { hungCame: rows.filter((_, i) => hung(i)).map((r) => r.ms ?? null) } : {}), rows, log }); }
    results.push({ host, line: name, arm, visits }); for (const [i, v] of visits.entries()) { const { rows, log, ...short } = v; console.log(`${host} ${name} ${arm} visit ${i + 1}`, JSON.stringify(short)); }
  } catch (e) { console.log(host, name, arm, 'FAILED', String(e.stack ?? e).slice(0, 300)); } finally { l.close(); own.close(); cdn?.close(); writeFileSync(join(out, 'requests.json'), JSON.stringify({ total, results })); }
};
console.log(`40 files, ${(total / 1e6).toFixed(2)} MB`);
try { const jobs = []; for (const [arm, file] of o.src.map((s) => s.split('='))) for (const host of Object.keys(HOSTS)) for (const name of Object.keys(LINES)) if (!o.only || o.only.split(',').some((x) => `${host}/${name}/${arm}`.includes(x))) jobs.push([host, name, arm, readFileSync(resolve(file), 'utf8')]);
  jobs.sort((a, b) => b[0].startsWith('two') - a[0].startsWith('two') || (b[1] === 'slow-3g') - (a[1] === 'slow-3g')); await Promise.all(Array.from({ length: 6 }, async () => { for (let j; (j = jobs.shift());) await one(...j); }));
} finally { for (const f of [pem, key]) rmSync(f, { force: true }); await Promise.race([ctx.close(), sleep(8000)]); rmSync(profile, { recursive: true, force: true }); process.exit(); }
