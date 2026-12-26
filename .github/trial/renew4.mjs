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
  await eve.run(['pair', world, '--name', 'Eve', '--wait'], { show: 200 }); await eve.run(['act', 'walk:1,3', '--wait'], { show: 200 }); // talk carries 5 m: Bo stays within 4 m of here
  const told = [], saidAt = new Map(), heardAt = new Map(), heard = new Set(), gone = [], edits = [], walks = [], failedWaits = []; let on = true, n = 0, inWalk = 0;
  const watch = (async () => { while (on) {
    n++; const asked = new Date().toISOString(); const s = await eve.run(['say', '--to', 'Bo', `Bo, line ${n}.`], { quiet: true }); saidAt.set(n, `${asked} to ${new Date().toISOString()}`); if (s.j.ok === true) told.push(n); else note(`Eve's line ${n}`, s.text.slice(0, 300));
    const f = await eve.run(['find', 'Bo'], { quiet: true }); if (!(f.j.found ?? []).some((r) => r.id === body || r.body === body)) gone.push(`${at()} ${f.text.slice(0, 200)}`); await sleep(2500); } })();
  const listen = (async () => { while (on) { const w = await me.run(['wait', '5'], { quiet: true }); if (w.code !== 0 || w.j.ok === false) failedWaits.push(`${at()} ${w.text.slice(0, 160)}`); for (const m of w.text.matchAll(/Bo, line (\d+)\./g)) { if (!heardAt.has(+m[1])) heardAt.set(+m[1], new Date().toISOString()); heard.add(+m[1]); } await sleep(200); } })();
  let busy = arm === 'going', k = 0;
  const build = (async () => { while (on) { if (!busy) { await sleep(200); continue; } k++; const r = await god('place', 'eden:bench', '--in', ground.id, '--at', `${-20 + 3 * (k % 12)},${-10 - 3 * Math.floor(k / 12)}`, '--title', `Bench ${k}`); edits.push({ k, at: at(), ok: r.j.ok === true, ...(r.j.ok === true ? {} : { said: r.text.slice(0, 260) }) }); await sleep(100); } })();
  const walk = (async () => { let w = 0; while (on) { if (!busy) { await sleep(200); continue; } w++; const r = await me.run(['act', `walk:${w % 2 ? 3 : -1},0`, '--wait'], { quiet: true }); for (const m of r.text.matchAll(/Bo, line (\d+)\./g)) { heard.add(+m[1]); inWalk++; } walks.push({ w, at: at(), ok: r.j.ok === true, ...(r.j.ok === true ? {} : { said: r.text.slice(0, 260) }) }); } })();
  await sleep(10_000);
  await serve(next.version); const change = Date.now();
  const inFile = () => { try { return /^const VERSION = "(\d+\.\d+\.\d+)";$/m.exec(readFileSync(join(me.home, 'bin', 'eden.mjs'), 'utf8'))?.[1]; } catch { return null; } };
  const passed = []; let was = null; const eye = setInterval(() => { const r = JSON.stringify(record(me)); if (r !== was) { was = r; passed.push(`${at()} ${r}`); } }, 100);
  if (busy) { await sleep(100_000); note('after 100 s of editing and walking without a pause', { client: inFile(), both: await running() }); }
  busy = false; // nobody edits or walks from here on: what waited may be done now
  const done = await until(() => record(me)?.ok !== undefined && record(me), 12 * 60_000, 200); clearInterval(eye); for (const p of passed) say(`   record ${p}`);
  see(`the home renewed itself to ${next.version}, at its first try`, done?.ok === true && inFile() === next.version, `${((Date.now() - change) / 1000).toFixed(0)} s after`);
  const both = await until(async () => { const r = await running(); return r.creator.connected && r.Bo.connected && r; }, 30_000) ?? await running();
  see(`both processes run ${next.version} and are signed in, with nobody typing`, ['creator', 'Bo'].every((w) => both[w].v === next.version && both[w].connected), JSON.stringify(both));
  if (arm === 'going') {
    const bad = edits.filter((e) => !e.ok), off = walks.filter((e) => !e.ok); note('edits', `${edits.length} asked, ${bad.length} refused`); for (const e of bad.slice(0, 6)) say(`   edit ${JSON.stringify(e)}`); note('walks', `${walks.length} asked, ${off.length} refused`); for (const e of off.slice(0, 6)) say(`   walk ${JSON.stringify(e)}`);
    const there = JSON.stringify((await god('describe')).j); const lost = edits.filter((e) => e.ok && !there.includes(`Bench ${e.k}"`)); note('benches said to be placed that `describe` does not name', lost.length ? lost.slice(0, 8).map((e) => e.k) : 'none');
  }
  see('the creator edits on it', (await god('place', 'eden:bench', '--in', ground.id, '--at', '30,30')).j.ok === true); see('the Soul acts on it', (await me.run(['act', 'walk:3,3', '--wait'], { quiet: true })).j.ok === true);
  await sleep(25_000);

  // ---- the way back: the home as its owner puts it back, then a creator's command
  await serve(old); const rb = await me.run(['upgrade', '--rollback'], { show: 500 }); see('upgrade --rollback', rb.code === 0 && rb.j.ok !== false); see(`the home is on ${old}`, inFile() === old);
  const after = await running(); note(`both processes on ${old} again, before any command`, after); see('the Soul runs on it', after.Bo.v === old);
  const g = await me.run(['god', 'status'], { show: 300 }); see('a creator\'s command brings its process back', g.j.ok === true); const last = await until(async () => { const r = await running(); return r.creator.connected && r; }, 30_000);
  see(`on ${old}`, last?.creator.v === old, JSON.stringify(last)); see('and it edits', (await god('place', 'eden:bench', '--in', ground.id, '--at', '33,30')).j.ok === true); see('one act of the Soul', (await me.run(['act', 'walk:2,2', '--wait'], { quiet: true })).j.ok === true);
  await sleep(12_000); on = false; await Promise.all([watch, listen, build, walk]);
  const lost = told.filter((x) => !heard.has(x) && x < n - 2); see('its agent heard every line, both changes included', lost.length === 0, `${heard.size} of ${told.length}, lost ${lost.join(' ') || 'none'}`); for (const x of told) say(`   line ${x} said ${saidAt.get(x)}, heard ${heardAt.get(x) ?? 'NEVER'}`);
  see('Eve saw Bo in the world all the way', gone.length === 0, gone.slice(0, 3).join(' | ')); note('waits that failed', failedWaits.slice(0, 8)); note('lines that came with the answer of a walk', inWalk);
  for (const s of [made, bo]) { say(`---- log ${s.slice(0, 2)}`); for (const l of readFileSync(runtimeOf(me.home, s).log, 'utf8').split('\n').slice(-45)) console.log(clean(l.slice(0, 260))); }
  say(`RESULT ${red ? `${red} RED` : 'all as it should be'}`); ok = red === 0;
} catch (e) { say(`FAILED ${e.stack?.split('\n').slice(0, 4).join(' | ')}`); }
finally { for (const [s, w] of seats) await s.run(w, { quiet: true, ms: 15_000 }).catch(() => {}); if (rig?.exitCode === null) { try { process.kill(-rig.pid, 'SIGTERM'); } catch { /* gone */ } } await sleep(1500); }
process.exit(ok ? 0 : 1);
