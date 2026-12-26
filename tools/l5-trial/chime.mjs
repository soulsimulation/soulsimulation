// Trial, never merged (#11033): a chime rung in a small world of its own, heard live and looking back; and what reading the rows costs.
// node chime.mjs <checkout> <out> <port>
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
  const map = await god('describe'), ground = map.nodes?.find((n) => n.kind === 'eden:ground')?.id;
  say('join', JSON.stringify(await soul('act', 'life:join', '--wait')).slice(0, 300));
  const placed = await god('place', 'eden:wind_chime', '--in', ground, '--at', '0,16'), id = placed?.names?.[1]; say('chime', JSON.stringify(placed).slice(0, 300));
  b = await chromium.launch({ headless: true, channel: 'chromium', args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist', '--autoplay-policy=no-user-gesture-required'] });
  const open = async (t, more = '') => {
    const p = await (await b.newContext({ viewport: { width: 900, height: 600 } })).newPage(); p.on('pageerror', (e) => say('page error', String(e).slice(0, 200)));
    // every tone the page starts, with the world time shown then: a chime's two begin at 1600 and 1900 Hz
    await p.addInitScript(() => { const T = (window.__tones = []), was = OscillatorNode.prototype.start, set = AudioParam.prototype.setValueAtTime; AudioParam.prototype.setValueAtTime = function (v, t) { this.__first ??= v; return set.call(this, v, t); }; OscillatorNode.prototype.start = function (...a) { T.push({ f: Math.round(this.frequency.__first ?? this.frequency.value), world: window.__soulsEntity?.worldSeconds ?? null, when: performance.now() }); return was.apply(this, a); }; localStorage.setItem('sim.audio.independent', '1'); });
    await p.goto(`${url}?shot&eye=3,2.5,20&at=0,1.2,16${more}${t ? `#t=${t}` : ''}`); await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 90_000 }).catch(() => say('page: slow'));
    await p.mouse.click(450, 500); await p.evaluate(() => { window.__edenSound?.unlock?.(); window.__edenSound?.mute?.(false); window.__edenSound?.music?.(false); }); return p; };
  const tones = (p) => p.evaluate(() => ({ shown: window.__soulsEntity?.worldSeconds, pill: document.querySelector('[data-viewer-status]')?.textContent, sound: (({ ctx, muted, volume }) => ({ ctx, muted, volume }))(window.__edenSound?.state?.() ?? {}), all: window.__tones.length, tones: window.__tones.filter((x) => [1600, 1900].some((f) => Math.abs(x.f - f) < 60)).map((x) => [x.f, x.world]) }));
  const p = await open(); await sleep(4000); const from = Date.now() * 1000;
  for (let i = 0; i < 3; i++) { say(`ring ${i}`, JSON.stringify(await soul('act', `${id}:ring`, '--wait')).slice(0, 260)); await sleep(4000 + i * 2000); }
  await sleep(5000); const live = await tones(p); say('live', live); await p.screenshot({ path: join(out, 'live.jpg'), type: 'jpeg', quality: 75 }); await p.context().close();
  const to = Date.now() * 1000; await sleep(100_000);
  const first = live.tones.map((x) => x[1]).filter((x) => x)[0], whole = await open(from - 3e6); await sleep((to - from) / 1000 + 12_000); say('past', await tones(whole)); await whole.screenshot({ path: join(out, 'past.jpg'), type: 'jpeg', quality: 75 }); await whole.context().close();
  if (first) { const jump = await open(Math.round((first + 1.5) * 1e6)); await sleep((to - from) / 1000 + 6000); say('past from after the first ring', await tones(jump)); await jump.context().close(); }
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 900)); process.exitCode = 1; }
finally { await b?.close().catch(() => {}); run.kill('SIGTERM'); await Promise.race([new Promise((ok) => run.once('exit', ok)), sleep(15_000)]); process.exit(); }
