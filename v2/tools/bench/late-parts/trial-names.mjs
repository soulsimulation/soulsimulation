// Trial only (#9226): a member of an activity is inside something closed, and the activity's record in the open names it.
// A public stream whose generations go by the rule of names is carried on by this build and by 0.197's own program; the
// page's own reader follows all of it. Which files name the hidden one is read from the files themselves.
import { execFileSync, spawn } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, openSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { join, normalize } from 'node:path';
import { pathToFileURL } from 'node:url';
import { hookOnce } from '../../../../tools/playtest/observer/new-engine/stream.mjs';
const [facts, out, old, now, pkg, kinds] = process.argv.slice(2), root = process.cwd(), world = join(out, 'world'), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
let bad = 0;
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) bad++; };
mkdirSync(out, { recursive: true });
const start = (name, cmd, args, env = {}) => { const fd = openSync(join(out, `${name}.log`), 'a'); const p = spawn(cmd, args, { stdio: ['ignore', fd, fd], env: { ...process.env, ...env } }); p.gone = new Promise((ok) => p.on('exit', (c, s) => { p.over = true; ok([c, s]); })); return p; };
const log = (name) => { try { return readFileSync(join(out, `${name}.log`), 'utf8'); } catch { return ''; } };
const until = async (p, name, re) => { for (let i = 0; i < 1800; i++) { const m = re.exec(log(name)); if (m) return m; if (p.over) break; await sleep(100); } throw new Error(`${name}: no ${re}: ${log(name).slice(-800)}`); };
const stop = async (p, sig = 'SIGTERM') => { if (p.over) return; p.kill(sig); await Promise.race([p.gone, sleep(20_000)]); if (!p.over) p.kill('SIGKILL'); await p.gone; };

cpSync(kinds, join(out, 'entries'), { recursive: true });
execFileSync(join(old, 'worldd'), ['seed', '--facts', facts, '--dir', world, '--souls', '14', '--at', '0,0', '--entries', join(out, 'entries')], { stdio: ['ignore', 'ignore', 'inherit'] });

// the stream's files, as an origin gives them; what each viewer reads is kept
const reads = new Map(), HOST = 'stream.example.invalid';   // viewer -> generation -> what it read of it
hookOnce(pkg);
const files = globalThis.fetch;
globalThis.fetch = async (input, init) => {
  const url = new URL(String(input instanceof Request ? input.url : input));
  if (url.host !== HOST) return files(input, init);
  const [, who, path] = /^\/(\w+)(\/.*)$/.exec(decodeURIComponent(url.pathname)), f = normalize(join(world, path));
  if (!f.startsWith(join(world, 'views')) || !existsSync(f) || !statSync(f).isFile()) return new Response(null, { status: 404 });
  const body = readFileSync(f), r = /^bytes=(\d+)-(\d+)$/.exec(new Headers(init?.headers).get('range') ?? '');
  if (r) return new Response(body.subarray(Number(r[1]), Number(r[2]) + 1), { status: 206 });
  const of = /\/g\/([0-9a-f]{64})\/(\d+|baseline)$/.exec(path);
  if (of) { const mine = reads.get(who) ?? reads.set(who, new Map()).get(who); (mine.get(of[1]) ?? mine.set(of[1], new Set()).get(of[1])).add(of[2]); }
  return new Response(body);
};
const every = globalThis.setInterval, polls = [];
globalThis.setInterval = (...a) => { const t = every(...a); polls.push(t); return t; };
let n = 0;
async function viewer(name) {
  const stream = `https://${HOST}/${name}/${JSON.parse(readFileSync(join(world, 'views/world.json'), 'utf8')).stream}`;
  const v = { parts: [], whole: 0, wholeAt: new Set(), said: [], generation: null };
  const self = { onmessage: null, postMessage: (m) => {
    if (m.t === 'part') v.parts.push({ number: m.p.number, from: m.p.from, to: m.p.to, words: (m.p.said ?? []).length });
    else if (m.t === 'snapshot') { v.whole++; v.wholeAt.add(v.parts.length); }
    else if (m.t === 'pointer') v.generation = m.p.generation;
    else if (['error', 'out-of-step', 'format'].includes(m.t)) v.said.push(`${m.t}: ${m.message ?? m.format ?? `waits ${m.waits}`}`.slice(0, 300));
  } };
  globalThis.self = self;
  await import(`${pathToFileURL(join(root, 'apps/web/src/v2-engine/source/worker.ts')).href}?viewer=${++n}`);
  self.onmessage({ data: { stream } });
  return v;
}

// every generation's folder, in the order they were begun, and what its recovery seed says of its rule
const generations = () => { const g = join(world, JSON.parse(readFileSync(join(world, 'views/world.json'), 'utf8')).stream, 'g'); return readdirSync(g).filter((x) => existsSync(join(g, x, 'baseline'))).map((id) => ({ id, at: statSync(join(g, id, 'baseline')).mtimeMs, parts: readdirSync(join(g, id)).filter((f) => /^\d+$/.test(f)).length })).sort((a, b) => a.at - b.at); };
const looker = start('seeds', process.execPath, [join(root, 'v2/tools/bench/late-parts/trial-seeds.mjs'), world, join(out, 'seeds.txt')]);
const seeds = () => { try { return new Map(readFileSync(join(out, 'seeds.txt'), 'utf8').trim().split('\n').map((l) => { const x = JSON.parse(l); return [x.id, x]; })); } catch { return new Map(); } };

let page = null;
const { decode, encode } = await import(pathToFileURL(join(root, 'apps/web/node_modules/cborg/cborg.js')).href), { unpack } = await import(pathToFileURL(join(root, 'apps/web/src/v2-engine/source/sound-record.ts')).href);
const wire = await import(pathToFileURL(join(pkg, 'replica.js')).href); wire.initSync({ module: readFileSync(join(pkg, 'replica_bg.wasm')) });
const map = (b) => decode(b, { useMaps: true }), hex = (b) => Buffer.from(b).toString('hex'), text = ([a, c]) => `${hex(a)}-${c}`, same = (a, b) => Array.isArray(a) && text(a) === text(b);
const tokens = readFileSync(join(world, 'souls.tokens'), 'utf8').trim().split('\n'), scope = Buffer.from(JSON.parse(readFileSync(join(world, 'world.json'), 'utf8')).souls_scope, 'hex');
writeFileSync(join(out, 'others.tokens'), `${tokens.slice(8).join('\n')}\n`);
const streamDir = () => join(world, JSON.parse(readFileSync(join(world, 'views/world.json'), 'utf8')).stream);
/** A generation's whole state after its parts up to `last`: its nodes. */
const header = () => readFileSync(join(streamDir(), '../../../headers', JSON.parse(wire.readPointer(readFileSync(join(streamDir(), 'pointer')))).header));
function nodesOf(id, last = Infinity) {
  const at = join(streamDir(), 'g', id), p = wire.StreamPlayer.fromBaseline(header(), readFileSync(join(at, 'baseline')));
  for (let n = 0; n <= last && existsSync(join(at, String(n))); n++) p.play(readFileSync(join(at, String(n))));
  const v = map(p.snapshot()); p.free(); return v;
}
const newest = async () => { for (let i = 0; i < 120; i++) { try { const v = nodesOf(generations().at(-1).id); if (v.length > 100) return v; } catch {} await sleep(500); } throw new Error('no whole state of the world'); };
/** A Soul's own socket: one ask at a time, answered with its words. */
function soulOf(token) {
  const counter = BigInt(/^soul-[0-9a-f]+-(\d+)\./.exec(token)[1]); let ws, seq = 0n, waits = null, signed;
  return {
    counter,
    join: (address) => new Promise((ok, no) => {
      let step = 'hello'; signed = false; ws = new WebSocket(`ws://${address}/v2/ws`); ws.binaryType = 'arraybuffer';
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
    ask: (verb, target, params) => Promise.race([new Promise((ok) => { waits = ok; ws.send(wire.wireIntent(scope, counter, verb, ++seq, new Uint8Array(), BigInt(Number.MAX_SAFE_INTEGER), target, undefined, undefined, params ? JSON.stringify(params) : undefined)); }), sleep(150_000).then(() => ['no answer'])]),
  };
}
// a pair for each stage but the last: one hides at the stage's end and stays in, the other stays a member in the open
const pairs = [0, 1, 2, 3].map((k) => [soulOf(tokens[2 * k]), soulOf(tokens[2 * k + 1])]), hid = []; let boxesLeft = null;
const plain = (n) => String(n.get(2)).split('@')[0], bodyOf = (nodes, s) => nodes.find((n) => (n.get(9) ?? []).some((l) => String(l[1]).startsWith('souls:body-of') && same(l[2], [scope, Number(s.counter)])));
/** The hider becomes a member of a round of applause next to a wardrobe, and hides in the wardrobe; the other joins. */
async function hide([hider, other]) {
  const nodes = await newest(); let body = null;   // a Soul's body is made when it first asks for something
  const place = new Map(JSON.parse(readFileSync(facts, 'utf8')).things.map((t) => [t.id, t.world]));
  const boxes = nodes.filter((n) => plain(n) === 'eden:wardrobe').map((n) => ({ n, at: place.get(Buffer.from(n.get(6)?.get(1) ?? []).toString('utf8')) })).filter((b) => b.at).sort((a, b) => Math.hypot(a.at[0], a.at[2]) + 5 * Math.abs(a.at[1]) - Math.hypot(b.at[0], b.at[2]) - 5 * Math.abs(b.at[1]));
  const names = new Set(); (function all(v) { if (typeof v === 'string') names.add(v); else if (v instanceof Map) for (const [k, x] of v) { all(k); all(x); } else if (Array.isArray(v)) v.forEach(all); })(map(header()));
  const kind = [...names].find((n) => n.startsWith('eden:round_of_applause_activity@')) ?? 'eden:round_of_applause_activity';
  const said = async (s, ...ask) => { const a = await s.ask(...ask); console.log(`  ${s === hider ? 'the hider' : 'the other'} ${ask[0]} ${String(ask[1]).slice(-8)}: ${a.join(' ').slice(0, 260)}`); return a[0] === '1'; };
  const ground = nodes.find((n) => n.get(6)?.get?.(25)?.[0]?.[2] instanceof Uint8Array);
  console.log(`${boxes.length} wardrobes; the nearest ${boxes.slice(0, 3).map((b) => b.at.slice(0, 3).join(',')).join(' ')}`);
  boxesLeft ??= boxes.slice(0, 8);
  while (boxesLeft.length) {
    const box = boxesLeft.shift();
    const w = text(box.n.get(1));
    if (!await said(hider, 'world:walk', w) || !await said(hider, 'eden:open', w)) continue;
    await said(other, 'world:walk', w);
    await sleep(1500); body = bodyOf(await newest(), hider); if (!body) throw new Error('the hider has no body in the open');
    const parent = body.get(3);
    if (!await said(hider, 'activity:propose', text(ground.get(1)), { 1: kind }) && !(parent && await said(hider, 'activity:propose', text(parent), { 1: kind }))) continue;
    await sleep(2500);
    const it = (await newest()).filter((n) => String(n.get(2)).startsWith('eden:round_of_applause_activity') && !hid.some((h) => same(n.get(1), h.activity))).at(-1); if (!it) { console.log('  no activity in the open'); continue; }
    if (!await said(hider, 'activity:join', text(it.get(1)), { 1: 'eden:one' })) continue;
    if (!await said(hider, 'eden:hide_in', w)) continue;
    await said(other, 'activity:join', text(it.get(1)), { 1: 'eden:other' });
    await sleep(2500);
    hid.push({ hidden: body.get(1), activity: it.get(1), at: Date.now() });
    return console.log(`  the hider's body ${bodyOf(await newest(), hider) ? 'is STILL in the public state' : 'is out of the public state'}`);
  }
  throw new Error('nobody hid');
}
const RULE = process.env.NAMES_SHIPPED ? {} : { SOULS_STREAM_UNNAMES: '1' }, stages = [['this build, by the rule', now, RULE], ['this build again, by the rule', now, RULE], ['0.197', old, {}], ['this build a third time, by the rule', now, RULE], ['0.197, after a kill', old, {}]], carried = [];
const by = new Map(), begins = [];
for (const [k, [name, bin, env]] of stages.entries()) {
  const had = k ? new Set(generations().map((g) => g.id)) : new Set(), sock = join(out, `w${k}.sock`), said = page?.parts.length ?? 0;
  const w = start(`world${k}`, join(bin, 'worldd'), ['serve', '--dir', world, '--socket', sock], { SOULS_STREAM_GENERATION_PARTS: '20', SOULS_STREAM_PRUNE_GRACE_S: '86400', STREAM_TRACE: '1', STREAM_PROFILE: '1', ...env });
  await until(w, `world${k}`, /listening /);
  const g = start(`gateway${k}`, join(bin, 'gatewayd'), ['--listen', 'localhost:0', '--world', sock, '--tokens', join(world, 'tokens'), '--build', `1220${'0'.repeat(64)}`, '--entries', join(world, 'entries')]);
  const [, address] = await until(g, `gateway${k}`, /listening (\S+)/);
  begins.push([page?.parts.length ?? 0, name]);
  if (!page) page = await viewer('page');
  const last = k ? generations().at(-1) : null;
  for (const p of pairs.flat()) await p.join(address);
  const what = [['walk', 'eden:walk'], ['say', 'eden:say'], ['walk', 'eden:walk'], ['sit-ground', 'eden:sit-ground'], ['gesture', 'eden:wave']], acts = [];
  for (let i = 0; i * 3 < 45; i++) for (let a = 0; a < 6; a++) { const [kind, verb] = what[(i + a) % what.length]; acts.push(`${Math.round((i * 3 + a * 0.3) * 1000)} ${a} ${kind} ${verb}`); }
  writeFileSync(join(out, `schedule${k}.txt`), `# mixed\n${acts.join('\n')}\n`); mkdirSync(join(out, `driver${k}`));
  const d = start(`driver${k}`, join(old, 'driver'), ['--schedule', join(out, `schedule${k}.txt`), '--dir', join(out, `driver${k}`), '--remote', `ws://${address}`, '--tokens', join(out, 'others.tokens'), '--speech']);
  await Promise.race([d.gone, sleep(50_000)]);
  await stop(d);
  const before = polls.length, guest = await viewer(`guest${k}`); await sleep(12_000);
  for (const t of polls.splice(before)) clearInterval(t);
  const h = JSON.parse(readFileSync(join(world, 'health.json'), 'utf8')), peak = /VmHWM:\s+(\d+) kB/.exec(readFileSync(`/proc/${w.pid}/status`, 'utf8'))?.[1];
  if (pairs[k]) await hide(pairs[k]);
  for (const p of pairs.flat()) p.leave();
  await stop(g);
  await stop(w, k === stages.length - 2 ? 'SIGKILL' : 'SIGTERM');
  const begun = generations().filter((x) => !had.has(x.id));
  for (const x of begun) by.set(x.id, name);
  console.log(`\n${name}: ${begun.length} generations begun, rules ${begun.map((x) => seeds().get(x.id)?.rule ?? '?').join(' ')}; the page played ${page.parts.length - said} parts; most memory ${(peak / 1024).toFixed(0)} MB; stream ${JSON.stringify(h.stream).slice(0, 120)}`);
  check(h.stream?.state === 'serving', 'its stream serves');
  check(begun.length >= 2, 'at least two generations begun');
  if (last) { const more = generations().find((x) => x.id === last.id).parts - last.parts; carried.push({ id: last.id, by: name, from: last.parts, more }); check(more > 0, `it carried on the generation it found, ${last.id.slice(0, 6)} (${more} parts after its ${last.parts})`); }
  const wrong = log(`world${k}`).split('\n').filter((l) => /panick|degraded|the public stream stopped|set aside|recovered after/.test(l));
  check(!wrong.length, `nothing wrong said${wrong.length ? `: ${wrong.slice(0, 3).join(' | ').slice(0, 600)}` : ''}`);
  check(guest.whole >= 1 && guest.parts.length + guest.whole > 0 && !guest.said.length, `a page that opens then draws the whole and says nothing wrong (${guest.whole} whole, ${guest.parts.length} parts)${guest.said.length ? `: ${guest.said.slice(0, 3).join(' | ')}` : ''}`);
}
await sleep(5000);
for (let i = 0; i < 60 && generations().some((x) => !seeds().has(x.id)); i++) await sleep(1000);
await stop(looker);
const known = seeds(), all = generations().map((x) => ({ ...x, ...(known.get(x.id) ?? {}), by: by.get(x.id) }));
console.log('\ngenerations in order: ' + all.map((x) => `${x.id.slice(0, 6)}(${x.by}; rule ${x.rule ?? '?'}; ${x.parts} parts; from ${x.from === undefined ? '?' : x.from === null ? 'none' : x.from.slice(0, 6)})`).join(' '));
check(all.slice(1).every((x) => x.rule !== undefined), "every generation's recovery seed was read, but the stream's first, which holds no copy of the world");
const turns = all.filter((x, i) => i > 1 && x.rule !== all[i - 1].rule);
console.log(`changes of rule: ${turns.map((x) => `${all[all.indexOf(x) - 1].rule} to ${x.rule}, by ${x.by}, ${x.from ? 'handed over' : 'no hand-off'}`).join('; ')}`);
if (process.env.CARRY_ALL !== 'old') {
  check(turns.some((x) => x.by.startsWith('this build')), 'this build made a change of rule');
  check(turns.some((x) => x.by.startsWith('0.197')), '0.197 made the change back');
}
// which cuts were whole, by the writer's own words, and what is in each such part but motion
{
  const KIND = { 1: 'made', 2: 'removed', 3: 'moved slot', 4: 'set', 5: 'a link made', 6: 'a link ended', 8: 'rows' }, TRANSFER = { 1: 'leave', 2: 'arrive', 3: 'settle', 4: 'return' }, where = new Map(), kindOf = new Map();
  for (const x of all) { const at = join(streamDir(), 'g', x.id), p = wire.StreamPlayer.fromBaseline(header(), readFileSync(join(at, 'baseline'))); for (let n = 0; n < x.parts; n++) { const b = readFileSync(join(at, String(n))), d = JSON.parse(p.play(b)); where.set(`${n}:${Math.floor(d.to / 1000)}`, b); } for (const n of map(p.snapshot())) kindOf.set(text(n.get(1)), plain(n)); p.free(); }
  const nameOf = (v) => (Array.isArray(v) && v[0] instanceof Uint8Array ? kindOf.get(text(v)) ?? 'no node' : '?');
  for (const [k, [name]] of stages.entries()) {
    const l = log(`world${k}`), causes = new Map(), cuts = [...l.matchAll(/^stream-trace part (\d+) \[(-?\d+), (-?\d+)\] ms, \d+ entries, (whole|by rows): .*?handed to its writer in (\d+) ms/gm)], ms = (how) => { const v = cuts.filter((c) => c[4] === how).map((c) => Number(c[5])); return `${v.length} ${how}, ${(v.reduce((a, b) => a + b, 0) / (v.length || 1)).toFixed(0)} ms`; };
    for (const m of l.matchAll(/^public-stream profile: .*? structural-by \{([^}]*)\}/gm)) for (const c of m[1].matchAll(/"([^"]+)": (\d+)/g)) causes.set(c[1], (causes.get(c[1]) ?? 0) + Number(c[2]));
    console.log(`\ncuts of ${name}: ${ms('by rows')}; ${ms('whole')}; reasons ${[...causes].map(([a, n]) => `${a} ${n}`).join('; ')}`);
    for (const c of cuts.filter((y) => y[4] === 'whole')) {
      const b = where.get(`${c[1]}:${c[3]}`), seen = new Map(), say = (w) => seen.set(w, (seen.get(w) ?? 0) + 1);
      for (const e of b ? map(Buffer.from(unpack(map(b).get(6)))).get(2) ?? [] : []) {
        for (const h of e.get(7) ?? []) if (h.get(1) !== 7) say(`${KIND[h.get(1)] ?? h.get(1)}${h.get(1) === 5 ? ` ${String(h.get(3)).split('@')[0]} of ${h.get(4).map(nameOf).join(' and ')}` : h.get(1) === 6 ? '' : ` ${nameOf(h.get(2))}${h.get(1) === 4 ? ` field ${h.get(3)}` : ''}`}`);
        const t = e.get(9); if (t instanceof Map) say(`transfer ${TRANSFER[t.get(1)] ?? t.get(1)}${Array.isArray(t.get(3)) ? ` ${nameOf(t.get(3))}` : ''}`);
      }
      console.log(`  whole: part ${c[1]}, ${c[5]} ms: ${b ? [...seen].map(([w, n]) => (n > 1 ? `${w} x${n}` : w)).join('; ').slice(0, 420) : 'not found'}`);
    }
  }
  console.log('');
}
// which files name the hidden one: read from the files, from the generations begun after it hid
const names = (b, id) => { const pat = Buffer.from(encode(id)); if (b.includes(pat)) return true; const m = map(b); for (const v of m instanceof Map ? m.values() : []) if (v instanceof Uint8Array) { if (Buffer.from(v).includes(pat)) return true; try { if (Buffer.from(unpack(v)).includes(pat)) return true; } catch {} } return false; };
const toldIn = (state, a) => { const it = state.find((n) => same(n.get(1), a)), rows = it?.get(6)?.get(4); return !it ? 'the activity is over' : `${Array.isArray(rows) ? rows.length : 0} members told`; };
for (const [k, h] of hid.entries()) for (const x of all) {
  const at = join(streamDir(), 'g', x.id), when = (n) => statSync(join(at, String(n))).mtimeMs, base = readFileSync(join(at, 'baseline')), later = Array.from({ length: x.parts }, (_, n) => n).filter((n) => when(n) > h.at), baseLater = statSync(join(at, 'baseline')).mtimeMs > h.at;
  if (!later.length && !baseLater) continue;
  const parts = later.filter((n) => names(readFileSync(join(at, String(n))), h.hidden)), inBase = baseLater && names(base, h.hidden), c = carried.find((y) => y.id === x.id), first = c ? c.from : later[0] ?? 0, state = nodesOf(x.id, first), end = nodesOf(x.id), told = toldIn(state, h.activity);
  if (x.rule === 1 && (inBase || parts.length)) x.names = true;
  if (told === 'the activity is over' && !inBase && !parts.length) { check(!end.some((n) => same(n.get(1), h.hidden)), `${x.id.slice(0, 6)}, rule ${x.rule}: the hidden one of stage ${k + 1} is not in its state (its activity is over)`); continue; }
  console.log(`  ${x.id.slice(0, 6)}, rule ${x.rule}, begun by ${x.by}${c ? `, carried on by ${c.by} from part ${c.from}` : ''}, and the hidden one of stage ${k + 1}: the baseline ${!baseLater ? 'is from before it hid' : inBase ? 'names it' : 'does not name it'}, ${parts.length} of the ${later.length} parts since name it; ${told} after part ${first}`);
  if (c && x.rule === 2 && c.by.startsWith('0.197') && told === '1 members told') x.live = true;
  check(!end.some((n) => same(n.get(1), h.hidden)), 'it is not in its state');
  if (x.rule === 2) check(!inBase && !parts.length, 'by the rule of names: nothing written since it hid names it');
}
check(all.some((x) => x.live), "0.197 took over a generation by the rule of names while a field in the open held the hidden one's name");
check(all.some((x) => x.rule === 1 && x.names), "by the rule before it, a generation does name one: the field in the open is there");
check(carried.some((c) => c.by.startsWith('0.197') && all.find((x) => x.id === c.id).rule === 2), "0.197's own program carried on a generation begun by the rule of names");
check(carried.some((c) => c.by.startsWith('this build') && all.find((x) => x.id === c.id).rule === 1), 'and this build one begun by the rule before it');
const apart = all.filter((x, i) => i && x.from !== all[i - 1].id);
check(apart.every((x) => x.from === null && turns.includes(x)), `each generation hands over from the one before it, but for ${apart.length} at a change of rule`);
// the page: every part of every generation read and played; a whole picture at its start and where nothing is handed over
const mine = reads.get('page'), whole = all.filter((x) => mine.get(x.id)?.has('baseline')), lacks = all.flatMap((x, i) => { const has = [...(mine.get(x.id) ?? [])].filter((f) => f !== 'baseline').length; return has === x.parts || apart.includes(all[i + 1]) ? [] : [`${x.id.slice(0, 6)}: ${has} of ${x.parts}`]; });
const back = page.parts.filter((p, i) => i && p.from < page.parts[i - 1].to), gaps = page.parts.filter((p, i) => i && p.number !== 0 && p.number !== page.parts[i - 1].number + 1 && !page.wholeAt.has(i));
console.log(`\nthe page: ${page.parts.length} parts drawn of ${all.reduce((a, x) => a + x.parts, 0)} in ${all.length} generations; whole pictures ${page.whole}; baselines read ${whole.length}; said ${JSON.stringify(page.said.slice(0, 8))}`);
check(!lacks.length, `it read every part of every generation${lacks.length ? `: ${lacks.slice(0, 9)}` : ''}`);
// A part closed by a record that is past its half second holds that record and ends at its time (`sp.to = sp.to.max(..)`);
// the next begins on its own half second. And a world that starts again writes what its log held of a half second, then
// the rest of it in another part. So a part begins on the half second the last one ended in, never before: 0.197 alone
// does both (run 51344915922), and is held to the same rule here.
const HALF = 500_000, whose = (i) => begins.findLast(([n]) => n <= i)[1], over = back.map((p) => { const i = page.parts.indexOf(p); return [i, page.parts[i - 1], p]; });
console.log(`the first part each start of the world gave: ${begins.slice(1).map(([i, name]) => `${name}: number ${page.parts[i]?.number}, begins ${((page.parts[i]?.from - page.parts[i - 1]?.to) / 1e6).toFixed(3)} s after the last one's end`).join('; ')}`);
for (const [i, a, b] of over) console.log(`  begins ${(a.to - b.from) / 1000} ms before the last one ended: part ${i}, written by ${whose(i)}: [${a.from}, ${a.to}] then [${b.from}, ${b.to}]`);
for (const [k, [n, name]] of begins.entries()) { const end = begins[k + 1]?.[0] ?? page.parts.length; console.log(`  ${name}: ${over.filter(([i]) => i >= n && i < end).length} of ${end - n} parts`); }
check(over.every(([, a, b]) => b.from === Math.floor((a.to - 1) / HALF) * HALF), `each of the ${over.length} parts that begin before the last one ended begins on the half second that one ended in`);
check(page.parts.every((p, i) => !i || p.to > page.parts[i - 1].to), 'every part ends after the one before it');
check(!gaps.length, `none drawn twice or out of order${gaps.length ? `; after a gap ${gaps.length}: ${gaps.slice(0, 5).map((p) => p.number)}` : ''}`);
check(whole.length === 1 + apart.length, `it read a baseline at its start and at the ${apart.length} changes with no hand-off alone`);
check(!page.said.length, 'it said nothing wrong');
console.log(bad ? `\n${bad} checks FAILED` : '\nall checks passed');
process.exit(bad ? 1 : 0);
