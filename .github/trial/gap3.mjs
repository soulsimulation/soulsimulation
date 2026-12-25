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

  const me = seat('home'), god = (...w) => me.run(['god', ...w], { quiet: true }); seats.push([me, ['quit']], [me, ['god', 'quit']]);
  await me.run(['god', 'pair', world, '--creator', creatorGrantOf(await owner.owned()), '--wait'], { show: 200 });
  await me.run(['pair', world, '--name', 'Bo', '--wait'], { show: 200 });
  await until(async () => (await god('status')).j.connected, 60_000);
  const body = (await until(async () => { const s = (await me.run(['status'], { quiet: true })).j; return s.body && s; }, 60_000))?.body;
  const nodes = (await god('describe')).j.nodes ?? [], ground = nodes.find((n) => /ground/.test(n.kind)) ?? nodes[0];
  const ids = Object.keys(JSON.parse(readFileSync(join(me.home, 'credentials.json'), 'utf8')).souls), made = ids.find((s) => s.startsWith('c_')), bo = ids.find((s) => s.startsWith('s_'));
  const { request } = await import(pathToFileURL(join(process.env.SOUL_SRC, 'src/daemon/client.mjs')).href), { runtimeOf } = await import(pathToFileURL(join(process.env.SOUL_SRC, 'src/home/home.mjs')).href);
  /** Both processes as they run, asked straight, so that nothing here starts one. */
  const running = async () => Object.fromEntries(await Promise.all([['creator', made], ['Bo', bo]].map(async ([k, s]) => [k, await request(runtimeOf(me.home, s).socket, { op: 'status', peek: true }, 3000).then((r) => ({ v: r.daemonClient?.version, connected: r.connected, going: r.going, replaced: !!r.replaced }), (e) => ({ none: e.code ?? e.message }))])));
  note(`both processes on ${old}`, await running());
  const eve = seat('watcher', { SOULS_CLIENT_CHECK_MS: String(24 * 3600_000) }); seats.push([eve, ['quit']]);
  await eve.run(['pair', world, '--name', 'Eve', '--wait'], { show: 200 }); await eve.run(['act', 'walk:1,3', '--wait'], { show: 200 });
  let base0 = 0; const listenWith = arm === 'gapnext' ? (sec) => ['next', '--within', `${sec}s`] : (sec) => ['wait', String(sec)];
  const round = async (label) => { base0 += 100; const told = [], heard = new Set(), heardAt = new Map(), refused = [], began = Date.now(); let on = true, n = base0; const all = [], stops = [];
    const listen = (async () => { while (on) { const w = await me.run(listenWith(arm === 'gapnext' ? 10 : 3), { quiet: true }); for (const m of w.text.matchAll(/(?:Bo|Nice day), line (\d+)\./g)) { if (!heardAt.has(+m[1])) heardAt.set(+m[1], Date.now()); heard.add(+m[1]); } await sleep(50); } })();
    const talk = (async () => { while (on) { const k = ++n, s0 = Date.now(); const plain = arm === 'gapplain'; all.push(eve.run(plain ? ['say', `Nice day, line ${k}.`] : ['say', '--to', 'Bo', `Bo, line ${k}.`], { quiet: true }).then((s) => (s.j.ok === true ? told.push({ k, from: s0, to: Date.now() }) : refused.push(s.j.code)))); await sleep(700); } })();
    await sleep(4000); for (let i = 0; i < 4; i++) { const a = Date.now(); await request(runtimeOf(me.home, bo).socket, { op: 'stop' }, 5000).catch(() => {}); await sleep(900); await me.run(['status'], { quiet: true }); stops.push([a, Date.now()]); await sleep(5000); }
    await sleep(4000); on = false; await Promise.all([listen, talk]); await Promise.all(all); for (let i = 0; i < 4; i++) for (const m of (await me.run(listenWith(arm === 'gapnext' ? 10 : 5), { quiet: true })).text.matchAll(/(?:Bo|Nice day), line (\d+)\./g)) { if (!heardAt.has(+m[1])) heardAt.set(+m[1], Date.now()); heard.add(+m[1]); }
    const lost = told.filter((x) => !heard.has(x.k)), inGap = (x) => stops.some(([a, b]) => x.to >= a && x.from <= b);
    note(label, { said: told.length, refused: [...new Set(refused)], lost: lost.length, lostBesideAStart: lost.filter(inGap).length, saidBesideAStart: told.filter(inGap).length }); 
    // every line with its time, what this process wrote beside it, and where a line nobody was handed is kept all the same
    const iso = (t) => new Date(t).toISOString().slice(14, 23);
    for (const [a, b] of stops) say(`   stopped ${iso(a)}, asked again ${iso(b)}`);
    for (const l of readFileSync(runtimeOf(me.home, bo).log, 'utf8').split('\n')) if (Date.parse(l.slice(0, 24)) >= began && /stopping|listening|signed in|inbox/.test(l)) say(`   log ${l.slice(14, 23)} ${l.slice(25, 120)}`);
    for (const x of told) if (inGap(x) || lost.includes(x)) say(`   line ${x.k} said ${iso(x.from)} to ${iso(x.to)}, ${heardAt.has(x.k) ? `heard ${iso(heardAt.get(x.k))}` : heard.has(x.k) ? 'heard at the end' : 'NEVER HEARD'}`);
    const files = (d) => readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(join(d, e.name)) : e.isFile() ? [join(d, e.name)] : []));
    const pending = (await me.run(['pending'], { quiet: true })), events = (await me.run(['events', '--since', '0'], { quiet: true })), all1 = files(me.home);
    for (const x of lost) { const w = `${arm === 'gapplain' ? 'Nice day' : 'Bo'}, line ${x.k}.`; say(`   line ${x.k}: in files ${all1.filter((f) => (() => { try { return readFileSync(f).includes(w); } catch { return false; } })()).map((f) => f.slice(me.home.length + 1)).join(', ') || 'none'}; in pending ${pending.text.includes(w)}; in events ${events.text.includes(w)}`); }
    const kept = pending.j.inbox ?? {}, numbers = (kept.items ?? []).map((i) => /line (\d+)/.exec(i.words ?? '')?.[1]);
    note('the kept words in `pending`', { count: numbers.length, ofThisRound: numbers.filter((x) => +x > base0).length, lostLinesAmongThem: lost.filter((x) => numbers.includes(String(x.k))).map((x) => x.k), losses: kept.losses, complete: kept.coverage?.complete });
    note('wakes waiting', JSON.stringify(pending.j.wakes ?? pending.j.open ?? null).slice(0, 300));
    note('the file of names the gateway keeps words by', files(join(dir, 'world')).filter((f) => f.endsWith('.souls')).map((f) => `${f.slice(dir.length + 1)}, ${readFileSync(f, 'utf8').split('\n').filter((l) => l.startsWith('words')).length} names`));
    return lost.length; };
  await round(`${old}, its Soul's process started again four times`);
  await serve(next.version); await until(() => record(me)?.ok !== undefined && record(me), 6 * 60_000, 200); await sleep(3000); note('now', await running());
  await round(`${next.version}, the same`); say('RESULT measured, nothing judged'); ok = true;
} catch (e) { say(`FAILED ${e.stack?.split('\n').slice(0, 4).join(' | ')}`); }
finally { for (const [s, w] of seats) await s.run(w, { quiet: true, ms: 15_000 }).catch(() => {}); if (rig?.exitCode === null) { try { process.kill(-rig.pid, 'SIGTERM'); } catch { /* gone */ } } await sleep(1500); }
process.exit(ok ? 0 : 1);
