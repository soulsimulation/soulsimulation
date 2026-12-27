// Trial, never merged: each place goes out of its own local world by `god export` and into an empty one by `god import`.
// Everything of the file must stand at its very place, a second import must change nothing, and one undo must empty it.
//   node v2/tools/dev/l10-import.mjs <built client> <first port> <out folder> <template>...
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
const [client, base, out, ...names] = process.argv.slice(2), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
mkdirSync(out, { recursive: true });
const last = (r) => { try { return JSON.parse(r.stdout.trim().split('\n').at(-1)); } catch { throw new Error(`no answer: ${r.stdout?.slice(-500)} ${r.stderr?.slice(-500)}`); } };
let nth = 0, wrong = 0;
const running = []; process.on('exit', () => { for (const p of running) if (p.exitCode === null) p.kill('SIGTERM'); });
// Where the Soul of an empty world stands: nothing may be built on it, so it is where a Soul of the place itself arrives.
const AT = { 'l10-littlemartians-two': '0,0' }, AWAY = { 'l10-littlemartians-two': '15,-25' };
async function open(of, at = '95,95') {
  const p = spawn('bash', ['v2/tools/dev/run.sh', '--copy', of, ...(of.endsWith('bare.souls.json') ? ['--at', at] : []), '--port', String(Number(base) + 10 * nth++), '--client', client], { stdio: ['ignore', 'pipe', 'pipe'] });
  running.push(p); let said = ''; for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { said += d; });
  while (!/^end /m.test(said)) { assert.equal(p.exitCode, null, said.slice(-3000)); await sleep(200); }
  const dir = /^soul {2}(\S+)\/soul look/m.exec(said)[1];
  return { soul: (...w) => spawnSync(join(dir, 'soul'), w, { encoding: 'utf8', timeout: 300_000, maxBuffer: 1 << 28 }), god: (...w) => last(spawnSync(join(dir, 'god'), w, { encoding: 'utf8', timeout: 600_000, maxBuffer: 1 << 28 })), end: async () => { p.kill('SIGTERM'); await new Promise((ok) => p.on('close', ok)); } };
}
const plain = (k) => k.split('@')[0];
const all = (w, k) => { const f = join(out, `${k}.json`); rmSync(f, { force: true }); const a = w.god('export', f); assert.ok(a.ok, JSON.stringify(a).slice(0, 800)); return JSON.parse(readFileSync(f, 'utf8')); };
/** Each thing by its kind, where it stands under what it stands on, its turn, its size and its parts. */
const places = (w) => { const by = new Map(w.nodes.map((n) => [n.id, n])), path = (n) => (n?.parent ? `${path(by.get(n.parent))}/${plain(n.kind)}@${n.pose?.at ?? ''}` : ''); return w.nodes.map((n) => [plain(n.kind), JSON.stringify([path(n), n.pose?.orientation?.map(Number), n.fields[11], n.fields[16]])]); };
const looks = (w) => (w.nodes.find((n) => plain(n.kind) === 'eden:ground')?.fields?.[102] ?? []).length, kinds = (w) => w.nodes.filter((n) => plain(n.kind) === 'souls:kind').length;
const must = (what, a, b) => { const good = JSON.stringify(a) === JSON.stringify(b); if (!good) wrong++; console.log(`${good ? 'ok   ' : 'WRONG'} ${what}: ${JSON.stringify(a)}${good ? '' : `, wanted ${JSON.stringify(b)}`}`); };
const FIND = ['chair', 'house', 'hill', 'bowl', 'table'], found = (w) => FIND.map((q) => { const a = w.god('find', q); return [q, a.ok, (a.kinds ?? a.matches ?? a.found ?? []).map((k) => k.kind ?? k)]; });
const bare = join(out, 'bare.souls.json'); if (!existsSync(bare)) { const w = await open('empty'); assert.ok(w.god('export', bare).ok); await w.end(); }
const w = await open(bare, '20,20'), ground = w.god('describe').nodes.find((n) => plain(n.kind) === 'eden:ground').id;
for (const [what, words] of [['a path under a Soul', ['place', 'eden:footpath', '--in', ground, '--path', '[[10,20],[30,20]]', '--width', '2']], ['a patch under a Soul', ['place', 'eden:ground_paint', '--in', ground, '--area', '[[15,15],[25,15],[25,25],[15,25]]']], ['the same patch 40 m away', ['place', 'eden:ground_paint', '--in', ground, '--area', '[[55,15],[65,15],[65,25],[55,25]]']]]) {
  const a = w.god(...words); console.log(`UNDER ${what}:`, JSON.stringify({ ok: a.ok, code: a.code, detail: a.detail }).slice(0, 600));
}
await w.end(); process.exit(0);
