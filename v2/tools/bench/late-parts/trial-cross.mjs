// Trial only (#9789): how long after a new generation's first part is there the page asks for it. One world, the page's
// own reader (worker.ts, under Node, a process each), and between them a stand-in for the edge and for the site's own
// origin, with trips as one viewer of the public site had them. Two engines: before and after #9666.
import { execFileSync, spawn } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, openSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { join, normalize } from 'node:path';
import { pathToFileURL } from 'node:url';
const root = process.cwd(), sleep = (ms) => new Promise((ok) => setTimeout(ok, Math.max(0, ms)));
const HIT = [23,23,23,24,24,24,24,24,24,24,25,25,25,25,25,25,25,25,25,26,26,26,26,26,27,27,28,28,28,28,28,28,28,29,29,29,29,30,30,30,30,31,31,31,32,32,32,33,33,33,34,34,34,34,35,35,38,38,38,39,39,39,40,40,41,44,45,45,46,46,46,46,48,50,51,52,55,56,56,56,57,58,59,61,61,61,61,63,65,65,66,69,69,70,70,71,72,74,78,79,82,83,85,86,88,89,92,92,95,99,100,101,101,102,103,105,105,108,110,111,112,114,115,116,118,119,119,121,121,124,126,129,130,142,148,149,152,154,156,171,189,189,200,230,247,271,290];
const MISS = [178,180,181,183,183,185,185,187,189,192,196,197,197,197,201,206,213,216,217,217,218,219,221,223,225,227,239,239,240,242,246,253,256,271,273,280,298,331,612];

if (process.argv[2] === '--viewer') {
  const [world, pkg, page, out, seedText] = process.argv.slice(3);
  const { hookOnce } = await import(pathToFileURL(join(root, 'tools/playtest/observer/new-engine/stream.mjs')).href);
  hookOnce(pkg);
  let seed = Number(seedText);
  const draw = (a) => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return a[Math.floor(seed / 2 ** 32 * a.length)]; };
  const files = globalThis.fetch, asks = [], kept = new Map(), flying = new Map(), said = [], parts = [];
  const read = (path, range) => {
    const f = normalize(join(world, path));
    if (!f.startsWith(join(world, 'views')) || !existsSync(f) || !statSync(f).isFile()) return { status: 404 };
    const body = readFileSync(f), r = /^bytes=(\d+)-(\d+)$/.exec(range ?? '');
    return r ? { status: 206, body: body.subarray(Number(r[1]), Number(r[2]) + 1) } : { status: 200, body };
  };
  const far = async (path, range) => { const ms = draw(MISS); await sleep(ms / 2); const got = read(path, range), at = Date.now(); await sleep(ms / 2); return { ...got, at }; };
  globalThis.fetch = async (input, init) => {
    const url = new URL(String(input instanceof Request ? input.url : input));
    if (!url.host.endsWith('.example.invalid')) return files(input, init);
    const path = decodeURIComponent(url.pathname), range = new Headers(init?.headers).get('range') ?? undefined, a = { t: Date.now(), site: url.host.startsWith('site'), path: path.replace(/^.*\/(g\/[0-9a-f]{12})[0-9a-f]*\//, '$1/').replace(/^.*\//, (x) => (/g\/[0-9a-f]{12}\/$/.test(x) ? x.slice(x.indexOf('g/')) : '')) };
    asks.push(a);
    let got;
    if (a.site) got = await far(path, range);
    else {
      const k = `${path} ${range ?? ''}`, have = kept.get(k);
      if (have && have.until > a.t) { await sleep(draw(HIT)); got = have.got; a.hit = true; }
      else {
        let f = flying.get(k);
        if (!f) flying.set(k, f = far(path, range).then((g) => { if (g.status !== 404) kept.set(k, { got: g, until: Date.now() + (path.endsWith('/pointer') ? 1000 : 1e9) }); return g; }).finally(() => flying.delete(k)));
        got = await f;
      }
    }
    a.done = Date.now(); a.status = got.status; a.read = got.at;
    return new Response(got.status === 404 ? null : got.body, { status: got.status });
  };
  const stream = `https://edge.example.invalid/${JSON.parse(readFileSync(join(world, 'views/world.json'), 'utf8')).stream}`;
  const self = { onmessage: null, location: { origin: 'https://site.example.invalid' }, postMessage: (m) => {
    if (m.t === 'part') parts.push([Date.now(), m.p.number, m.p.from, m.p.to]);
    else if (['error', 'out-of-step', 'format'].includes(m.t)) said.push(`${m.t}: ${m.message ?? m.format ?? `waits ${m.waits}`}`.slice(0, 300));
  } };
  globalThis.self = self;
  await import(pathToFileURL(page).href);
  self.onmessage({ data: { stream } });
  process.on('message', () => { writeFileSync(out, JSON.stringify({ asks, parts, said })); process.exit(0); });
  await new Promise(() => {});
}
if (process.argv[2] === '--watch') {   // when the pointer first names each generation
  const [world, pkg, out] = process.argv.slice(3), wire = await import(pathToFileURL(join(pkg, 'replica.js')).href); wire.initSync({ module: readFileSync(join(pkg, 'replica_bg.wasm')) });
  const at = join(world, JSON.parse(readFileSync(join(world, 'views/world.json'), 'utf8')).stream, 'pointer'), named = []; let ino = 0, gen = null;
  setInterval(() => { try { const s = statSync(at); if (s.ino === ino) return; ino = s.ino; const p = JSON.parse(wire.readPointer(readFileSync(at))); if (p.generation !== gen) { gen = p.generation; named.push([gen, Date.now(), s.ctimeMs, p.newest]); } } catch { /* between two names */ } }, 2);
  process.on('message', () => { writeFileSync(out, JSON.stringify(named)); process.exit(0); });
  await new Promise(() => {});
}

const [facts, out, old, now, pkg, kinds, pages, seconds = '200', size = '40'] = process.argv.slice(2);
const start = (name, cmd, args, env = {}, stdio = []) => { const fd = openSync(join(out, `${name}.log`), 'a'); const p = spawn(cmd, args, { stdio: ['ignore', fd, fd, ...stdio], env: { ...process.env, ...env } }); p.gone = new Promise((ok) => p.on('exit', (c, s) => { p.over = `${c}/${s}`; ok(); })); return p; };
const log = (name) => { try { return readFileSync(join(out, `${name}.log`), 'utf8'); } catch { return ''; } };
const until = async (p, name, re) => { for (let i = 0; i < 1800; i++) { const m = re.exec(log(name)); if (m) return m; if (p.over) break; await sleep(100); } throw new Error(`${name}: no ${re}: ${log(name).slice(-800)}`); };
const stop = async (p) => { if (p.over) return; p.kill('SIGTERM'); await Promise.race([p.gone, sleep(20_000)]); if (!p.over) p.kill('SIGKILL'); await p.gone; };
mkdirSync(out, { recursive: true });
cpSync(kinds, join(out, 'entries'), { recursive: true });
const mid = (v) => [...v].sort((a, b) => a - b)[Math.floor(v.length / 2)], pct = (v, p) => [...v].sort((a, b) => a - b)[Math.min(v.length - 1, Math.floor(v.length * p))];
const line = (name, v) => console.log(`  ${name.padEnd(62)} n ${String(v.length).padStart(4)}  mean ${(v.reduce((a, b) => a + b, 0) / v.length).toFixed(0).padStart(5)}  median ${mid(v)?.toFixed(0).padStart(5)}  95% ${pct(v, 0.95)?.toFixed(0).padStart(5)}  worst ${Math.max(...v).toFixed(0).padStart(5)}  under 50: ${v.filter((x) => x < 50).length}`);

for (const [name, bin] of [['before #9666 (0.197)', old], ['with #9666', now]]) {
  const key = bin.split('/').at(-1), world = join(out, `world-${key}`), sock = join(out, `${key}.sock`);
  execFileSync(join(old, 'worldd'), ['seed', '--facts', facts, '--dir', world, '--souls', '6', '--at', '0,0', '--entries', join(out, 'entries')], { stdio: ['ignore', 'ignore', 'inherit'] });
  const w = start(`w-${key}`, join(bin, 'worldd'), ['serve', '--dir', world, '--socket', sock], { SOULS_STREAM_GENERATION_PARTS: size, SOULS_STREAM_PRUNE_GRACE_S: '86400' });
  await until(w, `w-${key}`, /listening /);
  const g = start(`g-${key}`, join(bin, 'gatewayd'), ['--listen', 'localhost:0', '--world', sock, '--tokens', join(world, 'tokens'), '--build', `1220${'0'.repeat(64)}`, '--entries', join(world, 'entries')]);
  const [, address] = await until(g, `g-${key}`, /listening (\S+)/), acts = [];
  for (let i = 0; i * 3 < Number(seconds) + 60; i++) for (let a = 0; a < 6; a++) acts.push(`${Math.round((i * 3 + a * 0.3) * 1000)} ${a} walk eden:walk`);
  writeFileSync(join(out, `s-${key}.txt`), `# walks\n${acts.join('\n')}\n`); mkdirSync(join(out, `d-${key}`));
  writeFileSync(join(out, `t-${key}`), readFileSync(join(world, 'souls.tokens')));
  const d = start(`d-${key}-log`, join(old, 'driver'), ['--schedule', join(out, `s-${key}.txt`), '--dir', join(out, `d-${key}`), '--remote', `ws://${address}`, '--tokens', join(out, `t-${key}`), '--speech']);
  await sleep(20_000);
  const ipc = [...pages.split(',').entries()].flatMap(([i, page]) => [0, 1].map((k) => ({ page: page.split('=')[0], out: join(out, `v-${key}-${i}-${k}.json`), p: start(`v-${key}-${i}-${k}`, process.execPath, [process.argv[1], '--viewer', world, pkg, join(root, page.split('=')[1]), join(out, `v-${key}-${i}-${k}.json`), String(8085 + k)], {}, ['ipc']) })));
  const eye = start(`eye-${key}`, process.execPath, [process.argv[1], '--watch', world, pkg, join(out, `eye-${key}.json`)], {}, ['ipc']);
  await sleep(Number(seconds) * 1000);
  for (const p of [...ipc.map((x) => x.p), eye]) { p.send('done'); await Promise.race([p.gone, sleep(10_000)]); }
  await stop(d); await stop(g); await stop(w);
  const dir = join(world, JSON.parse(readFileSync(join(world, 'views/world.json'), 'utf8')).stream, 'g'), there = (gen, n) => { try { return statSync(join(dir, gen, String(n))).ctimeMs; } catch { return null; } };
  const full = new Map(readdirSync(dir).map((x) => [x.slice(0, 12), x])), named = new Map(JSON.parse(readFileSync(join(out, `eye-${key}.json`), 'utf8')).map(([gen, at]) => [gen, at]));
  const files = [...full.values()].map((gen) => ({ gen, first: there(gen, 0), parts: readdirSync(join(dir, gen)).filter((x) => /^\d+$/.test(x)).length })).filter((x) => x.first).sort((a, b) => a.first - b.first);
  console.log(`\n== the engine ${name}: ${files.length} generations of ${size} parts, load ${readFileSync('/proc/loadavg', 'utf8').trim()}`);
  const turns = files.slice(1).map((x, i) => ({ ...x, last: there(files[i].gen, files[i].parts - 1), named: named.get(x.gen) })).filter((x) => x.named && x.last);
  line("the world names it, before its first part's file is there", turns.map((x) => x.first - x.named));
  line("the old one's last file is there, before the new one's first", turns.map((x) => x.first - x.last));
  for (const page of new Set(ipc.map((x) => x.page))) {
    const got = ipc.filter((x) => x.page === page).map((x) => JSON.parse(readFileSync(x.out, 'utf8')));
    console.log(` page: ${page}; says ${JSON.stringify(got.flatMap((x) => x.said).slice(0, 4))}`);
    const cross = [], rest = [], has = [], restHas = [], looks = [], from = [];
    for (const v of got) for (const x of turns) {
      const id = x.gen.slice(0, 12), a = v.asks.find((q) => q.path === `g/${id}/0`), i = v.parts.findIndex((q, k) => q[1] === 0 && k > 0 && Math.abs(q[0] - x.first) < 5000);
      if (!a || i < 0) continue;
      cross.push(a.t - x.first); has.push(v.parts[i][0] - x.first); looks.push(v.asks.filter((q) => q.site && q.t > x.first - 1500 && q.t < x.first + 1500).length); from.push(x.first - (v.asks.filter((q) => q.site && q.t < a.t).at(-1)?.t ?? NaN));
    }
    for (const v of got) for (const q of v.asks) { const m = /^g\/([0-9a-f]{12})\/(\d+)$/.exec(q.path); if (!m || m[2] === '0' || q.status === 404) continue; const f = there(full.get(m[1]), m[2]); if (f) { rest.push(q.t - f); restHas.push(q.done - f); } }
    line('a new generation: from the file to the ask', cross); line('  and until the page has played it', has); line('  the origin was asked for the pointer, times', looks);
    line('any other part: from the file to the ask that brought it', rest); line('  and until its answer', restHas);
    console.log(`  asks to the origin's own pointer in all: ${got.reduce((n, v) => n + v.asks.filter((q) => q.site).length, 0)}; "not there": ${got.reduce((n, v) => n + v.asks.filter((q) => q.status === 404 && /^g\/[0-9a-f]+\/\d+$/.test(q.path)).length, 0)}`);
    console.log(`  each: ${cross.map((c) => c.toFixed(0)).join(' ')}`);
  }
}
