// Trial, never merged (#11410): the garden comes in where a Soul stands on its middle; how high they stand before, after, walked off and on, and undone.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
const [client, base, out] = process.argv.slice(2), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms)); mkdirSync(out, { recursive: true });
let nth = 0, wrong = 0; const running = []; process.on('exit', () => { for (const p of running) if (p.exitCode === null) p.kill('SIGTERM'); });
const last = (r) => { try { return JSON.parse(r.stdout.trim().split('\n').at(-1)); } catch { return { raw: (r.stdout + r.stderr).slice(-600) }; } };
const must = (what, good, seen) => { if (!good) wrong++; console.log(`${good ? 'ok   ' : 'WRONG'} ${what}: ${JSON.stringify(seen)}`); };
async function open(...of) {
  const p = spawn('bash', ['v2/tools/dev/run.sh', '--copy', ...of, '--port', String(Number(base) + 10 * nth++), '--client', client], { stdio: ['ignore', 'pipe', 'pipe'] });
  running.push(p); let said = ''; for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { said += d; });
  while (!/^end /m.test(said)) { assert.equal(p.exitCode, null, said.slice(-3000)); await sleep(200); }
  const dir = /^soul {2}(\S+)\/soul look/m.exec(said)[1], run = (w) => (...a) => last(spawnSync(join(dir, w), a, { encoding: 'utf8', timeout: 600_000, maxBuffer: 1 << 28 }));
  return { god: run('god'), soul: run('soul'), end: async () => { p.kill('SIGTERM'); await new Promise((ok) => p.on('close', ok)); } };
}
const f = join(out, 'garden.souls.json'), bare = join(out, 'bare.souls.json');
{ const w = await open('l10-littlemartians-two'); assert.ok(w.god('export', f).ok); await w.end(); }
{ const w = await open('empty'); assert.ok(w.god('export', bare).ok); await w.end(); }
const w = await open(bare, '--at', '0,0'), at = () => w.god('describe').nodes.find((n) => n.kind.split('@')[0] === 'souls:body').at.map(Number), short = (a) => JSON.stringify(a).slice(0, 700);
const was = at(), t0 = Date.now(), a = w.god('import', f); console.log('stood at', was, `the garden onto them ${((Date.now() - t0) / 1000).toFixed(1)} s`, short({ ok: a.ok, code: a.code, say: a.say, in_the_way: a.in_the_way?.map((x) => [x.kind, x.theirs, x.says.slice(0, 160)]), detail: a.detail }));
must('it comes in whole at the first command', a.ok && a.placed === 1005, [a.ok, a.placed]); await sleep(2000);
const on = at(); must('they went up by at most a step, on the spot', on[1] > was[1] && on[1] - was[1] <= 0.22 && on[0] === was[0] && on[2] === was[2], on);
console.log('off', short(w.soul('walk', '15,-25', '--wait')), at()); console.log('back', short(w.soul('walk', `${was[0]},${was[2]}`, '--wait'))); await sleep(500);
const again = at(); must('as high as who walks onto it', Math.abs(again[1] - on[1]) < 0.0011, [on, again]);
const u = w.god(...a.undo_all.split(' ').slice(1)); await sleep(2000); const down = at(); must('the undo sets them down again', u.ok && down[1] === was[1], [u.ok, u.code, u.detail, down]);
await w.end(); console.log(wrong ? `\n${wrong} wrong` : '\nall as it should be'); process.exit(wrong ? 1 : 0);
