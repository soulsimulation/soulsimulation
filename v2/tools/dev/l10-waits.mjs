// Trial, never merged (#11633): land whose edge reaches a cottage keeps clear of it by itself; each command a refusal gives goes.
// Before: a Soul stands where a creator's land, furnish, select and define would change something. Plain, each is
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
const G = ofKind(/:ground$/)[0].id, split = (c) => c.match(/'[^']*'|\S+/g).map((w) => w.replace(/^'|'$/g, ''));
await walk(-40, 0);
const c = god('place', 'eden:cottage', '--in', G, '--at', '40,0'), house = Object.values(c.names ?? {})[0]; must('a cottage', !!house, c); await sleep(3000);
const at = nodes().find((n) => n.id === house)?.at; say('it stands at', at);
/** The world takes what the client made of the words, and the first words of the answer say what differs. */
const goes = async (what, words, first) => { const a = god(...words); must(`${what}: made, and says what differs first`, a.ok === true && first.test(a.did ?? a.says ?? JSON.stringify(a)), a); await sleep(1500); return a; };
const exact = async (what, words) => {
  const no = god(...words, '--exact'), ways = [...String(no.detail).matchAll(/`((?:land|place) [^`]+)`/g)].map((m) => m[1]);
  must(`${what}, --exact: refused with its ways out`, no.ok === false && no.code === 'land.building-there' && ways.length > 0, no);
  for (const w of ways) { const a = god(...split(w), '--exact'); must(`${what}, the command given: ${w}`, a.ok === true, a); await sleep(1500); const u = god('undo'); must('undone', u.ok === true, u); await sleep(1500); }
};
const words = { small: ['land', 'hill', '--at', '10,0', '--height', '6', '--radius', '32'], near: ['land', 'hill', '--at', '34,0', '--height', '5', '--radius', '18'], lake: ['land', 'lake', '--circle', '34,0,14'] };
await exact('a hill whose edge reaches it', words.small); await exact('a hill whose middle is beside it', words.near); await exact('a lake', words.lake);
await goes('a hill whose edge reaches it', words.small, /not 32: /); say('undone', god('undo').ok); await sleep(1500);
await goes('a hill whose middle is beside it', words.near, /m further on/); say('undone', god('undo').ok); await sleep(1500);
await goes('a lake', words.lake, /m further on|not 14: /);
await goes('a hill far from it', ['land', 'hill', '--at', '-40,-60', '--height', '4', '--radius', '12'], /^a hill, by its size a knoll, 4 m high/);
must('the cottage stands where it stood', JSON.stringify(nodes().find((n) => n.id === house)?.at) === JSON.stringify(at), nodes().find((n) => n.id === house)?.at);
p.kill('SIGTERM'); await new Promise((ok) => p.on('close', ok)); console.log(`WAITS ${red.length ? `RED: ${red.join('; ')}` : 'all rows as they should be'}`); process.exit(red.length ? 1 : 0);
