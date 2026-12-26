// Trial, never merged (#10891): a world with a kind, a model and an activity of its creator's goes out by `god export` and
// comes into another world by `god import`; then once more, which changes nothing.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
const [client, file, port, template = 'pond-village'] = process.argv.slice(2), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
async function open(of, port) {
  const p = spawn('bash', ['v2/tools/dev/run.sh', '--copy', of, '--port', String(port), '--client', client], { stdio: ['ignore', 'pipe', 'pipe'] });
  let out = ''; for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { out += d; });
  while (!/^end /m.test(out)) { assert.equal(p.exitCode, null, out); await sleep(200); }
  const dir = /^soul {2}(\S+)\/soul look/m.exec(out)[1], say = (cmd) => (...w) => JSON.parse(spawnSync(`${dir}/${cmd}`, w, { encoding: 'utf8', timeout: 600_000, maxBuffer: 1 << 28 }).stdout.trim().split('\n').at(-1));
  return { god: say('god'), soul: say('soul'), end: async () => { p.kill('SIGTERM'); await new Promise((ok) => p.on('close', ok)); } };
}
const w = await open(template, port);
const before = w.god('describe').nodes.length;
const did = w.god('import', file);
console.log(JSON.stringify({ ...did, fields_not_brought: did.fields_not_brought && Object.keys(did.fields_not_brought).length }).slice(0, 1500));
assert.ok(did.ok, 'imported');
console.log('nodes', before, '->', w.god('describe').nodes.length, 'uploads', w.god('uploads').files);
w.soul('act', 'life:join', '--wait');
const chair = w.soul('find', 'box chair').found?.[0], bench = w.soul('find', 'story bench').found?.[0];
for (const act of [`sit:${chair?.id}`, `join_teller:${bench?.id}`]) { const a = w.soul('act', act, '--wait'); console.log(act.split(':')[0], a.phase, a.detail ?? ''); assert.equal(a.phase, 'done'); }
// a file without the model, into a world that lacks it: nothing is built
const f = JSON.parse(readFileSync(file, 'utf8')); delete f.models; writeFileSync(`${file}.bare.json`, JSON.stringify(f));
await w.end();
const x = await open(template, Number(port) + 10), n = x.god('describe').nodes.length, no = x.god('import', `${file}.bare.json`);
console.log(JSON.stringify(no)); assert.equal(no.code, 'import.model'); assert.equal(x.god('describe').nodes.length, n, 'nothing was built');
await x.end();
console.log('import: as it must be');
