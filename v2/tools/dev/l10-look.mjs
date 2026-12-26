// Trial, never merged: pictures of a place in its own local world and of the same place after an import, from the same eyes.
//   node v2/tools/dev/l10-look.mjs <built client> <first port> <folder of l10-import's files> <pictures' folder> <template>...
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { launchArgs, resolvePlaywright } from '../../../tools/playtest/lib/platform.mjs';
import { shot, waitLive, watchConsole } from '../../../tools/first-day/page.mjs';
const [client, base, dir, out, ...names] = process.argv.slice(2), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms)), plain = (k) => k.split('@')[0];
mkdirSync(out, { recursive: true });
let nth = 0, wrong = 0; const running = []; process.on('exit', () => { for (const p of running) if (p.exitCode === null) p.kill('SIGTERM'); });
async function open(of) {
  const p = spawn('bash', ['v2/tools/dev/run.sh', '--copy', of, ...(of.endsWith('bare.souls.json') ? ['--at', '95,95'] : []), '--page', '--port', String(Number(base) + 10 * nth++), '--client', client], { stdio: ['ignore', 'pipe', 'pipe'] });
  running.push(p); let said = ''; for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { said += d; });
  while (!/^end /m.test(said)) { assert.equal(p.exitCode, null, said.slice(-3000)); await sleep(200); }
  const at = /^soul {2}(\S+)\/soul look/m.exec(said)[1];
  return { page: /^page {2}(\S+)/m.exec(said)[1], god: (...w) => JSON.parse(spawnSync(join(at, 'god'), w, { encoding: 'utf8', timeout: 600_000, maxBuffer: 1 << 28 }).stdout.trim().split('\n').at(-1)), end: async () => { p.kill('SIGTERM'); await new Promise((ok) => p.on('close', ok)); } };
}
for (const name of names) try {
  const f = join(dir, `${name}.souls.json`), file = JSON.parse(readFileSync(f, 'utf8')), g = file.nodes.find((n) => plain(n.kind) === 'eden:ground').id;
  const at = file.nodes.filter((n) => n.parent === g && n.pose).map((n) => n.pose.at.map((v) => Number(v) / 1e6)), mid = (k) => { const v = at.map((p) => p[k]).sort((a, b) => a - b); return v[v.length >> 1]; }, c = [mid(0), mid(1), mid(2)];
  const own = await open(f), bare = await open(join(dir, 'bare.souls.json')), a = bare.god('import', f); console.log(`== ${name}: import`, a.ok, a.say); assert.ok(a.ok);
  const browser = await resolvePlaywright().chromium.launch({ headless: true, args: launchArgs({ gpu: 'swiftshader' }).args });
  try { for (const [time, hour, view, eye, to] of [['day', '11:00', 'wide', [0, 45, 60], [0, 0, 0]], ['day', '11:00', 'near', [0, 9, 22], [0, 1, 0]], ['night', '22:00', 'wide', [0, 45, 60], [0, 0, 0]]]) for (const [who, w] of [['own', own], ['imported', bare]]) {
    const x = await browser.newContext({ viewport: { width: 960, height: 540 }, locale: 'en-US' }), p = await x.newPage(), con = watchConsole(p), q = (d) => d.map((v, k) => (v + c[k]).toFixed(1)).join();
    await p.goto(`${w.page}?shot&hour=${hour}&eye=${q(eye)}&at=${q(to)}`); await waitLive(p, 180); await sleep(15000); await shot(p, join(out, `${name}-${time}-${view}-${who}.png`)); console.log('picture', time, view, who, 'errors', [...new Set(con.errors)].slice(0, 3).join(' ; ').slice(0, 300)); await x.close();
  } } finally { await browser.close(); }
  await own.end(); await bare.end();
} catch (e) { wrong++; console.log(`WRONG ${name}:`, e.stack?.slice(0, 2500)); }
process.exit(wrong ? 1 : 0);
