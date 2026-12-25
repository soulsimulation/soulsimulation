// Trial only: why a Soul's copy and the world's own hash differ. node told.mjs <soul checkout with its kit> <expect: same|kept>
// A world of three bodies with a lamp each (worldd gateway-link); body 0 renames itself, so the world writes its hash;
// body 1's whole copy is taken over its own socket; then the lamp's `wired` (field 2, its owner's) is put back in it.
import { spawn } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { mkdtempSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const [root, expect] = [resolve(process.argv[2]), process.argv[3]];
const at = (p) => import(pathToFileURL(join(root, p)).href);
const { decode } = await at('src/brief/copy.mjs'), { encode, hashOf } = await at('src/sync/apply.mjs');
const wire = await at('kit/lib/replica.js');
wire.initSync({ module: readFileSync(join(root, 'kit/lib/replica_bg.wasm')) });
const bin = (n) => join(root, 'kit/bin/linux-x64', n), hex = (b) => Buffer.from(b).toString('hex'), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const dir = mkdtempSync(join(tmpdir(), 'told-')), SCOPE = '2b'.repeat(16), token = (k) => `soul-${SCOPE}-${2 + 2 * k}.${randomBytes(32).toString('hex')}`;
const tokens = [0, 1, 2].map(token), procs = [];
const until = async (f, what) => { for (const end = Date.now() + 20_000; Date.now() < end; await sleep(20)) { const v = await f(); if (v) return v; } throw new Error(`timed out: ${what}`); };
let failed = 0;
const say = (ok, words) => { console.log(`${ok ? 'yes' : 'NO '} ${words}`); if (!ok) failed++; };
try {
  const sock = join(dir, 'w.sock'), list = join(dir, 'tokens.txt'), roots = join(dir, 'roots.txt');
  writeFileSync(list, tokens.map((t) => `${t.split('.')[0]} ${createHash('sha256').update(t).digest('hex')}\n`).join(''));
  const world = spawn(bin('worldd'), ['gateway-link', '--socket', sock, '--lineage', randomBytes(16).toString('hex'), '--epoch', '1', '--roots', roots, '--rooms', '1', '--bodies', '3', '--items', '0', '--no-measures'], { stdio: ['ignore', 'inherit', 'inherit'] });
  procs.push(world);
  await until(() => { try { return statSync(sock).isSocket(); } catch { return false; } }, 'the world');
  const gate = spawn(bin('gatewayd'), ['--listen', '127.0.0.1:0', '--world', sock, '--tokens', list, '--build', `1220${'ab'.repeat(32)}`], { stdio: ['ignore', 'pipe', 'inherit'] });
  procs.push(gate);
  const addr = await new Promise((ok) => { let out = ''; gate.stdout.on('data', (d) => { out += d; const m = /listening (\S+)\n/.exec(out); if (m) ok(m[1]); }); });
  const seat = async (k) => {
    const ws = new WebSocket(`ws://${addr}/v2/ws`), asks = new Map();
    ws.binaryType = 'arraybuffer';
    let step = 'hello', signed, n = 0, seq = 0;
    const inside = new Promise((ok) => { signed = ok; });
    ws.onopen = () => ws.send(wire.wireHello());
    ws.onmessage = (m) => {
      const bytes = new Uint8Array(m.data);
      if (step === 'hello') { wire.wireWorldBuild(bytes); ws.send(wire.wireSignIn(tokens[k], new Uint8Array(), undefined)); step = 'outcome'; return; }
      const [kind, a, , c, d] = wire.wireFrame(bytes).split(' ');
      if (kind === 'outcome') { step = 'in'; signed(); return; }
      if (kind === 'answer') { asks.get(`act ${a}`)?.([Number(c), d]); return; }
      const v = decode(bytes);
      if (v instanceof Map && v.has(20)) asks.get(Number(v.get(20)))?.(bytes);
    };
    await inside;
    const asked = (key, send) => new Promise((ok, fail) => { const t = setTimeout(() => fail(new Error(`no answer to ${key}`)), 10_000); asks.set(key, (v) => { clearTimeout(t); ok(v); }); send(); });
    return {
      act: (verb, words) => { const s = ++seq; return asked(`act ${s}`, () => ws.send(wire.wireIntent(new Uint8Array(Buffer.from(SCOPE, 'hex')), BigInt(2 + 2 * k), verb, BigInt(s), new Uint8Array(), BigInt(Number.MAX_SAFE_INTEGER), '', words, undefined))); },
      copy: async (copy = new wire.Copy()) => {
        const first = ++n;
        copy.onHashes(await asked(first, () => ws.send(wire.wireSyncScope(BigInt(first)))));
        for (;;) { const k2 = ++n, next = copy.next(BigInt(k2)); if (!next.length) break; copy.onRecords(await asked(k2, () => ws.send(next))); }
        return { copy, done: JSON.parse(copy.finish()) };
      },
      close: () => ws.close(),
    };
  };
  const a = await seat(0), b = await seat(1);
  const answered = await a.act('local:describe', 'a new name');
  say(answered[0] === 1, `body 0 renamed itself: ${answered}`);
  const own = await until(() => { try { return readFileSync(roots, 'utf8').split('\n').filter(Boolean).at(-1)?.split(' ')[1]; } catch { return null; } }, 'the world\'s hash');
  await sleep(500);
  const { copy, done } = await b.copy(), held = Object.values(JSON.parse(copy.roots()))[0];
  console.log(`the world's own hash  ${own}\nwhat body 1 is told  ${held}  (${done.fetched} records)`);
  say((own === held) === (expect === 'same'), `they are ${own === held ? 'the same' : 'not the same'}; expected ${expect}`);
  const again = await b.copy(copy);
  say(again.done.fetched === 0 && again.done.changed === 0, `asked again, body 1 has nothing to fetch: ${JSON.stringify(again.done)}`);
  const lamps = [], exact = [];
  const build = (h, back) => {
    const bytes = copy.record(h), m = decode(bytes);
    if (hex(encode(m)) !== hex(bytes)) exact.push(h);
    if (back && /lamp|toggle/.test(String(m.get(2)))) {
      const f = m.get(6);
      lamps.push(`${m.get(2)} ${JSON.stringify([...f])}`);
      if (!f.has(2)) m.set(6, new Map([...f, [2, back.value]].sort((x, y) => x[0] - y[0])));
    }
    if (Array.isArray(m.get(10))) m.set(10, m.get(10).map((c) => (c instanceof Uint8Array ? build(hex(c), back) : c)));
    return hashOf(m, encode(m));
  };
  say(hex(build(held, null)) === held, 'the copy rebuilt as it is has the hash it was told');
  say(exact.length === 0, 'every record reads and writes to the same bytes');
  const tried = [1, true].map((value) => hex(build(held, { value })));
  console.log(`the lamps in the copy: ${[...new Set(lamps)].join(' | ')}`);
  if (expect === 'kept') {
    say(lamps.length > 0 && lamps.every((l) => !l.includes('[2,')), 'no lamp in the copy has its wiring (field 2)');
    say(tried.includes(own), `with the wiring put back, the copy's hash is the world's own: ${tried.join(' ')}`);
  } else say(lamps.every((l) => l.includes('[2,')), 'each lamp in the copy has its wiring (field 2)');
  a.close(); b.close();
} catch (e) { say(false, String(e.stack ?? e)); }
for (const p of procs) p.kill();
console.log(failed ? `${failed} NO` : 'all yes');
process.exit(failed ? 1 : 0);
