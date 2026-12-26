// Trial, never merged (#10891): models that are refused leave the world as it was, against a real gateway.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs';
const [client, file, port, template = 'pond-village'] = process.argv.slice(2), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
async function open(of, port) {
  const p = spawn('bash', ['v2/tools/dev/run.sh', '--copy', of, '--port', String(port), '--client', client], { stdio: ['ignore', 'pipe', 'pipe'] });
  let out = ''; for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { out += d; });
  while (!/^end /m.test(out)) { assert.equal(p.exitCode, null, out); await sleep(200); }
  const dir = /^soul {2}(\S+)\/soul look/m.exec(out)[1], say = (cmd) => (...w) => JSON.parse(spawnSync(`${dir}/${cmd}`, w, { encoding: 'utf8', timeout: 600_000, maxBuffer: 1 << 28 }).stdout.trim().split('\n').at(-1));
  return { god: say('god'), soul: say('soul'), end: async () => { p.kill('SIGTERM'); await new Promise((ok) => p.on('close', ok)); } };
}
const { bringModels, uploadHash } = await import(process.env.L10_UPLOADS);
const f = JSON.parse(readFileSync(file, 'utf8')), chair = { ...f.models[0], kind: 'garden:chair' }, junk = Buffer.from('no model at all');
const w = await open(template, port), files = () => w.god('uploads').files, nodes = () => w.god('describe').nodes.length;
const start = [files(), nodes()], same = (what) => { assert.deepEqual([files(), nodes()], start, what); console.log('as it was:', what); };
const as = (models) => { writeFileSync(`${file}.other.json`, JSON.stringify({ ...f, models })); return w.god('import', `${file}.other.json`); };
let a = as(undefined); console.log(a.code, a.detail); assert.equal(a.code, 'import.model'); same('no model in the file');
a = as([{ hash: chair.hash, base64: junk.toString('base64') }]); console.log(a.code, a.detail); assert.equal(a.code, 'import.model'); same('another model under its hash');
await sleep(90_000); // the world says once a minute what its past needs; before, nothing is removed
const ask = async (r) => (r.op === 'upload' ? (copyFileSync(r.path, `${file}.glb`), w.god('upload', `${file}.glb`)) /* the command wants the ending, the daemon's request does not */ : w.god('uploads', ...(r.remove ? ['remove', r.remove] : [])));
a = await bringModels([chair, { hash: uploadHash(junk), kind: 'garden:junk', base64: junk.toString('base64') }], ask);
console.log(JSON.stringify(a)); assert.equal(a.ok, false); assert.equal(a.uploads_left, undefined); same('the second refused, the first taken back');
a = await bringModels([chair], ask); assert.deepEqual([a.ok, a.sent, files()], [true, [chair.hash], start[0] + 1]);
assert.deepEqual(await a.back(), {}); same('taken back by its caller');
await w.end();
console.log('models: as it must be');
