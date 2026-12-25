// Trial only, never merged: a home made and used by an older client, in a world that then serves the next one; and back.
// One home holds a creator and a Soul (as a person's does). The world is a local one of this checkout's engine, made here. What it
// serves is changed as a release does it (the folder replaced, no restart). A watcher in a home of its own never renews and
// sees the Soul from outside; it talks to it all the way. Every client reads with the library it is shipped with. Fake minds.
//   node renew.mjs <older version> <next client's release.json, or a published version> <pin-main.json> <arm: busy|quiet|apart> [port]
// The renewal alone, with the Soul's own log: `busy` one home for creator and Soul, its agent asking `wait` all the time;
// `quiet` the same, its agent asking nothing; `apart` the creator in a home of its own, the agent asking.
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

  const me = seat('home'), maker = seat('maker'); seats.push([me, ['quit']], [maker, ['god', 'quit']]);
  await maker.run(['god', 'pair', world, '--creator', creatorGrantOf(await owner.owned()), '--wait'], { show: 200 });
  await me.run(['pair', world, '--wait'], { show: 900 });
  note('status on the older client, before any act', (await me.run(['status'], { quiet: true })).text.replace(/^.*?"in_world"/s, '"in_world"').slice(0, 300));
  if (arm === 'acted') { await me.run(['act', 'walk:2,2', '--wait'], { show: 500 }); }
  await until(async () => (await maker.run(['god', 'status'], { quiet: true })).j.connected, 60_000);
  const body = (await until(async () => { const s = (await me.run(['status'], { quiet: true })).j; return s.body && s; }, arm === 'acted' ? 60_000 : 8_000))?.body ?? null; note('its body on the older client', body ?? 'none'); note('look on the older client', (await me.run(['look'], { quiet: true })).text.slice(0, 700));
  const eve = seat('watcher', { SOULS_CLIENT_CHECK_MS: String(24 * 3600_000) }); seats.push([eve, ['quit']]);
  await eve.run(['pair', world, '--name', 'Eve', '--wait'], { show: 200 }); await eve.run(['act', body ? `walk:${body}` : 'walk:2,2', '--wait'], { show: 200 });
  const told = [], heard = new Set(), answers = []; let on = true, n = 0, last = '';
  const watch = (async () => { while (on) { n++; const s = await eve.run(['say', `Bo, line ${n}.`], { quiet: true }); if (s.j.ok === true) told.push(n); else note(`Eve's line ${n}`, s.text.slice(0, 300)); await sleep(3000); } })();
  const listen = arm === 'quiet' ? null : (async () => { while (on) { const w = await me.run(['wait', '5'], { quiet: true }); for (const m of w.text.matchAll(/Bo, line (\d+)\./g)) heard.add(+m[1]); const brief = w.text.replace(/\d+/g, '#').slice(0, 400); if (brief !== last) { last = brief; answers.push(`${at()} ${w.text.trim().slice(0, 700)}`); } await sleep(200); } })();
  await sleep(10_000);
  await serve(next.version); const change = Date.now();
  const inFile = () => { try { return /^const VERSION = "(\d+\.\d+\.\d+)";$/m.exec(readFileSync(join(me.home, 'bin', 'eden.mjs'), 'utf8'))?.[1]; } catch { return null; } };
  const seen = []; const eye = setInterval(() => { const v = inFile(); if (seen.at(-1)?.v !== v) seen.push({ v, at: at() }); }, 20);
  const first = await until(() => record(me), 240_000, 100); clearInterval(eye); note(`its first record, ${((Date.now() - change) / 1000).toFixed(1)} s after`, first); note('the home\'s client by time', seen);
  see(`the home renewed itself to ${next.version}`, first?.ok === true && inFile() === next.version, inFile());
  await sleep(45_000); const heardAt = Math.max(0, ...heard), toldAt = Math.max(0, ...told);
  if (listen) see('its agent still hears what is said to it', heardAt >= toldAt - 3, `newest line heard ${heardAt}, said ${toldAt}; heard ${heard.size} of ${told.length}`);
  const s = await me.run(['status'], { show: 1500 }); see('the Soul answers and is connected, the same body', s.j.ok === true && s.j.connected === true && (s.j.body ?? null) === body, s.j.body ?? 'none');
  note('its name in config.json', JSON.parse(readFileSync(join(me.home, 'config.json'), 'utf8')).souls);
  await me.run(['look'], { show: 900 }); see('it walks', (await me.run(['act', 'walk:3,3', '--wait'], { show: 900 })).j.ok === true); see('it speaks', (await me.run(['say', 'Still here.'], { show: 700 })).j.ok === true);
  await sleep(8000); { const h = Math.max(0, ...heard), t = Math.max(0, ...told); see('it hears after its walk', h >= t - 3, `newest heard ${h}, said ${t}; ${heard.size} of ${told.length}`); }
  const seenBy = await eve.run(['look'], { show: 900 }); note('no `profile name` was run', 'in this whole trial');
  on = false; await watch; await listen; note('what `wait` answered, each new form of it', ''); for (const a of answers.slice(-14)) say(`   ${a}`);
  const logs = (d) => readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? logs(join(d, e.name)) : /daemon\.log/.test(e.name) ? [join(d, e.name)] : []));
  for (const f of logs(me.home)) { say(`---- ${f.slice(me.home.length)}`); for (const l of readFileSync(f, 'utf8').split('\n').slice(-60)) console.log(clean(l.slice(0, 300))); }
  say(`RESULT ${red ? `${red} RED` : 'all as it should be'}`); ok = red === 0;
} catch (e) { say(`FAILED ${e.stack?.split('\n').slice(0, 4).join(' | ')}`); }
finally { for (const [s, w] of seats) await s.run(w, { quiet: true, ms: 15_000 }).catch(() => {}); if (rig?.exitCode === null) { try { process.kill(-rig.pid, 'SIGTERM'); } catch { /* gone */ } } await sleep(1500); }
process.exit(ok ? 0 : 1);
