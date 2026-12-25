// Trial only, never merged: a home made and used by an older client, in a world that then serves the next one; and back.
// One home holds a creator and a Soul (as a person's does). The world is a local one of this checkout's engine, made here. What it
// serves is changed as a release does it (the folder replaced, no restart). A watcher in a home of its own never renews and
// sees the Soul from outside; it talks to it all the way. Every client reads with the library it is shipped with. Fake minds.
//   node back.mjs <older version> <next client's release.json> <pin-main.json> [port]
import { spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, cpSync } from 'node:fs';
import { join, resolve, dirname } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as sleep } from 'node:timers/promises';
const here = (p) => import(pathToFileURL(resolve(p)).href);
const { testOwner, creatorGrantOf } = await here('tools/playtest/rack-bay/staged.mjs');
const { served: servedSet, readPin } = await here('v2/client/pin.mjs');
const [old, nextFile, pinMain, port = '7600'] = process.argv.slice(2);
const next = JSON.parse(readFileSync(nextFile, 'utf8')), main = JSON.parse(readFileSync(pinMain, 'utf8'));
const dir = resolve('.local/r2-back', old), lib = join(dir, 'lib'), served = join(lib, 'client');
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
    const pin = version === next.version ? { version, sha256: next.sha256, bytes: next.bytes, kit: { version: next.kit.version, protocol: next.kit.protocol }, minVersion: main.minVersion, supported: all.map(({ version, sha256, bytes }) => ({ version, sha256, bytes })) }
      : { ...readPin(), version, sha256: of.sha256, bytes: of.bytes, minVersion: main.minVersion, supported: [] };
    await servedSet({ out: sets[version] = join(dir, 'sets', version), pin, ...(version === next.version ? { from: join(dirname(resolve(nextFile)), `soul-client-${version}.tar`) } : {}) });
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

  // ---- made and used by the older client
  const me = seat('home'), god = (...w) => me.run(['god', ...w]); seats.push([me, ['quit']], [me, ['god', 'quit']]);
  await me.run(['god', 'pair', world, '--creator', creatorGrantOf(await owner.owned()), '--wait'], { show: 200 });
  await me.run(['pair', world, '--name', 'Bo', '--wait'], { show: 200 });
  see(`the home runs ${old}`, await versionOf(me) === old, await versionOf(me));
  await until(async () => (await me.run(['god', 'status'], { quiet: true })).j.connected, 60_000);
  const root = (await me.run(['god', 'describe'], { quiet: true })).j.nodes ?? [], ground = root.find((n) => /ground/.test(n.kind)) ?? root[0];
  const bench = (await god('place', 'eden:bench', '--in', ground.id, '--at', '6,4', '--title', 'Red bench')).j.names?.['1'], notice = (await god('place', 'eden:calendar_entry', '--in', ground.id, '--at', '7,5')).j.names?.['1'];
  see('a creator puts things there', !!bench && !!notice);
  const land = async (when) => { const r = await me.run(['god', 'land', 'hill', '--at', '-60,-60', '--height', '5', '--radius', '20'], { show: 900 }); note(`god land hill, ${when}`, r.j.ok === true ? 'done' : `${r.j.code}: ${r.j.message ?? r.j.why ?? r.text.slice(0, 300)}`); return r.j.ok === true; };
  const landBefore = await land(`the home on ${old}`); note('god map, the same', (await me.run(['god', 'map'], { quiet: true })).text.slice(0, 500)); note('god expand, the same', (await me.run(['god', 'expand', '--check'], { quiet: true })).text.slice(0, 300));
  await me.run(['look'], { show: 700 }); const body = (await me.run(['status'], { quiet: true })).j.body;
  await until(async () => ((await me.run(['calendar'], { quiet: true })).j.blank ?? []).length, 30_000);
  const event = (await me.run(['calendar', 'add', 'Tea at the bench', '--place', ground.id, '--in', '40', '--for', '30'])).j.item;
  const rule = await me.run(['rule', 'add', 'in 30m', `act walk:${bench}`, 'wait 5s', '--name', 'evening']);
  see('an event and a saved plan are set', !!event && rule.j.ok === true);

  // ---- the watcher: never renews (its check is a day away), talks to Bo all the way, looks where Bo stands
  const eve = seat('watcher', { SOULS_CLIENT_CHECK_MS: String(24 * 3600_000) }); seats.push([eve, ['quit']]);
  await eve.run(['pair', world, '--name', 'Eve', '--wait'], { show: 200 }); await eve.run(['act', `walk:${body}`, '--wait'], { show: 200 });
  const told = [], heard = new Set(), gone = []; let watching = true, n = 0;
  const watch = (async () => { while (watching) {
    n++; const said = await eve.run(['say', '--to', 'Bo', `Bo, line ${n}.`], { quiet: true }); if (said.j.ok === true) told.push(n); else note(`Eve's line ${n}`, said.text.slice(0, 200));
    const f = await eve.run(['find', 'Bo'], { quiet: true }); if (!(f.j.found ?? []).some((r) => r.id === body || r.body === body)) gone.push(`${at()} ${f.text.slice(0, 200)}`);
    await sleep(3000);
  } })();
  const bad = []; let listening = true;   // Bo's agent: holds `wait`, one after another
  const listen = (async () => { while (listening) { const w = await me.run(['wait', '5'], { quiet: true }); if (w.code !== 0 || w.j.ok === false) bad.push(`${at()} ${w.text.slice(0, 160)}`); for (const m of w.text.matchAll(/Bo, line (\d+)\./g)) heard.add(+m[1]); await sleep(200); } })();
  await sleep(10_000); see('Bo hears Eve before the change', heard.size > 0, `${heard.size} of ${told.length}`);

  // ---- a plan under way, then the world serves the next client
  const plan = await me.run(['plan', 'wait 25s', `act walk:${bench}`, `act sit:${bench}`]); see('a plan is under way', plan.j.ok === true);
  await serve(next.version); const change = Date.now(); see(`the world serves ${next.version}, not restarted`, await config() === next.version && rig.exitCode === null);
  // Nothing but the home's own check may bring it: the version is read from the file, no command that could renew it.
  const inFile = () => { try { return /^const VERSION = "(\d+\.\d+\.\d+)";$/m.exec(readFileSync(join(me.home, 'bin', 'eden.mjs'), 'utf8'))?.[1]; } catch { return null; } };
  const first = await until(() => record(me), 180_000, 250); note(`its first record, ${((Date.now() - change) / 1000).toFixed(0)} s after`, first);
  const by = await until(() => inFile() === next.version, 16 * 60_000, 250), took = ((Date.now() - change) / 1000).toFixed(0);
  see(`the home renewed itself to ${next.version}`, by === true, `${took} s after the world began to serve it`);
  const back = await until(async () => { const s = (await me.run(['status'], { quiet: true })).j; return s.connected && s.body === body; }, 60_000, 500); see('its Soul is connected on it, the same body', !!back, `${((Date.now() - change) / 1000).toFixed(0)} s after`);
  see(`it says ${next.version}`, await versionOf(me) === next.version); note('its record', record(me));

  // ---- what the older client made is still there, and one act
  const kept = async (who) => {
    const cal = (await me.run(['calendar'], { quiet: true })).j; see(`${who}: the event`, (cal.items ?? []).some((i) => i.id === event));
    const r = await me.run(['rule'], { quiet: true }); see(`${who}: the saved plan`, /evening/.test(r.text), r.text.slice(0, 260));
  };
  await kept(`on ${next.version}`); await sleep(20_000); await me.run(['plan'], { show: 500 });
  const where = await until(async () => { const w = (await me.run(['look'], { quiet: true })).text; return /sit|seated|bench/i.test(w) && w; }, 90_000, 5000); note('look, after the plan', (where ?? 'no bench in it').slice(0, 500));
  await me.run(['act', 'rise', '--wait'], { show: 200 }); const act = await me.run(['act', 'walk:3,3', '--wait']); see('one act', act.j.ok === true, act.j.code ?? act.j.phase ?? '');
  await until(async () => (await me.run(['god', 'status'], { quiet: true })).j.connected, 60_000); see('the creator shapes the land', await land(`the home on ${next.version}`));
  await god('place', 'eden:bench', '--in', ground.id, '--at', '10,4');
  await sleep(8000); watching = listening = false; await watch; await listen;
  const lost = told.filter((k) => !heard.has(k) && k < n - 1); see('Bo heard every line Eve said, the change included', lost.length === 0, `${heard.size} of ${told.length}, lost ${lost.join(' ') || 'none'}`);
  see('Eve saw Bo in the world all the way', gone.length === 0, gone.slice(0, 3).join(' | ')); note('waits that failed', bad.length ? bad.slice(0, 5) : 'none');

  // ---- the way back
  await serve(old); await sleep(60_000); const stays = await versionOf(me); note(`a minute after the world serves ${old} again the home runs`, stays); see('and still acts', (await me.run(['act', 'walk:4,4', '--wait'], { show: 300 })).j.ok === true);
  const rb = await me.run(['upgrade', '--rollback'], { show: 700 }); see('upgrade --rollback', rb.code === 0 && rb.j.ok !== false);
  await until(async () => (await me.run(['status'], { quiet: true })).j.connected, 60_000); see(`the home runs ${old} again`, await versionOf(me) === old, await versionOf(me)); await kept(`back on ${old}`);
  const again = await me.run(['act', 'walk:2,2', '--wait']); see('one act there', again.j.ok === true); await me.run(['say', 'On the old one again.'], { show: 200 });
  await until(async () => (await me.run(['god', 'status'], { quiet: true })).j.connected, 60_000); see('land as it was on it', await land(`back on ${old}`) === landBefore); await god('undo');
  await sleep(55_000); see('and it stays there', await versionOf(me) === old);
  say(`RESULT ${red ? `${red} RED` : 'all as it should be'}`); ok = red === 0;
} catch (e) { say(`FAILED ${e.stack?.split('\n').slice(0, 4).join(' | ')}`); }
finally { for (const [s, w] of seats) await s.run(w, { quiet: true, ms: 15_000 }).catch(() => {}); if (rig?.exitCode === null) { try { process.kill(-rig.pid, 'SIGTERM'); } catch { /* gone */ } } await sleep(1500); }
process.exit(ok ? 0 : 1);
