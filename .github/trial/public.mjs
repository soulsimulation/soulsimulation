// Trial only: a published Soul client, fetched from its public address with no login, installed into a made-up home that has the one before; then back.
//   node public.mjs <from x.y.z> <to x.y.z> <empty folder>
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
const [from, to, out] = process.argv.slice(2), dir = resolve(out); if (existsSync(dir)) throw Error('the folder is there already'); mkdirSync(dir, { recursive: true });
let red = 0; const see = (what, ok, more = '') => { if (!ok) red++; console.log(`${ok ? 'ok ' : 'RED'} ${what}${more ? `: ${more}` : ''}`); };
const sha = (b) => createHash('sha256').update(b).digest('hex');
async function got(v) {
  const base = `https://github.com/soulsimulation/soul/releases/download/v${v}/`, d = join(dir, v); mkdirSync(d);
  const r = await (await fetch(`${base}release.json`)).json(), a = await fetch(`${base}soul-client-${v}.tar`), b = Buffer.from(await a.arrayBuffer());
  see(`${v} from its public address, no login`, a.ok && sha(b) === r.sha256 && b.length === r.bytes, `${b.length} bytes, sha256 ${sha(b)}, kit ${r.kit.version}, built from ${r.commit}`);
  writeFileSync(join(d, 'c.tar'), b); const t = spawnSync('tar', ['-xf', 'c.tar'], { cwd: d, encoding: 'utf8' }); see(`${v} unpacked`, t.status === 0, t.stderr);
  see(`${v}: soul.mjs has the sum release.json names`, sha(readFileSync(join(d, 'soul.mjs'))) === r.clientSha256); return d;
}
console.log(`${process.platform} ${process.arch}, node ${process.version}`);
const a = await got(from), b = await got(to), home = join(dir, 'person', '.souls'), bin = join(home, 'bin');
mkdirSync(join(home, 'souls', 's_kept'), { recursive: true }); mkdirSync(bin);
for (const f of ['eden.mjs', 'soul.mjs', 'skill.md']) cpSync(join(a, f), join(bin, f));
writeFileSync(join(home, 'config.json'), `${JSON.stringify({ client: from, clientSite: 'https://world.invalid/w/test', souls: {} }, null, 2)}\n`);
const kept = 'what the owner keeps\n'; writeFileSync(join(home, 'souls', 's_kept', 'memory.md'), kept);
const run = (file, ...w) => { const r = spawnSync(process.execPath, [file, ...w], { cwd: join(dir, 'person'), encoding: 'utf8', timeout: 90_000, env: { ...process.env, HOME: join(dir, 'person'), USERPROFILE: join(dir, 'person'), SOULS_HOME: home, BRAIN_MODE: 'fake' } }); let j = {}; for (const l of r.stdout.split('\n')) try { j = JSON.parse(l); } catch { /* not JSON */ } return { code: r.status, text: r.stdout + r.stderr, j }; };
const its = join(bin, 'eden.mjs'), versionIn = () => /^const VERSION = "([^"]+)"/m.exec(readFileSync(its, 'utf8'))?.[1];
const up = run(join(b, 'soul.mjs'), 'upgrade', '--from', b); see(`installed over ${from}`, up.j.ok === true && up.j.upgraded?.to === to && versionIn() === to, up.text.trim().slice(0, 300));
const v = run(its, 'version'); see('version', v.j.local === to, v.text.trim().slice(0, 200));
see('the owner\'s file is as it was', readFileSync(join(home, 'souls', 's_kept', 'memory.md'), 'utf8') === kept);
const h = run(its, 'help', 'together'); see('help together', h.code === 0, h.text.split('\n').find((l) => /down/i.test(l)) ?? 'no line on taking down');
const all = readFileSync(its, 'utf8'), lib = readdirSync(join(bin, 'lib')).some((d) => readFileSync(join(bin, 'lib', d, 'replica.js'), 'utf8').includes('wireTurnOf') && existsSync(join(bin, 'lib', d, 'replica_bg.wasm'))); console.log(`     soul#671 in the installed file: code ${all.includes('undo.cannot-name')}, library ${lib}; soul#709: ${all.includes('nothing-to-take-down')}`);
const back = run(its, 'upgrade', '--rollback'); see(`back to ${from}`, back.j.ok === true && versionIn() === from, back.text.trim().slice(0, 300));
console.log(red ? `RESULT ${red} RED` : 'RESULT all as it should be'); process.exit(red ? 1 : 0);
