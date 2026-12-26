// Trial, never merged (#11025, #11015): a wheel, a merry-go-round and a loaded bicycle a creator placed, live and looking back.
// node rides.mjs <checkout> <out> <port>
import { spawn, execFile } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
const [root, out, port] = process.argv.slice(2), { chromium } = createRequire(resolve('after/apps/web/package.json'))('playwright'); mkdirSync(out, { recursive: true });
const t0 = Date.now(), log = []; const say = (note, x) => { const l = `${((Date.now() - t0) / 1000).toFixed(1)} ${note} ${x === undefined ? '' : typeof x === 'string' ? x : JSON.stringify(x)}`; log.push(l); console.log(l.slice(0, 1500)); writeFileSync(join(out, 'steps.txt'), log.join('\n')); };
const run = spawn('bash', ['v2/tools/dev/run.sh', '--copy', 'pond-village', '--page', '--port', port], { cwd: root, stdio: ['ignore', 'pipe', 'pipe'] });
let text = ''; run.stdout.on('data', (d) => { text += d; process.stdout.write(d); }); run.stderr.on('data', (d) => { text += d; process.stderr.write(d); });
const line = async (re, s = 1500) => { for (const end = Date.now() + s * 1000; Date.now() < end; await sleep(300)) { const m = re.exec(text); if (m) return m[1]; if (run.exitCode !== null) throw Error('the world did not start'); } throw Error(`no line ${re}`); };
const cmd = (file, ...a) => new Promise((ok) => execFile(file, a, { timeout: 120_000, maxBuffer: 1 << 26 }, (e, o, er) => { let j = null; try { j = JSON.parse(o); } catch { try { j = JSON.parse(o.trim().split('\n').at(-1)); } catch { /* words */ } } ok(j ?? { raw: `${o.slice(-1800)} ${er.slice(-600)}` }); }));
let b;
try {
  const url = await line(/^page +(\S+)/m), dir = (await line(/^soul +(\S+)\/soul /m)); await line(/^(end) /m);
  const god = (...a) => cmd(join(dir, 'god'), ...a), soul = (...a) => cmd(join(dir, 'soul'), ...a);
  const map = await god('describe'), all = JSON.stringify(map); say('describe', all.slice(0, 700));
  const find = (o, k) => { if (o && typeof o === 'object') { if (String(o.kind ?? '').startsWith(k) && o.id) return o.id; for (const v of Object.values(o)) { const r = find(v, k); if (r) return r; } } return null; };
  const ground = find(map, 'eden:ground'); say('ground', String(ground));
  const place = async (kind, ...at) => { const r = await god('place', kind, ...at); say(`place ${kind}`, JSON.stringify(r).slice(0, 700)); return r?.id ?? r?.ids?.[0] ?? r?.placed?.[0]?.id ?? r?.placed?.[0] ?? find(r, kind); };
  say('help', JSON.stringify(await god('help', 'place')).slice(0, 2500));
  const wheel = await place('eden:big_wheel', '--in', ground, '--at', '-20,0,62'), round = await place('eden:carousel', '--in', ground, '--at', '-50,0,48'), bike = await place('eden:bicycle', '--in', ground, '--at', '0,0,16', '--yaw', '90');
  for (const w of [['--in', bike, '--slot', 'basket'], ['--on', bike], ['--in', bike]]) { const r = await god('place', 'eden:apple', ...w); say(`basket ${w}`, JSON.stringify(r).slice(0, 500)); if (r?.ok) break; }
  say('join', await soul('act', 'life:join', '--wait')); say('look', JSON.stringify(await soul('look')).slice(0, 1800));
  b = await chromium.launch({ headless: true, channel: 'chromium', args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
  const open = async (eye, at, t) => { const p = await (await b.newContext({ viewport: { width: 1000, height: 640 } })).newPage(), errors = []; p.on('pageerror', (e) => errors.push(String(e).slice(0, 200)));
    await p.goto(`${url}?shot&eye=${eye}&at=${at}${t ? `#t=${t}` : ''}`); await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 90_000 }).catch(() => say('page: slow')); await sleep(t ? 1500 : 6000); p.errors = errors; return p; };
  const scenes = [
    { name: 'wheel', eye: '-20,15,98', at: '-20,15,62', thing: wheel, act: 'ride', shots: 7, every: 9000 },
    { name: 'round', eye: '-50,4.5,60', at: '-50,1.8,48', thing: round, act: 'ride', shots: 6, every: 3000 },
    { name: 'bike', eye: '6,5,27', at: '6,0.5,16', thing: bike, act: 'ride', then: ['walk:12,16'], shots: 6, every: 1200 } ];
  for (const s of scenes) try {
    const p = await open(s.eye, s.at); say(s.name, { act: JSON.stringify(await soul('act', `${s.thing}:${s.act}`, '--wait')).slice(0, 700) });
    for (const x of s.then ?? []) say(x, JSON.stringify(await soul('act', x)).slice(0, 500));
    s.times = []; for (let i = 0; i < s.shots; i++) { s.times.push(Date.now() * 1000); await p.screenshot({ path: join(out, `${s.name}-${i}-live.jpg`), type: 'jpeg', quality: 75 }); await sleep(Math.max(0, s.every - (Date.now() - s.times.at(-1) / 1000))); }
    say(`${s.name}: status`, JSON.stringify(await soul('status')).slice(0, 600)); say(`${s.name}: errors`, p.errors); await p.context().close(); say('stop', JSON.stringify(await soul('act', 'stand', '--wait')).slice(0, 300));
  } catch (e) { say(`${s.name}: failed`, String(e).slice(0, 500)); }
  await sleep(100_000);
  for (const s of scenes) for (const [i, t] of (s.times ?? []).entries()) try {
    const p = await open(s.eye, s.at, t); await p.waitForFunction(() => !/^(Live|Loading)/.test(document.querySelector('[data-viewer-status]')?.textContent ?? 'Loading'), null, { timeout: 40_000 }).catch(() => say('past: not told'));
    await sleep(1200); say(`${s.name} ${i}`, await p.evaluate(() => document.querySelector('[data-viewer-status]')?.textContent ?? null)); await p.screenshot({ path: join(out, `${s.name}-${i}-past.jpg`), type: 'jpeg', quality: 75 }); await p.context().close();
  } catch (e) { say(`${s.name} ${i}: failed`, String(e).slice(0, 300)); }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 900)); process.exitCode = 1; }
finally { await b?.close().catch(() => {}); run.kill('SIGTERM'); await Promise.race([new Promise((ok) => run.once('exit', ok)), sleep(15_000)]); process.exit(); }
