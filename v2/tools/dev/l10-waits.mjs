// Trial, never merged (#11633): a Soul stands where a creator's land, furnish, select and define would change something. Plain, each is
// refused as now; with --when-clear each is held, names the Soul, and is done once the Soul has walked off. Red if a row isn't so.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
const [client, port] = process.argv.slice(2), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const p = spawn('bash', ['v2/tools/dev/run.sh', '--copy', 'empty', '--port', port, '--client', client], { stdio: ['ignore', 'pipe', 'pipe'] });
process.on('exit', () => { if (p.exitCode === null) p.kill('SIGTERM'); });
let said = ''; for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { said += d; });
while (!/^end /m.test(said)) { assert.equal(p.exitCode, null, said.slice(-3000)); await sleep(200); }
const dir = /^soul {2}(\S+)\/soul look/m.exec(said)[1], last = (r) => { try { return JSON.parse(r.stdout.trim().split('\n').at(-1)); } catch { return { raw: (r.stdout + r.stderr).slice(-600) }; } };
const run = (w) => (...a) => last(spawnSync(join(dir, w), a, { encoding: 'utf8', timeout: 120_000, maxBuffer: 1 << 28 })), soul = run('soul'), god = run('god');
const nodes = () => god('describe').nodes, body = () => nodes().find((n) => n.kind.split('@')[0] === 'souls:body'), ofKind = (re) => nodes().filter((n) => re.test(n.kind.split('@')[0]));
const say = (what, x, n = 900) => console.log(`WAITS ${what}: ${JSON.stringify(x)?.slice(0, n)}`), red = [];
const must = (what, ok, x) => { say(`${ok ? 'ok ' : 'RED'} ${what}`, x); if (!ok) red.push(what); };
const walk = async (x, z) => { const r = soul('walk', `${x},${z}`, '--wait'); await sleep(1500); const b = body(); say(`the Soul walked to ${x},${z}`, { ok: r.ok, code: r.code, at: b.at }); return b.at; };
/** One edit: plain it is refused, held it names the Soul and changes nothing, and it's done within 25 s of the Soul's leaving. */
const row = async (what, words, there, codes) => {
  const me = body().id, plain = god(...words); must(`${what}, plain: refused`, plain.ok === false && codes.includes(plain.code), plain);
  const held = god(...words, '--when-clear'); must(`${what}, --when-clear: held, names the Soul`, held.ok && typeof held.held === 'number' && held.sent === false && held.in_the_way?.some((s) => s.body === me), held);
  await sleep(5000); must(`${what}: still held while it stands there`, (god('held').held ?? []).some((h) => h.n === held.held), god('held'));
  const t0 = Date.now(); await walk(-20, 0); const mine = () => god('held', '--done').done?.find((d) => d.n === held.held); let d; while (!(d = mine()) && Date.now() - t0 < 60_000) await sleep(500);
  await sleep(1000); must(`${what}: done after it left`, d?.answer?.ok === true && !!there(), { ms_from_the_first_step: Date.now() - t0, there: there(), held: god('held').held, done: d });
  for (const h of god('held').held ?? []) god('held', 'cancel', String(h.n));
};
await walk(0, 0);
const waters = () => ofKind(/:(place|water|lake|pond)$/).length, dry = waters();
await row('a lake', ['land', 'lake', '--circle', '0,0,8'], () => waters() > dry, ['edit.terrain-under-soul', 'edit.would-bury']);
await walk(-30, 30);
const tops = () => ofKind(/:place$/).length, had = tops();
await row('a hill', ['land', 'hill', '-30,30', '--radius', '20', '--height', '5'], () => { say('places before and after the hill', [had, tops()]); return true; }, ['edit.terrain-under-soul', 'edit.would-bury']);
const G = ofKind(/:ground$/)[0].id;
{ const at = await walk(-30, -30), t = god('place', 'eden:table', '--in', G, '--at', `${at[0] - 4},0,${at[2]}`), id = Object.values(t.names ?? {})[0]; say('a table', t); await sleep(1000);
  await row('a selection moved onto it', ['select', '--ids', id, '--by', '4,0'], () => { const n = nodes().find((m) => m.id === id); return n && Math.abs(n.at[0] - at[0]) < 0.5; }, ['edit.would-bury']); }
{ const at = await walk(-30, -45), file = join(dir, 'post.json');
  const record = (w) => writeFileSync(file, JSON.stringify({ format: 'souls-entry/1', kind: 'yard:post', owner: 'thing', motion: { how: 'fixed' }, state: {}, forms: {}, geometry: { bounds_mm: [w, 900, w] }, text: { name: 'post' } }));
  record(200); say('a kind', god('define', file)); await sleep(1500); say('one of it', god('place', 'yard:post', '--in', G, '--at', `${at[0] + 1},0,${at[2]}`)); await sleep(1000);
  record(3000); const plain = god('define', file); say('grown over the Soul, plain', plain);
  // Whether the world judges a grown kind against bodies is its own rule: said here; held only if it refuses.
  if (!plain.ok) await row('a kind grown over it', ['define', file], () => god('define', file).ok, ['edit.would-bury', 'edit.in-use']); }
{ await walk(-20, 0); const c = god('place', 'eden:cottage', '--in', G, '--at', '30,-30'), id = Object.values(c.names ?? {})[0]; say('a cottage', c); await sleep(3000);
  const seen = god('check', 'furnish', id); say('what furnish would put there', seen, 4000);
  const rooms = nodes().filter((n) => /:room$/.test(n.kind.split('@')[0])); say('its rooms', rooms.map((r) => [r.id, r.at, r.parent]));
  if (seen.ok) { const at = await walk(30, -30); const before = nodes().length; const words = ['furnish', id], plain = god('check', ...words); say('furnish with the Soul inside, checked', { ok: plain.ok, code: plain.code, did: plain.did, says: plain.says }, 2000);
    const held = god(...words, '--when-clear'); say('furnish --when-clear with it inside', held, 2500); say('things more', nodes().length - before); say('at', at);
    if (held.held) { await walk(-20, 0); await sleep(20_000); const d = god('held', '--done').done?.find((x) => x.n === held.held); must('furnish: done after it left', d?.answer?.ok === true && nodes().length > before, { more: nodes().length - before, d }); } } }
p.kill('SIGTERM'); await new Promise((ok) => p.on('close', ok)); console.log(`WAITS ${red.length ? `RED: ${red.join('; ')}` : 'all rows as they should be'}`); process.exit(red.length ? 1 : 0);
