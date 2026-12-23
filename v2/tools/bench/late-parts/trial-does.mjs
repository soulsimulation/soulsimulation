// Trial only (#9803): Souls that do things and do not only walk. How many parts of the public stream the writer makes
// whole, why, and when each part's file is there, with the build before the change and with it: one world each, in turn.
import { execFileSync, spawn } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, openSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
const [facts, out, drive, pkg, kinds, arms, seconds = '600'] = process.argv.slice(2), root = process.cwd(), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const start = (name, cmd, args, env = {}) => { const fd = openSync(join(out, `${name}.log`), 'a'); const p = spawn(cmd, args, { stdio: ['ignore', fd, fd], env: { ...process.env, ...env } }); p.gone = new Promise((ok) => p.on('exit', (c, s) => { p.over = `${c}/${s}`; ok(); })); return p; };
const log = (name) => { try { return readFileSync(join(out, `${name}.log`), 'utf8'); } catch { return ''; } };
const until = async (p, name, re) => { for (let i = 0; i < 1800; i++) { const m = re.exec(log(name)); if (m) return m; if (p.over) break; await sleep(100); } throw new Error(`${name}: no ${re}: ${log(name).slice(-800)}`); };
const stop = async (p) => { if (p.over) return; p.kill('SIGTERM'); await Promise.race([p.gone, sleep(20_000)]); if (!p.over) p.kill('SIGKILL'); await p.gone; };
mkdirSync(out, { recursive: true }); cpSync(kinds, join(out, 'entries'), { recursive: true });
const { decode } = await import(pathToFileURL(join(root, 'apps/web/node_modules/cborg/cborg.js')).href);
const wire = await import(pathToFileURL(join(pkg, 'replica.js')).href); wire.initSync({ module: readFileSync(join(pkg, 'replica_bg.wasm')) });
const map = (b) => decode(b, { useMaps: true }), hex = (b) => Buffer.from(b).toString('hex'), text = ([a, c]) => `${hex(a)}-${c}`, plain = (n) => String(n.get(2)).split('@')[0];
const place = new Map(JSON.parse(readFileSync(facts, 'utf8')).things.map((t) => [t.id, t.world]));
const pct = (v, p) => [...v].sort((a, b) => a - b)[Math.min(v.length - 1, Math.floor(v.length * p))], mean = (v) => v.reduce((a, b) => a + b, 0) / (v.length || 1);

function soulOf(token, scope) {
  const counter = BigInt(/^soul-[0-9a-f]+-(\d+)\./.exec(token)[1]); let ws, seq = 0n, waits = null, signed = false;
  return {
    join: (address) => new Promise((ok, no) => {
      let step = 'hello'; ws = new WebSocket(`ws://${address}/v2/ws`); ws.binaryType = 'arraybuffer';
      ws.onopen = () => ws.send(wire.wireHello()); ws.onerror = () => {}; ws.onclose = () => { if (!signed) no(new Error('not signed in')); };
      ws.onmessage = (m) => {
        if (step === 'hello') { ws.send(wire.wireSignIn(token, new Uint8Array(), undefined)); step = 'outcome'; return; }
        if (typeof m.data === 'string' || !m.data.byteLength) return;
        const f = wire.wireFrame(new Uint8Array(m.data)).split(' ');
        if (f[0] === 'outcome' && step === 'outcome') { step = 'on'; signed = true; return ok(); }
        if (f[0] === 'answer' && waits && f[1] === String(seq) && ['1', '2', '4'].includes(f[3])) { const w = waits; waits = null; w(f.slice(3)); }
      };
    }),
    leave: () => ws.close(),
    ask: (verb, target) => Promise.race([new Promise((ok) => { waits = ok; ws.send(wire.wireIntent(scope, counter, verb, ++seq, new Uint8Array(), BigInt(Number.MAX_SAFE_INTEGER), target, undefined, undefined, undefined)); }), sleep(60_000).then(() => ['no answer'])]),
  };
}
// what five Souls do, over and over; six more walk, speak, sit and wave
const DO = [['eden:wardrobe', ['eden:open', 'eden:close']], ['eden:fridge', ['eden:open', 'eden:close']], ['eden:piano', ['eden:play', 'eden:stop']], ['eden:microphone', ['eden:sing', 'eden:stop_singing']], ['eden:wardrobe', ['eden:open', 'eden:hide_in', 'eden:step_out', 'eden:close']]];
const table = [];
for (const [k, [name, bin]] of arms.split(',').map((x) => x.split('=')).entries()) {
  const world = join(out, `world${k}`), sock = join(out, `${k}.sock`);
  execFileSync(join(drive, 'worldd'), ['seed', '--facts', facts, '--dir', world, '--souls', '11', '--at', '0,0', '--entries', join(out, 'entries')], { stdio: ['ignore', 'ignore', 'inherit'] });
  const w = start(`w${k}`, join(bin, 'worldd'), ['serve', '--dir', world, '--socket', sock], { SOULS_STREAM_PRUNE_GRACE_S: '86400', STREAM_TRACE: '1', STREAM_PROFILE: '1' });
  await until(w, `w${k}`, /listening /);
  const g = start(`g${k}`, join(bin, 'gatewayd'), ['--listen', 'localhost:0', '--world', sock, '--tokens', join(world, 'tokens'), '--build', `1220${'0'.repeat(64)}`, '--entries', join(world, 'entries')]);
  const [, address] = await until(g, `g${k}`, /listening (\S+)/);
  const tokens = readFileSync(join(world, 'souls.tokens'), 'utf8').trim().split('\n'), scope = Buffer.from(JSON.parse(readFileSync(join(world, 'world.json'), 'utf8')).souls_scope, 'hex');
  const dir = join(world, JSON.parse(readFileSync(join(world, 'views/world.json'), 'utf8')).stream), gens = () => readdirSync(join(dir, 'g')).filter((x) => /^[0-9a-f]{64}$/.test(x)).map((id) => ({ id, at: statSync(join(dir, 'g', id, 'baseline')).ctimeMs })).sort((a, b) => a.at - b.at);
  const header = readFileSync(join(dir, '../../../headers', JSON.parse(wire.readPointer(readFileSync(join(dir, 'pointer')))).header));
  await sleep(4000);
  const p = wire.StreamPlayer.fromBaseline(header, readFileSync(join(dir, 'g', gens().at(-1).id, 'baseline')));
  for (let n = 0; existsSync(join(dir, 'g', gens().at(-1).id, String(n))); n++) p.play(readFileSync(join(dir, 'g', gens().at(-1).id, String(n))));
  const nodes = map(p.snapshot()); p.free();
  const of = (kind) => nodes.filter((n) => plain(n) === kind).map((n) => ({ id: text(n.get(1)), at: place.get(Buffer.from(n.get(6)?.get(1) ?? []).toString('utf8')) })).filter((b) => b.at).sort((a, b) => Math.hypot(a.at[0], a.at[2]) - Math.hypot(b.at[0], b.at[2]));
  writeFileSync(join(out, `t${k}`), `${tokens.slice(5).join('\n')}\n`);
  const what = [['walk', 'eden:walk'], ['say', 'eden:say'], ['walk', 'eden:walk'], ['sit-ground', 'eden:sit-ground'], ['gesture', 'eden:wave']], acts = [];
  for (let i = 0; i * 3 < Number(seconds) + 40; i++) for (let a = 0; a < 6; a++) { const [kind, verb] = what[(i + a) % what.length]; acts.push(`${Math.round((i * 3 + a * 0.3) * 1000)} ${a} ${kind} ${verb}`); }
  writeFileSync(join(out, `s${k}.txt`), `# mixed\n${acts.join('\n')}\n`); mkdirSync(join(out, `d${k}`));
  const d = start(`drive${k}`, join(drive, 'driver'), ['--schedule', join(out, `s${k}.txt`), '--dir', join(out, `d${k}`), '--remote', `ws://${address}`, '--tokens', join(out, `t${k}`), '--speech']);
  let on = true; const did = new Map(), said = new Map(), count = (m, x) => m.set(x, (m.get(x) ?? 0) + 1);
  const souls = DO.map((_, i) => soulOf(tokens[i], scope)); for (const s of souls) await s.join(address);
  const used = new Set(), loops = DO.map(async ([kind, verbs], i) => {
    for (const t of of(kind).slice(0, 12)) {   // one it can walk to and use
      if (used.has(t.id) || !on) continue; used.add(t.id);
      const to = await souls[i].ask('world:walk', t.id); if (to[0] !== '1') { count(said, `walk to ${kind}: ${to.join(' ').slice(0, 60)}`); continue; }
      const first = await souls[i].ask(verbs[0], t.id); if (first[0] !== '1') { count(said, `${verbs[0]}: ${first.join(' ').slice(0, 60)}`); continue; }
      count(did, verbs[0]);
      for (let n = 1; on; n++) { await sleep(8000); if (!on) break; const v = verbs[n % verbs.length], a = await souls[i].ask(v, t.id); if (a[0] === '1') count(did, v); else count(said, `${v}: ${a.join(' ').slice(0, 60)}`); }
      return;
    }
  });
  await sleep(45_000);   // everybody has come, and each Soul's body is made
  const from = Date.now(), had = new Map(did); await sleep(Number(seconds) * 1000); const to = Date.now(), load = readFileSync('/proc/loadavg', 'utf8').trim(), end = new Map(did);
  on = false; await Promise.race([Promise.all(loops), sleep(5000)]); for (const s of souls) s.leave();
  await stop(d); await stop(g); await stop(w);
  const l = log(`w${k}`), cuts = [...l.matchAll(/^stream-trace part (\d+) \[(-?\d+), (-?\d+)\] ms, \d+ entries, (whole|by rows): .*?handed to its writer in (\d+) ms/gm)].map((m) => ({ n: m[1], to: Number(m[3]), how: m[4], ms: Number(m[5]) })).filter((c) => c.to > from && c.to < to);
  const causes = new Map(); for (const m of l.matchAll(/^public-stream profile: .*? structural-by \{([^}]*)\}/gm)) for (const c of m[1].matchAll(/"([^"]+)": (\d+)/g)) causes.set(c[1], (causes.get(c[1]) ?? 0) + Number(c[2]));
  const late = new Map();   // the end of a part's half second -> when its file was there after it
  for (const x of gens()) { const at = join(dir, 'g', x.id), q = wire.StreamPlayer.fromBaseline(header, readFileSync(join(at, 'baseline'))); for (let n = 0; existsSync(join(at, String(n))); n++) { const e = JSON.parse(q.playDeferred(readFileSync(join(at, String(n))))).to / 1000; if (e > from && e < to) late.set(Math.floor(e), statSync(join(at, String(n))).ctimeMs - e); } q.free(); }
  const whole = cuts.filter((c) => c.how === 'whole'), rows = cuts.filter((c) => c.how !== 'whole'), of1 = (v) => (v.length ? `mean ${mean(v).toFixed(0)}, worst ${Math.max(...v).toFixed(0)}` : 'none'), all = [...late.values()], lateOf = (cs) => cs.map((c) => late.get(c.to)).filter((x) => x !== undefined), per = 600_000 / (to - from);
  const acted = [...end].map(([v, n]) => `${v} ${n - (had.get(v) ?? 0)}`).join(', ');
  console.log(`\n== ${name}, ${((to - from) / 1000).toFixed(0)} s, load ${load}\n  the five did: ${acted}\n  refused: ${[...said].map(([v, n]) => `${v} x${n}`).join('; ') || 'nothing'}`);
  console.log(`  parts ${all.length}; made whole ${whole.length} (${(whole.length * per).toFixed(0)} in ten minutes), writer's ms ${of1(whole.map((c) => c.ms))}; row by row ${rows.length}, writer's ms ${of1(rows.map((c) => c.ms))}`);
  console.log(`  reasons, from the world's start to its end: ${[...causes].map(([a, n]) => `${a} ${n}`).join('; ')}`);
  console.log(`  a part's file is there after its half second, ms: median ${pct(all, 0.5)?.toFixed(0)}, 95% ${pct(all, 0.95)?.toFixed(0)}, 99% ${pct(all, 0.99)?.toFixed(0)}, latest ${Math.max(...all).toFixed(0)}; over 250 ms: ${all.filter((x) => x > 250).length}; of the parts made whole: ${of1(lateOf(whole))}`);
  console.log(`  the ten latest: ${[...late].sort((a, b) => b[1] - a[1]).slice(0, 10).map(([e, x]) => `${x.toFixed(0)} (${cuts.find((c) => c.to === e)?.how ?? '?'})`).join(', ')}`);
  table.push([name, (whole.length * per).toFixed(0), Math.max(...all).toFixed(0)]);
}
console.log(`\nparts made whole in ten minutes, and the latest part: ${table.map(([n, w, l]) => `${n} ${w}, ${l} ms`).join('; ')}`);
