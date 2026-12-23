// Trial only (#8092): one Eden log, its public stream made again from the first record by two engines, compared file by file.
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync, cpSync, existsSync, mkdirSync, openSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
const [facts, out, base, head, secondsArg] = process.argv.slice(2), seconds = Number(secondsArg);
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const env = { ...process.env, SOULS_STREAM_GENERATION_PARTS: '20', SOULS_STREAM_PRUNE_GRACE_S: '86400', LAPS: 'probe' };
mkdirSync(out, { recursive: true });
const start = (name, cmd, args) => { const fd = openSync(join(out, `${name}.log`), 'a'); const p = spawn(cmd, args, { stdio: ['ignore', fd, fd], env }); p.gone = new Promise((ok) => p.on('exit', (c, s) => { p.over = true; ok([c, s]); })); return p; };
const log = (name) => { try { return readFileSync(join(out, `${name}.log`), 'utf8'); } catch { return ''; } };
const until = async (p, name, re, tries = 1200) => { for (let i = 0; i < tries; i++) { const m = re.exec(log(name)); if (m) return m; if (p.over) break; await sleep(100); } throw new Error(`${name}: no ${re}: ${log(name).slice(-600)}`); };
const stop = async (p) => { p.kill('SIGTERM'); await Promise.race([p.gone, sleep(20000)]); if (!p.over) p.kill('SIGKILL'); };
// the live world, by the engine before
const world = join(out, 'world'), entries = join(out, 'entries');
cpSync('content/kinds', entries, { recursive: true });
execFileSync(join(base, 'worldd'), ['seed', '--facts', facts, '--dir', world, '--souls', '10', '--at', '0,0', '--entries', entries], { stdio: ['ignore', 'ignore', 'inherit'] });
const w = start('live', join(base, 'worldd'), ['serve', '--dir', world, '--socket', join(out, 'w.sock')]);
await until(w, 'live', /listening /);
const g = start('gateway', join(base, 'gatewayd'), ['--listen', 'localhost:0', '--world', join(out, 'w.sock'), '--tokens', join(world, 'tokens'), '--build', `1220${'0'.repeat(64)}`, '--entries', join(world, 'entries')]);
const [, address] = await until(g, 'gateway', /listening (\S+)/);
const kinds = [['walk', 'eden:walk'], ['say', 'eden:say'], ['sit-ground', 'eden:sit-ground'], ['gesture', 'eden:wave'], ['walk', 'eden:walk'], ['sit', 'eden:sit'], ['walk', 'eden:walk'], ['eat', 'eden:eat'], ['say', 'eden:say']];
const acts = [];
for (let k = 0; k * 4 < seconds; k++) for (let a = 0; a < 10; a++) { const [kind, verb] = kinds[(k + a) % kinds.length]; acts.push(`${Math.round((k * 4 + a * 0.4) * 1000)} ${a} ${kind} ${verb}`); }
writeFileSync(join(out, 'schedule.txt'), `# mixed\n${acts.join('\n')}\n`);
mkdirSync(join(out, 'driver'));
const d = start('driver', join(base, 'driver'), ['--schedule', join(out, 'schedule.txt'), '--dir', join(out, 'driver'), '--remote', `ws://${address}`, '--tokens', join(world, 'souls.tokens'), '--speech']);
await Promise.race([d.gone, sleep((seconds + 60) * 1000)]);
await stop(g); await stop(w);
try { const r = JSON.parse(readFileSync(join(out, 'driver/report.json'), 'utf8')); console.log('driver', JSON.stringify({ minutes: r.perMinute, answers: r.answers ?? r.kinds }).slice(0, 700)); } catch (e) { console.log('driver report', String(e), log('driver').slice(-500)); }
const files = (dir, at = '') => existsSync(join(dir, at)) ? readdirSync(join(dir, at), { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(dir, join(at, e.name)) : [join(at, e.name)])) : [];
const sums = (dir) => new Map(files(join(dir, 'views')).filter((f) => /\/g\//.test(f) && !f.endsWith('.tmp')).map((f) => [f, createHash('sha256').update(readFileSync(join(dir, 'views', f))).digest('hex')]));
const settled = async (dir, p, name) => { let last = '', since = Date.now(); for (let i = 0; i < 2400; i++) { if (p.over) throw new Error(`${name} ended: ${log(name).slice(-600)}`); let n = 0; try { n = JSON.parse(readFileSync(join(dir, 'health.json'), 'utf8')); } catch { /* being written */ } const at = JSON.stringify([n.stream, files(join(dir, 'views')).filter((f) => f.endsWith('/baseline')).length]); if (at !== last) { last = at; since = Date.now(); } if (/serving/.test(at) && Date.now() - since > 6000) return; await sleep(250); } throw new Error(`${name} never settled: ${last}`); };
// a second making of the whole stream, from the first record
const again = async (name, bin, kills) => {
  const dir = join(out, name);
  cpSync(world, dir, { recursive: true });
  for (const f of ['views', 'stream-backup', '.stream-recovery-store', 'health.json']) rmSync(join(dir, f), { recursive: true, force: true });
  let killed = 0;
  for (let k = 0; k < kills; k++) {
    const p = start(name, join(bin, 'worldd'), ['serve', '--dir', dir, '--socket', join(out, `${name}.sock`)]);
    // killed as soon as a new baseline shows or is being written, at another moment each time
    const had = files(join(dir, 'views')).filter((f) => /baseline/.test(f)).length;
    for (let i = 0; i < 3000 && !p.over && files(join(dir, 'views')).filter((f) => /baseline/.test(f)).length <= had; i++) await sleep(4);
    await sleep([0, 2, 5, 9, 15, 30, 60, 120, 1, 3, 7, 20, 45, 90, 200, 400][k % 16]);
    p.kill('SIGKILL'); await p.gone; killed++;
  }
  const p = start(name, join(bin, 'worldd'), ['serve', '--dir', dir, '--socket', join(out, `${name}.sock`)]);
  await settled(dir, p, name); await stop(p);
  const s = sums(dir); s.killed = killed;
  return s;
};
const compare = (what, a, b) => {
  const gens = (m) => new Set([...m.keys()].map((f) => /\/g\/([^/]+)\//.exec(f)[1])), first = (m, x) => [...m.keys()].find((f) => f.endsWith(`/g/${x}/0`));
  const both = [...a.keys()].filter((f) => b.has(f)), same = both.filter((f) => a.get(f) === b.get(f)), ga = gens(a), gb = gens(b);
  const shared = [...ga].filter((x) => gb.has(x)), firsts = shared.filter((x) => first(a, x) && a.get(first(a, x)) === b.get(first(b, x)));
  const bases = both.filter((f) => f.endsWith('/baseline')), baseSame = bases.filter((f) => a.get(f) === b.get(f)), texts = both.filter((f) => f.endsWith('/baseline.text')), textSame = texts.filter((f) => a.get(f) === b.get(f));
  console.log(`${what}: generations ${ga.size}/${gb.size}, shared ${shared.length}; baselines the same ${baseSame.length} of ${bases.length}, their words ${textSame.length} of ${texts.length}; first parts the same ${firsts.length} of ${shared.length}; files ${a.size}/${b.size}, in both ${both.length}, the same ${same.length}; kills ${b.killed}`);
  const odd = [...new Set([...a.keys(), ...b.keys()])].filter((f) => a.get(f) !== b.get(f)).map((f) => `${f.replace(/.*\/g\/(.{6})[^/]*/, '$1')}${a.has(f) ? '' : ' (only after)'}${b.has(f) ? '' : ' (only before)'}`);
  console.log(`  not the same: ${odd.slice(0, 24).join(', ') || 'none'}`);
};
const before = await again('before', base, 0), after = await again('after', head, 0);
compare('before and after', before, after);
compare('before and after, killed on the way', before, await again('killed', head, 12));
// a switch back: the engine before opens what the new one wrote and goes on
const back = join(out, 'after');
{ const n = files(join(back, 'views')).length, p = start('back', join(base, 'worldd'), ['serve', '--dir', back, '--socket', join(out, 'b.sock')]); await until(p, 'back', /listening /); await sleep(25000); const h = JSON.parse(readFileSync(join(back, 'health.json'), 'utf8')); console.log(`switch back: stream ${JSON.stringify(h.stream).slice(0, 200)}, files ${n} -> ${files(join(back, 'views')).length}`); await stop(p); }
console.log('largest baseline', Math.max(...files(join(out, 'after/views')).filter((f) => f.endsWith('/baseline')).map((f) => statSync(join(out, 'after/views', f)).size)));
for (const n of ['live', 'before', 'after', 'killed', 'back']) { const bad = log(n).split('\n').filter((l) => /panick|degraded|stopped, the world|refus|set aside/.test(l)); console.log(n, 'said', bad.length ? bad.slice(0, 5).join(' | ').slice(0, 800) : 'nothing wrong'); }
