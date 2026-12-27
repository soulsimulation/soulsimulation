// Trial, never merged (#11410): how high a Soul stands before and after a path or a patch is laid under them, taken away, laid again.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { join } from 'node:path';
const [client, port] = process.argv.slice(2), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
let wrong = 0; const must = (what, a, b) => { const good = JSON.stringify(a) === JSON.stringify(b); if (!good) wrong++; console.log(`${good ? 'ok   ' : 'WRONG'} ${what}: ${JSON.stringify(a)}${good ? '' : `, wanted ${JSON.stringify(b)}`}`); };
const p = spawn('bash', ['v2/tools/dev/run.sh', '--copy', 'empty', '--port', port, '--client', client], { stdio: ['ignore', 'pipe', 'pipe'] });
process.on('exit', () => { if (p.exitCode === null) p.kill('SIGTERM'); });
let said = ''; for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { said += d; });
while (!/^end /m.test(said)) { assert.equal(p.exitCode, null, said.slice(-3000)); await sleep(200); }
const dir = /^soul {2}(\S+)\/soul look/m.exec(said)[1], last = (r) => { try { return JSON.parse(r.stdout.trim().split('\n').at(-1)); } catch { return { raw: (r.stdout + r.stderr).slice(-600) }; } };
const run = (w) => (...a) => spawnSync(join(dir, w), a, { encoding: 'utf8', timeout: 120_000, maxBuffer: 1 << 28 }), soul = run('soul'), godly = run('god'), god = (...a) => last(godly(...a));
const nodes = () => god('describe').nodes ?? [], short = (a) => JSON.stringify(a).slice(0, 500);
console.log('nodes', short(nodes())); console.log('look', soul('look').stdout.slice(0, 900)); console.log('who', godly('who').stdout.slice(0, 900));
const body = nodes().find((n) => /human|body|soul/i.test(n.kind) && !/souls:kind/.test(n.kind)); console.log('body', short(body)); if (!body) process.exit(1);
const at = () => { const n = nodes().find((x) => x.id === body.id), a = n?.at ?? n?.pose?.at ?? n?.position; return Array.isArray(a) ? a.map(Number) : a; };
const [x, , z] = at(), y0 = at()[1], m = Math.abs(x) > 1e4 ? 1e6 : 1, X = x / m, Z = z / m; console.log('stands at', at());
const settle = async () => { await sleep(1500); return at(); }, up = async () => { const [a, b, c] = await settle(); return { mm: Math.round((b - y0) / m * 1000), moved: [a, c].join() !== [x, z].join() }; };
const path = (w) => ['place', 'eden:footpath', '--path', JSON.stringify([[X - 5, Z], [X + 5, Z]]), '--width', String(w)], c = 1.5, rect = ['place', 'eden:ground_paint', '--area', JSON.stringify([[X - c, Z - c], [X + c, Z - c], [X + c, Z + c], [X - c, Z + c]])];
const tried = async (what, ...a) => { const r = god(...a); console.log(what, short({ ok: r.ok, code: r.code, detail: r.detail }), JSON.stringify(await up())); return r; };
for (const [what, how] of [['a path', path(2)], ['a patch', rect]]) {
  must(`${what} under who stands is taken`, (await tried(what, ...how)).ok, true); const on = await up(); must(`${what}: only the height changes`, on.moved, false);
  must('undo', (await tried('undo', 'undo')).ok, true); must('and they stand as before', await up(), { mm: 0, moved: false });
  must('redo', (await tried('redo', 'redo')).ok, true); must('and up again', await up(), on);
  must('undo', (await tried('undo', 'undo')).ok, true);
}
const wide = await tried('a path beside', 'place', 'eden:footpath', '--path', JSON.stringify([[X - 5, Z + 3], [X + 5, Z + 3]]), '--width', '2'); must('a path beside them', [wide.ok, await up()], [true, { mm: 0, moved: false }]);
console.log('the path moved under them', short(await tried('move', 'move', Object.values(wide.names ?? {})[0] ?? '', '--by', '0,-3')));
must('undo', (await tried('undo', 'undo')).ok, true);
console.log('lies down', soul('lie').stdout.slice(-300)); await sleep(3000); const lying = await tried('a path under who lies', ...path(2)); console.log('who lies', short(lying));
if (lying.ok) await tried('undo', 'undo'); console.log('stands up', soul('stand').stdout.slice(-200)); await sleep(3000);
// The world starts again right after the path is laid, in the middle of the lift.
god(...path(2)); p.kill('SIGUSR1'); for (let k = 0; k < 300 && !/^restarted worldd/m.test(said); k++) await sleep(200);
await sleep(5000); console.log('after a restart in the middle', /restarted worldd/.test(said), JSON.stringify(await up()));
console.log(wrong ? `\n${wrong} wrong` : '\nall as it should be'); p.kill('SIGTERM'); await new Promise((ok) => p.on('close', ok)); process.exit(wrong ? 1 : 0);
