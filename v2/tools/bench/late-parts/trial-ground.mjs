// Trial only: what makes a cut of the public stream whole, from the writer's own profile and from the parts; and how often a stream's part names the open ground as changed, what in the part does it, whether the ground's
// terrain goes out again with it, and what it costs the writer and a reader. One world of Eden, N Souls walking.
//   node trial-ground.mjs <facts> <out> <bin> <pkg> <kinds> <souls> <seconds>
import { execFileSync, spawn } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, openSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
const [facts, out, bin, pkg, kinds, soulsText, secondsText] = process.argv.slice(2), souls = Number(soulsText), seconds = Number(secondsText), root = process.cwd(), world = join(out, 'world');
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms)), hex = (b) => Buffer.from(b).toString('hex');
const { decode, encode } = await import(pathToFileURL(join(root, 'apps/web/node_modules/cborg/cborg.js')).href);
const { unpack } = await import(pathToFileURL(join(root, 'apps/web/src/v2-engine/source/sound-record.ts')).href);
const wire = await import(pathToFileURL(join(pkg, 'replica.js')).href); wire.initSync({ module: readFileSync(join(pkg, 'replica_bg.wasm')) });
mkdirSync(out, { recursive: true });
const start = (name, cmd, args, env = {}) => { const fd = openSync(join(out, `${name}.log`), 'a'); const p = spawn(cmd, args, { stdio: ['ignore', fd, fd], env: { ...process.env, ...env } }); p.gone = new Promise((ok) => p.on('exit', (c) => { p.over = true; ok(c); })); return p; };
const log = (name) => { try { return readFileSync(join(out, `${name}.log`), 'utf8'); } catch { return ''; } };
const until = async (p, name, re) => { for (let i = 0; i < 1800; i++) { const m = re.exec(log(name)); if (m) return m; if (p.over) break; await sleep(100); } throw new Error(`${name}: no ${re}: ${log(name).slice(-600)}`); };
const stop = async (p) => { if (p.over) return; p.kill('SIGTERM'); await Promise.race([p.gone, sleep(20_000)]); if (!p.over) p.kill('SIGKILL'); await p.gone; };
const map = (b) => decode(b, { useMaps: true }), idOf = (v) => (Array.isArray(v) && v.length === 2 && v[0] instanceof Uint8Array && v[0].length === 16 && !(v[1] instanceof Uint8Array) ? `${hex(v[0])}.${v[1]}` : null);

const entries = join(out, 'entries'); cpSync(kinds, entries, { recursive: true });
execFileSync(join(bin, 'worldd'), ['seed', '--facts', facts, '--dir', world, '--souls', String(souls), '--at', '0,0', '--entries', entries], { stdio: ['ignore', 'ignore', 'inherit'] });
const w = start('world', join(bin, 'worldd'), ['serve', '--dir', world, '--socket', join(out, 'w.sock')], { STREAM_TRACE: '1', STREAM_PROFILE: '1', SOULS_STREAM_GENERATION_PARTS: '100000', SOULS_STREAM_PRUNE_GRACE_S: '86400' });
await until(w, 'world', /listening /);
const g = start('gateway', join(bin, 'gatewayd'), ['--listen', 'localhost:0', '--world', join(out, 'w.sock'), '--tokens', join(world, 'tokens'), '--build', `1220${'0'.repeat(64)}`, '--entries', join(world, 'entries')]);
const [, address] = await until(g, 'gateway', /listening (\S+)/);
const dir = join(world, JSON.parse(readFileSync(join(world, 'views/world.json'), 'utf8')).stream);
// the generation the pointer names, once its whole state has the ground's terrain; its parts so far are played
const fieldsOf = (n) => [...n.values()].find((v) => v instanceof Map && v.has(25) && Array.isArray(v.get(25)) && v.get(25)[0]?.[2] instanceof Uint8Array);
let at, player, first, version, tried = '';
for (let i = 0; i < 120 && !player; i++) {
  await sleep(500);
  try {
    const pointer = JSON.parse(wire.readPointer(readFileSync(join(dir, 'pointer')))); at = join(dir, 'g', pointer.generation);
    const p = wire.StreamPlayer.fromBaseline(readFileSync(join(dir, '../../../headers', pointer.header)), readFileSync(join(at, 'baseline')));
    for (first = 0; first <= (pointer.newest ?? -1); first++) version = JSON.parse(p.play(readFileSync(join(at, String(first))))).version;
    const has = map(p.snapshot()); tried = `${has.length} nodes, newest ${pointer.newest}`;
    if (version !== undefined && has.some(fieldsOf)) player = p;
  } catch (e) { tried = String(e).slice(0, 200); }
}
if (!player) throw new Error(`no whole state of the world: ${tried}; ${log('world').slice(-600)}`);

// where the Souls walk to: what stands on the open ground within 30 m of the middle, as L6's measurement has it
const place = new Map(JSON.parse(readFileSync(facts, 'utf8')).things.filter((t) => t.parent === null).map((t) => [t.id, t.world]));
const near = map(player.snapshot()).flatMap((n) => { const o = n.get(6)?.get?.(1), p = o instanceof Uint8Array ? place.get(Buffer.from(o).toString('utf8')) : undefined; return p && Math.hypot(p[0], p[2]) <= 30_000 ? [n.get(1)] : []; }).map(([s, c]) => `${hex(s)}-${c}`);
const scope = Buffer.from(JSON.parse(readFileSync(join(world, 'world.json'), 'utf8')).souls_scope, 'hex'), counts = { signedIn: 0, sent: 0, refused: 0, arrived: 0, closed: 0 };
let on = true; const socks = [];
for (const token of readFileSync(join(world, 'souls.tokens'), 'utf8').trim().split('\n')) {
  const counter = BigInt(/^soul-[0-9a-f]+-(\d+)\./.exec(token)[1]); let ws, seq = 0n, step, timer = null, signed = false;
  const again = (ms) => { clearTimeout(timer); timer = setTimeout(walk, ms); };
  const walk = () => { if (!on || ws.readyState !== 1) return; ws.send(wire.wireIntent(scope, counter, 'world:walk', ++seq, new Uint8Array(), BigInt(Number.MAX_SAFE_INTEGER), near[Math.floor(Math.random() * near.length)])); counts.sent++; again(90_000); };
  const open = () => {
    ws = new WebSocket(`ws://${address}/v2/ws`); ws.binaryType = 'arraybuffer'; step = 'hello'; socks.push(ws);
    ws.onopen = () => ws.send(wire.wireHello()); ws.onerror = () => {};
    ws.onmessage = (m) => {
      if (step === 'hello') { ws.send(wire.wireSignIn(token, new Uint8Array(), undefined)); step = 'outcome'; return; }
      if (typeof m.data === 'string' || !m.data.byteLength) return;
      const f = wire.wireFrame(new Uint8Array(m.data)).split(' ');
      if (f[0] === 'outcome' && step === 'outcome') { step = 'on'; if (!signed) { signed = true; counts.signedIn++; } return again(Math.random() * 4000); }
      if (f[0] !== 'answer' || f[1] !== String(seq)) return;
      if (f[3] === '2') counts.refused++; else if (f[3] === '1') counts.arrived++; else if (f[3] !== '4') return;
      again(Math.random() * 4000);
    };
    ws.onclose = () => { clearTimeout(timer); if (on) { counts.closed++; timer = setTimeout(open, 1000 + Math.random() * 3000); } };
  };
  open();
}
await sleep(seconds * 1000); on = false; for (const s of socks) s.close();
await stop(g); await stop(w);
if (!counts.sent) console.log(`nobody signed in: ${log('gateway').slice(-1500)}`);
console.log(`\n${souls} Souls, ${seconds} s, ${near.length} things to walk to: ${JSON.stringify(counts)}`);

// the ground: the one node whose field 25 is rows of [x, z, heights, classes]
const whole = map(player.snapshot());
const ground = whole.filter(fieldsOf); if (ground.length !== 1) console.log([...new Set(whole.map((n) => n.get(2)))].slice(0, 40).join(' '), whole.length); if (ground.length !== 1) throw new Error(`${ground.length} nodes with terrain`);
const gid = ground[0].get(1), gkey = idOf(gid), tiles = fieldsOf(ground[0]).get(25), tileBytes = tiles.reduce((a, t) => a + t[2].length + t[3].length, 0);
console.log(`the ground: ${tiles.length} tiles, ${tileBytes} bytes of heights and classes; its whole record ${encode(ground[0]).length} bytes; fields ${[...fieldsOf(ground[0]).keys()].join(' ')}`);
const query = (q) => map(player.query(encode(q))), cutMs = new Map([...log('world').matchAll(/^stream-trace part (\d+) .*?handed to its writer in (\d+) ms/gm)].map((m) => [Number(m[1]), Number(m[2])])), how = new Map([...log('world').matchAll(/^stream-trace part (\d+) .*?, (whole|by rows):/gm)].map((m) => [Number(m[1]), m[2]]));
const KIND = { 1: 'made', 2: 'removed', 3: 'moved slot', 4: 'a field set', 5: 'a link made', 6: 'a link ended', 7: 'motion', 8: 'rows' }, TRANSFER = { 1: 'leave', 2: 'arrive', 3: 'settle', 4: 'return' };
const has = (v) => { if (idOf(v) === gkey) return true; if (Array.isArray(v)) return v.some(has); if (v instanceof Map) return [...v.values()].some(has); return false; };
const rows = [], why = new Map(); 
// what of the ground's record differs from before, but its own count of changes (10)
const parts = (n) => { const out = new Map(); for (const [k, v] of n) if (k === 6) for (const [f, x] of v) out.set(`field ${f}`, Buffer.from(encode(x))); else if (k === 9) for (const l of v) out.set(`link ${String(l[1]).split('@')[0]} ${idOf(l[0])}`, Buffer.from(encode(l))); else if (k !== 10) out.set(`${{ 1: 'id', 2: 'kind', 3: 'parent', 4: 'slot', 5: 'audience', 7: 'pose', 8: 'motion' }[k] ?? k}`, Buffer.from(encode(v))); return out; };
const differs = (a, b) => { const out = []; for (const [k, v] of b) if (!a.has(k)) out.push(`${k.replace(/ \S+$/, k.startsWith('link') ? '' : '$&')} added`); else if (!a.get(k).equals(v)) out.push(`${k} changed`); for (const k of a.keys()) if (!b.has(k)) out.push(`${k.replace(/ \S+$/, k.startsWith('link') ? '' : '$&')} gone`); return out; };
const spent = { query: [], decode: [], copy: [] }, diffs = new Map(); let last = parts(map(player.query(encode(new Map([[1, 1], [2, gid]])))));
console.log(`  its record but the tiles: ${encode(new Map([...ground[0]].map(([k, v]) => [k, k === 6 ? new Map([...v].filter(([f]) => f !== 25)) : v]))).length} bytes, of them its links ${encode(ground[0].get(9)).length} (${ground[0].get(9).length} links)`);
for (let n = first; existsSync(join(at, String(n))); n++) {
  const bytes = readFileSync(join(at, String(n))), t0 = performance.now(), played = JSON.parse(player.play(bytes)), playMs = performance.now() - t0;
  const changed = query(new Map([[1, 5], [2, version]])).map(([id]) => id); version = played.version;
  const named = changed.some((id) => idOf(id) === gkey), inner = Buffer.from(unpack(map(bytes).get(6)));
  const time = (ids) => { const a = performance.now(); if (ids.length) query(new Map([[1, 7], [2, ids]])); return performance.now() - a; };
  const others = changed.filter((id) => idOf(id) !== gkey); time(others);
  const row = { n, named, bytes: bytes.length, plain: inner.length, tiles: tiles.filter((t) => inner.includes(Buffer.from(t[2])) && t[2].some((x) => x !== t[2][0])).length, cut: cutMs.get(n), how: how.get(n), play: playMs, changed: changed.length, all: time(changed), less: time(others) };
  if (named) {
    const a = performance.now(), raw = player.query(encode(new Map([[1, 7], [2, [gid]]]))), b = performance.now(), rec = map(raw)[0], c = performance.now(); const copy = fieldsOf(rec).get(25).map((t) => [t[0], t[1], t[2].slice(), t[3].slice()]), d = performance.now(); if (copy.length) { spent.query.push(b - a); spent.decode.push(c - b); spent.copy.push(d - c); }
    const now = parts(rec), diff = differs(last, now); last = now; row.same = !diff.length; for (const x of new Set(diff)) diffs.set(x, (diffs.get(x) ?? 0) + 1);
    const here = new Set();
    for (const e of map(inner).get(2) ?? []) {
      for (const c of e.get(7) ?? []) if (has(c) && c.get(1) !== 7) here.add(`${KIND[c.get(1)] ?? c.get(1)}${c.get(1) === 4 || c.get(1) === 8 ? ` ${c.get(3)}` : ''}${c.get(1) === 5 ? ` ${c.get(3)}` : ''}`);
      const t = e.get(9); if (t instanceof Map && has(t)) here.add(`transfer ${TRANSFER[t.get(1)] ?? t.get(1)}`);
      if (idOf(e.get(6)) === gkey) here.add(`written by the ground itself: ${e.get(9) instanceof Map ? `transfer ${TRANSFER[e.get(9).get(1)] ?? e.get(9).get(1)}` : [...new Set((e.get(7) ?? []).map((c) => KIND[c.get(1)]))].join('+') || (e.get(8) ?? []).map((x) => x.get(1)).join('+') || `keys ${[...e.keys()].join(' ')}`}`);
    }
    if (!here.size) here.add(`not named in it; it holds ${[...new Set((map(inner).get(2) ?? []).flatMap((e) => [...(e.get(7) ?? []).map((c) => KIND[c.get(1)]), ...(e.get(9) instanceof Map ? [`transfer ${TRANSFER[e.get(9).get(1)] ?? e.get(9).get(1)}`] : [])]))].join(', ')}`);
    for (const h of here) why.set(h, (why.get(h) ?? 0) + 1);
  }
  rows.push(row);
}
const mean = (v) => (v.length ? v.reduce((a, b) => a + b, 0) / v.length : NaN), told = (name, v) => console.log(`  ${name}: ${v.length} parts; bytes ${mean(v.map((r) => r.bytes)).toFixed(0)} (unpacked ${mean(v.map((r) => r.plain)).toFixed(0)}, most ${Math.max(...v.map((r) => r.bytes))}); the writer's cut ${mean(v.map((r) => r.cut).filter((x) => x !== undefined)).toFixed(1)} ms; nodes named ${mean(v.map((r) => r.changed)).toFixed(0)}; a reader takes them out in ${mean(v.map((r) => r.all)).toFixed(1)} ms, without the ground ${mean(v.map((r) => r.less)).toFixed(1)} ms`);
const late = rows.slice(4), yes = late.filter((r) => r.named), no = late.filter((r) => !r.named);
console.log(`the ground is named in ${yes.length} of ${late.length} parts (the first four left out); its record the same bytes as before in ${yes.filter((r) => r.same).length} of them; parts that hold any tile's heights: ${late.filter((r) => r.tiles).length}`);
told('named', yes); told('not named', no);
console.log(`  why: ${[...why].sort((a, b) => b[1] - a[1]).map(([k, n]) => `${k}: ${n}`).join('; ')}`);
console.log(`  what differs in its record: ${[...diffs].sort((a, b) => b[1] - a[1]).slice(0, 14).map(([k, n]) => `${k}: ${n}`).join('; ') || 'nothing'}`);
console.log(`  the ground alone, each time: query ${mean(spent.query).toFixed(1)} ms, decoding ${mean(spent.decode).toFixed(1)}, copying its tiles ${mean(spent.copy).toFixed(1)}; playing the part ${mean(yes.map((r) => r.play)).toFixed(1)} ms, one that does not name it ${mean(no.map((r) => r.play)).toFixed(1)}`);
for (const h of ['whole', 'by rows']) console.log(`  parts cut ${h}: named ${yes.filter((r) => r.how === h).length}, ${mean(yes.filter((r) => r.how === h).map((r) => r.cut)).toFixed(1)} ms; not named ${no.filter((r) => r.how === h).length}, ${mean(no.filter((r) => r.how === h).map((r) => r.cut)).toFixed(1)} ms`);
const causes = new Map(); for (const m of log('world').matchAll(/^public-stream profile: .*? structural-by \{([^}]*)\}/gm)) for (const c of m[1].matchAll(/"([^"]+)": (\d+)/g)) causes.set(c[1], (causes.get(c[1]) ?? 0) + Number(c[2]));
console.log(`  the writer's own reasons, from ${log('world').split('\n').filter((l) => l.startsWith('public-stream profile')).length} lines of its profile: ${[...causes].sort((a, b) => b[1] - a[1]).map(([k, n]) => `${k} ${n}`).join('; ') || 'none said'}`);
// each part cut whole: what is in it, but motion; a node by its kind
const kindOf = new Map(map(player.snapshot()).map((n) => [idOf(n.get(1)), String(n.get(2)).split('@')[0]])), nameOf = (v) => (idOf(v) ? kindOf.get(idOf(v)) ?? `gone ${String(v[1])}` : '?');
for (const r of rows.filter((x) => x.how === 'whole')) {
  const seen = new Map(), say = (w) => seen.set(w, (seen.get(w) ?? 0) + 1);
  for (const e of map(Buffer.from(unpack(map(readFileSync(join(at, String(r.n)))).get(6)))).get(2) ?? []) {
    for (const c of e.get(7) ?? []) if (c.get(1) !== 7) say(`${KIND[c.get(1)] ?? c.get(1)} ${c.get(1) === 5 ? `${String(c.get(3)).split('@')[0]} of ${(c.get(4) ?? []).map?.(nameOf).join(' and ')}` : c.get(1) === 6 ? '' : nameOf(c.get(2))}${c.get(1) === 4 ? ` field ${c.get(3)}` : ''}`);
    const t = e.get(9); if (t instanceof Map) say(`transfer ${TRANSFER[t.get(1)] ?? t.get(1)}${t.get(3) && idOf(t.get(3)) ? ` ${nameOf(t.get(3))}` : ''}`);
  }
  console.log(`  whole: part ${r.n}, ${r.cut} ms: ${[...seen].map(([k, n]) => (n > 1 ? `${k} x${n}` : k)).join('; ').slice(0, 1100)}`);
}
process.exit(0);
