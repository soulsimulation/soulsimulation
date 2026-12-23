// Trial only (#8092): one world's public stream written by 0.197, carried on by this build (its own rule, then a change of
// rule and back), then opened and carried on by 0.197's own program; the page's own reader follows all of it.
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
execFileSync(join(old, 'worldd'), ['seed', '--facts', facts, '--dir', world, '--souls', '10', '--at', '0,0', '--entries', join(out, 'entries')], { stdio: ['ignore', 'ignore', 'inherit'] });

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
const stages = [['0.197', old, {}], ['this build', now, {}], ['this build, SOULS_STREAM_UNNAMES=1', now, { SOULS_STREAM_UNNAMES: '1' }], ['0.197 again', old, {}], ['this build again', now, {}], ['0.197, after a kill', old, {}]];
if (process.env.CARRY_ALL === 'old') for (const s of stages) { s[0] = `0.197 alone, start ${stages.indexOf(s) + 1}`; s[1] = old; s[2] = {}; }
const by = new Map(), begins = [];
for (const [k, [name, bin, env]] of stages.entries()) {
  const had = k ? new Set(generations().map((g) => g.id)) : new Set(), sock = join(out, `w${k}.sock`), said = page?.parts.length ?? 0;
  const w = start(`world${k}`, join(bin, 'worldd'), ['serve', '--dir', world, '--socket', sock], { SOULS_STREAM_GENERATION_PARTS: '10', SOULS_STREAM_PRUNE_GRACE_S: '86400', ...env });
  await until(w, `world${k}`, /listening /);
  const g = start(`gateway${k}`, join(bin, 'gatewayd'), ['--listen', 'localhost:0', '--world', sock, '--tokens', join(world, 'tokens'), '--build', `1220${'0'.repeat(64)}`, '--entries', join(world, 'entries')]);
  const [, address] = await until(g, `gateway${k}`, /listening (\S+)/);
  begins.push([page?.parts.length ?? 0, name]);
  if (!page) page = await viewer('page');
  const what = [['walk', 'eden:walk'], ['say', 'eden:say'], ['walk', 'eden:walk'], ['sit-ground', 'eden:sit-ground'], ['gesture', 'eden:wave']], acts = [];
  for (let i = 0; i * 3 < 45; i++) for (let a = 0; a < 10; a++) { const [kind, verb] = what[(i + a) % what.length]; acts.push(`${Math.round((i * 3 + a * 0.3) * 1000)} ${a} ${kind} ${verb}`); }
  writeFileSync(join(out, `schedule${k}.txt`), `# mixed\n${acts.join('\n')}\n`); mkdirSync(join(out, `driver${k}`));
  const d = start(`driver${k}`, join(old, 'driver'), ['--schedule', join(out, `schedule${k}.txt`), '--dir', join(out, `driver${k}`), '--remote', `ws://${address}`, '--tokens', join(world, 'souls.tokens'), '--speech']);
  await Promise.race([d.gone, sleep(50_000)]);
  await stop(d);
  const before = polls.length, guest = await viewer(`guest${k}`); await sleep(12_000);
  for (const t of polls.splice(before)) clearInterval(t);
  const h = JSON.parse(readFileSync(join(world, 'health.json'), 'utf8')), peak = /VmHWM:\s+(\d+) kB/.exec(readFileSync(`/proc/${w.pid}/status`, 'utf8'))?.[1];
  await stop(g);
  await stop(w, k === stages.length - 2 ? 'SIGKILL' : 'SIGTERM');
  const begun = generations().filter((x) => !had.has(x.id));
  for (const x of begun) by.set(x.id, name);
  console.log(`\n${name}: ${begun.length} generations begun, rules ${begun.map((x) => seeds().get(x.id)?.rule ?? '?').join(' ')}; the page played ${page.parts.length - said} parts; most memory ${(peak / 1024).toFixed(0)} MB; stream ${JSON.stringify(h.stream).slice(0, 120)}`);
  check(h.stream?.state === 'serving', 'its stream serves');
  check(begun.length >= 3, 'at least three generations begun');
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
