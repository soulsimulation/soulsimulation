// Trial, never merged: the smallest world where a creator's things on a pier cannot be come to: one pond, one pier from land out over it,
// and benches put on it in several words. Prints the facts, judges nothing.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { join } from 'node:path';
const [client, port] = process.argv.slice(2), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const p = spawn('bash', ['v2/tools/dev/run.sh', '--copy', 'empty', '--port', port, '--client', client], { stdio: ['ignore', 'pipe', 'pipe'] });
process.on('exit', () => { if (p.exitCode === null) p.kill('SIGTERM'); });
let said = ''; for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { said += d; });
while (!/^end /m.test(said)) { assert.equal(p.exitCode, null, said.slice(-3000)); await sleep(200); }
const dir = /^soul {2}(\S+)\/soul look/m.exec(said)[1], last = (r) => { try { return JSON.parse(r.stdout.trim().split('\n').at(-1)); } catch { return { raw: (r.stdout + r.stderr).slice(-600) }; } };
const run = (w) => (...a) => last(spawnSync(join(dir, w), a, { encoding: 'utf8', timeout: 120_000, maxBuffer: 1 << 28 })), soul = run('soul'), god = run('god'), short = (a, n = 700) => JSON.stringify(a)?.slice(0, n);
const nodes = () => god('describe').nodes, body = () => nodes().find((n) => n.kind.split('@')[0] === 'souls:body'), G = nodes().find((n) => /ground/.test(n.kind)).id;
const say = (what, x, n) => console.log(`PIER ${what}: ${short(x, n)}`), where = () => { const b = body(); return { in: b.parent, at: b.at }; };
const act = (what, ...a) => { const r = soul(...a, '--wait'); say(what, { ok: r.ok, code: r.code, detail: r.detail, phase: r.phase, body: where() }); return r; };
say('pond', god('place', 'eden:pond', '--at', '0,20', '--size', '24x24')); await sleep(1000);
act('out of the way', 'walk', '-8,0');
// There before the deck is laid: they stay the ground's, as in every world that has such things already.
const old = {}; for (const [k, ...w] of [['sit', 'eden:bench', '--at', '2,0.5,18', '--facing', 'w'], ['take_apple', 'eden:market_stall', '--at', '-2,0.5,20', '--facing', 'e', '--stocked']]) { const r = god('place', w[0], '--in', G, ...w.slice(1)); say(`before the pier: ${w[0]}`, r, 900); old[k] = Object.values(r.names ?? {})[0]; await sleep(900); }
const pier = god('place', 'eden:pier', '--in', G, '--path', '[[0,0],[0,24]]', '--width', '9'); await sleep(1000);
say('pier', pier, 1500); assert(pier.ok, 'the pier has to stand, or nothing here means anything');
const P = pier.walked?.[0]?.id ?? pier.names?.[1], F = nodes().find((n) => n.parent === P && /floor/.test(n.kind));
assert(F, 'its floor'); say('its floor', { id: F?.id, first: F?.fields?.[14]?.slice?.(0, 2), last: F?.fields?.[14]?.slice?.(-2) });
act('walk to land beside', 'walk', '-8,0'); act('walk onto the deck', 'walk', '0,10'); const y = body().at[1]; act('walk to its end', 'walk', '0,22'); act('and back to land', 'walk', '-8,0');
for (const [k, id] of Object.entries(old)) { act('  old: from land', 'walk', '-8,0'); const d = nodes().find((n) => n.id === id); say(`old, ${k}: held by`, d?.parent === G ? 'the ground' : d?.parent === F.id ? 'the deck' : d); act(`  old: ${k} there`, 'act', `${k}:${id}`); act('  old: from the deck', 'walk', '0,8'); act(`  old: ${k} again`, 'act', `${k}:${id}`); act('  up', 'walk', '-8,0'); }
const put = async (what, ...words) => {
  const r = god('place', ...words); await sleep(900); const id = Object.values(r.names ?? {})[0], d = id ? nodes().find((n) => n.id === id) : null;
  say(`answer to ${what}`, r, 1100); say(`put ${what}`, { ok: r.ok, code: r.code, detail: r.detail, no_way: r.no_way, parent: d?.parent === G ? 'the ground' : d?.parent === F?.id ? 'the deck' : d?.parent, at: d?.at }); return id;
};
const ids = {};
for (const [what, ...words] of [
  ['a bench, --in the ground, at its height', 'eden:bench', '--in', G, '--at', `2,${y},10`, '--facing', 'w'],
  ['a bench, --in the ground, no height', 'eden:bench', '--in', G, '--at', '2,14', '--facing', 'w'],
  ['a bench, --in the ground, 15 cm too low', 'eden:bench', '--in', G, '--at', `3,${y - 0.15},19`, '--facing', 'w'],
  ['a bench, --in the deck', 'eden:bench', '--in', F.id, '--at', `-2,${y},10`, '--facing', 'e'],
  ['a stocked stall, --in the ground, at its height', 'eden:market_stall', '--in', G, '--at', `-2,${y},16`, '--facing', 'e', '--stocked'],
  ['a lantern, --in the ground, a metre over the deck', 'eden:oil_lantern', '--in', G, '--at', `3,${y + 1},6`, '--state', 'lit=true'],
  ['a bench on land, --in the ground', 'eden:bench', '--in', G, '--at', '-8,-6', '--facing', 'n'],
]) { const id = await put(what, ...words); if (!id) continue; ids[what] = id; act('  from land', 'walk', '-8,0'); const does = /stall/.test(what) ? 'take_apple' : /lantern/.test(what) ? 'walk' : 'sit'; act(`  ${does} there`, 'act', `${does}:${id}`); act('  up', 'walk', '-8,0'); }
// #11503: what the ground holds on the deck is as solid there as what the deck holds: the old bench at (2, 18), the old stall at (-2, 20).
act("walk into the ground's old bench", 'walk', '2,18'); act('  back', 'walk', '-8,0'); act("walk into the ground's old stall", 'walk', '-2,20'); act('  back', 'walk', '-8,0'); act('between the two', 'walk', '0,19'); act('  back', 'walk', '-8,0');
act('walk into the bench on the deck', 'walk', `2,10`); act('back', 'walk', '-8,0');
act('walk into the stall on the deck', 'walk', '-2,16'); act('back', 'walk', '-8,0'); act('past the bench', 'walk', '0,10'); act('back', 'walk', '-8,0');
// The stocked stall once more with free hands: what was in the hand from before is put down first.
{ const held = soul('look').holding; say('in the hand', held); for (const h of [held].flat().filter(Boolean)) act('put down', 'set-down', typeof h === 'string' ? h : h.id, 'here'); say('in the hand then', soul('look').holding ?? null);
  act('the stocked stall again', 'act', `take_apple:${ids['a stocked stall, --in the ground, at its height']}`); act('  back', 'walk', '-8,0'); }
{ const id = ids['a bench, --in the ground, at its height']; say('that bench moved onto the lawn', god('move', id, '--at', '-9,0,6'), 900); await sleep(1500); act('  where it stood', 'walk', '2,10'); act('  back', 'walk', '-8,0'); act('  sit on it on the lawn', 'act', `sit:${id}`); act('  up', 'walk', '-8,0'); act('  into it there', 'walk', '-9,6'); act('  back', 'walk', '-8,0'); }
say('no way at all', god('check').no_way ?? null);
{ const r = god('remove', P); say('the pier taken away', r, 900); await sleep(1500); for (const [k, id] of Object.entries(old)) act(`  old, no pier: ${k}`, 'act', `${k}:${id}`); }
p.kill('SIGTERM'); await new Promise((ok) => p.on('close', ok)); process.exit(0);
