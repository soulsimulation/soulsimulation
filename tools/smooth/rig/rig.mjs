// #8085 rig (scratch, never committed): one local Eden with scripted walkers, a stand-in edge with the real site's trips,
// one headless browser. Run from the checkout whose page and engine are to be measured:
//   node <this> --out <dir> --name 0197 [--query '' --query ask=pointer ...] [--seconds 240] [--souls 6]
//   node <this> --report <run.json> ...
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createServer, request, Agent } from 'node:http';
import { createSecureServer } from 'node:http2';
import { connect } from 'node:net';
import { existsSync, mkdirSync, readFileSync, writeFileSync, statSync, readdirSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { report } from './report.mjs';
import { still } from './still.mjs';

const { values: o, positionals } = parseArgs({ allowPositionals: true, options: { out: { type: 'string' }, name: { type: 'string', default: 'page' }, query: { type: 'string', multiple: true, default: [''] }, seconds: { type: 'string', default: '240' }, souls: { type: 'string', default: '6' },
  report: { type: 'boolean', default: false }, film: { type: 'boolean', default: false }, pause: { type: 'string' }, hit: { type: 'string', default: '30' }, miss: { type: 'string', default: '190' }, trips: { type: 'string', default: 'fixed' }, 'browser-cpus': { type: 'string' }, control: { type: 'string', multiple: true, default: [] }, 'allow-software': { type: 'boolean', default: false }, view: { type: 'string', default: 'eye=0,16,36&at=0,0,0' } } });
if (o.report) { if (o.pause) { for (const f of positionals) console.log(still(JSON.parse(readFileSync(f, 'utf8')))); process.exit(0); } console.log(report(positionals.map((f) => JSON.parse(readFileSync(f, 'utf8'))))); process.exit(0); }
const ROOT = process.cwd(), OUT = resolve(o.out), HIT = Number(o.hit), MISS = Number(o.miss), sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
const log = (s) => console.error(`[rig ${new Date().toISOString().slice(11, 19)}] ${s}`), of = (p) => import(pathToFileURL(join(ROOT, p)).href);
// a trip: fixed, or drawn from the public site's own (trips.json), the same row of draws in every run
const LIVE = o.trips === 'live' ? JSON.parse(readFileSync(new URL('./trips.json', import.meta.url), 'utf8')) : null; let seed = 8085;
const trip = (kind) => { if (!LIVE) return kind === 'hit' ? HIT : MISS; seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return LIVE[kind][Math.floor(seed / 2 ** 32 * LIVE[kind].length)]; };
mkdirSync(OUT, { recursive: true });
process.env.BRAIN_MODE = 'fake'; process.env.STREAM_TRACE = '1'; process.env.V2_SEED_SOULS = o.souls;
if (!process.env.V2_BIN || !process.env.V2_REPLICA_PKG) throw new Error('V2_BIN and V2_REPLICA_PKG name the engine (never built here)');
const { startOldPage } = await of('tools/playtest/arena/new-engine/old-page.mjs'), { worldArrived } = await of('tools/playtest/lib/arrival.mjs');
const { browsersPath, launchArgs, resolvePlaywright } = await of('tools/playtest/lib/platform.mjs'), { cbor, idText } = await of('tools/bench/capacity/viewers/v2-stats.mjs');
const PKG = resolve(process.env.V2_REPLICA_PKG), wire = await import(pathToFileURL(join(PKG, 'replica.js')).href);
wire.initSync({ module: readFileSync(join(PKG, 'replica_bg.wasm')) });

// ---- the Souls (as tools/bench/capacity/page/page.mjs walks them)
async function thingsOf({ world, page }) {
  const route = Object.values(JSON.parse(readFileSync(join(world.dir, 'routes.json'), 'utf8')).worlds)[0], base = new URL(route.stream, page);
  const file = async (f) => { const r = await fetch(new URL(f, base)); if (!r.ok) throw new Error(`${f}: ${r.status}`); return new Uint8Array(await r.arrayBuffer()); };
  let p = null;
  for (let i = 0; i < 240 && !(p?.generation && (p.newest ?? -1) >= 0); i++) { p = await file('pointer').then((b) => JSON.parse(wire.readPointer(b)), () => null); if (!(p?.newest >= 0)) await sleep(500); }
  const player = wire.StreamPlayer.fromBaseline(await file(`../../../headers/${p.header}`), await file(`g/${p.generation}/baseline`));
  for (let n = 0; n <= p.newest; n++) player.playDeferred(await file(`g/${p.generation}/${n}`));
  const where = new Map(JSON.parse(readFileSync(join(world.dir, 'genesis.facts.json'), 'utf8')).things.filter((t) => t.parent === null).map((t) => [t.id, t.world]));
  const out = cbor(player.snapshot()).flatMap((n) => { const origin = n.get(6)?.get?.(1), at = origin instanceof Uint8Array ? where.get(Buffer.from(origin).toString('utf8')) : undefined; return at ? [{ id: idText(n.get(1)), pos: at, origin: Buffer.from(origin).toString('utf8') }] : []; });
  player.free();
  return out;
}
function admit(world) {
  const file = join(world.dir, 'world/tokens'), own = readFileSync(file, 'utf8').trim(), seeded = readFileSync(join(world.dir, 'world/souls.tokens'), 'utf8').trim().split('\n');
  writeFileSync(file, [own, ...seeded.map((t) => `${t.slice(0, t.lastIndexOf('.'))} ${createHash('sha256').update(t).digest('hex')}`)].filter(Boolean).join('\n') + '\n');
}
const PAUSES = o.pause?.split(',').map(Number); let turn = 0, pair = 0;
// the film: the cable car sets off every 180 s + its way (world time is unix time, s); the walker leaves the door 15 s after,
// stands 3 s at the lower station as the car comes in, and walks back
const CAR = 'e_3a251341', DOOR = 'e_5546f74e', CAR_FIRST = 1798038562.5107, CAR_EVERY = 203.978653;
// every other trip comes down into the lower station
const DOWN = CAR_FIRST + CAR_EVERY, nextCar = (after) => DOWN + Math.ceil((after - DOWN) / (2 * CAR_EVERY)) * 2 * CAR_EVERY;
const film = { door: null, stop: null, wake: null, back: null, car: null };
const filmWait = () => { const now = Date.now() / 1000;
  if (turn === 1) { film.door = now; film.car = nextCar(now + 25); return Math.max(0, (film.car + 15 - now) * 1000); }
  if (turn === 2) { film.stop = now; return 3000; }
  film.back ??= now; return 3_600_000; };
function walkers(world, targets) {
  const meta = JSON.parse(readFileSync(join(world.dir, 'world/world.json'), 'utf8')), scope = Buffer.from(meta.souls_scope, 'hex');
  const tokens = readFileSync(join(world.dir, 'world/souls.tokens'), 'utf8').trim().split('\n'), counts = { signedIn: 0, sent: 0, refused: 0, ended: 0, closed: 0 };
  const stops = tokens.map((token) => {
    const counter = BigInt(/^soul-[0-9a-f]+-(\d+)\./.exec(token)[1]);
    let ws = null, seq = 0n, timer = null, step = 'hello', on = true, signed = false;
    const again = (ms) => { clearTimeout(timer); timer = setTimeout(walk, ms); };
    const walk = () => { if (!on || ws.readyState !== 1) return; ws.send(wire.wireIntent(scope, counter, 'world:walk', ++seq, new Uint8Array(), BigInt(Number.MAX_SAFE_INTEGER), PAUSES || o.film ? targets[pair % targets.length][turn++ % 2] : targets[Math.floor(Math.random() * targets.length)])); counts.sent++; again(o.film ? 900_000 : 90_000); };
    const open = () => {
      ws = new WebSocket(world.gateway); ws.binaryType = 'arraybuffer'; step = 'hello';
      ws.onopen = () => ws.send(wire.wireHello());
      ws.onmessage = (m) => {
        if (step === 'hello') { ws.send(wire.wireSignIn(token, new Uint8Array(), undefined)); step = 'outcome'; return; }
        if (typeof m.data === 'string' || !m.data.byteLength) return;
        const f = wire.wireFrame(new Uint8Array(m.data)).split(' ');
        if (f[0] === 'outcome' && step === 'outcome') { step = 'on'; if (!signed) { signed = true; counts.signedIn++; } again(Math.random() * 2000); return; }
        if (f[0] !== 'answer' || f[1] !== String(seq)) return;
        if (f[3] === '2') { counts.refused++; pair++; if (o.film) log(`film: a walk refused: ${f.join(' ')}`); } else if (f[3] === '1') counts.ended++; else if (f[3] !== '4') return;
        again(o.film ? filmWait() : PAUSES ? PAUSES[turn % PAUSES.length] : 300 + Math.random() * 1000);
      };
      ws.onclose = () => { clearTimeout(timer); if (on) { counts.closed++; timer = setTimeout(open, 1000 + Math.random() * 3000); } };
    };
    open();
    return () => { on = false; clearTimeout(timer); ws.close(); };
  });
  return { counts, stop: () => stops.forEach((f) => f()) };
}

// ---- the edge: stream.soul.game as the real one keeps files (a 200 for its max-age, never a 404), its trips added: a hit
// answers in HIT ms, a miss in MISS ms, of which the read at the origin falls in the middle. And the site's own front, whose
// stream reads (the page's look at the origin's pointer, #8096) take MISS ms.
const agent = new Agent({ keepAlive: true, maxSockets: 64 });
const up = (base, path, headers = {}) => new Promise((ok, no) => { const u = new URL(base); const r = request({ host: u.hostname, port: u.port, path, agent, headers }, (res) => { const c = []; res.on('data', (d) => c.push(d)); res.on('end', () => ok({ status: res.statusCode, headers: res.headers, body: Buffer.concat(c) })); res.on('error', no); }); r.on('error', no); r.end(); });
const keepFor = (s, cc = '') => (s !== 200 || /no-store|private|no-cache/.test(cc) ? 0 : Number(/max-age=(\d+)/.exec(cc)?.[1] ?? 0));
function edge(base, asks) {
  const store = new Map(), flight = new Map();
  const key = join(OUT, 'edge.key'), crt = join(OUT, 'edge.crt');
  if (!existsSync(crt)) execFileSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '2', '-subj', '/CN=stream.soul.game', '-keyout', key, '-out', crt], { stdio: 'ignore' });
  const server = createSecureServer({ key: readFileSync(key), cert: readFileSync(crt), allowHTTP1: true }, async (req, res) => {
    const path = req.url, came = Date.now(), a = { path, came, how: null, up: null, status: null, sent: null };
    if (path.startsWith('/s/')) asks.push(a);
    const range = req.headers.range, k = range ? `${path} ${range}` : path;
    let kept = store.get(k);
    if (kept && kept.until > came) { a.how = 'HIT'; await sleep(trip('hit')); }
    else {
      a.how = kept ? 'EXPIRED' : 'MISS';
      let f = flight.get(k);
      if (!f) flight.set(k, f = (async () => {
        const far = trip('miss'); await sleep(far / 2);
        const at = Date.now(), r = await up(base, path, range ? { range } : {});
        const s = keepFor(r.status, r.headers['cache-control']);
        await sleep(far / 2 - (Date.now() - at));
        const e = { ...r, at, until: Date.now() + s * 1000 };
        if (s > 0) store.set(k, e); else store.delete(k);
        return e;
      })().finally(() => flight.delete(k)));
      kept = await f.catch(() => null);
      a.up = kept?.at ?? null;
    }
    if (holding === 'network' && /\/\d+$/.test(path) && kept?.status === 200 && Number(/(\d+)$/.exec(path)[1]) % 16 === 5) { a.held = true; await sleep(700); }
    if (!kept) { res.writeHead(502, { 'access-control-allow-origin': '*', 'cache-control': 'no-store' }); res.end(); return; }
    const h = {}; for (const x of ['content-type', 'cache-control', 'etag', 'content-encoding', 'vary', 'content-range', 'accept-ranges']) if (kept.headers[x]) h[x] = kept.headers[x];
    a.status = kept.status; a.sent = Date.now();
    res.writeHead(kept.status, { ...h, 'access-control-allow-origin': '*', 'timing-allow-origin': '*', 'access-control-expose-headers': 'cf-cache-status', 'cf-cache-status': a.how });
    res.end(kept.body);
  });
  return new Promise((ok) => server.listen(0, new URL(base).hostname, () => ok({ server, port: server.address().port })));
}
function front(base, looks) {
  const u = new URL(base);
  const server = createServer(async (req, res) => {
    const slow = req.url.startsWith('/s/'), l = { path: req.url, came: Date.now(), sent: null };
    const far = slow ? trip('miss') : 0; if (slow) { looks.push(l); await sleep(far / 2); }
    const r = request({ host: u.hostname, port: u.port, path: req.url, method: req.method, headers: { ...req.headers, host: u.host }, agent }, async (x) => { if (slow) await sleep(far / 2); l.sent = Date.now(); res.writeHead(x.statusCode, x.headers); x.pipe(res); });
    r.on('error', () => { res.writeHead(502); res.end(); }); req.pipe(r);
  });
  server.on('upgrade', (req, s, head) => { const c = connect(Number(u.port), u.hostname, () => { c.write(`${req.method} ${req.url} HTTP/1.1\r\n${Object.entries({ ...req.headers, host: u.host }).map(([k, v]) => `${k}: ${v}`).join('\r\n')}\r\n\r\n`); c.write(head); s.pipe(c).pipe(s); }); const end = () => { s.destroy(); c.destroy(); }; s.on('error', end); c.on('error', end); });
  return new Promise((ok) => server.listen(0, new URL(base).hostname, () => ok({ server, port: server.address().port })));
}

// ---- when each part's file was there to be read, by looking for it every 4 ms in the folder the origin serves
const WATCH = `const { existsSync, readdirSync, statSync } = require('node:fs'), { join } = require('node:path');
const dir = process.argv[1]; let g = null, n = 0;
const gens = () => { try { return readdirSync(join(dir, 'g')).filter((x) => /^[0-9a-f]{64}$/.test(x)); } catch { return []; } };
const newest = () => gens().map((x) => [x, statSync(join(dir, 'g', x)).birthtimeMs || statSync(join(dir, 'g', x)).ctimeMs]).sort((a, b) => b[1] - a[1])[0]?.[0];
const known = new Set(gens()); g = newest(); while (existsSync(join(dir, 'g', g, String(n)))) n++;
process.send({ start: g, n }); let k = 0;
setInterval(() => { const now = Date.now();
  while (existsSync(join(dir, 'g', g, String(n)))) { process.send({ g, n, at: now }); n++; }
  if (++k % 5 === 0) for (const x of gens()) if (!known.has(x)) { known.add(x); process.send({ gen: x, at: now }); next = x; }
  if (next && existsSync(join(dir, 'g', next, '0'))) { while (existsSync(join(dir, 'g', g, String(n)))) { process.send({ g, n, at: now }); n++; } g = next; n = 0; next = null; }
}, 4); let next = null; process.on('disconnect', () => process.exit(0));`;

// ---- in the page: every frame, every part as the page's thread gets it, long tasks
const INIT = `(() => {
  const P = window.__rig = { on: false, frames: [], parts: [], samples: [], long: [], bodies: [], pointers: [] }, wall = () => performance.timeOrigin + performance.now();
  try { new PerformanceObserver((l) => { if (P.on) for (const e of l.getEntries()) P.long.push([performance.timeOrigin + e.startTime, e.duration]); }).observe({ type: 'longtask' }); } catch {}
  const W = window.Worker;
  window.Worker = class extends W { constructor(...a) { super(...a); let kept = null, passing = false, lastTo = Infinity; this.addEventListener('message', (e) => { const m = e.data; if (passing) return;
    const wakes = m?.t === 'part' && m.p.from > lastTo; if (m?.t === 'part') lastTo = m.p.to;
    if (P.on && (P.hold === 'page' && (kept || (m?.t === 'part' && m.p.number % 16 === 5)) || P.hold === 'waking' && (kept || wakes))) { e.stopImmediatePropagation(); if (kept) kept.push(m); else { kept = [m]; setTimeout(() => { const l = kept; kept = null; passing = true; for (const d of l) this.dispatchEvent(new MessageEvent('message', { data: d })); passing = false; }, P.hold === 'waking' ? 900 : 700); } } if (m?.t === 'pointer') { if (P.on) P.pointers.push([wall(), m.p.newestTo, m.p.quietUntil, m.p.asks?.asked ?? 0, m.p.asks?.early ?? 0]); return; } if (m?.t !== 'part') return;
    const p = m.p, at = wall(); P.parts.push([at, p.number, p.from, p.to]); for (const s of p.samples) P.samples.push([at, s[0], s[1], s[2], s[3], s[4], s[5], s[6]]); }); } };
  // how far the machine's clock is ahead of the page's own (the page's drifts from it by some ms over an hour)
  P.clock = () => { let d = Infinity; for (let i = 0; i < 4000; i++) d = Math.min(d, -(Date.now() - wall())); return [wall(), -d - 0.5]; };
  const ride = (e) => { const all = e?.transportFrame?.().entities ?? {}, out = []; for (const id in all) if (/balloon|#cabin-1$/.test(id)) { const q = all[id].p; out.push(id, Math.round(q[0] * 1e4) / 1e4, Math.round(q[1] * 1e4) / 1e4, Math.round(q[2] * 1e4) / 1e4); } return out; };
  const frame = () => {
    if (P.on) { const l = window.__soulsLive, v = window.__soulsV2, e = window.__soulsEntity, at = wall(), r = e?.residents?.() ?? [], xs = [];
      for (const b of r) { let i = P.bodies.indexOf(b.body); if (i < 0) i = P.bodies.push(b.body) - 1; xs.push(i, Math.round(b.p[0] * 1e4) / 1e4, Math.round(b.p[2] * 1e4) / 1e4); }
      P.frames.push([at, l.tick, l.target, l.newest, v.parts, v.newestTo, v.takes.serverTick, v.follow?.ticks ?? v.takes.playDelay, e?.depictedTick ?? null, xs, ride(e)]); }
    requestAnimationFrame(frame); };
  requestAnimationFrame(frame);
  const send = window.fetch, read = (m) => ['GET', 'HEAD', 'OPTIONS'].includes(String(m ?? 'GET').toUpperCase());
  window.fetch = function (input, init) { return read(init?.method ?? input?.method) ? send.apply(this, arguments) : Promise.resolve(new Response(null, { status: 204 })); };
  navigator.sendBeacon = () => true;
})();`;

const { chromium } = resolvePlaywright({ serverRoot: ROOT }) ?? {};
browsersPath();
let holding = '';   // the control of the run now going: what is held on purpose, every 16th part (8 s)
// the film's camera: beside the lower station, the walker 5 m away, the car behind her
const at = (position, target, fov) => ({ position, target, fov });
const POSES = [at([-14.2, 1.75, -133.2], [-9.2, 1.15, -137.0], 42), at([-5.2, 1.75, -131.2], [-9.4, 1.2, -137.2], 42), at([-9.6, 1.75, -130.6], [-9.2, 1.3, -137.5], 42)];
const SHOT = { schema: 'souls-shot/1', live: true, seconds: 1200, move: 'fixed', track: { schema: 'mars-camera-track/1', hz: 1, samples: [POSES[Number(process.env.POSE ?? 0)]] } };
async function filming(pg) {
  await pg.waitForFunction(() => !!window.__soulsShot, null, { timeout: 30_000 });
  await pg.evaluate(() => window.__soulsShot.play());
  while (film.door === null) await sleep(500);
  log(`film: at the door ${JSON.stringify(film)}, the car sets off in ${(film.car - Date.now() / 1000).toFixed(1)} s`);
  await sleep(4000); await pg.screenshot({ path: join(OUT, `${o.name}-pose.png`) });
  await sleep((film.car + 13 - Date.now() / 1000) * 1000);
  // a 2D copy of the picture after each frame, pushed to the recorder (tools/launch-video/capture.mjs's way)
  await pg.evaluate(() => { const c = document.querySelector('canvas[aria-label="Live 3D view of the world"]'), k = Object.assign(document.createElement('canvas'), { width: c.width, height: c.height }), d = k.getContext('2d', { alpha: false });
    const stream = k.captureStream(0), rec = new MediaRecorder(stream, { mimeType: ['video/webm;codecs=vp8', 'video/webm'].find((m) => MediaRecorder.isTypeSupported(m)), videoBitsPerSecond: 25e6 }), got = [], at = []; let on = true;
    rec.ondataavailable = (e) => got.push(e.data); const step = () => { if (!on) return; d.drawImage(c, 0, 0); stream.getVideoTracks()[0].requestFrame(); at.push([performance.timeOrigin + performance.now(), window.__soulsLive.tick]); requestAnimationFrame(step); };
    d.drawImage(c, 0, 0); rec.start(500); requestAnimationFrame(step);
    window.__film = async () => { on = false; await new Promise((r) => { rec.onstop = r; rec.stop(); }); const b = new Uint8Array(await new Blob(got).arrayBuffer()); let t = ''; for (let i = 0; i < b.length; i += 32768) t += String.fromCharCode(...b.subarray(i, i + 32768)); return { at, size: [k.width, k.height], webm: btoa(t) }; }; });
  await sleep((film.car + 33 - Date.now() / 1000) * 1000);
  const f = await pg.evaluate(() => window.__film());
  writeFileSync(join(OUT, `${o.name}.webm`), Buffer.from(f.webm, 'base64')); writeFileSync(join(OUT, `${o.name}-film.json`), JSON.stringify({ ...film, at: f.at, size: f.size }));
  log(`film: ${f.at.length} frames, ${f.size}, ${JSON.stringify(film)}`);
}
let page = null, walk = null, server = null, watcher = null, servers = [];
const end = async () => { walk?.stop(); watcher?.disconnect?.(); await page?.stop().catch(() => {}); await server?.close().catch(() => {}); servers.forEach((s) => s.close()); page = walk = server = watcher = null; };
for (const s of ['SIGINT', 'SIGTERM']) process.once(s, async () => { await end(); process.exit(143); });
try {
  page = await startOldPage({ template: 'worlds/templates/eden-2026.json', dir: join(OUT, 'world'), pkg: PKG, bin: resolve(process.env.V2_BIN), log, timeoutMs: 600_000 });
  const bf = join(OUT, 'world', 'binding.json'), binding = JSON.parse(readFileSync(bf, 'utf8'));
  writeFileSync(bf, JSON.stringify({ ...binding, streamOriginDefault: 'https://stream.soul.game' }));
  const things = await thingsOf(page), named = (x) => things.find((t) => t.origin === x)?.id;
  if (o.film && !(named(CAR) && named(DOOR))) throw new Error('the film finds no car or door');
  const all = things.filter((n) => { const m = Math.hypot(n.pos[0], n.pos[2]); return m > 3000 && m <= 30_000; });
  // stop and go: two groups of things 7 to 10 m apart, so that a walk takes about 5 s
  const pairs = all.flatMap((a, i) => all.slice(i + 1).filter((b) => { const d = Math.hypot(a.pos[0] - b.pos[0], a.pos[2] - b.pos[2]); return d >= 7000 && d <= 10_000; }).map((b) => [a.id, b.id, Math.hypot(a.pos[0], a.pos[2])])).sort((x, y) => x[2] - y[2]);
  const near = o.film ? [[named(DOOR), named(CAR)]] : PAUSES ? pairs.slice(0, 40) : all.map((n) => n.id);
  admit(page.world); await sleep(4000);
  walk = walkers(page.world, near);
  const asks = [], looks = [], files = [], gens = [];
  const e = await edge(page.base, asks), f = await front(page.base, looks); servers = [e.server, f.server];
  for (let i = 0; i < 60; i++) { if (/stream\.soul\.game/.test(await fetch(page.page, { headers: { accept: 'text/html' } }).then((r) => r.text()))) break; await sleep(500); if (i === 59) throw new Error('the page names no edge'); }
  const slugStream = JSON.parse(readFileSync(join(page.world.dir, 'routes.json'), 'utf8')).worlds[page.slug].stream, dir = join(page.world.dir, 'public', slugStream.replace(/^\/s\//, ''));
  watcher = spawn(process.execPath, ['-e', WATCH, dir], { stdio: ['ignore', 'inherit', 'inherit', 'ipc'] });
  watcher.on('message', (m) => { if (m.gen) gens.push(m); else if (m.at) files.push(m); });
  log(`world up: ${near.length} things to walk to; watching ${existsSync(dir)}`);
  await sleep(25_000); log(`walks ${JSON.stringify(walk.counts)}`);
  const gl = launchArgs({});
  server = await chromium.launchServer({ headless: true, args: [...gl.args, `--host-resolver-rules=MAP stream.soul.game:443 ${new URL(page.base).hostname}:${e.port}`, '--ignore-certificate-errors'] });
  if (o['browser-cpus']) { const kids = (pid) => { let t = ''; try { t = execFileSync('ps', ['-o', 'pid=', '--ppid', String(pid)], { encoding: 'utf8' }); } catch {} return t.trim().split(/\s+/).filter(Boolean).flatMap((k) => [k, ...kids(k)]); }; for (const pid of [String(server.process().pid), ...kids(server.process().pid)]) execFileSync('taskset', ['-a', '-c', '-p', o['browser-cpus'], pid], { stdio: 'ignore' }); }
  const browser = await chromium.connect(server.wsEndpoint());
  const p0 = await browser.newPage(), renderer = await p0.evaluate(() => { const g = document.createElement('canvas').getContext('webgl2'), x = g?.getExtension('WEBGL_debug_renderer_info'); return g ? String(g.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : g.RENDERER)) : 'none'; });
  await p0.close(); log(`renderer ${renderer}`);
  if (!o['allow-software'] && /none|swiftshader|llvmpipe|software/i.test(renderer)) throw new Error('a software renderer: void');
  for (const [i, query] of o.query.entries()) {
    seed = 8085; holding = o.control[i] ?? '';
    const ctx = await browser.newContext({ viewport: o.film ? { width: 960, height: 780 } : { width: 1280, height: 720 }, locale: 'en-US', ignoreHTTPSErrors: true });
    await ctx.addInitScript(INIT);
    if (o.film) await ctx.addInitScript(() => { const get = HTMLCanvasElement.prototype.getContext; HTMLCanvasElement.prototype.getContext = function (type, a) { return get.call(this, type, /webgl/.test(String(type)) ? { ...(a || {}), preserveDrawingBuffer: true } : a); }; });
    if (o.film) await ctx.route((u) => u.pathname === '/__lv/shot.json', (x) => x.fulfill({ contentType: 'application/json', body: JSON.stringify(SHOT) }));
    const pg = await ctx.newPage(), errors = [], net = [];
    pg.on('pageerror', (x) => errors.push(String(x?.message ?? x).slice(0, 200)));
    const note = (r) => { const u = new URL(r.url()); if (!u.pathname.startsWith('/s/')) return; const t = r.timing(); net.push({ path: u.pathname, own: u.hostname !== 'stream.soul.game', sent: t.startTime, answered: t.responseStart < 0 ? null : t.startTime + t.responseStart, done: t.responseEnd < 0 ? null : t.startTime + t.responseEnd }); };
    pg.on('requestfinished', note); pg.on('requestfailed', note);
    const url = new URL(page.page); url.port = f.port; url.search = [`hour=12:00`, o.film ? 'dpr=1&track=/__lv/shot.json' : '', o.view, query].filter(Boolean).join('&');
    await pg.goto(url.href, { waitUntil: 'domcontentloaded', timeout: 180_000 });
    await pg.waitForFunction(worldArrived, null, { timeout: 180_000, polling: 250 });
    await pg.waitForFunction(() => window.__soulsLive?.newest != null && window.__soulsV2?.newestTo != null, null, { timeout: 60_000, polling: 250 });
    await sleep(15_000);   // the first chunks and the people's models come in
    const load = [loadavg()[0]], from = { asks: asks.length, looks: looks.length, files: Math.max(0, files.length - 6), gens: gens.length }, began = new Date().toISOString();
    const c0 = await pg.evaluate(() => { window.__rig.on = true; return window.__rig.clock(); });
    // control: this run's own engine process is held for 700 ms every 8 s
    const holds = []; let hold = null;
    await pg.evaluate((h) => { window.__rig.hold = h; }, holding);
    if (holding === 'decoding') pg.on('request', (r) => { const n = /\/g\/[0-9a-f]{64}\/(\d+)$/.exec(r.url()); if (!n || Number(n[1]) % 16 !== 5) return; holds.push(Date.now()); for (const w of pg.workers()) void w.evaluate(() => { const t = performance.now(); while (performance.now() - t < 900); }).catch(() => {}); });
    if (holding === 'drawing') hold = setInterval(() => { holds.push(Date.now()); void pg.evaluate(() => { const t = performance.now(); while (performance.now() - t < 200); }).catch(() => {}); }, 8000);
    if (holding === 'world') { const pid = execFileSync('ps', ['-axo', 'pid=,pgid=,comm='], { encoding: 'utf8' }).split('\n').map((l) => /^\s*(\d+)\s+(\d+)\s+(.*)$/.exec(l)).filter((m) => m && Number(m[2]) === page.world.pid && /worldd$/.test(m[3])).map((m) => Number(m[1])); if (pid.length !== 1) throw new Error(`the run's engine: ${pid.length} found`);
      hold = setInterval(() => { holds.push(Date.now()); process.kill(pid[0], 'SIGSTOP'); setTimeout(() => process.kill(pid[0], 'SIGCONT'), 700); }, 8000); }
    if (o.film) await filming(pg); else await sleep(Number(o.seconds) * 1000);
    const d = await pg.evaluate(() => { const P = window.__rig, v = window.__soulsV2; P.on = false; return { c1: P.clock(), frames: P.frames, parts: P.parts, samples: P.samples, long: P.long, bodies: P.bodies, pointers: P.pointers, view: { error: v.error, lateParts: v.lateParts, lateSamples: v.lateSamples, direct: v.directAsks, early: v.earlyAsks, fallbacks: v.askFallbacks, looks: v.originLooks, lateTurns: v.lateTurns, unplaced: v.unplaced }, hidden: document.hidden, camera: document.querySelector('canvas[data-camera-mode]')?.dataset.cameraMode ?? null }; });
    if (hold) { clearInterval(hold); await sleep(800); }
    load.push(loadavg()[0]);
    await pg.screenshot({ path: join(OUT, `${o.name}-${i + 1}.png`) }).catch(() => {});
    await ctx.close();
    const run = { arm: `${o.name}${query ? ` ?${query}` : ''}`, n: i + 1, began, renderer, load, souls: Number(o.souls), trips: LIVE ? 'live' : `${HIT} / ${MISS} ms`, seconds: Number(o.seconds), errors, net, asks: asks.slice(from.asks), lookups: looks.slice(from.looks), files: files.slice(from.files), gens: gens.slice(from.gens), walks: { ...walk.counts }, control: holding, holds, c0, ...d };
    const file = join(OUT, `${o.name}-${i + 1}.json`); writeFileSync(file, JSON.stringify(run));
    log(`run ${run.arm} #${i + 1}: ${d.frames.length} frames, ${d.parts.length} parts, ${d.samples.length} samples, ${files.length} files seen, load ${load.map((x) => x.toFixed(1))}, errors ${errors.length}, ${d.view.error ?? 'no stream error'} -> ${file}`);
    if (!o.film) console.log(o.pause ? still(run) : report([run])); console.log();
  }
  const wl = readFileSync(join(page.world.dir, 'logs/worldd.log'), 'utf8').split('\n').filter((l) => /^stream-trace (part|step)/.test(l)); writeFileSync(join(OUT, `${o.name}-trace.log`), wl.join('\n'));
} finally { await end(); }
process.exit(0);
