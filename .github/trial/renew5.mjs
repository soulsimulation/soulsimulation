// Trial only, never merged: a home made and used by an older client, in a world that then serves the next one; and back.
// One home holds a creator and a Soul (as a person's does). The world is a local one of this checkout's engine, made here. What it
// serves is changed as a release does it (the folder replaced, no restart). A watcher in a home of its own never renews and
// sees the Soul from outside; it talks to it all the way. Every client reads with the library it is shipped with. Fake minds.
//   node renew.mjs <older version> <next client's release.json, or a published version> <pin-main.json> <arm: still|going> [port]
// The renewal alone, with the Soul's own log: one home for creator and Soul, both processes running. `still`: nobody types
// anything, the agents only hold `wait`; `going`: the creator edits one thing after another and the Soul walks to and fro as the change comes. Then the way back.
import { spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, cpSync } from 'node:fs';
import { join, resolve, dirname } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as sleep } from 'node:timers/promises';
const here = (p) => import(pathToFileURL(resolve(p)).href);
const { testOwner, creatorGrantOf } = await here('tools/playtest/rack-bay/staged.mjs');
const { served: servedSet, readPin } = await here('v2/client/pin.mjs');
const [old, nextFile, pinMain, arm, port = '7600'] = process.argv.slice(2);
const built = nextFile.endsWith('.json'), next = built ? JSON.parse(readFileSync(nextFile, 'utf8')) : { version: nextFile }, main = JSON.parse(readFileSync(pinMain, 'utf8'));
const dir = resolve('.local/r2-renew', arm), lib = join(dir, 'lib'), served = join(lib, 'client');
rmSync(dir, { recursive: true, force: true }); mkdirSync(lib, { recursive: true });
const t0 = Date.now(), at = () => ((Date.now() - t0) / 1000).toFixed(1), base = `http://127.0.0.1:${port}`, world = `${base}/w/dev/`;
const clean = (x) => String(x).replaceAll(base, '<site>').replaceAll(process.cwd(), '<checkout>');
const say = (...x) => console.log(clean(`[${old} ${at()}] ${x.join(' ')}`));
let red = 0; const see = (what, ok, more = '') => { if (!ok) red++; say(`${ok ? 'ok ' : 'RED'} ${what}${more === '' ? '' : `: ${more}`}`); return ok; };
const note = (what, more) => say(`NOTE ${what}: ${typeof more === 'string' ? more : JSON.stringify(more)}`);

/** Puts `version`'s served set where the world serves from, as `release.sh move` does. */
const sets = {};
async function serve(version) {
  if (!sets[version]) {
    const all = [main, ...main.supported], of = all.find((r) => r.version === version);
    const pin = built && version === next.version ? { version, sha256: next.sha256, bytes: next.bytes, kit: { version: next.kit.version, protocol: next.kit.protocol }, minVersion: main.minVersion, supported: all.map(({ version, sha256, bytes }) => ({ version, sha256, bytes })) }
      : { ...readPin(), version, sha256: of.sha256, bytes: of.bytes, minVersion: main.minVersion, supported: [] };
    await servedSet({ out: sets[version] = join(dir, 'sets', version), pin, ...(built && version === next.version ? { from: join(dirname(resolve(nextFile)), `soul-client-${version}.tar`) } : {}) });
  }
  const staged = join(lib, '.staged'); cpSync(sets[version], staged, { recursive: true });
  rmSync(`${served}.previous`, { recursive: true, force: true }); if (existsSync(served)) renameSync(served, `${served}.previous`); renameSync(staged, served);
  say(`== the world serves ${version}`);
}
const config = async () => (await (await fetch(new URL('v1/config', world))).json()).soulClient?.version;

let owner;
function seat(name, more = {}) {
  const folder = join(dir, name), home = join(folder, '.souls'), first = join(folder, 'soul.mjs');
  mkdirSync(home, { recursive: true, mode: 0o700 }); copyFileSync(join(served, 'soul.mjs'), first);
  const env = { PATH: process.env.PATH, HOME: folder, SOULS_HOME: home, BRAIN_MODE: 'fake', ...more };
  const run = (words, { show = 500, ms = 120_000, quiet = false } = {}) => new Promise((done) => {
    // the home's own client once it is there, as an agent is told to run it
    const file = [join(home, 'bin', 'soul.mjs'), join(home, 'bin', 'eden.mjs'), first].find((f) => existsSync(f)), t = Date.now();
    const p = spawn(process.execPath, [file, ...words], { cwd: folder, env, stdio: ['ignore', 'pipe', 'pipe'] });
    let o = '', e = '', approved = null; const kill = setTimeout(() => p.kill('SIGKILL'), ms);
    const read = () => { const m = !approved && /(?:shows the code |"code":")([A-Z0-9]{3,}(?:-[A-Z0-9]+)*)/.exec(o + e); if (m && words.includes('pair')) approved = owner.post('/v1/pair/approve', { code: m[1], confirm: true }).then((r) => r.status); };
    p.stdout.on('data', (d) => { o += d; read(); }); p.stderr.on('data', (d) => { e += d; read(); });
    p.on('close', async (code) => {
      clearTimeout(kill); await approved; let j = null; try { j = JSON.parse(o); } catch { for (const l of o.split('\n')) try { j = JSON.parse(l); } catch { /* not JSON */ } }
      if (!quiet) say(`${name} $ ${words.join(' ')}\n   ${((Date.now() - t) / 1000).toFixed(1)} s, exit ${code}: ${(o || e).trim().slice(0, show)}`);
      done({ j: j ?? {}, code, text: o || e });
    });
  });
  return { name, home, run };
}
const versionOf = async (s) => (await s.run(['version'], { quiet: true })).j.local;
const until = async (f, ms, every = 1000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(every)) { const v = await f(); if (v) return v; } return null; };
const record = (s) => { try { return JSON.parse(readFileSync(join(s.home, 'upgrade', 'auto.json'), 'utf8')); } catch { return null; } };

let rig, ok = false; const seats = [];
try {
  await serve(old);
  rig = spawn('bash', ['v2/tools/dev/run.sh', '--dir', join(dir, 'world'), '--port', port, '--client', served, '--facts', 'worlds/templates/empty/facts.json'], { stdio: ['ignore', 'pipe', 'pipe'], detached: true });
  let out = ''; rig.stdout.on('data', (d) => { out += d; }); rig.stderr.on('data', (d) => { out += d; });
  if (!await until(() => /^ready /m.test(out) || rig.exitCode !== null, 300_000, 200) || rig.exitCode !== null) throw Error(`the world did not start: ${out.slice(-600)}`);
  owner = testOwner(base); see(`the world serves ${old}`, await config() === old, await config());

  // Six homes one after the other, each made by the older client and renewed by itself while Eve talks: every other line
  // names the Soul (`say --to`), the others name nobody. Nobody types a command of the Soul but its listener.
  const { request } = await import(pathToFileURL(join(process.env.SOUL_SRC, 'src/daemon/client.mjs')).href), { runtimeOf } = await import(pathToFileURL(join(process.env.SOUL_SRC, 'src/home/home.mjs')).href);
  const eve = seat('watcher', { SOULS_CLIENT_CHECK_MS: String(24 * 3600_000) }); seats.push([eve, ['quit']]);
  await eve.run(['pair', world, '--name', 'Eve', '--wait'], { show: 200 }); await eve.run(['act', 'walk:1,3', '--wait'], { show: 200 });
  const NAMES = ['Bo', 'Cy', 'Dax', 'Finn', 'Gus', 'Hal'], SPOTS = ['0,1', '2,1', '-1,2', '3,2', '0,5', '2,5'], EVERY = 350;
  const listenWith = arm === 'wordsnext' ? (s) => ['next', '--within', `${s}s`] : (s) => ['wait', String(s)];
  const iso = (t) => (t === null ? 'none' : new Date(t).toISOString().slice(14, 23)), files = (d) => readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(join(d, e.name)) : e.isFile() ? [join(d, e.name)] : []));
  const read = (f) => { try { return readFileSync(f); } catch { return Buffer.alloc(0); } };
  const total = { named: { said: 0, beside: 0, missed: 0, missedBeside: 0, inPending: 0, gone: 0 }, unnamed: { said: 0, beside: 0, missed: 0, missedBeside: 0, inPending: 0, gone: 0 } }; let renewals = 0;
  for (const [c, name] of NAMES.entries()) try {
    await serve(old); const me = seat(`home-${name}`), base0 = (c + 1) * 1000; seats.push([me, ['quit']]);
    if (c % 2 === 0) { seats.push([me, ['god', 'quit']]); const g = await me.run(['god', 'pair', world, '--creator', creatorGrantOf(await owner.owned()), '--wait'], { quiet: true }); note(`${name}: a creator in the same home`, g.j.ok !== false && g.code === 0); }
    await me.run(['pair', world, '--name', name, '--wait'], { quiet: true }); await until(async () => (await me.run(['status'], { quiet: true })).j.body, 60_000);
    const w = await me.run(['act', `walk:${SPOTS[c]}`, '--wait'], { quiet: true }); const soul = Object.keys(JSON.parse(readFileSync(join(me.home, 'credentials.json'), 'utf8')).souls).find((s) => s.startsWith('s_')), rt = runtimeOf(me.home, soul);
    const version = async () => request(rt.socket, { op: 'status', peek: true }, 3000).then((r) => r.daemonClient?.version, () => null), was = await version();
    const told = [], heardAt = new Map(), refused = [], bad = [], all = []; let on = true, n = base0;
    const take = (text, t = Date.now()) => { for (const m of text.matchAll(/, line (\d+)\./g)) if (!heardAt.has(+m[1])) heardAt.set(+m[1], t); };
    const listen = (async () => { while (on) { const a = Date.now(), r = await me.run(listenWith(5), { quiet: true }); take(r.text); if (r.code !== 0 && !(arm === 'wordsnext' && r.code === 3)) bad.push(`${iso(a)} to ${iso(Date.now())} exit ${r.code}: ${r.text.slice(0, 200)}`); await sleep(50); } })();
    const talk = (async () => { while (on) { const k = ++n, named = k % 2 === 0, s0 = Date.now(); all.push(eve.run(named ? ['say', '--to', name, `${name}, line ${k}.`] : ['say', `Nice day, line ${k}.`], { quiet: true }).then((s) => (s.j.ok === true ? told.push({ k, named, from: s0, to: Date.now() }) : refused.push(s.j.code ?? s.text.slice(0, 80))))); await sleep(EVERY); } })();
    await sleep(6000); await serve(next.version); const change = Date.now(); const done = await until(() => record(me)?.ok !== undefined && record(me), 4 * 60_000, 200);
    await until(async () => (await version()) === next.version, 30_000, 300); await sleep(6000); on = false; await Promise.all([listen, talk]); await Promise.all(all); const now = await version();
    for (let i = 0; i < 3; i++) take((await me.run(listenWith(3), { quiet: true })).text);
    if (done?.ok !== true || now !== next.version) { note(`${name}: NOT renewed, left out`, { was, now, done }); continue; } renewals++;
    // the change: from the older process's last line to 1.5 s after the new one's sign-in, as the Soul's own log has them
    const log = readFileSync(rt.log, 'utf8').split('\n').filter((l) => Date.parse(l.slice(0, 24)) >= change), t = (re) => { const l = log.find((x) => re.test(x)); return l ? Date.parse(l.slice(0, 24)) : null; };
    const from = t(/ stopping/), to = t(/ signed in/), beside = (x) => from !== null && to !== null && x.to >= from - 300 && x.from <= to + 1500;
    const pend = await me.run(['pending'], { quiet: true }), kept = (pend.j.inbox?.items ?? []).map((i) => +/line (\d+)/.exec(i.words ?? '')?.[1]), inbox = (() => { try { return JSON.parse(read(rt.state)).inbox ?? {}; } catch { return {}; } })();
    // the inbox's own list of what it was ever given (`seen`: a moment for each, no words): whether this client had the word at all
    const had = (x) => (inbox.seen ?? []).some((i) => i.saidAt >= x.from - 50 && i.saidAt <= x.to + 50), tolds = (x) => (inbox.told ?? []).filter((i) => i.at >= x.from - 50 && i.at <= x.to + 50).map((i) => i.by), all1 = files(me.home);
    for (const kind of ['named', 'unnamed']) { const of = told.filter((x) => x.named === (kind === 'named')), missed = of.filter((x) => !heardAt.has(x.k)), s = total[kind];
      s.said += of.length; s.beside += of.filter(beside).length; s.missed += missed.length; s.missedBeside += missed.filter(beside).length; s.inPending += missed.filter((x) => kept.includes(x.k)).length; s.gone += missed.filter((x) => !kept.includes(x.k)).length;
      note(`${name}, ${was} to ${now}, ${kind}`, { said: of.length, beside: of.filter(beside).length, missed: missed.map((x) => x.k), inPending: missed.filter((x) => kept.includes(x.k)).map((x) => x.k), everGiven: of.filter(had).length });
      for (const x of missed) say(`   MISSED ${kind} ${x.k} said ${iso(x.from)} to ${iso(x.to)}${beside(x) ? `, ${x.to < from ? 'before the stop' : x.from > to ? `${x.from - to} ms after the sign-in` : 'in the change'}` : ', away from the change'}; in pending ${kept.includes(x.k)}; given to this client's inbox ${had(x)}; told ${JSON.stringify(tolds(x))}; in files ${all1.filter((f) => read(f).includes(`, line ${x.k}.`)).map((f) => f.slice(me.home.length + 1)).join(', ') || 'none'}`); }
    say(`   change ${iso(from)} to ${iso(to)}, ${to - from} ms; walked ${w.j.ok}; refused ${JSON.stringify([...new Set(refused)])} ${refused.length}; coverage ${JSON.stringify(pend.j.inbox?.coverage ?? null)}; losses ${JSON.stringify(pend.j.inbox?.losses ?? null)}`);
    for (const x of told.sort((a, b) => a.k - b.k)) if (beside(x)) say(`   ${x.named ? 'named  ' : 'unnamed'} ${x.k} said ${iso(x.from)} to ${iso(x.to)}, ${heardAt.has(x.k) ? `heard ${iso(heardAt.get(x.k))}` : 'NEVER HEARD'}`);
    for (const l of log.filter((l) => /stopping|listening|signed in|not signed in|another client|synced|kinds|inbox/.test(l)).slice(0, 14)) say(`   log ${l.slice(14, 23)} ${l.slice(25, 140)}`);
    for (const b of bad.slice(0, 5)) say(`   listener ${b}`);
    await me.run(['quit'], { quiet: true, ms: 15_000 }); if (c % 2 === 0) await me.run(['god', 'quit'], { quiet: true, ms: 15_000 });
  } catch (e) { say(`FAILED ${name}: ${e.stack?.split('\n').slice(0, 3).join(' | ')}`); }
  note('TOTAL', { renewals, ...total }); say('RESULT measured, nothing judged'); ok = renewals > 0;
} catch (e) { say(`FAILED ${e.stack?.split('\n').slice(0, 4).join(' | ')}`); }
finally { for (const [s, w] of seats) await s.run(w, { quiet: true, ms: 15_000 }).catch(() => {}); if (rig?.exitCode === null) { try { process.kill(-rig.pid, 'SIGTERM'); } catch { /* gone */ } } await sleep(1500); }
process.exit(ok ? 0 : 1);
