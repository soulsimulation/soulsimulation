// Trial, never merged (#11410): a raised path (120 mm) and a mat under one who stands, walks, sits and lies; undone, laid again, and the world started again in the middle of the lift.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
const [client, port, out] = process.argv.slice(2), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms)); mkdirSync(out, { recursive: true });
let wrong = 0; const must = (what, good, seen) => { if (!good) wrong++; console.log(`${good ? 'ok   ' : 'WRONG'} ${what}: ${JSON.stringify(seen)}`); };
const p = spawn('bash', ['v2/tools/dev/run.sh', '--copy', 'empty', '--port', port, '--client', client], { stdio: ['ignore', 'pipe', 'pipe'] });
process.on('exit', () => { if (p.exitCode === null) p.kill('SIGTERM'); });
let said = ''; for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { said += d; });
while (!/^end /m.test(said)) { assert.equal(p.exitCode, null, said.slice(-3000)); await sleep(200); }
const dir = /^soul {2}(\S+)\/soul look/m.exec(said)[1], last = (r) => { try { return JSON.parse(r.stdout.trim().split('\n').at(-1)); } catch { return { raw: (r.stdout + r.stderr).slice(-600) }; } };
const run = (w) => (...a) => last(spawnSync(join(dir, w), a, { encoding: 'utf8', timeout: 120_000, maxBuffer: 1 << 28 })), soul = run('soul'), god = run('god');
const short = (a) => JSON.stringify(a).slice(0, 600), at = () => god('describe').nodes.find((n) => n.kind.split('@')[0] === 'souls:body').at.map(Number);
const f = join(out, 'walk.json');
writeFileSync(f, JSON.stringify({ format: 'souls-entry/1', kind: 'mine:raised_walk', owner: 'thing', geometry: { bounds_mm: [4000, 200, 4000], deck: { width_mm: 2000 } }, looks: { shape: { shapes: [{ kind: 'box', at: [0, 100, 0], size: [4000, 60, 1600], tint: 'wood' }], round: 0, palette: { wood: '#a5825a' }, tags: ['path'] } }, text: { card: 'A low raised path of boards.', path: 'raised walk' }, card: { text: 'card', category: 'path', synonyms: ['path'] } }));
console.log('defined', short(god('define', f)));
const was = at(), [X, , Z] = was; console.log('stands at', was);
const mm = () => { const a = at(); return { mm: Math.round((a[1] - was[1]) * 1000), by: Math.round(Math.hypot(a[0] - X, a[2] - Z) * 1000) }; };
const walkway = ['place', 'mine:raised_walk', '--path', JSON.stringify([[X - 5, Z], [X + 5, Z]]), '--width', '2'], mat = ['place', 'eden:sleeping_mat', '--at', `${X},${Z}`];
const lay = async (what, a, wait = 1500) => { const r = god(...a); await sleep(wait); const now = mm(); console.log('     ', what, short({ ok: r.ok, code: r.code, detail: r.detail }), JSON.stringify(now)); return { ...r, now }; };
const back = async (what) => { const u = await lay(`undo of ${what}`, ['undo']); must(`${what} undone, they stand as before`, u.ok && u.now.mm === 0 && u.now.by === 0, u.now); };
let r = await lay('a raised path under who stands', walkway); must('a raised path lifts who stands by its 120 mm, on the spot', r.ok && r.now.mm === 120 && r.now.by === 0, r.now); await back('the raised path');
r = await lay('redo', ['redo']); must('laid again, up again', r.ok && r.now.mm === 120 && r.now.by === 0, r.now); await back('the raised path');
r = await lay('a mat under who stands', mat); must('a mat lifts who stands, by a step at most', r.ok && r.now.mm > 0 && r.now.mm <= 220 && r.now.by === 0, r.now); if (r.ok) await back('the mat');
for (const [verb, word] of [['sit', 'sits'], ['lie', 'lies']]) {
  console.log('     ', verb, short(soul(verb))); await sleep(4000); const before = mm(); console.log('     ', `who ${word} is at`, before);
  r = await lay(`a raised path under who ${word}`, walkway); must(`under who ${word} it is refused by name`, !r.ok && /^edit\./.test(String(r.code)) && r.now.mm === before.mm, [r.code, r.now]); if (r.ok) await lay('undo', ['undo']);
  r = await lay(`a mat under who ${word}`, mat); must(`a mat under who ${word} is refused by name`, !r.ok && /^edit\./.test(String(r.code)), [r.code]); if (r.ok) await lay('undo', ['undo']);
  console.log('     ', 'stands up', short(soul('stand'))); await sleep(5000); console.log('     ', 'now at', mm());
}
console.log('     ', 'back', short(soul('walk', `${X},${Z}`, '--wait'))); await sleep(500); const [hx, hy, hz] = at(); console.log('     ', 'at', hx, hy, hz);
// One who walks along the line while it is laid.
soul('walk', `${X + 12},${Z}`); const w = await lay('a raised path under who walks', walkway, 200); must('taken under who walks', w.ok, w.code); await sleep(15_000); const far = at(); must('and they arrive', Math.hypot(far[0] - X - 12, far[2] - Z) < 1, far);
if (w.ok) await lay('undo', ['undo']); console.log('     ', 'back', short(soul('walk', `${X},${Z}`, '--wait'))); await sleep(1000);
// The world starts again right after the path is laid, in the middle of the lift.
const from = at(), t0 = Date.now(); const again = god(...walkway); p.kill('SIGUSR1'); console.log('     ', 'laid', again.ok, again.code, `${Date.now() - t0} ms`); for (let k = 0; k < 300 && !/^restarted worldd/m.test(said); k++) await sleep(200);
await sleep(5000); const then = at(); must('started again in the middle, they stand on the new top', /restarted worldd/.test(said) && Math.round((then[1] - from[1]) * 1000) === 120 && Math.hypot(then[0] - from[0], then[2] - from[2]) < 0.002, [from, then]);
console.log('     ', 'and walks on', short(soul('walk', `${X + 8},${Z + 6}`, '--wait')), at());
// The world never took somebody on their way up for a sunk body.
const logs = spawnSync('find', [dir, join(dir, '..'), '-maxdepth', '4', '-name', 'worldd.log'], { encoding: 'utf8' }).stdout.trim().split('\n').filter(Boolean), sunk = logs.flatMap((l) => readFileSync(l, 'utf8').split('\n').filter((x) => x.includes('body-sunk')));
must('nobody was called sunk', logs.length > 0 && sunk.length === 0, [new Set(logs).size, sunk.slice(0, 4)]);
console.log(wrong ? `\n${wrong} wrong` : '\nall as it should be'); p.kill('SIGTERM'); await new Promise((ok) => p.on('close', ok)); process.exit(wrong ? 1 : 0);
