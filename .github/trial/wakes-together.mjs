// Both halves of find 5 together: a world at home that stays, two Souls with rules (one has a habit alone), and its starts.
import assert from 'node:assert/strict'; import { spawn, spawnSync } from 'node:child_process'; import { mkdtempSync, readFileSync, rmSync } from 'node:fs'; import { join } from 'node:path'; import { pathToFileURL } from 'node:url';
const at = (f) => pathToFileURL(join(process.cwd(), f)).href;
const { freePorts } = await import(at('tools/playtest/arena/new-engine/world.mjs')), { running } = await import(at('v2/tools/dev/copy.mjs'));
const top = mkdtempSync('/tmp/l11both.'), dir = join(top, 'pond'), sleep = (ms) => new Promise((r) => setTimeout(r, ms)); let p, red = 0;
const row = (ok, what, more = '') => { if (!ok) red++; console.log(`${ok ? 'OK ' : 'RED'} ${what}${more ? `\n    ${more}` : ''}`); };
async function begin(...asked) { const t = Date.now(); let out = ''; p = spawn('bash', ['v2/tools/dev/run.sh', ...asked, '--client', process.env.CLIENT_DIR], { stdio: ['ignore', 'pipe', 'pipe'], detached: true }); for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { out += d; });
  while (!/^end /m.test(out)) { assert.ok(p.exitCode === null && Date.now() - t < 1_800_000, out.slice(-3000)); await sleep(200); } await sleep(500);
  console.log(`== start ${asked.filter((a) => a.startsWith('--with') || a === '--copy').join(' ') || 'again'}: ${((Date.now() - t) / 1000).toFixed(1)} s`); console.log(out.split('\n').filter((l) => /^(soul|god|rules|rule|end)\b/.test(l)).join('\n').slice(0, 1500)); return out; }
const end = async () => { const over = new Promise((ok) => p.on('close', ok)); process.kill(-p.pid, 'SIGINT'); await over; for (let i = 0; i < 100 && running(dir).length; i++) await sleep(200); row(running(dir).length === 0, 'nothing of it runs after its end', running(dir).join(' ')); };
const soul = (...w) => { const r = spawnSync(join(dir, 'soul'), w, { encoding: 'utf8', timeout: 180_000 }), l = r.stdout.trim().split('\n').at(-1) ?? ''; console.log(`$ soul ${w.join(' ')}\n    ${l.slice(0, 500) || r.stderr.slice(0, 500)}`); try { return JSON.parse(l); } catch { return {}; } };
let ids = []; const awake = () => { const a = running(dir).map((id) => spawnSync('ps', ['-ww', '-o', 'args=', '-p', String(id)], { encoding: 'utf8' }).stdout); return ids.filter((id) => a.some((x) => x.includes(`--soul ${id}`))); };
const both = async () => { for (let i = 0; i < 300 && awake().length < 2; i++) await sleep(200); return awake().length === 2; };
try {
  const out = await begin('--copy', 'pond-village', '--dir', dir, '--port', String(await freePorts(undefined, undefined, 5))), world = /^world (\S+)/m.exec(out)[1];
  const asks = soul('pair', world, '--name', 'Moss', '--another'), yes = await fetch(new URL('/v1/pair/approve', world), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asks.code, confirm: true, test_person: 'Ada' }) });
  assert.ok(yes.ok, `the approval answered ${yes.status}`); soul('start');
  ids = Object.keys(JSON.parse(readFileSync(join(dir, 'home/.souls/config.json'), 'utf8')).souls); row(ids.length === 2, 'two Souls in the home', ids.join(' '));
  for (const id of ids) soul('start', '--soul', id);
  row(soul('rule', 'add', 'every day 08:00', 'act', 'wave', '--soul', ids[0]).ok === true, 'the first has an act by the clock');
  // Right after its start a client has no copy of the world yet and says so ("Run it again in a few seconds"), as an agent reads it.
  let habit = {}; for (let i = 0; i < 20 && !habit.added; i++) { habit = soul('rule', 'add', 'soul-arrives', 'act', 'wave:them', '--yes', '--soul', ids[1]); if (habit.code !== 'no-copy-yet') break; await sleep(3000); }
  row(habit.added === 'h1', 'the second has a habit alone');
  await end();
  const again = await begin('--dir', dir); row(/^rules .*rest/m.test(again), 'the start says that rules rest'); await sleep(5000); row(awake().length === 0, 'and starts no client by itself');
  const names = /^rules +(.*) rest/m.exec(again)?.[1] ?? ''; row(/Moss/.test(names) && names.includes(' and '), 'it names both Souls', names);
  const cmd = /until you wake \w+: \S+\/soul (.*)$/m.exec(again)?.[1]?.trim().split(/\s+/) ?? ['look']; soul(...cmd); row(await both(), `one command (soul ${cmd.join(' ')}) wakes both`, awake().join(' '));
  row(soul('rule', '--soul', ids[1]).rules?.some((r) => r.do === 'habit'), 'the habit is still there'); await end();
  const with_ = await begin('--dir', dir, '--with-soul'); row(/^rules .*awake/m.test(with_), '--with-soul says that they are awake'); row(await both(), 'and both are', awake().join(' ')); await end();
} catch (e) { red++; console.log('RED', e.stack.slice(0, 3000)); try { process.kill(-p.pid, 'SIGINT'); await sleep(8000); } catch {} }
rmSync(top, { recursive: true, force: true }); console.log(`== ${red} red`); process.exit(red ? 1 : 0);
