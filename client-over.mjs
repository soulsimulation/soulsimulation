// The released client through a world's turn: a world made and served by the older release's own programs, a Soul and its
// creator paired there with the released client, then the new programs, then the turn, then more land. Fake minds only.
// node client-over.mjs <new checkout> <new programs> <new library> <old checkout> <old programs> <old library> <out>
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync, existsSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
const [newAt, newBin, newPkg, oldAt, oldBin, oldPkg, out] = process.argv.slice(2).map((p) => resolve(p));
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms)), port = 7480, base = `http://127.0.0.1:${port}`, url = `${base}/w/dev/`;
const dir = join(out, 'd'), client = join(out, 'client'), stub = join(out, 'web');
mkdirSync(dir, { recursive: true }); mkdirSync(stub, { recursive: true }); writeFileSync(join(stub, 'index.html'), '<!doctype html><title>none</title>');
const no = []; const ask = (what, yes, detail = '') => { console.log(`ASK ${yes ? 'yes' : 'NO '}  ${what}  ${JSON.stringify(detail).slice(0, 700)}`); if (!yes) no.push(what); };
const got = spawnSync(process.execPath, [join(newAt, 'v2/client/pin.mjs'), 'served', '--out', client], { encoding: 'utf8' });
assert.equal(got.status, 0, got.stderr); const version = JSON.parse(readFileSync(join(client, 'soul-client.json'), 'utf8')).version;
console.log(`SEEN the released client ${version}`);

// The older release's own template, its ground made 20 by 20 tiles of 64 m: 8.4 MB in one piece.
const facts = JSON.parse(readFileSync(join(oldAt, 'worlds/templates/pond-village/facts.json'), 'utf8')), t0 = facts.ground.tiles[0], has = new Set(facts.ground.tiles.map((t) => `${t.tx},${t.tz}`));
for (let tz = -10; tz < 10; tz++) for (let tx = -10; tx < 10; tx++) {
  if (has.has(`${tx},${tz}`)) continue;
  const h = Buffer.alloc(65 * 65 * 4);
  for (let j = 0; j <= 64; j++) for (let i = 0; i <= 64; i++) {
    const x = tx * 64 + i, z = tz * 64 + j, far = Math.min(60, Math.max(0, Math.max(Math.abs(x), Math.abs(z)) - 160));
    h.writeInt32LE(Math.trunc(((((x * 7919 + z * 104729) % 97) + 97) % 97 + 1450 + (((Math.trunc(x / 9) + Math.trunc(z / 7)) % 1400) + 1400) % 1400) * far / 60), (j * 65 + i) * 4);
  }
  facts.ground.tiles.push({ ...t0, tx, tz, heights: h.toString('base64') });
}
writeFileSync(join(out, 'facts.json'), JSON.stringify(facts));

let run;
async function up(at, bin, pkg) {
  const env = { ...process.env, V2_BIN: bin, V2_REPLICA_PKG: pkg, V2_WEB: stub, BRAIN_MODE: 'fake' };
  run = { text: '' };
  run.p = spawn('bash', [join(at, 'v2/tools/dev/run.sh'), '--port', String(port), '--dir', dir, '--client', client, '--facts', join(out, 'facts.json')], { cwd: at, env, detached: true, stdio: ['ignore', 'pipe', 'pipe'] });
  for (const s of [run.p.stdout, run.p.stderr]) s.on('data', (d) => { run.text += d; });
  run.closed = new Promise((ok) => run.p.on('close', ok));
  for (const end = Date.now() + 300_000; !/^ready /m.test(run.text); await sleep(100)) assert.ok(run.p.exitCode === null && Date.now() < end, `run.sh: ${run.text.slice(-1500)}`);
}
const down = async () => { process.kill(-run.p.pid, 'SIGTERM'); await run.closed; };

function person(name) {
  const home = join(out, name); mkdirSync(home, { recursive: true });
  const env = { PATH: process.env.PATH, HOME: home, SOULS_HOME: join(home, '.souls'), BRAIN_MODE: 'fake' };
  const say = (...words) => {
    const r = spawnSync(process.execPath, [join(client, 'soul.mjs'), ...words], { cwd: home, env, encoding: 'utf8', timeout: 180_000, maxBuffer: 1 << 28 });
    for (const line of (r.stdout ?? '').trim().split('\n').reverse()) try { return JSON.parse(line); } catch { /* not its answer */ }
    return { ok: false, raw: `${r.stdout}${r.stderr}`.slice(-600) };
  };
  const approve = async (asked) => {
    assert.ok(asked.code, JSON.stringify(asked));
    const yes = await fetch(new URL('/v1/pair/approve', base), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'Ada' }) });
    assert.equal(yes.status, 200, await yes.text());
  };
  return { say, home, async soul() { await approve(say('pair', url)); const s = say('start'); assert.ok(s.started, JSON.stringify(s)); this.pid = s.pid; return this; },
    async god() { await approve(say('god', 'pair', url, '--creator', `creator-${readFileSync(join(dir, 'creator'), 'utf8').trim()}`)); const s = say('god', 'start'); this.godPid = s.pid; await until(() => say('god', 'status').connected, 90); return this; } };
}
async function until(f, secs) { const t = Date.now(); for (;;) { const v = await f(); if (v) return Date.now() - t; if (Date.now() - t > secs * 1000) return null; await sleep(250); } }
const alive = (pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };
const short = (a) => ({ ok: a.ok, phase: a.phase, code: a.code, error: a.error, reason: a.reason, detail: a.detail, metres: a.resolved?.metres, raw: a.raw });
let there = false;
function acts(stage, who) {
  const to = (there = !there) ? 'bank-bench' : '2,30';
  const s = who.say('status'); ask(`${stage}: its client is connected`, s.connected === true, { connected: s.connected, version: s.version, build: s.build });
  const w = to === 'bank-bench' ? who.say('act', to, '--wait') : who.say('walk', to, '--wait');
  ask(`${stage}: it walks`, w.phase === 'done', short(w));
  const said = who.say('say', `here at ${stage}`); ask(`${stage}: it speaks`, said.ok === true, short(said));
  const f = who.say('find', 'bank-bench'); ask(`${stage}: it finds a thing by name`, (f.found?.length ?? 0) > 0, f.found?.[0]?.name);
}
function builds(stage, who, x, metres) {
  const k = who.say('god', 'land', 'knoll', '--at', `${x},80`, '--height', '1', '--radius', '6'); ask(`${stage}: its creator raises land`, k.ok === true, short(k));
  const e = who.say('god', 'land', 'extend', '--toward', 'e', '--metres', String(metres)); ask(`${stage}: and lays ${metres} m more`, e.ok === true, short(e));
}
const worldd = (...a) => spawnSync(join(newBin, 'worldd'), a, { encoding: 'utf8' });
const step = () => { try { return JSON.parse(readFileSync(join(dir, 'world/tiles.step'), 'utf8')); } catch { return null; } };

try {
  await up(oldAt, oldBin, oldPkg);
  const a = await person('a').soul(); await a.god();
  const joined = a.say('act', 'life:join', '--wait'); ask('older release: it joins', joined.phase === 'done', short(joined));
  acts('older release', a); builds('older release', a, 40, 64);
  await down();

  await up(newAt, newBin, newPkg);
  ask('new release: its client comes back by itself', (await until(() => a.say('status').connected === true, 120)) !== null);
  ask('new release: its creator\'s too', (await until(() => a.say('god', 'status').connected === true, 120)) !== null);
  acts('new release', a); builds('new release', a, 60, 64);

  const pid = a.say('status').pid ?? a.pid;
  const asked = worldd('tiles', '--dir', join(dir, 'world'), '--into-blocks'); ask('the turn is asked', asked.status === 0, asked.stdout + asked.stderr);
  const t = Date.now(), before = (run.text.match(/restarted worldd/g) ?? []).length;
  process.kill(run.p.pid, 'SIGUSR1');
  await until(() => (run.text.match(/restarted worldd/g) ?? []).length > before, 120);
  const served = Date.now() - t;
  const back = await until(() => a.say('status').connected === true, 120), backGod = await until(() => a.say('god', 'status').connected === true, 120);
  await until(() => ['turned', 'refused'].includes(step()?.state), 60);
  console.log(`SEEN the world served again after ${served} ms; the client was connected ${back} ms and the creator's ${backGod} ms after that`);
  ask('turned: the world says so', step()?.state === 'turned', step());
  ask('turned: the client is the same process', a.pid === undefined || alive(a.pid), { pid, first: a.pid });
  ask('turned: both are connected', back !== null && backGod !== null);
  acts('turned', a); builds('turned', a, 80, 256); acts('turned, with more land', a);
  // 1,900 m of ground: more than a world in one piece could take in an edit.
  const e = a.say('god', 'land', 'extend', '--bounds', '-960,-960,960,960'); ask('turned: its creator lays the land of a town', e.ok === true, short(e));
  acts('turned, with the land of a town', a);
  const b = await person('b').soul(); const bj = b.say('act', 'life:join', '--wait'); ask('turned: a second Soul pairs and joins', bj.phase === 'done', short(bj)); acts('turned: the second Soul', b);

  process.kill(run.p.pid, 'SIGUSR1'); await until(() => (run.text.match(/restarted worldd/g) ?? []).length > before + 1, 120);
  ask('started again: both Souls\' clients come back', (await until(() => a.say('status').connected && b.say('status').connected, 120)) !== null);
  acts('started again', a); acts('started again: the second Soul', b);
  for (const p of [a, b]) { p.say('quit'); p.say('god', 'quit'); }
} catch (e) { console.log(`ASK NO   the run itself  ${e.stack}`); no.push('the run itself'); } finally {
  if (run?.p.exitCode === null) await down();
  for (const f of ['worldd', 'gatewayd']) { const l = join(dir, 'logs', `${f}.log`); if (existsSync(l)) console.log(`--- ${f}\n${readFileSync(l, 'utf8').split('\n').filter((x) => !/entries/.test(x)).slice(-45).join('\n')}`); }
}
console.log(no.length ? `failed: ${JSON.stringify(no)}` : 'all answered yes');
process.exit(no.length ? 1 : 0);
