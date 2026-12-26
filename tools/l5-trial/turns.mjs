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
  // a ring moves on by one seat every three minutes: a picture each second through more than one such wait, live and played again
  const shoot = async (s, p, how, n, ms) => { const from = Date.now(); for (let i = 0; i < n; i++) { await p.screenshot({ path: join(out, `${s.name}-${how}-${String(i).padStart(3, '0')}.jpg`), type: 'jpeg', quality: 60 }).catch(() => {}); await sleep(Math.max(0, from + (i + 1) * ms - Date.now())); }
    say(`${s.name}: ${how} errors`, p.errors); return from; };
  const scenes = [
    { name: 'round', kind: 'eden:carousel', at: '-20,24', eye: '-20,4.5,36', look: '-20,1.8,24', n: 200, ms: 1000 },
    { name: 'wheel', kind: 'eden:big_wheel', at: '-20,62', eye: '-20,12,92', look: '-20,12,62', n: 200, ms: 1000 },
    { name: 'bike', kind: 'eden:bicycle', at: '0,16', load: 'eden:apple', eye: '6,3.4,24', look: '6,0.6,16', then: 'drive:14,16', n: 12, ms: 700 } ];
  for (const s of scenes) try {
    const id = await place(s.kind, ground, '--at', s.at); if (s.load) await place(s.load, id); const p = await open(s); await sleep(4000);
    let l; for (const end = Date.now() + 420_000; Date.now() < end;) { say(`${s.name}: asks`, JSON.stringify(await soul('act', `${id}:ride`)).slice(0, 300));
      for (const e2 = Date.now() + 100_000; Date.now() < e2; await sleep(1000)) { l = await look(); if (l.seat === s.kind) break; } if (l.seat === s.kind) break; }
    say(`${s.name}: seated`, l); if (s.then) { say(s.then, JSON.stringify(await soul('act', s.then)).slice(0, 400)); await sleep(1000); }
    s.from = await shoot(s, p, 'live', s.n, s.ms); await p.context().close();
    for (const end = Date.now() + 400_000; Date.now() < end; await sleep(5000)) { l = await look(); if (!l.seat) break; await soul('act', 'rise', '--wait'); } say(`${s.name}: off`, l);
  } catch (e) { say(`${s.name}: failed`, String(e).slice(0, 500)); }
  await sleep(100_000);
  for (const s of scenes) if (s.from) try { const p = await open(s, s.from * 1000); await sleep(3000); const pill = () => p.evaluate(() => document.querySelector('[data-viewer-status]')?.textContent); say(`${s.name}: past`, await pill()); await shoot(s, p, 'past', s.n, s.ms);
    say(`${s.name}: past end`, await pill()); await p.context().close(); } catch (e) { say(`${s.name}: past failed`, String(e).slice(0, 300)); }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 900)); process.exitCode = 1; }
finally { await b?.close().catch(() => {}); run.kill('SIGTERM'); await Promise.race([new Promise((ok) => run.once('exit', ok)), sleep(15_000)]); process.exit(); }
