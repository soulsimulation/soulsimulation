// Trial only, never merged: a home made and used by an older client, in a world that then serves the next one; and back.
// One home holds a creator and a Soul (as a person's does). The world is a local one of this checkout's engine, made here. What it
// serves is changed as a release does it (the folder replaced, no restart). A watcher in a home of its own never renews and
// sees the Soul from outside; it talks to it all the way. Every client reads with the library it is shipped with. Fake minds.
//   node renew.mjs <older version> <next client's release.json, or a published version> <pin-main.json> <arm: still|going> [port]
// The renewal alone, with the Soul's own log: one home for creator and Soul, both processes running. `still`: nobody types
// anything, the agents only hold `wait`; `going`: the creator edits one thing after another and the Soul walks to and fro as the change comes. Then the way back.
import { spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, cpSync, writeFileSync } from 'node:fs';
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
  const logs = () => { for (const [h, s, w] of [[me.home, made, 'creator here'], [other.home, null, 'creator there'], [me.home, bo, 'Bo']]) { const id = s ?? Object.keys(JSON.parse(readFileSync(join(h, 'credentials.json'), 'utf8')).souls)[0]; say(`---- log ${w}`); for (const l of readFileSync(runtimeOf(h, id).log, 'utf8').split('\n').slice(-28)) console.log(clean(l.slice(0, 260))); } };
  const other = seat('other', { SOULS_CLIENT_CHECK_MS: String(24 * 3600_000) }); seats.push([other, ['god', 'quit']]);
  const ogod = (...w) => other.run(['god', ...w], { quiet: true }), bench = (g, x) => g('place', 'eden:bench', '--in', ground.id, '--at', `${x},12`);
  if (arm === 'beside') { // the same creator signed in from another place too, as the page is
    cpSync(join(me.home, 'bin'), join(other.home, 'bin'), { recursive: true });
    const cfg = JSON.parse(readFileSync(join(me.home, 'config.json'), 'utf8')), creds = JSON.parse(readFileSync(join(me.home, 'credentials.json'), 'utf8'));
    writeFileSync(join(other.home, 'config.json'), JSON.stringify({ ...cfg, souls: Object.fromEntries(Object.entries(cfg.souls ?? {}).filter(([s]) => s === made)) }), { mode: 0o600 });
    writeFileSync(join(other.home, 'credentials.json'), JSON.stringify({ souls: { [made]: creds.souls[made] } }), { mode: 0o600 });
  } else await other.run(['god', 'pair', world, '--creator', creatorGrantOf(await owner.owned()), '--wait'], { show: 300 }); // `moved`: the owner pairs a second home
  await until(async () => (await ogod('status')).j.connected, 60_000);
  const oid = Object.keys(JSON.parse(readFileSync(join(other.home, 'credentials.json'), 'utf8')).souls)[0];
  const there = () => request(runtimeOf(other.home, oid).socket, { op: 'status', peek: true }, 3000).then((r) => ({ v: r.daemonClient?.version, connected: r.connected, replaced: !!r.replaced, drops: r.drops }), (e) => ({ none: e.code ?? e.message }));
  await sleep(5000); const r1 = await bench(ogod, 12); if (!see('the other home edits', r1.j.ok === true, r1.j.ok ? '' : r1.text.slice(0, 300))) throw Error('the set-up did not come about');
  const before = { here: await running(), other: await there() }; note('before', before);
  const words = async (w) => { const s = await god('status'); note(`${w}: \`god status\` here`, s.text.slice(0, 700)); return s.text; };
  if (arm === 'moved') see('this home reads that god mode moved', /moved to another device/.test(await words('before')));
  const lost = []; let on = true; const eye = (async () => { while (on) { const o = await there(); if (!o.connected || o.replaced) lost.push(`${at()} ${JSON.stringify(o)}`); await sleep(150); } })();
  await serve(next.version); const change = Date.now();
  const done = await until(() => record(me)?.ok !== undefined && record(me), 8 * 60_000, 200);
  see(`this home renewed itself to ${next.version}, at its first try`, done?.ok === true, `${((Date.now() - change) / 1000).toFixed(0)} s after: ${JSON.stringify(done)}`);
  await sleep(20_000); const now = await running(); note('after, with no command', now); see('its Soul is signed in on it', now.Bo.v === next.version && now.Bo.connected === true);
  if (arm === 'beside') { see('its creator is signed in on it too, beside the other', now.creator.v === next.version && now.creator.connected === true && !now.creator.replaced); see('and edits', (await bench(god, 20)).j.ok === true); }
  else { see('its creator\'s process is not signed in', now.creator.connected !== true); see('this home still reads that god mode moved', /moved to another device/.test(await words('after'))); const e = await bench(god, 20); see('and its edit is refused', e.j.ok === false, e.text.slice(0, 300)); }
  await sleep(3000); on = false; await eye;
  see('the other home stayed signed in all the way', lost.length === 0 && (await there()).drops === before.other.drops, `${JSON.stringify(await there())} ${lost.slice(0, 4).join(' | ')}`); see('and still edits', (await bench(ogod, 16)).j.ok === true);
  logs(); say(`RESULT ${red ? `${red} RED` : 'all as it should be'}`); ok = red === 0;
} catch (e) { say(`FAILED ${e.stack?.split('\n').slice(0, 4).join(' | ')}`); }
finally { for (const [s, w] of seats) await s.run(w, { quiet: true, ms: 15_000 }).catch(() => {}); if (rig?.exitCode === null) { try { process.kill(-rig.pid, 'SIGTERM'); } catch { /* gone */ } } await sleep(1500); }
process.exit(ok ? 0 : 1);
