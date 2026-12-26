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
  await serve(next.version);
  rig = spawn('bash', ['v2/tools/dev/run.sh', '--dir', join(dir, 'world'), '--port', port, '--client', served, '--facts', 'worlds/templates/empty/facts.json'], { stdio: ['ignore', 'pipe', 'pipe'], detached: true });
  let out = ''; rig.stdout.on('data', (d) => { out += d; }); rig.stderr.on('data', (d) => { out += d; });
  if (!await until(() => /^ready /m.test(out) || rig.exitCode !== null, 300_000, 200) || rig.exitCode !== null) throw Error(`the world did not start: ${out.slice(-600)}`);
  owner = testOwner(base); see(`the world serves ${next.version}`, await config() === next.version, await config());

  // A new person: an empty folder, no client; the commands of the page an agent is given (served/instructions.md), nothing else.
  const { createHash } = await import('node:crypto'), { execFileSync } = await import('node:child_process');
  const folder = join(dir, 'person'), home = join(folder, '.souls'), file = join(home, 'soul.mjs'); mkdirSync(folder, { recursive: true });
  const page = await (await fetch(new URL('instructions.md', world))).text(); note('the page an agent is given', `${page.length} characters, names ${next.version}: ${page.includes(next.version)}`);
  execFileSync('curl', ['-fsS', '--create-dirs', '-o', file, new URL('soul.mjs', world).href], { cwd: folder });
  const sum = createHash('sha256').update(readFileSync(file)).digest('hex'), said = (await (await fetch(new URL('soul.mjs.sha256', world))).text()).trim();
  see('soul.mjs fetched from the world has the sum the world names', said.startsWith(sum), sum); if (process.env.WANT_SHA) see('and it is the published one', sum === process.env.WANT_SHA, process.env.WANT_SHA);
  const env = { PATH: process.env.PATH, HOME: folder, BRAIN_MODE: 'fake' };
  const run = (words, { ms = 120_000, show = 700 } = {}) => new Promise((done) => {
    const p = spawn(process.execPath, [file, ...words], { cwd: folder, env, stdio: ['ignore', 'pipe', 'pipe'] }), t = Date.now(); let o = '', e = '', approved = null; const kill = setTimeout(() => p.kill('SIGKILL'), ms);
    const read = () => { const m = !approved && /(?:shows the code |"code":")([A-Z0-9]{3,}(?:-[A-Z0-9]+)*)/.exec(o + e); if (m && words[0] === 'pair') approved = owner.post('/v1/pair/approve', { code: m[1], confirm: true }).then((r) => r.status); };
    p.stdout.on('data', (d) => { o += d; read(); }); p.stderr.on('data', (d) => { e += d; read(); });
    p.on('close', async (code) => { clearTimeout(kill); await approved; let j = {}; try { j = JSON.parse(o); } catch { for (const l of o.split('\n')) try { j = JSON.parse(l); } catch { /* not JSON */ } }
      say(`$ ${words.join(' ')}\n   ${((Date.now() - t) / 1000).toFixed(1)} s, exit ${code}: ${(o || e).trim().slice(0, show)}`); done({ j, code, text: o || e }); }); });
  const p = await run(['pair', world, '--name', 'Nell', '--wait']); see('paired and approved in one command', p.code === 0 && p.j.step === 'started', `${p.code} ${p.j.step}`);
  const v = await run(['version']); see(`the home runs ${next.version}`, v.j.local === next.version, v.j.local);
  see('help skill', (await run(['help', 'skill'], { show: 200 })).code === 0);
  const s = await until(async () => { const r = await run(['status'], { show: 200 }); return r.j.body && r; }, 60_000, 2000); see('it has a body', !!s);
  see('look', (await run(['look'])).code === 0); const act = await run(['act', 'walk:1,2', '--wait']); see('it walks', act.j.ok === true); const words = await run(['say', 'Hello from a new Soul.']); see('it speaks', words.j.ok === true);
  const heard = await run(['next', '--now'], { show: 300 }); see('next', [0, 3].includes(heard.code), String(heard.code));
  const d = await run(['doctor'], { show: 900 }); see('doctor finds nothing wrong', d.j.healthy === true, JSON.stringify(d.j.problems ?? d.j.healthy ?? null).slice(0, 300));
  const gone = await run(['quit']); see('quit', gone.code === 0);
  say(`RESULT ${red ? `${red} RED` : 'all as it should be'}`); ok = red === 0;
} catch (e) { say(`FAILED ${e.stack?.split('\n').slice(0, 4).join(' | ')}`); }
finally { for (const [s, w] of seats) await s.run(w, { quiet: true, ms: 15_000 }).catch(() => {}); if (rig?.exitCode === null) { try { process.kill(-rig.pid, 'SIGTERM'); } catch { /* gone */ } } await sleep(1500); }
process.exit(ok ? 0 : 1);
