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
const f = join(out, 'stage.json');
writeFileSync(f, JSON.stringify({ format: 'souls-entry/1', kind: 'mine:low_stage', owner: 'thing', geometry: { bounds_mm: [4000, 120, 4000], floors: [{ top_mm: 120, size_mm: [4000, 4000] }] }, looks: { shape: { shapes: [{ kind: 'box', at: [0, 60, 0], size: [4000, 120, 4000], tint: 'wood' }], round: 0, palette: { wood: '#a5825a' }, tags: ['stage'] } }, text: { card: 'A low stage of boards.', path: 'low stage' }, card: { text: 'card', category: 'seating', synonyms: ['stage'] } }));
console.log('defined', short(god('define', f)));
const ground = god('describe').nodes.find((n) => /ground/.test(n.kind)).id;
const was = at(), [X, , Z] = was; console.log('stands at', was, 'on', ground);
const mm = () => { const a = at(); return { mm: Math.round((a[1] - was[1]) * 1000), by: Math.round(Math.hypot(a[0] - X, a[2] - Z) * 1000) }; };
const put = (kind, x = X, z = Z) => ['place', kind, '--in', ground, '--at', `${x},0,${z}`], stage = put('mine:low_stage'), mat = put('eden:sleeping_mat');
const lay = async (what, a, wait = 1500) => { const r = god(...a); await sleep(wait); const now = mm(); console.log('     ', what, short({ ok: r.ok, code: r.code, detail: r.detail, names: r.names }), JSON.stringify(now)); return { ...r, now }; };
const back = async (what) => { const u = await lay(`undo of ${what}`, ['undo']); must(`${what} undone, they stand as before`, u.ok && u.now.mm === 0 && u.now.by === 0, u.now); };
const go = async (x, z) => { const r = soul('walk', `${x},${z}`, '--wait'); await sleep(500); return r; };
let r = await lay('a low stage under who stands', stage); must('a low stage lifts who stands by its 120 mm, on the spot', r.ok && r.now.mm === 120 && r.now.by === 0, r.now);
if (r.ok) { await back('the low stage'); r = await lay('redo', ['redo']); must('laid again, up again', r.ok && r.now.mm === 120 && r.now.by === 0, r.now); await back('the low stage'); }
r = await lay('a mat under who stands', mat); must('a mat lifts who stands, by a step at most', r.ok && r.now.mm > 0 && r.now.mm <= 220 && r.now.by === 0, r.now); if (r.ok) await back('the mat');
// Somebody who sits on a chair, and who lies on a mat, 6 m off.
for (const [verb, kind, word] of [['sit', 'eden:chair', 'sits'], ['lie', 'eden:sleeping_mat', 'lies']]) {
  const x = X + 6, on = await lay(`a ${kind}`, put(kind, x)), id = Object.values(on.names ?? {})[0];
  console.log('     ', verb, short(soul('act', `${verb}:${id}`, '--wait'))); await sleep(4000); const node = god('describe').nodes.find((n) => n.kind.split('@')[0] === 'souls:body'); console.log('     ', `who ${word}`, short(node));
  r = await lay(`a low stage under who ${word}`, put('mine:low_stage', x)); must(`under who ${word} it is refused by name`, !r.ok && /^edit\./.test(String(r.code)) && r.code !== 'edit.kind-unknown', [r.code, r.detail]); if (r.ok) await lay('undo', ['undo']);
  console.log('     ', 'back', short(await go(X, Z)), at()); await lay(`the ${kind} away`, ['undo']);
}
await go(X, Z); const [hx, , hz] = at(); must('back where they stood', Math.hypot(hx - X, hz - Z) < 0.05, [hx, hz]);
// One who walks over the place while it is laid.
soul('walk', `${X + 12},${Z}`); await sleep(300); const w = await lay('a low stage under who walks', stage, 100); must('taken under who walks', w.ok, w.code); await sleep(15_000); const far = at(); must('and they arrive', Math.hypot(far[0] - X - 12, far[2] - Z) < 1, far);
if (w.ok) await lay('undo', ['undo']); await go(X, Z);
// The world starts again right after the stage is laid, in the middle of the lift.
const from = at(), t0 = Date.now(), again = god(...stage); p.kill('SIGUSR1'); console.log('     ', 'laid', again.ok, again.code, `${Date.now() - t0} ms`); for (let k = 0; k < 300 && !/^restarted worldd/m.test(said); k++) await sleep(200);
await sleep(5000); const then = at(); must('started again in the middle, they stand on the new top', /restarted worldd/.test(said) && Math.round((then[1] - from[1]) * 1000) === 120 && Math.hypot(then[0] - from[0], then[2] - from[2]) < 0.002, [from, then]);
console.log('     ', 'and walks off', short(await go(X + 8, Z + 6)), at());
// A hill set down by hand closes no ground (#11240): the Soul stands outside its 200 m square, then walks into it.
await go(-30, -30); await go(-60, -60); console.log('     ', 'outside', at());
const hill = await lay('a hill', put('eden:hill', 45, 45)); must('a hill goes in', hill.ok, [hill.code, hill.detail]);
const into = await go(-20, -20); const there = at(); must('and one walks into its square', Math.hypot(there[0] + 20, there[2] + 20) < 1, [there, short(into)]);
// The world never took somebody on their way up for a sunk body.
const logs = spawnSync('find', [dir, join(dir, '..'), '-maxdepth', '4', '-name', 'worldd.log'], { encoding: 'utf8' }).stdout.trim().split('\n').filter(Boolean), sunk = logs.flatMap((l) => readFileSync(l, 'utf8').split('\n').filter((x) => x.includes('body-sunk')));
must('nobody was called sunk', logs.length > 0 && sunk.length === 0, [new Set(logs).size, sunk.slice(0, 4)]);
console.log(wrong ? `\n${wrong} wrong` : '\nall as it should be'); p.kill('SIGTERM'); await new Promise((ok) => p.on('close', ok)); process.exit(wrong ? 1 : 0);
