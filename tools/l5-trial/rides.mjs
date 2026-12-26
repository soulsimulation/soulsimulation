// Trial, never merged (#11025, #11015): a wheel, a merry-go-round and a loaded bicycle a creator placed, live and looking back.
// node rides.mjs <checkout> <out> <port>
import { spawn, execFile } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
const [root, out, port] = process.argv.slice(2), { chromium } = createRequire(resolve('after/apps/web/package.json'))('@playwright/test'); mkdirSync(out, { recursive: true });
const t0 = Date.now(), log = []; const say = (note, x) => { const l = `${((Date.now() - t0) / 1000).toFixed(1)} ${note} ${x === undefined ? '' : typeof x === 'string' ? x : JSON.stringify(x)}`; log.push(l); console.log(l.slice(0, 1500)); writeFileSync(join(out, 'steps.txt'), log.join('\n')); };
const run = spawn('bash', ['v2/tools/dev/run.sh', '--copy', 'pond-village', '--page', '--port', port], { cwd: root, stdio: ['ignore', 'pipe', 'pipe'] });
let text = ''; run.stdout.on('data', (d) => { text += d; process.stdout.write(d); }); run.stderr.on('data', (d) => { text += d; process.stderr.write(d); });
const line = async (re, s = 1500) => { for (const end = Date.now() + s * 1000; Date.now() < end; await sleep(300)) { const m = re.exec(text); if (m) return m[1]; if (run.exitCode !== null) throw Error('the world did not start'); } throw Error(`no line ${re}`); };
const cmd = (file, ...a) => new Promise((ok) => execFile(file, a, { timeout: 120_000, maxBuffer: 1 << 26 }, (e, o, er) => { let j = null; try { j = JSON.parse(o); } catch { try { j = JSON.parse(o.trim().split('\n').at(-1)); } catch { /* words */ } } ok(j ?? { raw: `${o.slice(-1800)} ${er.slice(-600)}` }); }));
let b;
try {
  const url = await line(/^page +(\S+)/m), dir = (await line(/^soul +(\S+)\/soul /m)); await line(/^(end) /m);
  const god = (...a) => cmd(join(dir, 'god'), ...a), soul = (...a) => cmd(join(dir, 'soul'), ...a);
  const map = await god('describe'), ground = map.nodes?.find((n) => n.kind === 'eden:ground')?.id; say('ground', String(ground));
  const place = async (kind, ...at) => { const r = await god('place', kind, '--in', ...at); say(`place ${kind}`, JSON.stringify(r).slice(0, 400)); return r?.names?.[1]; };
  const look = async () => { const r = await soul('look'); return { seat: r?.seat?.kind ?? null, doing: r?.doing, why: r?.last ?? r?.raw }; };
  say('join', JSON.stringify(await soul('act', 'life:join', '--wait')).slice(0, 300));
  b = await chromium.launch({ headless: true, channel: 'chromium', args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
  const open = async (s, t) => { const p = await (await b.newContext({ viewport: { width: 900, height: 600 } })).newPage(); p.errors = []; p.on('pageerror', (e) => p.errors.push(String(e).slice(0, 200)));
    await p.goto(`${url}?shot&eye=${s.eye}&at=${s.look}${t ? `#t=${t}` : ''}`); await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 90_000 }).catch(() => say('page: slow')); return p; };
  const scenes = [
    { name: 'wheel', kind: 'eden:big_wheel', at: '-20,52', eye: '-20,15,86', look: '-20,15,52', shots: 9, every: 9000 },
    { name: 'round', kind: 'eden:carousel', at: '-20,24', eye: '-20,4.5,36', look: '-20,1.8,24', shots: 9, every: 2000 },
    { name: 'bike', kind: 'eden:bicycle', at: '0,16', load: 'eden:apple', eye: '6,3.4,24', look: '6,0.6,16', then: 'drive:14,16', shots: 9, every: 900 } ];
  for (const s of scenes) try {
    const id = await place(s.kind, ground, '--at', s.at); if (s.load) await place(s.load, id);
    const p = await open(s); await sleep(5000); say(s.name, JSON.stringify(await soul('act', `${id}:ride`)).slice(0, 400));
    let l; for (const end = Date.now() + 150_000; Date.now() < end; await sleep(1000)) { l = await look(); if (l.seat === s.kind) break; } say(`${s.name}: seated`, l);
    if (s.then) { say(s.then, JSON.stringify(await soul('act', s.then)).slice(0, 400)); await sleep(1500); }
    s.times = []; for (let i = 0; i < s.shots; i++) { const t = Date.now(); s.times.push(t * 1000); await p.screenshot({ path: join(out, `${s.name}-${i}-live.jpg`), type: 'jpeg', quality: 75 }); await sleep(Math.max(0, s.every - (Date.now() - t))); }
    say(`${s.name}: errors`, p.errors); await p.context().close();
    for (const end = Date.now() + 60_000; Date.now() < end; await sleep(2000)) { l = await look(); if (!l.seat) break; if (s.name === 'bike') await soul('act', 'rise', '--wait'); } say(`${s.name}: off`, l);
  } catch (e) { say(`${s.name}: failed`, String(e).slice(0, 500)); }
  await sleep(100_000);
  for (const s of scenes) for (const [i, t] of (s.times ?? []).entries()) try {
    const p = await open(s, t); await sleep(4000); say(`${s.name} ${i}`, await p.evaluate(() => [document.querySelector('[data-viewer-status]')?.textContent, ...Object.entries(document.querySelector('canvas')?.dataset ?? {}).map((x) => x.join('=').slice(0, 60))].join(' | '))); await p.screenshot({ path: join(out, `${s.name}-${i}-past.jpg`), type: 'jpeg', quality: 75 }); await p.context().close();
  } catch (e) { say(`${s.name} ${i}: failed`, String(e).slice(0, 300)); }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 900)); process.exitCode = 1; }
finally { await b?.close().catch(() => {}); run.kill('SIGTERM'); await Promise.race([new Promise((ok) => run.once('exit', ok)), sleep(15_000)]); process.exit(); }
