// TRIAL, never merged (#11034): a Soul dresses, leaves, the world starts anew, it comes back, from its computer and from
// another; on this branch's engine and on 0.200's, each world then started by the other engine.
import { spawn, spawnSync } from 'node:child_process';
import { chmodSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
const R = process.env.GITHUB_WORKSPACE, OUT = join(R, 'walk-out'), KIT = process.env.KIT, T = '/tmp';
mkdirSync(OUT, { recursive: true });
const { chromium } = createRequire(join(R, 'apps/web/package.json'))('@playwright/test');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const LOOK = JSON.stringify({ hair: 'mohawk', hair1: '#2f6fd1', height: 1.95, top1: '#e0188b', bottom1: '#f2c511' });
writeFileSync(join(T, 'look.json'), LOOK);
let wrong = 0;
const check = (what, ok, more = '') => { console.log(`${ok ? 'OK   ' : 'WRONG'} ${what} ${more}`); if (!ok) wrong++; };
const OLD = { V2_BIN: join(KIT, 'bin/darwin-arm64'), V2_REPLICA_PKG: join(KIT, 'lib') };

async function up(dir, args, env = {}) {
  const w = { dir, out: '', world: null };
  const p = w.p = spawn('bash', [join(R, 'v2/tools/dev/run.sh'), ...args], { env: { ...process.env, ...env }, stdio: ['ignore', 'pipe', 'pipe'], detached: true });
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { w.out += d; process.stdout.write(d); });
  for (const t = Date.now(); !/^end /m.test(w.out); await sleep(200)) if (p.exitCode !== null || Date.now() - t > 40 * 60_000) throw Error(`it did not start:\n${w.out.slice(-3000)}`);
  w.page = /^page {2}(\S+)/m.exec(w.out)[1];
  return w;
}
async function down(w) { w.p.kill('SIGTERM'); for (const t = Date.now(); w.p.exitCode === null && w.p.signalCode === null; await sleep(200)) if (Date.now() - t > 60_000) throw Error('it does not end'); }
async function again(w) {
  const n = () => w.out.split('restarted worldd').length, was = n();
  w.p.kill('SIGUSR1');
  for (const t = Date.now(); n() === was; await sleep(200)) if (Date.now() - t > 120_000) throw Error('no restart');
}
/** One command of the client `who` (`soul`, `soul2` or `god`): its last JSON line. */
function say(w, who, ...words) {
  const r = spawnSync(join(w.dir, who), words, { encoding: 'utf8', timeout: 120_000 });
  const lines = (r.stdout ?? '').trim().split('\n');
  let v = null; for (const l of lines.reverse()) try { v = JSON.parse(l); break; } catch { /* not it */ }
  console.log(`${who} ${words.join(' ').slice(0, 90)}\n    ${JSON.stringify(v)?.slice(0, 700) ?? (r.stdout + r.stderr).slice(-700)}`);
  return v ?? {};
}
async function act(w, who, ...words) {
  for (const t = Date.now(); !say(w, who, 'status').connected && Date.now() - t < 60_000; await sleep(1000));
  return say(w, who, 'act', ...words, '--wait');
}
async function done(w, who, ...words) { const r = say(w, who, ...words); return r.sequence ? say(w, who, 'receipt', String(r.sequence), '--wait') : r; }
const count = (file, text) => { let n = 0; const b = readFileSync(file); for (let i = b.indexOf(text); i >= 0; i = b.indexOf(text, i + 1)) n++; return n; };
const files = (d, at = '') => readdirSync(join(d, at), { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(d, join(at, e.name)) : [join(at, e.name)]));
const log = (w) => join(w.dir, 'world/log');

let browser;
async function picture(w, who, name) {
  const st = say(w, who, 'status'), d = say(w, 'god', 'describe', st.body ?? st.body_id ?? '');
  const at = (JSON.stringify(d).match(/"at":\[([-\d.]+),([-\d.]+),([-\d.]+)\]/) ?? []).slice(1).map(Number);
  if (at.length !== 3) { check(`${name}: where it stands`, false); return; }
  browser ??= await chromium.launch({ channel: 'chrome', headless: true, args: ['--ignore-gpu-blocklist', '--use-angle=metal'] });
  for (const [side, dx, dz] of [['a', 1.6, 2.6], ['b', -1.6, -2.6]]) {
    const tab = await browser.newPage({ viewport: { width: 900, height: 900 } });
    try {
      await tab.goto(`${w.page}?shot&hour=12:00&eye=${at[0] + dx},${at[1] + 1.5},${at[2] + dz}&at=${at[0]},${at[1] + 1},${at[2]}`, { waitUntil: 'domcontentloaded', timeout: 90_000 });
      await sleep(side === 'a' ? 35_000 : 20_000);
      await tab.screenshot({ path: join(OUT, `${name}-${side}.png`), timeout: 90_000 });
      console.log(`picture ${name}-${side}`);
    } catch (e) { check(`picture ${name}-${side}`, false, String(e).slice(0, 200)); }
    await tab.close().catch(() => {});
  }
}

/** Dressed, away, the world anew, back: how often the log says the look at its return. */
async function round(w, label, { pictures = true } = {}) {
  await act(w, 'soul', 'life:join');
  const set = await done(w, 'soul', 'look', 'set', join(T, 'look.json'));
  check(`${label}: it took its look`, JSON.stringify(set).includes('"receipt"') || set.ok === true);
  if (pictures) await picture(w, 'soul', `${label}-1-dressed`);
  const left = await act(w, 'soul', 'life:leave');
  check(`${label}: it left`, left.phase === 'done');
  await again(w);
  const before = count(log(w), LOOK);
  const back = await act(w, 'soul', 'life:join');
  check(`${label}: it came back`, back.phase === 'done');
  await sleep(1500);
  const said = count(log(w), LOOK) - before;
  if (pictures) await picture(w, 'soul', `${label}-2-back`);
  return said;
}

/** The same Soul on another computer: a home that knows nothing of it, approved by its owner for that Soul. */
async function otherComputer(w) {
  const grant = readdirSync(join(w.dir, 'home/.souls/souls')).find((n) => n.startsWith('soul-'));
  const home2 = join(w.dir, 'home2');
  mkdirSync(home2, { recursive: true }); cpSync(join(w.dir, 'home/soul.mjs'), join(home2, 'soul.mjs'));
  writeFileSync(join(w.dir, 'soul2'), readFileSync(join(w.dir, 'soul'), 'utf8').replaceAll(`${w.dir}/home`, home2).replaceAll(`${w.dir}/soul`, `${w.dir}/soul2`)); chmodSync(join(w.dir, 'soul2'), 0o700);
  say(w, 'soul', 'stop');
  const asked = say(w, 'soul2', 'pair', w.page, '--name', 'Wren');
  const yes = await fetch(new URL('/v1/pair/approve', w.page), { method: 'POST', headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ code: asked.code, confirm: true, soul: grant, test_person: readFileSync(join(w.dir, 'creator-name'), 'utf8').trim() }) });
  console.log(`approved for the Soul it has: ${yes.status} ${(await yes.text()).slice(0, 300)}`);
  say(w, 'soul2', 'start');
  const now = readdirSync(join(home2, '.souls/souls')).filter((n) => n.startsWith('soul-'));
  check('another computer holds the same Soul', now.length === 1 && now[0] === grant, JSON.stringify(now));
}

try {
  // This branch's engine.
  const W = '/private/tmp/w-new', w = await up(W, ['--copy', 'pond-village', '--dir', W, '--page', '--port', '7400']);
  await act(w, 'soul', 'life:join');
  const plain = count(log(w), '#2f6fd1');
  await act(w, 'soul', 'life:leave'); await act(w, 'soul', 'life:join');
  check('one that never chose is born as ever', plain === 0 && !files(join(W, 'world/log.text')).some((f) => count(join(W, 'world/log.text', f), '#2f6fd1')));
  const said = await round(w, 'new');
  check('new engine: its return says its look, in the join and on the body', said >= 1, `${said} times in the log`);
  await act(w, 'soul', 'life:leave');
  // (3) What a copy of the world is made of.
  const text = files(join(W, 'world/log.text')).map((f) => count(join(W, 'world/log.text', f), LOOK));
  check('the record is among the world\'s own words', text.some((n) => n > 0), JSON.stringify(text));
  const file = join(W, 'out.souls.json');
  say(w, 'god', 'export', file);
  check('an export has nothing of it', existsSync(file) && count(file, '#2f6fd1') === 0, existsSync(file) ? `${statSync(file).size} bytes` : 'no file');
  const bin = join(process.env.V2_BIN_NEW ?? join(R, 'v2/target/debug'), 'worldd');
  const f = spawnSync(bin, ['fork', '--from', join(W, 'world/checkpoints'), '--to', '/private/tmp/w-fork', '--through', `${'ab'.repeat(16)}:1`], { encoding: 'utf8' });
  console.log(`fork: ${f.status} ${(f.stdout + f.stderr).slice(-300)}`);
  const forked = f.status === 0 ? files('/private/tmp/w-fork') : [];
  check('a fork has no word of the world\'s', forked.length > 0 && !forked.some((n) => n.startsWith('log.text')), JSON.stringify(forked.slice(0, 20)));
  // Another computer.
  await otherComputer(w);
  let before = count(log(w), LOOK);
  await act(w, 'soul2', 'life:join'); await sleep(1500);
  check('from another computer it comes back in its look', count(log(w), LOOK) > before);
  await picture(w, 'soul2', 'new-3-other-computer');
  // A worn body, and one the world loses.
  await act(w, 'soul2', 'life:leave');
  const list = (rows) => writeFileSync(join(W, 'world/bodies.json'), JSON.stringify({ format: 'souls/bodies/1', bodies: rows }));
  const row = { preset: 'trial-body', hash: '5a'.repeat(32), size: 'standard', height: 1600 };
  list([row]); await again(w);
  await act(w, 'soul2', 'life:join');
  const worn = await done(w, 'soul2', 'wear', 'trial-body');
  check('it wears a body of the world', JSON.stringify(worn).includes('"receipt"'));
  await act(w, 'soul2', 'life:leave'); await again(w); await act(w, 'soul2', 'life:join');
  const refused = await done(w, 'soul2', 'look', 'set', join(T, 'look.json'));
  check('it came back in that body', JSON.stringify(refused).includes('look.wears-body'), 'a look is refused as to one that wears a body');
  await act(w, 'soul2', 'life:leave'); list([]); await again(w);
  const gone = await act(w, 'soul2', 'life:join');
  console.log(`THE WORDS: ${JSON.stringify(gone)}`);
  check('the world lost that body: it is in the world, and told', gone.phase === 'done' && JSON.stringify(gone).includes('trial-body'));
  await done(w, 'soul2', 'look', 'set', join(T, 'look.json'));
  await act(w, 'soul2', 'life:leave');
  await down(w);
  // 0.200's engine on this world, and this one again.
  let o = await up(W, ['--dir', W, '--page'], OLD);
  say(o, 'soul2', 'start');
  before = count(log(o), LOOK);
  const there = await act(o, 'soul2', 'life:join'); await sleep(1500);
  check('0.200 starts on it and its Soul comes in', there.phase === 'done', `the look said ${count(log(o), LOOK) - before} times`);
  await act(o, 'soul2', 'life:leave'); await down(o);
  o = await up(W, ['--dir', W, '--page']);
  say(o, 'soul2', 'start');
  before = count(log(o), LOOK);
  await act(o, 'soul2', 'life:join'); await sleep(1500);
  check('and the new engine again: in its look', count(log(o), LOOK) > before);
  await down(o);
  // 0.200's own world, then this branch's engine on it.
  const B = '/private/tmp/w-old', b = await up(B, ['--copy', 'pond-village', '--dir', B, '--page', '--port', '7500'], OLD);
  const was = await round(b, 'old');
  check('0.200 loses it (what #11034 says)', was === 0, `${was} times in the log`);
  await act(b, 'soul', 'life:leave'); await down(b);
  const n = await up(B, ['--dir', B, '--page']);
  const kept = await round(n, 'old-world-new-engine', { pictures: false });
  check('an old world under the new engine keeps it', kept >= 1, `${kept} times in the log`);
  await down(n);
} catch (e) { console.log(`WRONG ${e.stack}`); wrong++; }
await browser?.close().catch(() => {});
console.log(`WALK result ${wrong}`);
process.exit(wrong ? 1 : 0);
